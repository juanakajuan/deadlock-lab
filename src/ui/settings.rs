use super::*;
use serde::{Deserialize, Serialize};

const KEY: &str = "app-scale";
const BASE_REM: f32 = 16.;

pub(super) fn dp(value: f32) -> Rems {
    rems(value / BASE_REM)
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Scale {
    #[default]
    #[serde(rename = "100%")]
    Normal = 100,
    #[serde(rename = "110%")]
    Medium = 110,
    #[serde(rename = "125%")]
    Large = 125,
    #[serde(rename = "150%")]
    ExtraLarge = 150,
}

impl Scale {
    const OPTIONS: [Self; 4] = [Self::Normal, Self::Medium, Self::Large, Self::ExtraLarge];

    pub(crate) fn load(local: &Local) -> Self {
        local.load(KEY).ok().flatten().unwrap_or_default()
    }

    pub(crate) fn factor(self) -> f32 {
        self as u8 as f32 / 100.
    }

    fn fit(self, viewport: Size<Pixels>) -> f32 {
        self.factor()
            .min(viewport.width / crate::MIN_SIZE.width)
            .min(viewport.height / crate::MIN_SIZE.height)
            .max(1.)
    }

    pub(super) fn viewport(self, window: &Window) -> Size<Pixels> {
        let viewport = window.viewport_size();
        let factor = self.fit(viewport);
        size(viewport.width / factor, viewport.height / factor)
    }

    pub(super) fn apply(self, window: &mut Window) -> Size<Pixels> {
        let viewport = window.viewport_size();
        let factor = self.fit(viewport);
        window.set_rem_size(px(BASE_REM * factor));
        size(viewport.width / factor, viewport.height / factor)
    }
}

impl Tracker {
    pub(super) fn settings_button(&self, cx: &Context<Self>) -> impl IntoElement {
        button("settings", ButtonKind::Secondary)
            .h(dp(32.))
            .flex_none()
            .child(text("Settings", 14., TEXT))
            .on_click(cx.listener(|v, _, _, cx| {
                v.clear_scrollbar_drag(cx);
                v.settings_open = true;
                cx.notify();
            }))
    }

    pub(super) fn settings_dialog(&self, window: &Window, cx: &Context<Self>) -> Div {
        let factor = self.scale.fit(window.viewport_size());
        let options = Scale::OPTIONS.map(|scale| {
            history::segment(format!("{}%", scale as u8), self.scale == scale)
                .flex_1()
                .h(dp(34.))
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.scale = scale;
                    v.scale_save_error = v.local.save(KEY, &scale).is_err();
                    cx.notify();
                }))
        });
        row()
            .absolute()
            .inset_0()
            .justify_center()
            .bg(rgba(SCRIM))
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|v, _, _, cx| {
                    v.settings_open = false;
                    cx.notify();
                }),
            )
            .child(
                column()
                    .w(dp(440.))
                    .p(dp(24.))
                    .gap(dp(18.))
                    .rounded(dp(RADIUS_LG))
                    .bg(rgb(PANEL))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .shadow_lg()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(heading("Settings", 24.))
                    .child(
                        column()
                            .gap(dp(8.))
                            .child(text("App scale", 16., TEXT))
                            .child(history::segments().children(options))
                            .child(if factor < self.scale.factor() {
                                text(
                                    format!(
                                        "Using {:.0}% to fit. Enlarge the window for {}%.",
                                        factor * 100.,
                                        self.scale as u8
                                    ),
                                    14.,
                                    AMBER,
                                )
                            } else {
                                text(
                                    "Scales text, controls and images. Default: 100%.",
                                    14.,
                                    MUTED,
                                )
                            })
                            .when(self.scale_save_error, |c| {
                                c.child(text("Could not save scale for next launch.", 14., LOSS))
                            }),
                    )
                    .child(
                        row().justify_end().child(
                            button("done", ButtonKind::Primary)
                                .child(text("Done", 14., GOLD))
                                .on_click(cx.listener(|v, _, _, cx| {
                                    v.settings_open = false;
                                    cx.notify();
                                })),
                        ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Scale, px, size};

    #[test]
    fn scale_fits_small_windows_and_restores_on_larger_displays() {
        assert_eq!(Scale::default().factor(), 1.);
        let scale = Scale::ExtraLarge;
        assert_eq!(scale.fit(crate::MIN_SIZE), 1.);
        assert_eq!(scale.fit(size(px(1920.), px(1080.))), 1.5);
        assert_eq!(scale.fit(size(px(3840.), px(2160.))), 1.5);
    }
}
