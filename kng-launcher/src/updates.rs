use directories::ProjectDirs;
#[cfg(target_os = "linux")]
use flate2::read::GzDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

const API_RELEASE: &str =
    "https://api.github.com/repos/kiadkiad676767-lgtm/Elyhorizon/releases/latest";
const DOWNLOAD_PREFIX: &str =
    "https://github.com/kiadkiad676767-lgtm/Elyhorizon/releases/download/";
const MAX_API_BYTES: u64 = 2 * 1024 * 1024;
const MAX_CHECKSUM_BYTES: u64 = 1024 * 1024;
const MAX_ARCHIVE_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_CLIENT_BYTES: u64 = 1024 * 1024 * 1024;
const GAME_TAG_PREFIX: &str = "kng-client-v";

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    archive_name: String,
    archive_url: String,
    archive_size: u64,
    checksum_url: String,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

pub fn check_latest() -> Result<Option<Release>, String> {
    let response = match api_request(API_RELEASE).call() {
        Ok(response) => response,
        Err(ureq::Error::Status(404, _)) => return Ok(None),
        Err(error) => return Err(format!("Could not check your GitHub releases: {error}")),
    };
    let bytes = read_limited(response.into_reader(), MAX_API_BYTES, "release metadata")?;
    let release: GitHubRelease = serde_json::from_slice(&bytes)
        .map_err(|error| format!("GitHub returned invalid release metadata: {error}"))?;
    let Some(version) = release_version(&release.tag_name) else {
        return Err(format!(
            "The latest GitHub release has an unexpected tag: {}",
            release.tag_name
        ));
    };
    let archive_name = platform_archive_name(&version).ok_or_else(|| {
        "No King Client release package is published for this platform.".to_owned()
    })?;
    let archive = unique_asset(&release.assets, &archive_name, &release.tag_name)?;
    if archive.size == 0 || archive.size > MAX_ARCHIVE_BYTES {
        return Err(format!(
            "Release asset {archive_name} has an invalid size ({} bytes).",
            archive.size
        ));
    }
    let checksums = unique_asset(&release.assets, "SHA256SUMS", &release.tag_name)?;
    ensure_release_url(&archive.browser_download_url)?;
    ensure_release_url(&checksums.browser_download_url)?;

    Ok(Some(Release {
        version,
        archive_name,
        archive_url: archive.browser_download_url.clone(),
        archive_size: archive.size,
        checksum_url: checksums.browser_download_url.clone(),
    }))
}

pub fn install_release(release: Release) -> Result<PathBuf, String> {
    let root = ProjectDirs::from("com", "KingClient", "KingClient")
        .ok_or_else(|| "The system data directory is unavailable.".to_owned())?
        .data_local_dir()
        .join("clients");
    fs::create_dir_all(&root).map_err(|error| format!("{}: {error}", root.display()))?;

    let checksum_response = download_request(&release.checksum_url)
        .call()
        .map_err(|error| format!("Could not download SHA256SUMS: {error}"))?;
    let checksum_bytes = read_limited(
        checksum_response.into_reader(),
        MAX_CHECKSUM_BYTES,
        "SHA256SUMS",
    )?;
    let expected_archive_hash = checksum_for(&checksum_bytes, &release.archive_name)?;
    let install_dir = root.join(format!(
        "{}-{}",
        release.version,
        &expected_archive_hash[..12]
    ));
    let executable_name = client_executable_name();
    let executable = install_dir.join(executable_name);
    if install_dir.exists() {
        return verified_existing_install(&install_dir, &executable, executable_name);
    }

    let stage = tempfile::Builder::new()
        .prefix("king-client-update-")
        .tempdir_in(&root)
        .map_err(|error| format!("{}: {error}", root.display()))?;
    let archive_path = stage.path().join(&release.archive_name);
    download_asset(&release, &archive_path)?;
    let actual_archive_hash = sha256_file(&archive_path)?;
    if actual_archive_hash != expected_archive_hash {
        return Err(format!(
            "The downloaded {} failed its SHA-256 check.",
            release.archive_name
        ));
    }

    let staged_executable = stage.path().join(executable_name);
    extract_client(&archive_path, &staged_executable)?;
    verify_client_binary(&staged_executable)?;
    set_executable_permissions(&staged_executable)?;
    let executable_hash = sha256_file(&staged_executable)?;
    fs::write(
        stage.path().join(format!("{executable_name}.sha256")),
        executable_hash,
    )
    .map_err(|error| format!("Could not record the installed client checksum: {error}"))?;
    fs::remove_file(&archive_path)
        .map_err(|error| format!("{}: {error}", archive_path.display()))?;
    fs::rename(stage.path(), &install_dir)
        .map_err(|error| format!("Could not finish installing the client: {error}"))?;
    Ok(executable)
}

fn api_request(url: &str) -> ureq::Request {
    download_request(url)
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28")
}

fn download_request(url: &str) -> ureq::Request {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(60))
        .build()
        .get(url)
        .set("User-Agent", "King-Client-Launcher")
}

fn unique_asset<'a>(
    assets: &'a [GitHubAsset],
    name: &str,
    tag: &str,
) -> Result<&'a GitHubAsset, String> {
    let mut matching = assets.iter().filter(|asset| asset.name == name);
    let asset = matching
        .next()
        .ok_or_else(|| format!("Release {tag} is missing the required {name} asset."))?;
    if matching.next().is_some() {
        return Err(format!("Release {tag} has duplicate {name} assets."));
    }
    Ok(asset)
}

fn read_limited(reader: impl Read, maximum: u64, description: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(maximum + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Could not read {description}: {error}"))?;
    if bytes.len() as u64 > maximum {
        return Err(format!("{description} exceeds the allowed size."));
    }
    Ok(bytes)
}

fn release_version(tag: &str) -> Option<String> {
    let version = tag.strip_prefix(GAME_TAG_PREFIX)?;
    if version.is_empty()
        || !version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
        || version == "."
        || version == ".."
    {
        return None;
    }
    Some(version.to_owned())
}

fn platform_archive_name(version: &str) -> Option<String> {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        Some(format!("KNG-Client-{version}-windows-x64.zip"))
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        Some(format!("Elyhorizon-{version}-linux-x86_64.tar.gz"))
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        Some(format!("Elyhorizon-{version}-macos-arm64.zip"))
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        Some(format!("Elyhorizon-{version}-macos-x64.zip"))
    }
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(
            target_os = "macos",
            any(target_arch = "aarch64", target_arch = "x86_64")
        )
    )))]
    {
        let _ = version;
        None
    }
}

fn ensure_release_url(url: &str) -> Result<(), String> {
    let path = url
        .strip_prefix(DOWNLOAD_PREFIX)
        .ok_or_else(|| "GitHub release metadata contains an unexpected download URL.".to_owned())?;
    let lower_path = path.to_ascii_lowercase();
    if path.is_empty()
        || path.contains(['\r', '\n', '\\'])
        || path.contains(['?', '#'])
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
        || lower_path.contains("%2e")
        || lower_path.contains("%2f")
        || lower_path.contains("%5c")
    {
        return Err("GitHub release metadata contains an invalid download path.".to_owned());
    }
    Ok(())
}

fn checksum_for(manifest: &[u8], asset_name: &str) -> Result<String, String> {
    let manifest = std::str::from_utf8(manifest)
        .map_err(|error| format!("SHA256SUMS is not valid UTF-8: {error}"))?;
    let mut found = None;
    for line in manifest.lines() {
        let line = line.trim_end_matches('\r');
        let Some((hash, name)) = line.split_once("  ") else {
            continue;
        };
        let name = name.strip_prefix('*').unwrap_or(name);
        if name != asset_name {
            continue;
        }
        if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(format!(
                "SHA256SUMS contains an invalid hash for {asset_name}."
            ));
        }
        if found.is_some() {
            return Err(format!(
                "SHA256SUMS contains duplicate entries for {asset_name}."
            ));
        }
        found = Some(hash.to_ascii_lowercase());
    }
    found.ok_or_else(|| format!("SHA256SUMS does not include {asset_name}."))
}

fn download_asset(release: &Release, path: &Path) -> Result<(), String> {
    ensure_release_url(&release.archive_url)?;
    let response = download_request(&release.archive_url)
        .call()
        .map_err(|error| format!("Could not download {}: {error}", release.archive_name))?;
    let mut reader = response.into_reader().take(MAX_ARCHIVE_BYTES + 1);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let bytes = io::copy(&mut reader, &mut file)
        .map_err(|error| format!("Could not download {}: {error}", release.archive_name))?;
    if bytes > MAX_ARCHIVE_BYTES || bytes != release.archive_size {
        return Err(format!(
            "Downloaded size for {} does not match the release metadata.",
            release.archive_name
        ));
    }
    file.sync_all()
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut hash = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        let bytes = file
            .read(&mut buffer)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        if bytes == 0 {
            break;
        }
        hash.update(&buffer[..bytes]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn client_executable_name() -> &'static str {
    if cfg!(windows) {
        "horizon-client.exe"
    } else {
        "horizon-client"
    }
}

fn verified_existing_install(
    install_dir: &Path,
    executable: &Path,
    executable_name: &str,
) -> Result<PathBuf, String> {
    let checksum_path = install_dir.join(format!("{executable_name}.sha256"));
    let expected = fs::read_to_string(&checksum_path)
        .map_err(|error| format!("{}: {error}", checksum_path.display()))?;
    let actual = sha256_file(executable)?;
    if expected.trim() != actual {
        return Err(format!(
            "The existing client installation at {} failed its integrity check.",
            executable.display()
        ));
    }
    verify_client_binary(executable)?;
    Ok(executable.to_path_buf())
}

fn extract_client(archive_path: &Path, destination: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let archive_file = File::open(archive_path)
            .map_err(|error| format!("{}: {error}", archive_path.display()))?;
        let mut archive = zip::ZipArchive::new(archive_file)
            .map_err(|error| format!("Could not open the client ZIP: {error}"))?;
        let entry_name = "KNG-Client/horizon-client.exe";
        if archive
            .file_names()
            .filter(|name| *name == entry_name)
            .count()
            != 1
        {
            return Err(format!(
                "The client archive does not contain one {entry_name} file."
            ));
        }
        let mut entry = archive
            .by_name(entry_name)
            .map_err(|error| format!("Could not read {entry_name}: {error}"))?;
        if !entry.is_file()
            || entry
                .unix_mode()
                .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err("The client archive contains an invalid executable entry.".to_owned());
        }
        copy_client(&mut entry, destination)
    }
    #[cfg(target_os = "linux")]
    {
        let archive_file = File::open(archive_path)
            .map_err(|error| format!("{}: {error}", archive_path.display()))?;
        let decoder = GzDecoder::new(archive_file);
        let mut archive = tar::Archive::new(decoder);
        let entry_name = Path::new("Elyhorizon/horizon-client");
        let mut found = false;
        for entry in archive
            .entries()
            .map_err(|error| format!("Could not open the client archive: {error}"))?
        {
            let mut entry =
                entry.map_err(|error| format!("Could not read the client archive: {error}"))?;
            if entry.path().map_err(|error| error.to_string())?.as_ref() != entry_name {
                continue;
            }
            if found || !entry.header().entry_type().is_file() {
                return Err("The client archive contains an invalid executable entry.".to_owned());
            }
            found = true;
            copy_client(&mut entry, destination)?;
        }
        if found {
            Ok(())
        } else {
            Err("The client archive does not contain Elyhorizon/horizon-client.".to_owned())
        }
    }
    #[cfg(target_os = "macos")]
    {
        let archive_file = File::open(archive_path)
            .map_err(|error| format!("{}: {error}", archive_path.display()))?;
        let mut archive = zip::ZipArchive::new(archive_file)
            .map_err(|error| format!("Could not open the client ZIP: {error}"))?;
        let entry_name = "Elyhorizon.app/Contents/MacOS/horizon-client";
        if archive
            .file_names()
            .filter(|name| *name == entry_name)
            .count()
            != 1
        {
            return Err(format!(
                "The client archive does not contain one {entry_name} file."
            ));
        }
        let mut entry = archive
            .by_name(entry_name)
            .map_err(|error| format!("Could not read {entry_name}: {error}"))?;
        if !entry.is_file()
            || entry
                .unix_mode()
                .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err("The client archive contains an invalid executable entry.".to_owned());
        }
        copy_client(&mut entry, destination)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        let _ = (archive_path, destination);
        Err("Client updates are not supported on this platform.".to_owned())
    }
}

fn copy_client(reader: &mut impl Read, destination: &Path) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .map_err(|error| format!("{}: {error}", destination.display()))?;
    let bytes = io::copy(&mut reader.take(MAX_CLIENT_BYTES + 1), &mut file)
        .map_err(|error| format!("Could not extract the client executable: {error}"))?;
    if bytes == 0 {
        return Err("The client archive contains an empty executable.".to_owned());
    }
    if bytes > MAX_CLIENT_BYTES {
        return Err("The client executable exceeds the allowed size.".to_owned());
    }
    file.sync_all()
        .map_err(|error| format!("{}: {error}", destination.display()))
}

fn verify_client_binary(path: &Path) -> Result<(), String> {
    let mut file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut magic = [0; 4];
    file.read_exact(&mut magic)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    #[cfg(target_os = "windows")]
    let valid = &magic[..2] == b"MZ";
    #[cfg(target_os = "linux")]
    let valid = magic == *b"\x7fELF";
    #[cfg(target_os = "macos")]
    let valid = matches!(magic, [0xfe, 0xed, 0xfa, 0xcf] | [0xcf, 0xfa, 0xed, 0xfe]);
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    let valid = false;
    if valid {
        Ok(())
    } else {
        Err("The downloaded file is not a client executable for this platform.".to_owned())
    }
}

#[cfg(unix)]
fn set_executable_permissions(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let permissions = fs::Permissions::from_mode(0o755);
    fs::set_permissions(path, permissions)
        .map_err(|error| format!("Could not mark the client executable: {error}"))
}

#[cfg(not(unix))]
fn set_executable_permissions(_: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_king_client_release_tags_are_accepted() {
        assert_eq!(
            release_version("kng-client-v1.4.0-beta.2"),
            Some("1.4.0-beta.2".to_owned())
        );
        assert_eq!(release_version("v1.4.0"), None);
        assert_eq!(release_version("kng-client-v../client"), None);
    }

    #[test]
    fn checksum_manifest_requires_one_exact_matching_asset() {
        let valid = format!("{}  client.zip\n", "a".repeat(64));
        assert_eq!(
            checksum_for(valid.as_bytes(), "client.zip").unwrap(),
            "a".repeat(64)
        );
        assert!(checksum_for(valid.as_bytes(), "other.zip").is_err());

        let duplicate = format!("{valid}{valid}");
        assert!(checksum_for(duplicate.as_bytes(), "client.zip").is_err());
        assert!(checksum_for(b"not-a-hash  client.zip\n", "client.zip").is_err());
    }

    #[test]
    fn release_downloads_must_stay_on_the_repository_release_host() {
        assert!(ensure_release_url(
            "https://github.com/kiadkiad676767-lgtm/Elyhorizon/releases/download/kng-client-v1.0.0/client.zip"
        )
        .is_ok());
        assert!(ensure_release_url("https://example.com/client.zip").is_err());
        assert!(ensure_release_url(
            "https://github.com/kiadkiad676767-lgtm/Elyhorizon/releases/download/../../client.zip"
        )
        .is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_installer_extracts_only_the_expected_client_binary() {
        use flate2::{write::GzEncoder, Compression};

        let root = tempfile::tempdir().unwrap();
        let archive_path = root.path().join("client.tar.gz");
        let encoder = GzEncoder::new(File::create(&archive_path).unwrap(), Compression::default());
        let mut archive = tar::Builder::new(encoder);
        let contents = b"\x7fELF test client";
        let mut header = tar::Header::new_gnu();
        header.set_size(contents.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        archive
            .append_data(&mut header, "Elyhorizon/horizon-client", &contents[..])
            .unwrap();
        archive.finish().unwrap();
        archive.into_inner().unwrap().finish().unwrap();

        let executable = root.path().join("horizon-client");
        extract_client(&archive_path, &executable).unwrap();

        assert_eq!(fs::read(&executable).unwrap(), contents);
        verify_client_binary(&executable).unwrap();
    }
}
