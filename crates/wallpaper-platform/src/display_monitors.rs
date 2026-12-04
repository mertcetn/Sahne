//! Windows monitor enumeration and foreground fullscreen window inspection.
use std::{io, mem, ptr};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, RECT},
    Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW},
    UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible, MONITORINFOF_PRIMARY,
    },
};

use crate::session_policy::{DisplayRect, ForegroundWindowInfo, MonitorInfo};

fn rect_to_display(rect: RECT) -> Option<DisplayRect> {
    let width = u32::try_from(rect.right.checked_sub(rect.left)?).ok()?;
    let height = u32::try_from(rect.bottom.checked_sub(rect.top)?).ok()?;
    Some(DisplayRect {
        x: rect.left,
        y: rect.top,
        width,
        height,
    })
}

fn wide_device_name(raw: &[u16]) -> String {
    let len = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
    String::from_utf16_lossy(&raw[..len])
}

// SAFETY: EnumDisplayMonitors calls this synchronously with a valid `Vec<MonitorInfo>` pointer in `data`.
unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> i32 {
    let mut info = MONITORINFOEXW {
        monitorInfo: windows_sys::Win32::Graphics::Gdi::MONITORINFO {
            cbSize: mem::size_of::<MONITORINFOEXW>() as u32,
            ..Default::default()
        },
        szDevice: [0; 32],
    };
    // SAFETY: `info` is stack-allocated with exact `cbSize` and valid `HMONITOR`.
    if unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo) } == 0 {
        return 1;
    }
    let Some(bounds) = rect_to_display(info.monitorInfo.rcMonitor) else {
        return 1;
    };
    let work_area = rect_to_display(info.monitorInfo.rcWork).unwrap_or(bounds);
    let primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
    let id = wide_device_name(&info.szDevice);
    // SAFETY: Caller passes `&mut monitors` on the stack for the duration of `EnumDisplayMonitors`.
    let monitors = unsafe { &mut *(data as *mut Vec<MonitorInfo>) };
    monitors.push(MonitorInfo {
        id,
        primary,
        bounds,
        work_area,
    });
    1
}

/// Enumerates active Windows display monitors with physical bounds and work areas.
pub fn enumerate_monitors() -> io::Result<Vec<MonitorInfo>> {
    let mut monitors = Vec::new();
    // SAFETY: `collect_monitor` receives `&mut monitors` synchronously on this thread.
    let ok = unsafe {
        EnumDisplayMonitors(
            ptr::null_mut(),
            ptr::null(),
            Some(collect_monitor),
            &mut monitors as *mut Vec<MonitorInfo> as LPARAM,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    if monitors.is_empty() {
        return Err(io::Error::other("No active display monitors found"));
    }
    Ok(monitors)
}

/// Inspects the current foreground window to determine whether it is a fullscreen candidate
/// owned by an unrelated application (excluding our own process and desktop shell windows).
pub fn query_foreground_window(
    own_pid: u32,
    desktop_owner_pid: Option<u32>,
) -> Option<ForegroundWindowInfo> {
    // SAFETY: Read-only Win32 queries on the OS-validated foreground HWND.
    unsafe {
        let hwnd: HWND = GetForegroundWindow();
        if hwnd.is_null() || IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return None;
        }
        let mut pid = 0u32;
        if GetWindowThreadProcessId(hwnd, &mut pid) == 0 || pid == own_pid {
            return None;
        }
        if desktop_owner_pid == Some(pid) {
            let mut class_buf = [0u16; 32];
            let len = GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32);
            if len > 0 {
                let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);
                if class_name == "Progman" || class_name == "WorkerW" {
                    return None;
                }
            }
        }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return None;
        }
        let bounds = rect_to_display(rect)?;
        Some(ForegroundWindowInfo {
            bounds,
            is_fullscreen_candidate: true,
        })
    }
}
