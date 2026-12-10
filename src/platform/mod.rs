#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use gpui::Window;

/// 启动时隐藏 Dock 图标（macOS Accessory 模式）
pub fn init_accessory_mode() {
    #[cfg(target_os = "macos")]
    macos::init_accessory_mode();
}

/// 将 Windows 后台保活窗口配置为完全隐藏、不进任务栏、不抢焦点、鼠标穿透
#[cfg(target_os = "windows")]
pub fn configure_keep_alive_window(window: &Window) {
    windows::configure_keep_alive_window(window);
}

/// 将预倒计时窗口配置为：鼠标穿透、不抢焦点、跨所有桌面悬浮置顶、透明无阴影
pub fn configure_pre_break_window(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::configure_pre_break_window(window);

    #[cfg(target_os = "windows")]
    windows::configure_pre_break_window(window);

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = window;
}

/// 将强制休息遮罩窗口配置为：无边框、覆盖菜单栏/任务栏、最高层级置顶、跨所有桌面与全屏应用
pub fn configure_overlay_window(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::configure_overlay_window(window);

    #[cfg(target_os = "windows")]
    windows::configure_overlay_window(window);

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = window;
}

/// 强制休息期间周期性或失焦时将遮罩拉回最前，对抗 Alt+Tab / Cmd+Tab 切换
pub fn keep_overlay_front(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::keep_overlay_front(window);

    #[cfg(target_os = "windows")]
    windows::keep_overlay_front(window);

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = window;
}

/// 将轻量设置浮窗激活并置前显示
pub fn activate_settings_window(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::activate_settings_window(window);

    #[cfg(target_os = "windows")]
    windows::activate_settings_window(window);

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = window;
}

/// 获取系统级键鼠空闲时长（秒），无需额外辅助功能权限
pub fn system_idle_seconds() -> u64 {
    #[cfg(target_os = "macos")]
    {
        macos::system_idle_seconds()
    }

    #[cfg(target_os = "windows")]
    {
        windows::system_idle_seconds()
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        0
    }
}

/// 设置或取消开机自启
pub fn set_auto_launch(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::set_auto_launch(enabled)
    }

    #[cfg(target_os = "windows")]
    {
        windows::set_auto_launch(enabled)
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = enabled;
        Ok(())
    }
}

/// 检查当前是否已启用开机自启
pub fn is_auto_launch_enabled() -> bool {
    #[cfg(target_os = "macos")]
    {
        macos::is_auto_launch_enabled()
    }

    #[cfg(target_os = "windows")]
    {
        windows::is_auto_launch_enabled()
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        false
    }
}

/// 立即锁定操作系统屏幕（零额外系统权限）
pub fn lock_screen() {
    #[cfg(target_os = "macos")]
    macos::lock_screen();

    #[cfg(target_os = "windows")]
    windows::lock_screen();
}
