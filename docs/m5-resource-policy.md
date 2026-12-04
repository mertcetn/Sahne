# M5 Wallpaper Capacity and Resource Policy

This document describes the M5 implementation of [Architecture Section 130](architecture.md#130-wallpaper-capacity-and-resource-policy): hardware-informed defaults, decoupled gigabyte-scale on-demand package loading, tiled large-image planning, pre-activation estimates, and runtime resource reporting.

## Hardware-Informed Defaults (`resource_policy.rs`, `hardware_info.rs`)

- `query_hardware_profile` (Windows) queries total physical RAM via `GlobalMemoryStatusEx`, logical CPU count via `std::thread::available_parallelism`, and active monitor count via `enumerate_monitors`.
- `recommended_budget(&HardwareProfile)` computes bounded `ResourceBudget` defaults:
  - `maxWorkerMemoryMib`: `total_ram_mib / 16` clamped to `64..=1024` MiB.
  - `maxDecodedImageBytes`: `128 MiB` up to 8 GiB RAM, `256 MiB` above 8 GiB RAM.
  - `maxWorkerCpuPercent`: `15%` (`<= 2` CPUs) or `25%` (`> 2` CPUs).
  - `maxFps`: `30` (`<= 2` CPUs) or `60` (`> 2` CPUs).

## Decoupled Gigabyte-Scale On-Demand Loading (`on_demand_package.rs`)

- `OnDemandPackageIndex` validates `manifest.json` and entry paths/collisions once while keeping `resident_index_bytes` bounded to the manifest (`< 16 KiB`), independent of `total_installed_bytes`.
- Individual entries are loaded on demand through `load_entry` using `Read + Seek` bounded slices (`<= max_read_bytes <= MAX_FILE_BYTES`).
- Unit tests verify a simulated `2 GiB` (`2 * 1024 * 1024 * 1024` byte) package where approved small entries load with `< 4 KiB` resident index memory while oversized single-entry reads fail closed with `ReadBudgetExceeded`.

## Large-Image Tiled Planning (`tiling.rs`)

- `plan_image_tiles` splits wide or high-resolution RGBA8 sources (such as a `15360 x 1440` six-monitor panorama) into bounded GPU-uploadable tiles (`<= tile_axis_limit`) and verifies `total_decoded_bytes <= max_decoded_bytes` before allocating pixel buffers.

## Pre-Activation Estimates and Resource Reporting

- `evaluate_pre_activation` computes installed size, decoded memory footprint, tile requirement, and `BudgetVerdict` (`WithinBudget` or `Exceeded`) before activation without discarding any currently active scene.
- `ResourceUsageReport::within_budget` checks sampled runtime `decoded_image_bytes`, `worker_memory_mib`, and `active_fps` against the active `ResourceBudget`.
- `wallpaper-cli --check-resource-policy` (Windows) runs a live host hardware query, computes `recommended_budget`, and validates a `2 GiB` pre-activation estimate with a `15360 x 1440` tiled panorama plan.
