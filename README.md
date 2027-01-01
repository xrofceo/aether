# Aether

Ultra-minimalist, shader-driven Windows desktop VPN client.

Install either edition via **`AetherSetup.exe`** — a custom dark-glass Windows installer:

| Edition | Stack | Memory | GPU | Best for |
| --- | --- | --- | --- | --- |
| **Aether** | Tauri v2 · WebGL2 | Low-power GPU | WebGL2 | Full glass shaders, themes, routing, QR, speedtest & auto-updates |
| **Aether Lite** | Pure Win32 GDI | ~3 MB Private RAM | 0% GPU | Instant launch, laptops & low-end PCs |

Both editions share the same local data directory, servers, subscriptions, and routing rules.

## Features

- **Compact (`380×580`) & Pro (`980×580`) modes** with seamless toggle and system tray integration.
- **Transparent Blown-Glass Shaders** — `Liquid Glass`, `Chrome Silk`, `Prism Crystal`, `Obsidian Knot`, `Orbital Rings`, `Glass Horizon`, `Liquid Lens`, `Mobius Glass`, `Traffic Aurora`, and `Minimal Off`.
- **Auto Best Server** — 1-click latency sweep selecting and connecting to the lowest-ping reachable node.
- **Routing Profiles** — `RU без VPN`, `YT + AI`, `Банки`, `Игры`, `LAN Direct`, `Ads Block`, route checker, Per-App split tunneling, and rule ordering.
- **Native Windows Integration** — Win32 Job Object core lifecycle, native System Proxy manager with crash/exit cleanup, UAC elevation helper, autostart, global hotkeys (`Ctrl+Alt+V/B/A`), and GitHub Releases auto-updater.

## Build Locally

```powershell
# Aether Lite & Custom Installer
cd native
cargo build --release -p aether-lite -p aether-installer

# Aether (Tauri v2 NSIS)
cd ..
npm.cmd install
npx.cmd tauri build --bundles nsis
```

## Automated Releases

Tag a new version matching `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, and `native/Cargo.toml`:

```powershell
git tag v0.3.2
git push origin v0.3.2
```

`.github/workflows/release.yml` builds and publishes `AetherSetup.exe`, `aether-lite.exe`, and `Aether_<ver>_x64-setup.exe`.
