# KING CLIENT Launcher Integration Status — v0.5.0

Use this project as the native Rust + Slint desktop launcher for the KING CLIENT Minecraft client.

## 1. Preserve the v0.4 visual system

- Keep the native Slint UI in `ui/main.slint` and Rust orchestration in `src/main.rs`.
- Keep the restrained graphite / charcoal palette with warm muted-gold accents. Gold should indicate selection and primary actions, not decorate every panel.
- Keep the compact labelled navigation rail, simple top bar, consistent card borders, and layout-managed controls. The top search field currently jumps to a page when the user types one of the page names and presses Enter; keep that working.
- The Home page should use one cinematic voxel-world image in the hero area; feature cards may use the supplied landscape images.
- Keep a clear page hierarchy and consistent component spacing, radii, text sizes, and button heights. Avoid unnecessary gradients, glowing outlines, oversized slogans, crowded badges, fake metrics, or decorative UI that has no function.
- Do not add a player model, character render, skin preview, or avatar stage to the Home page.
- Do not replace Slint with a WebView or a static mockup.
- The HTML/PNG files under `design-previews/` are only visual references; the native Slint interface remains the source of truth.

## 2. Native client launch

`src/main.rs` launches the native `horizon-client` binary bundled by the Windows installer or installed by the Updates control. It passes `--game-dir`, the configured `--resources` path, `--name`, and the optional `--fullscreen` argument. The Settings page can invoke the bundled `horizon-prepare.exe` against the user's selected Minecraft Java game folder; the installer includes `research-lock.json`, the preparer's source inputs, and a Java 25 JDK. Preparation is local and validates the pinned 26.3 files; no Minecraft files are bundled or downloaded.

The Servers page persists up to 20 validated addresses and launches with `--server`. It does not probe servers or provide ping/status. The current profile is offline-only, so only offline-mode servers can authenticate it.

The Java game folder is preparation input only. Keep it separate from the native client's saves/settings folder (`--game-dir`) and output resource folder (`--resources`). Offline profiles work only with offline-mode servers.

## 3. Shared settings contract

`LauncherConfig` stores:

- `player_name`
- `ram_gb`
- `version`
- `selected_edition`
- `game_directory`
- `minecraft_source_directory`
- `equipped_cosmetic`
- `check_updates_on_start`
- `mod_keystrokes`, `mod_cps`, `mod_armor`, `mod_potions`, `mod_crosshair`, `mod_fps`,
  `mod_ping`, `mod_coords`, `mod_combo`, `mod_reach`, `mod_speed`, `mod_clock`
- `offline_profiles`

Keep this config backward-compatible. It uses `#[serde(default)]`, so new fields should have safe defaults.

The twelve PvP/HUD switches sync through the game's existing `horizon-extras.txt` format. Any additional launcher-only values shared with the runtime need a versioned config contract and validation.

## 4. Authentication

- Use the official supported Microsoft OAuth/device-code flow.
- Never request or store a Microsoft password in the launcher.
- Store refresh tokens only in the operating system's secure credential storage.
- Clearly distinguish local offline profiles from authenticated Microsoft profiles.
- Never imply that an offline profile can join an online-mode authenticated server.

## 5. Mods and cosmetics

- The twelve launcher HUD switches are applied to the matching `horizon-extras.txt` settings at launch.
- Other settings are still preferences only until they are connected to real in-game modules.
- Cosmetic selection currently stores an identifier. Add real cosmetic assets, renderer integration, and any required permission checks before describing cosmetics as functional in game.
- Keep Home free of player/skin/avatar previews. Cosmetic catalog previews may show the item artwork only.

## 6. Installer, servers, and updater

`src/updates.rs` checks the latest King Client repository release, selects the matching Windows/Linux/macOS archive, verifies its SHA-256 against `SHA256SUMS`, and extracts only the expected client executable into a versioned folder. Downloads and extraction run off the UI thread. The checksum is not a cryptographic signature, and rollback UI is not implemented. Add authenticated signatures and progress reporting before claiming those capabilities. Do not invent ping or online status. Never overwrite user game data without explicit confirmation and a backup plan.

The Settings page lets the player check and install a client update and control automatic update checks at launcher startup. The launcher applies its twelve PvP/HUD switches to the matching `horizon-extras.txt` keys before launching the native client, preserving all other game settings. The existing game release workflow builds the native client for supported platforms; publishing requires the repository Actions variable `HORIZON_ELY_CLIENT_ID` to be set to the public Ely.by Desktop application ID.

## 7. Verification checklist

- `cargo fmt --check`
- `cargo check`
- `cargo test`
- Run the native app on Windows and verify every navigation page.
- Confirm Home has no player/skin/avatar preview.
- Change edition, profile name, and game directory; save, restart, and confirm persistence.
- Change RAM and version; save, restart, and confirm persistence.
- Toggle each mod preference; restart and confirm persistence.
- Create an offline profile and confirm it is labelled local/offline.
- Equip each cosmetic and confirm selection persistence.
- Verify update discovery, archive checksum failure, extraction, and installation on Windows.
- Verify the Windows installer installs both executables and the launcher discovers its bundled game client.
- Select a local Minecraft Java game folder, prepare resources through the bundled preparer, and confirm Launch passes that output folder; reject missing, malformed, and mismatched manifests.
- Verify Launch uses the installed executable and reports missing resources and process errors.

## 8. Required delivery

Return the updated source tree, exact build command, test output, and real screenshots captured from the running Windows launcher. Clearly list any remaining stubs. Never present the files in `design-previews/` as runtime screenshots.
