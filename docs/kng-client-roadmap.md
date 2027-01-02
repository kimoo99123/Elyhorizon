# KNG Client development roadmap

## Repository baseline

This repository already contains a native Rust Minecraft 26.3 client and server, a
wgpu renderer, a separate GPUI launcher, multiplayer, a mod runtime, cosmetics
infrastructure, account flows, settings, and platform release workflows. The
launcher already reads GitHub release catalogs and stages signed self-updates for
the upstream Horizon distribution. The current Elyhorizon release workflow
packages this fork separately and publishes SHA-256 checksums, but does not sign
them with a KNG-owned release key.

The project does not yet have the requested complete PvP-specific HUD/mod
collection, integrated KNG cosmetic catalog, or a KNG-specific signed launcher
update channel. Existing vanilla behavior and upstream attribution are retained;
the first stages change product presentation without renaming engine APIs or
breaking existing game data.

## Stages

1. **Launcher and installer identity (in progress).** Apply KNG Client branding
   to the launcher window and Windows setup, keep compatibility with existing
   install registrations, and verify the installer path/name logic.
2. **KNG release and update channel.** Publish a platform-specific launcher
   update asset and signed checksums from the KNG repository, embed a separate
   KNG trust key, and add tests for discovery, signature rejection, staging,
   handoff, and restart. Do not enable self-updates from unsigned releases.
3. **PvP HUD foundation.** Build on existing HUD/layout/settings/input APIs for
   optional informational overlays (FPS, CPS, coordinates, armor, potion state,
   ping, and movement stats). Keep every feature configurable and avoid
   automation or information not available to the player through normal play.
4. **Cosmetics and visual extras.** Integrate player-visible, client-side
   cosmetic rendering with the existing cosmetics/rendering systems; provide
   equip state, previews, and a branded catalog. Cosmetic features remain
   cosmetic and do not alter hitboxes, movement, or server-visible behavior.
5. **Account, profiles, and menus.** Connect launcher account/profile and server
   flows to the existing official authentication and offline testing behavior;
   add KNG navigation for the existing screens rather than duplicating systems.
6. **Performance and release validation.** Measure frame pacing and memory on
   representative hardware, test server compatibility and isolated account
   flows, and build/test platform installers before calling the client complete.

## Current milestone checks

- `cargo test --manifest-path launcher/Cargo.toml --locked --lib fork_releases_keep_their_distribution_when_upstream_updates`
- `cargo test --manifest-path launcher/Cargo.toml --locked --lib installer::tests` (Windows only)
- Windows release workflow: verify the staged setup executable, installation,
  launcher's bundled-client pairing, and uninstall in an isolated runner home.

The Windows installer cannot be produced on the current Linux workspace because
Inno Setup and a Windows build toolchain are not installed here. The repository's
Windows release workflow is the supported build environment.
