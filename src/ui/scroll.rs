use super::*;

const WHEEL_LINE: Pixels = px(24.);
const GLIDE_DURATION: Duration = Duration::from_millis(90);

pub(super) struct Glide {
    start: Pixels,
    target: Pixels,
    since: Instant,
}

impl Glide {
    fn new(current: Pixels, delta: Pixels, limit: Pixels, previous: Option<Self>) -> Option<Self> {
        let base = previous
            .filter(|g| (g.target - current) * delta.signum() > px(0.))
            .map_or(current, |g| g.target);
        let target = (base + delta).clamp(-limit, px(0.));
        (current != target).then(|| Self {
            start: current + (target - current) * 0.25,
            target,
            since: Instant::now(),
        })
    }

    pub(super) fn advance(motion: &mut Option<Self>, handle: &ScrollHandle, window: &Window) {
        let Some(g) = motion else { return };
        let t = (g.since.elapsed().as_secs_f32() / GLIDE_DURATION.as_secs_f32()).min(1.);
        let y = g.target + (g.start - g.target) * (1. - t).powi(3);
        handle.set_offset(point(handle.offset().x, y));
        if t < 1. {
            window.request_animation_frame();
        } else {
            *motion = None;
        }
    }
}

const TRACK_WIDTH: Pixels = px(10.);
const THUMB_WIDTH: Pixels = px(5.);
const VERTICAL_INSET: Pixels = px(6.);
const MIN_THUMB: Pixels = px(32.);

struct Scrollbar {
    track: Bounds<Pixels>,
    thumb: Bounds<Pixels>,
    limit: Pixels,
}

impl Scrollbar {
    fn for_handle(handle: &ScrollHandle) -> Option<Self> {
        Self::new(
            handle.bounds(),
            handle.max_offset().height,
            handle.offset().y,
        )
    }

    fn new(bounds: Bounds<Pixels>, limit: Pixels, offset: Pixels) -> Option<Self> {
        let height = bounds.size.height;
        if limit <= px(0.) || height <= px(0.) || bounds.size.width < TRACK_WIDTH {
            return None;
        }
        let inset = if height > VERTICAL_INSET * 2. + MIN_THUMB {
            VERTICAL_INSET
        } else {
            px(0.)
        };
        let track_height = height - inset * 2.;
        let track = Bounds::new(
            point(bounds.right() - TRACK_WIDTH, bounds.top() + inset),
            size(TRACK_WIDTH, track_height),
        );
        let length =
            (track_height * (height / (height + limit))).max(MIN_THUMB.min(track_height * 0.5));
        let top = track.top() + (track_height - length) * (-offset / limit).clamp(0., 1.);
        let thumb = Bounds::new(
            point(track.left() + (TRACK_WIDTH - THUMB_WIDTH) * 0.5, top),
            size(THUMB_WIDTH, length),
        );
        Some(Self {
            track,
            thumb,
            limit,
        })
    }

    fn grab(&self, y: Pixels) -> Pixels {
        if (self.thumb.top()..=self.thumb.bottom()).contains(&y) {
            y - self.thumb.top()
        } else {
            self.thumb.size.height * 0.5
        }
    }

    fn offset(&self, y: Pixels, grab: Pixels) -> Pixels {
        let travel = self.track.size.height - self.thumb.size.height;
        if travel <= px(0.) {
            return px(0.);
        }
        -self.limit * ((y - self.track.top() - grab) / travel).clamp(0., 1.)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Pane {
    History,
    Details,
}

pub(super) struct ScrollbarDrag {
    pane: Pane,
    grab: Pixels,
}

impl Tracker {
    fn handle(&self, pane: Pane) -> ScrollHandle {
        match pane {
            Pane::History => self.history_scroll.0.borrow().base_handle.clone(),
            Pane::Details => self.details_scroll.clone(),
        }
    }

    fn history_has_list(&self) -> bool {
        self.feed.as_ref().is_some_and(|feed| {
            self.filters
                .visible_indices(&feed.book.games)
                .next()
                .is_some()
        })
    }

    fn scrollbar_for(&self, pane: Pane) -> Option<Scrollbar> {
        if pane == Pane::History && !self.history_has_list() {
            return None;
        }
        Scrollbar::for_handle(&self.handle(pane))
    }

    fn pane_at(&self, position: Point<Pixels>) -> Option<Pane> {
        [Pane::History, Pane::Details].into_iter().find(|&pane| {
            (pane != Pane::History || self.history_has_list())
                && self.handle(pane).bounds().contains(&position)
        })
    }

    fn hovered_pane_at(&self, position: Point<Pixels>) -> Option<Pane> {
        [Pane::History, Pane::Details].into_iter().find(|&pane| {
            self.scrollbar_for(pane)
                .is_some_and(|bar| bar.track.contains(&position))
        })
    }

    fn glide(&mut self, pane: Pane) -> &mut Option<Glide> {
        match pane {
            Pane::History => &mut self.history_glide,
            Pane::Details => &mut self.details_glide,
        }
    }

    pub(super) fn scroll_overlay(&self, cx: &Context<Self>) -> Div {
        let panes = [
            (
                Pane::History,
                self.history_has_list().then(|| self.handle(Pane::History)),
            ),
            (Pane::Details, Some(self.handle(Pane::Details))),
        ];
        let dragged_pane = self.scrollbar_drag.as_ref().map(|d| d.pane);
        let hovered_pane = self.hovered_scrollbar;
        div()
            .absolute()
            .size_full()
            .on_scroll_wheel(cx.listener(Self::wheel))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::start_drag))
            .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, _, cx| {
                if event.dragging() {
                    view.drag_to(event.position.y, cx);
                } else {
                    if view.scrollbar_drag.take().is_some() {
                        cx.notify();
                    }
                    let hovered = view.hovered_pane_at(event.position);
                    if view.hovered_scrollbar != hovered {
                        view.hovered_scrollbar = hovered;
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::end_drag))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::end_drag))
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        for (pane, handle) in &panes {
                            let Some(handle) = handle else { continue };
                            let Some(bar) = Scrollbar::for_handle(handle) else {
                                continue;
                            };
                            let active = dragged_pane == Some(*pane) || hovered_pane == Some(*pane);
                            if active {
                                window.paint_quad(
                                    fill(bar.track, rgba(0xffffff0d)).corner_radii(px(3.)),
                                );
                                window.paint_quad(
                                    fill(bar.thumb, rgb(GOLD_BORDER)).corner_radii(px(2.5)),
                                );
                            } else {
                                window.paint_quad(
                                    fill(bar.thumb, rgba(0x97897178)).corner_radii(px(2.5)),
                                );
                            }
                        }
                    },
                )
                .size_full(),
            )
    }

    fn start_drag(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.scrollbar_drag = None;
        let Some(pane) = self.pane_at(event.position) else {
            return;
        };
        let Some(bar) = self.scrollbar_for(pane) else {
            return;
        };
        if bar.track.contains(&event.position) {
            self.hovered_scrollbar = Some(pane);
            self.scrollbar_drag = Some(ScrollbarDrag {
                pane,
                grab: bar.grab(event.position.y),
            });
            self.drag_to(event.position.y, cx);
        }
    }

    fn drag_to(&mut self, y: Pixels, cx: &mut Context<Self>) {
        let Some(ScrollbarDrag { pane, grab }) = self.scrollbar_drag else {
            return;
        };
        let handle = self.handle(pane);
        let Some(bar) = self.scrollbar_for(pane) else {
            self.scrollbar_drag = None;
            return;
        };
        *self.glide(pane) = None;
        handle.set_offset(point(handle.offset().x, bar.offset(y, grab)));
        cx.stop_propagation();
        cx.notify();
    }

    fn end_drag(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.drag_to(event.position.y, cx);
        let was_dragging = self.scrollbar_drag.take().is_some();
        let hovered = self.hovered_pane_at(event.position);
        let hover_changed = self.hovered_scrollbar != hovered;
        self.hovered_scrollbar = hovered;
        if was_dragging || hover_changed {
            cx.notify();
        }
    }

    fn wheel(&mut self, event: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = self.pane_at(event.position) else {
            return;
        };
        let handle = self.handle(pane);
        let motion = self.glide(pane);
        let ScrollDelta::Lines(_) = event.delta else {
            *motion = None;
            return;
        };
        let delta = event.delta.pixel_delta(WHEEL_LINE).y;
        if delta == px(0.) {
            return;
        }
        cx.stop_propagation();
        *motion = Glide::new(
            handle.offset().y,
            delta,
            handle.max_offset().height,
            motion.take(),
        );
        if motion.is_some() {
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Glide, Scrollbar};
    use gpui::{Bounds, point, px, size};

    #[test]
    fn scrollbar_requires_overflow_and_a_visible_pane() {
        let pane = Bounds::new(point(px(50.), px(100.)), size(px(300.), px(200.)));
        assert!(Scrollbar::new(pane, px(0.), px(0.)).is_none());
        assert!(Scrollbar::new(Bounds::default(), px(100.), px(0.)).is_none());
    }

    #[test]
    fn thumb_follows_scroll_and_keeps_the_grab_point() {
        let pane = Bounds::new(point(px(50.), px(100.)), size(px(300.), px(200.)));
        let bar = Scrollbar::new(pane, px(600.), px(-300.)).unwrap();
        assert_eq!(bar.track.right(), px(350.));
        assert_eq!(bar.track.top(), px(106.));
        assert_eq!(bar.track.bottom(), px(294.));
        assert_eq!(bar.thumb.left(), px(342.5));
        assert_eq!(bar.thumb.size.width, px(5.));
        assert_eq!(bar.thumb.top(), px(176.5));
        assert_eq!(bar.thumb.bottom(), px(223.5));
        let grab = bar.grab(px(180.));
        assert_eq!(bar.offset(px(180.), grab), px(-300.));
        assert_eq!(bar.offset(px(203.5), grab), px(-400.));
        assert_eq!(bar.offset(px(153.), bar.grab(px(153.))), px(-100.));
    }

    #[test]
    fn long_lists_keep_a_grabbable_thumb_and_reach_both_edges() {
        let pane = Bounds::new(point(px(0.), px(100.)), size(px(300.), px(200.)));
        let bar = Scrollbar::new(pane, px(20000.), px(-20000.)).unwrap();
        assert_eq!(bar.thumb.size.height, px(32.));
        assert_eq!(bar.thumb.bottom(), px(294.));
        let grab = bar.grab(px(280.));
        assert_eq!(bar.offset(px(0.), grab), px(0.));
        assert_eq!(bar.offset(px(400.), grab), px(-20000.));
    }

    #[test]
    fn short_pane_skips_vertical_inset_and_zero_travel_never_produces_nan() {
        let short = Bounds::new(point(px(0.), px(10.)), size(px(300.), px(40.)));
        let short_bar = Scrollbar::new(short, px(200.), px(-200.)).unwrap();
        assert_eq!(short_bar.track.top(), short.top());
        assert_eq!(short_bar.track.bottom(), short.bottom());

        let tiny_overflow = Bounds::new(point(px(0.), px(100.)), size(px(300.), px(200.)));
        let bar = Scrollbar::new(tiny_overflow, px(1e-7), px(0.)).unwrap();
        let offset = bar.offset(bar.track.top(), px(0.));
        assert!(!f32::from(offset).is_nan());
        assert_eq!(offset, px(0.));
    }

    #[test]
    fn wheel_bursts_accumulate_but_reversals_start_at_the_visible_position() {
        let first = Glide::new(px(0.), px(-72.), px(500.), None);
        let second = Glide::new(px(-20.), px(-72.), px(500.), first).unwrap();
        assert_eq!(second.target, px(-144.));
        let reversed = Glide::new(px(-80.), px(72.), px(500.), Some(second)).unwrap();
        assert_eq!(reversed.target, px(-8.));
    }

    #[test]
    fn wheel_stops_at_either_edge() {
        assert!(Glide::new(px(0.), px(72.), px(500.), None).is_none());
        let last = Glide::new(px(-490.), px(-72.), px(500.), None).unwrap();
        assert_eq!(last.target, px(-500.));
        assert!(Glide::new(px(-500.), px(-72.), px(500.), None).is_none());
    }
}
