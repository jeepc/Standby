use gpui::Window;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSColor, NSStatusWindowLevel, NSView, NSWindow,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_graphics::CGShieldingWindowLevel;
use objc2_foundation::MainThreadMarker;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::fs;
use std::path::PathBuf;

// CoreGraphics 直接 FFI：读取系统全局键鼠空闲时长，无需辅助功能权限
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceSecondsSinceLastEventType(state_id: i32, event_type: u32) -> f64;
}

// 链接 ServiceManagement.framework 以支持 macOS 13+ 原生 SMAppService 登录项
#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

const CG_EVENT_SOURCE_STATE_COMBINED_SESSION: i32 = 0;
const CG_ANY_INPUT_EVENT_TYPE: u32 = u32::MAX;
const LAUNCH_AGENT_LABEL: &str = "com.standby.app";

pub fn init_accessory_mode() {
    if let Some(mtm) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    }
}

fn ns_window_from_gpui(window: &Window) -> Option<Retained<NSWindow>> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return None;
    };
    let view_ptr = appkit.ns_view.as_ptr() as *const NSView;
    if view_ptr.is_null() {
        return None;
    }
    // SAFETY: gpui 在主线程持有有效的 NSView 指针，此处仅读取其所属 NSWindow
    let view = unsafe { &*view_ptr };
    view.window()
}

pub fn configure_pre_break_window(window: &Window) {
    let Some(ns_window) = ns_window_from_gpui(window) else {
        return;
    };

    ns_window.setIgnoresMouseEvents(true);
    ns_window.setHasShadow(false);
    ns_window.setOpaque(false);
    ns_window.setBackgroundColor(Some(&NSColor::clearColor()));
    ns_window.setHidesOnDeactivate(false);
    ns_window.setLevel(NSStatusWindowLevel + 1);
    ns_window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    ns_window.orderFrontRegardless();
}

pub fn configure_overlay_window(window: &Window) {
    let Some(ns_window) = ns_window_from_gpui(window) else {
        return;
    };

    ns_window.setStyleMask(NSWindowStyleMask::Borderless);
    ns_window.setHasShadow(false);
    ns_window.setHidesOnDeactivate(false);
    ns_window.setIgnoresMouseEvents(false);
    ns_window.setLevel(CGShieldingWindowLevel() as isize);
    ns_window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );

    if let Some(screen) = ns_window.screen() {
        ns_window.setFrame_display(screen.frame(), true);
    }

    if let Some(mtm) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(mtm);
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
    }
    ns_window.makeKeyAndOrderFront(None);
    ns_window.orderFrontRegardless();
}

pub fn keep_overlay_front(window: &Window) {
    let Some(ns_window) = ns_window_from_gpui(window) else {
        return;
    };

    ns_window.setLevel(CGShieldingWindowLevel() as isize);
    if let Some(screen) = ns_window.screen() {
        let current = ns_window.frame();
        let target = screen.frame();
        if (current.size.width - target.size.width).abs() > 1.0
            || (current.size.height - target.size.height).abs() > 1.0
        {
            ns_window.setFrame_display(target, true);
        }
    }
    if let Some(mtm) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(mtm);
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
    }
    ns_window.orderFrontRegardless();
}

pub fn activate_settings_window(window: &Window) {
    let Some(ns_window) = ns_window_from_gpui(window) else {
        return;
    };

    if let Some(mtm) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(mtm);
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
    }
    ns_window.makeKeyAndOrderFront(None);
}

pub fn system_idle_seconds() -> u64 {
    let secs = unsafe {
        CGEventSourceSecondsSinceLastEventType(
            CG_EVENT_SOURCE_STATE_COMBINED_SESSION,
            CG_ANY_INPUT_EVENT_TYPE,
        )
    };
    if secs.is_finite() && secs >= 0.0 {
        secs as u64
    } else {
        0
    }
}

fn launch_agent_path() -> Result<PathBuf, String> {
    let home = std::env::var("HOME").map_err(|_| "无法获取 HOME 环境变量".to_string())?;
    Ok(PathBuf::from(home)
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{LAUNCH_AGENT_LABEL}.plist")))
}

fn is_running_in_app_bundle() -> bool {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().contains(".app/Contents/MacOS/"))
        .unwrap_or(false)
}

fn sm_main_app_service() -> Option<*mut AnyObject> {
    if !is_running_in_app_bundle() {
        return None;
    }
    let cls = AnyClass::get(c"SMAppService")?;
    let service: *mut AnyObject = unsafe { msg_send![cls, mainAppService] };
    if service.is_null() {
        None
    } else {
        Some(service)
    }
}

pub fn is_auto_launch_enabled() -> bool {
    if let Some(service) = sm_main_app_service() {
        // SMAppServiceStatus: 0=NotRegistered, 1=Enabled, 2=RequiresApproval, 3=NotFound
        let status: isize = unsafe { msg_send![service, status] };
        if status == 1 || status == 2 {
            return true;
        }
    }
    launch_agent_path().map(|p| p.exists()).unwrap_or(false)
}

pub fn set_auto_launch(enabled: bool) -> Result<(), String> {
    // 若在 .app 包内运行且系统支持 macOS 13+ SMAppService，优先使用官方原生登录项
    // （会直接出现在「登录时打开」列表，原生显示 Standby 应用名与图标）
    if let Some(service) = sm_main_app_service() {
        let mut err: *mut AnyObject = std::ptr::null_mut();
        let ok: Bool = if enabled {
            unsafe { msg_send![service, registerAndReturnError: &mut err] }
        } else {
            unsafe { msg_send![service, unregisterAndReturnError: &mut err] }
        };

        if ok.as_bool() {
            // 清理可能残留的旧 LaunchAgent plist，避免“App 后台活动”里重复出现 exec 项
            if let Ok(plist_path) = launch_agent_path() {
                if plist_path.exists() {
                    let _ = fs::remove_file(plist_path);
                }
            }
            return Ok(());
        }
        // 注销时若本来未注册也继续清理旧 plist 并返回成功
        if !enabled {
            if let Ok(plist_path) = launch_agent_path() {
                if plist_path.exists() {
                    let _ = fs::remove_file(plist_path);
                }
            }
            return Ok(());
        }
    }

    // 回退方案（开发期 cargo run 裸二进制或旧版 macOS）：使用 LaunchAgents plist
    let plist_path = launch_agent_path()?;
    if !enabled {
        if plist_path.exists() {
            fs::remove_file(&plist_path).map_err(|e| format!("移除开机自启配置失败: {e}"))?;
        }
        return Ok(());
    }

    let exe = std::env::current_exe().map_err(|e| format!("获取当前程序路径失败: {e}"))?;
    let exe_str = exe.to_string_lossy();
    let escaped_exe = exe_str
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");

    if let Some(parent) = plist_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建 LaunchAgents 目录失败: {e}"))?;
    }

    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LAUNCH_AGENT_LABEL}</string>
    <key>AssociatedBundleIdentifiers</key>
    <array>
        <string>{LAUNCH_AGENT_LABEL}</string>
    </array>
    <key>ProgramArguments</key>
    <array>
        <string>{escaped_exe}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <false/>
</dict>
</plist>
"#
    );

    fs::write(&plist_path, plist).map_err(|e| format!("写入开机自启配置失败: {e}"))
}

unsafe extern "C" {
    fn dlopen(filename: *const std::ffi::c_char, flag: std::ffi::c_int) -> *mut std::ffi::c_void;
    fn dlsym(
        handle: *mut std::ffi::c_void,
        symbol: *const std::ffi::c_char,
    ) -> *mut std::ffi::c_void;
}

const RTLD_LAZY: std::ffi::c_int = 1;

pub fn lock_screen() {
    unsafe {
        let lib_path = c"/System/Library/PrivateFrameworks/login.framework/login";
        let sym_name = c"SACLockScreenImmediate";
        let handle = dlopen(lib_path.as_ptr(), RTLD_LAZY);
        if !handle.is_null() {
            let sym = dlsym(handle, sym_name.as_ptr());
            if !sym.is_null() {
                let lock_fn: extern "C" fn() = std::mem::transmute(sym);
                lock_fn();
                return;
            }
        }
    }

    // 兜底：若私有框架不可用，触发显示器休眠锁屏
    let _ = std::process::Command::new("pmset")
        .arg("displaysleepnow")
        .spawn();
}
