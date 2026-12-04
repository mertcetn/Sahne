# M5 Resource Monitoring (Soak) and Lifecycle Regressions

This document records the release-build resource monitoring and lifecycle regression harness in `tools/run-soak-monitor.ps1` and the measured run on the local Windows host.

## Measured Run (`-SoakSeconds 15 -SkipBuild`, December 4, 2026)

- **Host:** Windows (`16,167 MiB` RAM, `8` logical CPUs, NVIDIA GeForce RTX 3050 Laptop GPU, DX12).
- **Sustained `animated-shapes` (`15s` release run, 30 FPS):**
  - Samples: `14`
  - Post-initialization warmup private bytes: `395.64 MiB`
  - Final private bytes: `396.40 MiB` (`+0.76 MiB` post-warmup growth, limit `32.0 MiB`)
  - Peak private bytes: `396.40 MiB`; Peak working set: `210.03 MiB`
  - Post-warmup handle growth: `+4` (limit `64`)
- **Lifecycle Regressions (`--release`):**
  - `recreate-2x` (`--example groups-effects --seconds 15 --test-recreate 2`): Passed.
  - `device-loss` (`--example groups-effects --seconds 10 --test-device-loss`): Passed.
  - `clock-rollover` (`--example clock --seconds 10 --test-clock-rollover`): Passed.

## Scope Note

- This 15-second automated soak run verifies bounded post-init memory/handle behavior and lifecycle recovery on the local Windows/DX12 machine; longer multi-hour soak runs across additional Windows GPU/driver configurations can use the same `tools/run-soak-monitor.ps1 -SoakSeconds <duration>` script.
