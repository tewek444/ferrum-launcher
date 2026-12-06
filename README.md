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
- Custom setup wizard: finds Prism, MultiMC, PolyMC, CurseForge, Modrinth,
  AstralRinth, ATLauncher, GDLauncher, TLauncher, SKLauncher, HMCL and the official
  launcher, then migrates settings, accounts and selected instances. Modern Modrinth
  and AstralRinth profiles are read from their SQLite `app.db`. Migration can be skipped.
- Per-instance memory, Java, JVM/game arguments, env vars, resolution, fullscreen and hooks.
- Multiple simultaneous installations (up to 3) with resumable `jobs.json`.
- **Local server** tab: start / restart / stop, console with coloured logs and
  command input, address/uptime/CPU/memory/disk/network cards and live
  CPU / memory / network charts, server folder, server jar or `run.bat` /
  `run.sh`, Java, memory, JVM/server arguments, EULA, and server-side mods /
  resource packs / shaders / datapacks toggles.
- Single-instance window: launching the launcher again focuses the running one.
- Optional minimize to the system tray with a single-click restore and an
  Open / Close context menu.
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
powershell -ExecutionPolicy Bypass -File build-installer.ps1
```

Windows executable: `target/release/FerrumLauncher.exe`.

`build-installer.ps1` applies the icon/version and writes `dist/FerrumLauncher.exe`
and `dist/FerrumSetup.exe`. The installer is the same binary as the launcher: it
opens the setup wizard when the file name contains `setup` (or with `--setup`),
and copies itself into the install folder as `FerrumLauncher.exe`.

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
