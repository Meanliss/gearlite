//! Windows platform helpers: low-RAM working-set trim, single-instance mutexes,
//! startup registry entry, and live memory usage reporting.

#[cfg(windows)]
use std::cell::Cell;
#[cfg(windows)]
use std::sync::atomic::{AtomicIsize, Ordering};

#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, LRESULT, RECT,
        WPARAM,
    },
    Globalization::{GetUserDefaultLangID, GetUserDefaultUILanguage},
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST},
    System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Registry::{
            RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
            RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE,
            REG_SZ,
        },
        Threading::{
            CreateMutexW, GetCurrentProcess, OpenMutexW, SetProcessWorkingSetSize,
        },
    },
    UI::{
        HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            FindWindowW, GetWindowLongW, GetWindowRect, IsIconic, IsZoomed, PostMessageW,
            SetForegroundWindow, SetWindowPos, ShowWindow, SystemParametersInfoW, GWL_EXSTYLE, GWL_STYLE, MINMAXINFO,
            SPI_GETCLIENTAREAANIMATION,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_RESTORE, SW_SHOW, WINDOWPOS,
            WM_CLOSE, WM_DPICHANGED, WM_GETMINMAXINFO, WM_NCDESTROY, WM_WINDOWPOSCHANGING,
        },
    },
};

pub const WINDOW_TITLE: &str = "GearLite";
pub const MUTEX_GUI: &str = "Local\\GearLite_GUI_Mutex";
pub const MUTEX_TRAY: &str = "Local\\GearLite_Tray_Mutex";
pub const TRAY_WINDOW_CLASS: &str = "GearLiteTrayWindowClass";

/// True when the Windows display language or regional format is Vietnamese.
pub fn system_prefers_vietnamese() -> bool {
    #[cfg(windows)]
    unsafe {
        const LANG_VIETNAMESE: u16 = 0x2A;
        (GetUserDefaultUILanguage() & 0x3FF) == LANG_VIETNAMESE
            || (GetUserDefaultLangID() & 0x3FF) == LANG_VIETNAMESE
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// False when "Animation effects" is turned off in Windows' accessibility settings.
pub fn animations_enabled() -> bool {
    #[cfg(windows)]
    unsafe {
        let mut on: i32 = 1;
        let ok = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0);
        ok == 0 || on != 0
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Ask Windows to trim unused pages from this process's working set.
pub fn trim_memory() {
    #[cfg(windows)]
    unsafe {
        let proc = GetCurrentProcess();
        let _ = SetProcessWorkingSetSize(proc, usize::MAX, usize::MAX);
    }
}

/// Return current process working set (RSS) in megabytes.
pub fn current_ram_mb() -> f32 {
    #[cfg(windows)]
    unsafe {
        let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) != 0 {
            return pmc.WorkingSetSize as f32 / (1024.0 * 1024.0);
        }
    }
    0.0
}

pub struct NamedMutexGuard {
    #[cfg(windows)]
    handle: HANDLE,
}

impl Drop for NamedMutexGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            if !self.handle.is_null() {
                CloseHandle(self.handle);
            }
        }
    }
}

pub fn try_acquire_mutex(name: &str) -> Option<NamedMutexGuard> {
    #[cfg(windows)]
    unsafe {
        let w = to_wide(name);
        let handle = CreateMutexW(std::ptr::null(), 1, w.as_ptr());
        if handle.is_null() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            return None;
        }
        Some(NamedMutexGuard { handle })
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        Some(NamedMutexGuard {})
    }
}

pub fn is_mutex_held(name: &str) -> bool {
    #[cfg(windows)]
    unsafe {
        let w = to_wide(name);
        let handle = OpenMutexW(0x0010_0000, 0, w.as_ptr());
        if handle.is_null() {
            false
        } else {
            CloseHandle(handle);
            true
        }
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        false
    }
}

pub fn focus_existing_window() {
    #[cfg(windows)]
    unsafe {
        let title = to_wide(WINDOW_TITLE);
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            } else {
                ShowWindow(hwnd, SW_SHOW);
            }
            SetForegroundWindow(hwnd);
        }
    }
}

pub fn spawn_self(args: &[&str]) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).args(args).spawn();
    }
}

/// Start the tray icon process if it isn't running. `lang` is "en" or "vi".
pub fn ensure_tray_daemon_running(lang: &str) {
    if !is_mutex_held(MUTEX_TRAY) {
        spawn_self(&["--tray", "--lang", lang]);
    }
}

/// Ask a running tray icon process to quit (used when the user picks "Quit completely").
pub fn stop_tray_daemon() {
    #[cfg(windows)]
    unsafe {
        let class = to_wide(TRAY_WINDOW_CLASS);
        let hwnd = FindWindowW(class.as_ptr(), std::ptr::null());
        if !hwnd.is_null() {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
    }
}

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE_NAME: &str = "GearLite";

pub fn is_autostart_enabled() -> bool {
    #[cfg(windows)]
    unsafe {
        let subkey = to_wide(RUN_SUBKEY);
        let val_name = to_wide(RUN_VALUE_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let mut size: u32 = 0;
        let exists = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        ) == 0;
        RegCloseKey(hkey);
        exists
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Path of `VGN VHUB.exe` as its installer registered it, when VHUB is installed.
pub fn vhub_exe_from_registry() -> Option<std::path::PathBuf> {
    // The installer derives this ID from the app's name, so it is the same on every PC.
    #[cfg(windows)]
    {
        const KEY: &str =
            "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\0ab70d9d-4404-5a2a-bc5d-862d6df86ead";
        let icon = [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
            .into_iter()
            .find_map(|root| read_registry_string(root, KEY, "DisplayIcon"))?;
        // "C:\...\VGN VHUB.exe,0"
        let path = icon.rsplit_once(',').map_or(icon.as_str(), |(p, _)| p);
        Some(path.trim_matches('"').into())
    }
    #[cfg(not(windows))]
    None
}

#[cfg(windows)]
fn read_registry_string(root: HKEY, subkey: &str, value: &str) -> Option<String> {
    let (subkey, value) = (to_wide(subkey), to_wide(value));
    let mut hkey: HKEY = std::ptr::null_mut();
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let mut kind = 0u32;
    let ok = unsafe {
        if RegOpenKeyExW(root, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let r = RegQueryValueExW(hkey, value.as_ptr(), std::ptr::null_mut(), &mut kind, buf.as_mut_ptr().cast(), &mut size);
        RegCloseKey(hkey);
        r == 0 && kind == REG_SZ
    };
    let len = (size as usize / 2).min(buf.len());
    ok.then(|| String::from_utf16_lossy(&buf[..len]).trim_end_matches('\0').to_string())
}

/// Add or remove the "start with Windows" entry. `lang` is passed on to the tray process.
pub fn set_autostart(enable: bool, lang: &str) -> Result<(), String> {
    #[cfg(windows)]
    unsafe {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let subkey = to_wide(RUN_SUBKEY);
        let val_name = to_wide(RUN_VALUE_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();
        let status = if enable {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                std::ptr::null(),
                &mut hkey,
                std::ptr::null_mut(),
            )
        } else {
            RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_WRITE, &mut hkey)
        };
        if status != 0 {
            if !enable && status == 2 {
                return Ok(());
            }
            return Err(format!("Failed to open HKCU Run key (code {status})"));
        }
        let res = if enable {
            let cmd = format!("\"{}\" --tray --lang {lang}", exe.display());
            let wide_cmd = to_wide(&cmd);
            let byte_len = (wide_cmd.len() * 2) as u32;
            let st = RegSetValueExW(
                hkey,
                val_name.as_ptr(),
                0,
                REG_SZ,
                wide_cmd.as_ptr() as *const u8,
                byte_len,
            );
            if st == 0 {
                Ok(())
            } else {
                Err(format!("Failed to write Run registry value (code {st})"))
            }
        } else {
            let st = RegDeleteValueW(hkey, val_name.as_ptr());
            if st == 0 || st == 2 {
                Ok(())
            } else {
                Err(format!("Failed to remove Run registry value (code {st})"))
            }
        };
        RegCloseKey(hkey);
        res
    }
    #[cfg(not(windows))]
    {
        let _ = (enable, lang);
        Ok(())
    }
}

#[cfg(windows)]
const MULTIMON_SUBCLASS_ID: usize = 0x474C_4450;

#[cfg(windows)]
struct MultiMonFixState {
    min_inner_w: f32,
    min_inner_h: f32,
    in_dpi_change: Cell<bool>,
    pending_dpi_rect: Cell<Option<RECT>>,
    reentry_depth: Cell<u32>,
    destroyed: Cell<bool>,
}

/// Work around three Windows multi-monitor bugs in `winit 0.30` / `egui-winit 0.31`:
/// 1. `winit`'s `WM_DPICHANGED` handler ignores Windows' `suggested_rect` and calls
///    `MonitorFromWindow` during an active drag (which still points to the *old* monitor on
///    Windows 11 24H2+), nudging the window backwards across the seam and causing DPI
///    ping-pong, double-scaling, and stalls. We let `winit` update its scale factor and emit
///    `ScaleFactorChanged`, while rewriting its `SetWindowPos` inside `WM_WINDOWPOSCHANGING`
///    to Windows' exact `suggested_rect`.
/// 2. `egui-winit` freezes `min_inner_size` in startup physical pixels; we enforce it live
///    from `GetDpiForWindow` in `WM_GETMINMAXINFO`.
/// 3. Restoring a saved window on a negative-coordinate secondary monitor with a different
///    DPI can place it off-screen (`egui#4918`); we clamp it back onto the nearest work area.
#[cfg(windows)]
static SUBCLASSED_HWND: AtomicIsize = AtomicIsize::new(0);

#[cfg(windows)]
pub fn install_multimonitor_window_fix(hwnd_raw: isize, min_inner_w: f32, min_inner_h: f32) {
    let hwnd = hwnd_raw as HWND;
    if hwnd.is_null() {
        return;
    }
    unsafe {
        if SUBCLASSED_HWND.swap(hwnd_raw, Ordering::AcqRel) == hwnd_raw {
            ensure_window_on_screen(hwnd);
            return;
        }
        let state = Box::into_raw(Box::new(MultiMonFixState {
            min_inner_w,
            min_inner_h,
            in_dpi_change: Cell::new(false),
            pending_dpi_rect: Cell::new(None),
            reentry_depth: Cell::new(0),
            destroyed: Cell::new(false),
        }));
        if SetWindowSubclass(hwnd, Some(multimonitor_subclass_proc), MULTIMON_SUBCLASS_ID, state as usize) == 0 {
            SUBCLASSED_HWND.compare_exchange(hwnd_raw, 0, Ordering::AcqRel, Ordering::Relaxed).ok();
            drop(Box::from_raw(state));
            return;
        }
        ensure_window_on_screen(hwnd);
    }
}

#[cfg(windows)]
unsafe extern "system" fn multimonitor_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid_subclass: usize,
    ref_data: usize,
) -> LRESULT {
    let state = ref_data as *const MultiMonFixState;
    if state.is_null() {
        return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    }
    unsafe {
        // Track re-entrancy with Cell fields only (never hold `&mut` across DefSubclassProc)
        // and defer freeing `state` until the outermost frame exits if WM_NCDESTROY nests.
        (*state).reentry_depth.set((*state).reentry_depth.get() + 1);
        let res = match msg {
            WM_DPICHANGED if lparam != 0 => {
                if (*state).in_dpi_change.get() {
                    0
                } else {
                    let suggested = *(lparam as *const RECT);
                    (*state).in_dpi_change.set(true);
                    (*state).pending_dpi_rect.set(Some(suggested));
                    let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                    (*state).pending_dpi_rect.set(None);
                    (*state).in_dpi_change.set(false);
                    r
                }
            }
            WM_WINDOWPOSCHANGING if lparam != 0 => {
                let wp = &mut *(lparam as *mut WINDOWPOS);
                if (wp.flags & (SWP_NOMOVE | SWP_NOSIZE)) == 0 {
                    if let Some(r) = (*state).pending_dpi_rect.take() {
                        let (min_w, min_h) = min_outer_size_for_dpi(
                            hwnd,
                            (*state).min_inner_w,
                            (*state).min_inner_h,
                        );
                        wp.x = r.left;
                        wp.y = r.top;
                        wp.cx = (r.right - r.left).max(min_w);
                        wp.cy = (r.bottom - r.top).max(min_h);
                    }
                }
                DefSubclassProc(hwnd, msg, wparam, lparam)
            }
            WM_GETMINMAXINFO if lparam != 0 => {
                let min_inner_w = (*state).min_inner_w;
                let min_inner_h = (*state).min_inner_h;
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                let (min_w, min_h) = min_outer_size_for_dpi(hwnd, min_inner_w, min_inner_h);
                let mmi = &mut *(lparam as *mut MINMAXINFO);
                mmi.ptMinTrackSize.x = min_w;
                mmi.ptMinTrackSize.y = min_h;
                r
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(hwnd, Some(multimonitor_subclass_proc), MULTIMON_SUBCLASS_ID);
                SUBCLASSED_HWND.compare_exchange(hwnd as isize, 0, Ordering::AcqRel, Ordering::Relaxed).ok();
                (*state).destroyed.set(true);
                DefSubclassProc(hwnd, msg, wparam, lparam)
            }
            _ => DefSubclassProc(hwnd, msg, wparam, lparam),
        };
        let remaining = (*state).reentry_depth.get().saturating_sub(1);
        (*state).reentry_depth.set(remaining);
        if remaining == 0 && (*state).destroyed.get() {
            drop(Box::from_raw(state as *mut MultiMonFixState));
        }
        res
    }
}

#[cfg(windows)]
unsafe fn min_outer_size_for_dpi(hwnd: HWND, min_inner_w: f32, min_inner_h: f32) -> (i32, i32) {
    unsafe {
        let dpi = match GetDpiForWindow(hwnd) {
            0 => 96,
            d => d,
        };
        let scale = dpi as f32 / 96.0;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: (min_inner_w * scale).round() as i32,
            bottom: (min_inner_h * scale).round() as i32,
        };
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        AdjustWindowRectExForDpi(&mut r, style, 0, ex_style, dpi);
        (r.right - r.left, r.bottom - r.top)
    }
}

#[cfg(windows)]
unsafe fn ensure_window_on_screen(hwnd: HWND) {
    unsafe {
        if IsZoomed(hwnd) != 0 || IsIconic(hwnd) != 0 {
            return;
        }
        let mut rect: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return;
        }
        let mon = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
        if mon.is_null() {
            return;
        }
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return;
        }
        let work = mi.rcWork;
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        let overlap_x = rect.right.min(work.right) - rect.left.max(work.left);
        let title_visible = rect.top >= work.top && rect.top <= work.bottom - 40;
        if overlap_x < 120.min(w) || !title_visible {
            let max_x = (work.right - w).max(work.left);
            let max_y = (work.bottom - h).max(work.top);
            let x = rect.left.clamp(work.left, max_x);
            let y = rect.top.clamp(work.top, max_y);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}
