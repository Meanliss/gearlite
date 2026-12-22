//! Pure-Rust Win32 System Tray Daemon (`GearLite.exe --tray`).
//! Uses native Shell_NotifyIconW + TrackPopupMenu + GetMessageW/SetTimer (zero busy polling).
//! Never loads OpenGL/eframe -> stays around ~2-4 MB private RAM in the background!

use std::cell::RefCell;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    KillTimer, LoadIconW, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SetForegroundWindow, SetTimer, TrackPopupMenu, TranslateMessage, HICON, ICONINFO,
    IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD,
    WM_CLOSE, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WM_TIMER, WM_USER, WNDCLASSW, WS_EX_TOOLWINDOW,
    WS_OVERLAPPED,
};

use crate::mouse::battery::BatteryEstimator;
use crate::mouse::VgnMouseDriver;
use crate::platform;
use crate::win_hid::HidApi;

const ICON_RGBA_32: &[u8] = include_bytes!("../assets/icon32.rgba");

const WM_TRAY_CALLBACK: u32 = WM_USER + 100;
const TRAY_UID: u32 = 1;

const TIMER_POLL: usize = 1;
const TIMER_RETRY_ADD: usize = 2;
const TIMER_INITIAL_POLL: usize = 3;

const POLL_INTERVAL_MS: u32 = 30_000;
const RETRY_ADD_MS: u32 = 3_000;

const CMD_OPEN: usize = 1001;
const CMD_DPI_1: usize = 1011;
const CMD_DPI_2: usize = 1012;
const CMD_DPI_3: usize = 1013;
const CMD_DPI_4: usize = 1014;
const CMD_QUIT: usize = 1099;

/// Menu and tooltip language (set once from `--lang`).
static VIETNAMESE: AtomicBool = AtomicBool::new(false);
static MSG_TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

struct TrayState {
    nid: NOTIFYICONDATAW,
    tray_added: bool,
    // Battery smoothing must outlive each short-lived driver, or the shown % never moves.
    battery_model: BatteryEstimator,
}

thread_local! {
    static TRAY_STATE: RefCell<Option<TrayState>> = const { RefCell::new(None) };
}

fn t(en: &'static str, vi: &'static str) -> &'static str {
    if VIETNAMESE.load(Ordering::Relaxed) { vi } else { en }
}

pub fn run_tray_daemon(vietnamese: bool) {
    VIETNAMESE.store(vietnamese, Ordering::Relaxed);
    let _guard = match platform::try_acquire_mutex(platform::MUTEX_TRAY) {
        Some(g) => g,
        None => return, // Already running
    };

    unsafe {
        let taskbar_msg = RegisterWindowMessageW(platform::to_wide("TaskbarCreated").as_ptr());
        MSG_TASKBAR_CREATED.store(taskbar_msg, Ordering::Relaxed);

        let hinst = GetModuleHandleW(ptr::null());
        let class_name = platform::to_wide(platform::TRAY_WINDOW_CLASS);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinst,
            lpszClassName: class_name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            platform::to_wide("GearLite Tray").as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null(),
        );
        if hwnd.is_null() {
            eprintln!("[tray] CreateWindowExW failed: {}", GetLastError());
            return;
        }

        let mut hicon = create_hicon_from_rgba32(ICON_RGBA_32);
        let owns_icon = !hicon.is_null();
        if hicon.is_null() {
            hicon = LoadIconW(ptr::null_mut(), IDI_APPLICATION);
        }

        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_UID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_CALLBACK;
        nid.hIcon = hicon;
        write_tip(&mut nid, t("GearLite - click to open", "GearLite - bấm để mở"));

        let tray_added = Shell_NotifyIconW(NIM_ADD, &nid) != 0;
        TRAY_STATE.with(|cell| {
            *cell.borrow_mut() = Some(TrayState {
                nid,
                tray_added,
                battery_model: BatteryEstimator::default(),
            });
        });

        // One-shot initial poll after 2 s, then steady 30 s timer (zero busy-wait wakeups).
        SetTimer(hwnd, TIMER_INITIAL_POLL, 2_000, None);
        SetTimer(hwnd, TIMER_POLL, POLL_INTERVAL_MS, None);
        if !tray_added {
            SetTimer(hwnd, TIMER_RETRY_ADD, RETRY_ADD_MS, None);
        }

        // Trim working set right away so idle tray stays tiny (~2-4 MB)
        platform::trim_memory();

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        KillTimer(hwnd, TIMER_POLL);
        KillTimer(hwnd, TIMER_RETRY_ADD);
        KillTimer(hwnd, TIMER_INITIAL_POLL);

        TRAY_STATE.with(|cell| {
            if let Some(st) = cell.borrow_mut().take() {
                if st.tray_added {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &st.nid);
                }
            }
        });
        if owns_icon {
            DestroyIcon(hicon);
        }
        DestroyWindow(hwnd);
    }
}

unsafe fn try_add_tray(hwnd: HWND) {
    TRAY_STATE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(st) = borrow.as_mut() else { return };
        st.nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        st.tray_added = unsafe { Shell_NotifyIconW(NIM_ADD, &st.nid) } != 0;
        unsafe {
            if st.tray_added {
                KillTimer(hwnd, TIMER_RETRY_ADD);
            } else {
                SetTimer(hwnd, TIMER_RETRY_ADD, RETRY_ADD_MS, None);
            }
        }
    });
}

unsafe fn update_tooltip(hwnd: HWND, tip: &str) {
    TRAY_STATE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(st) = borrow.as_mut() else { return };
        write_tip(&mut st.nid, tip);
        if st.tray_added {
            st.nid.uFlags = NIF_TIP;
            if unsafe { Shell_NotifyIconW(NIM_MODIFY, &st.nid) } == 0 {
                st.tray_added = false;
                unsafe { SetTimer(hwnd, TIMER_RETRY_ADD, RETRY_ADD_MS, None) };
            }
        }
    });
}

unsafe fn poll_mouse_for_tray(hwnd: HWND) {
    if platform::is_mutex_held(platform::MUTEX_GUI) {
        return;
    }
    let Ok(api) = HidApi::new() else { return };
    let mut battery_model = TRAY_STATE.with(|cell| {
        cell.borrow_mut()
            .as_mut()
            .map(|st| std::mem::take(&mut st.battery_model))
            .unwrap_or_default()
    });

    let mut m = VgnMouseDriver::new();
    m.battery_model = battery_model;
    let tip = match m.connect_for_tray(&api) {
        Ok(true) => format_mouse_tooltip(&m),
        _ => {
            m.battery_model.reset();
            t("GearLite - click to open", "GearLite - bấm để mở").into()
        }
    };
    battery_model = std::mem::take(&mut m.battery_model);

    TRAY_STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            st.battery_model = battery_model;
        }
    });
    unsafe { update_tooltip(hwnd, &tip) };
    platform::trim_memory();
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Sent by the GUI when the user chose "Quit completely" or restarted tray for language change.
    if msg == WM_CLOSE {
        unsafe { PostQuitMessage(0) };
        return 0;
    }
    let taskbar_created = MSG_TASKBAR_CREATED.load(Ordering::Relaxed);
    if taskbar_created != 0 && msg == taskbar_created {
        // Explorer restarted and forgot every icon.
        unsafe { try_add_tray(hwnd) };
        return 0;
    }
    if msg == WM_TIMER {
        match wparam {
            TIMER_INITIAL_POLL => unsafe {
                KillTimer(hwnd, TIMER_INITIAL_POLL);
                poll_mouse_for_tray(hwnd);
            },
            TIMER_POLL => unsafe {
                poll_mouse_for_tray(hwnd);
            },
            TIMER_RETRY_ADD => unsafe {
                try_add_tray(hwnd);
            },
            _ => {}
        }
        return 0;
    }
    if msg == WM_TRAY_CALLBACK {
        let ev = (lparam & 0xFFFF) as u32;
        if ev == WM_LBUTTONUP {
            open_or_focus_gui();
            return 0;
        } else if ev == WM_RBUTTONUP {
            unsafe {
                show_context_menu(hwnd);
            }
            return 0;
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

unsafe fn show_context_menu(hwnd: HWND) {
    let menu = unsafe { CreatePopupMenu() };
    if menu.is_null() {
        return;
    }

    let add_item = |id: usize, text: &str| {
        let w = platform::to_wide(text);
        unsafe { AppendMenuW(menu, MF_STRING, id, w.as_ptr()) };
    };

    add_item(CMD_OPEN, t("Open GearLite", "Mở GearLite"));
    unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null()) };
    add_item(CMD_DPI_1, t("Mouse: DPI level 1", "Chuột: mức DPI 1"));
    add_item(CMD_DPI_2, t("Mouse: DPI level 2", "Chuột: mức DPI 2"));
    add_item(CMD_DPI_3, t("Mouse: DPI level 3", "Chuột: mức DPI 3"));
    add_item(CMD_DPI_4, t("Mouse: DPI level 4", "Chuột: mức DPI 4"));
    unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null()) };
    add_item(CMD_QUIT, t("Quit GearLite", "Thoát GearLite"));

    let mut pt = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            hwnd,
            ptr::null(),
        ) as usize;
        // Required per MSDN (KB135788) so subsequent tray menu activations work reliably.
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);

        match cmd {
            CMD_OPEN => open_or_focus_gui(),
            CMD_DPI_1 => switch_dpi_stage(hwnd, 0),
            CMD_DPI_2 => switch_dpi_stage(hwnd, 1),
            CMD_DPI_3 => switch_dpi_stage(hwnd, 2),
            CMD_DPI_4 => switch_dpi_stage(hwnd, 3),
            CMD_QUIT => PostQuitMessage(0),
            _ => {}
        }
    }
}

unsafe fn switch_dpi_stage(hwnd: HWND, stage: u8) {
    if platform::is_mutex_held(platform::MUTEX_GUI) {
        return;
    }
    if let Ok(api) = HidApi::new() {
        let mut battery_model = TRAY_STATE.with(|cell| {
            cell.borrow_mut()
                .as_mut()
                .map(|st| std::mem::take(&mut st.battery_model))
                .unwrap_or_default()
        });
        let mut m = VgnMouseDriver::new();
        m.battery_model = battery_model;
        if let Ok(true) = m.connect_for_tray(&api) {
            if m.state.online {
                let _ = m.set_current_dpi_stage(stage);
            }
            let tip = format_mouse_tooltip(&m);
            battery_model = std::mem::take(&mut m.battery_model);
            TRAY_STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.battery_model = battery_model;
                }
            });
            unsafe { update_tooltip(hwnd, &tip) };
        } else {
            m.battery_model.reset();
            battery_model = std::mem::take(&mut m.battery_model);
            TRAY_STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.battery_model = battery_model;
                }
            });
        }
    }
    platform::trim_memory();
}

fn open_or_focus_gui() {
    if platform::is_mutex_held(platform::MUTEX_GUI) {
        platform::focus_existing_window();
    } else {
        platform::spawn_self(&[]);
    }
}

/// Write a NUL-terminated UTF-16 tooltip without splitting a surrogate pair.
fn write_tip(nid: &mut NOTIFYICONDATAW, text: &str) {
    nid.szTip.fill(0);
    let mut i = 0usize;
    let mut buf = [0u16; 2];
    for ch in text.chars() {
        let encoded = ch.encode_utf16(&mut buf);
        if i + encoded.len() > 127 {
            break;
        }
        for &u in encoded.iter() {
            nid.szTip[i] = u;
            i += 1;
        }
    }
}

fn format_mouse_tooltip(m: &VgnMouseDriver) -> String {
    let s = &m.state;
    if s.online {
        let chg = match (s.battery_charging, s.battery_level) {
            (true, 100) => t(" (full)", " (đã đầy)"),
            (true, _) => t(" (charging)", " (đang sạc)"),
            (false, 0..=15) => t(" (low)", " (yếu)"),
            _ => "",
        };
        let cur_dpi = s.dpis[(s.current_dpi_stage as usize).min(7)].x;
        format!(
            "{}\n{} {}%{} · {} DPI · {} Hz",
            s.product_name,
            t("Battery", "Pin"),
            s.battery_level,
            chg,
            cur_dpi,
            s.report_rate_hz
        )
    } else {
        format!("{}\n{}", s.product_name, t("Asleep", "Đang ngủ"))
    }
}

unsafe fn create_hicon_from_rgba32(rgba: &[u8]) -> HICON {
    let w = 32i32;
    let h = 32i32;
    let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h; // top-down DIB
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let mut bits: *mut core::ffi::c_void = ptr::null_mut();
    let hbm_color = unsafe {
        CreateDIBSection(
            ptr::null_mut(),
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            ptr::null_mut(),
            0,
        )
    };
    if hbm_color.is_null() || bits.is_null() {
        return ptr::null_mut();
    }

    // Convert RGBA -> BGRA
    let dst = unsafe { std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize) };
    for px in 0..(w * h) as usize {
        let i = px * 4;
        dst[i] = rgba[i + 2];     // B
        dst[i + 1] = rgba[i + 1]; // G
        dst[i + 2] = rgba[i];     // R
        dst[i + 3] = rgba[i + 3]; // A
    }

    // Zero-initialized 32x32 monochrome AND mask (alpha channel controls transparency).
    let mask_bits = [0u8; 128];
    let hbm_mask = unsafe { CreateBitmap(w, h, 1, 1, mask_bits.as_ptr() as *const core::ffi::c_void) };
    let ii = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    let hicon = unsafe { CreateIconIndirect(&ii) };
    unsafe {
        DeleteObject(hbm_color);
        DeleteObject(hbm_mask);
    }
    hicon
}
