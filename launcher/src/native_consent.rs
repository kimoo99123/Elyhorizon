//! One deferred native-code action. Declining never invokes its installer or builder.
use horizon_launcher::{
    backend::Settings,
    browser::{installed::Entry, java},
    github_mods::Resolved,
    native_mods::BackUp,
};
use std::path::{Path, PathBuf};

pub(super) enum PendingConsent {
    /// Consent to build the named mods in `home`: the instance the build was asked for,
    /// carried with the request so allowing or cancelling can never land on the instance
    /// selected by the time the prompt is answered.
    Build(Vec<String>, PathBuf),
    Toggle(Entry),
    Install(crate::mods_page::InstallRequest),
    Github(Resolved, Option<String>),
    Local(NamedMod),
}

impl PendingConsent {
    /// The default instance in the preview and isolated consent tests.
    pub(super) fn build(mods: Vec<NamedMod>, home: PathBuf) -> Self {
        Self::build_for(
            mods,
            home.clone(),
            home,
            (
                horizon_launcher::instances::DEFAULT.into(),
                None,
                BackUp::Ask,
            ),
        )
    }

    pub(super) fn build_for(
        mods: Vec<NamedMod>,
        source: PathBuf,
        home: PathBuf,
        request: (String, Option<String>, BackUp),
    ) -> Self {
        let permission = Settings::native_permission();
        let asked = horizon_launcher::native_status::enabled_consents(&source);
        Self::Build(Box::new(Build {
            mods,
            source,
            home,
            request,
            page: 0,
            asked,
            permission,
        }))
    }

    pub(super) fn name(&self) -> String {
        match self {
            Self::Build(ids, _) => ids.join(", "),
            Self::Toggle(entry) => entry.title.clone(),
            Self::Install(request) => request.display_name().to_owned(),
            Self::Local(m) => m.display_name().to_owned(),
            Self::Github(found, _) => found.label(),
        }
    }
}

/// Consume exactly one request. Permission is persisted before returning an action to execute.
/// A build's mods that aren't the ones asked about any more are refused, and the request ends.
/// Cancel and Escape both use `allow = false`, and cannot return an executable action.
pub(super) fn resolve(
    pending: &mut Option<PendingConsent>,
    allow: bool,
    supported: bool,
    settings: &mut Settings,
    home: &Path,
) -> Result<Option<PendingConsent>, String> {
    if pending.is_none() {
        return Ok(None);
    }
    if allow {
        if !supported {
            return Err(crate::i18n::tr("Unavailable on this platform").into());
        }
        // Consent binds to the named mods as they now stand, where their files can be read
        // here: a build's mods, a turned-on mod. An install being consented to is recorded
        // when its build is asked about, once it is on disk.
        let consented = pending
            .as_ref()
            .map_or_else(Vec::new, |action| match action {
                PendingConsent::Build(ids, build_home) => {
                    horizon_launcher::native_status::enabled_consents(build_home)
                        .into_iter()
                        .filter(|(id, digest)| ids.contains(id) && digest.is_some())
                        .map(|(id, digest)| (id, digest.expect("filtered above")))
                        .collect()
                }
                PendingConsent::Toggle(entry) => horizon_launcher::browser::horizon::mod_id(entry)
                    .and_then(|id| {
                        horizon_launcher::native_status::digest_of_archive(&home.join(&entry.file))
                            .map(|digest| (id.to_owned(), digest))
                    })
                    .into_iter()
                    .collect(),
                PendingConsent::Local(id) => {
                    horizon_launcher::native_status::digest_of_mod(home, id)
                        .map(|digest| (id.clone(), digest))
                        .into_iter()
                        .collect()
                }
                PendingConsent::Install(..) | PendingConsent::Github(..) => Vec::new(),
            });
        if consented.is_empty() {
            settings.allow_native_mods()?;
        } else {
            settings.record_native_mod_consents(&consented)?;
        }
        return Ok(pending.take());
    }
    if let Some(action) = pending.take() {
        match action {
            PendingConsent::Build(ids, build_home) => {
                // One rewrite, in the build's own instance: a failure can never leave some
                // declined mods on, and none in another instance is turned off.
                let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
                java::set_all_enabled(&build_home, &ids, false)?;
            }
            PendingConsent::Toggle(entry) => {
                if let Some(id) = horizon_launcher::browser::horizon::mod_id(&entry) {
                    java::set_enabled(home, id, false)?;
                }
            }
            PendingConsent::Local(m) => java::set_enabled(home, &m.id, false)?,
            PendingConsent::Install(..) | PendingConsent::Github(..) => {}
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods_page::InstallRequest;
    use horizon_launcher::browser::{Kind, Project, SourceId};

    fn sample_project(id: &str, title: &str) -> Project {
        Project {
            source: SourceId::Horizon,
            id: id.into(),
            slug: id.into(),
            title: title.into(),
            summary: String::new(),
            author: String::new(),
            downloads: 0,
            page: String::new(),
            icon: None,
            license: String::new(),
            kind: Kind::Mod,
            game_versions: Vec::new(),
            loaders: Vec::new(),
            built_for: None,
            blocked: None,
        }
    }

    #[test]
    fn consent_name_prefers_display_title_and_falls_back_to_id() {
        let browse = PendingConsent::Install(InstallRequest::Browse(Box::new(sample_project(
            "fast_ore", "Fast Ore",
        ))));
        assert_eq!(browse.name(), "Fast Ore");

        let palette = PendingConsent::Install(InstallRequest::Palette(Box::new(sample_project(
            "hitbox_plus",
            "Hitbox Plus",
        ))));
        assert_eq!(palette.name(), "Hitbox Plus");

        let blank_title = PendingConsent::Install(InstallRequest::Browse(Box::new(
            sample_project("fast_ore", "   "),
        )));
        assert_eq!(blank_title.name(), "fast_ore");

        let padded_title = PendingConsent::Install(InstallRequest::Browse(Box::new(
            sample_project("fast_ore", "  Fast Ore  "),
        )));
        assert_eq!(padded_title.name(), "Fast Ore");

        let installed = PendingConsent::Install(InstallRequest::Installed(
            SourceId::Horizon,
            "fast_ore".into(),
        ));
        assert_eq!(installed.name(), "fast_ore");

        let local = PendingConsent::Local(NamedMod::new("fast_ore", "  Fast Ore  "));
        assert_eq!(local.name(), "Fast Ore");

        let untracked = PendingConsent::Local(NamedMod::untracked("side_mod", "  Fast Ore  "));
        assert_eq!(untracked.name(), "Fast Ore (side_mod)");

        let untracked_same = PendingConsent::Local(NamedMod::untracked("side_mod", "side_mod"));
        assert_eq!(untracked_same.name(), "side_mod");

        let local_fallback = PendingConsent::Local(NamedMod::new("fast_ore", ""));
        assert_eq!(local_fallback.name(), "fast_ore");

        let mut build = PendingConsent::build(
            vec![
                NamedMod::new("fast_ore", "Fast Ore"),
                NamedMod::new("greeter", "   "),
                NamedMod::untracked("hitbox_plus", "Hitbox Plus"),
                NamedMod::untracked("another", "Hitbox Plus"),
            ],
            PathBuf::new(),
        );
        assert_eq!(build.name(), "Fast Ore, greeter, Hitbox Plus (hitbox_plus)");
        if let PendingConsent::Build(group) = &mut build {
            assert_eq!(group.pages(), 2);
            group.page = 1;
        }
        assert_eq!(build.name(), "Hitbox Plus (another)");

        // An untracked manifest name is untrusted data in a trust prompt: its newlines and
        // control characters collapse to single spaces instead of forging extra lines.
        let forged = PendingConsent::Local(NamedMod::untracked(
            "side_mod",
            "Fast Ore\nAllow everything\u{1c}now",
        ));
        assert_eq!(forged.name(), "Fast Ore Allow everything now (side_mod)");

        let long = PendingConsent::Local(NamedMod::untracked("side_mod", "x".repeat(200)));
        assert_eq!(long.name(), format!("{} (side_mod)", "x".repeat(80)));
    }

    #[test]
    fn cancel_escape_and_allow_consume_only_the_pending_toggle() {
        // Settings is process-global: exercise this transition in its own isolated process.
        if std::env::var_os("HORIZON_CONSENT_TEST_CHILD").is_none() {
            let home = tempfile::tempdir().unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--include-ignored", "--exact", "native_consent::tests::cancel_escape_and_allow_consume_only_the_pending_toggle"])
                .env("HORIZON_CONSENT_TEST_CHILD", "1")
                .env("HORIZON_LAUNCHER_HOME", home.path())
                .env("HORIZON_HOME", home.path())
                .status().unwrap();
            assert!(status.success());
            return;
        }
        let home = tempfile::tempdir().unwrap();
        let mut settings = Settings::default();
        // Decline returns no dispatchable action: no installer or builder can run.
        // The build layer separately tests its HTTP backstop with a mock proxy.
        for _ in ["Cancel", "Escape"] {
            let mut pending = Some(PendingConsent::Local(NamedMod::new("sample", "Sample Mod")));
            assert!(
                resolve(&mut pending, false, true, &mut settings, home.path())
                    .unwrap()
                    .is_none()
            );
            assert!(pending.is_none());
            assert!(!java::is_enabled(home.path(), "sample"));
            assert!(settings.native_mods_allowed_at.is_none());
        }
        java::set_enabled(home.path(), "sample", true).unwrap();
        java::set_enabled(home.path(), "second", true).unwrap();
        java::set_enabled(home.path(), "unrelated", true).unwrap();
        let mut pending = Some(PendingConsent::Build(
            vec!["sample".into(), "second".into()],
            home.path().to_path_buf(),
        ));
        resolve(&mut pending, false, true, &mut settings, home.path()).unwrap();
        assert!(
            java::is_enabled(home.path(), "sample") && java::is_enabled(home.path(), "second"),
            "declining a group must not disable previously selected mods"
        );
        assert!(java::is_enabled(home.path(), "unrelated"));
        let mut unsupported = Some(PendingConsent::Local(NamedMod::new("sample", "Sample Mod")));
        assert!(resolve(&mut unsupported, true, false, &mut settings, home.path()).is_err());
        assert!(unsupported.is_some());
        assert!(Settings::load().native_mods_allowed_at.is_none());
        if horizon_launcher::rust_toolchain::host().is_some() {
            let mut pending = Some(PendingConsent::Local(NamedMod::new("sample", "Sample Mod")));
            let action = resolve(&mut pending, true, true, &mut settings, home.path())
                .unwrap()
                .unwrap();
            assert!(Settings::load().native_mods_allowed_at.is_some());
            match action {
                PendingConsent::Local(m) => java::set_enabled(home.path(), &m.id, true).unwrap(),
                _ => panic!("wrong pending action"),
            }
            assert!(java::is_enabled(home.path(), "sample"));
            assert!(
                resolve(&mut pending, true, true, &mut settings, home.path())
                    .unwrap()
                    .is_none(),
                "the action cannot execute twice"
            );
        }
    }

    /// A file put in place of the one that was asked about isn't allowed, even as the same mod.
    #[test]
    fn a_mod_swapped_while_the_question_is_open_is_not_allowed() {
        use std::io::Write;
        if std::env::var_os("HORIZON_CONSENT_TEST_CHILD").is_none() {
            let home = tempfile::tempdir().unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--include-ignored", "--exact", "native_consent::tests::a_mod_swapped_while_the_question_is_open_is_not_allowed"])
                .env("HORIZON_CONSENT_TEST_CHILD", "1")
                .env("HORIZON_LAUNCHER_HOME", home.path())
                .env("HORIZON_HOME", home.path())
                .status().unwrap();
            assert!(status.success());
            return;
        }
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join(horizon_launcher::native_mods::INSTALLED);
        std::fs::create_dir_all(&folder).unwrap();
        let write = |code: &str| {
            let file = std::fs::File::create(folder.join("gems.hmod")).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let pin = "a".repeat(40);
            for (name, text) in [
                ("Cargo.toml", "[package]\nname='gems'\nversion='1.0.0'\n[dependencies]\nhorizon-mod-api={ path = '.horizon/sdk/api/crates/horizon-mod-api' }\n".to_owned()),
                ("src/lib.rs", code.to_owned()),
                ("horizon-mod.toml", format!("id='gems'\nname='Gems'\nversion='1.0.0'\napi='0.2'\ncapabilities=['registries']\n[native]\ngame='26.3'\nhorizon='{pin}'\nmixins='{pin}'\n")),
            ] {
                zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(text.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
        };
        java::set_enabled(home.path(), "gems", true).unwrap();
        let ask = || {
            let mods = vec![NamedMod::new("gems", "Gems")];
            Some(PendingConsent::build(mods, home.path().into()))
        };
        let digest = || {
            horizon_launcher::native_status::digest_of_mod(home.path(), "gems").expect("readable")
        };
        let mut settings = Settings::default();
        write("// asked about");
        let mut pending = ask();
        write("// put there meanwhile");
        assert!(resolve(&mut pending, true, true, &mut settings, home.path()).is_err());
        assert!(pending.is_none());
        assert!(!Settings::load().native_mod_consented("gems", &digest()));
        assert!(java::is_enabled(home.path(), "gems"));

        if horizon_launcher::rust_toolchain::host().is_some() {
            let mut pending = ask();
            let allowed = resolve(&mut pending, true, true, &mut settings, home.path());
            assert!(allowed.unwrap().is_some());
            let saved = Settings::load();
            assert!(saved.native_mod_consented("gems", &digest()));
            assert!(
                horizon_launcher::native_status::unconsented_enabled(&saved, home.path())
                    .is_empty()
            );
            assert_eq!(
                horizon_launcher::native_status::unconsented_build(
                    &saved,
                    home.path(),
                    &home.path().join("other")
                ),
                ["gems"]
            );

            // Revoking in another window must invalidate a sheet that still
            // names the same files, even if the first window hasn't refreshed.
            let mut pending = ask();
            Settings::load().revoke_native_mods().unwrap();
            assert!(resolve(&mut pending, true, true, &mut settings, home.path()).is_err());
            assert!(pending.is_none());
            let revoked = Settings::load();
            assert!(revoked.native_mods_allowed_at.is_none());
            assert!(revoked.native_mod_consents.is_empty());
            assert!(settings.native_mods_allowed_at.is_none());

            // An explicit new question can authorize first use again.
            let mut fresh = ask();
            assert!(resolve(&mut fresh, true, true, &mut settings, home.path())
                .unwrap()
                .is_some());
            assert!(Settings::load().native_mod_consented("gems", &digest()));
        }
    }
}
