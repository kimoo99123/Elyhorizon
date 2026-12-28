//! Skin downloads stay on workers and feed the cosmetics preview's shared cache.
use super::*;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

/// How long a failed skin download waits before it is tried again.
const RETRY: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(super) struct Heads(HashMap<String, Head>);

struct Head {
    url: Option<String>,
    pending: bool,
    has_face: bool,
    retry_at: Option<Instant>,
}

/// Whether `head` already satisfies a request for `url` at `now`.
fn fresh(head: &Head, url: &Option<String>, now: Instant) -> bool {
    head.url == *url
        && (head.pending
            || head.retry_at.is_some_and(|t| now < t)
            || head.has_face && head.retry_at.is_none())
}

impl Heads {
    /// Fetches account skins as needed; forgets accounts no longer signed in.
    pub fn request(&mut self, accounts: &[account::Account], resources: PathBuf, tx: &Sender<Msg>) {
        self.0
            .retain(|uuid, _| accounts.iter().any(|a| &a.uuid == uuid));
        for account in accounts {
            let url = account.skin.as_ref().map(|s| s.0.clone());
            if self
                .0
                .get(&account.uuid)
                .is_some_and(|h| fresh(h, &url, Instant::now()))
            {
                continue;
            }
            let previous = self
                .0
                .remove(&account.uuid)
                .is_some_and(|head| head.has_face);
            self.0.insert(
                account.uuid.clone(),
                Head {
                    url: url.clone(),
                    pending: true,
                    has_face: previous,
                    retry_at: None,
                },
            );
            let (account, resources, tx) = (account.clone(), resources.clone(), tx.clone());
            std::thread::spawn(move || {
                let (face, failed) = horizon_launcher::heads::profile_face(
                    &account,
                    &backend::data_dir().join("profile-heads"),
                    &resources,
                );
                let _ = tx.send(Msg::AccountHead(account.uuid, url, face, failed));
            });
        }
    }

    pub fn loaded(
        &mut self,
        uuid: &str,
        url: &Option<String>,
        face: Option<Vec<[u8; 4]>>,
        failed: bool,
    ) {
        if let Some(head) = self.0.get_mut(uuid).filter(|h| &h.url == url) {
            head.pending = false;
            head.retry_at = failed.then(|| Instant::now() + RETRY);
            if face.is_some() {
                head.has_face = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_skin_without_a_cached_face_still_waits_out_its_retry() {
        let now = Instant::now();
        let url = Some("skin".to_string());
        let head = |has_face: bool, retry_at: Option<Instant>, pending: bool| Head {
            url: url.clone(),
            pending,
            has_face,
            retry_at,
        };
        let soon = Some(now + Duration::from_secs(30));
        let past = Some(now - Duration::from_secs(1));
        // In flight, a cached skin, and a failed fetch inside its retry window all keep.
        assert!(fresh(&head(false, None, true), &url, now));
        assert!(fresh(&head(true, None, false), &url, now));
        assert!(fresh(&head(true, soon, false), &url, now));
        // Failed downloads without a cached skin wait out the same retry interval.
        assert!(fresh(&head(false, soon, false), &url, now));
        // Due for a retry, or never fetched: fetch again.
        assert!(!fresh(&head(false, past, false), &url, now));
        assert!(!fresh(&head(true, past, false), &url, now));
        assert!(!fresh(&head(false, None, false), &url, now));
        // A different skin URL never matches.
        assert!(!fresh(&head(true, None, false), &Some("other".into()), now));
    }

    #[test]
    fn stale_skin_results_are_ignored_and_status_is_cached() {
        let mut heads = Heads::default();
        let current = Some("current-skin".to_string());
        heads.0.insert(
            "player".into(),
            Head {
                url: current.clone(),
                pending: true,
                has_face: false,
                retry_at: None,
            },
        );
        heads.loaded(
            "player",
            &Some("old-skin".into()),
            Some(vec![[255, 0, 0, 255]; 64]),
            false,
        );
        assert!(heads.0["player"].pending);
        assert!(!heads.0["player"].has_face);
        heads.loaded("player", &current, Some(vec![[0, 0, 255, 255]; 64]), true);
        assert!(heads.0["player"].has_face);
        assert!(
            heads.0["player"].retry_at.is_some(),
            "a failed download is tried again later"
        );
        heads.loaded("player", &current, Some(vec![[0, 255, 0, 255]; 64]), false);
        assert!(heads.0["player"].retry_at.is_none());
        assert!(heads.0["player"].has_face);
    }
}
