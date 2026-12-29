# Smooth U for Windows 11

### 0.6.4

Smooth U skips invalid HID descriptors when refreshing battery levels. Liquid Glass now runs background capture in a separate process that exits when switching to another style. Select **Notifications → For how long → Stay** to keep ordinary notifications visible until opened or dismissed. Update checks can fall back to a signed mirror when GitHub is unavailable.

### 0.6.3

Enable **Show in the pill** under Notifications and allow Windows notification access. Smooth U hides recognized Windows banners while keeping Notification Center history. Turn the option off or quit to restore Windows banners. Apps that draw their own popups may still show them.

QQ, WeChat, DingTalk, WeCom, TIM and Feishu can trigger a generic alert through taskbar flashes or tray activity. Clicking a chat alert attempts to bring back the original client. This avoids opening another QQ sign-in window. Silent clients may send no detectable signal.

Click a Bluetooth device row to connect or disconnect. Right-click for more actions. If an elevated app is missing from the tray, use the shield in Quick Settings and approve the one-time refresh. Windows may still restrict some tray actions.

Click the clock to see the current month. Pick a date to view or add events, or use the Home icon to return to the main panel.

### 0.6.2

Choose **Fluid** under Appearance → Motion → Character for spring deformation with any background. This replaces the Stretch slider. Live blur can briefly show a blurred wallpaper while the desktop starts. The bar now restores its proportions and hit areas after display changes and wake.

With the Windows key shortcut enabled, Smooth U checks for native Start over a full-screen application and attempts to take over. Native Start may flash briefly. Press Win again, press Esc or click outside to return to the game.

### 0.6.1

Click the music pill to open the player. The expanded view contains previous, play or pause, next, supported playback modes and per-player volume. NetEase Cloud Music can use its desktop playback controls when Windows has no media session. Open the player to seek within a track. An ambiguous audio session disables the volume slider. Open the mixer to mute individual apps.

Choose Liquid under Appearance to tune refraction, depth, dispersion, frost, light angle and intensity, sheen spread and border opacity. The [new renderer](liquid-glass.md) captures local regions at native resolution. Choose date format under General, and per-app wheel behavior under Scrolling. Add Device charge under Bar and enable low battery warnings in Notifications. Connected devices must expose battery data. These features build on [basarersek/smooth](https://github.com/basarersek/smooth) and [ShouHe158/Smooth-U](https://github.com/ShouHe158/Smooth-U).

### Desktop music in 0.5.2

When Windows media metadata is missing, Smooth U can match local audio sessions with track titles in NetEase Cloud Music, QQ Music, KuGou, Kuwo, Spotify and foobar2000. Recognition depends on title format. Playback state is estimated from audio activity. Use Open to return to the player. Native sessions retain their own artwork and controls. Use the source button in the expanded pill to switch players.

### Smooth U 0.5.1

Includes [Smooth 0.5.0](https://github.com/fursonek/smooth/releases/tag/v0.5.0). Pin tray icons in Quick settings or open the volume arrow to mix apps. Under Settings → Bar, choose per-screen apps, floating panels, icon size and optional middle-click closing. The latter closes all windows of the selected app. Start remains centered, and floating Quick settings and Clock follow the compact bar.

[Download](https://github.com/Walifun/Smooth-U/releases/latest) · [中文](../README.md) · [Build instructions](../CONTRIBUTING.md)

Smooth U is an independent fork of [Smooth](https://github.com/fursonek/smooth/tree/bb7839b2af36fa1b388bcac12f394ab8915d536e), modified by Walifun on December 25–26, 2026. It supports English, Polish and Simplified Chinese.

![Smooth U bar](images/u-bar.png)

## Getting started

Extract **Smooth-U-x64.zip** and run **Smooth U.exe** on Windows 11 x64. Quit any older copy first. Use the setup screens to choose which taskbar and shortcuts to use. Launch the program again to open settings. Right-click the clock to quit. If the taskbar stays hidden after a crash, run `& '.\Smooth U.exe' --restore` in PowerShell from the extracted folder.

## Changes from Smooth 0.4.0

- Start expands from the apps bar and leaves window buttons accessible. Reorder pins by dragging between icons, or drop onto an icon to create a folder. Collapse sections independently. With only pins expanded, up to 30 slots fit before scrolling on sufficiently tall screens.
- Right-click the Windows Recycle Bin in Start to empty it with the system confirmation dialog.
- Drag bar components in settings, tune their horizontal positions and adjust shadow offsets and opacity. The compact status bar has independent placement and display options. Its nearby screen edge ignores accidental reveals.
- Set the auto-hide delay from 0 to 3000 ms. Choose a keyboard layout beside the clock.
- Choose standard startup or fast sign-in. Fast mode uses a current-user scheduled task and temporarily raises process priority while starting.

## Data and updates

Settings live in `%LOCALAPPDATA%\Smooth U`. To migrate, disable startup in the old copy, quit both, back up both folders and copy only the old `config.toml` from `%LOCALAPPDATA%\Smooth`. Then set startup in Smooth U. Keep private data out of bug reports.

Updates use this fork's releases. Disable checks in Settings → About. Binaries are unsigned. The complete source is available from the matching release tag under [GPL-3.0-only](../LICENSE). Original component licenses remain in their respective directories.
