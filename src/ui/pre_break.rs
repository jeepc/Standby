use gpui::{
    Context, IntoElement, ParentElement, Render, Styled, Window, div, px, rgba,
};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct PreBreakSnapshot {
    pub remaining_secs: u64,
    pub progress: f32,
}

impl Default for PreBreakSnapshot {
    fn default() -> Self {
        Self {
            remaining_secs: 10,
            progress: 0.0,
        }
    }
}

pub struct PreBreakView {
    snapshot: Arc<Mutex<PreBreakSnapshot>>,
}

impl PreBreakView {
    pub fn new(snapshot: Arc<Mutex<PreBreakSnapshot>>) -> Self {
        Self { snapshot }
    }
}

impl Render for PreBreakView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let data = self
            .snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();

        let secs = data.remaining_secs.max(1);
        let bar_ratio = (1.0 - data.progress).clamp(0.0, 1.0);
        let bar_width = 72.0 * bar_ratio;

        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .w(px(108.0))
                    .h(px(108.0))
                    .rounded(px(24.0))
                    .bg(rgba(0x0E1014CC))
                    .border_1()
                    .border_color(rgba(0xFFFFFF1F))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(46.0))
                            .line_height(px(48.0))
                            .font_weight(gpui::FontWeight::LIGHT)
                            .text_color(rgba(0xF5F7FAEB))
                            .child(format!("{secs}")),
                    )
                    .child(
                        div()
                            .w(px(72.0))
                            .h(px(2.5))
                            .rounded(px(2.0))
                            .bg(rgba(0xFFFFFF1C))
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(px(bar_width))
                                    .rounded(px(2.0))
                                    .bg(rgba(0xFFFFFF8C)),
                            ),
                    ),
            )
    }
}
