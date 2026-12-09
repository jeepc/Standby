use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OverlaySkin {
    /// 纯黑息屏：全黑无字，鼠标移动时角落极暗浮现剩余时间（可切换完全无字）
    #[default]
    PureBlack,
    /// 假装系统更新：按当前系统匹配 macOS / Windows Update 风格，进度严格对应剩余休息时间
    FakeSystemUpdate,
    /// 极简暗色倒计时：居中清晰倒计时
    MinimalDark,
}

impl OverlaySkin {
    pub fn label(self) -> &'static str {
        match self {
            Self::PureBlack => "纯黑息屏",
            Self::FakeSystemUpdate => "假装系统更新",
            Self::MinimalDark => "极简暗色倒计时",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::PureBlack => "全黑界面，动鼠标在角落微弱显示剩余时间",
            Self::FakeSystemUpdate => "自动匹配当前系统更新界面，进度条映射真实剩余时间",
            Self::MinimalDark => "深色背景居中大字倒计时，适合居家使用",
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::PureBlack, Self::FakeSystemUpdate, Self::MinimalDark]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PreBreakCorner {
    TopRight,
    BottomRight,
    #[default]
    #[serde(other)]
    TopCenter,
}

impl PreBreakCorner {
    pub fn label(self) -> &'static str {
        match self {
            Self::TopCenter => "上方居中",
            Self::TopRight => "右上角",
            Self::BottomRight => "右下角",
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::TopCenter, Self::TopRight, Self::BottomRight]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// 工作时长（分钟），默认 45
    pub work_minutes: u32,
    /// 预倒计时缓冲（秒），默认 10
    pub pre_break_seconds: u32,
    /// 强制休息时长（分钟），默认 5
    pub rest_minutes: u32,
    /// 强制休息时长（秒），默认 0，可与分钟同时设置
    pub rest_seconds: u32,
    /// 休息遮罩皮肤
    pub skin: OverlaySkin,
    /// 纯黑息屏下是否完全无字（即使移动鼠标也不显示剩余时间）
    pub pure_black_silent: bool,
    /// 10 秒预倒计时悬浮窗位置
    pub pre_break_corner: PreBreakCorner,
    /// 息屏/休息倒计时结束后自动锁屏，默认开启
    pub lock_screen_after_rest: bool,
    /// 开机自启
    pub auto_launch: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            work_minutes: 45,
            pre_break_seconds: 10,
            rest_minutes: 5,
            rest_seconds: 0,
            skin: OverlaySkin::PureBlack,
            pure_black_silent: false,
            pre_break_corner: PreBreakCorner::BottomRight,
            lock_screen_after_rest: true,
            auto_launch: false,
        }
    }
}

impl AppConfig {
    pub fn sanitize(&mut self) {
        self.work_minutes = self.work_minutes.clamp(1, 240);
        self.pre_break_seconds = self.pre_break_seconds.clamp(3, 60);
        self.rest_minutes = self.rest_minutes.clamp(0, 60);
        self.rest_seconds = self.rest_seconds.clamp(0, 59);
        if self.rest_minutes == 0 && self.rest_seconds < 5 {
            self.rest_seconds = 5;
        }
    }

    pub fn work_duration(&self) -> Duration {
        Duration::from_secs(u64::from(self.work_minutes) * 60)
    }

    pub fn pre_break_duration(&self) -> Duration {
        Duration::from_secs(u64::from(self.pre_break_seconds))
    }

    pub fn rest_duration(&self) -> Duration {
        Duration::from_secs(u64::from(self.rest_minutes) * 60 + u64::from(self.rest_seconds))
    }

    pub fn config_path() -> PathBuf {
        #[cfg(target_os = "macos")]
        {
            if let Ok(home) = std::env::var("HOME") {
                return PathBuf::from(home)
                    .join("Library")
                    .join("Application Support")
                    .join("standby")
                    .join("config.json");
            }
        }

        #[cfg(target_os = "windows")]
        {
            if let Ok(appdata) = std::env::var("APPDATA") {
                return PathBuf::from(appdata).join("standby").join("config.json");
            }
        }

        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            if let Ok(home) = std::env::var("HOME") {
                return PathBuf::from(home)
                    .join(".config")
                    .join("standby")
                    .join("config.json");
            }
        }

        PathBuf::from("standby_config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match fs::read_to_string(&path) {
            Ok(content) => match serde_json::from_str::<Self>(&content) {
                Ok(mut cfg) => {
                    cfg.sanitize();
                    cfg
                }
                Err(_) => Self::default(),
            },
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_clamps_out_of_range_values() {
        let mut cfg = AppConfig {
            work_minutes: 0,
            pre_break_seconds: 1,
            rest_minutes: 999,
            rest_seconds: 99,
            ..Default::default()
        };
        cfg.sanitize();
        assert_eq!(cfg.work_minutes, 1);
        assert_eq!(cfg.pre_break_seconds, 3);
        assert_eq!(cfg.rest_minutes, 60);
        assert_eq!(cfg.rest_seconds, 59);

        let mut zero_rest = AppConfig {
            rest_minutes: 0,
            rest_seconds: 0,
            ..Default::default()
        };
        zero_rest.sanitize();
        assert_eq!(zero_rest.rest_minutes, 0);
        assert_eq!(zero_rest.rest_seconds, 5);
        assert_eq!(zero_rest.rest_duration(), Duration::from_secs(5));
    }

    #[test]
    fn serde_roundtrip_preserves_fields() {
        let cfg = AppConfig {
            work_minutes: 50,
            pre_break_seconds: 15,
            rest_minutes: 8,
            rest_seconds: 30,
            skin: OverlaySkin::FakeSystemUpdate,
            pure_black_silent: true,
            pre_break_corner: PreBreakCorner::TopRight,
            lock_screen_after_rest: false,
            auto_launch: true,
        };
        let json = serde_json::to_string(&cfg).expect("serialize config");
        let parsed: AppConfig = serde_json::from_str(&json).expect("deserialize config");
        assert_eq!(cfg, parsed);
    }
}

