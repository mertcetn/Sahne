# M5 Six-Monitor Repeat and Panorama Span Verification

This document records the verification of `MultiMonitorMode::Repeat` and `MultiMonitorMode::Span` across six horizontal `2560 x 1440` outputs (`15,360 x 1440` total desktop space), including resource use and exceeded-budget behavior.

## Display Setup

- **Live host verification (`--check-display-session`)**: Verified on the active 2-monitor Windows host (`2` outputs, `3840 x 1080` combined span at `x = -1920, y = 0`).
- **Six-output verification (`--check-six-monitor-layout` and `wallpaper-platform` unit tests)**: Deterministic model of six horizontal `2560 x 1440` outputs (`DISPLAY1..DISPLAY6`, `x = 0, 2560, 5120, 7680, 10240, 12800`, `y = 0`).

## Measured Behavior and Resource Use

| Mode | Targets | Layout Bounds | Decoded Asset / Tile Plan | Behavior Under Fullscreen Occlusion |
| --- | --- | --- | --- | --- |
| `Repeat` | 6 (`DISPLAY1..DISPLAY6`) | `2560 x 1440` per output | Shared scene/asset cache across outputs | Occluding `DISPLAY3` pauses only `DISPLAY3` (`5` active outputs remain) |
| `Span` | 1 (`"span"`) | `15,360 x 1440` | `88,473,600` bytes (`84.375 MiB`), split into `4` GPU tiles (`4096 x 1440` x 3 + `3072 x 1440` x 1) within a `4096` axis cap | Pauses when all spanned monitors are occluded |

## Behavior When Selected Budget Is Exceeded

- Under the default `128 MiB` (`134,217,728` byte) decoded image budget, the `15,360 x 1440` tiled panorama evaluates as `BudgetVerdict::WithinBudget` (`requires_tiling: true`).
- When the user lowers `maxDecodedImageBytes` to `64 MiB` (`67,108,864` bytes):
  - `plan_image_tiles` rejects the `88,473,600`-byte panorama with `Error::BudgetExceeded` before allocating pixel buffers.
  - `evaluate_pre_activation` returns `BudgetVerdict::Exceeded { reason: "Decoded image memory exceeds maxDecodedImageBytes", requested: 88473600, limit: 67108864 }`.
  - The active `SessionController` and `SessionCache` retain the previously accepted scene and continue rendering without discarding or corrupting active playback.
