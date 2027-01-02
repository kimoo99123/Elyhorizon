<p align="center">
  <img src="king-client-launcher/assets/icon.png" alt="King Client logo" width="140">
</p>

<h1 align="center">King Client</h1>

<p align="center">
  <b>A Minecraft launcher and PvP client by princekimo.</b><br>
  Play Minecraft 26.3 with the native Rust client, offline accounts, and cosmetics.
</p>

<p align="center">
  <a href="https://github.com/kiadkiad676767-lgtm/KingClient/releases/latest">
    <img src="https://img.shields.io/badge/Download-Windows%20installer-gold" alt="Download the King Client installer">
  </a>
</p>

## Features

- **Easy sign-in:** use a Microsoft account or add an offline account.
- **26.3 Rust client:** downloads and prepares Minecraft 26.3, then starts the native Horizon client.
- **Cosmetics:** browse the King Client cosmetics catalogue, preview items, and equip or remove them. Equipped items show in game.
- **Auto-update:** the launcher checks GitHub Releases and updates itself.
- **Settings:** language, memory, launcher behavior, and an option to turn off launcher animations.
- **Custom theme:** gold and dark King Client look.

## Download

Get the latest Windows installer from the
[releases page](https://github.com/kiadkiad676767-lgtm/KingClient/releases/latest).

The first launch downloads the 26.3 client package and Minecraft 26.3 files. Keep about 3 GB of free disk space.

## Cosmetics

The launcher connects to the King Client cosmetics Worker for the item catalogue and sign-in. The Minecraft access token goes only to Mojang. The Worker uses its own session and never receives the Minecraft token.

## Build from source

```sh
cd king-client-launcher
npm install
npm run build
npm start
```

Build the Windows installer:

```sh
npm run dist
```

## Credits and license

King Client launcher by **princekimo**. The game is built on
[Horizon](https://github.com/horizon-rust/horizon), the Rust Minecraft client by
[Ludovic Marie](https://github.com/ludovic111) and Horizon contributors.

King Client is not an official Minecraft product and is not affiliated with Mojang or Microsoft. Minecraft code and assets are not distributed in this repository. Dependencies keep their own licenses; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
