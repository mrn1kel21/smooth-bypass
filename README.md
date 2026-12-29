<div align="center">

<h1>Smooth U — Bypass Edition</h1>

<p>
  <b>English</b> | <a href="README.ru.md">Русский</a>
</p>

<p>
  A fork of <a href="https://github.com/Walifun/Smooth-U">Walifun/Smooth-U</a> (<b>v0.6.4</b>), built on <a href="https://github.com/fursonek/smooth">fursonek/smooth</a> (<b>v0.6.0</b>),<br>
  with a built-in bypass island: <b>VPN (Xray-core)</b>, <b>Zapret</b>, and <b>Telegram WS Proxy</b>.
</p>

<p>
  <a href="https://github.com/mrn1kel21/smooth-bypass/releases"><img src="https://img.shields.io/github/v/release/mrn1kel21/smooth-bypass?style=flat-square&color=f97316" alt="Release"></a>
  <a href="https://github.com/mrn1kel21/smooth-bypass/releases"><img src="https://img.shields.io/github/downloads/mrn1kel21/smooth-bypass/total?style=flat-square&color=22c55e&v=1" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/Base-Smooth--U%200.6.4-8b5cf6?style=flat-square" alt="Base">
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D6?style=flat-square&logo=windows" alt="Windows">
  <img src="https://img.shields.io/badge/Rust-1.90%2B-DEA584?style=flat-square&logo=rust" alt="Rust">
  <img src="https://img.shields.io/badge/License-GPL--3.0-blue?style=flat-square" alt="GPL-3.0">
</p>

<br />
<img src="docs/images/en/smooth-u-01-bar-en.png" alt="Smooth U — Bypass Edition full bar" width="880" />

</div>

---

## ✨ What's Inside

### Bypass Island (`[ 🛡 VPN | ⚡ | ✈ WS ]`)

<table>
  <tr>
    <td align="center"><b>VPN (Xray-core)</b><br /><img src="docs/images/en/smooth-u-02-vpn-en.png" alt="VPN menu" /></td>
    <td align="center"><b>Zapret (winws2)</b><br /><img src="docs/images/en/smooth-u-03-zapret-en.png" alt="Zapret menu" /></td>
    <td align="center"><b>Telegram WS Proxy</b><br /><img src="docs/images/en/smooth-u-04-tg-ws-en.png" alt="TG WS menu" /></td>
  </tr>
</table>

All bypass tools live on a single compact island on the bar — **`[ 🛡 VPN | ⚡ | ✈ WS ]`** — and are configured, downloaded, and updated from **Settings → Bypass**. Like every other island in **Smooth U**, it supports drag-and-drop reordering and independent horizontal positioning in **Settings → Bar**.

| Module | Backend | Features |
| :--- | :--- | :--- |
| **VPN** | [Xray-core](https://github.com/XTLS/Xray-core) (`v26.11.9`) | Parses **Happ JSON** subscriptions in a background thread (non-blocking UI), preserves the active server on refresh, groups servers (`SMART`, `BRIDGE`, `LTE`, `Other`), renders vector country flags in menus and tooltips, toggles the Windows system proxy, logs to `vpn\xray.log`, and prevents enabling a dead proxy if `xray.exe` exits early. |
| **Zapret** | [zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube) (`winws2.exe`) | Scans `general*.bat` with natural sorting (`ALT2` before `ALT10`), reads `game_filter.enabled` and `youtube_ws.enabled`, runs hidden (with automatic UAC elevation when needed), includes a native folder picker (**Browse…**), validates `bin\winws2.exe`, and launches `service.bat`. |
| **TG WS** | [tg-ws-proxy-rs](https://github.com/valnesfjord/tg-ws-proxy-rs) | Headless local MTProto WebSocket proxy (no extra windows or tray icons), auto-generated 32-hex secret, one-click `tg://proxy?...` launch in Telegram Desktop, copy link button, configurable local port (restarts live on change), optional Cloudflare fallback, and `tg-ws-proxy.log`. |

#### Bypass Highlights
- 📥 **One-click downloads** — `Xray-core`, `Zapret`, and `tg-ws-proxy-rs` download and extract directly from **Settings → Bypass** using built-in Windows `curl.exe` and `tar.exe` (zero extra dependencies).
- ⚡ **Non-blocking subscription refresh** — Happ JSON updates run on a background worker thread without freezing the bar or settings panel.
- 🚫 **No dead proxy trap** — if `xray.exe` exits on startup, Smooth U keeps the Windows system proxy off and displays the exact error from `xray.log` in a toast notification.
- 🧹 **Clean exit** — quitting Smooth U cleanly stops `xray.exe`, `winws2.exe`, and `tg-ws-proxy.exe` and disables the Windows system proxy.
- 🌍 **Localization** — bypass strings are translated into English, Russian, and Polish within Smooth U's 16-language catalog system (`crates/core/src/lang/`).
- 🛡️ **Upstream auto-updates disabled by default** — `general.updates` defaults to `false` so upstream releases never overwrite this modified build.

---

### Upstream Features (Smooth U `0.6.4` & Smooth `0.6.0`)

Because this fork is built directly on **[Walifun/Smooth-U](https://github.com/Walifun/Smooth-U)** (`0.6.4`) and **[fursonek/smooth](https://github.com/fursonek/smooth)** (`0.6.0`), you get all upstream features out of the box:

- **From [Walifun/Smooth-U](https://github.com/Walifun/Smooth-U) (`0.6.4`):**
  - **Liquid Glass** renderer (Direct3D 11) with 8 adjustable optical parameters (refraction, lens depth, dispersion, frost, light angle, specular intensity, sheen spread, border opacity) and **Fluid** motion style.
  - **Bar customization** — drag-and-drop island preview cards, independent horizontal island positioning, custom bar shadow, configurable hide delay (`0–3000 ms`), and **compact status bar** when hidden.
  - **Input language / IME switcher** next to the clock, **Device charge** island, smooth **Scrolling** settings page, **Start menu folders** & Recycle Bin empty action, Bluetooth row connect/disconnect + context menu, optional online album covers, persistent notification duration (`Stay`), and low-charge alerts.
- **From [fursonek/smooth](https://github.com/fursonek/smooth) (`0.6.0`):**
  - Floating glass bar with the morphing pill (music, timer/focus, stash, to-do, notifications, calendar, clipboard history, screenshot drag-out).
  - **16 UI languages**, corner **Show desktop** button, modeless **Settings** window, fullscreen game shortcut support (`Win`, `Alt+Tab`, `Win+N`, `Win+Ctrl+V`), AI limits (T3 Code, Claude app & Claude Code, Codex), and improved Explorer restart recovery.

---

## 🎮 Island Controls

| Control | Left-click | Right-click |
| :--- | :--- | :--- |
| **`🛡 VPN`** | Toggle VPN on / off | Server list with country flags, disconnect, async refresh subscription |
| **`⚡` (Zapret)** | Toggle Zapret on / off | Strategy list (`ALT`…`ALT10`), open `service.bat` |
| **`✈ WS` (Telegram)** | Toggle TG WS Proxy on / off | Toggle, open in Telegram, copy proxy link, open Bypass settings |

---

## 🚀 Quick Start

1. Download `smooth.exe` from [Releases](https://github.com/mrn1kel21/smooth-bypass/releases) and run it.
2. Open **Settings → Bypass** (right-click the bar → Settings).
![Settings → Bypass](docs/images/en/smooth-u-05-settings-en.png)
3. Click **Download now** next to the components you need:
   - **Xray-core** — required for VPN (`v26.11.9`);
   - **Zapret** — installs to `%LOCALAPPDATA%\Smooth U\zapret` *(or click **Browse…** to select an existing folder)*;
   - **tg-ws-proxy-rs** — required for Telegram WS Proxy.
4. For **VPN**, paste your Happ JSON subscription URL and click **Refresh**.
5. For **Telegram**, click **Open in Telegram** to add the local proxy in one click.

> **SmartScreen & Antivirus:** The binary is unsigned, so Windows SmartScreen may prompt on first launch (*More info → Run anyway*). Some antivirus tools also flag `WinDivert` / `winws2.exe` or `xray.exe` as false positives — add `%LOCALAPPDATA%\Smooth U` to exclusions if needed.

---

## 🔄 Migrating from Older Smooth-Bypass (`0.5.0`)

Because **Smooth U** uses its own data folder (`%LOCALAPPDATA%\Smooth U\`), settings and downloaded tools from the older `%LOCALAPPDATA%\Smooth\` folder are not imported automatically. To copy them over without touching the old install:

```powershell
New-Item -ItemType Directory -Force "$env:LOCALAPPDATA\Smooth U" | Out-Null
Copy-Item "$env:LOCALAPPDATA\Smooth\vpn" "$env:LOCALAPPDATA\Smooth U\" -Recurse -Force
Copy-Item "$env:LOCALAPPDATA\Smooth\tg-ws-proxy" "$env:LOCALAPPDATA\Smooth U\" -Recurse -Force
Copy-Item "$env:LOCALAPPDATA\Smooth\config.toml" "$env:LOCALAPPDATA\Smooth U\config.toml" -Force
```

*(Double-check **Settings → About → Look for new versions** is turned **off** if you copied an older `config.toml`.)*

---

## 🗂 Data & Logs

All files live under `%LOCALAPPDATA%\Smooth U\` *(accessible via **Settings → Privacy → Open folder**)*:

```text
%LOCALAPPDATA%\Smooth U\
├── config.toml            # Smooth U settings, subscription URL, Zapret path, TG port/secret
├── vpn\
│   ├── xray.exe           # Xray-core v26.11.9
│   ├── subscription.json  # Cached Happ JSON subscription
│   ├── active.json        # Active server config
│   └── xray.log           # Last Xray startup/runtime log
├── zapret\                # Auto-installed Zapret folder (optional)
└── tg-ws-proxy\
    ├── tg-ws-proxy.exe    # tg-ws-proxy-rs
    └── tg-ws-proxy.log    # Telegram WS Proxy log
```

---

## 🛠 Build From Source

Requires **Rust 1.90+** on Windows 10/11 (x64):

```powershell
git clone https://github.com/mrn1kel21/smooth-bypass.git
cd smooth-bypass
cargo test --workspace
cargo build --release
```

The compiled binary is written to:
```text
target\release\smooth.exe
```

---

## 🩺 Troubleshooting

- **VPN starts, but websites don't load:**  
  Check `%LOCALAPPDATA%\Smooth U\vpn\xray.log`. This fork pins **Xray-core `v26.11.9`** because `v26.12.22` removed `settings.vnext`/`servers`, which many subscriptions still use. If you replaced `xray.exe` manually, click **Update now** in **Settings → Bypass**.
- **Telegram stays on "Connecting…":**  
  Disable **Cloudflare fallback** first so direct WebSocket is used, or run diagnostics in PowerShell:
  ```powershell
  cd "$env:LOCALAPPDATA\Smooth U\tg-ws-proxy"
  .\tg-ws-proxy.exe --check --default-domains
  Get-Content .\tg-ws-proxy.log -Tail 30
  ```
- **Zapret doesn't start or shows no configs:**  
  Verify the selected folder contains `general*.bat` and `bin\winws2.exe`.
- **Liquid Glass feels heavy on older GPUs:**  
  Switch **Settings → Appearance → Background** from **Liquid** to **Live** or **Wallpaper**.

---

## 🙏 Credits & License

- Base fork (Smooth U `0.6.4`): **[Walifun/Smooth-U](https://github.com/Walifun/Smooth-U)**
- Upstream project (Smooth `0.6.0`): **[fursonek/smooth](https://github.com/fursonek/smooth)**
- VPN core: **[XTLS/Xray-core](https://github.com/XTLS/Xray-core)**
- Zapret bundle: **[Flowseal/zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube)**
- Telegram WS Proxy: **[valnesfjord/tg-ws-proxy-rs](https://github.com/valnesfjord/tg-ws-proxy-rs)** (port of [Flowseal/tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy))

Licensed under **GPL-3.0** — see [`LICENSE`](LICENSE).  
Independent project; not affiliated with Microsoft, Telegram, or any VPN provider.