# Aether

Ultra-minimalist, shader-driven native Windows desktop VPN client powered by **Headless Throne** and built with **Tauri v2** (Rust + React + TypeScript + Tailwind CSS + Framer Motion + raw WebGL2 GLSL).

## Features

- **Compact (`380×580`) & Pro (`980×580`) modes** — frameless window with choreographed transition and system tray integration.
- **Transparent WebGL2 Glass Shaders** — blown borosilicate glass ribbon (`Liquid Glass`, `Chrome Silk`, `Prism Crystal`) plus alternative 3D visuals (`Obsidian Knot`, `Orbital Rings`, `Glass Horizon`, `Minimal Off`) with `0% GPU` pause when hidden.
- **Deep Customization (`Appearance`)** — 5 themes (including light `Nordic Frost`), custom background/ribbon/accent colors, shader luminance/speed/tint sliders, 5 fonts, 3 orb styles, and row density.
- **Auto Best Server** — 1-click latency sweep across all servers that selects and connects to the lowest-ping reachable node.
- **Native Windows Integration** — Win32 Job Object sidecar lifecycle (`Throne.exe` / `ThroneCore.exe`), native Windows System Proxy manager with crash/exit cleanup, UAC elevation flow for TUN/Kill Switch, and deep-link URI import.
- **Throne Routing Profiles** — Simple Rules editor with 1-click `RU без VPN` (`+ geosite-ru-blocked` via VPN), `LAN Direct`, and `Ads Block` presets.
- **GitHub Releases Auto-Updater** — checks `xrofceo/aether/releases/latest`, verifies SHA-256 digest when provided, and silently installs + restarts.

## Automated Releases

Tag a new version matching `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`:

```powershell
git tag v0.1.1
git push origin v0.1.1
```

`.github/workflows/release.yml` downloads Headless Throne binaries, builds the Windows x64 NSIS installer, and publishes the release automatically.

## Development

```powershell
npm.cmd install
npm.cmd run dev
```

To build the Windows NSIS installer locally:

```powershell
npx.cmd tauri build --bundles nsis
```
