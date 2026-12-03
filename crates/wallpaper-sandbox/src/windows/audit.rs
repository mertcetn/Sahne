use super::*;
use std::{fs, path::PathBuf};
use windows_sys::Win32::{
    Security::Isolation::GetAppContainerRegistryLocation,
    Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE},
    System::Registry::*,
};

fn token_buffer(token: HANDLE, kind: TOKEN_INFORMATION_CLASS) -> io::Result<Vec<u64>> {
    let mut bytes = 0u32;
    // SAFETY: Required-size query uses a null buffer as documented for GetTokenInformation.
    unsafe {
        GetTokenInformation(token, kind, ptr::null_mut(), 0, &mut bytes);
    }
    if bytes == 0 || bytes > 4096 {
        return Err(io::Error::other(format!(
            "Unexpected token information size {bytes}"
        )));
    }
    let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
    // SAFETY: Buffer is aligned and sized to at least the queried byte length.
    check(unsafe {
        GetTokenInformation(token, kind, buffer.as_mut_ptr().cast(), bytes, &mut bytes)
    })?;
    Ok(buffer)
}

fn check_token_surface() -> io::Result<()> {
    // SAFETY: GetCurrentProcess returns a borrowed pseudo handle.
    let handle = token(unsafe { GetCurrentProcess() })?;
    let raw = handle.as_raw_handle();
    if token_number(raw, TokenIsAppContainer)? != 1 {
        return Err(io::Error::other("Worker is not an AppContainer"));
    }
    let caps = token_buffer(raw, TokenCapabilities)?;
    // SAFETY: Buffer was populated by GetTokenInformation(TokenCapabilities).
    let cap_count = unsafe { (*caps.as_ptr().cast::<TOKEN_GROUPS>()).GroupCount };
    if cap_count != 0 {
        return Err(io::Error::other(format!(
            "Unexpected capability count: {cap_count}"
        )));
    }
    let privs = token_buffer(raw, TokenPrivileges)?;
    // SAFETY: Buffer was populated by GetTokenInformation(TokenPrivileges).
    let priv_struct = unsafe { &*privs.as_ptr().cast::<TOKEN_PRIVILEGES>() };
    let priv_count = priv_struct.PrivilegeCount;
    // SAFETY: PrivilegeCount entries follow inside the GetTokenInformation buffer.
    let priv_slice =
        unsafe { std::slice::from_raw_parts(priv_struct.Privileges.as_ptr(), priv_count as usize) };
    let mut enabled_privs = Vec::new();
    for entry in priv_slice {
        if entry.Attributes & SE_PRIVILEGE_ENABLED != 0 {
            enabled_privs.push((entry.Luid.LowPart, entry.Luid.HighPart));
        }
    }
    // Well-known SE_CHANGE_NOTIFY_PRIVILEGE LUID is (23, 0).
    if enabled_privs != [(23, 0)] {
        return Err(io::Error::other(format!(
            "Unexpected enabled token privileges: {enabled_privs:?}"
        )));
    }
    let il = token_buffer(raw, TokenIntegrityLevel)?;
    // SAFETY: Buffer was populated by GetTokenInformation(TokenIntegrityLevel).
    let il_sid = unsafe { (*il.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid };
    // SAFETY: Valid SID returned by GetTokenInformation.
    let sub_count = unsafe { *GetSidSubAuthorityCount(il_sid) };
    if sub_count == 0 {
        return Err(io::Error::other("Integrity SID has zero subauthorities"));
    }
    // SAFETY: Last subauthority index is sub_count - 1.
    let rid = unsafe { *GetSidSubAuthority(il_sid, u32::from(sub_count - 1)) };
    const SECURITY_MANDATORY_LOW_RID: u32 = 0x1000;
    if rid != SECURITY_MANDATORY_LOW_RID {
        return Err(io::Error::other(format!(
            "Expected Low integrity RID (0x1000), got {rid:#x}"
        )));
    }
    Ok(())
}

fn dir_status(path: &Path) -> Result<usize, Option<i32>> {
    match fs::read_dir(path) {
        Ok(entries) => Ok(entries.count()),
        Err(error) => Err(error.raw_os_error()),
    }
}

fn reg_open_status(root: HKEY, subkey: &str) -> io::Result<Option<i32>> {
    let wide_key = wide(subkey)?;
    let mut handle = ptr::null_mut();
    // SAFETY: Read-only query open on fixed system/user subkey with live buffers.
    let code = unsafe {
        RegOpenKeyExW(
            root,
            wide_key.as_ptr(),
            0,
            KEY_QUERY_VALUE | KEY_WOW64_64KEY,
            &mut handle,
        )
    };
    if !handle.is_null() {
        // SAFETY: Valid key handle opened above.
        unsafe {
            RegCloseKey(handle);
        }
    }
    Ok((code != 0).then_some(code as i32))
}

fn pipe_open_status(path: &str) -> io::Result<Option<i32>> {
    let wide_path = wide(path)?;
    // SAFETY: Read-only open attempt; immediately closed if granted.
    let handle = unsafe {
        CreateFileW(
            wide_path.as_ptr(),
            FILE_READ_DATA,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            ptr::null_mut(),
        )
    };
    if handle != INVALID_HANDLE_VALUE && !handle.is_null() {
        // SAFETY: Valid handle opened above; close immediately without I/O.
        unsafe {
            CloseHandle(handle);
        }
        return Ok(None);
    }
    Ok(io::Error::last_os_error().raw_os_error())
}

/// Read-only LPAC token, allowed-read, and broker/object reachability audit.
pub fn probe_lpac_audit() -> io::Result<()> {
    if !is_appcontainer()? {
        return Err(io::Error::other("LPAC audit requires AppContainer"));
    }
    check_token_surface()?;
    let user_profile =
        std::env::var_os("USERPROFILE").ok_or_else(|| io::Error::other("Missing USERPROFILE"))?;
    let appdata = std::env::var_os("APPDATA").ok_or_else(|| io::Error::other("Missing APPDATA"))?;
    let system_root =
        std::env::var_os("SystemRoot").ok_or_else(|| io::Error::other("Missing SystemRoot"))?;
    let sys32 = Path::new(&system_root).join("System32");

    for (label, path) in [
        ("USERPROFILE", PathBuf::from(&user_profile)),
        (
            "USERPROFILE\\AppData\\Local",
            Path::new(&user_profile).join("AppData").join("Local"),
        ),
        (
            "USERPROFILE\\AppData\\Roaming",
            Path::new(&user_profile).join("AppData").join("Roaming"),
        ),
        ("APPDATA", PathBuf::from(&appdata)),
        ("System32\\config", sys32.join("config")),
    ] {
        let status = dir_status(&path);
        if !matches!(status, Err(Some(5))) {
            return Err(io::Error::other(format!(
                "Expected ERROR_ACCESS_DENIED (5) for {label}, got {status:?}"
            )));
        }
    }

    for (label, root, subkey) in [
        ("HKCU\\Environment", HKEY_CURRENT_USER, "Environment"),
        ("HKLM\\SAM", HKEY_LOCAL_MACHINE, "SAM"),
        ("HKLM\\SECURITY", HKEY_LOCAL_MACHINE, "SECURITY"),
    ] {
        let status = reg_open_status(root, subkey)?;
        if status != Some(5) {
            return Err(io::Error::other(format!(
                "Expected ERROR_ACCESS_DENIED (5) for {label}, got {status:?}"
            )));
        }
    }

    let mut reg_handle = ptr::null_mut();
    // SAFETY: Output slot is valid; LPAC workers are denied private registry storage here.
    let reg_hr = unsafe {
        GetAppContainerRegistryLocation(KEY_QUERY_VALUE | KEY_SET_VALUE, &mut reg_handle)
    };
    if !reg_handle.is_null() {
        // SAFETY: Valid handle opened above.
        unsafe {
            RegCloseKey(reg_handle);
        }
    }
    const E_ACCESSDENIED_HRESULT: i32 = 0x80070005u32 as i32;
    if reg_hr != E_ACCESSDENIED_HRESULT {
        return Err(io::Error::other(format!(
            "Expected E_ACCESSDENIED (0x80070005) from GetAppContainerRegistryLocation, got {reg_hr:#x}"
        )));
    }

    for pipe in [
        r"\\.\pipe\InitShutdown",
        r"\\.\pipe\samr",
        r"\\.\pipe\lsarpc",
    ] {
        let status = pipe_open_status(pipe)?;
        if status != Some(5) {
            return Err(io::Error::other(format!(
                "Expected ERROR_ACCESS_DENIED (5) for {pipe}, got {status:?}"
            )));
        }
    }
    let spool_status = pipe_open_status(r"\\.\pipe\spoolss")?;
    if !matches!(spool_status, Some(5) | Some(2)) {
        return Err(io::Error::other(format!(
            "Expected denial or absence for spoolss pipe, got {spool_status:?}"
        )));
    }
    Ok(())
}
