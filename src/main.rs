#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod config;
mod platform;
mod state;
mod tray;
mod ui;

use crate::config::{AppConfig, OverlaySkin, PreBreakCorner};
use crate::state::{Phase, TimerEngine, TransitionEvent};
use crate::tray::{TrayAction, TrayController};
use crate::ui::overlay::{OverlaySnapshot, OverlayView};
use crate::ui::pre_break::{PreBreakSnapshot, PreBreakView};
use crate::ui::settings::SettingsView;
use gpui::{
    App, AppContext, Application, Bounds, Point, Size, TitlebarOptions,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, px,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

#[cfg(target_os = "windows")]
struct KeepAliveView;

#[cfg(target_os = "windows")]
impl gpui::Render for KeepAliveView {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        gpui::div()
    }
}

struct AppRuntime {
    config: Arc<Mutex<AppConfig>>,
    engine: TimerEngine,
    tray: Option<TrayController>,
    pre_break_snapshot: Arc<Mutex<PreBreakSnapshot>>,
    overlay_snapshot: Arc<Mutex<OverlaySnapshot>>,
    allow_overlay_close: Arc<AtomicBool>,
    #[cfg(target_os = "windows")]
    _keep_alive_window: Option<WindowHandle<KeepAliveView>>,
    pre_break_window: Option<WindowHandle<PreBreakView>>,
    overlay_windows: Vec<WindowHandle<OverlayView>>,
    settings_window: Option<WindowHandle<SettingsView>>,
    preview_window: Option<WindowHandle<OverlayView>>,
    pending_config: Arc<Mutex<Option<AppConfig>>>,
    pending_preview: Arc<Mutex<Option<(OverlaySkin, bool)>>>,
    last_display_count: usize,
    tick_counter: u64,
}

impl AppRuntime {
    fn new() -> Self {
        let mut cfg = AppConfig::load();
        // 与系统实际开机自启状态保持同步
        cfg.auto_launch = platform::is_auto_launch_enabled();
        let engine = TimerEngine::new(&cfg);
        let initial_status = engine.status_text();
        let tray = TrayController::new(&initial_status, cfg.auto_launch).ok();

        Self {
            config: Arc::new(Mutex::new(cfg)),
            engine,
            tray,
            pre_break_snapshot: Arc::new(Mutex::new(PreBreakSnapshot::default())),
            overlay_snapshot: Arc::new(Mutex::new(OverlaySnapshot::default())),
            allow_overlay_close: Arc::new(AtomicBool::new(false)),
            #[cfg(target_os = "windows")]
            _keep_alive_window: None,
            pre_break_window: None,
            overlay_windows: Vec::new(),
            settings_window: None,
            preview_window: None,
            pending_config: Arc::new(Mutex::new(None)),
            pending_preview: Arc::new(Mutex::new(None)),
            last_display_count: 0,
            tick_counter: 0,
        }
    }

    #[cfg(target_os = "windows")]
    fn ensure_keep_alive_window(&mut self, cx: &mut App) {
        if self._keep_alive_window.is_some() {
            return;
        }
        // GPUI 在 Windows 上会在最后一个窗口销毁时自动调用 PostQuitMessage(0) 退出应用。
        // 保持一个隐藏的 1x1 保活窗口，确保关闭设置页/悬浮窗/休息遮罩后应用继续常驻托盘。
        let origin = cx
            .primary_display()
            .map(|d| d.bounds().origin)
            .unwrap_or(Point {
                x: px(0.0),
                y: px(0.0),
            });
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin,
                size: Size {
                    width: px(1.0),
                    height: px(1.0),
                },
            })),
            titlebar: None,
            focus: false,
            show: false,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };

        if let Ok(handle) = cx.open_window(options, |window, cx| {
            platform::configure_keep_alive_window(window);
            window.on_window_should_close(cx, |_, _| false);
            cx.new(|_| KeepAliveView)
        }) {
            self._keep_alive_window = Some(handle);
        }
    }

    fn current_config(&self) -> AppConfig {
        self.config
            .lock()
            .map(|c| c.clone())
            .unwrap_or_default()
    }

    fn handle_transition(&mut self, event: TransitionEvent, cx: &mut App) {
        match event {
            TransitionEvent::None => {}
            TransitionEvent::EnterPreBreak => {
                self.sync_pre_break_snapshot();
                self.open_pre_break_window(cx);
            }
            TransitionEvent::LeavePreBreak => {
                self.close_pre_break_window(cx);
            }
            TransitionEvent::EnterResting => {
                self.close_pre_break_window(cx);
                self.close_settings_window(cx);
                self.close_preview_window(cx);
                self.sync_overlay_snapshot();
                self.open_overlay_windows(cx);
            }
            TransitionEvent::LeaveResting => {
                self.close_overlay_windows(cx);
                if self.current_config().lock_screen_after_rest {
                    platform::lock_screen();
                }
            }
        }
    }

    fn sync_pre_break_snapshot(&self) {
        if let Ok(mut snap) = self.pre_break_snapshot.lock() {
            snap.remaining_secs = self.engine.remaining_secs_ceil();
            snap.progress = self.engine.progress();
        }
    }

    fn sync_overlay_snapshot(&self) {
        let cfg = self.current_config();
        if let Ok(mut snap) = self.overlay_snapshot.lock() {
            snap.remaining_secs = self.engine.remaining_secs_ceil();
            snap.progress = self.engine.progress();
            snap.skin = cfg.skin;
            snap.pure_black_silent = cfg.pure_black_silent;
            snap.is_preview = false;
        }
    }

    fn open_pre_break_window(&mut self, cx: &mut App) {
        self.close_pre_break_window(cx);

        let cfg = self.current_config();
        let display = cx
            .primary_display()
            .or_else(|| cx.displays().into_iter().next());

        let win_w = px(116.0);
        let win_h = px(116.0);
        let margin = px(28.0);

        let (bounds, display_id) = if let Some(d) = display {
            let db = d.bounds();
            let origin = match cfg.pre_break_corner {
                PreBreakCorner::TopCenter => Point {
                    x: db.origin.x + (db.size.width - win_w) * 0.5,
                    y: db.origin.y + margin + px(24.0),
                },
                PreBreakCorner::TopRight => Point {
                    x: db.origin.x + db.size.width - win_w - margin,
                    y: db.origin.y + margin + px(24.0),
                },
                PreBreakCorner::BottomRight => Point {
                    x: db.origin.x + db.size.width - win_w - margin,
                    y: db.origin.y + db.size.height - win_h - margin - px(36.0),
                },
            };
            (
                Bounds {
                    origin,
                    size: Size {
                        width: win_w,
                        height: win_h,
                    },
                },
                Some(d.id()),
            )
        } else {
            (
                Bounds {
                    origin: Point {
                        x: px(40.0),
                        y: px(40.0),
                    },
                    size: Size {
                        width: win_w,
                        height: win_h,
                    },
                },
                None,
            )
        };

        let snapshot = self.pre_break_snapshot.clone();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            focus: false,
            show: true,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            display_id,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };

        if let Ok(handle) = cx.open_window(options, |window, cx| {
            platform::configure_pre_break_window(window);
            cx.new(|_| PreBreakView::new(snapshot))
        }) {
            self.pre_break_window = Some(handle);
        }
    }

    fn close_pre_break_window(&mut self, cx: &mut App) {
        if let Some(handle) = self.pre_break_window.take() {
            let _ = handle.update(cx, |_, window, _| {
                window.remove_window();
            });
        }
    }

    fn open_overlay_windows(&mut self, cx: &mut App) {
        self.close_overlay_windows(cx);
        self.allow_overlay_close.store(false, Ordering::SeqCst);

        let displays = cx.displays();
        self.last_display_count = displays.len();

        for display in displays {
            let snapshot = self.overlay_snapshot.clone();
            let allow_close = self.allow_overlay_close.clone();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(display.bounds())),
                titlebar: None,
                focus: true,
                show: true,
                kind: WindowKind::PopUp,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                display_id: Some(display.id()),
                window_background: WindowBackgroundAppearance::Opaque,
                ..Default::default()
            };

            if let Ok(handle) = cx.open_window(options, |window, cx| {
                platform::configure_overlay_window(window);
                window.on_window_should_close(cx, move |_, _| {
                    allow_close.load(Ordering::SeqCst)
                });
                cx.new(|_| OverlayView::new(snapshot))
            }) {
                self.overlay_windows.push(handle);
            }
        }
    }

    fn close_overlay_windows(&mut self, cx: &mut App) {
        self.allow_overlay_close.store(true, Ordering::SeqCst);
        let windows = std::mem::take(&mut self.overlay_windows);
        for handle in windows {
            let _ = handle.update(cx, |_, window, _| {
                window.remove_window();
            });
        }
        self.allow_overlay_close.store(false, Ordering::SeqCst);
    }

    fn open_settings_window(&mut self, cx: &mut App) {
        if self.engine.is_resting() {
            return;
        }
        if let Some(handle) = self.settings_window {
            let ok = handle.update(cx, |_, window, _| {
                platform::activate_settings_window(window);
            });
            if ok.is_ok() {
                return;
            }
            self.settings_window = None;
        }

        let win_size = Size {
            width: px(460.0),
            height: px(620.0),
        };
        let bounds = Bounds::centered(None, win_size, cx);
        let cfg_arc = self.config.clone();
        let pending_cfg = self.pending_config.clone();
        let pending_preview = self.pending_preview.clone();

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Standby 设置".into()),
                appears_transparent: false,
                traffic_light_position: None,
            }),
            focus: true,
            show: true,
            kind: WindowKind::Normal,
            is_movable: true,
            is_resizable: true,
            is_minimizable: false,
            window_min_size: Some(Size {
                width: px(420.0),
                height: px(460.0),
            }),
            window_background: WindowBackgroundAppearance::Opaque,
            ..Default::default()
        };

        if let Ok(handle) = cx.open_window(options, |window, cx| {
            platform::activate_settings_window(window);
            cx.new(|_| {
                SettingsView::new(
                    cfg_arc,
                    Arc::new(move |new_cfg| {
                        if let Ok(mut slot) = pending_cfg.lock() {
                            *slot = Some(new_cfg);
                        }
                    }),
                    Arc::new(move |skin, silent| {
                        if let Ok(mut slot) = pending_preview.lock() {
                            *slot = Some((skin, silent));
                        }
                    }),
                )
            })
        }) {
            self.settings_window = Some(handle);
        }
    }

    fn close_settings_window(&mut self, cx: &mut App) {
        if let Some(handle) = self.settings_window.take() {
            let _ = handle.update(cx, |_, window, _| {
                window.remove_window();
            });
        }
    }

    fn open_preview_window(&mut self, skin: OverlaySkin, pure_black_silent: bool, cx: &mut App) {
        if self.engine.is_resting() {
            return;
        }
        self.close_preview_window(cx);

        let Some(display) = cx
            .primary_display()
            .or_else(|| cx.displays().into_iter().next())
        else {
            return;
        };

        let snap = Arc::new(Mutex::new(OverlaySnapshot {
            remaining_secs: 218,
            progress: 0.36,
            skin,
            pure_black_silent,
            is_preview: true,
        }));

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(display.bounds())),
            titlebar: None,
            focus: true,
            show: true,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            display_id: Some(display.id()),
            window_background: WindowBackgroundAppearance::Opaque,
            ..Default::default()
        };

        if let Ok(handle) = cx.open_window(options, |window, cx| {
            platform::configure_overlay_window(window);
            cx.new(|_| OverlayView::new(snap))
        }) {
            self.preview_window = Some(handle);
        }
    }

    fn close_preview_window(&mut self, cx: &mut App) {
        if let Some(handle) = self.preview_window.take() {
            let _ = handle.update(cx, |_, window, _| {
                window.remove_window();
            });
        }
    }

    fn apply_config_change(&mut self, mut new_cfg: AppConfig) {
        new_cfg.sanitize();
        let current_system_auto = platform::is_auto_launch_enabled();
        if new_cfg.auto_launch != current_system_auto {
            if let Err(err) = platform::set_auto_launch(new_cfg.auto_launch) {
                eprintln!("[standby] 切换开机自启失败: {err}");
                new_cfg.auto_launch = platform::is_auto_launch_enabled();
            }
        }
        if let Ok(mut guard) = self.config.lock() {
            *guard = new_cfg.clone();
        }
        let _ = new_cfg.save();
        self.engine.apply_config_update(&new_cfg);
    }

    fn step(&mut self, cx: &mut App) {
        self.tick_counter = self.tick_counter.wrapping_add(1);

        // 1. 处理设置浮窗异步写回的配置变更与预览请求
        let pending_cfg = self.pending_config.lock().ok().and_then(|mut g| g.take());
        if let Some(new_cfg) = pending_cfg {
            self.apply_config_change(new_cfg);
        }

        let pending_preview = self.pending_preview.lock().ok().and_then(|mut g| g.take());
        if let Some((skin, silent)) = pending_preview {
            self.open_preview_window(skin, silent, cx);
        }

        // 2. 处理系统托盘菜单动作
        let action = self.tray.as_ref().and_then(|t| t.poll_action());
        if let Some(action) = action {
            let cfg = self.current_config();
            match action {
                TrayAction::RestNow => {
                    let ev = self.engine.start_rest_now(&cfg);
                    self.handle_transition(ev, cx);
                }
                TrayAction::TogglePause => {
                    let ev = self.engine.toggle_pause(&cfg);
                    self.handle_transition(ev, cx);
                }
                TrayAction::OpenSettings => {
                    self.open_settings_window(cx);
                }
                TrayAction::ToggleAutoLaunch => {
                    if !self.engine.is_resting() {
                        let mut updated = cfg;
                        updated.auto_launch = !updated.auto_launch;
                        self.apply_config_change(updated);
                    }
                }
                TrayAction::Quit => {
                    if !self.engine.is_resting() {
                        cx.quit();
                        return;
                    }
                }
            }
        }

        // 3. 推进计时器状态机（约每 100ms 一次，空闲检测每 1 秒采样一次）
        let idle_secs = if self.tick_counter % 10 == 0 {
            platform::system_idle_seconds()
        } else {
            0
        };
        let cfg = self.current_config();
        let ev = self
            .engine
            .tick(Instant::now(), SystemTime::now(), idle_secs, &cfg);
        self.handle_transition(ev, cx);

        // 4. 刷新活动窗口视图与强制置顶守护
        match self.engine.phase() {
            Phase::PreBreak => {
                self.sync_pre_break_snapshot();
                if let Some(handle) = self.pre_break_window {
                    let _ = handle.update(cx, |_, _, cx| cx.notify());
                }
            }
            Phase::Resting => {
                self.sync_overlay_snapshot();

                // 监听休息期间外接显示器热插拔，及时补齐遮罩
                let current_displays = cx.displays().len();
                if current_displays != self.last_display_count && current_displays > 0 {
                    self.open_overlay_windows(cx);
                }

                let enforce_front = self.tick_counter % 5 == 0;
                for handle in &self.overlay_windows {
                    let _ = handle.update(cx, |_, window, cx| {
                        if enforce_front {
                            platform::keep_overlay_front(window);
                        }
                        cx.notify();
                    });
                }
            }
            Phase::Working | Phase::Paused => {}
        }

        // 5. 刷新托盘状态文案与锁定状态
        if let Some(tray) = self.tray.as_mut() {
            let status = self.engine.status_text();
            tray.update_state(
                &status,
                self.engine.is_paused(),
                self.engine.is_resting(),
                cfg.auto_launch,
            );
        }
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        platform::init_accessory_mode();
        // 清空默认应用菜单，避免休息期间通过 Cmd+Q 绕过强制遮罩
        cx.set_menus(vec![]);

        let runtime = Rc::new(RefCell::new(AppRuntime::new()));
        #[cfg(target_os = "windows")]
        runtime.borrow_mut().ensure_keep_alive_window(cx);

        let runtime_loop = runtime.clone();
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;

                let runtime_tick = runtime_loop.clone();
                let res = cx.update(|cx| {
                    runtime_tick.borrow_mut().step(cx);
                });
                if res.is_err() {
                    break;
                }
            }
        })
        .detach();
    });
}
