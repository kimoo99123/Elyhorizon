//! Offline/local accounts: a username unique on this device, a password, and the account's
//! last worn skin. Passwords are stored only as PBKDF2-HMAC-SHA256 hashes with a per-account
//! random salt and a high iteration count; plaintext is never written or logged. `login` never
//! creates an account: an unknown name fails, and a deleted name has to go through `signup`
//! with a new password. The store is one JSON file per launcher, written atomically.
//!
//! This is the local account path. It cannot make an offline name globally unique; online
//! accounts keep using Microsoft's profile.

use getrandom::fill;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::fs;
use std::path::PathBuf;

const DEFAULT_ITERATIONS: u32 = 600_000;
const SALT_LEN: usize = 16;
const KEY_LEN: usize = 32;
const USERNAME_MIN: usize = 3;
const USERNAME_MAX: usize = 16;
const FILE: &str = "offline_accounts.json";

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[derive(PartialEq)]
struct Skin {
    url: String,
    model: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Account {
    username: String,
    iterations: u32,
    salt: String,
    hash: String,
    #[serde(default)]
    skin: Option<Skin>,
}

impl Account {
    pub fn username(&self) -> &str {
        &self.username
    }

    /// The last worn skin, if any: a texture URL and its model.
    pub fn skin(&self) -> Option<(String, String)> {
        self.skin.as_ref().map(|s| (s.url.clone(), s.model.clone()))
    }
}

/// Why an offline account operation failed. The UI maps these to text; no path here logs a
/// password or a hash.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    UsernameInvalid,
    UsernameTaken,
    PasswordMissing,
    UnknownAccount,
    WrongPassword,
    Storage(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UsernameInvalid => f.write_str("username invalid"),
            Self::UsernameTaken => f.write_str("username taken"),
            Self::PasswordMissing => f.write_str("password missing"),
            Self::UnknownAccount => f.write_str("unknown account"),
            Self::WrongPassword => f.write_str("wrong password"),
            Self::Storage(_) => f.write_str("storage error"),
        }
    }
}

#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    records: Vec<Account>,
    default_iterations: u32,
}

impl Store {
    pub fn new(path: PathBuf) -> Result<Self, Error> {
        Self::with_iterations(path, DEFAULT_ITERATIONS)
    }

    /// A store with a chosen iteration count (tests use a small one; production uses
    /// [`DEFAULT_ITERATIONS`]).
    pub fn with_iterations(path: PathBuf, iterations: u32) -> Result<Self, Error> {
        let records = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|e| Error::Storage(format!("{}: {e}", path.display())))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(Error::Storage(format!("{}: {e}", path.display()))),
        };
        Ok(Self {
            path,
            records,
            default_iterations: iterations,
        })
    }

    pub fn load() -> Result<Self, Error> {
        Self::new(crate::backend::data_dir().join(FILE))
    }

    fn save(&self) -> Result<(), Error> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(|e| Error::Storage(e.to_string()))?;
        }
        let text = serde_json::to_string_pretty(&self.records).map_err(|e| Error::Storage(e.to_string()))?;
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, text + "\n").map_err(|e| Error::Storage(e.to_string()))?;
        fs::rename(&tmp, &self.path).map_err(|e| Error::Storage(e.to_string()))
    }

    fn index(&self, username: &str) -> Option<usize> {
        let name = username.trim();
        self.records
            .iter()
            .position(|r| r.username.eq_ignore_ascii_case(name))
    }

    fn find(&self, username: &str) -> Option<&Account> {
        let i = self.index(username)?;
        Some(&self.records[i])
    }

    /// Create an account. Fails if the name is taken (any case) or the password is empty.
    /// This is the only way a new name comes into existence.
    pub fn signup(&mut self, username: &str, password: &str) -> Result<&Account, Error> {
        let name = validate_username(username)?;
        if password.is_empty() {
            return Err(Error::PasswordMissing);
        }
        if self.index(&name).is_some() {
            return Err(Error::UsernameTaken);
        }
        let mut salt = [0u8; SALT_LEN];
        fill(&mut salt).map_err(|e| Error::Storage(e.to_string()))?;
        let mut hash = [0u8; KEY_LEN];
        pbkdf2_sha256(password.as_bytes(), &salt, self.default_iterations, &mut hash);
        let record = Account {
            username: name.to_string(),
            iterations: self.default_iterations,
            salt: hex(&salt),
            hash: hex(&hash),
            skin: None,
        };
        self.records.push(record);
        if let Err(e) = self.save() {
            self.records.pop();
            return Err(e);
        }
        Ok(self.records.last().expect("just pushed"))
    }

    /// Check an existing account's password. Never creates or repairs anything; an unknown
    /// name is [`Error::UnknownAccount`] and a wrong password is [`Error::WrongPassword`].
    pub fn login<'a>(&'a self, username: &str, password: &str) -> Result<&'a Account, Error> {
        let record = self.find(username).ok_or(Error::UnknownAccount)?;
        let salt = decode_hex(&record.salt).ok_or_else(|| Error::Storage("bad salt".into()))?;
        let expected =
            decode_hex(&record.hash).ok_or_else(|| Error::Storage("bad hash".into()))?;
        let mut actual = vec![0u8; expected.len()];
        pbkdf2_sha256(
            password.as_bytes(),
            &salt,
            record.iterations,
            &mut actual,
        );
        if constant_time_eq(&actual, &expected) {
            Ok(record)
        } else {
            Err(Error::WrongPassword)
        }
    }

    /// Delete an account. After this, login with that name fails; signup with a new password
    /// is the only way to use the name again.
    pub fn remove(&mut self, username: &str) -> Result<bool, Error> {
        let Some(i) = self.index(username) else {
            return Ok(false);
        };
        self.records.remove(i);
        self.save()?;
        Ok(true)
    }

    /// Remember the skin the account last wore, so the next login restores it.
    pub fn set_skin(&mut self, username: &str, url: &str, model: &str) -> Result<(), Error> {
        let i = self.index(username).ok_or(Error::UnknownAccount)?;
        self.records[i].skin = Some(Skin {
            url: url.to_string(),
            model: model.to_string(),
        });
        self.save()
    }

    pub fn skin(&self, username: &str) -> Option<(String, String)> {
        self.find(username)?.skin.as_ref().map(|s| (s.url.clone(), s.model.clone()))
    }

    #[cfg(test)]
    fn record(&self, username: &str) -> Option<&Account> {
        self.find(username)
    }
}

fn validate_username(username: &str) -> Result<String, Error> {
    let name = username.trim();
    let bytes = name.as_bytes();
    if !(USERNAME_MIN..=USERNAME_MAX).contains(&name.len())
        || !bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
    {
        return Err(Error::UsernameInvalid);
    }
    Ok(name.to_string())
}

fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32, out: &mut [u8]) {
    let mut index = 1u32;
    for chunk in out.chunks_mut(KEY_LEN) {
        let mut mac = HmacSha256::new_from_slice(password).expect("HMAC accepts any key length");
        mac.update(salt);
        mac.update(&index.to_be_bytes());
        let mut u = mac.finalize().into_bytes();
        let mut block = u;
        for _ in 1..iterations {
            let mut mac = HmacSha256::new_from_slice(password).expect("HMAC accepts any key length");
            mac.update(&u);
            u = mac.finalize().into_bytes();
            for (dst, src) in block.iter_mut().zip(u.iter()) {
                *dst ^= src;
            }
        }
        chunk.copy_from_slice(&block[..chunk.len()]);
        index = index.wrapping_add(1);
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(DIGITS[(b >> 4) as usize] as char);
        out.push(DIGITS[(b & 0xf) as usize] as char);
    }
    out
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let pair = |i: usize| -> Option<u8> {
        let hi = (text.as_bytes()[i] as char).to_digit(16)?;
        let lo = (text.as_bytes()[i + 1] as char).to_digit(16)?;
        Some(((hi << 4) | lo) as u8)
    };
    let mut i = 0;
    while i < text.len() {
        out.push(pair(i)?);
        i += 2;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TESTS: AtomicU64 = AtomicU64::new(0);

    struct Temp {
        dir: PathBuf,
        path: PathBuf,
    }

    impl Temp {
        fn new(iterations: u32) -> (Temp, Store) {
            let n = TESTS.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "horizon-offline-{}-{n}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            let path = dir.join(FILE);
            let store = Store::with_iterations(path.clone(), iterations).unwrap();
            (Temp { dir, path }, store)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn signup_then_login_returns_the_account() {
        let (_t, mut store) = Temp::new(1000);
        let account = store.signup("prince_kimo", "correct horse").unwrap();
        assert_eq!(account.username, "prince_kimo");
        assert!(account.skin().is_none());
        let checked = store.login("prince_kimo", "correct horse").unwrap();
        assert_eq!(checked.username, "prince_kimo");
    }

    #[test]
    fn wrong_password_is_always_rejected() {
        let (_t, mut store) = Temp::new(1000);
        store.signup("prince_kimo", "right").unwrap();
        assert_eq!(store.login("prince_kimo", "wrong"), Err(Error::WrongPassword));
        assert_eq!(store.login("prince_kimo", ""), Err(Error::WrongPassword));
    }

    #[test]
    fn unknown_name_is_rejected_and_never_created() {
        let (_t, mut store) = Temp::new(1000);
        store.signup("prince_kimo", "right").unwrap();
        assert_eq!(store.login("nobody", "right"), Err(Error::UnknownAccount));
        assert_eq!(store.records.len(), 1, "login must not create an account");
    }

    #[test]
    fn deleted_name_cannot_login_and_needs_explicit_signup() {
        let (_t, mut store) = Temp::new(1000);
        store.signup("prince_kimo", "first").unwrap();
        assert!(store.remove("prince_kimo").unwrap());
        assert_eq!(store.login("prince_kimo", "first"), Err(Error::UnknownAccount));
        // Re-registration is explicit and uses the new password only.
        store.signup("prince_kimo", "second").unwrap();
        assert_eq!(store.login("prince_kimo", "first"), Err(Error::WrongPassword));
        assert_eq!(store.login("prince_kimo", "second").unwrap().username, "prince_kimo");
    }

    #[test]
    fn usernames_are_unique_on_the_device_case_insensitively() {
        let (_t, mut store) = Temp::new(1000);
        store.signup("prince_kimo", "first").unwrap();
        assert_eq!(store.signup("Prince_Kimo", "other"), Err(Error::UsernameTaken));
        assert_eq!(store.signup(" prince_kimo ", "other"), Err(Error::UsernameTaken));
    }

    #[test]
    fn username_rules() {
        let (_t, mut store) = Temp::new(1000);
        assert_eq!(store.signup("ab", "x"), Err(Error::UsernameInvalid));
        assert_eq!(store.signup("has space", "x"), Err(Error::UsernameInvalid));
        assert_eq!(store.signup("two-words", "x"), Err(Error::UsernameInvalid));
        assert_eq!(store.signup("a".repeat(17).as_str(), "x"), Err(Error::UsernameInvalid));
        assert_eq!(store.signup("ok_name1", ""), Err(Error::PasswordMissing));
    }

    #[test]
    fn skin_persists_across_restart_and_is_isolated_between_accounts() {
        let (t, mut store) = Temp::new(1000);
        store.signup("alpha", "one").unwrap();
        store.signup("beta", "two").unwrap();
        store
            .set_skin("alpha", "https://example/alpha.png", "slim")
            .unwrap();
        store
            .set_skin("beta", "https://example/beta.png", "classic")
            .unwrap();

        // "Launcher restart": read the file back into a fresh store.
        let restarted = Store::new(t.path.clone()).unwrap();
        assert_eq!(
            restarted.login("alpha", "one").unwrap().skin(),
            Some(("https://example/alpha.png".to_string(), "slim".to_string()))
        );
        assert_eq!(
            restarted.login("beta", "two").unwrap().skin(),
            Some(("https://example/beta.png".to_string(), "classic".to_string()))
        );
    }

    #[test]
    fn passwords_are_not_stored_in_plaintext() {
        let (t, mut store) = Temp::new(1000);
        store.signup("prince_kimo", "super secret plaintext").unwrap();
        let text = fs::read_to_string(&t.path).unwrap();
        assert!(!text.contains("super secret plaintext"));
        assert!(!text.contains("correct horse"));
        // The record has a salt and a keyed hash, not the password.
        let record = store.record("prince_kimo").unwrap();
        assert_eq!(record.iterations, 1000);
        assert_eq!(record.salt.len(), 32);
        assert_eq!(record.hash.len(), 64);
    }

    #[test]
    fn a_corrupt_store_is_an_error_not_an_empty_account_list() {
        let (t, _store) = Temp::new(1000);
        fs::write(&t.path, "{ not json").unwrap();
        assert!(matches!(
            Store::new(t.path.clone()).unwrap_err(),
            Error::Storage(_)
        ));
    }

    #[test]
    fn production_uses_a_high_iteration_count() {
        let (_t, mut store) = Temp::new(DEFAULT_ITERATIONS);
        store.signup("prince_kimo", "right").unwrap();
        assert_eq!(store.record("prince_kimo").unwrap().iterations, DEFAULT_ITERATIONS);
    }
}