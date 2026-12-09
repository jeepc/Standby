use crate::config::OverlaySkin;
use crate::state::format_mm_ss;
use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    ParentElement, Render, Styled, Window, div, px, rgb, rgba,
};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct OverlaySnapshot {
    pub remaining_secs: u64,
    pub progress: f32,
    pub skin: OverlaySkin,
    pub pure_black_silent: bool,
    pub is_preview: bool,
}

impl Default for OverlaySnapshot {
    fn default() -> Self {
        Self {
            remaining_secs: 300,
            progress: 0.0,
            skin: OverlaySkin::PureBlack,
            pure_black_silent: false,
            is_preview: false,
        }
    }
}

pub struct OverlayView {
    snapshot: Arc<Mutex<OverlaySnapshot>>,
    last_mouse_move: Option<Instant>,
}

impl OverlayView {
    pub fn new(snapshot: Arc<Mutex<OverlaySnapshot>>) -> Self {
        Self {
            snapshot,
            last_mouse_move: None,
        }
    }

    fn handle_mouse_move(
        &mut self,
        _event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.last_mouse_move = Some(Instant::now());
        cx.notify();
    }

    fn handle_mouse_down(
        &mut self,
        _event: &MouseDownEvent,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        let is_preview = self
            .snapshot
            .lock()
            .map(|s| s.is_preview)
            .unwrap_or(false);
        if is_preview {
            window.remove_window();
        }
    }

    fn should_show_pure_black_hint(&self, pure_black_silent: bool) -> bool {
        if pure_black_silent {
            return false;
        }
        match self.last_mouse_move {
            Some(t) => t.elapsed() < Duration::from_secs(3),
            None => false,
        }
    }
}

impl Render for OverlayView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let data = self
            .snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();

        let time_str = format_mm_ss(data.remaining_secs);
        let pct = ((data.progress * 100.0).floor() as u32).min(99);

        let content = match data.skin {
            OverlaySkin::PureBlack => {
                let show_hint = self.should_show_pure_black_hint(data.pure_black_silent);
                let mut root = div()
                    .size_full()
                    .bg(rgb(0x000000))
                    .relative();
                if show_hint {
                    root = root.child(
                        div()
                            .absolute()
                            .bottom(px(28.0))
                            .right(px(34.0))
                            .text_size(px(14.0))
                            .font_weight(gpui::FontWeight::LIGHT)
                            .text_color(rgba(0xFFFFFF29))
                            .child(time_str),
                    );
                }
                root
            }
            OverlaySkin::FakeSystemUpdate => {
                if cfg!(target_os = "macos") {
                    render_macos_update_skin(data.progress, pct)
                } else {
                    render_windows_update_skin(pct)
                }
            }
            OverlaySkin::MinimalDark => {
                let bar_width = 240.0 * data.progress.clamp(0.0, 1.0);
                div()
                    .size_full()
                    .bg(rgb(0x0C0E12))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(20.0))
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(gpui::FontWeight::NORMAL)
                            .text_color(rgba(0xA6B0C0B0))
                            .child("起身活动一下，让双眼和肩颈休息片刻"),
                    )
                    .child(
                        div()
                            .text_size(px(76.0))
                            .line_height(px(82.0))
                            .font_weight(gpui::FontWeight::THIN)
                            .text_color(rgba(0xF3F5F8E8))
                            .child(time_str),
                    )
                    .child(
                        div()
                            .mt(px(8.0))
                            .w(px(240.0))
                            .h(px(3.0))
                            .rounded(px(2.0))
                            .bg(rgba(0xFFFFFF1A))
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(px(bar_width))
                                    .rounded(px(2.0))
                                    .bg(rgba(0xFFFFFF85)),
                            ),
                    )
            }
        };

        let mut wrapper = div()
            .size_full()
            .relative()
            .on_mouse_move(cx.listener(Self::handle_mouse_move))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::handle_mouse_down))
            .child(content);

        if data.is_preview {
            wrapper = wrapper.child(
                div()
                    .absolute()
                    .top(px(24.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px(px(16.0))
                            .py(px(8.0))
                            .rounded(px(999.0))
                            .bg(rgba(0x1E222AE6))
                            .border_1()
                            .border_color(rgba(0xFFFFFF29))
                            .text_size(px(13.0))
                            .text_color(rgba(0xF1F5F9EE))
                            .child("皮肤预览模式 · 点击屏幕任意位置关闭预览"),
                    ),
            );
        }

        wrapper
    }
}

/// 仿 macOS 暗色系统更新界面（极简圆环 + 细长白灰进度条，进度严格对应剩余休息时间）
fn render_macos_update_skin(progress: f32, pct: u32) -> gpui::Div {
    let track_w = 240.0;
    let fill_w = (track_w * progress.clamp(0.02, 1.0)).min(track_w);

    div()
        .size_full()
        .bg(rgb(0x000000))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(34.0))
        // 极简系统圆环徽标
        .child(
            div()
                .w(px(58.0))
                .h(px(58.0))
                .rounded(px(29.0))
                .border(px(3.5))
                .border_color(rgba(0xF5F5F7D8))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(16.0))
                        .h(px(16.0))
                        .rounded(px(8.0))
                        .bg(rgba(0xF5F5F7D8)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(14.0))
                .child(
                    div()
                        .w(px(track_w))
                        .h(px(5.0))
                        .rounded(px(3.0))
                        .bg(rgba(0xFFFFFF2E))
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(px(fill_w))
                                .rounded(px(3.0))
                                .bg(rgba(0xF5F5F7E8)),
                        ),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(gpui::FontWeight::NORMAL)
                        .text_color(rgba(0xD1D5DBA8))
                        .child(format!("正在安装软件更新 · {pct}%")),
                ),
        )
}

/// 仿 Windows Update 界面（经典更新蓝 + 进度百分比，无休息字样）
fn render_windows_update_skin(pct: u32) -> gpui::Div {
    let active_dot = (pct as usize) % 5;

    div()
        .size_full()
        .bg(rgb(0x0067B8))
        .relative()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(16.0))
        // 极简 5 点进度指示器
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .mb(px(8.0))
                .children((0..5).map(|i| {
                    let alpha = if i == active_dot {
                        0xFFFFFFFFu32
                    } else {
                        0xFFFFFF55u32
                    };
                    div()
                        .w(px(7.0))
                        .h(px(7.0))
                        .rounded(px(4.0))
                        .bg(rgba(alpha))
                })),
        )
        .child(
            div()
                .text_size(px(22.0))
                .font_weight(gpui::FontWeight::LIGHT)
                .text_color(rgb(0xFFFFFF))
                .child(format!("正在进行更新 {pct}%")),
        )
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(gpui::FontWeight::LIGHT)
                .text_color(rgba(0xFFFFFFD8))
                .child("请不要关闭计算机，这需要一些时间。"),
        )
        .child(
            div()
                .absolute()
                .bottom(px(36.0))
                .text_size(px(14.0))
                .font_weight(gpui::FontWeight::LIGHT)
                .text_color(rgba(0xFFFFFFB8))
                .child("你的电脑可能会重启几次"),
        )
}
