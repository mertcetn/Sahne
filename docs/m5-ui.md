# M5 Windows System Tray and Wallpaper Settings UI

`wallpaper-tray` (`apps/wallpaper-tray`) provides a lightweight native Windows system tray icon and settings/library window built with zero new external dependencies.

## Architecture and Isolation

- `apps/wallpaper-tray` is 100% safe Rust (`unsafe_code = "forbid"`), managing `UserSettings` JSON (`MAX_SETTINGS_BYTES = 256 KiB`), hardware-informed `ResourceBudget` defaults, and `ActionableReport` formatting.
- All Win32 window/tray FFI (`Shell_NotifyIconW`, `CreateWindowExW`, `CreatePopupMenu`) is isolated in `crates/wallpaper-platform/src/tray_ui.rs`.
- Untrusted HTML/CSS/PNG/JS content is never parsed inside `wallpaper-tray`; desktop playback is delegated to the separate `wallpaper-preview` process (`--desktop`).

## Features

- **System Tray Icon & Menu:** Left double-click opens the settings window; right-click opens a menu to open settings, start/stop desktop preview, or exit.
- **Wallpaper Library & Selection:** Lists installed `UserSettings::library` entries, persists `selectedWallpaperId`, and switches `MultiMonitorMode` (`Repeat` / `Span`).
- **Resource Budget Summary:** Displays active `maxWorkerMemoryMib`, `maxDecodedImageBytes`, `maxWorkerCpuPercent`, and `maxFps` limits.

## Verification

- `wallpaper-tray --smoke-test --settings <path>`: Initializes or loads settings, verifies Win32 window and system tray icon creation, cleans up the tray icon, and exits cleanly.
