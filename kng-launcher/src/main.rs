#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
slint::include_modules!();

mod updates;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{BufRead, Read, Write},
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
};

const MAX_EXTRAS_FILE_BYTES: u64 = 1024 * 1024;
const LAUNCHER_PVP_KEYS: [&str; 12] = [
    "hudKeys",
    "hudCps",
    "hudArmour",
    "hudEffects",
    "hudFps",
    "crosshair",
    "hudPing",
    "hudCoords",
    "hudCombo",
    "hudReach",
    "hudSpeed",
    "hudClock",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct LauncherConfig {
    player_name: String,
    ram_gb: i32,
    version: String,
    installed_client: Option<PathBuf>,
    installed_client_version: Option<String>,
    selected_edition: String,
    game_directory: String,
    minecraft_source_directory: String,
    prepared_resources_directory: String,
    equipped_cosmetic: String,
    mod_keystrokes: bool,
    mod_cps: bool,
    mod_armor: bool,
    mod_potions: bool,
    mod_crosshair: bool,
    mod_fps: bool,
    mod_ping: bool,
    mod_coords: bool,
    mod_combo: bool,
    mod_reach: bool,
    mod_speed: bool,
    mod_clock: bool,
    theme_index: i32,
    background_index: i32,
    dim_index: i32,
    start_index: i32,
    resolution_index: i32,
    fullscreen: bool,
    close_on_launch: bool,
    check_updates_on_start: bool,
    jvm_args: String,
    offline_profiles: Vec<String>,
    saved_servers: Vec<String>,
    selected_server: Option<String>,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            player_name: "Player".to_string(),
            ram_gb: 4,
            version: "26.3".to_string(),
            installed_client: None,
            installed_client_version: None,
            selected_edition: "Native Client".to_string(),
            game_directory: default_game_directory(),
            minecraft_source_directory: String::new(),
            prepared_resources_directory: PathBuf::from(default_game_directory())
                .join("resources")
                .to_string_lossy()
                .into_owned(),
            equipped_cosmetic: "Royal Cape".to_string(),
            mod_keystrokes: true,
            mod_cps: true,
            mod_armor: true,
            mod_potions: false,
            mod_crosshair: false,
            mod_fps: true,
            mod_ping: false,
            mod_coords: false,
            mod_combo: false,
            mod_reach: false,
            mod_speed: false,
            mod_clock: false,
            theme_index: 0,
            background_index: 0,
            dim_index: 1,
            start_index: 0,
            resolution_index: 0,
            fullscreen: false,
            close_on_launch: false,
            check_updates_on_start: true,
            jvm_args: String::new(),
            offline_profiles: vec!["Player".to_string()],
            saved_servers: Vec::new(),
            selected_server: None,
        }
    }
}

fn default_game_directory() -> String {
    if let Some(proj) = ProjectDirs::from("com", "KingClient", "KingClient") {
        proj.data_dir().join("game").to_string_lossy().to_string()
    } else {
        "./king-client-game".to_string()
    }
}

fn validate_prepared_resources(directory: &Path) -> Result<(), String> {
    if !directory.is_dir() {
        return Err(format!(
            "Prepared Horizon resources folder does not exist: {}",
            directory.display()
        ));
    }

    let manifest = directory.join("horizon-resources.json");
    let metadata = fs::metadata(&manifest)
        .map_err(|error| format!("Could not read {}: {error}", manifest.display()))?;
    if metadata.len() > 1024 * 1024 {
        return Err(format!(
            "{} exceeds the 1 MiB manifest limit.",
            manifest.display()
        ));
    }
    let contents = fs::read_to_string(&manifest)
        .map_err(|error| format!("Could not read {}: {error}", manifest.display()))?;
    let value: serde_json::Value = serde_json::from_str(&contents)
        .map_err(|error| format!("Invalid {}: {error}", manifest.display()))?;
    let version = value
        .get("minecraft")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("{} has no Minecraft version.", manifest.display()))?;
    if version != GAME_VERSION {
        return Err(format!(
            "Prepared resources are for Minecraft {version}, but this client needs {GAME_VERSION}."
        ));
    }
    Ok(())
}

fn launcher_directory() -> Result<PathBuf, String> {
    std::env::current_exe()
        .map_err(|error| format!("Could not locate the launcher: {error}"))?
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "Could not resolve the launcher folder.".to_owned())
}

fn report_prepare_status(weak: &slint::Weak<MainWindow>, text: String) {
    let weak = weak.clone();
    if let Err(error) = slint::invoke_from_event_loop(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_prepare_status(text.into());
        }
    }) {
        eprintln!("Could not update resource preparation status: {error}");
    }
}

fn prepare_resources(
    source_directory: &Path,
    output_directory: &Path,
    report: impl Fn(String),
) -> Result<(), String> {
    let source_directory = fs::canonicalize(source_directory).map_err(|error| {
        format!(
            "Could not open Minecraft Java game folder {}: {error}",
            source_directory.display()
        )
    })?;
    if !source_directory.is_dir() {
        return Err(format!(
            "Minecraft Java game folder is not a directory: {}",
            source_directory.display()
        ));
    }
    let output_directory = std::path::absolute(output_directory)
        .map_err(|error| format!("Could not resolve Horizon resources folder: {error}"))?;
    let output_directory = if output_directory.exists() {
        fs::canonicalize(&output_directory).map_err(|error| {
            format!(
                "Could not open Horizon resources folder {}: {error}",
                output_directory.display()
            )
        })?
    } else {
        output_directory
    };
    if output_directory.starts_with(&source_directory) {
        return Err(
            "Prepared resources must be outside the selected Minecraft Java folder.".into(),
        );
    }
    let root = launcher_directory()?;
    let preparer = root.join(if cfg!(windows) {
        "horizon-prepare.exe"
    } else {
        "horizon-prepare"
    });
    if !preparer.is_file() {
        return Err(format!(
            "The bundled Horizon resource preparer is missing: {}",
            preparer.display()
        ));
    }
    let java_home = root.join("runtime");
    let java = java_home
        .join("bin")
        .join(if cfg!(windows) { "java.exe" } else { "java" });
    let javac = java_home
        .join("bin")
        .join(if cfg!(windows) { "javac.exe" } else { "javac" });
    if !java.is_file() || !javac.is_file() {
        return Err(format!(
            "The bundled Java 25 preparation runtime is incomplete in {}.",
            java_home.display()
        ));
    }
    let mut child = Command::new(&preparer)
        .arg("--prepare")
        .arg("--complete")
        .arg("--client-as-server")
        .arg("--minecraft-dir")
        .arg(&source_directory)
        .arg("--root")
        .arg(&root)
        .arg("--output")
        .arg(&output_directory)
        .arg("--java-home")
        .arg(&java_home)
        .arg("--progress")
        .arg("json")
        .current_dir(&root)
        .env("JAVA_HOME", &java_home)
        .env_remove("HORIZON_SERVER_JAR")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not start Horizon resource preparation: {error}"))?;

    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "Could not capture Horizon preparer errors.".to_owned())?;
    let stderr_reader = std::thread::spawn(move || {
        let mut text = String::new();
        std::io::BufReader::new(stderr).read_to_string(&mut text)?;
        Ok::<_, std::io::Error>(text)
    });
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Could not capture Horizon preparer progress.".to_owned())?;
    let mut preparer_error = None;
    for line in std::io::BufReader::new(stdout).lines() {
        let line = line.map_err(|error| format!("Could not read preparer progress: {error}"))?;
        if let Ok(progress) = serde_json::from_str::<serde_json::Value>(&line) {
            if let Some(message) = progress.get("message").and_then(serde_json::Value::as_str) {
                report(message.to_owned());
            } else if let Some(fraction) =
                progress.get("fraction").and_then(serde_json::Value::as_f64)
            {
                report(format!(
                    "Preparing Horizon resources: {:.0}%",
                    fraction.clamp(0.0, 1.0) * 100.0
                ));
            } else if let Some(error) = progress.get("error").and_then(serde_json::Value::as_str) {
                preparer_error = Some(error.to_owned());
                report(error.to_owned());
            }
        } else if !line.is_empty() {
            report(line);
        }
    }
    let status = child
        .wait()
        .map_err(|error| format!("Could not wait for Horizon preparation: {error}"))?;
    let stderr = stderr_reader
        .join()
        .map_err(|_| "Horizon preparer error reader failed.".to_owned())?
        .map_err(|error| format!("Could not read Horizon preparer errors: {error}"))?;
    if !status.success() {
        let details = preparer_error
            .or_else(|| (!stderr.trim().is_empty()).then(|| stderr.trim().to_owned()))
            .unwrap_or_else(|| format!("Process exited with {status}."));
        return Err(format!("Horizon resource preparation failed: {details}"));
    }
    validate_prepared_resources(&output_directory)
}

fn config_path() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("com", "KingClient", "KingClient") {
        proj.config_dir().join("launcher.json")
    } else {
        PathBuf::from("launcher.json")
    }
}

fn load_config() -> Result<LauncherConfig, String> {
    load_config_from(&config_path()).map(|config| {
        let bundled_client = std::env::current_exe()
            .ok()
            .and_then(|executable| executable.parent().map(Path::to_path_buf))
            .map(|directory| {
                directory.join(if cfg!(windows) {
                    "horizon-client.exe"
                } else {
                    "horizon-client"
                })
            })
            .filter(|executable| executable.is_file());
        with_bundled_client(config, bundled_client)
    })
}

fn with_bundled_client(
    mut config: LauncherConfig,
    bundled_client: Option<PathBuf>,
) -> LauncherConfig {
    if config
        .installed_client
        .as_ref()
        .is_none_or(|executable| !executable.is_file())
    {
        if let Some(executable) = bundled_client.filter(|path| path.is_file()) {
            config.installed_client = Some(executable);
            config.installed_client_version = Some(GAME_VERSION.to_owned());
        }
    }
    config
}

fn load_config_from(path: &Path) -> Result<LauncherConfig, String> {
    match fs::read_to_string(path) {
        Ok(contents) => serde_json::from_str(&contents)
            .map_err(|error| format!("Could not parse {}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(LauncherConfig::default()),
        Err(error) => Err(format!("Could not read {}: {error}", path.display())),
    }
}

fn save_config(config: &LauncherConfig) -> Result<(), String> {
    let path = config_path();
    let parent = path
        .parent()
        .ok_or_else(|| "Could not resolve the configuration directory".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format!("Could not create config directory: {e}"))?;
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Could not serialize settings: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Could not save settings: {e}"))
}

trait LaunchBackend {
    fn launch(&self, config: &LauncherConfig) -> Result<(), String>;
}

struct NativeClientBackend;

fn validate_offline_player_name(player_name: &str) -> Result<(), String> {
    if player_name.is_empty()
        || player_name.len() > 16
        || !player_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(
            "Offline player names must be 1–16 letters, numbers, or underscores.".to_owned(),
        );
    }
    Ok(())
}

fn validate_server_address(address: &str) -> Result<(), String> {
    let address = address.trim();
    if address.is_empty() || address.len() > 255 || address.bytes().any(|b| b.is_ascii_whitespace())
    {
        return Err("Enter a server address without spaces (up to 255 characters).".to_owned());
    }

    let (host, port, ipv6) = if let Some(rest) = address.strip_prefix('[') {
        let (host, suffix) = rest
            .split_once(']')
            .ok_or_else(|| "IPv6 addresses must be enclosed in brackets.".to_owned())?;
        host.parse::<std::net::Ipv6Addr>()
            .map_err(|_| "Enter a valid IPv6 address in brackets.".to_owned())?;
        let port = if suffix.is_empty() {
            None
        } else {
            Some(
                suffix
                    .strip_prefix(':')
                    .ok_or_else(|| "Expected :port after the IPv6 address.".to_owned())?,
            )
        };
        (host, port, true)
    } else {
        let mut parts = address.split(':');
        let host = parts.next().unwrap_or_default();
        let port = parts.next();
        if parts.next().is_some() {
            return Err("IPv6 addresses must be enclosed in brackets.".to_owned());
        }
        (host, port, false)
    };

    if !ipv6
        && (host.is_empty()
            || !host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
            || host.starts_with('.')
            || host.ends_with('.')
            || host.contains("..")
            || host.starts_with('-')
            || host.ends_with('-'))
    {
        return Err("Enter a valid host name, IPv4 address, or bracketed IPv6 address.".to_owned());
    }
    if let Some(port) = port {
        port.parse::<u16>()
            .ok()
            .filter(|port| *port != 0)
            .ok_or_else(|| "Server port must be a number from 1 to 65535.".to_owned())?;
    }
    Ok(())
}

fn merge_launcher_pvp_settings(existing: &str, config: &LauncherConfig) -> String {
    let values = [
        ("hudKeys", config.mod_keystrokes),
        ("hudCps", config.mod_cps),
        ("hudArmour", config.mod_armor),
        ("hudEffects", config.mod_potions),
        ("hudFps", config.mod_fps),
        ("crosshair", config.mod_crosshair),
        ("hudPing", config.mod_ping),
        ("hudCoords", config.mod_coords),
        ("hudCombo", config.mod_combo),
        ("hudReach", config.mod_reach),
        ("hudSpeed", config.mod_speed),
        ("hudClock", config.mod_clock),
    ];
    let mut merged = String::with_capacity(existing.len() + values.len() * 16);
    for line in existing.lines() {
        let is_launcher_key = line
            .split_once(':')
            .is_some_and(|(key, _)| LAUNCHER_PVP_KEYS.contains(&key.trim()));
        if !is_launcher_key {
            merged.push_str(line);
            merged.push('\n');
        }
    }
    for (key, enabled) in values {
        merged.push_str(key);
        merged.push(':');
        merged.push_str(if enabled { "true\n" } else { "false\n" });
    }
    merged
}

fn sync_launcher_pvp_settings(
    game_directory: &Path,
    config: &LauncherConfig,
) -> Result<(), String> {
    let path = game_directory.join("horizon-extras.txt");
    let existing = match fs::File::open(&path) {
        Ok(file) => {
            let size = file
                .metadata()
                .map_err(|error| format!("Could not inspect {}: {error}", path.display()))?
                .len();
            if size > MAX_EXTRAS_FILE_BYTES {
                return Err(format!(
                    "{} exceeds the {} byte limit.",
                    path.display(),
                    MAX_EXTRAS_FILE_BYTES
                ));
            }
            let mut bytes = Vec::with_capacity(size as usize);
            file.take(MAX_EXTRAS_FILE_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            if bytes.len() as u64 > MAX_EXTRAS_FILE_BYTES {
                return Err(format!(
                    "{} exceeds the {} byte limit.",
                    path.display(),
                    MAX_EXTRAS_FILE_BYTES
                ));
            }
            String::from_utf8(bytes)
                .map_err(|error| format!("{} is not valid UTF-8: {error}", path.display()))?
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("Could not read {}: {error}", path.display())),
    };
    let merged = merge_launcher_pvp_settings(&existing, config);
    if merged == existing {
        return Ok(());
    }
    let mut temporary = tempfile::Builder::new()
        .prefix("king-client-settings-")
        .tempfile_in(game_directory)
        .map_err(|error| format!("Could not stage {}: {error}", path.display()))?;
    temporary
        .write_all(merged.as_bytes())
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|error| format!("Could not sync {}: {error}", path.display()))?;
    temporary
        .persist(&path)
        .map_err(|error| format!("Could not update {}: {}", path.display(), error.error))?;
    Ok(())
}

impl LaunchBackend for NativeClientBackend {
    fn launch(&self, config: &LauncherConfig) -> Result<(), String> {
        if config.selected_edition != "Native Client" {
            return Err(
                "The uploaded launcher supports the native client; Java Edition launching is not integrated."
                    .to_owned(),
            );
        }
        let executable = config
            .installed_client
            .as_ref()
            .ok_or_else(|| "Install the native client from Updates before launching.".to_owned())?;
        if !executable.is_file() {
            return Err(format!(
                "The installed client executable is missing: {}",
                executable.display()
            ));
        }
        let game_directory = PathBuf::from(&config.game_directory);
        fs::create_dir_all(&game_directory).map_err(|error| {
            format!(
                "Could not create game folder {}: {error}",
                game_directory.display()
            )
        })?;
        if !game_directory.is_dir() {
            return Err(format!(
                "The selected game folder is not a directory: {}",
                game_directory.display()
            ));
        }
        let player_name = config.player_name.trim();
        validate_offline_player_name(player_name)?;
        let resources_directory = PathBuf::from(&config.prepared_resources_directory);
        validate_prepared_resources(&resources_directory)?;
        sync_launcher_pvp_settings(&game_directory, config)?;
        let mut command = Command::new(executable);
        command
            .arg("--game-dir")
            .arg(&game_directory)
            .arg("--resources")
            .arg(&resources_directory)
            .arg("--name")
            .arg(player_name)
            .current_dir(&game_directory);
        if let Some(server) = config
            .selected_server
            .as_deref()
            .filter(|server| !server.is_empty())
        {
            validate_server_address(server)?;
            command.arg("--server").arg(server);
        }
        if config.fullscreen {
            command.arg("--fullscreen");
        }
        command
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("Could not start the native client: {error}"))
    }
}

const GAME_VERSION: &str = "26.3";

fn set_accent(ui: &MainWindow, index: i32) {
    let (r, g, b) = [
        (249, 193, 43),
        (52, 211, 121),
        (77, 208, 225),
        (244, 91, 79),
        (179, 136, 255),
    ][index.clamp(0, 4) as usize];
    ui.global::<Theme>()
        .set_accent(slint::Color::from_rgb_u8(r, g, b));
}

fn server_model(servers: &[String]) -> slint::ModelRc<slint::SharedString> {
    slint::ModelRc::new(slint::VecModel::from(
        servers
            .iter()
            .cloned()
            .map(Into::into)
            .collect::<Vec<slint::SharedString>>(),
    ))
}

fn apply(ui: &MainWindow, c: &LauncherConfig) {
    ui.set_player_name(c.player_name.clone().into());
    ui.set_ram_gb(c.ram_gb.clamp(2, 32));
    ui.set_client_version(
        c.installed_client_version
            .clone()
            .unwrap_or_default()
            .into(),
    );
    ui.set_selected_edition(c.selected_edition.clone().into());
    ui.set_game_directory(c.game_directory.clone().into());
    ui.set_minecraft_source_directory(c.minecraft_source_directory.clone().into());
    ui.set_prepared_resources_directory(c.prepared_resources_directory.clone().into());
    ui.set_server_address(c.selected_server.clone().unwrap_or_default().into());
    ui.set_saved_servers(server_model(&c.saved_servers));
    ui.set_equipped_cosmetic(c.equipped_cosmetic.clone().into());
    ui.set_theme_index(c.theme_index);
    ui.set_background_index(c.background_index);
    ui.set_dim_index(c.dim_index);
    ui.set_start_index(c.start_index);
    ui.set_resolution_index(c.resolution_index);
    ui.set_fullscreen(c.fullscreen);
    ui.set_close_on_launch(c.close_on_launch);
    ui.set_check_updates_on_start(c.check_updates_on_start);
    ui.set_jvm_args(c.jvm_args.clone().into());
    ui.set_mod_keystrokes(c.mod_keystrokes);
    ui.set_mod_cps(c.mod_cps);
    ui.set_mod_armor(c.mod_armor);
    ui.set_mod_potions(c.mod_potions);
    ui.set_mod_crosshair(c.mod_crosshair);
    ui.set_mod_fps(c.mod_fps);
    ui.set_mod_ping(c.mod_ping);
    ui.set_mod_coords(c.mod_coords);
    ui.set_mod_combo(c.mod_combo);
    ui.set_mod_reach(c.mod_reach);
    ui.set_mod_speed(c.mod_speed);
    ui.set_mod_clock(c.mod_clock);
    set_accent(ui, c.theme_index);
}

mod install;

fn launch_native_ui(ui: &MainWindow, config: &LauncherConfig) {
    match NativeClientBackend.launch(config) {
        Ok(()) => {
            ui.set_status_message("Native client process started.".into());
            if config.close_on_launch {
                let _ = slint::quit_event_loop();
            }
        }
        Err(error) => ui.set_status_message(error.into()),
    }
}

fn resources_output_for(source: &Path, wanted: &str) -> PathBuf {
    let wanted = PathBuf::from(wanted);
    let usable = !wanted.as_os_str().is_empty()
        && !wanted.starts_with(source)
        && wanted != source;
    if usable {
        return wanted;
    }
    match ProjectDirs::from("com", "KingClient", "KingClient") {
        Some(proj) => proj.data_dir().join("resources"),
        None => source.parent().unwrap_or(source).join("resources"),
    }
}

fn prepare_then_launch(weak: slint::Weak<MainWindow>, config: LauncherConfig) {
    let output = PathBuf::from(&config.prepared_resources_directory);
    if validate_prepared_resources(&output).is_ok() {
        if let Some(ui) = weak.upgrade() {
            launch_native_ui(&ui, &config);
        }
        return;
    }
    if let Some(ui) = weak.upgrade() {
        ui.set_prepare_busy(true);
        ui.set_install_busy(true);
        ui.set_install_can_cancel(false);
        ui.set_install_progress(0.0);
        ui.set_install_status("Preparing Horizon resources…".into());
        ui.set_status_message("Preparing Horizon resources from your downloaded game files…".into());
    }
    let source = PathBuf::from(&config.minecraft_source_directory);
    let weak_thread = weak.clone();
    let weak_report = weak.clone();
    let _ = std::thread::Builder::new()
        .name("horizon-prepare".into())
        .spawn(move || {
            let result = prepare_resources(&source, &output, |message| {
                report_prepare_status(&weak_report, message.clone());
                if weak_report.upgrade().is_some() {
                    let weak_ui = weak_report.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak_ui.upgrade() {
                            ui.set_install_status(message.into());
                        }
                    });
                }
            });
            let weak_done = weak_thread.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak_done.upgrade() {
                    ui.set_prepare_busy(false);
                    ui.set_install_busy(false);
                    match result {
                        Ok(()) => {
                            ui.set_prepare_status("Resources prepared and ready to launch.".into());
                            launch_native_ui(&ui, &config);
                        }
                        Err(error) => {
                            ui.set_prepare_status(format!("Preparation failed: {error}").into());
                            ui.set_status_message("Could not prepare Horizon resources.".into());
                        }
                    }
                }
            });
        });
}

fn main() {
    let (config, config_error) = match load_config() {
        Ok(config) => (config, None),
        Err(error) => (LauncherConfig::default(), Some(error)),
    };
    let ui = MainWindow::new().unwrap_or_else(|error| {
        eprintln!("Could not create KING CLIENT window: {error}");
        process::exit(1);
    });

    apply(&ui, &config);
    ui.set_active_page(
        ["home", "mods", "settings"][config.start_index.clamp(0, 2) as usize].into(),
    );
    ui.on_theme_changed({
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                set_accent(&ui, ui.get_theme_index());
            }
        }
    });
    ui.on_reset_settings({
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                let old = match load_config() {
                    Ok(config) => config,
                    Err(error) => {
                        ui.set_status_message(format!("Settings load failed: {error}").into());
                        return;
                    }
                };
                let fresh = LauncherConfig {
                    player_name: old.player_name,
                    offline_profiles: old.offline_profiles,
                    ..Default::default()
                };
                apply(&ui, &fresh);
                ui.invoke_save_settings();
            }
        }
    });
    ui.set_status_message(
        config_error
            .map(|error| format!("Settings load failed: {error}"))
            .unwrap_or_else(|| {
                if config.installed_client.is_some() {
                    "Client installed. Check for updates before playing.".to_owned()
                } else {
                    "Install the native client from your repository to play.".to_owned()
                }
            })
            .into(),
    );
    ui.set_update_status(
        if config.check_updates_on_start {
            "Checking your GitHub repository…"
        } else {
            "Automatic update checks are off. Check manually in Settings."
        }
        .into(),
    );
    let latest_release = std::sync::Arc::new(std::sync::Mutex::new(None::<updates::Release>));

    ui.on_check_updates({
        let weak = ui.as_weak();
        let latest_release = latest_release.clone();
        move || {
            let Some(ui) = weak.upgrade() else { return };
            if ui.get_update_busy() {
                return;
            }
            ui.set_update_busy(true);
            ui.set_update_available(false);
            ui.set_update_button_label("CHECK UPDATES".into());
            ui.set_update_status("Checking the latest King Client release…".into());
            ui.set_status_message("Checking your GitHub repository…".into());
            let weak = ui.as_weak();
            let latest_release = latest_release.clone();
            std::thread::spawn(move || {
                let result = updates::check_latest();
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = weak.upgrade() else { return };
                    ui.set_update_busy(false);
                    match result {
                        Ok(Some(release)) => {
                            let installed = ui.get_client_version().to_string();
                            if installed == release.version {
                                ui.set_update_status(
                                    format!("Client version {} is current.", release.version)
                                        .into(),
                                );
                                ui.set_status_message("Your client is up to date.".into());
                                if let Ok(mut latest) = latest_release.lock() {
                                    *latest = None;
                                }
                            } else {
                                ui.set_update_status(
                                    format!("Version {} is available.", release.version).into(),
                                );
                                ui.set_status_message("A King Client update is available.".into());
                                ui.set_update_available(true);
                                ui.set_update_button_label("INSTALL UPDATE".into());
                                if let Ok(mut latest) = latest_release.lock() {
                                    *latest = Some(release);
                                }
                            }
                        }
                        Ok(None) => {
                            ui.set_update_status(
                                "No published King Client release was found in your repository."
                                    .into(),
                            );
                            ui.set_status_message("No client release is available yet.".into());
                            if let Ok(mut latest) = latest_release.lock() {
                                *latest = None;
                            }
                        }
                        Err(error) => {
                            ui.set_update_status(format!("Update check failed: {error}").into());
                            ui.set_status_message("Could not check for client updates.".into());
                            if let Ok(mut latest) = latest_release.lock() {
                                *latest = None;
                            }
                        }
                    }
                });
            });
        }
    });

    ui.on_install_update({
        let weak = ui.as_weak();
        let latest_release = latest_release.clone();
        move || {
            let Some(ui) = weak.upgrade() else { return };
            if ui.get_update_busy() {
                return;
            }
            let release = latest_release
                .lock()
                .ok()
                .and_then(|latest| latest.clone());
            let Some(release) = release else {
                ui.set_update_status("Check for updates before installing.".into());
                return;
            };
            ui.set_update_busy(true);
            ui.set_update_available(false);
            ui.set_update_status(format!("Downloading version {}…", release.version).into());
            ui.set_status_message("Downloading and verifying the client package…".into());
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                let version = release.version.clone();
                let result = updates::install_release(release);
                let _ = slint::invoke_from_event_loop(move || {
                    let Some(ui) = weak.upgrade() else { return };
                    ui.set_update_busy(false);
                    match result {
                        Ok(executable) => {
                            let mut config = match load_config() {
                                Ok(config) => config,
                                Err(error) => {
                                    ui.set_update_status(
                                        format!(
                                            "Client installed, but settings could not be loaded: {error}"
                                        )
                                        .into(),
                                    );
                                    ui.set_status_message(
                                        "Could not select the installed client.".into(),
                                    );
                                    return;
                                }
                            };
                            config.installed_client = Some(executable);
                            config.installed_client_version = Some(version.clone());
                            match save_config(&config) {
                                Ok(()) => {
                                    ui.set_client_version(version.clone().into());
                                    ui.set_update_status(
                                        format!("Version {version} installed and ready.").into(),
                                    );
                                    ui.set_status_message(
                                        "Client installed. Select PLAY to launch.".into(),
                                    );
                                    ui.set_update_button_label("CHECK UPDATES".into());
                                }
                                Err(error) => {
                                    ui.set_update_status(
                                        format!("Client installed, but settings could not be saved: {error}")
                                            .into(),
                                    );
                                    ui.set_status_message(
                                        "Could not save the selected client executable.".into(),
                                    );
                                }
                            }
                        }
                        Err(error) => {
                            ui.set_update_status(format!("Install failed: {error}").into());
                            ui.set_status_message("Client installation failed.".into());
                        }
                    }
                });
            });
        }
    });

    let weak = ui.as_weak();
    ui.on_save_settings({
        let weak = weak.clone();
        move || {
            if let Some(ui) = weak.upgrade() {
                let mut current = match load_config() {
                    Ok(config) => config,
                    Err(error) => {
                        ui.set_status_message(format!("Settings load failed: {error}").into());
                        return;
                    }
                };
                current.player_name = ui.get_player_name().to_string().trim().to_string();
                if current.player_name.is_empty() {
                    current.player_name = "Player".to_string();
                }
                current.ram_gb = ui.get_ram_gb().clamp(2, 32);
                current.version = GAME_VERSION.to_string();
                current.selected_edition = ui.get_selected_edition().to_string();
                current.game_directory = ui.get_game_directory().to_string();
                current.minecraft_source_directory =
                    ui.get_minecraft_source_directory().to_string();
                current.prepared_resources_directory =
                    ui.get_prepared_resources_directory().to_string();
                current.equipped_cosmetic = ui.get_equipped_cosmetic().to_string();
                current.mod_keystrokes = ui.get_mod_keystrokes();
                current.mod_cps = ui.get_mod_cps();
                current.mod_armor = ui.get_mod_armor();
                current.mod_potions = ui.get_mod_potions();
                current.mod_crosshair = ui.get_mod_crosshair();
                current.mod_fps = ui.get_mod_fps();
                current.mod_ping = ui.get_mod_ping();
                current.mod_coords = ui.get_mod_coords();
                current.mod_combo = ui.get_mod_combo();
                current.mod_reach = ui.get_mod_reach();
                current.mod_speed = ui.get_mod_speed();
                current.mod_clock = ui.get_mod_clock();
                current.theme_index = ui.get_theme_index();
                current.background_index = ui.get_background_index();
                current.dim_index = ui.get_dim_index();
                current.start_index = ui.get_start_index();
                current.resolution_index = ui.get_resolution_index();
                current.fullscreen = ui.get_fullscreen();
                current.close_on_launch = ui.get_close_on_launch();
                current.check_updates_on_start = ui.get_check_updates_on_start();
                current.jvm_args = ui.get_jvm_args().to_string();

                match save_config(&current) {
                    Ok(()) => ui.set_status_message("Settings saved".into()),
                    Err(error) => ui.set_status_message(format!("Save failed: {error}").into()),
                }
            }
        }
    });

    ui.on_browse_minecraft_directory({
        let weak = ui.as_weak();
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut dialog =
                rfd::FileDialog::new().set_title("Select your Minecraft Java game folder");
            let current = ui.get_minecraft_source_directory().to_string();
            if Path::new(&current).is_dir() {
                dialog = dialog.set_directory(current);
            }
            if let Some(directory) = dialog.pick_folder() {
                ui.set_minecraft_source_directory(directory.display().to_string().into());
                ui.invoke_save_settings();
            }
        }
    });

    ui.on_browse_resources_directory({
        let weak = ui.as_weak();
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut dialog =
                rfd::FileDialog::new().set_title("Select the Horizon resources output folder");
            let current = ui.get_prepared_resources_directory().to_string();
            if Path::new(&current).is_dir() {
                dialog = dialog.set_directory(current);
            }
            if let Some(directory) = dialog.pick_folder() {
                ui.set_prepared_resources_directory(directory.display().to_string().into());
                ui.invoke_save_settings();
            }
        }
    });

    ui.on_prepare_resources({
        let weak = ui.as_weak();
        move || {
            let Some(ui) = weak.upgrade() else { return };
            if ui.get_prepare_busy() {
                return;
            }
            let source = PathBuf::from(ui.get_minecraft_source_directory().to_string());
            let output = PathBuf::from(ui.get_prepared_resources_directory().to_string());
            if source.as_os_str().is_empty() {
                ui.set_prepare_status("Select the Minecraft Java game folder first.".into());
                return;
            }
            if output.as_os_str().is_empty() {
                ui.set_prepare_status("Select a Horizon resources output folder first.".into());
                return;
            }
            let mut config = match load_config() {
                Ok(config) => config,
                Err(error) => {
                    ui.set_prepare_status(format!("Could not load settings: {error}").into());
                    return;
                }
            };
            config.minecraft_source_directory = source.to_string_lossy().into_owned();
            config.prepared_resources_directory = output.to_string_lossy().into_owned();
            if let Err(error) = save_config(&config) {
                ui.set_prepare_status(
                    format!("Could not save preparation settings: {error}").into(),
                );
                return;
            }
            ui.set_prepare_busy(true);
            ui.set_prepare_status("Starting local Minecraft resource preparation…".into());
            ui.set_status_message("Preparing Horizon resources from your local game files…".into());
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                let result = prepare_resources(&source, &output, |message| {
                    report_prepare_status(&weak, message);
                });
                let weak = weak.clone();
                if let Err(error) = slint::invoke_from_event_loop(move || {
                    let Some(ui) = weak.upgrade() else { return };
                    ui.set_prepare_busy(false);
                    match result {
                        Ok(()) => {
                            ui.set_prepare_status("Resources prepared and ready to launch.".into());
                            ui.set_status_message(
                                "Horizon resources are ready. Select PLAY.".into(),
                            );
                        }
                        Err(error) => {
                            ui.set_prepare_status(format!("Preparation failed: {error}").into());
                            ui.set_status_message("Could not prepare Horizon resources.".into());
                        }
                    }
                }) {
                    eprintln!("Could not show resource preparation result: {error}");
                }
            });
        }
    });

    let weak = ui.as_weak();
    ui.on_create_offline_profile({
        let weak = weak.clone();
        move || {
            if let Some(ui) = weak.upgrade() {
                let mut current = match load_config() {
                    Ok(config) => config,
                    Err(error) => {
                        ui.set_status_message(format!("Settings load failed: {error}").into());
                        return;
                    }
                };
                let name = ui.get_player_name().to_string().trim().to_string();
                if let Err(error) = validate_offline_player_name(&name) {
                    ui.set_status_message(error.into());
                    return;
                }
                if !current
                    .offline_profiles
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(&name))
                {
                    current.offline_profiles.push(name.clone());
                }
                current.player_name = name.clone();
                current.ram_gb = ui.get_ram_gb().clamp(2, 32);
                current.version = GAME_VERSION.to_string();
                current.selected_edition = ui.get_selected_edition().to_string();
                current.game_directory = ui.get_game_directory().to_string();
                current.minecraft_source_directory =
                    ui.get_minecraft_source_directory().to_string();
                current.prepared_resources_directory =
                    ui.get_prepared_resources_directory().to_string();
                current.equipped_cosmetic = ui.get_equipped_cosmetic().to_string();
                if let Err(error) = save_config(&current) {
                    ui.set_status_message(format!("Profile save failed: {error}").into());
                } else {
                    ui.set_status_message(format!("Offline profile ready: {name}").into());
                }
            }
        }
    });

    ui.on_add_server({
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                let address = ui.get_server_address().to_string().trim().to_owned();
                if let Err(error) = validate_server_address(&address) {
                    ui.set_status_message(error.into());
                    return;
                }
                let mut current = match load_config() {
                    Ok(config) => config,
                    Err(error) => {
                        ui.set_status_message(format!("Settings load failed: {error}").into());
                        return;
                    }
                };
                if current
                    .saved_servers
                    .iter()
                    .any(|saved| saved.eq_ignore_ascii_case(&address))
                {
                    ui.set_status_message("That server is already saved.".into());
                    return;
                }
                if current.saved_servers.len() >= 20 {
                    ui.set_status_message("The server list is full (20 maximum).".into());
                    return;
                }
                current.saved_servers.push(address.clone());
                current.selected_server = Some(address.clone());
                if let Err(error) = save_config(&current) {
                    ui.set_status_message(format!("Server save failed: {error}").into());
                    return;
                }
                ui.set_saved_servers(server_model(&current.saved_servers));
                ui.set_status_message(format!("Saved server: {address}").into());
            }
        }
    });

    ui.on_remove_server({
        let weak = ui.as_weak();
        move |server| {
            if let Some(ui) = weak.upgrade() {
                let mut current = match load_config() {
                    Ok(config) => config,
                    Err(error) => {
                        ui.set_status_message(format!("Settings load failed: {error}").into());
                        return;
                    }
                };
                let server = server.to_string();
                let previous_len = current.saved_servers.len();
                current
                    .saved_servers
                    .retain(|saved| !saved.eq_ignore_ascii_case(&server));
                if current.saved_servers.len() == previous_len {
                    ui.set_status_message("That saved server no longer exists.".into());
                    return;
                }
                if current
                    .selected_server
                    .as_deref()
                    .is_some_and(|selected| selected.eq_ignore_ascii_case(&server))
                {
                    current.selected_server = None;
                }
                if let Err(error) = save_config(&current) {
                    ui.set_status_message(format!("Server removal failed: {error}").into());
                    return;
                }
                ui.set_saved_servers(server_model(&current.saved_servers));
                ui.set_status_message(format!("Removed server: {server}").into());
            }
        }
    });

    let weak = ui.as_weak();
    ui.on_equip_cosmetic({
        let weak = weak.clone();
        move |cosmetic| {
            if let Some(ui) = weak.upgrade() {
                ui.set_equipped_cosmetic(cosmetic.clone());
                let mut current = match load_config() {
                    Ok(config) => config,
                    Err(error) => {
                        ui.set_status_message(format!("Settings load failed: {error}").into());
                        return;
                    }
                };
                current.equipped_cosmetic = cosmetic.to_string();
                if let Err(error) = save_config(&current) {
                    ui.set_status_message(format!("Cosmetic save failed: {error}").into());
                } else {
                    ui.set_status_message(format!("Equipped: {}", cosmetic).into());
                }
            }
        }
    });

    let install_handle: std::rc::Rc<std::cell::RefCell<Option<install::InstallHandle>>> =
        std::rc::Rc::new(std::cell::RefCell::new(None));
    ui.on_cancel_install({
        let slot = install_handle.clone();
        move || {
            if let Some(handle) = slot.borrow().as_ref() {
                handle.cancel();
            }
        }
    });

    let weak = ui.as_weak();
    ui.on_launch_requested({
        let weak = weak.clone();
        let slot = install_handle.clone();
        move || {
            if let Some(ui) = weak.upgrade() {
                if ui.get_install_busy() {
                    return;
                }
                let mut current = match load_config() {
                    Ok(config) => config,
                    Err(error) => {
                        ui.set_status_message(format!("Settings load failed: {error}").into());
                        return;
                    }
                };
                current.player_name = ui.get_player_name().to_string();
                current.ram_gb = ui.get_ram_gb().clamp(2, 32);
                current.version = GAME_VERSION.to_string();
                current.selected_edition = ui.get_selected_edition().to_string();
                current.game_directory = ui.get_game_directory().to_string();
                current.minecraft_source_directory =
                    ui.get_minecraft_source_directory().to_string();
                current.prepared_resources_directory =
                    ui.get_prepared_resources_directory().to_string();
                current.selected_server = match ui.get_server_address().to_string().trim() {
                    "" => None,
                    address => Some(address.to_owned()),
                };
                current.equipped_cosmetic = ui.get_equipped_cosmetic().to_string();
                current.mod_keystrokes = ui.get_mod_keystrokes();
                current.mod_cps = ui.get_mod_cps();
                current.mod_armor = ui.get_mod_armor();
                current.mod_potions = ui.get_mod_potions();
                current.mod_crosshair = ui.get_mod_crosshair();
                current.mod_fps = ui.get_mod_fps();
                current.mod_ping = ui.get_mod_ping();
                current.mod_coords = ui.get_mod_coords();
                current.mod_combo = ui.get_mod_combo();
                current.mod_reach = ui.get_mod_reach();
                current.mod_speed = ui.get_mod_speed();
                current.mod_clock = ui.get_mod_clock();

                // Install Minecraft 26.3 into the chosen Java folder, or the King game folder.
                let source = if current.minecraft_source_directory.trim().is_empty() {
                    PathBuf::from(&current.game_directory)
                } else {
                    PathBuf::from(&current.minecraft_source_directory)
                };
                current.minecraft_source_directory = source.to_string_lossy().into_owned();
                ui.set_minecraft_source_directory(current.minecraft_source_directory.clone().into());
                let output =
                    resources_output_for(&source, &current.prepared_resources_directory);
                current.prepared_resources_directory = output.to_string_lossy().into_owned();
                ui.set_prepared_resources_directory(
                    current.prepared_resources_directory.clone().into(),
                );
                if let Err(error) = save_config(&current) {
                    ui.set_status_message(format!("Could not save settings: {error}").into());
                    return;
                }

                if install::is_installed(&source) {
                    prepare_then_launch(weak.clone(), current);
                    return;
                }

                ui.set_install_busy(true);
                ui.set_install_can_cancel(true);
                ui.set_install_progress(0.0);
                ui.set_install_status(
                    format!("Minecraft {} is not installed. Downloading from Mojang…", install::VERSION)
                        .into(),
                );
                ui.set_status_message("Installing Minecraft 26.3 from Mojang…".into());

                let weak_state = weak.clone();
                let on_state = move |state: install::InstallState| {
                    let weak = weak_state.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak.upgrade() {
                            ui.set_install_status(state.message.into());
                            if let Some(p) = state.progress {
                                let fraction = if p.bytes_total > 0 {
                                    p.bytes_done as f32 / p.bytes_total as f32
                                } else if p.files_total > 0 {
                                    p.files_done as f32 / p.files_total as f32
                                } else {
                                    0.0
                                };
                                ui.set_install_progress(fraction.clamp(0.0, 1.0));
                            }
                        }
                    });
                };
                let weak_done = weak.clone();
                let config_done = current.clone();
                let handle = install::start_install(source, on_state, move |result| {
                    let weak = weak_done.clone();
                    let config = config_done.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = weak.upgrade() {
                            ui.set_install_busy(false);
                            ui.set_install_can_cancel(false);
                            ui.set_install_progress(0.0);
                            match result {
                                Ok(()) => {
                                    ui.set_install_status(
                                        format!("Minecraft {} is installed.", install::VERSION).into(),
                                    );
                                    prepare_then_launch(weak.clone(), config);
                                }
                                Err(error) => {
                                    ui.set_install_status(error.clone().into());
                                    ui.set_status_message(format!("Install failed: {error}").into());
                                }
                            }
                        }
                    });
                });
                *slot.borrow_mut() = Some(handle);
            }
        }
    });

    if config.check_updates_on_start {
        ui.invoke_check_updates();
    }

    ui.run().unwrap_or_else(|error| {
        eprintln!("KING CLIENT exited with an error: {error}");
        process::exit(1);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_profile_names_follow_the_supported_character_limit() {
        assert!(validate_offline_player_name("King_Client_9").is_ok());
        assert!(validate_offline_player_name("").is_err());
        assert!(validate_offline_player_name("name with spaces").is_err());
        assert!(validate_offline_player_name("player-name").is_err());
        assert!(validate_offline_player_name("12345678901234567").is_err());
    }

    #[test]
    fn server_addresses_accept_hosts_ports_and_bracketed_ipv6() {
        for address in [
            "play.example.net",
            "play.example.net:25565",
            "127.0.0.1:25565",
            "[2001:db8::1]:25565",
        ] {
            assert!(validate_server_address(address).is_ok(), "{address}");
        }
        for address in [
            "",
            "bad host",
            "-bad.example",
            "play.example.net:0",
            "play.example.net:65536",
            "play.example.net:abc",
            "2001:db8::1",
            "[not-ipv6]:25565",
        ] {
            assert!(validate_server_address(address).is_err(), "{address}");
        }
    }

    #[test]
    fn prepared_resources_must_have_a_manifest_for_this_client_version() {
        let directory = tempfile::tempdir().unwrap();
        assert!(validate_prepared_resources(directory.path()).is_err());

        let manifest = directory.path().join("horizon-resources.json");
        fs::write(&manifest, r#"{"minecraft":"26.3"}"#).unwrap();
        assert!(validate_prepared_resources(directory.path()).is_ok());

        fs::write(&manifest, r#"{"minecraft":"26.4"}"#).unwrap();
        assert!(validate_prepared_resources(directory.path())
            .unwrap_err()
            .contains("needs 26.3"));
    }

    #[test]
    fn damaged_settings_are_reported_instead_of_discarded() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("launcher.json");
        fs::write(&path, b"{").unwrap();

        assert!(load_config_from(&path)
            .unwrap_err()
            .contains("Could not parse"));
    }

    #[test]
    fn older_settings_receive_defaults_for_installed_client_fields() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("launcher.json");
        fs::write(&path, r#"{"player_name":"OldProfile"}"#).unwrap();

        let config = load_config_from(&path).unwrap();
        assert_eq!(config.player_name, "OldProfile");
        assert!(config.minecraft_source_directory.is_empty());
        assert!(config.installed_client.is_none());
        assert!(config.installed_client_version.is_none());
        assert!(config.check_updates_on_start);
    }

    #[test]
    fn bundled_client_is_selected_when_no_valid_install_is_configured() {
        let directory = tempfile::tempdir().unwrap();
        let bundled = directory.path().join("horizon-client.exe");
        fs::write(&bundled, b"client").unwrap();

        let config = with_bundled_client(LauncherConfig::default(), Some(bundled.clone()));

        assert_eq!(config.installed_client.as_deref(), Some(bundled.as_path()));
        assert_eq!(
            config.installed_client_version.as_deref(),
            Some(GAME_VERSION)
        );
    }

    #[test]
    fn bundled_client_does_not_replace_a_valid_installed_client() {
        let directory = tempfile::tempdir().unwrap();
        let installed = directory.path().join("installed-client.exe");
        let bundled = directory.path().join("horizon-client.exe");
        fs::write(&installed, b"installed").unwrap();
        fs::write(&bundled, b"bundled").unwrap();
        let config = LauncherConfig {
            installed_client: Some(installed.clone()),
            installed_client_version: Some("previous-version".to_owned()),
            ..LauncherConfig::default()
        };

        let config = with_bundled_client(config, Some(bundled));

        assert_eq!(
            config.installed_client.as_deref(),
            Some(installed.as_path())
        );
        assert_eq!(
            config.installed_client_version.as_deref(),
            Some("previous-version")
        );
    }

    #[test]
    fn automatic_update_check_preference_round_trips() {
        let config = LauncherConfig {
            check_updates_on_start: false,
            ..Default::default()
        };
        let json = serde_json::to_string(&config).unwrap();
        let restored: LauncherConfig = serde_json::from_str(&json).unwrap();

        assert!(!restored.check_updates_on_start);
    }

    #[test]
    fn launcher_hud_settings_replace_only_their_existing_keys() {
        let config = LauncherConfig {
            mod_keystrokes: false,
            mod_cps: true,
            mod_armor: true,
            mod_potions: false,
            mod_crosshair: true,
            mod_fps: false,
            mod_ping: true,
            mod_coords: false,
            mod_combo: true,
            mod_reach: false,
            mod_speed: true,
            mod_clock: false,
            ..Default::default()
        };
        let existing =
            "# keep comment\nhudKeys:true\nhudBackground:false\nhudKeys:true\ncustomOption:keep\nhudReach:false\n";

        assert_eq!(
            merge_launcher_pvp_settings(existing, &config),
            "# keep comment\nhudBackground:false\ncustomOption:keep\nhudKeys:false\nhudCps:true\nhudArmour:true\nhudEffects:false\nhudFps:false\ncrosshair:true\nhudPing:true\nhudCoords:false\nhudCombo:true\nhudReach:false\nhudSpeed:true\nhudClock:false\n"
        );
    }

    #[test]
    fn game_extras_file_is_updated_atomically_without_losing_other_options() {
        let directory = tempfile::tempdir().unwrap();
        let extras = directory.path().join("horizon-extras.txt");
        fs::write(&extras, "hudBackground:false\nclearWater:true\n").unwrap();
        let config = LauncherConfig {
            mod_keystrokes: false,
            ..Default::default()
        };

        sync_launcher_pvp_settings(directory.path(), &config).unwrap();
        let contents = fs::read_to_string(extras).unwrap();
        assert!(contents.lines().any(|line| line == "hudBackground:false"));
        assert!(contents.lines().any(|line| line == "clearWater:true"));
        assert!(contents.lines().any(|line| line == "hudKeys:false"));
    }
}
