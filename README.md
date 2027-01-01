# Aether

Ultra-minimalist, shader-driven Windows desktop VPN client powered by **Headless Throne**.

Install any edition via **`AetherSetup.exe`** — a custom lightweight Win32 installer:

| Edition | Stack | Memory | GPU | Best for |
| --- | --- | --- | --- | --- |
| **Aether Web** | Tauri v2 · WebGL2 | ~180 MB | Low-power GPU | Full studio UX, Mica/Acrylic, QR, traffic charts |
| **Aether Native** | Pure Rust · `wgpu` + `egui` | ~30 MB | Native DX12/Vulkan | All WGSL glass visuals, zero WebView2 |
| **Aether Lite** | Pure Win32 GDI | ~10 MB | 0% GPU | Instant launch, laptops & gaming |

All three editions share the same data directory (`%LOCALAPPDATA%\app.aether.vpn\throne-data`), servers, subscriptions, and routing rules via `throne-client`.

## Features

- **Compact (`380×580`) & Pro (`980×580`) modes** with seamless toggle and system tray integration.
- **Transparent Blown-Glass Shaders** — `Liquid Glass`, `Chrome Silk`, `Prism Crystal`, `Obsidian Knot`, `Orbital Rings`, `Glass Horizon`, `Liquid Lens`, `Mobius Glass`, `Traffic Aurora`, and `Minimal Off`.
- **Auto Best Server** — 1-click latency sweep selecting and connecting to the lowest-ping reachable node.
- **Routing Profiles** — `RU без VPN` (`+ geosite-ru-blocked` via VPN), `YT + AI`, `Банки`, `Игры`, `LAN Direct`, `Ads Block`, route checker, Per-App split tunneling, and rule ordering.
- **Native Windows Integration** — Win32 Job Object sidecar lifecycle (`Throne.exe` / `ThroneCore.exe`), native System Proxy manager with crash/exit cleanup, UAC elevation helper, autostart, global hotkeys (`Ctrl+Alt+V/B/A`), and GitHub Releases auto-updater.

## Build Locally

```powershell
# Aether Native, Lite & Custom Installer
cd native
cargo build --release --workspace

# Aether Web (Tauri v2 NSIS)
cd ..
npm.cmd install
npx.cmd tauri build --bundles nsis
```

## Automated Releases

Tag a new version matching `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, and `native/Cargo.toml`:

```powershell
git tag v0.3.0
git push origin v0.3.0
```

`.github/workflows/release.yml` builds and publishes all four artifacts (`AetherSetup.exe`, `aether-native.exe`, `aether-lite.exe`, and `Aether_<ver>_x64-setup.exe`).
