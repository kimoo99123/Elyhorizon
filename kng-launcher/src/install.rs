//! King client side of the from-scratch Minecraft download.
//!
//! The Play button calls [`start_install`] when the game folder lacks Minecraft 26.3. The
//! download itself uses the shared `horizon-mojang-download` pipeline (segmented transfers,
//! retries, SHA-1 verification), and progress reaches the UI through a callback.

use horizon_mojang_download::sources::{self, Pins};
use horizon_mojang_download::{downloads, mojang};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

pub const VERSION: &str = "26.3";
const VERSION_MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Clone, Debug, Default)]
pub struct InstallState {
    pub phase: &'static str,
    pub message: String,
    pub progress: Option<InstallProgress>,
}

#[derive(Clone, Debug)]
pub struct InstallProgress {
    pub files_done: usize,
    pub files_total: usize,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub speed_mib: f64,
    pub elapsed_secs: u64,
}

pub struct InstallHandle {
    cancel: Arc<AtomicBool>,
}

impl InstallHandle {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

/// Whether the game folder already holds a downloaded 26.3 client jar.
pub fn is_installed(game_dir: &Path) -> bool {
    let dir = game_dir.join("versions").join(VERSION);
    let jar = dir.join(format!("{VERSION}.jar"));
    if !(jar.metadata().map(|m| m.len() > 0).unwrap_or(false)) {
        return false;
    }
    match pinned_manifest_sha1() {
        Some(sha) => {
            let json = dir.join(format!("{VERSION}.json"));
            std::fs::read(json)
                .map(|bytes| sources::sha1_hex(&bytes).eq_ignore_ascii_case(&sha))
                .unwrap_or(false)
        }
        None => true,
    }
}

fn os_name() -> &'static str {
    match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "osx",
        _ => "linux",
    }
}

/// Down the pinned version into `game_dir` in a background thread.
/// `on_state` gets progress updates; `on_done` runs once with the final result.
pub fn start_install(
    game_dir: PathBuf,
    on_state: impl Fn(InstallState) + Send + 'static,
    on_done: impl FnOnce(Result<(), String>) + Send + 'static,
) -> InstallHandle {
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_thread = Arc::clone(&cancel);
    std::thread::spawn(move || {
        let result = install_into(game_dir, cancel_thread, &on_state);
        on_done(result);
    });
    InstallHandle { cancel }
}

fn install_into(
    game_dir: PathBuf,
    cancel: Arc<AtomicBool>,
    on_state: &dyn Fn(InstallState),
) -> Result<(), String> {
    if cancel.load(Ordering::SeqCst) {
        return Err(downloads::CANCELLED.to_string());
    }
    on_state(InstallState {
        phase: "manifest",
        message: "Fetching Mojang's version list…".into(),
        progress: None,
    });

    // Real HTTP fetch through the shared downloader (HTTPS, retries, pooled connections).
    let list = downloads::get_bytes(VERSION_MANIFEST)?;
    let list: serde_json::Value =
        serde_json::from_slice(&list).map_err(|e| format!("version list json: {e}"))?;
    let versions = list["versions"]
        .as_array()
        .ok_or("Mojang's version list has no versions")?;
    let entry = versions
        .iter()
        .find(|v| v["id"].as_str() == Some(VERSION))
        .ok_or_else(|| format!("Minecraft {VERSION} is not in Mojang's version list"))?;
    let listed_url = entry["url"]
        .as_str()
        .ok_or("Mojang's version entry has no URL")?;
    let listed_sha1 = entry["sha1"]
        .as_str()
        .ok_or("Mojang's version entry has no SHA-1")?;
    // The preparer checks the version file against the research-lock pins shipped beside the
    // launcher. Mojang republished 26.3, so prefer the pinned version file when it differs.
    let (version_url, version_sha1) = match pinned_manifest_sha1() {
        Some(pinned) if !pinned.eq_ignore_ascii_case(listed_sha1) => (
            format!(
                "https://piston-meta.mojang.com/v1/packages/{pinned}/{VERSION}.json"
            ),
            pinned,
        ),
        _ => (listed_url.to_string(), listed_sha1.to_string()),
    };

    on_state(InstallState {
        phase: "manifest",
        message: format!("Fetching Minecraft {VERSION} version file…"),
        progress: None,
    });
    let json_bytes = downloads::get_bytes(&version_url)?;
    let actual = sources::sha1_hex(&json_bytes);
    if !actual.eq_ignore_ascii_case(&version_sha1) {
        return Err(format!(
            "Minecraft {VERSION} version file fails its SHA-1 check (got {actual})"
        ));
    }
    let manifest_path = game_dir
        .join("versions")
        .join(VERSION)
        .join(format!("{VERSION}.json"));
    sources::write_file(&manifest_path, &json_bytes)?;

    // Pins with the version file's SHA-1: client SHA-1 is read from the verified version file.
    let pins = Pins::for_version(VERSION, &version_sha1);
    let started = Instant::now();

    let log = |message: String| {
        let p = downloads::current_progress();
        let (files_done, files_total) = mojang::progress().unwrap_or((0, 0));
        let progress = p.map(|p| InstallProgress {
            files_done: p.completed as usize,
            files_total: files_total.max(p.completed as usize),
            bytes_done: p.verified_bytes.max(p.downloaded_bytes),
            bytes_total: p.total_bytes,
            speed_mib: p.mib_per_second,
            elapsed_secs: started.elapsed().as_secs(),
        });
        on_state(InstallState {
            phase: "downloading",
            message,
            progress: progress.or_else(|| {
                (files_total > 0).then(|| InstallProgress {
                    files_done,
                    files_total,
                    bytes_done: 0,
                    bytes_total: 0,
                    speed_mib: 0.0,
                    elapsed_secs: started.elapsed().as_secs(),
                })
            }),
        });
    };

    // The shared real HTTP transfer path: verified, segmented, retried, resumable.
    mojang::download_http(
        &pins,
        &game_dir,
        os_name(),
        mojang::JOBS,
        |url| ureq_get(&url),
        &cancel,
        &log,
    )?;

    on_state(InstallState {
        phase: "ready",
        message: format!("Minecraft {VERSION} is installed."),
        progress: None,
    });
    Ok(())
}

/// The 26.3 version file SHA-1 the bundled research-lock pins, when present beside the launcher.
fn pinned_manifest_sha1() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let path = exe.parent()?.join("research-lock.json");
    let bytes = std::fs::read(path).ok()?;
    let lock: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    lock["minecraft"]["manifest_sha1"]
        .as_str()
        .map(String::from)
}

fn ureq_get(url: &str) -> Result<Vec<u8>, String> {
    let response = ureq::get(url).call().map_err(|e| format!("fetch {url}: {e}"))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| format!("read {url}: {e}"))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_installed_is_false_for_an_empty_folder() {
        let directory = tempfile::tempdir().unwrap();
        assert!(!is_installed(directory.path()));
    }

    #[test]
    #[ignore = "downloads Minecraft 26.3 from Mojang (about 400 MB)"]
    fn cancels_safely_and_resumes() {
        use std::time::Duration;
        let directory = tempfile::tempdir().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = start_install(
            directory.path().to_path_buf(),
            |_state| {},
            move |result| {
                let _ = tx.send(result);
            },
        );
        // Let the download start, then cancel in the middle.
        let start = Instant::now();
        loop {
            if start.elapsed() > Duration::from_secs(30) {
                break;
            }
            if downloads::current_progress().is_some_and(|p| p.completed > 0) {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        handle.cancel();
        let stopped = rx
            .recv_timeout(Duration::from_secs(60))
            .expect("install thread should stop after cancel");
        assert!(stopped.is_err(), "cancelled install must fail: {stopped:?}");
        assert!(!is_installed(directory.path()));

        // Playing again resumes into the same folder and finishes the install.
        install_into(
            directory.path().to_path_buf(),
            Arc::new(AtomicBool::new(false)),
            &|_state| {},
        )
        .expect("resumed install");
        assert!(is_installed(directory.path()));
    }

    #[test]
    #[ignore = "downloads Minecraft 26.3 from Mojang (about 400 MB)"]
    fn installs_minecraft_into_an_empty_folder() {
        let directory = tempfile::tempdir().unwrap();
        let result = install_into(
            directory.path().to_path_buf(),
            Arc::new(AtomicBool::new(false)),
            &|state| {
                if state.progress.is_some() || state.phase == "downloading" {
                    eprintln!("{}: {}", state.phase, state.message);
                }
            },
        );
        result.unwrap();
        assert!(is_installed(directory.path()));
        let manifest_path = directory
            .path()
            .join("versions")
            .join(VERSION)
            .join(format!("{VERSION}.json"));
        let manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&manifest_path).unwrap()).unwrap();
        let client = &manifest["downloads"]["client"];
        let jar = directory
            .path()
            .join("versions")
            .join(VERSION)
            .join(format!("{VERSION}.jar"));
        let digest = sources::sha1_hex(&std::fs::read(&jar).unwrap());
        assert_eq!(digest, client["sha1"].as_str().unwrap());
        assert!(directory
            .path()
            .join("assets/indexes")
            .read_dir()
            .unwrap()
            .next()
            .is_some());
    }
}
       