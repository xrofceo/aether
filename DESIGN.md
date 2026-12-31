# Aether — Design, Shader & Motion Choreography System

> **Visual Mandate:** An ultra-minimalist, obsidian-glass native Windows desktop VPN client. Pure pitch-black negative space, one sculptural living liquid-glass ribbon driven by a custom WebGL2 GLSL shader, one multi-ring frosted Connect Orb, hairline precision, zero clutter.

---

## 1. Visual Identity & Reference Fidelity

Aether feels like a precision optical instrument sculpted from smoked borosilicate glass and obsidian aluminum—not a consumer cybersecurity dashboard.

**Reference Baseline:**
- **Compact Mode (`380 × 580`):** Pure black canvas, top `40px` frameless drag bar (`aether` left; `•  —  ×` right), full-bleed S-curve liquid-glass ribbon flowing across the upper/middle void, centered `~120px` multi-ring frosted Connect Orb (`Connected` + `02:41:18`), and a single bottom selector pill (`• DE · Frankfurt   24ms ⌄`).
- **Expanded Pro Mode (`980 × 580`):** Seamless horizontal expansion with a continuous `1px` top hairline and a `1px` vertical split divider at `x = 380px`. The left `380px` pane stays **visually invariant** across modes. The right `600px` pane introduces a restrained borderless management surface: top tab bar (`Nodes`, `Routing`, `Subscriptions`, `Logs`, `Settings` + `Test Latency`), generous 3-column borderless server rows, and a bottom-right minimal telemetry readout (`↓ 48.2 MB/s  ↑ 6.4 MB/s  TUN`).

> **Single-Source-of-Truth Note:** In static mockups, the bottom selector pill displays `24ms` while the expanded row shows `16ms` for `DE · Frankfurt`. In production, both elements **must** bind to the exact same active node ID and live latency store value.

---

## 2. Token Palette & Restraint System

Color is almost completely absent. Luminance, translucency, and hairline geometry carry 98% of the visual hierarchy. Chromatic color exists **exclusively** inside tiny `5px` status/latency dots and ultra-subtle ice-cyan dispersion on bright shader grazing edges.

### Core Palette

| Token | Value | Purpose |
| --- | --- | --- |
| `--bg-canvas` | `#060608` | Primary pitch-black obsidian window background. Never pure `#000000` flat void on UI chrome edges; shader blends seamlessly to `#060608`. |
| `--bg-elevated` | `#0B0B0F` | Modals, `Ctrl+K` command palette, context menus, floating popovers. |
| `--surface-glass` | `rgba(255, 255, 255, 0.03)` | Ultra-subtle glass fill for selector pill, subtle focus states, and modal inputs. |
| `--surface-glass-hover` | `rgba(255, 255, 255, 0.055)` | Subtle row hover sheen and interactive pill hover state. |
| `--surface-glass-active` | `rgba(255, 255, 255, 0.075)` | Selected row / pressed control wash. |
| `--border-hairline` | `rgba(255, 255, 255, 0.06)` | Primary `1px` window dividers (header bottom, `380px` vertical split, tab bar bottom rule). |
| `--border-rim` | `rgba(255, 255, 255, 0.12)` | Outer window frame rim, selector pill resting border, Connect Orb inner ring. |
| `--border-rim-bright` | `rgba(255, 255, 255, 0.28)` | Upper crescent specular highlight on Connect Orb, focused input rim, active tab indicator base. |
| `--text-primary` | `#F4F4F6` | Crisp off-white for wordmark, orb state, city labels, active tab, primary values. |
| `--text-secondary` | `#9A9AA4` | Subtle silver for latency readouts, hover-state secondary labels, `Test Latency` hover. |
| `--text-muted` | `#6E6E78` | Muted steel for inactive tabs, uptime timer, protocol micro-labels, telemetry footer, idle controls. |
| `--text-dim` | `#4E4E58` | Disabled controls, placeholder text, subtle separators, `TUN` metadata whisper text. |

### Monochrome Shader Luminance Ramp (Internal Optical Palette)

| Optical Stop | Hex / Linear Role | Usage |
| --- | --- | --- |
| Pearl White | `#F5F7FA` | Peak specular streaks, caustic ridges, orb crest reflection |
| Ice Cyan | `#BFE6F2` | Whisper-thin chromatic edge dispersion along high-curvature Fresnel grazing angles |
| Silver Mist | `#8A929E` | Mid-tone translucent glass body folds and double-refraction overlaps |
| Smoked Quartz | `#2A2E35` | Deep glass absorption valleys behind overlapping ribbon layers |
| Obsidian Void | `#060608` | Zero-density background absorption target |

### Semantic Status & Latency Dots (Desaturated Only — Zero Neon)

Used **only** as tiny `5px × 5px` circular indicators (optional `0 0 6px` soft bloom at ≤ 22% alpha when active). Never use these colors for large fills, cards, gradients, borders, or button backgrounds.

| Token | Value | Threshold / Meaning |
| --- | --- | --- |
| `--status-low` | `#4EA885` | Muted emerald — low latency (`< 100ms`), healthy/connected reachable node |
| `--status-mid` | `#C49B5F` | Soft muted amber — medium latency (`100ms – 220ms`), connecting/degraded warning |
| `--status-high` | `#C06C6C` | Muted coral — high latency (`> 220ms`), timeout, or connection error |
| `--status-idle` | `#5E5E68` | Monochrome steel — untested node, disconnected selector pill resting state |

### CSS Custom Properties (`src/styles/tokens.css`)

```css
:root {
  /* Backgrounds */
  --bg-canvas: #060608;
  --bg-elevated: #0b0b0f;

  /* Glass Surfaces */
  --surface-glass: rgba(255, 255, 255, 0.03);
  --surface-glass-hover: rgba(255, 255, 255, 0.055);
  --surface-glass-active: rgba(255, 255, 255, 0.075);

  /* Hairlines & Rims */
  --border-hairline: rgba(255, 255, 255, 0.06);
  --border-rim: rgba(255, 255, 255, 0.12);
  --border-rim-bright: rgba(255, 255, 255, 0.28);

  /* Typography */
  --text-primary: #f4f4f6;
  --text-secondary: #9a9aa4;
  --text-muted: #6e6e78;
  --text-dim: #4e4e58;

  /* Desaturated Status Dots Only */
  --status-low: #4ea885;
  --status-mid: #c49b5f;
  --status-high: #c06c6c;
  --status-idle: #5e5e68;

  /* Optical Shader Reference */
  --optical-pearl: #f5f7fa;
  --optical-ice: #bfe6f2;
  --optical-silver: #8a929e;
  --optical-smoke: #2a2e35;

  /* Geometry */
  --radius-window: 14px;
  --radius-pill: 10px;
  --radius-control: 8px;
  --radius-modal: 12px;
  --header-height: 40px;
  --compact-width: 380px;
  --expanded-width: 980px;
  --window-height: 580px;

  /* Motion */
  --ease-velvet: cubic-bezier(0.22, 1, 0.36, 1);
  --ease-micro: cubic-bezier(0.2, 0, 0, 1);
}
```

### Tailwind Mapping

**Tailwind v4 (`@theme`):**

```css
@theme inline {
  --color-canvas: var(--bg-canvas);
  --color-elevated: var(--bg-elevated);
  --color-glass: var(--surface-glass);
  --color-glass-hover: var(--surface-glass-hover);
  --color-glass-active: var(--surface-glass-active);
  --color-hairline: var(--border-hairline);
  --color-rim: var(--border-rim);
  --color-rim-bright: var(--border-rim-bright);
  --color-ink-primary: var(--text-primary);
  --color-ink-secondary: var(--text-secondary);
  --color-ink-muted: var(--text-muted);
  --color-ink-dim: var(--text-dim);
  --color-status-low: var(--status-low);
  --color-status-mid: var(--status-mid);
  --color-status-high: var(--status-high);
  --color-status-idle: var(--status-idle);

  --font-sans: "Inter", "Geist", "Segoe UI Variable", system-ui, -apple-system, sans-serif;
  --font-mono: "JetBrains Mono", "Cascadia Code", ui-monospace, SFMono-Regular, monospace;

  --radius-window: 14px;
  --radius-pill: 10px;
  --radius-control: 8px;
}
```

*(For Tailwind v3, map the exact same CSS variables inside `theme.extend.colors`, `fontFamily`, and `borderRadius`.)*

---

## 3. Typography & Spacing

### Typeface Selection
- **Primary UI:** `Inter` (variable font bundled locally for zero FOUT offline reliability), falling back to `"Geist"`, `"Segoe UI Variable"`, `system-ui`, `sans-serif`.
- **Logs / Raw Configs Only:** `"JetBrains Mono"` / `"Cascadia Code"` strictly inside the `Logs` tab and raw subscription/rule editor inputs—**never** for primary UI chrome or metrics (metrics use `Inter` with `tabular-nums` so numbers feel sculptural and cohesive).

### Type Scale

| Role | Size | Weight | Line Height | Tracking | OpenType / Style |
| --- | --- | --- | --- | --- | --- |
| Wordmark (`aether`) | `14px` | `500` | `1` | `-0.02em` | Lowercase, crisp `#F4F4F6` |
| Orb State (`Connected`) | `17px` | `400` | `1.2` | `-0.015em` | Sentence case, `#F4F4F6` |
| Orb Uptime (`02:41:18`) | `11.5px` | `400` | `1.2` | `0.06em` | `tabular-nums`, `#8A8A94` |
| Selector Pill City | `13.5px` | `450` | `1` | `-0.01em` | `CC · City` with spaced interpunct (`U+00B7`) |
| Tab Label (`Nodes`) | `13px` | `450` | `1` | `-0.005em` | Active `#F4F4F6`, inactive `#6E6E78` |
| Ghost Action (`Test Latency`) | `12px` | `400` | `1` | `0` | `#8E8E98` → hover `#F4F4F6` |
| Row Node Name (`DE · Frankfurt`) | `13.5px` | `400` | `1.2` | `-0.008em` | `#F4F4F6` (subtle dim on offline/timeout) |
| Protocol Micro-Label | `10px` | `500` | `1` | `0.09em` | `UPPERCASE`: `VLESS`, `HYSTERIA2`, `TUIC`, `WIREGUARD` |
| Latency Value (`16ms`) | `12.5px` | `400` | `1` | `0.01em` | `tabular-nums`, right-aligned, `#9A9AA4` |
| Telemetry Footer | `11.5px` | `400` | `1` | `0.01em` | `tabular-nums`, `↓ 48.2 MB/s  ↑ 6.4 MB/s  TUN` |

### Numeric & Punctuation Discipline
- Apply `font-variant-numeric: tabular-nums lining-nums;` on **every** live uptime timer, latency ms column, throughput speed readout, byte count, and log timestamp to guarantee zero horizontal jitter.
- Country codes and cities use the middle interpunct with single spaces: `DE · Frankfurt`, `NL · Amsterdam`, `FI · Helsinki`, `GB · London`, `US · New York`, `JP · Tokyo`. Never use emoji flags.
- Throughput arrows use crisp thin Unicode arrows (`↓`, `↑`) separated by `16px` (`gap-4`), followed by `20px` gap before the plain micro uppercase mode indicator (`TUN` / `SYS` / `PROXY`).

### Spacing System
- Base unit: `4px` (`0.25rem`).
- Compact horizontal gutter: `20px` (pill inset matches left/right ribbon breathing zone).
- Expanded right pane horizontal gutter: `32px` (tab bar, rows, and telemetry footer align perfectly on the same left and right vertical edges).
- Node row height: `48px` (zero borders, zero cards—breathing space creates structure).
- Vertical balance favors generous dark negative space (≥ 35% pure obsidian void visible at any moment).

---

## 4. Window & Layout Anatomy

### Window Chrome (Frameless Native Tauri v2)
- Outer corner radius: `14px` (`overflow: hidden`) with a continuous `1px solid rgba(255,255,255,0.12)` outer rim.
- Window shadow: native OS shadow or restrained subtle dark ambient lift when floating.
- **Top Drag Header (`40px` height, full window width):**
  - `data-tauri-drag-region` spans the bar excluding interactive control buttons.
  - Bottom edge: `1px solid var(--border-hairline)` continuous across `380px` (Compact) or `980px` (Pro).
  - Left (`pl-5`): lowercase `aether` wordmark (`#F4F4F6`).
  - Right (`pr-3`): three ultra-thin iconographic controls, each inside a `28px × 28px` hit target (visually tiny, effortless to click):
    1. **Mode Toggle (`•`):** `4px` solid circular dot (`#6E6E78` in Compact, brightened `#F4F4F6` with faint outer `10px` halo ring at `rgba(255,255,255,0.15)` in Pro). Toggles **Compact ↔ Expanded Pro** (`Ctrl+\` / `Ctrl+E` shortcut also supported).
    2. **Minimize (`—`):** `10px × 1px` horizontal stroke (`#8E8E98`, hover `#F4F4F6`).
    3. **Close to Tray (`×`):** `10px × 10px` `1px`-stroke crisp cross (`#8E8E98`, hover `#F4F4F6`—never loud red fill).

### Mode 1: Compact (`380 × 580`)

```text
╭──────────────────────────────────────────╮
│ aether                           •  —  × │  40px header + 1px hairline
├──────────────────────────────────────────┤
│                                      ▟▛  │
│                                  ▟▛▘     │  Living WebGL2
│        ╱╲      ╱▜▙▟▛            ▟▛       │  Liquid-Glass Ribbon
│  ▟▛▟▛▟▘  ╲    ╱    ▝▜▙▟▘       ▟▛        │  (full-bleed 380×360 hero zone,
│ ▛         ╲__╱       ▘▜▙▟▘               │   dissolves into #060608)
│                                          │
│                                          │
│              ╭────────────╮              │
│              │ Connected  │              │  ~120px Multi-Ring
│              │  02:41:18  │              │  Frosted Connect Orb
│              ╰────────────╯              │
│                                          │
│  ┌────────────────────────────────────┐  │
│  │ •  DE · Frankfurt           24ms ⌄ │  │  42px selector pill (20px gutter)
│  └────────────────────────────────────┘  │  20px bottom margin
╰──────────────────────────────────────────╯
```

### Mode 2: Expanded Pro (`980 × 580`)

```text
╭────────────────────────────────────┬────────────────────────────────────────────────────────────╮
│ aether                                                                                •  —  ×  │  40px continuous
├────────────────────────────────────┼────────────────────────────────────────────────────────────┤
│                                    │  Nodes   Routing   Subscriptions   Logs   Settings    Test │  48px tab bar
│       Living WebGL2 Ribbon         │  ─────                                             Latency │  + 1px hairline
│   (pixel-invariant left 380px,     ├────────────────────────────────────────────────────────────┤
│    clipped cleanly at x = 380px)   │                                                            │
│                                    │  •  DE · Frankfurt        VLESS                      16ms  │
│                                    │  •  NL · Amsterdam        VLESS                      24ms  │  Borderless
│          ╭────────────╮            │  •  FI · Helsinki         HYSTERIA2                  28ms  │  3-column rows
│          │ Connected  │            │  •  GB · London           TUIC                       32ms  │  (48px height,
│          │  02:41:18  │            │  •  US · New York         WIREGUARD                  84ms  │  generous void)
│          ╰────────────╯            │  •  JP · Tokyo            VLESS                     142ms  │
│                                    │                                                            │
│  ┌──────────────────────────────┐  │                                                            │
│  │ •  DE · Frankfurt     24ms ⌄ │  │                             ↓ 48.2 MB/s  ↑ 6.4 MB/s   TUN  │  Footer aligned
│  └──────────────────────────────┘  │                                                            │  with pill axis
╰────────────────────────────────────┴────────────────────────────────────────────────────────────╯
           380px (invariant)                           600px (right workspace)
```

### Core Component Specs

#### 1. Multi-Ring Frosted Connect Orb (`120px × 120px`)
- **Layer 1 (Ambient Halo):** `148px` soft radial gradient (`rgba(255,255,255,0.045)` → transparent) breathing gently with connection state.
- **Layer 2 (Outer Specular Rim):** `120px` circular ring with asymmetric `1px` overhead studio lighting gradient: peak `rgba(255,255,255,0.52)` at `12 o'clock`, tapering to `rgba(255,255,255,0.08)` at `3`/`9 o'clock`, with a subtle soft caustic bounce `rgba(255,255,255,0.20)` at `6 o'clock`.
- **Layer 3 (Recessed Smoked Glass Gap):** `6px` dark concentric channel separating outer and inner rings.
- **Layer 4 (Inner Frosted Disc):** `104px` disc, `backdrop-filter: blur(18px)`, radial smoked fill (`rgba(255,255,255,0.07)` at lower inner crest fading into `rgba(12,12,16,0.72)` center), crisp `1px solid rgba(255,255,255,0.12)` rim.
- **Layer 5 (Content):** Centered vertically inside the inner disc:
  - State label (`Disconnected` / `Connecting` / `Connected`) — `17px`, `#F4F4F6`.
  - Uptime readout (`02:41:18`) when connected; subtle status whisper (`Standby` or `Handshaking`) or hidden clean spacing when disconnected/connecting.
- **Disconnected Visual Tone:** Rim opacity lowers to ~`0.24`, inner disc deepens darker obsidian, breathing softens.
- **Connecting Visual Tone:** Subtle rotating conic specular highlight arc sweeps smoothly along the outer ring (1.6s velvety sweep, **not** a chunky CSS spinner!).

#### 2. Bottom Server Selector Pill (`340px × 42px`, `10px` radius)
- Fill: `var(--surface-glass)` with `backdrop-filter: blur(12px)`.
- Border: `1px solid rgba(255,255,255,0.09)` (hover `rgba(255,255,255,0.18)`).
- Contents: `6px` status dot + `10px` gap + `CC · City` (`flex-1`) + `tabular-nums` latency ms + `8px` gap + thin `12px` downward chevron `⌄` (`strokeWidth: 1.25`).
- Click behavior:
  - In **Compact Mode**: smoothly expands into **Pro Mode** focused on `Nodes` (or opens a sleek borderless quick-picker popover if triggered via keyboard).
  - In **Pro Mode**: opens the quick-switch `Ctrl+K` Command Palette / inline node jumper.

#### 3. Right Pane Tab Bar (`48px` height, `32px` side padding)
- Tabs: `Nodes` · `Routing` · `Subscriptions` · `Logs` · `Settings` (`gap: 24px`).
- Bottom rule: `1px solid var(--border-hairline)`.
- Active indicator: crisp `1px`–`1.5px` `#F4F4F6` underline flush on the bottom hairline, driven by Framer Motion `layoutId="activeTabIndicator"`.
- Right-aligned action: contextual ghost text button (`Test Latency` on `Nodes`, `Add Rule` on `Routing`, `Sync All` on `Subscriptions`, `Clear` on `Logs`). No borders, no pill boxes.

#### 4. Borderless 3-Column Server Rows (`Nodes` Tab)
- CSS Grid: `grid-template-columns: minmax(180px, 1.35fr) minmax(110px, 1fr) 72px`.
- Height: `48px` per row, `0` horizontal divider lines, `8px` horizontal inner bleed radius for hover sheen so rows float cleanly in the obsidian field.
- Column 1: `5px` circular status dot (`gap: 12px`) + `CC · City`.
- Column 2: uppercase micro protocol (`VLESS`, `HYSTERIA2`, `TUIC`, `WIREGUARD`), `10px`, tracked `0.09em`, `#6E6E78`.
- Column 3: right-aligned `tabular-nums` latency (`16ms`, `24ms`, `—`, `Timeout`).
- Active node row: slightly brightened text `#F4F4F6`, faint `rgba(255,255,255,0.035)` whisper wash, optional `2px` faint pearl crest mark on far-left dot halo.
- Scrollbar: ultra-thin `3px` translucent overlay thumb (`rgba(255,255,255,0.12)`) visible only on hover/scroll; zero native Windows scrollbar tracks.

#### 5. Secondary Tab Views (Same Borderless Obsidian Aesthetic)
- **`Routing`:** Rule mode switcher (`Rule` / `Global` / `Direct`) styled as a minimal text-underline strip, followed by borderless rows (`Match Type` · `Pattern` · `Outbound`). No nested card boxes.
- **`Subscriptions`:** Borderless profile rows (`Name` · `Node Count · Last Sync` · `Sync / Delete` ghost actions). Clean bottom-hairline input modal to add subscription URLs or import `vless://` / `hy2://` / `tuic://` / `wg://` links.
- **`Logs`:** Monospace `11.5px` borderless stream (`tabular-nums` timestamp · severity micro-tag `INFO`/`WARN`/`ERR` · concise message). Auto-scroll pause on user scroll-up; subtle bottom fade mask.
- **`Settings`:** Clean two-column hairline-separated rows (left label + subtle description, right minimal toggle pill or inline selector): `TUN Mode`, `System Proxy`, `Auto-Connect on Launch`, `Start Minimized to Tray`, `DNS`, `Core Version / Headless Throne Status`.

#### 6. Command Palette (`Ctrl+K`) & Modals
- Backdrop: `rgba(6, 6, 8, 0.72)` with `backdrop-filter: blur(10px)`.
- Panel: `440px` wide floating obsidian glass (`#0B0B0F/92`), `12px` radius, `1px solid rgba(255,255,255,0.12)`.
- Minimal top search field with single bottom hairline, keyboard-navigable borderless result rows (`Nodes`, `Switch Mode`, `Run Latency Test`, `Toggle Connection`), muted shortcut hints (`↵`, `Esc`).

---

## 5. Signature Living Ribbon Shader Specification

The ribbon is the visual soul of Aether. It must read as a **hyper-realistic, continuously alive 3D blown liquid-glass sculpture** suspended in pure `#060608` void—never a static PNG, never a flat 2D sine wave, never a noisy lava-lamp blob.

### Hard Technical Constraints
- **Renderer:** Raw **WebGL2 (`#version 300 es`)** directly on `<canvas>` (a minimal context helper such as `ogl` is acceptable if desired, though raw WebGL2 with zero runtime deps is preferred).
- **Forbidden:** **NO Three.js**, **NO PixiJS**, **NO heavy 3D engines**, **NO pre-rendered video/GIF loops**.
- **Canvas Scope:** Full-bleed across the left `380 × 580` pane (positioned behind the Connect Orb and header with `pointer-events: none` so UI stays crisp, and `pointer` coordinates listened from the pane container). Top edge softly vignettes under the `40px` header; lower region smoothly attenuates around and behind the Connect Orb so text contrast stays immaculate.

### Geometric & Optical Architecture

Use a **single full-screen triangle** executing an **analytical raymarched / signed-distance thin-sheet ribbon** *or* a **high-density procedural parametric twisted glass ribbon mesh (`180 × 32` strip × 2–3 layered translucent folds)** with custom optical glass GLSL shading.

**Recommended Canonical Architecture — Layered Parametric Twisted Glass Ribbon (with Full Analytical Ray-Optical Fragment Shading) OR Analytical Multi-Fold SDF Raymarcher:**
- **Path Spline:** Sweeping 3D S-curve entering from the lower-left edge (`x ≈ -1.15, y ≈ 0.05`), dipping gently right-downward, tucking into a sharp sculptural spiral fold near center-right (`x ≈ 0.15, y ≈ 0.25`), rising vertically toward upper-right (`x ≈ 0.12 → 0.95, y ≈ 0.45 → 0.95`), and exiting past the upper-right corner.
- **Torsion & Morphing:** Continuous 3D Frenet-frame twist (`twistAngle(s, t)`) modulated by layered **3D Simplex/Value FBM + curl-noise displacement** along the spline parameter `s ∈ [0, 1]`. Two to three harmonically coupled semi-overlapping ribbons/folds produce authentic overlapping internal refraction windows where glass layers cross.
- **Surface Normals & Thickness:** True smooth analytic derivatives (or finite-difference normals for SDF raymarch) yielding razor-sharp silky ridge highlights across folds, plus an edge-pinch thickness profile (`pow(1.0 - abs(v), 0.45)`) creating realistic blown-glass bevel rims.
- **Optical Material Response (GLSL Fragment):**
  1. **Schlick Fresnel Rim:** `F = mix(0.06, 1.0, pow(1.0 - max(dot(N, V), 0.0), 4.2))` — transparent obsidian interior with luminous razor-crisp grazing glass walls.
  2. **Anisotropic Longitudinal Specular:** Twin stretched Blinn-Phong / GGX streaks running along the ribbon tangent vector `T` (`pow(1.0 - abs(dot(T, H)), specPower)`), reproducing soft overhead studio strip-box reflections seen in both references.
  3. **Internal Caustic Ribbons:** Layered domain-warped sine-caustic ridges (`smoothstep` sharp bright filaments) drifting slowly through the interior cross-section.
  4. **Thin-Film Prismatic Dispersion:** Subtle angular RGB phase offset along grazing Fresnel edges shifting smoothly between **pearl white (`#F5F7FA`) → ice cyan (`#BFE6F2`) → cool silver smoke (`#8A929E`)**. Never saturated rainbow; keep chroma strictly ≤ 12–18%.
  5. **Soft Void Blending & Vignette:** Premultiplied additive-alpha composite dissolving into exact `#060608` (`vec3(0.0235, 0.0235, 0.0314)`) with subtle vertical luminance fade above the Connect Orb (`y < 0.34`) and imperceptible blue-noise dithering (`±0.5/255`) to eliminate 8-bit dark gradient banding.

### Canonical Uniform Contract

These exact uniform names are locked to match the React shader hook contract:

```glsl
#version 300 es
precision highp float;

uniform float uTime;              // Continuous accumulated shader clock (seconds), scaled by state speed
uniform vec2  uResolution;        // Physical canvas buffer dimensions (px, DPR-capped <= 2.0)
uniform vec2  uPointer;           // Normalized cursor coords in left pane [-1, 1], exponentially damped
uniform float uEnergy;            // Connection state energy: 0.0 Disconnected -> 0.65 Connecting -> 1.0 Connected
uniform float uTrafficIntensity;  // Normalized live throughput reactivity [0.0, 1.0], heavily damped
uniform float uPulse;             // Toggle shockwave progress [0.0 -> 1.0] (0 = inactive)
```

| Uniform | Range | Smoothing `λ` (1/s) | Purpose |
| --- | --- | --- | --- |
| `uTime` | `0 → ∞` | Accumulated `dt × flowSpeed` | Never jump `uTime` on state change; modulate `flowSpeed` smoothly to prevent phase snaps. |
| `uResolution` | `(w, h)` px | Immediate on `ResizeObserver` | Aspect-correct framing & DPR-capped anti-aliased thin rims. |
| `uPointer` | `[-1, 1]²` | `λ = 3.2` | Gentle magnetic ribbon parallax, subtle tilt of specular key light, and soft local ripple distortion. |
| `uEnergy` | `0.0 – 1.0` | `λ = 1.8` (connect) / `λ = 1.2` (disconnect) | Blends luminance, Fresnel crispness, caustic sharpness, and ice-cyan dispersion intensity. |
| `uTrafficIntensity` | `0.0 – 1.0` | `λ = 1.4` | Logarithmic mapping of live bytes/sec (`clamp(log10(1.0 + kbps) / 5.0, 0.0, 1.0)`), gently enriching caustic shimmer & fluid speed. |
| `uPulse` | `0.0 – 1.0` | Linear 1.15s envelope on toggle | Emits a luminous shockwave ring radiating upward from the Connect Orb center `(0.5, 0.25)` directly through the glass ribbon folds. |

### Exponential Damping Formula (Zero Harsh Jumps)

Inside the `requestAnimationFrame` loop, use frame-rate-independent damping:

```ts
const alpha = (lambda: number, dt: number) => 1 - Math.exp(-lambda * Math.min(dt, 0.05));

state.energy  += (targetEnergy  - state.energy)  * alpha(targetEnergy > state.energy ? 1.8 : 1.2, dt);
state.traffic += (targetTraffic - state.traffic) * alpha(1.4, dt);
state.speed   += (targetSpeed   - state.speed)   * alpha(2.2, dt);
state.pointerX += (targetPtrX   - state.pointerX) * alpha(3.2, dt);
state.pointerY += (targetPtrY   - state.pointerY) * alpha(3.2, dt);
state.time    += dt * state.speed;
```

### State-Driven Behavior Matrix

| State | `targetEnergy` | `flowSpeed` | Visual Character |
| --- | --- | --- | --- |
| **Disconnected** | `0.22` | `0.32×` | Slow, meditative dark-silver drift. Low luminance, gentle breathing fold amplitude, nearly monochrome smoked quartz (`#2A2E35` → `#8A929E`), whisper-quiet Fresnel rim. |
| **Connecting** | `0.78` | `1.35×` | Focused anticipation. A travelling luminous pearl energy band sweeps upward along the spline (`s`), fluid tension tightens, specular caustics brighten and sharpen. |
| **Connected** | `1.00` | `0.78× + 0.35× * uTrafficIntensity` | Effortless, hypnotic liquid-glass flow matching the reference mockups. Full pearl-white specular ridges, crisp ice-cyan grazing dispersion, subtle damped breathing synchronized to live throughput, and responsive parallax to cursor motion. |
| **Toggle Shockwave (`uPulse`)** | Envelope `0 → 1` | Temporary `+0.25` crest | On clicking Connect or Disconnect, an expanding Gaussian wave `exp(-pow((distFromOrb - uPulse * 1.15) * 6.5, 2.0)) * (1.0 - uPulse)` propagates upward from the Connect Orb center, briefly displacing ribbon twist and flaring Fresnel highlights as it passes through each fold. |
| **Error / Timeout** | `0.18` | `0.25×` | Graceful fade back toward quiet dark silver (never alarming flashing red shader). |

### Performance & Power Governance
- **Target Framerate:** Locked silky `60 / 120 fps` when visible on integrated and discrete GPUs (`< 2.5ms` GPU frame time).
- **DPR Cap:** `Math.min(window.devicePixelRatio || 1, 2.0)`.
- **Strict Background Pause (`0% GPU`):** Cancel `requestAnimationFrame` immediately on:
  - `document.hidden === true` (`visibilitychange`)
  - Window minimized or hidden to system tray (Tauri window focus/minimize events)
  - OS screen lock / suspended state
  Resume cleanly resetting `lastFrameTimestamp = performance.now()` so `dt` never spikes.
- **Context Loss & Fallback:** Handle `webglcontextlost` (`e.preventDefault()`) and `webglcontextrestored`. If WebGL2 is unavailable (e.g., remote desktop software renderer), render an ultra-subtle monochrome radial obsidian gradient + static translucent SVG highlight silhouette matching the ribbon S-curve so Aether never breaks or shows a blank box.

---

## 6. High-Craft UI Motion System (Framer Motion)

All interface motion obeys **calibrated optical physics**: swift start, velvety deceleration, zero rubbery overshoot, zero cartoon bounce.

### Physics Constants (`src/lib/motion.ts`)

```ts
export const AETHER_SPRING = {
  type: "spring" as const,
  stiffness: 360,
  damping: 32,
  mass: 0.8,
};

export const AETHER_SPRING_SNAPPY = {
  type: "spring" as const,
  stiffness: 460,
  damping: 38,
  mass: 0.7,
};

export const AETHER_EASE_VELVET = [0.22, 1, 0.36, 1] as const;

export const AETHER_DURATION = {
  instant: 0.14,
  fast: 0.22,
  normal: 0.34,
  expand: 0.42,
  rowStagger: 0.035,
} as const;
```

### Choreography Specs

#### 1. Connect Orb
- **Magnetic Hover Pull:** Subtle pointer offset inside the orb bounding box pulls the orb disc toward the cursor clamped strictly to `±5px` (`useMotionValue` + `useSpring(stiffness: 260, damping: 24)`). Outer halo follows at `0.45×` strength for layered glass parallax.
- **Tactile Press:** `whileTap={{ scale: 0.96 }}` with instant spring return. Triggers shader `uPulse` shockwave simultaneously on pointer release/toggle.
- **Multi-Ring Breathing:** Subtle ambient scale (`1.0 → 1.018 → 1.0`) and halo opacity pulse (`4.8s` calm sine when connected, `2.0s` gentle luminous sweep when connecting, static calm when disconnected).
- **State Text Morph:** `AnimatePresence mode="wait"` cross-fading state label with micro vertical drift (`y: 4 → 0 → -4`, `filter: blur(2px) → blur(0px)`, `0.24s`, `AETHER_EASE_VELVET`).
- **Rolling Uptime Digits:** Per-character vertical slot roll on changing digits (`tabular-nums` container width locked so `:` colons never shift).

#### 2. Compact ↔ Expanded Pro Window Transition
- **Invariant Anchor:** Left `380px` pane (ribbon canvas, Connect Orb, selector pill) is **never** horizontally re-centered or stretched during expansion—its CSS width stays locked at `380px`, pinned `left: 0`.
- **Tauri Resize Sync:** Trigger native window resize smoothly (`380 × 580` ↔ `980 × 580`).
- **Right Pane Reveal (Expand):**
  - `opacity: 0 → 1`
  - `x: 16 → 0`
  - `filter: blur(6px) → blur(0px)`
  - Duration `0.38s` with `AETHER_EASE_VELVET`, delayed `0.06s` so the window frame leads slightly.
- **Row Cascade:** Node rows enter with staggered `y: 6 → 0`, `opacity: 0 → 1`, step `35ms` capped at `210ms` total delay.
- **Collapse:** Crisp fast exit (`opacity: 1 → 0`, `x: 0 → 8`, `filter: blur(4px)`, `0.18s`) before contracting window width back to `380px`.

#### 3. Navigation & Micro-Interactions
- **Tab Indicator (`layoutId`):** Active bottom hairline uses Framer Motion `layoutId="activeTabIndicator"` with `AETHER_SPRING_SNAPPY` (`stiffness: 460, damping: 38, mass: 0.7`) so switching between `Nodes`, `Routing`, `Subscriptions`, `Logs`, and `Settings` slides one razor-crisp white beam effortlessly along the divider.
- **Tab Content Swap:** `AnimatePresence mode="wait"` crossfade with delicate `y: 5 → 0`, `opacity: 0 → 1` (`0.22s`, `AETHER_EASE_VELVET`).
- **Row Hover Sheen:** Soft cursor-following radial spotlight (`180px` circle, `rgba(255,255,255,0.04)` → transparent) clipped inside the borderless row bounds; smooth fade-out on pointer leave.
- **`Test Latency` Sweep:** Clicking `Test Latency` dims the action label gently (`Testing…`) and sends a calm vertical translucent shimmer wave cascading down the latency column row-by-row as live RTT measurements resolve with subtle spring number fade-ins.
- **Modals & `Ctrl+K` Command Palette:** Backdrop blurs in (`0.2s`), panel settles from `scale: 0.97, y: 8, opacity: 0` → `scale: 1, y: 0, opacity: 1` with `AETHER_SPRING`.

### Reduced-Motion Accessibility (`prefers-reduced-motion: reduce`)
- Wrap app root in `<MotionConfig reducedMotion="user">`.
- Disable magnetic orb pull, row stagger translation, `filter: blur()` transitions, and sweeping latency waves; substitute clean `0.15s` opacity crossfades.
- In WebGL2 shader, throttle `flowSpeed` to `0.08×` (near-still sculptural glass) and disable `uPulse` shockwave displacement, maintaining only gentle static luminance differentiation between `Disconnected`, `Connecting`, and `Connected`.

---

## 7. Accessibility & Contrast Verification

| Element | Foreground | Background | Ratio / Notes |
| --- | --- | --- | --- |
| Primary text (`aether`, `Connected`, city names) | `#F4F4F6` | `#060608` | **~18.4:1** (AAA) |
| Secondary readouts (`16ms`, hover actions) | `#9A9AA4` | `#060608` | **~7.1:1** (AAA) |
| Muted labels (`VLESS`, inactive tabs, uptime) | `#6E6E78` | `#060608` | **~4.0:1** — crisp visual hierarchy; brighten to `#8A8A94` (`5.8:1`) on hover/focus |
| Keyboard Focus Ring | `rgba(255,255,255,0.42)` | `#060608` | `focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-white/40` on every interactive control |
| Tooltip / Status ARIA | Live region | — | Connect Orb exposes `aria-pressed`, `aria-label="Toggle VPN connection"`, and `aria-live="polite"` status announcements |

All controls support full keyboard navigation (`Tab`, `Enter`/`Space`, `ArrowUp`/`ArrowDown` in node list & `Ctrl+K`, `Esc` to close modal/palette, `Ctrl+\` to toggle Compact ↔ Pro).

---

## 8. Strict Negative Rules ("NEVER" List)

1. **NO** boxed cards around node rows, stats, tabs, or settings groups. Space and `1px` hairlines only.
2. **NO** industrial screws, rivets, brushed metal plates, bevels, or skeuomorphic switches.
3. **NO** charts, sparklines, CPU gauges, or world maps on the main screen.
4. **NO** purple-to-blue, magenta, neon cyan, or "AI SaaS" gradients anywhere.
5. **NO** shield icons, padlocks, globe icons, or generic VPN clip-art.
6. **NO** emoji icons or emoji country flags (use `CC · City`).
7. **NO** chunky CSS spinning borders or bouncy spring animations.
8. **NO** Three.js or heavy 3D libraries for the shader.
9. **NO** continuous `requestAnimationFrame` burning GPU when hidden, minimized, or in the system tray.
10. **NO** nested `border` stacking or heavy white drop shadows.
