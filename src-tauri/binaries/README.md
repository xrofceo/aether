# Headless Throne Sidecar Binaries

This directory holds the co-located Windows x64 **Headless Throne 1.5.0** sidecar runtime bundled verbatim via Tauri's `bundle.resources` (`{ "binaries/": "binaries/" }`), avoiding target-triple renaming so `Throne.exe`, `ThroneCore.exe`, `wintun.dll`, `libcronet.dll`, and `rule-sets/` remain together in one directory.

## Required Files

- `Throne.exe` — Headless Qt host (`--headless --data-dir ... --api-listen 127.0.0.1:<port> --restart-mode exit --no-resume`)
- `ThroneCore.exe` — Go proxy / TUN / kill-switch engine
- `wintun.dll` — WinTUN driver library
- `libcronet.dll` — Cronet transport library
- `rule-sets/` — Bundled `.srs` and preset rule-set assets

Excluded intentionally: `updater.exe` (Aether manages its own sidecar lifecycle) and `*.pdb` symbols.

## Updating / Manual Setup

1. Download `Throne-1.5.0-windows64.zip` from `https://github.com/throneproj/Throne/releases/tag/1.5.0`.
2. Extract only `Throne.exe`, `ThroneCore.exe`, `wintun.dll`, `libcronet.dll`, and `rule-sets/` from the zip's `Throne/` folder into `src-tauri/binaries/`.
3. The binary artifacts (`*.exe`, `*.dll`, `rule-sets/`) are gitignored in the repository root `.gitignore`.
