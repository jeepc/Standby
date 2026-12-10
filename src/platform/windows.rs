use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};
use windows_sys::Win32::System::Shutdown::LockWorkStation;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, GWL_EXSTYLE, GWL_STYLE, GWLP_WNDPROC, GetWindowLongPtrW,
    HWND_TOPMOST, SW_HIDE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SWP_SHOWWINDOW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    WM_NCCALCSIZE, WM_NCDESTROY, WNDPROC, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME, WS_VISIBLE,
};

fn overlay_wndprocs() -> &'static Mutex<HashMap<isize, isize>> {
    static MAP: OnceLock<Mutex<HashMap<isize, isize>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

unsafe extern "system" fn overlay_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // GPUI 对非全屏无标题栏窗口会在 WM_NCCALCSIZE 中扣除左右和底部的 frame_thickness
    // （以及 Win11 顶部 1~2px），导致遮罩窗口左、右、下边缘出现一圈空隙。
    // 在 wparam != 0 时直接返回 0，使客户区严格等于窗口矩形（铺满整块屏幕）。
    if msg == WM_NCCALCSIZE && wparam != 0 {
        return 0;
    }

    let orig = if msg == WM_NCDESTROY {
        overlay_wndprocs()
            .lock()
            .ok()
            .and_then(|mut map| map.remove(&(hwnd as isize)))
    } else {
        overlay_wndprocs()
            .lock()
            .ok()
            .and_then(|map| map.get(&(hwnd as isize)).copied())
    };

    if let Some(orig_proc) = orig.filter(|&p| p != 0) {
        let proc_fn: WNDPROC = unsafe { std::mem::transmute(orig_proc) };
        unsafe { CallWindowProcW(proc_fn, hwnd, msg, wparam, lparam) }
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

fn install_overlay_wndproc(hwnd: HWND) {
    let Ok(mut map) = overlay_wndprocs().lock() else {
        return;
    };
    if map.contains_key(&(hwnd as isize)) {
        return;
    }
    let prev = unsafe {
        SetWindowLongPtrW(
            hwnd,
            GWLP_WNDPROC,
            overlay_wndproc as *const () as isize,
        )
    };
    if prev != 0 {
        map.insert(hwnd as isize, prev);
    }
}

const RUN_KEY_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE_NAME: &str = "Standby";

fn hwnd_from_gpui(window: &Window) -> Option<HWND> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return None;
    };
    Some(win32.hwnd.get() as HWND)
}

pub fn configure_keep_alive_window(window: &Window) {
    let Some(hwnd) = hwnd_from_gpui(window) else {
        return;
    };
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_ex = (ex_style & !(WS_EX_APPWINDOW as isize))
            | (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT) as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            1,
            1,
            SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED,
        );
        ShowWindow(hwnd, SW_HIDE);
    }
}

pub fn configure_pre_break_window(window: &Window) {
    let Some(hwnd) = hwnd_from_gpui(window) else {
        return;
    };
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_ex = ex_style
            | (WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOPMOST
                | WS_EX_NOACTIVATE
                | WS_EX_TOOLWINDOW) as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
        );
    }
}

pub fn configure_overlay_window(window: &Window) {
    let Some(hwnd) = hwnd_from_gpui(window) else {
        return;
    };
    install_overlay_wndproc(hwnd);
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let borderless = (style
            & !((WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU)
                as isize))
            | ((WS_POPUP | WS_VISIBLE) as isize);
        SetWindowLongPtrW(hwnd, GWL_STYLE, borderless);

        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_ex = (ex_style & !(WS_EX_TRANSPARENT as isize))
            | ((WS_EX_TOPMOST | WS_EX_TOOLWINDOW) as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);

        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            let rect = info.rcMonitor;
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
        } else {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
        }
        SetForegroundWindow(hwnd);
    }
}

pub fn keep_overlay_front(window: &Window) {
    let Some(hwnd) = hwnd_from_gpui(window) else {
        return;
    };
    unsafe {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        SetForegroundWindow(hwnd);
    }
}

pub fn activate_settings_window(window: &Window) {
    let Some(hwnd) = hwnd_from_gpui(window) else {
        return;
    };
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style | (WS_EX_TOOLWINDOW as isize));
        SetForegroundWindow(hwnd);
    }
}

pub fn system_idle_seconds() -> u64 {
    unsafe {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut info) == 0 {
            return 0;
        }
        let now_ms = GetTickCount64();
        let last_ms = u64::from(info.dwTime);
        // GetTickCount32 每 49.7 天回绕，取低 32 位差值
        let now_32 = (now_ms & 0xFFFF_FFFF) as u32;
        let diff_ms = now_32.wrapping_sub(info.dwTime);
        let _ = last_ms;
        u64::from(diff_ms / 1000)
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub fn is_auto_launch_enabled() -> bool {
    unsafe {
        let subkey = to_wide(RUN_KEY_PATH);
        let value = to_wide(RUN_VALUE_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        ) != 0
        {
            return false;
        }
        let exists = RegQueryValueExW(
            hkey,
            value.as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        ) == 0;
        RegCloseKey(hkey);
        exists
    }
}

pub fn set_auto_launch(enabled: bool) -> Result<(), String> {
    unsafe {
        let subkey = to_wide(RUN_KEY_PATH);
        let value = to_wide(RUN_VALUE_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();
        let open_res = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        );
        if open_res != 0 {
            return Err(format!("打开 Windows 启动项注册表失败: {open_res}"));
        }

        let result = if enabled {
            let exe = std::env::current_exe().map_err(|e| format!("获取程序路径失败: {e}"))?;
            let quoted = format!("\"{}\"", exe.to_string_lossy());
            let wide = to_wide(&quoted);
            let bytes = (wide.len() * 2) as u32;
            let set_res = RegSetValueExW(
                hkey,
                value.as_ptr(),
                0,
                REG_SZ,
                wide.as_ptr() as *const u8,
                bytes,
            );
            if set_res == 0 {
                Ok(())
            } else {
                Err(format!("写入 Windows 启动项失败: {set_res}"))
            }
        } else {
            let del_res = RegDeleteValueW(hkey, value.as_ptr());
            // ERROR_FILE_NOT_FOUND = 2 也视为已关闭
            if del_res == 0 || del_res == 2 {
                Ok(())
            } else {
                Err(format!("删除 Windows 启动项失败: {del_res}"))
            }
        };

        RegCloseKey(hkey);
        result
    }
}

pub fn lock_screen() {
    unsafe {
        let _ = LockWorkStation();
    }
}
