<div align="center">

<br />

<img src="app-icon.png" alt="Aether" width="112" height="112" />

# aether

**Silence, glass, and speed.**  
Ultra-minimalist, shader-driven Windows desktop VPN client.

<p>
  <a href="https://github.com/xrofceo/aether/releases/latest">
    <img src="https://img.shields.io/github/v/release/xrofceo/aether?style=flat-square&color=111116&labelColor=060608&label=release" alt="Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-111116?style=flat-square&labelColor=060608" alt="Windows 10/11" />
  <img src="https://img.shields.io/badge/shell%20RAM-6.2%20MB-4EA885?style=flat-square&labelColor=060608" alt="6.2 MB Shell RAM" />
  <img src="https://img.shields.io/badge/shaders-WebGL2%20%2F%20WGSL-7DD3FC?style=flat-square&labelColor=060608" alt="WebGL2 & WGSL" />
</p>

<br />

<a href="https://github.com/xrofceo/aether/releases/latest"><strong>Download / Скачать</strong></a>
&nbsp;&nbsp;·&nbsp;&nbsp;
<a href="#english">English</a>
&nbsp;&nbsp;·&nbsp;&nbsp;
<a href="#русский">Русский</a>
&nbsp;&nbsp;·&nbsp;&nbsp;
<a href="#editions">Editions</a>
&nbsp;&nbsp;·&nbsp;&nbsp;
<a href="#build-from-source">Build</a>

<br />
<br />

</div>

---

<div align="center">

<table>
  <tr>
    <td align="center" width="32%">
      <img src="assets/compact.png" alt="Aether Compact Mode" width="240" />
      <br />
      <sub><strong>Compact</strong> · 380 × 580</sub>
    </td>
    <td align="center" width="68%">
      <img src="assets/pro.jpg" alt="Aether Pro Mode" width="520" />
      <br />
      <sub><strong>Pro Workspace</strong> · 980 × 580</sub>
    </td>
  </tr>
</table>

</div>

---

<a id="english"></a>

## English

### Philosophy

Most desktop VPN clients look like crowded control panels from 2014.  
**Aether** strips the noise away: pure obsidian negative space (`#060608`), hairline dividers, a single living optical glass sculpture, and one frosted connect orb — while keeping every power-user feature one click away in Pro Mode.

### Editions

Install either edition from the unified dark-glass installer **`AetherSetup.exe`**:

<div align="center">
  <img src="assets/installer.png" alt="AetherSetup Installer" width="620" />
</div>

<br />

| Edition | Stack | Footprint | GPU | Best for |
| --- | --- | --- | --- | --- |
| **Aether** *(Recommended)* | Tauri v2 · Rust · React · WebGL2 | Low-power GPU · 6.2 MB shell | WebGL2 | Full optical glass shaders, themes, routing, QR, speedtest & auto-updates |
| **Aether Lite** | Pure Win32 GDI · Rust | `1.76 MB` exe · ~3 MB private RAM | `0% GPU` | Instant launch, laptops, battery life & low-end PCs |

Both editions share the same local configuration, servers, subscriptions, and routing rules.

### Features

- **9 Procedural Blown-Glass Shaders** — `Liquid Glass`, `Chrome Silk`, `Prism Crystal`, `Obsidian Knot`, `Orbital Rings`, `Glass Horizon`, `Liquid Lens`, `Mobius Glass`, `Traffic Aurora`, and `Minimal Off` (`0% GPU`).
- **Themes & Customization** — `Obsidian`, `Midnight`, `Graphite`, `Espresso`, and `Nordic Frost` (light), custom glass tint, luminance, motion speed, Windows 11 Mica/Acrylic backdrop, and portable theme codes (`AETHER1:...`).
- **Adaptive Power Discipline** — Automatically caps FPS and pauses rendering (`0% GPU`) when minimized to tray or hidden.
- **Three Window Modes** — **Compact** (`380 × 580`), **Pro** (`980 × 580`), and **Mini Pill** (`280 × 44`, always-on-top).
- **Auto Best Server** — One-click latency sweep that picks and connects to the lowest-ping reachable node.
- **Clean Network Modes** — Mutually exclusive **TUN Mode** and native **Windows System Proxy** with crash/exit registry cleanup and 1-click admin relaunch for TUN & Kill Switch.
- **Smart Routing** — One-click presets (`RU без VPN`, `YT + AI`, `Банки`, `Игры`, `LAN Direct`, `Ads Block`), Per-App split tunneling, inline route checker, drag-and-drop rule ordering, rule-sets & geo-assets updater, and live connections view.
- **Diagnostics & Extras** — Direct vs. tunnel IP check, country verification, DNS leak indicator, built-in 5 MB speed test, live traffic sparkline popover, favorites pinning, QR sharing & scanning, Wi-Fi automation rules, auto-failover, sleep/resume reconnect, temporary pause (`5 / 15 / 60 min`), and `RU / EN` localization.
- **Win32 Job Object Supervision & Auto-Updater** — No orphaned background processes on exit/crash, SHA-256 verified GitHub Releases updates, and deep-link import (`aether://`, `vless://`, `vmess://`, `trojan://`, `hysteria2://`, `tuic://`, `ss://`, `wg://`).

### Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl + K` | Command palette |
| `Ctrl + \` | Toggle Compact ↔ Pro Mode |
| `Ctrl + Alt + V` | Global connect / disconnect |
| `Ctrl + Alt + B` | Global Auto Best server |
| `Ctrl + Alt + A` | Show / hide Aether |

### Quick Start

1. Open [**Releases**](https://github.com/xrofceo/aether/releases/latest).
2. Download **`AetherSetup.exe`** *(or standalone `Aether_<ver>_x64-setup.exe` / `aether-lite.exe`)*.
3. Choose **Aether** or **Aether Lite**, pick install scope (`Per-User` or `Program Files`), and launch.
4. Import a server link or subscription URL, hit **Auto Best**, and click the orb.

---

<a id="русский"></a>

## Русский

### Идея

Большинство VPN-клиентов под Windows выглядят как перегруженные панели из 2014 года.  
**Aether** убирает весь визуальный шум: чистый обсидиановый фон (`#060608`), тонкие линии, живое оптическое стекло и одна кнопка подключения — при этом все продвинутые функции доступны в один клик в Pro-режиме.

<a id="editions"></a>

### Версии

Обе версии ставятся из единого кастомного установщика **`AetherSetup.exe`**:

| Версия | Стек | Потребление | GPU | Для чего |
| --- | --- | --- | --- | --- |
| **Aether** *(Рекомендуется)* | Tauri v2 · Rust · React · WebGL2 | `6,2 МБ` сам клиент | WebGL2 (low-power) | Все стеклянные шейдеры, темы, маршрутизация, QR, speedtest и автообновления |
| **Aether Lite** | Чистый Win32 GDI · Rust | `1.76 MB` exe · ~3 МБ RAM | `0% GPU` | Мгновенный запуск, ноутбуки, автономность и слабые ПК |

Обе версии используют общие серверы, подписки и правила маршрутизации.

### Возможности

- **9 процедурных шейдеров стекла** — `Liquid Glass`, `Chrome Silk`, `Prism Crystal`, `Obsidian Knot`, `Orbital Rings`, `Glass Horizon`, `Liquid Lens`, `Mobius Glass`, `Traffic Aurora` и `Minimal Off` (`0% GPU`).
- **Темы и кастомизация** — `Obsidian`, `Midnight`, `Graphite`, `Espresso`, светлая `Nordic Frost`, цвет и яркость стекла, скорость анимации, Windows 11 Mica/Acrylic и переносные коды тем (`AETHER1:...`).
- **Экономия ресурсов** — адаптивное ограничение FPS и полная пауза рендера (`0% GPU`) при сворачивании в трей.
- **Три режима окна** — **Compact** (`380 × 580`), **Pro** (`980 × 580`) и **Mini Pill** (`280 × 44`, поверх всех окон).
- **Автолучший сервер** — проверка пинга в один клик с автоматическим выбором и подключением к самой быстрой ноде.
- **Чистые режимы сети** — взаимное исключение **TUN** и системного прокси Windows, автоочистка реестра при выходе/сбое и перезапуск от имени администратора в один клик.
- **Гибкая маршрутизация** — пресеты (`RU без VPN`, `YT + AI`, `Банки`, `Игры`, `LAN Direct`, `Ads Block`), сплит-туннелирование по приложениям, проверка маршрута домена/IP, drag-and-drop порядка правил, обновление rule-sets/geo и список активных соединений.
- **Диагностика и удобства** — сравнение прямого и VPN IP, проверка утечек DNS, встроенный speedtest (5 МБ), график трафика, избранные ноды, экспорт и сканирование QR-кодов, правила по Wi-Fi, автопереключение при обрыве, пауза (`5 / 15 / 60 мин`) и язык `RU / EN`.
- **Надёжность и обновления** — привязка процессов ядра к Win32 Job Object (ничего не зависает в фоне), автообновления с проверкой SHA-256 с GitHub Releases и поддержка ссылок (`aether://`, `vless://`, `vmess://`, `trojan://`, `hysteria2://`, `tuic://`, `ss://`, `wg://`).

### Горячие клавиши

| Сочетание | Действие |
| --- | --- |
| `Ctrl + K` | Командная палитра |
| `Ctrl + \` | Переключить Compact ↔ Pro |
| `Ctrl + Alt + V` | Подключить / отключить VPN |
| `Ctrl + Alt + B` | Автолучший сервер |
| `Ctrl + Alt + A` | Показать / скрыть Aether |

### Быстрый старт

1. Откройте [**Releases**](https://github.com/xrofceo/aether/releases/latest).
2. Скачайте **`AetherSetup.exe`** *(либо отдельно `Aether_<ver>_x64-setup.exe` / `aether-lite.exe`)*.
3. Выберите **Aether** или **Aether Lite**, папку установки (`Per-User` или `Program Files`) и запустите.
4. Добавьте ссылку на сервер или подписку, нажмите **Автолучший** и кликните по сфере.

---

<a id="build-from-source"></a>

## Build from Source / Сборка из исходников

**Prerequisites:** Rust (stable), Node.js 20+, Windows 10/11 SDK.

```powershell
# Aether Lite & AetherSetup.exe
cd native
cargo build --release -p aether-lite -p aether-installer

# Aether Desktop (Tauri v2 NSIS)
cd ..
npm.cmd install
npm.cmd run build
npx.cmd tauri build --bundles nsis
```

Automated releases are built via GitHub Actions on every version tag:

```powershell
git tag v0.3.2
git push origin v0.3.2
```

---

<div align="center">

<sub>Built for calm desktops · <a href="https://github.com/xrofceo/aether/releases">Releases</a> · <a href="https://github.com/xrofceo/aether/issues">Issues</a></sub>

</div>
