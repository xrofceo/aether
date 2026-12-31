# Aether — Architecture

Aether is an ultra-minimalist, shader-driven native Windows desktop VPN client built with **Tauri v2**, **React 19**, **Tailwind CSS v4**, **Framer Motion**, and a raw **WebGL2** shader layer over **Headless Throne**.

---

## 1. Modular Directory Layout

```text
VPN_CLIENT/
├── index.html                        # Obsidian (#060608) root document
├── package.json                      # Lean frontend deps + Tauri CLI
├── vite.config.ts                    # Vite + React + Tailwind v4 + .glsl assets
├── tsconfig.json / tsconfig.node.json
├── ARCHITECTURE.md
├── src/
│   ├── main.tsx                      # React entry point
│   ├── App.tsx                       # Root application shell
│   ├── index.css                     # Obsidian CSS custom properties & drag helpers
│   ├── vite-env.d.ts                 # Vite + *.glsl?raw module declarations
│   ├── shaders/
│   │   ├── ribbon.vert.glsl          # Full-screen triangle WebGL2 vertex shader
│   │   ├── ribbon.frag.glsl          # Two-pass transparent glass fragment shader
│   │   ├── useRibbonShader.ts        # DPR-capped WebGL2 hook + visibilitychange pause
│   │   └── index.ts
│   ├── motion/
│   │   ├── presets.ts                # LUXURY_SPRING, VELVET_EASE & component presets
│   │   └── index.ts
│   └── api/
│       ├── throneAdapter.ts          # Typed interface for Headless Throne API
│       └── mockThroneApi.ts          # In-memory mock implementation for browser preview
└── src-tauri/
    ├── Cargo.toml                    # Cargo workspace root (`.` + `crates/throne-client`)
    ├── build.rs                      # tauri_build::build()
    ├── tauri.conf.json               # Window, deep-link, sidecar & NSIS config
    ├── capabilities/
    │   └── default.json              # Main window permissions
    ├── icons/                        # 32x32, 128x128, icon.png, icon.ico
    ├── binaries/                     # Sidecar placeholders + replacement README
    ├── crates/
    │   └── throne-client/            # Isolated ChaCha20-Poly1305 RPC protocol crate
    │       ├── Cargo.toml
    │       └── src/lib.rs
    └── src/
        ├── main.rs                   # Desktop binary entrypoint
        ├── lib.rs                    # Tauri builder, plugins, tray & commands
        ├── commands.rs               # IPC commands (set_window_mode, get_sidecar_status)
        ├── sidecar.rs                # Sidecar lifecycle manager + Job Object contract
        └── tray.rs                   # System tray icon & menu via TrayIconBuilder
```

---

## 2. Crate & Frontend Boundaries

- **`src-tauri/crates/throne-client`**: Pure Rust protocol crate isolated from Tauri. Owns protocol constants (`PROTOCOL_VERSION = 0x01`, `DEFAULT_PORT = 9095`, `KEY_LEN = 32`), configuration validation, error types, and the ChaCha20-Poly1305 framed binary RPC client.
- **`src-tauri/src/`**: Thin desktop host shell. Owns window geometry, system tray, deep-link routing (`aether://`, `vless://`, `vmess://`, `trojan://`, `ss://`, `hysteria2://`, `tuic://`), sidecar supervision, and IPC command registration.
- **`src/api/`**: Strict frontend adapter boundary. UI components depend exclusively on `ThroneAdapter` types, never on raw Tauri `invoke` calls directly.
- **`src/shaders/`**: Standalone raw WebGL2 rendering layer with zero Three.js dependency. Smooths uniform transitions via exponential damping and halts the `requestAnimationFrame` loop on `document.hidden` (`0% GPU` when minimized/hidden).
- **`src/motion/`**: Single source of truth for Framer Motion physics (`LUXURY_SPRING`, `VELVET_EASE`) so all panels, tabs, and rows share identical motion character.

---

## 3. Compact ↔ Pro Window Resize Contract

The frameless (`decorations: false`, `resizable: false`) main window maintains a fixed height of `580px` and transitions between two logical sizes via the `set_window_mode` IPC command:

| Mode | Logical Size | Purpose |
| --- | --- | --- |
| `compact` | `380 × 580` | Minimalist orb view with active node status |
| `pro` | `980 × 580` | Expanded workspace revealing node list, routing, logs, connections & settings |

Both modes share the same WebGL2 canvas background and fixed `580px` height to prevent vertical layout shift during mode switches.

---

## 4. Headless Throne Sidecar & Windows Job Object Lifecycle

- `Throne-x86_64-pc-windows-msvc.exe` and `ThroneCore-x86_64-pc-windows-msvc.exe` are registered under `bundle.externalBin`; `wintun.dll` and `libcronet.dll` are bundled via `bundle.resources`.
- `SidecarManager` (in `src-tauri/src/sidecar.rs`) is the single owner of child process state (`stopped` / `starting` / `running` / `stopping` / `failed`), RPC port, and error reporting.
- Spawned sidecar PIDs are bound to a **Windows Job Object** with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` so that closing, crashing, or force-terminating Aether automatically reaps `Throne.exe` and `ThroneCore.exe` with no orphaned network processes.

---

## 5. Mock-vs-Real Adapter Swap Path

1. In browser preview, the UI binds to `mockThroneApi` (implements `ThroneAdapter`), providing realistic state transitions, sample nodes, sweeping latency tests, live traffic ticks, logs, routing profiles, and settings.
2. In the desktop app, `src/api/tauriThroneApi.ts` implements the exact same `ThroneAdapter` interface over Tauri IPC commands and event streams backed by `SidecarManager` + `throne-client`.
3. A single factory export switches between mock and live adapters without modifying UI components, shader hooks, or motion presets.
