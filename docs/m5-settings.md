# M5 User Settings, Wallpaper Selection, and Actionable Error Reporting

This document describes the version-1 user settings schema, wallpaper library metadata, resource budget configuration, CLI commands, and actionable error reporting introduced in M5.

## User Settings Schema (`formatVersion: 1`)

`wallpaper_format::UserSettings` defines a strict, bounded JSON schema (`MAX_SETTINGS_BYTES = 256 KiB`, `#[serde(deny_unknown_fields)]`):

```json
{
  "formatVersion": 1,
  "selectedWallpaperId": null,
  "multiMonitorMode": "repeat",
  "resourceBudget": {
    "maxPackageBytes": 67108864,
    "maxDecodedImageBytes": 134217728,
    "maxWorkerMemoryMib": 512,
    "maxWorkerCpuPercent": 25,
    "maxFps": 60
  },
  "library": []
}
```

### Fields

- `formatVersion`: Must be `1`.
- `selectedWallpaperId`: `null` or a valid wallpaper `id` present in `library`.
- `multiMonitorMode`: `"repeat"` (default) or `"span"`.
- `resourceBudget`:
  - `maxPackageBytes`: `1..=67108864` (up to 64 MiB).
  - `maxDecodedImageBytes`: `1..=268435456` (up to 256 MiB).
  - `maxWorkerMemoryMib`: `64..=2048` MiB (default `512`).
  - `maxWorkerCpuPercent`: `5..=100`% (default `25`).
  - `maxFps`: `1..=60` (default `60`).
- `library`: Up to `512` unique `WallpaperEntry` items (`id`, `name`, relative `packagePath`, `hasScript`, `preferredFps`, `contentBytes`, `entryCount`).

Invalid or out-of-range budgets are rejected with structured errors rather than silently clamped or discarded.

## Actionable Error Reporting

`wallpaper_format::ActionableReport` maps both package diagnostics (`wallpaper_format::Diagnostic`) and settings/selection errors (`wallpaper_format::SettingsError`) into structured user-facing reports:

- **Category**: `Package structure`, `Manifest validation`, `Resource budget`, `Settings validation`, or `Wallpaper selection`.
- **Code**: Stable error code string (e.g., `BudgetExceeded`, `ManifestSchema`, `InvalidBudget`, `UnknownSelectedWallpaper`).
- **Location**: Optional entry index, `line:column`, and field name. Untrusted input values are never echoed.
- **Remediation**: Concrete next step to resolve the issue.

## CLI Commands (`wallpaper-cli`)

- `wallpaper-cli --init-settings <file>`: Creates a new default version-1 settings JSON file (fails if the file already exists).
- `wallpaper-cli --check-settings <file>`: Performs a bounded read (`256 KiB` cap) and validates settings, budgets, and library entries.
- `wallpaper-cli --select-wallpaper <file> <id|--clear>`: Selects an installed wallpaper by `id` or clears `selectedWallpaperId`.
- `wallpaper-cli --remove-wallpaper <file> <id>`: Removes a wallpaper entry from `library` and clears `selectedWallpaperId` if it was active.
- `wallpaper-cli --import-trusted-package <settings-file> <absolute-folder> <library-relative-path>`: Validates, compiles, checks media assets and `resourceBudget` limits against a trusted local package folder on Windows, and upserts the entry into `library`.
- `wallpaper-cli --check-trusted-package` / `--export-trusted-package` / `--verify-trusted-package` / `--check-trusted-script-package`: Emit `ActionableReport` output when package or manifest validation fails with a `wallpaper_format::Diagnostic`.
