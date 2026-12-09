use tray_icon::menu::{
    CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem,
};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    RestNow,
    TogglePause,
    OpenSettings,
    ToggleAutoLaunch,
    Quit,
}

pub struct TrayController {
    tray_icon: TrayIcon,
    status_item: MenuItem,
    rest_now_item: MenuItem,
    pause_item: MenuItem,
    settings_item: MenuItem,
    auto_launch_item: CheckMenuItem,
    quit_item: MenuItem,
    rest_now_id: MenuId,
    pause_id: MenuId,
    settings_id: MenuId,
    auto_launch_id: MenuId,
    quit_id: MenuId,
    last_status: String,
    last_paused: bool,
    last_resting: bool,
}

impl TrayController {
    pub fn new(initial_status: &str, auto_launch: bool) -> Result<Self, String> {
        let status_item = MenuItem::new(initial_status, false, None);
        let rest_now_item = MenuItem::new("立即休息", true, None);
        let pause_item = MenuItem::new("暂停计时", true, None);
        let settings_item = MenuItem::new("设置...", true, None);
        let auto_launch_item = CheckMenuItem::new("开机自启", true, auto_launch, None);
        let quit_item = MenuItem::new("退出", true, None);

        let rest_now_id = rest_now_item.id().clone();
        let pause_id = pause_item.id().clone();
        let settings_id = settings_item.id().clone();
        let auto_launch_id = auto_launch_item.id().clone();
        let quit_id = quit_item.id().clone();

        let menu = Menu::new();
        menu.append(&status_item).map_err(|e| e.to_string())?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| e.to_string())?;
        menu.append(&rest_now_item).map_err(|e| e.to_string())?;
        menu.append(&pause_item).map_err(|e| e.to_string())?;
        menu.append(&settings_item).map_err(|e| e.to_string())?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| e.to_string())?;
        menu.append(&auto_launch_item).map_err(|e| e.to_string())?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| e.to_string())?;
        menu.append(&quit_item).map_err(|e| e.to_string())?;

        let icon = build_minimal_ring_icon()?;
        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(format!("Standby · {initial_status}"))
            .with_icon(icon);

        #[cfg(target_os = "macos")]
        {
            builder = builder.with_icon_as_template(true);
        }

        let tray_icon = builder.build().map_err(|e| e.to_string())?;

        Ok(Self {
            tray_icon,
            status_item,
            rest_now_item,
            pause_item,
            settings_item,
            auto_launch_item,
            quit_item,
            rest_now_id,
            pause_id,
            settings_id,
            auto_launch_id,
            quit_id,
            last_status: initial_status.to_string(),
            last_paused: false,
            last_resting: false,
        })
    }

    pub fn update_state(&mut self, status: &str, is_paused: bool, is_resting: bool, auto_launch: bool) {
        if self.last_status != status {
            self.status_item.set_text(status);
            let _ = self.tray_icon.set_tooltip(Some(format!("Standby · {status}")));
            self.last_status = status.to_string();
        }

        if self.last_paused != is_paused {
            self.pause_item
                .set_text(if is_paused { "恢复计时" } else { "暂停计时" });
            self.last_paused = is_paused;
        }

        if self.last_resting != is_resting {
            let unlocked = !is_resting;
            self.rest_now_item.set_enabled(unlocked);
            self.pause_item.set_enabled(unlocked);
            self.settings_item.set_enabled(unlocked);
            self.auto_launch_item.set_enabled(unlocked);
            self.quit_item.set_enabled(unlocked);
            self.last_resting = is_resting;
        }

        if self.auto_launch_item.is_checked() != auto_launch {
            self.auto_launch_item.set_checked(auto_launch);
        }
    }

    pub fn poll_action(&self) -> Option<TrayAction> {
        let event = MenuEvent::receiver().try_recv().ok()?;
        let id = event.id;
        if id == self.rest_now_id {
            Some(TrayAction::RestNow)
        } else if id == self.pause_id {
            Some(TrayAction::TogglePause)
        } else if id == self.settings_id {
            Some(TrayAction::OpenSettings)
        } else if id == self.auto_launch_id {
            Some(TrayAction::ToggleAutoLaunch)
        } else if id == self.quit_id {
            Some(TrayAction::Quit)
        } else {
            None
        }
    }
}

/// 程序化生成 32x32 极简单色圆环+中心点图标（macOS 下作为模板图标自动适配明暗菜单栏）
fn build_minimal_ring_icon() -> Result<Icon, String> {
    let size: u32 = 32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let center = (size as f32 - 1.0) / 2.0;

    // macOS 模板图标只看 alpha 通道，Windows 托盘默认深色背景用亮白色更清晰
    let (r, g, b) = if cfg!(target_os = "macos") {
        (0u8, 0u8, 0u8)
    } else {
        (240u8, 242u8, 245u8)
    };

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();

            // 外环半径 10.5..13.0，中心圆点半径 0..3.2，带抗锯齿
            let ring_alpha = if (9.5..=13.5).contains(&dist) {
                let inner = ((dist - 9.5) / 1.0).clamp(0.0, 1.0);
                let outer = ((13.5 - dist) / 1.0).clamp(0.0, 1.0);
                inner.min(outer)
            } else {
                0.0
            };

            let dot_alpha = if dist <= 3.6 {
                ((3.6 - dist) / 1.0).clamp(0.0, 1.0)
            } else {
                0.0
            };

            let alpha = (ring_alpha.max(dot_alpha) * 255.0).round() as u8;
            let idx = ((y * size + x) * 4) as usize;
            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = alpha;
        }
    }

    Icon::from_rgba(rgba, size, size).map_err(|e| e.to_string())
}
