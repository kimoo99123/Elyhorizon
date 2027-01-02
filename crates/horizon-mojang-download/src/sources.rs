//! Minimal shared helpers for fetching and verifying Mojang files.
//!
//! This is the small subset the King client needs: Pins, fetch_manifest, fetch_checked, write_file,
//! sha1_file, sha1_hex, relative. It does not include the other-launcher folder discovery from the
//! main launcher's sources.rs.

use sha1::{Digest, Sha1};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
/// What a version's research-lock.json pins about the game files.
pub struct Pins {
    pub version: String,
    pub client_sha1: String,
    /// The version JSON's sha1, then the earlier ones Mojang republished.
    pub manifests: Vec<String>,
}

impl Pins {
    pub fn read(lock: &serde_json::Value) -> Option<Pins> {
        let game = &lock["minecraft"];
        let text = |key: &str| game[key].as_str().map(String::from);
        let mut manifests = vec![text("manifest_sha1")?];
        if let Some(list) = game["accepted_manifest_sha1"].as_array() {
            manifests.extend(list.iter().filter_map(serde_json::Value::as_str).map(String::from));
        }
        Some(Pins {
            version: text("version")?,
            client_sha1: text("client_sha1")?,
            manifests,
        })
    }

    /// Any version from Mojang's version list, by its id and its version file's sha1 (the
    /// list's): the client's sha1 then comes from that checked version file.
    pub fn for_version(id: &str, manifest_sha1: &str) -> Pins {
        Pins {
            version: id.to_string(),
            client_sha1: String::new(),
            manifests: vec![manifest_sha1.to_string()],
        }
    }

    fn manifest_accepted(&self, path: &Path) -> bool {
        sha1_file(path).is_some_and(|sha1| self.manifests.contains(&sha1))
    }
}

/// A launcher's copy of the pinned version.
#[derive(Debug, PartialEq)]
pub struct Found {
    /// The folder holding the launcher's `libraries` and `assets`.
    pub base: PathBuf,
    /// The client jar, checked against the pin.
    pub client: PathBuf,
    /// The launcher's version JSON when it is one this crate pins.
    pub manifest: Option<PathBuf>,
}

impl Found {
    /// Whether `base` is in the official launcher's layout, so horizon-prepare reads it as is.
    fn official_layout(&self, version: &str) -> bool {
        let dir = self.base.join("versions").join(version);
        self.client == dir.join(format!("{version}.jar"))
            && self.manifest == Some(dir.join(format!("{version}.json")))
    }
}

/// Where the player's own Minecraft files are: the folder they chose, the official launcher's,
/// or another launcher's.
pub struct Folders {
    pub home: PathBuf,
    /// `dirs::data_dir()`: ~/.local/share (XDG_DATA_HOME), ~/Library/Application Support,
    /// %APPDATA%.
    pub data: PathBuf,
    /// `dirs::config_dir()`: ~/.config (XDG_CONFIG_HOME), the same as `data` elsewhere.
    pub config: PathBuf,
}

impl Folders {
    pub fn current() -> Option<Folders> {
        Some(Folders {
            home: dirs::home_dir()?,
            data: dirs::data_dir()?,
            config: dirs::config_dir()?,
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Os {
    Linux,
    MacOs,
    Windows,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(target_os = "macos") {
            Os::MacOs
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

const OFFICIAL: &str = "the official launcher";

/// Every launcher's default game folder on `os`, the official launcher's first. MultiMC on
/// macOS and Windows has none (it lives where it was unzipped): it is chosen by hand.
pub fn known_folders(os: Os, f: &Folders) -> Vec<(&'static str, PathBuf)> {
    let flatpak = |app: &str, rest: &str| f.home.join(".var/app").join(app).join(rest);
    let mut list = match os {
        Os::Linux => vec![
            (OFFICIAL, f.home.join(".minecraft")),
            (OFFICIAL, flatpak("com.mojang.Minecraft", ".minecraft")),
            ("Prism Launcher", f.data.join("PrismLauncher")),
            (
                "Prism Launcher",
                flatpak("org.prismlauncher.PrismLauncher", "data/PrismLauncher"),
            ),
            ("MultiMC", f.data.join("multimc")),
            ("Modrinth App", f.data.join("ModrinthApp")),
            (
                "Modrinth App",
                flatpak("com.modrinth.ModrinthApp", "data/ModrinthApp"),
            ),
            ("ATLauncher", f.data.join("atlauncher")),
            (
                "ATLauncher",
                flatpak("com.atlauncher.ATLauncher", "data/atlauncher"),
            ),
            ("Dawn Client", f.home.join(".dawn")),
            (
                "the CurseForge app",
                f.home.join("Documents/curseforge/minecraft/Install"),
            ),
        ],
        Os::MacOs => vec![
            (OFFICIAL, f.data.join("minecraft")),
            ("Prism Launcher", f.data.join("PrismLauncher")),
            ("MultiMC", f.data.join("MultiMC")),
            ("Modrinth App", f.data.join("ModrinthApp")),
            ("ATLauncher", f.data.join("ATLauncher")),
            ("Dawn Client", f.data.join(".dawn")),
            (
                "the CurseForge app",
                f.home.join("Documents/curseforge/minecraft/Install"),
            ),
        ],
        Os::Windows => vec![
            (OFFICIAL, f.data.join(".minecraft")),
            ("Prism Launcher", f.data.join("PrismLauncher")),
            ("Modrinth App", f.data.join("ModrinthApp")),
            ("ATLauncher", f.data.join("ATLauncher")),
            ("Dawn Client", f.data.join(".dawn")),
            (
                "the CurseForge app",
                f.home.join("curseforge/minecraft/Install"),
            ),
        ],
    };
    // Names every system shares: the Modrinth App before its rename, GDLauncher and its
    // previous version (GDLauncher Next).
    list.extend([
        ("Modrinth App", f.data.join("com.modrinth.theseus")),
        ("GDLauncher", f.data.join("gdlauncher_carbon")),
        ("GDLauncher", f.config.join("gdlauncher_next")),
    ]);
    list
}

/// The client jar's path in a Maven repository: `com.mojang:minecraft:26.3:client` is
/// `com/mojang/minecraft/26.3/minecraft-26.3-client.jar`.
pub fn maven_path(name: &str) -> Option<String> {
    let (name, extension) = name.split_once('@').unwrap_or((name, "jar"));
    let parts: Vec<&str> = name.split(':').collect();
    let (group, artifact, version) = match parts[..] {
        [group, artifact, version] | [group, artifact, version, _] => (group, artifact, version),
        _ => return None,
    };
    let classifier = parts.get(3).map(|c| format!("-{c}")).unwrap_or_default();
    let unsafe_part = |p: &str| p.is_empty() || p.contains(['/', '\\']) || p.contains("..");
    if parts.iter().any(|p| unsafe_part(p)) || unsafe_part(extension) {
        return None;
    }
    Some(format!(
        "{}/{artifact}/{version}/{artifact}-{version}{classifier}.{extension}",
        group.replace('.', "/")
    ))
}

/// The client jar Prism Launcher's and MultiMC's metadata name (`meta/net.minecraft/<v>.json`,
/// their own format, `mainJar` a Maven name in `libraries`).
fn meta_client_jar(base: &Path, version: &str) -> Option<String> {
    let meta = fs::read_to_string(base.join(format!("meta/net.minecraft/{version}.json"))).ok()?;
    let meta: serde_json::Value = serde_json::from_str(&meta).ok()?;
    maven_path(meta["mainJar"]["name"].as_str()?).map(|path| format!("libraries/{path}"))
}

/// Where launchers keep the client jar, relative to the folder holding their `libraries`.
fn client_jars(base: &Path, version: &str) -> Vec<String> {
    let v = version;
    let mut jars: Vec<String> = meta_client_jar(base, v).into_iter().collect();
    for jar in [
        // The official launcher; the Modrinth App, in meta/.
        format!("versions/{v}/{v}.jar"),
        // Prism Launcher and MultiMC.
        format!("libraries/com/mojang/minecraft/{v}/minecraft-{v}-client.jar"),
        // ATLauncher and GDLauncher.
        format!("libraries/net/minecraft/client/{v}/client-{v}.jar"),
    ] {
        if !jars.contains(&jar) {
            jars.push(jar);
        }
    }
    jars
}

/// The client jars the Modrinth App keeps for a mod loader's profile: `versions/<v>-<loader>/`,
/// the vanilla jar under the loader's name, when only a Fabric or Quilt profile of the version
/// was ever played (#1783). The jar is checked against the pin like the others.
fn loader_jars(base: &Path, version: &str) -> Vec<String> {
    let prefix = format!("{version}-");
    let mut jars: Vec<String> = fs::read_dir(base.join("versions"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.starts_with(&prefix))
        .map(|name| format!("versions/{name}/{name}.jar"))
        .collect();
    jars.sort();
    jars
}

pub(crate) fn sha1_file(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let mut hash = Sha1::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        match file.read(&mut buffer).ok()? {
            0 => break,
            n => hash.update(&buffer[..n]),
        }
    }
    Some(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The Prism or MultiMC launcher root above `dir` (#693). Their instances live in
/// `instances/<name>/` (Prism's game folder is `minecraft`, MultiMC's `.minecraft`) and the
/// shared `libraries` and assets sit in the launcher root above `instances`, two or three
/// folders above what players naturally pick.
fn instance_root(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|a| {
            a.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("instances"))
        })
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}

/// The Dawn Client root above `dir`: Dawn stores its shared official cache in `cache/minecraft/`
/// directly below `.dawn/`.
fn dawn_root(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|a| a.file_name() == Some(std::ffi::OsStr::new(".dawn")))
        .map(Path::to_path_buf)
}

/// The launcher whose tree `path` is inside, when its folder name is one this crate knows, so the
/// not-found message can name it (#693).
fn launcher_of(path: &Path) -> Option<&'static str> {
    path.ancestors()
        .filter_map(Path::file_name)
        .filter_map(|name| name.to_str())
        .find_map(|name| match name {
            "PrismLauncher" => Some("Prism Launcher"),
            "multimc" | "MultiMC" => Some("MultiMC"),
            "ModrinthApp" | "com.modrinth.theseus" => Some("the Modrinth App"),
            "atlauncher" | "ATLauncher" => Some("ATLauncher"),
            "gdlauncher_carbon" | "gdlauncher_next" => Some("GDLauncher"),
            ".dawn" | "dawn" => Some("Dawn Client"),
            name if name.eq_ignore_ascii_case("curseforge") => Some("the CurseForge app"),
            _ => None,
        })
}

/// The pinned version in one launcher folder, or what the folder lacks. The folder holding
/// `libraries` is the folder itself or its `meta` (Modrinth App), `data` (GDLauncher) or
/// `datastore` (GDLauncher Next) or `cache/minecraft` (Dawn Client).
pub fn find(dir: &Path, pins: &Pins) -> Result<Found, String> {
    if !dir.is_dir() {
        return Err("the folder doesn't exist".into());
    }
    let v = &pins.version;
    let mut other = None;
    let bases: Vec<PathBuf> = [dir.to_path_buf()]
        .into_iter()
        .chain(["Install", "meta", "data", "datastore", "cache/minecraft"].map(|sub| dir.join(sub)))
        .collect();
    for base in bases.iter().cloned() {
        for jar in client_jars(&base, v) {
            let client = base.join(&jar);
            if !client.is_file() {
                continue;
            }
            if sha1_file(&client).as_ref() != Some(&pins.client_sha1) {
                other.get_or_insert(client);
                continue;
            }
            let manifest = [
                base.join(format!("versions/{v}/{v}.json")),
                base.join(format!("configs/json/minecraft/{v}.json")),
            ]
            .into_iter()
            .find(|path| pins.manifest_accepted(path));
            return Ok(Found { base, client, manifest });
        }
    }
    // The official launcher writes a version's file before its game: a version picked but never
    // played, or whose download stopped, has only that, and playing it once is the fix (#14286).
    let listed = bases
        .iter()
        .map(|base| base.join(format!("versions/{v}/{v}.json")))
        .find(|file| file.is_file());
    Err(match (other, listed) {
        (Some(jar), _) => format!(
            "{} is not the {v} release this crate was made for",
            jar.strip_prefix(dir).unwrap_or(&jar).display()
        ),
        (None, Some(file)) => format!(
            "{} is here but not the game itself: play {v} once in that launcher to download it",
            file.strip_prefix(dir)
                .unwrap_or(&file)
                .to_string_lossy()
                .replace('\\', "/")
        ),
        (None, None) => format!("no Minecraft {v} client jar"),
    })
}

/// The error when no folder has the pinned version: every folder looked in with what it
/// lacks, and what the player can do about it (#419, #693). When the chosen folder is inside a
/// launcher this crate knows, the advice names it: a Prism or MultiMC instance downloads the game
/// only when it is launched once.
pub fn not_found(version: &str, checked: &[(PathBuf, String)], chosen: &Path) -> String {
    let mut text = format!("Minecraft {version} was not found. This crate looked in:");
    for (dir, missing) in checked {
        text += &format!("\n  {} ({missing})", dir.display());
    }
    text += "To fix it:";
    text += &match launcher_of(chosen) {
        Some(launcher) => format!(
            "\n  • Launch the {version} instance once in {launcher} so it downloads the game, \
             then prepare again.\n  \
             • Or choose the folder {launcher} keeps Minecraft {version} in (Minecraft folder › \
             Choose… in the launcher, --minecraft on the command line)."
        ),
        None => "\n  • Launch the version once in the launcher that owns this folder.".to_string(),
    };
    text
}

/// Fetch a URL and return its bytes.
pub type Fetch = fn(url: String) -> Result<Vec<u8>, String>;

/// The pinned version JSON at `path`, from piston-meta (by its sha1) unless it is there; its
/// bytes, as checked, for the caller to read instead of the path again.
pub fn fetch_manifest(
    pins: &Pins,
    path: &Path,
    fetch: &(impl Fn(String) -> Result<Vec<u8>, String> + ?Sized),
    log: &dyn Fn(String),
) -> Result<Vec<u8>, String> {
    if let Some(bytes) = fs::read(path)
        .ok()
        .filter(|bytes| pins.manifests.contains(&sha1_hex(bytes)))
    {
        return Ok(bytes);
    }
    let (v, sha1) = (&pins.version, &pins.manifests[0]);
    log(format!("Downloading the {v} version file from Mojang"));
    let url = format!("https://piston-meta.mojang.com/v1/packages/{sha1}/{v}.json");
    let body = fetch_checked(fetch, &url, sha1).map_err(|e| format!("Mojang's {v} version file {e}"))?;
    write_file(path, &body)?;
    Ok(body)
}

pub fn fetch_checked(
    fetch: &(impl Fn(String) -> Result<Vec<u8>, String> + ?Sized),
    url: &str,
    sha1: &str,
) -> Result<Vec<u8>, String> {
    let body = fetch(url.to_string())?;
    let actual = sha1_hex(&body);
    if !sha1.is_empty() && actual != sha1 {
        return Err(format!("sha1 mismatch: expected {sha1}, got {actual}"));
    }
    Ok(body)
}

/// Writes a file whole: a partial one never takes its place. The partial file is this write's
/// own, created new beside it, so two preparations downloading the same file at once never
/// truncate or rename each other's.
pub fn write_file(path: &Path, body: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    static WRITES: AtomicUsize = AtomicUsize::new(0);
    let error = |e: std::io::Error| format!("{}: {e}", path.display());
    fs::create_dir_all(path.parent().unwrap()).map_err(error)?;
    let name = path.file_name().unwrap().to_string_lossy();
    let (partial, mut file) = loop {
        let partial = path.with_file_name(format!(
            ".{name}.partial-{}-{}",
            std::process::id(),
            WRITES.fetch_add(1, Relaxed)
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&partial)
        {
            Ok(file) => break (partial, file),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(error(e)),
        }
    };
    file.write_all(body)
        .and_then(|_| {
            drop(file);
            fs::rename(&partial, path)
        })
        .map_err(|e| {
            let _ = fs::remove_file(&partial);
            error(e)
        })
}

pub fn sha1_hex(bytes: &[u8]) -> String {
    let mut hash = Sha1::new();
    hash.update(bytes);
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
