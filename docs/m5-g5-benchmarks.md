# M5 G5 Reference Scenes and Release-Build Benchmarks

This document records the equivalent HTML/CSS/JS reference scenes under `benchmarks/g5/` and the reproducible `--release` benchmark harness in `tools/run-g5-benchmark.ps1`.

## Equivalent Reference Scenes (`benchmarks/g5/`)

1. `benchmarks/g5/static-image/index.html`: Static framed layout with gradient and rounded swatch.
2. `benchmarks/g5/digital-clock/index.html`: 1 Hz UTC digital clock text update.
3. `benchmarks/g5/transform-opacity/index.html`: CSS `@keyframes` translate, scale, and opacity animation.
4. `benchmarks/g5/dense-moving/index.html`: 64 moving elements driven by `requestAnimationFrame`.

## Measured Sahne Release-Build Results (`Seconds=3`)

Measured on December 4, 2026 on the local Windows host (`16,167 MiB` RAM, `8` logical CPUs) using `tools/run-g5-benchmark.ps1 -Seconds 3`:

| Scenario | Wall (ms) | CPU (ms) | Peak Working Set (MiB) | Peak Private Bytes (MiB) |
| --- | ---: | ---: | ---: | ---: |
| `cli-compile-image` | 245.6 | 15.62 | 2.62 | 0.47 |
| `cli-compile-groups` | 128.5 | 15.62 | 2.62 | 0.48 |
| `preview-static-image` | 3435.2 | 750.00 | 205.70 | 377.70 |
| `preview-digital-clock` | 3194.0 | 593.75 | 193.57 | 374.73 |
| `preview-transform-opacity` | 3234.4 | 656.25 | 225.12 | 397.79 |
| `preview-groups-effects` | 3218.0 | 671.88 | 208.70 | 392.68 |

## Scope Note

- These measurements cover native Sahne `--release` binaries (`wallpaper-cli.exe` and `wallpaper-preview.exe` with D3D12/wgpu).
- Side-by-side Edge WebView2 process-tree measurements and GPU-time / idle-wakeup profiling against the `benchmarks/g5/` HTML files remain to be recorded on the same hardware before making comparative performance claims.
