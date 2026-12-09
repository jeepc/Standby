use crate::config::{AppConfig, OverlaySkin, PreBreakCorner};
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px, rgb, rgba,
};
use std::sync::{Arc, Mutex};

pub type OnConfigChanged = Arc<dyn Fn(AppConfig) + Send + Sync>;
pub type OnPreviewSkin = Arc<dyn Fn(OverlaySkin, bool) + Send + Sync>;

pub struct SettingsView {
    config: Arc<Mutex<AppConfig>>,
    on_change: OnConfigChanged,
    on_preview: OnPreviewSkin,
}

impl SettingsView {
    pub fn new(
        config: Arc<Mutex<AppConfig>>,
        on_change: OnConfigChanged,
        on_preview: OnPreviewSkin,
    ) -> Self {
        Self {
            config,
            on_change,
            on_preview,
        }
    }

    fn update_config(&self, cx: &mut Context<Self>, mutate: impl FnOnce(&mut AppConfig)) {
        let updated = {
            let Ok(mut cfg) = self.config.lock() else {
                return;
            };
            mutate(&mut cfg);
            cfg.sanitize();
            cfg.clone()
        };
        (self.on_change)(updated);
        cx.notify();
    }

    fn render_stepper_row(
        &self,
        cx: &mut Context<Self>,
        id_prefix: &'static str,
        title: &'static str,
        value_text: String,
        on_dec: impl Fn(&mut AppConfig) + 'static,
        on_inc: impl Fn(&mut AppConfig) + 'static,
    ) -> impl IntoElement {
        let on_dec = Arc::new(on_dec);
        let on_inc = Arc::new(on_inc);

        div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .py(px(8.0))
            .child(
                div()
                    .text_size(px(14.0))
                    .text_color(rgb(0xE2E8F0))
                    .child(title),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_prefix}-dec")))
                            .w(px(28.0))
                            .h(px(28.0))
                            .rounded(px(8.0))
                            .bg(rgb(0x252932))
                            .hover(|s| s.bg(rgb(0x313744)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(16.0))
                            .text_color(rgb(0xF1F5F9))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                                let f = on_dec.clone();
                                this.update_config(cx, |cfg| f(cfg));
                            }))
                            .child("−"),
                    )
                    .child(
                        div()
                            .w(px(74.0))
                            .flex()
                            .justify_center()
                            .text_size(px(14.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(rgb(0xF8FAFC))
                            .child(value_text),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("{id_prefix}-inc")))
                            .w(px(28.0))
                            .h(px(28.0))
                            .rounded(px(8.0))
                            .bg(rgb(0x252932))
                            .hover(|s| s.bg(rgb(0x313744)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(16.0))
                            .text_color(rgb(0xF1F5F9))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                                let f = on_inc.clone();
                                this.update_config(cx, |cfg| f(cfg));
                            }))
                            .child("+"),
                    ),
            )
    }
    fn render_switch(checked: bool) -> impl IntoElement {
        div()
            .w(px(40.0))
            .h(px(22.0))
            .p(px(2.0))
            .rounded(px(999.0))
            .bg(if checked { rgb(0x2563EB) } else { rgb(0x2E3440) })
            .border_1()
            .border_color(if checked {
                rgba(0x60A5FA55)
            } else {
                rgba(0xFFFFFF14)
            })
            .flex()
            .items_center()
            .when(checked, |el| el.justify_end())
            .when(!checked, |el| el.justify_start())
            .child(
                div()
                    .w(px(16.0))
                    .h(px(16.0))
                    .rounded(px(999.0))
                    .bg(if checked { rgb(0xFFFFFF) } else { rgb(0xCBD5E1) }),
            )
    }

    fn render_rest_duration_row(
        &self,
        cx: &mut Context<Self>,
        rest_minutes: u32,
        rest_seconds: u32,
    ) -> impl IntoElement {
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .py(px(8.0))
            .child(
                div()
                    .text_size(px(14.0))
                    .text_color(rgb(0xE2E8F0))
                    .child("强制休息时长"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    // 分钟步进器
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .id("rest-min-dec")
                                    .w(px(24.0))
                                    .h(px(26.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(0x252932))
                                    .hover(|s| s.bg(rgb(0x313744)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(15.0))
                                    .text_color(rgb(0xF1F5F9))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.update_config(cx, |c| {
                                                c.rest_minutes = c.rest_minutes.saturating_sub(1);
                                            });
                                        }),
                                    )
                                    .child("−"),
                            )
                            .child(
                                div()
                                    .w(px(44.0))
                                    .flex()
                                    .justify_center()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgb(0xF8FAFC))
                                    .child(format!("{rest_minutes} 分")),
                            )
                            .child(
                                div()
                                    .id("rest-min-inc")
                                    .w(px(24.0))
                                    .h(px(26.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(0x252932))
                                    .hover(|s| s.bg(rgb(0x313744)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(15.0))
                                    .text_color(rgb(0xF1F5F9))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.update_config(cx, |c| {
                                                c.rest_minutes = (c.rest_minutes + 1).min(60);
                                            });
                                        }),
                                    )
                                    .child("+"),
                            ),
                    )
                    // 秒钟步进器
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .id("rest-sec-dec")
                                    .w(px(24.0))
                                    .h(px(26.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(0x252932))
                                    .hover(|s| s.bg(rgb(0x313744)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(15.0))
                                    .text_color(rgb(0xF1F5F9))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.update_config(cx, |c| {
                                                c.rest_seconds = c.rest_seconds.saturating_sub(5);
                                            });
                                        }),
                                    )
                                    .child("−"),
                            )
                            .child(
                                div()
                                    .w(px(46.0))
                                    .flex()
                                    .justify_center()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgb(0xF8FAFC))
                                    .child(format!("{rest_seconds:02} 秒")),
                            )
                            .child(
                                div()
                                    .id("rest-sec-inc")
                                    .w(px(24.0))
                                    .h(px(26.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(0x252932))
                                    .hover(|s| s.bg(rgb(0x313744)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(15.0))
                                    .text_color(rgb(0xF1F5F9))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.update_config(cx, |c| {
                                                c.rest_seconds = (c.rest_seconds + 5).min(55);
                                            });
                                        }),
                                    )
                                    .child("+"),
                            ),
                    ),
            )
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg = self
            .config
            .lock()
            .map(|c| c.clone())
            .unwrap_or_default();

        let preview_skin = cfg.skin;
        let preview_silent = cfg.pure_black_silent;

        div()
            .id("settings-scroll")
            .size_full()
            .bg(rgb(0x13151A))
            .overflow_y_scroll()
            .text_color(rgb(0xF1F5F9))
            .child(
                div()
                    .w_full()
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    // 顶部标题栏
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .child("Standby 设置"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(rgb(0x8B94A5))
                                            .child("修改即时生效，关闭窗口后继续在托盘静默运行"),
                                    ),
                            ),
                    )
                    // 时长设置卡片
                    .child(
                        div()
                            .rounded(px(12.0))
                            .bg(rgb(0x1B1E25))
                            .border_1()
                            .border_color(rgba(0xFFFFFF10))
                            .px(px(14.0))
                            .py(px(8.0))
                            .flex()
                            .flex_col()
                            .child(self.render_stepper_row(
                                cx,
                                "work",
                                "工作时长",
                                format!("{} 分钟", cfg.work_minutes),
                                |c| {
                                    c.work_minutes = if c.work_minutes <= 5 {
                                        1
                                    } else if c.work_minutes % 5 == 0 {
                                        c.work_minutes - 5
                                    } else {
                                        (c.work_minutes / 5) * 5
                                    };
                                },
                                |c| {
                                    c.work_minutes = if c.work_minutes < 5 {
                                        5
                                    } else {
                                        ((c.work_minutes / 5) + 1) * 5
                                    }
                                    .min(240);
                                },
                            ))
                            .child(div().h(px(1.0)).w_full().bg(rgba(0xFFFFFF0C)))
                            .child(self.render_stepper_row(
                                cx,
                                "prebreak",
                                "预倒计时预警",
                                format!("{} 秒", cfg.pre_break_seconds),
                                |c| c.pre_break_seconds = c.pre_break_seconds.saturating_sub(1).max(3),
                                |c| c.pre_break_seconds = (c.pre_break_seconds + 1).min(60),
                            ))
                            .child(div().h(px(1.0)).w_full().bg(rgba(0xFFFFFF0C)))
                            .child(self.render_rest_duration_row(
                                cx,
                                cfg.rest_minutes,
                                cfg.rest_seconds,
                            )),
                    )
            // 遮罩皮肤卡片
            .child(
                div()
                    .rounded(px(12.0))
                    .bg(rgb(0x1B1E25))
                    .border_1()
                    .border_color(rgba(0xFFFFFF10))
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgb(0xCBD5E1))
                                    .child("休息遮罩皮肤"),
                            )
                            .child(
                                div()
                                    .id("preview-skin-btn")
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(rgb(0x252A35))
                                    .hover(|s| s.bg(rgb(0x323948)))
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .text_color(rgb(0x93C5FD))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, _| {
                                            (this.on_preview)(preview_skin, preview_silent);
                                        }),
                                    )
                                    .child("预览当前皮肤"),
                            ),
                    )
                    .children(OverlaySkin::all().into_iter().enumerate().map(|(idx, skin)| {
                        let selected = cfg.skin == skin;
                        div()
                            .id(("skin", idx))
                            .w_full()
                            .px(px(12.0))
                            .py(px(9.0))
                            .rounded(px(8.0))
                            .cursor_pointer()
                            .bg(if selected {
                                rgba(0x3B82F626)
                            } else {
                                rgb(0x15181E)
                            })
                            .border_1()
                            .border_color(if selected {
                                rgba(0x3B82F6CC)
                            } else {
                                rgba(0xFFFFFF0D)
                            })
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.update_config(cx, |c| c.skin = skin);
                                }),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(if selected {
                                        rgb(0xFFFFFF)
                                    } else {
                                        rgb(0xCBD5E1)
                                    })
                                    .child(skin.label()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgb(0x8B94A5))
                                    .child(skin.description()),
                            )
                    }))
                    .when(cfg.skin == OverlaySkin::PureBlack, |el| {
                        let silent = cfg.pure_black_silent;
                        el.child(
                            div()
                                .id("pure-black-silent-toggle")
                                .mt(px(2.0))
                                .pt(px(8.0))
                                .border_t_1()
                                .border_color(rgba(0xFFFFFF0C))
                                .flex()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.update_config(cx, |c| {
                                            c.pure_black_silent = !c.pure_black_silent;
                                        });
                                    }),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(rgb(0xCBD5E1))
                                        .child("完全无字模式（移动鼠标也不提示剩余时间）"),
                                )
                                .child(Self::render_switch(silent)),
                        )
                    }),
            )
            // 10 秒预警角落 + 开机自启
            .child(
                div()
                    .rounded(px(12.0))
                    .bg(rgb(0x1B1E25))
                    .border_1()
                    .border_color(rgba(0xFFFFFF10))
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgb(0xCBD5E1))
                                    .child("预倒计时悬浮位置"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .children(PreBreakCorner::all().into_iter().enumerate().map(|(idx, corner)| {
                                        let active = cfg.pre_break_corner == corner;
                                        div()
                                            .id(("corner", idx))
                                            .flex_1()
                                            .py(px(6.0))
                                            .rounded(px(7.0))
                                            .cursor_pointer()
                                            .bg(if active {
                                                rgb(0x2563EB)
                                            } else {
                                                rgb(0x252932)
                                            })
                                            .flex()
                                            .justify_center()
                                            .text_size(px(12.0))
                                            .text_color(if active {
                                                rgb(0xFFFFFF)
                                            } else {
                                                rgb(0xCBD5E1)
                                            })
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.update_config(cx, |c| {
                                                        c.pre_break_corner = corner;
                                                    });
                                                }),
                                            )
                                            .child(corner.label())
                                    })),
                            ),
                    )
                    .child(div().h(px(1.0)).w_full().bg(rgba(0xFFFFFF0C)))
                    .child(
                        div()
                            .id("lock-after-rest-toggle")
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.update_config(cx, |c| {
                                        c.lock_screen_after_rest = !c.lock_screen_after_rest;
                                    });
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(rgb(0xE2E8F0))
                                            .child("息屏倒计时结束后自动锁屏"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(rgb(0x8B94A5))
                                            .child("休息倒计时归零解锁时自动锁定电脑"),
                                    ),
                            )
                            .child(Self::render_switch(cfg.lock_screen_after_rest)),
                    )
                    .child(div().h(px(1.0)).w_full().bg(rgba(0xFFFFFF0C)))
                    .child(
                        div()
                            .id("auto-launch-toggle")
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.update_config(cx, |c| {
                                        c.auto_launch = !c.auto_launch;
                                    });
                                }),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(rgb(0xE2E8F0))
                                    .child("开机自动启动"),
                            )
                            .child(Self::render_switch(cfg.auto_launch)),
                    ),
            ),
            )
    }
}
