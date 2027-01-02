# KING CLIENT Launcher — v0.5.0

A standalone Rust + Slint launcher using the native user interface supplied in `roadmap/King-Client-source.zip`.

## Design refresh — v0.4.0

This release moves away from the oversized esports-template look and uses a more restrained desktop-software design:

- Charcoal surfaces, thin neutral borders, and a muted warm-gold accent used only for selection and primary actions.
- A compact labelled navigation rail and a consistent top bar.
- A single cinematic voxel-world image in the home hero, rather than a wallpaper behind every panel.
- A clear content hierarchy: welcome header, hero action, installation settings, photo-backed feature cards, and update status.
- Consistent 7–10 px corner radii, spacing, type scale, and button heights.
- No player model, skin render, avatar preview, or character stage on the home screen.
- All controls are placed inside layout-managed rows and columns instead of relying on loosely positioned decorative elements.

## Project structure

```text
king-client-launcher/
├── assets/                 # Logo, navigation icons, generated voxel artwork
├── design-previews/        # Static HTML + PNG design reference (not a runtime screenshot)
├── src/main.rs             # Rust configuration and launch integration boundary
├── ui/main.slint           # Native Slint desktop interface
├── Cargo.toml
├── build.rs
├── README.md
└── AGENT_INTEGRATION.md
```

## Run

Requirements: stable Rust, Cargo, a supported native desktop toolchain, and internet access for the first dependency build.

```powershell
cargo run
```

Release build:

```powershell
cargo build --release
```

On Windows, the executable will be at `target\release\king-client-launcher.exe`.

## Implemented

- Navigation between Home, Mods, Cosmetics, Servers, Accounts, and Settings.
- Local JSON preferences for profile name, edition, version, RAM, game/source/resources folders, cosmetic selection, and mod toggles.
- Local/offline profile creation and persistence.
- Checks the latest `kng-client-v*` release from `kiadkiad676767-lgtm/Elyhorizon`.
- Installs the current platform's native client package only after validating the release asset's SHA-256 from `SHA256SUMS`.
- The Windows installer bundles the matching native client executable and the launcher selects it automatically.
- The Windows installer includes Horizon's preparer and Java 25 toolchain; choose your installed Minecraft Java folder to prepare resources locally for the native client.
- Launches the installed native client with the configured game directory, offline player name, and fullscreen preference.
- Launches with prepared Horizon resources after validating their manifest and Minecraft version.
- Saves up to 20 validated server addresses and launches directly into a selected server.
- RAM adjustment controls and locally saved appearance/HUD preferences.
- Cosmetic selection persistence.

## Not yet integrated

- Official Microsoft OAuth/device-code authentication and secure token storage.
- Microsoft authentication and authenticated online-mode servers.
- Java Edition launching.
- Server ping/status and recent-server history.
- In-game mod implementation and config bridge.
- In-game cosmetic rendering and permissions.

Offline profiles are only for offline-mode servers; this launcher does not provide Microsoft authentication. In Settings, choose the Minecraft Java game folder where you already installed version 26.3, then choose **Prepare Horizon Resources**. The bundled preparer imports and verifies your local files; it does not download Minecraft files. The Java game directory is only an input, while the separate Horizon saves/settings directory remains the native client's `--game-dir`. Saved server addresses are local preferences, and Join passes the selected address to the game without probing or reporting server status. The twelve PvP/HUD switches are written to the native client's `horizon-extras.txt` before launch, preserving its other settings. Crosshair shape and detailed per-widget layout remain configurable in-game under **Options → Horizon Settings → PvP & HUD**. RAM and cosmetic selection are still preferences only; the cosmetics shown in the menu are not rendered in-game. The release checksum detects transfer/corruption errors; releases are not currently cryptographically signed by this launcher.

## Preview

Images under `design-previews/` are static design references, not screenshots of the running application.

## Integration notes

Keep the Slint frontend native; do not replace it with a WebView or flatten it into a static image.
