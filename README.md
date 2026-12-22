<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="SolarHaze Logo" width="96" height="96" />

# SolarHaze

**A fast, lightweight native music player built with Rust (Tauri v2) + React 19 and a dynamic Liquid Gel UI.**  
Local library, instant streaming, synced lyrics with live translation & Romaji, Spotify-style Discord Rich Presence, and a built-in LAN phone web player — for **Windows** and **Linux**.

<p>
  <a href="https://github.com/Mau-Mountain/SolarHaze/releases/latest">
    <img src="https://img.shields.io/github/v/release/Mau-Mountain/SolarHaze?style=for-the-badge&color=0ea5e9&label=Release" alt="Latest Release" />
  </a>
  <a href="https://github.com/Mau-Mountain/SolarHaze/releases">
    <img src="https://img.shields.io/github/downloads/Mau-Mountain/SolarHaze/total?style=for-the-badge&color=10b981&label=Downloads" alt="Total Downloads" />
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-6366f1?style=for-the-badge" alt="Windows and Linux" />
  <img src="https://img.shields.io/badge/Built%20with-Rust%20%2B%20Tauri%20v2-f97316?style=for-the-badge" alt="Rust and Tauri v2" />
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/Mau-Mountain/SolarHaze?style=for-the-badge&color=64748b" alt="MIT License" />
  </a>
</p>

<p>
  <strong>
    <a href="https://github.com/Mau-Mountain/SolarHaze/releases/latest">Download Latest Release (Windows &amp; Linux)</a>
  </strong>
  &nbsp;·&nbsp;
  <a href="#quick-install">Install Guide</a>
  &nbsp;·&nbsp;
  <a href="#features-in-action">Screenshots</a>
  &nbsp;·&nbsp;
  <a href="README.es.md">Leer en Español</a>
</p>

<br />

<img src="docs/screenshots/hero-showcase.png" alt="SolarHaze Desktop Liquid Gel UI and Mobile LAN Web Player" width="100%" />

</div>

---

## Why SolarHaze?

Most modern desktop music players ship a full Chromium browser inside Electron, consume hundreds of megabytes of RAM just to sit idle, lock your library behind cloud accounts, and force you to install separate plugins for lyrics translation, Discord presence, or phone control.

**SolarHaze** takes a different approach:

- **Native Rust backend, no Electron overhead**: Powered by Tokio, Axum, and SQLite WAL. The Rust core uses **~42 MB RAM** at idle, ships as a **~15.7 MB portable `.exe`** on Windows and a **~6.8 MB `.deb`** on Linux, and opens in under a second.
- **Zero accounts, zero telemetry**: Everything stays on your device (`solarhaze.db`). Paste any public Spotify playlist URL, index your own local music folders, or search online — nothing is sent to any SolarHaze server because there isn't one.
- **Instant playback architecture**: Local and offline files play in **0 ms**. Online streams resolve directly in Rust in **~90–180 ms** with hover pre-warming and SQLite caching.
- **Built-in phone companion with no app to install**: Scan a QR code on your Wi-Fi to stream your library straight to your phone browser or use it as a live remote for your PC (`solarhaze.local`).
- **One codebase for Windows & Linux**: First-class support for Windows 10/11 (native taskbar thumbnail controls) and Linux Mint / Ubuntu / Debian (native AppImage + `.deb`, Unix socket Discord IPC including Flatpak & Snap, and Avahi-friendly mDNS).

---

## At a Glance

| Capability | SolarHaze (Rust + Tauri v2) | Typical Electron Music Players |
| :--- | :--- | :--- |
| **Package size** | `~15.7 MB` Windows `.exe` / `~6.8 MB` Linux `.deb` | `120 – 220 MB` |
| **Account / Telemetry** | None — 100% local SQLite database | Account required / analytics |
| **Local + Online Hybrid** | Local folders (`FLAC/MP3/M4A/Opus/OGG/WAV`) + instant streaming | Usually one or the other |
| **Synced Lyrics & Translation** | Built-in LRCLIB sync + smart auto-translation (7 languages) & Japanese Romaji | Paid tier or external plugin |
| **Interface Language** | Auto-detected **English & Spanish** UI (desktop + mobile LAN) | Varies |
| **Mobile Remote & Streaming** | Built-in LAN web app (`solarhaze.local` + QR), no phone app needed | Separate mobile app + cloud sync |
| **Discord Rich Presence** | Native Rust IPC (Windows + Linux native / Flatpak / Snap) | Extra daemon or browser extension |
| **In-App Auto-Updates** | 1-click updates on Windows `.exe` & Linux `.AppImage` (no `sudo`) | Heavy full-installer downloads |

---

## Features in Action

### Synced Lyrics with Live Translation & Japanese Romaji
SolarHaze fetches timestamped lyrics from **LRCLIB** (always displaying the exact source) and translates them in real time into your device language (**English** on English systems, **Spanish** on Spanish systems, or manually set to any of 7 languages in Settings) — automatically generating **Romaji** underneath Japanese tracks so you can follow along effortlessly.

<div align="center">
  <img src="docs/screenshots/lyrics-romaji-translation.png" alt="SolarHaze Fullscreen Synced Lyrics with Romaji and Spanish Translation" width="96%" />
</div>

<br />

### Built-in LAN Phone Web Player & PC Remote
Turn on the local Axum server from the bottom bar and scan the QR code from your phone on the same Wi-Fi. Switch instantly between **listening on your phone** and **controlling your PC**, complete with dynamic album-art colors, synced lyrics, search, favorites, and offline downloads — directly in Safari, Chrome, or Brave without installing any mobile app.

<div align="center">
  <img src="docs/screenshots/mobile-lan-player.png" alt="SolarHaze Mobile LAN Web Player and PC Remote" width="320" />
</div>

<br />

### Native Spotify-Style Discord Rich Presence & Full User Control
Built directly into Rust over native Windows Named Pipes and Linux Unix sockets (auto-detecting native Discord, **Flatpak**, Vesktop, and **Snap**). Displays `Listening to SolarHaze`, live start/end progress bar, high-res album covers (even resolved automatically for local audio files), and a live preview right inside Settings.

<div align="center">
  <img src="docs/screenshots/discord-rpc-settings.png" alt="SolarHaze Discord Rich Presence Settings and Live Preview" width="96%" />
</div>

<br />

### More Everyday Details You'll Notice
- **Automatic English & Spanish UI**: Detects your OS/browser language on first launch on both desktop and the Mobile LAN web player, with an instant language switcher in **Settings**.
- **Dynamic Liquid Gel UI + Lite Mode**: Background illumination adapts softly to the current album cover; toggle **Lite Mode** anytime in Settings to disable SVG glass refraction on low-power laptops.
- **Offline Downloads with Embedded Metadata**: Save any online track offline with album cover, tags, and synced lyrics embedded directly into the audio file for 0 ms playback later.
- **Your Own Public Spotify Playlists**: Paste any public Spotify playlist URL (like your Discover Weekly) in **Discover** or **Settings** — persisted privately in your local SQLite database.
- **Multi-Source Artist Profiles**: Circular artist cards open rich profiles with banner, Wikipedia biography, and up to 30 popular songs across local and online sources.
- **Windows 10/11 Taskbar Controls**: Native `ITaskbarList3` thumbnail buttons (Favorite, Previous, Play/Pause, Next) plus hardware media key support.
- **Single-Instance Native Guard**: Opening SolarHaze again focuses the running window immediately instead of spawning duplicate processes.

---

## Quick Install

Download pre-built binaries from **[GitHub Releases](https://github.com/Mau-Mountain/SolarHaze/releases/latest)**:

### Windows 10 / 11 (Portable — No Installer Required)
1. Download **`SolarHaze-windows-x64.exe`**.
2. Double-click to run — it works completely standalone.
3. Whenever a new version is released, an **`Update vX.Y.Z`** pill appears in the top bar for 1-click self-updating.

### Linux Mint XFCE / Ubuntu / Debian (Recommended: AppImage + 1-Click Auto-Updates)
Download **`SolarHaze-linux-x64.AppImage`** and **`Instalar-SolarHaze-Linux.sh`** into the same folder, then run:

```bash
chmod +x Instalar-SolarHaze-Linux.sh
./Instalar-SolarHaze-Linux.sh
```

This installs SolarHaze into `~/.local/bin/SolarHaze.AppImage`, extracts the icon, and adds shortcuts to your **Applications Menu (Multimedia)** and **Desktop** — enabling future **1-click in-app updates without `sudo`**.

> If your distro doesn't have FUSE2 installed yet (`libfuse.so.2`), run `sudo apt update && sudo apt install -y libfuse2`.

### Linux Mint / Ubuntu / Debian (Native `.deb` Package)
Download **`SolarHaze-linux-x64.deb`** and double-click it in your package installer, or run:

```bash
sudo apt install ./SolarHaze-linux-x64.deb
```

---

## Architecture & Tech Stack

SolarHaze is structured cleanly into a native Rust core and a lightweight React frontend:

- **Backend (`src-tauri/`)**: Rust · Tauri v2 · Tokio · Axum (local audio streaming proxy & LAN mobile server) · SQLite WAL (`rusqlite`) · `lofty` (audio tag & cover art reading/writing) · `reqwest` (`rustls`) · `rcgen` + `tokio-rustls` (optional local HTTPS CA for LAN mobile) · pure-Rust mDNS responder (`solarhaze.local`) · native IPC Discord RPC · native GitHub Releases updater.
- **Frontend (`src/`)**: React 19 · Vite 6 · Tailwind CSS v4 · zero emoji dependencies (100% custom vector SVG icon library).
- **CI/CD (`.github/workflows/release.yml`)**: Automated cross-platform builds on `ubuntu-22.04` (compatible with Linux Mint 21/22 & Ubuntu 22.04/24.04) and `windows-latest` on every version tag.

---

## Transparency & Good to Know

We want you to know exactly what you're downloading before you try it:

- **Bilingual English & Spanish UI**: Automatically detects your device language on startup (desktop and mobile LAN player) and can be switched anytime in **Settings**. Lyrics translation also adapts automatically to your language (`en`, `es`, `pt`, `fr`, `de`, `it`, `ja`) with automatic Japanese Romaji, plus 12 configurable search regions.
- **Unsigned Windows binary**: As an independent open-source project without a paid EV code-signing certificate, Windows SmartScreen may show *"Windows protected your PC"* on first launch (click **More info → Run anyway**), or verify the SHA-256 checksum on the Release page / compile it yourself in 3 commands below.
- **Optional `yt-dlp` fallback**: SolarHaze resolves most online streams natively in Rust in ~90–180 ms; if you already have `yt-dlp` installed on your system `PATH`, SolarHaze can optionally use it as a fallback for stubborn tracks.
- **Open source & auditable**: Licensed under the [MIT License](LICENSE). All database files, logs, and settings stay strictly local.

---

## Build from Source

Requires **Node.js 20+** and **Rust (stable)**. On Linux (Ubuntu/Mint), install Tauri v2 system libraries (`libwebkit2gtk-4.1-dev libgtk-3-dev libasound2-dev libayatana-appindicator3-dev librsvg2-dev patchelf`).

```bash
git clone https://github.com/Mau-Mountain/SolarHaze.git
cd SolarHaze
npm install
npm run build
cargo build --release --manifest-path src-tauri/Cargo.toml
```

---

<div align="center">

If you enjoy lightweight native software or find SolarHaze useful, consider leaving a **Star** — it helps other Windows & Linux users discover the project.

</div>
