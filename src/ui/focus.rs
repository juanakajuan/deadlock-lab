use super::*;

const TAB_LIMIT: usize = 512;

pub(super) fn control(element: Stateful<Div>) -> Stateful<Div> {
    element
        .cursor_pointer()
        .tab_index(0)
        .border_1()
        .border_color(rgba(0x00000000))
        .focus(|s| s.border_color(rgb(BRAND)))
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

impl Tracker {
    fn dialog_open(&self) -> bool {
        self.settings_open
            || self.account.is_some()
            || self.saved.dialog_open()
            || (self.view == View::Builds && self.builder.confirming())
    }

    pub(super) fn control_focused(&self, window: &Window, cx: &App) -> bool {
        !self.focus.is_focused(window)
            && !self.dialog_focus.is_focused(window)
            && (!self.dialog_open() || self.dialog_focus.contains_focused(window, cx))
    }

    pub(super) fn move_focus(&self, back: bool, window: &mut Window, cx: &App) {
        let scope = if self.dialog_open() {
            &self.dialog_focus
        } else {
            &self.focus
        };
        for _ in 0..TAB_LIMIT {
            if back {
                window.focus_prev();
            } else {
                window.focus_next();
            }
            if scope.contains_focused(window, cx) {
                return;
            }
        }
        window.focus(&self.focus);
    }

    pub(super) fn dialog(&self, width: f32) -> Div {
        column()
            .track_focus(&self.dialog_focus)
            .w(dp(width))
            .p(dp(24.))
            .gap(dp(18.))
            .rounded(dp(RADIUS_LG))
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(BORDER_STRONG))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }
}

pub(super) fn scrim() -> Div {
    row()
        .absolute()
        .inset_0()
        .justify_center()
        .bg(rgba(SCRIM))
        .occlude()
}
