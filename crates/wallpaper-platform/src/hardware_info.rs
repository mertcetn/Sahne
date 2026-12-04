//! Host hardware capability snapshot for budget defaults.
use std::mem;
use wallpaper_format::HardwareProfile;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

use crate::display_monitors::enumerate_monitors;

/// Queries host RAM, logical CPU count, and active monitor count on Windows.
pub fn query_hardware_profile(max_texture_dimension: u32) -> HardwareProfile {
    let mut mem_status = MEMORYSTATUSEX {
        dwLength: mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `mem_status` is stack-allocated with `dwLength` initialized to its exact size.
    let total_ram_mib = if unsafe { GlobalMemoryStatusEx(&mut mem_status) } != 0 {
        (mem_status.ullTotalPhys / (1024 * 1024)).max(512)
    } else {
        8192
    };
    let logical_cpus = std::thread::available_parallelism()
        .map(|count| u32::try_from(count.get()).unwrap_or(u32::MAX))
        .unwrap_or(4);
    let monitor_count = enumerate_monitors()
        .map(|monitors| u32::try_from(monitors.len()).unwrap_or(1))
        .unwrap_or(1);

    HardwareProfile {
        total_ram_mib,
        logical_cpus,
        max_texture_dimension: max_texture_dimension.max(2048),
        monitor_count,
    }
}
