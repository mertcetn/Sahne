//! Lightweight Windows system tray icon and native settings/library window.
use std::{cell::RefCell, io, mem, ptr};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::Gdi::{COLOR_WINDOW, DEFAULT_GUI_FONT, GetStockObject, HBRUSH},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Shell::{
            NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
        },
        WindowsAndMessaging::{
            AppendMenuW, BS_PUSHBUTTON, CBS_DROPDOWNLIST, CreatePopupMenu, CreateWindowExW,
            DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos,
            GetMessageW, HMENU, IDI_APPLICATION, LBS_NOTIFY, LoadIconW, MF_STRING, MSG,
            PostQuitMessage, RegisterClassW, SW_HIDE, SW_SHOW, SendMessageW, SetForegroundWindow,
            SetWindowTextW, ShowWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TrackPopupMenu,
            TranslateMessage, WM_APP, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK,
            WM_RBUTTONUP, WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_MINIMIZEBOX,
            WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
        },
    },
};

const WM_TRAY_ICON: u32 = WM_APP + 1;
const TRAY_ICON_ID: u32 = 1;

const IDC_LIBRARY_LIST: usize = 101;
const IDC_MONITOR_COMBO: usize = 102;
const IDC_BUDGET_TEXT: usize = 103;
const IDC_STATUS_TEXT: usize = 104;
const IDC_BTN_SELECT: usize = 105;
const IDC_BTN_START: usize = 106;
const IDC_BTN_STOP: usize = 107;
const IDC_BTN_RELOAD: usize = 108;
const IDC_BTN_HIDE: usize = 109;

const IDM_OPEN_SETTINGS: usize = 201;
const IDM_TOGGLE_PREVIEW: usize = 202;
const IDM_EXIT: usize = 203;

const LB_ADDSTRING: u32 = 0x0180;
const LB_RESETCONTENT: u32 = 0x0184;
const LB_SETCURSEL: u32 = 0x0186;
const LB_GETCURSEL: u32 = 0x0188;
const CB_ADDSTRING: u32 = 0x0143;
const CB_GETCURSEL: u32 = 0x0147;
const CB_SETCURSEL: u32 = 0x014E;
const CBN_SELCHANGE: u16 = 1;

/// Read-only view model rendered by the Win32 settings window and tray menu.
#[derive(Debug, Clone)]
pub struct TraySnapshot {
    pub library_labels: Vec<String>,
    pub selected_index: Option<usize>,
    pub span_mode: bool,
    pub budget_summary: String,
    pub status_line: String,
    pub preview_running: bool,
}

/// Host state callbacks invoked on the Win32 UI thread.
pub trait TrayBackend {
    fn snapshot(&self) -> TraySnapshot;
    fn select_wallpaper(&mut self, index: Option<usize>) -> String;
    fn set_multi_monitor_mode(&mut self, span: bool) -> String;
    fn start_preview(&mut self) -> String;
    fn stop_preview(&mut self) -> String;
    fn reload(&mut self) -> String;
}

struct UiContext {
    backend: *mut dyn TrayBackend,
    list_hwnd: HWND,
    combo_hwnd: HWND,
    budget_hwnd: HWND,
    status_hwnd: HWND,
}

thread_local! {
    static UI_CTX: RefCell<Option<UiContext>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn copy_wide_fixed(src: &str, dst: &mut [u16]) {
    dst.fill(0);
    let cap = dst.len().saturating_sub(1);
    for (slot, unit) in dst.iter_mut().take(cap).zip(src.encode_utf16()) {
        *slot = unit;
    }
}

/// Runs the native Windows system tray icon and settings window.
/// When `smoke_test` is true, verifies window and tray icon creation and exits cleanly.
pub fn run_tray_window(backend: &mut dyn TrayBackend, smoke_test: bool) -> io::Result<()> {
    // SAFETY: Module handle, class registration, and window creation occur synchronously on this thread.
    unsafe {
        let hinstance = GetModuleHandleW(ptr::null());
        let class_name = wide("SahneTraySettingsWindow");
        let wnd_class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: hinstance,
            hbrBackground: (COLOR_WINDOW + 1) as HBRUSH,
            lpszClassName: class_name.as_ptr(),
            hIcon: LoadIconW(ptr::null_mut(), IDI_APPLICATION),
            ..Default::default()
        };
        if RegisterClassW(&wnd_class) == 0 {
            return Err(io::Error::last_os_error());
        }

        let title = wide("Sahne — Wallpaper Settings");
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            120,
            120,
            500,
            430,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        );
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }

        let font = GetStockObject(DEFAULT_GUI_FONT);
        let static_cls = wide("STATIC");
        let list_cls = wide("LISTBOX");
        let combo_cls = wide("COMBOBOX");
        let btn_cls = wide("BUTTON");

        let make_ctrl = |cls: &[u16],
                         text: &str,
                         ex_style: u32,
                         extra_style: u32,
                         x: i32,
                         y: i32,
                         w: i32,
                         h: i32,
                         id: usize|
         -> HWND {
            let text_w = wide(text);
            let ctrl = CreateWindowExW(
                ex_style,
                cls.as_ptr(),
                text_w.as_ptr(),
                WS_CHILD | WS_VISIBLE | extra_style,
                x,
                y,
                w,
                h,
                hwnd,
                id as HMENU,
                hinstance,
                ptr::null(),
            );
            if !ctrl.is_null() && !font.is_null() {
                SendMessageW(ctrl, WM_SETFONT, font as WPARAM, 1);
            }
            ctrl
        };

        make_ctrl(&static_cls, "Wallpaper Library:", 0, 0, 16, 14, 200, 20, 0);
        let list_hwnd = make_ctrl(
            &list_cls,
            "",
            0,
            WS_BORDER | WS_VSCROLL | WS_TABSTOP | LBS_NOTIFY as u32,
            16,
            36,
            452,
            150,
            IDC_LIBRARY_LIST,
        );

        make_ctrl(
            &static_cls,
            "Multi-Monitor Mode:",
            0,
            0,
            16,
            198,
            150,
            20,
            0,
        );
        let combo_hwnd = make_ctrl(
            &combo_cls,
            "",
            0,
            WS_TABSTOP | CBS_DROPDOWNLIST as u32,
            170,
            194,
            160,
            100,
            IDC_MONITOR_COMBO,
        );
        let repeat_w = wide("Repeat");
        let span_w = wide("Span");
        SendMessageW(combo_hwnd, CB_ADDSTRING, 0, repeat_w.as_ptr() as LPARAM);
        SendMessageW(combo_hwnd, CB_ADDSTRING, 0, span_w.as_ptr() as LPARAM);

        let budget_hwnd = make_ctrl(
            &static_cls,
            "Budget:",
            0,
            0,
            16,
            228,
            452,
            42,
            IDC_BUDGET_TEXT,
        );

        make_ctrl(
            &btn_cls,
            "Select & Save",
            0,
            WS_TABSTOP | BS_PUSHBUTTON as u32,
            16,
            280,
            110,
            30,
            IDC_BTN_SELECT,
        );
        make_ctrl(
            &btn_cls,
            "Start Preview",
            0,
            WS_TABSTOP | BS_PUSHBUTTON as u32,
            134,
            280,
            110,
            30,
            IDC_BTN_START,
        );
        make_ctrl(
            &btn_cls,
            "Stop Preview",
            0,
            WS_TABSTOP | BS_PUSHBUTTON as u32,
            252,
            280,
            105,
            30,
            IDC_BTN_STOP,
        );
        make_ctrl(
            &btn_cls,
            "Reload",
            0,
            WS_TABSTOP | BS_PUSHBUTTON as u32,
            365,
            280,
            103,
            30,
            IDC_BTN_RELOAD,
        );
        make_ctrl(
            &btn_cls,
            "Hide to Tray",
            0,
            WS_TABSTOP | BS_PUSHBUTTON as u32,
            348,
            194,
            120,
            26,
            IDC_BTN_HIDE,
        );

        let status_hwnd = make_ctrl(
            &static_cls,
            "Ready.",
            0,
            0,
            16,
            322,
            452,
            56,
            IDC_STATUS_TEXT,
        );

        let backend_ptr: *mut dyn TrayBackend =
            mem::transmute::<*mut dyn TrayBackend, *mut dyn TrayBackend>(backend);
        UI_CTX.with(|slot| {
            *slot.borrow_mut() = Some(UiContext {
                backend: backend_ptr,
                list_hwnd,
                combo_hwnd,
                budget_hwnd,
                status_hwnd,
            });
        });

        refresh_controls(None);

        let mut nid = NOTIFYICONDATAW {
            cbSize: mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY_ICON,
            hIcon: LoadIconW(ptr::null_mut(), IDI_APPLICATION),
            ..Default::default()
        };
        copy_wide_fixed("Sahne Wallpaper Engine", &mut nid.szTip);
        let tray_added = Shell_NotifyIconW(NIM_ADD, &nid) != 0;
        if !tray_added && !smoke_test {
            UI_CTX.with(|slot| *slot.borrow_mut() = None);
            DestroyWindow(hwnd);
            return Err(io::Error::other("Failed to register Windows tray icon"));
        }

        if smoke_test {
            if tray_added {
                Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            DestroyWindow(hwnd);
            UI_CTX.with(|slot| *slot.borrow_mut() = None);
            return Ok(());
        }

        ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        Shell_NotifyIconW(NIM_DELETE, &nid);
        UI_CTX.with(|slot| *slot.borrow_mut() = None);
        Ok(())
    }
}

unsafe fn refresh_controls(status_override: Option<&str>) {
    UI_CTX.with(|slot| {
        let borrow = slot.borrow();
        let Some(ctx) = borrow.as_ref() else {
            return;
        };
        // SAFETY: `ctx.backend` outlives `run_tray_window` and runs exclusively on this UI thread.
        let snapshot = unsafe { (&*ctx.backend).snapshot() };
        unsafe {
            SendMessageW(ctx.list_hwnd, LB_RESETCONTENT, 0, 0);
            for label in &snapshot.library_labels {
                let label_w = wide(label);
                SendMessageW(ctx.list_hwnd, LB_ADDSTRING, 0, label_w.as_ptr() as LPARAM);
            }
            if let Some(idx) = snapshot.selected_index {
                SendMessageW(ctx.list_hwnd, LB_SETCURSEL, idx as WPARAM, 0);
            }
            SendMessageW(
                ctx.combo_hwnd,
                CB_SETCURSEL,
                usize::from(snapshot.span_mode) as WPARAM,
                0,
            );
            let budget_w = wide(&snapshot.budget_summary);
            SetWindowTextW(ctx.budget_hwnd, budget_w.as_ptr());
            let status = status_override.unwrap_or(&snapshot.status_line);
            let status_w = wide(status);
            SetWindowTextW(ctx.status_hwnd, status_w.as_ptr());
        }
    });
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let preview_running = UI_CTX.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|ctx| unsafe { (&*ctx.backend).snapshot().preview_running })
            .unwrap_or(false)
    });
    // SAFETY: Win32 popup menu is created, tracked, and destroyed synchronously on the UI thread.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let open_w = wide("Open Sahne Settings");
        let toggle_w = wide(if preview_running {
            "Stop Desktop Preview"
        } else {
            "Start Desktop Preview"
        });
        let exit_w = wide("Exit");
        AppendMenuW(menu, MF_STRING, IDM_OPEN_SETTINGS, open_w.as_ptr());
        AppendMenuW(menu, MF_STRING, IDM_TOGGLE_PREVIEW, toggle_w.as_ptr());
        AppendMenuW(menu, MF_STRING, IDM_EXIT, exit_w.as_ptr());

        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            ptr::null(),
        );
        DestroyMenu(menu);
    }
}

// SAFETY: Registered Win32 window procedure for the owned settings window.
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE => {
            // SAFETY: Hide settings window to tray instead of quitting on close button.
            unsafe { ShowWindow(hwnd, SW_HIDE) };
            0
        }
        WM_DESTROY => {
            // SAFETY: Exits the GetMessageW loop when DestroyWindow is called.
            unsafe { PostQuitMessage(0) };
            0
        }
        WM_TRAY_ICON => {
            let event = (lparam as u32) & 0xFFFF;
            if event == WM_LBUTTONDBLCLK {
                // SAFETY: Valid owned HWND.
                unsafe {
                    ShowWindow(hwnd, SW_SHOW);
                    SetForegroundWindow(hwnd);
                }
            } else if event == WM_RBUTTONUP {
                // SAFETY: Valid owned HWND.
                unsafe { show_tray_menu(hwnd) };
            }
            0
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let notify = ((wparam >> 16) & 0xFFFF) as u16;
            let mut status: Option<String> = None;

            match id {
                IDC_BTN_SELECT => {
                    status = UI_CTX.with(|slot| {
                        let borrow = slot.borrow();
                        let ctx = borrow.as_ref()?;
                        // SAFETY: Valid child listbox HWND and exclusive UI-thread backend pointer.
                        let sel = unsafe { SendMessageW(ctx.list_hwnd, LB_GETCURSEL, 0, 0) };
                        let idx = (sel >= 0).then_some(sel as usize);
                        Some(unsafe { (&mut *ctx.backend).select_wallpaper(idx) })
                    });
                }
                IDC_MONITOR_COMBO if notify == CBN_SELCHANGE => {
                    status = UI_CTX.with(|slot| {
                        let borrow = slot.borrow();
                        let ctx = borrow.as_ref()?;
                        // SAFETY: Valid child combobox HWND and exclusive UI-thread backend pointer.
                        let sel = unsafe { SendMessageW(ctx.combo_hwnd, CB_GETCURSEL, 0, 0) };
                        Some(unsafe { (&mut *ctx.backend).set_multi_monitor_mode(sel == 1) })
                    });
                }
                IDC_BTN_START => {
                    status = UI_CTX.with(|slot| {
                        let borrow = slot.borrow();
                        let ctx = borrow.as_ref()?;
                        Some(unsafe { (&mut *ctx.backend).start_preview() })
                    });
                }
                IDC_BTN_STOP => {
                    status = UI_CTX.with(|slot| {
                        let borrow = slot.borrow();
                        let ctx = borrow.as_ref()?;
                        Some(unsafe { (&mut *ctx.backend).stop_preview() })
                    });
                }
                IDC_BTN_RELOAD => {
                    status = UI_CTX.with(|slot| {
                        let borrow = slot.borrow();
                        let ctx = borrow.as_ref()?;
                        Some(unsafe { (&mut *ctx.backend).reload() })
                    });
                }
                IDC_BTN_HIDE => {
                    // SAFETY: Valid owned HWND.
                    unsafe { ShowWindow(hwnd, SW_HIDE) };
                }
                IDM_OPEN_SETTINGS => {
                    // SAFETY: Valid owned HWND.
                    unsafe {
                        ShowWindow(hwnd, SW_SHOW);
                        SetForegroundWindow(hwnd);
                    }
                }
                IDM_TOGGLE_PREVIEW => {
                    status = UI_CTX.with(|slot| {
                        let borrow = slot.borrow();
                        let ctx = borrow.as_ref()?;
                        let backend = unsafe { &mut *ctx.backend };
                        if backend.snapshot().preview_running {
                            Some(backend.stop_preview())
                        } else {
                            Some(backend.start_preview())
                        }
                    });
                }
                IDM_EXIT => {
                    // SAFETY: Valid owned HWND; triggers WM_DESTROY -> PostQuitMessage(0).
                    unsafe { DestroyWindow(hwnd) };
                    return 0;
                }
                _ => {}
            }

            if let Some(msg) = status {
                // SAFETY: Valid UI thread state.
                unsafe { refresh_controls(Some(&msg)) };
            }
            0
        }
        _ => {
            // SAFETY: Default Win32 window handling.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}
