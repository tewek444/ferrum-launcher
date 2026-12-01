# Ferrum Launcher

Pure-Rust Minecraft launcher with an AstralRinth-like interface. No Electron, no WebView, no Tauri — only Rust + egui/eframe.

## Features

- Vanilla, Forge, NeoForge, Fabric and Quilt installation and launch.
- Minecraft release versions from the Mojang manifest; latest version selected by default.
- Automatic Adoptium JRE download and local Java discovery.
- Modrinth content installer: mods, resource packs, shaders, datapacks.
  - In-app project pages, real project icons, categories, sorting, pagination.
  - Version list and installation of a selected version; required dependencies.
  - Update all, enable/disable and delete installed content.
- CurseForge source support (requires a valid CurseForge API key in Settings → Resources).
- Modrinth modpacks (`.mrpack`) and Prism/MultiMC instance import.
- Per-instance memory, Java, JVM/game arguments, env vars, resolution, fullscreen and hooks.
- Multiple simultaneous installations (up to 3) with resumable `jobs.json`.
- **Local server** tab: start / stop / kill, console with coloured logs, server folder,
  server jar or `run.bat` / `run.sh`, Java, memory, JVM/server arguments, EULA,
  and server-side mods / resource packs / shaders / datapacks toggles.
- Worlds list with quick play, folder open and deletion.
- Coloured live logs and log copying.
- Offline accounts: add, switch, rename, remove.
- Themes: OLED, Dark, Light, System.
- Russian and English UI.
- Window opens exactly centred.

## Download

See [Releases](https://github.com/tewek444/ferrum-launcher/releases).

- Windows installer: `FerrumSetup.exe`
- Windows portable: `FerrumLauncher.exe`
- Linux x86_64: `ferrum-launcher-linux-x86_64.tar.gz`

## Build

```sh
cargo build --release
```

Windows executable: `target/release/FerrumLauncher.exe`.

Linux cross-build used during development:

```sh
cargo install cargo-zigbuild
cargo zigbuild --release --target x86_64-unknown-linux-gnu
```

## Data

- Windows: `%APPDATA%\FerrumLauncher`
- Linux: `~/.local/share/FerrumLauncher`

## Notes

- CurseForge requires a valid API key; the key is entered in Settings → Resources.
- macOS is not supported.
- Linux binaries are cross-compiled; report any startup issues with terminal output.
