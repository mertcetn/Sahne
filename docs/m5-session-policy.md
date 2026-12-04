# M5 Multi-Monitor Session Ownership, Caches, and Lifecycle Policy

This document describes the M5 multi-monitor session ownership, bounded session cache, fullscreen occlusion policy, lock/display-off pause, and suspend/resume recovery model implemented in `wallpaper-platform` and wired into `wallpaper-preview` and `wallpaper-cli`.

## Multi-Monitor Session Ownership (`session_policy.rs`, `display_monitors.rs`)

- **Monitor Enumeration (`enumerate_monitors`)**: On Windows, `EnumDisplayMonitors` and `GetMonitorInfoW` collect each active monitor's device name, primary flag, physical bounds (`rcMonitor`), and work area (`rcWork`).
- **Target Placement (`compute_session_targets`)**:
  - `MultiMonitorMode::Repeat`: Creates one `SessionTarget` per active monitor using that monitor's physical bounds.
  - `MultiMonitorMode::Span`: Creates a single `"span"` `SessionTarget` covering the bounding union of all active monitors.

## Bounded Session Caches (`SessionCache<T>`)

- `SessionCache<T>` stores compiled/prepared per-target state with a bounded `max_entries` capacity and a monotonic `epoch`.
- Any monitor topology change (`MonitorsChanged`), `MultiMonitorMode` switch (`set_mode`), or system resume (`SystemSuspended(false)`) increments `cache_epoch`, causing `sync_epoch` to invalidate stale entries before reuse.

## Fullscreen Occlusion, Lock/Display-Off Pause, and Suspend/Resume Recovery

- **Fullscreen Occlusion (`query_foreground_window`, `detect_occluded_monitors`)**:
  - Inspects the Windows foreground window (`GetForegroundWindow`, `IsWindowVisible`, `IsIconic`, `GetWindowThreadProcessId`, `GetClassNameW`, `GetWindowRect`), ignoring our own process and Explorer desktop shell windows (`Progman`, `WorkerW`).
  - In `Repeat` mode, only monitors completely covered by an unrelated fullscreen window are paused.
  - In `Span` mode, the shared span pauses when all covered monitors are occluded.
- **Lock and Display-Off Pause (`SessionController::apply`)**:
  - `SessionLocked(true)` and `DisplayOff(true)` pause active rendering without discarding valid session caches. Rendering resumes only after all pause reasons clear.
- **Suspend/Resume Recovery**:
  - `SystemSuspended(true)` pauses rendering; `SystemSuspended(false)` emits `SessionAction::RecoverSession`, increments `recovery_count` and `cache_epoch`, and prompts `wallpaper-preview` to verify `Desktop::alive()` and recover the surface if the Explorer `WorkerW` owner changed during sleep.

## Verification Command

- `wallpaper-cli --check-display-session` (Windows): Enumerates live monitors, computes `Repeat` and `Span` targets, and reports any foreground fullscreen occlusion.
