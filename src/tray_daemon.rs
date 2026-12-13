//! Pure-Rust Win32 System Tray Daemon (`GearLite.exe --tray`).
//! Uses native Shell_NotifyIconW (with proper Windows 11 cbSize!) + TrackPopupMenu.
//! Never loads OpenGL/eframe -> stays around ~4-8 MB RAM in the background!

use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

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
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, LoadIconW,
    PeekMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow, TrackPopupMenu,
    TranslateMessage, HICON, ICONINFO, IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MSG, PM_REMOVE,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, WM_CLOSE, WM_LBUTTONUP, WM_QUIT, WM_RBUTTONUP, WM_USER,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

use crate::mouse::VgnMouseDriver;
use crate::platform;
use crate::win_hid::HidApi;

const ICON_RGBA_32: &[u8] = include_bytes!("../assets/icon32.rgba");

const WM_TRAY_CALLBACK: u32 = WM_USER + 100;
const TRAY_UID: u32 = 1;

const CMD_OPEN: usize = 1001;
const CMD_DPI_1: usize = 1011;
const CMD_DPI_2: usize = 1012;
const CMD_DPI_3: usize = 1013;
const CMD_DPI_4: usize = 1014;
const CMD_QUIT: usize = 1099;

static SHOULD_POLL_NOW: AtomicBool = AtomicBool::new(false);
/// Menu and tooltip language (set once from `--lang`).
static VIETNAMESE: AtomicBool = AtomicBool::new(false);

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

        let mut tray_added = Shell_NotifyIconW(NIM_ADD, &nid) != 0;

        // Trim working set right away so idle tray stays tiny (~4-8 MB)
        platform::trim_memory();

        let mut last_poll = Instant::now()
            .checked_sub(Duration::from_secs(28))
            .unwrap_or_else(Instant::now);
        let mut last_retry = Instant::now();
        // Battery smoothing must outlive each short-lived driver, or the shown % never moves.
        let mut battery_model = crate::mouse::battery::BatteryEstimator::default();
        let mut running = true;

        while running {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    running = false;
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if !running {
                break;
            }

            if !tray_added && last_retry.elapsed() >= Duration::from_secs(3) {
                last_retry = Instant::now();
                nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
                tray_added = Shell_NotifyIconW(NIM_ADD, &nid) != 0;
            }

            let force = SHOULD_POLL_NOW.swap(false, Ordering::Relaxed);
            if force || last_poll.elapsed() >= Duration::from_secs(30) {
                last_poll = Instant::now();
                if !platform::is_mutex_held(platform::MUTEX_GUI) {
                    if let Ok(api) = HidApi::new() {
                        let mut m = VgnMouseDriver::new();
                        m.battery_model = std::mem::take(&mut battery_model);
                        let tip = if let Ok(true) = m.connect(&api) {
                            format_mouse_tooltip(&m)
                        } else {
                            t("GearLite - click to open", "GearLite - bấm để mở").into()
                        };
                        battery_model = std::mem::take(&mut m.battery_model);
                        write_tip(&mut nid, &tip);
                        if tray_added {
                            nid.uFlags = NIF_TIP;
                            if Shell_NotifyIconW(NIM_MODIFY, &nid) == 0 {
                                tray_added = false;
                            }
                        }
                    }
                    platform::trim_memory();
                }
            }

            std::thread::sleep(Duration::from_millis(60));
        }

        if tray_added {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        if owns_icon {
            DestroyIcon(hicon);
        }
        DestroyWindow(hwnd);
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Sent by the GUI when the user chose "Quit completely".
    if msg == WM_CLOSE {
        unsafe { PostQuitMessage(0) };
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
        DestroyMenu(menu);

        match cmd {
            CMD_OPEN => open_or_focus_gui(),
            CMD_DPI_1 => switch_dpi_stage(0),
            CMD_DPI_2 => switch_dpi_stage(1),
            CMD_DPI_3 => switch_dpi_stage(2),
            CMD_DPI_4 => switch_dpi_stage(3),
            CMD_QUIT => PostQuitMessage(0),
            _ => {}
        }
    }
}

fn switch_dpi_stage(stage: u8) {
    if !platform::is_mutex_held(platform::MUTEX_GUI) {
        if let Ok(api) = HidApi::new() {
            let mut m = VgnMouseDriver::new();
            if let Ok(true) = m.connect(&api) {
                let _ = m.set_current_dpi_stage(stage);
            }
        }
        SHOULD_POLL_NOW.store(true, Ordering::Relaxed);
        platform::trim_memory();
    }
}

fn open_or_focus_gui() {
    if platform::is_mutex_held(platform::MUTEX_GUI) {
        platform::focus_existing_window();
    } else {
        platform::spawn_self(&[]);
    }
}

fn write_tip(nid: &mut NOTIFYICONDATAW, text: &str) {
    nid.szTip.fill(0);
    for (i, u) in text.encode_utf16().take(127).enumerate() {
        nid.szTip[i] = u;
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
        let cur_dpi = s.dpis[s.current_dpi_stage as usize].x;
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

    let hbm_mask = unsafe { CreateBitmap(w, h, 1, 1, ptr::null()) };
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
