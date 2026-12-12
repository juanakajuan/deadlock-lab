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

const TRACK_WIDTH: Pixels = px(8.);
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
        let track = Bounds::new(
            point(bounds.right() - TRACK_WIDTH, bounds.top()),
            size(TRACK_WIDTH, height),
        );
        let length = (height * (height / (height + limit))).max(MIN_THUMB.min(height * 0.5));
        let top = track.top() + (height - length) * (-offset / limit).clamp(0., 1.);
        let thumb = Bounds::new(point(track.left() + px(1.5), top), size(px(5.), length));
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

    fn pane_at(&self, position: Point<Pixels>) -> Option<Pane> {
        [Pane::History, Pane::Details]
            .into_iter()
            .find(|&pane| self.handle(pane).bounds().contains(&position))
    }

    fn glide(&mut self, pane: Pane) -> &mut Option<Glide> {
        match pane {
            Pane::History => &mut self.history_glide,
            Pane::Details => &mut self.details_glide,
        }
    }

    pub(super) fn scroll_overlay(&self, cx: &Context<Self>) -> Div {
        let handles = [self.handle(Pane::History), self.handle(Pane::Details)];
        div()
            .absolute()
            .size_full()
            .on_scroll_wheel(cx.listener(Self::wheel))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::start_drag))
            .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, _, cx| {
                if event.dragging() {
                    view.drag_to(event.position.y, cx);
                } else {
                    view.scrollbar_drag = None;
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::end_drag))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::end_drag))
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        for bar in handles.iter().filter_map(Scrollbar::for_handle) {
                            window.paint_quad(fill(bar.thumb, rgb(0x978971)).corner_radii(px(2.5)));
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
        let Some(bar) = Scrollbar::for_handle(&self.handle(pane)) else {
            return;
        };
        if bar.track.contains(&event.position) {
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
        let Some(bar) = Scrollbar::for_handle(&handle) else {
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
        self.scrollbar_drag = None;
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
        assert_eq!(bar.thumb.top(), px(175.));
        assert_eq!(bar.thumb.bottom(), px(225.));
        let grab = bar.grab(px(180.));
        assert_eq!(bar.offset(px(180.), grab), px(-300.));
        assert_eq!(bar.offset(px(205.), grab), px(-400.));
        assert_eq!(bar.offset(px(150.), bar.grab(px(150.))), px(-100.));
    }

    #[test]
    fn long_lists_keep_a_grabbable_thumb_and_reach_both_edges() {
        let pane = Bounds::new(point(px(0.), px(100.)), size(px(300.), px(200.)));
        let bar = Scrollbar::new(pane, px(20000.), px(-20000.)).unwrap();
        assert_eq!(bar.thumb.size.height, px(32.));
        assert_eq!(bar.thumb.bottom(), pane.bottom());
        let grab = bar.grab(px(280.));
        assert_eq!(bar.offset(px(0.), grab), px(0.));
        assert_eq!(bar.offset(px(400.), grab), px(-20000.));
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
