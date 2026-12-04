# Sahne Windows User and Creator Guide

## Installation, Update, and Removal (Windows x64)

### Installation
1. Download `sahne-windows-x64-<revision>.zip` and `SHA256SUMS.txt` from the GitHub Release.
2. Verify the archive checksum in PowerShell:
   ```powershell
   Get-FileHash .\sahne-windows-x64-<revision>.zip -Algorithm SHA256
   ```
   Confirm the hash matches `SHA256SUMS.txt`.
3. Extract the archive to a local folder (for example `C:\Program Files\Sahne` or `%LOCALAPPDATA%\Programs\Sahne`). Keep `wallpaper-tray.exe`, `wallpaper-preview.exe`, `wallpaper-sandbox-probe.exe`, and `wallpaper-cli.exe` in the same directory.
4. Run `wallpaper-tray.exe` to open the settings window and register the system tray icon. User settings are stored at `%LOCALAPPDATA%\Sahne\settings.json`.

### Update
1. Exit `wallpaper-tray.exe` from the system tray menu (`Exit`) and stop any running `wallpaper-preview.exe`.
2. Verify the new release ZIP checksum and extract its files over your installation directory. Your existing `%LOCALAPPDATA%\Sahne\settings.json` is preserved across updates.

### Removal
1. Exit `wallpaper-tray.exe` from the system tray menu.
2. Delete the extracted installation directory.
3. Optionally delete `%LOCALAPPDATA%\Sahne` to remove saved user settings and library metadata.

## Creator Guide (Native Wallpaper Packages)

1. Create a folder containing `manifest.json` (`formatVersion: 1`, `apiVersion: 1`, `id`, `name`, `entry`, `preferredFps`, `"permissions": []`, optional `script`) and your `.html`, `.css`, `.png`, and `.js` assets.
2. Supported CSS and animation features are documented in [M5 Feature Contract](m5-feature-contract.md) (percentage sizing, Flexbox subset, linear gradients, limited borders/rounding, `#id`/`tag.class`/`.class`/`tag` selectors, `@keyframes`, and restricted frame callbacks).
3. Validate and import a trusted local package into your settings library:
   ```powershell
   wallpaper-cli.exe --check-trusted-package C:\path\to\package flat
   wallpaper-cli.exe --import-trusted-package "$env:LOCALAPPDATA\Sahne\settings.json" C:\path\to\package wallpapers/my-scene
   ```

## Known Limitations

- **Supported Target:** Windows 11 / Windows Server 2025 x64 with DirectX 12 (`wgpu`). Linux (M6) and Android (M7) are not yet supported.
- **Font Support:** Only the bundled `Noto Sans` font (`en-US` shaping) is loaded in `wallpaper-preview`; arbitrary external package fonts and a custom font helper are not yet enabled.
- **Archive & Benchmarking Scope:** Side-by-side Edge WebView2 G5 comparison, multi-hour soak across additional GPU/driver hardware, and `release` workflow artifact signing remain open as documented in [M5 G5 Benchmarks](m5-g5-benchmarks.md) and [M5 Soak and Lifecycle](m5-soak-and-lifecycle.md).
