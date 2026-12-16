use super::*;
use std::sync::LazyLock;

const WHEEL_LINE: Pixels = px(24.);
const PIXEL_GLIDE_THRESHOLD: Pixels = px(12.);
const SPRING_OMEGA: f32 = 28.;
const SETTLE_DISTANCE: f32 = 0.25;
const SETTLE_VELOCITY: f32 = 4.;
const MAX_STEP_SECONDS: f32 = 0.05;

static TRACE_SCROLL: LazyLock<bool> = LazyLock::new(|| {
    std::env::var_os("DEADLOCK_SCROLL_TRACE")
        .is_some_and(|v| !v.is_empty() && v != "0" && v != "false")
});

struct Glide {
    position: Pixels,
    velocity: f32,
    target: Pixels,
    last_tick: Instant,
}

impl Glide {
    fn push(current: Pixels, delta: Pixels, limit: Pixels, previous: Option<Self>) -> Option<Self> {
        let same_direction = previous
            .as_ref()
            .is_some_and(|g| (g.target - current) * delta.signum() > px(0.));
        if let Some(prev) = previous.filter(|_| same_direction) {
            let target = (prev.target + delta).clamp(-limit, px(0.));
            return (current != target || prev.velocity.abs() > SETTLE_VELOCITY).then_some(Self {
                position: current,
                velocity: prev.velocity,
                target,
                last_tick: prev.last_tick,
            });
        }
        let target = (current + delta).clamp(-limit, px(0.));
        (current != target).then(|| Self {
            position: current,
            velocity: 0.,
            target,
            last_tick: Instant::now(),
        })
    }

    fn step(&mut self, dt: f32, limit: Pixels) -> (Pixels, bool) {
        let max_scroll = f32::from(limit).max(0.);
        let target = f32::from(self.target).clamp(-max_scroll, 0.);
        self.target = px(target);
        let dt = dt.clamp(0., MAX_STEP_SECONDS);
        let displacement = f32::from(self.position) - target;
        let decay = (-SPRING_OMEGA * dt).exp();
        let c2 = self.velocity + SPRING_OMEGA * displacement;
        let next_displacement = (displacement + c2 * dt) * decay;
        let next_velocity = (self.velocity - SPRING_OMEGA * c2 * dt) * decay;
        let raw = target + next_displacement;
        let clamped = raw.clamp(-max_scroll, 0.);
        let hit_edge = clamped != raw;
        let settled = hit_edge
            || (next_displacement.abs() <= SETTLE_DISTANCE
                && next_velocity.abs() <= SETTLE_VELOCITY);
        if settled {
            self.position = if hit_edge { px(clamped) } else { self.target };
            self.velocity = 0.;
            (self.position, false)
        } else {
            self.position = px(clamped);
            self.velocity = next_velocity;
            (self.position, true)
        }
    }

    fn advance(motion: &mut Option<Self>, handle: &ScrollHandle) -> bool {
        let Some(g) = motion else { return false };
        let now = Instant::now();
        let dt = now.duration_since(g.last_tick).as_secs_f32();
        g.last_tick = now;
        let (y, moving) = g.step(dt, handle.max_offset().height);
        handle.set_offset(point(handle.offset().x, y));
        if *TRACE_SCROLL {
            eprintln!(
                "scroll glide dt={:.2}ms y={:.2} target={:.2} vel={:.1} moving={moving}",
                dt * 1000.,
                f32::from(y),
                f32::from(g.target),
                g.velocity
            );
        }
        if !moving {
            *motion = None;
        }
        moving
    }
}

fn glide_delta(delta: ScrollDelta, active: bool) -> Option<Pixels> {
    match delta {
        ScrollDelta::Lines(_) => Some(delta.pixel_delta(WHEEL_LINE).y),
        ScrollDelta::Pixels(pixels) if active || pixels.y.abs() >= PIXEL_GLIDE_THRESHOLD => {
            Some(pixels.y)
        }
        ScrollDelta::Pixels(_) => None,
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
    Saved,
    Details,
    Shop,
    Plan,
}

impl Pane {
    const COUNT: usize = 5;

    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Default)]
struct Glides([Option<Glide>; Pane::COUNT]);

impl Glides {
    fn clear(&mut self, pane: Pane) {
        self.0[pane.index()] = None;
    }

    fn clear_all(&mut self) {
        self.0 = [None, None, None, None, None];
    }

    fn slot(&mut self, pane: Pane) -> &mut Option<Glide> {
        &mut self.0[pane.index()]
    }
}

struct ScrollbarDrag {
    pane: Pane,
    grab: Pixels,
}

#[derive(Clone)]
pub(super) struct ScrollTarget {
    pub(super) pane: Pane,
    pub(super) handle: ScrollHandle,
    pub(super) view: EntityId,
}

pub(super) struct ScrollOverlay {
    tracker: Entity<Tracker>,
    glides: Glides,
    scrollbar_drag: Option<ScrollbarDrag>,
    hovered_scrollbar: Option<Pane>,
}

impl ScrollOverlay {
    pub(super) fn new(tracker: Entity<Tracker>) -> Self {
        Self {
            tracker,
            glides: Glides::default(),
            scrollbar_drag: None,
            hovered_scrollbar: None,
        }
    }

    pub(super) fn clear(&mut self, pane: Pane) {
        self.glides.clear(pane);
    }

    pub(super) fn clear_all(&mut self) {
        self.glides.clear_all();
        self.scrollbar_drag = None;
        self.hovered_scrollbar = None;
    }

    pub(super) fn clear_drag(&mut self) {
        self.scrollbar_drag = None;
        self.hovered_scrollbar = None;
    }

    pub(super) fn advance(
        &mut self,
        targets: &[Option<ScrollTarget>; 2],
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let mut moving = [None; 2];
        let mut count = 0;
        for target in targets.iter().flatten() {
            if Glide::advance(self.glides.slot(target.pane), &target.handle) {
                moving[count] = Some(target.view);
                count += 1;
            }
        }
        if count > 0 {
            let overlay_id = cx.entity_id();
            window.on_next_frame(move |_, cx| {
                cx.notify(overlay_id);
                for view_id in moving.into_iter().flatten() {
                    cx.notify(view_id);
                }
            });
        }
    }

    fn active_targets(&self, cx: &Context<Self>) -> [Option<ScrollTarget>; 2] {
        self.tracker.read(cx).active_scroll_targets()
    }

    fn target_for(&self, pane: Pane, cx: &Context<Self>) -> Option<ScrollTarget> {
        self.active_targets(cx)
            .into_iter()
            .flatten()
            .find(|target| target.pane == pane)
    }

    fn target_at(&self, position: Point<Pixels>, cx: &Context<Self>) -> Option<ScrollTarget> {
        self.active_targets(cx)
            .into_iter()
            .flatten()
            .find(|target| target.handle.bounds().contains(&position))
    }

    fn hovered_pane_at(&self, position: Point<Pixels>, cx: &Context<Self>) -> Option<Pane> {
        self.active_targets(cx)
            .into_iter()
            .flatten()
            .find(|target| {
                Scrollbar::for_handle(&target.handle)
                    .is_some_and(|bar| bar.track.contains(&position))
            })
            .map(|target| target.pane)
    }

    fn start_drag(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.scrollbar_drag = None;
        let Some(target) = self.target_at(event.position, cx) else {
            return;
        };
        let Some(bar) = Scrollbar::for_handle(&target.handle) else {
            return;
        };
        if bar.track.contains(&event.position) {
            self.hovered_scrollbar = Some(target.pane);
            self.scrollbar_drag = Some(ScrollbarDrag {
                pane: target.pane,
                grab: bar.grab(event.position.y),
            });
            self.drag_to(event.position.y, cx);
        }
    }

    fn drag_to(&mut self, y: Pixels, cx: &mut Context<Self>) {
        let Some(ScrollbarDrag { pane, grab }) = self.scrollbar_drag else {
            return;
        };
        let Some(target) = self.target_for(pane, cx) else {
            self.scrollbar_drag = None;
            return;
        };
        let Some(bar) = Scrollbar::for_handle(&target.handle) else {
            self.scrollbar_drag = None;
            return;
        };
        self.glides.clear(pane);
        target
            .handle
            .set_offset(point(target.handle.offset().x, bar.offset(y, grab)));
        cx.stop_propagation();
        cx.notify();
        let app: &mut App = cx;
        app.notify(target.view);
    }

    fn end_drag(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.drag_to(event.position.y, cx);
        let was_dragging = self.scrollbar_drag.take().is_some();
        let hovered = self.hovered_pane_at(event.position, cx);
        let hover_changed = self.hovered_scrollbar != hovered;
        self.hovered_scrollbar = hovered;
        if was_dragging || hover_changed {
            cx.notify();
        }
    }

    fn wheel(&mut self, event: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.target_at(event.position, cx) else {
            return;
        };
        let motion = self.glides.slot(target.pane);
        let Some(delta) = glide_delta(event.delta, motion.is_some()) else {
            if *TRACE_SCROLL {
                eprintln!("scroll pass delta={:?}", event.delta);
            }
            *motion = None;
            return;
        };
        if delta == px(0.) {
            return;
        }
        cx.stop_propagation();
        let current = target.handle.offset().y;
        let limit = target.handle.max_offset().height;
        *motion = Glide::push(current, delta, limit, motion.take());
        if *TRACE_SCROLL {
            eprintln!(
                "scroll wheel delta={:?} px={:.2} cur={:.2} limit={:.2} active={}",
                event.delta,
                f32::from(delta),
                f32::from(current),
                f32::from(limit),
                motion.is_some()
            );
        }
        if motion.is_some() {
            cx.notify();
            let app: &mut App = cx;
            app.notify(target.view);
        }
    }
}

impl Render for ScrollOverlay {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let targets = self.active_targets(cx);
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
                    let hovered = view.hovered_pane_at(event.position, cx);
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
                        for target in targets.iter().flatten() {
                            let Some(bar) = Scrollbar::for_handle(&target.handle) else {
                                continue;
                            };
                            let active = dragged_pane == Some(target.pane)
                                || hovered_pane == Some(target.pane);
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
}

impl Tracker {
    pub(super) fn active_panes(&self) -> [Option<Pane>; 2] {
        match (self.view, self.feed.is_some()) {
            (View::History, true) => [
                self.history_has_list().then_some(Pane::History),
                Some(Pane::Details),
            ],
            (View::Saved, true) if self.saved.has_list() => {
                [Some(Pane::Saved), Some(Pane::Details)]
            }
            (View::Builds, _) => [Some(Pane::Shop), Some(Pane::Plan)],
            _ => [None, None],
        }
    }

    pub(super) fn active_scroll_targets(&self) -> [Option<ScrollTarget>; 2] {
        self.active_panes().map(|pane| {
            pane.map(|pane| ScrollTarget {
                pane,
                handle: self.scroll_handle(pane),
                view: self.pane_entity_id(pane),
            })
        })
    }

    fn menu_open(&self) -> bool {
        (self.view == View::History && self.filters.focus == search::Focus::Heroes)
            || (self.view == View::Builds && self.builder.menu_open())
    }

    pub(super) fn show_scroll_overlay(&self) -> bool {
        self.account.is_none()
            && !self.settings_open
            && !self.saved.dialog_open()
            && !self.menu_open()
            && self.active_panes().iter().any(Option::is_some)
    }

    fn scroll_handle(&self, pane: Pane) -> ScrollHandle {
        match pane {
            Pane::History => self.history_scroll.0.borrow().base_handle.clone(),
            Pane::Saved => self.saved.scroll_handle(),
            Pane::Details => self.details_scroll.clone(),
            Pane::Shop => self.builder.shop_scroll_handle(),
            Pane::Plan => self.builder.plan_scroll.clone(),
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

    pub(super) fn clear_glide(&self, pane: Pane, cx: &mut Context<Self>) {
        self.panes
            .overlay
            .update(cx, |overlay, _| overlay.clear(pane));
    }

    pub(super) fn clear_scroll_state(&self, cx: &mut Context<Self>) {
        self.panes
            .overlay
            .update(cx, |overlay, _| overlay.clear_all());
    }

    pub(super) fn clear_scrollbar_drag(&self, cx: &mut Context<Self>) {
        self.panes
            .overlay
            .update(cx, |overlay, _| overlay.clear_drag());
    }
}

#[cfg(test)]
mod tests {
    use super::{Glide, Scrollbar, glide_delta};
    use gpui::{Bounds, ScrollDelta, point, px, size};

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
    fn wheel_bursts_preserve_velocity_and_reversals_reset_at_visible_position() {
        let mut first = Glide::push(px(0.), px(-72.), px(500.), None).unwrap();
        let (mid, moving) = first.step(0.032, px(500.));
        assert!(moving);
        let vel_before = first.velocity;
        assert!(vel_before < 0.);

        let second = Glide::push(mid, px(-72.), px(500.), Some(first)).unwrap();
        assert_eq!(second.target, px(-144.));
        assert_eq!(second.velocity, vel_before);

        let reversed = Glide::push(px(-80.), px(72.), px(500.), Some(second)).unwrap();
        assert_eq!(reversed.target, px(-8.));
        assert_eq!(reversed.velocity, 0.);
    }

    #[test]
    fn wheel_stops_at_either_edge() {
        assert!(Glide::push(px(0.), px(72.), px(500.), None).is_none());
        let last = Glide::push(px(-490.), px(-72.), px(500.), None).unwrap();
        assert_eq!(last.target, px(-500.));
        assert!(Glide::push(px(-500.), px(-72.), px(500.), None).is_none());
    }

    #[test]
    fn critically_damped_spring_reaches_target_monotonically_without_overshoot() {
        for dt in [1. / 60., 1. / 144., 1. / 240.] {
            let mut glide = Glide::push(px(-100.), px(-72.), px(500.), None).unwrap();
            let mut prev = px(-100.);
            let mut frames = 0;
            loop {
                let (next, moving) = glide.step(dt, px(500.));
                assert!(next <= prev && next >= px(-172.));
                prev = next;
                frames += 1;
                if !moving {
                    break;
                }
                assert!(frames < 200);
            }
            assert_eq!(prev, px(-172.));
            assert!(frames >= 8);
        }
    }

    #[test]
    fn pixel_wheel_deltas_glide_while_small_trackpad_steps_stay_direct() {
        assert_eq!(
            glide_delta(ScrollDelta::Lines(point(0., -3.)), false),
            Some(px(-72.))
        );
        assert_eq!(
            glide_delta(ScrollDelta::Pixels(point(px(0.), px(-45.))), false),
            Some(px(-45.))
        );
        assert_eq!(
            glide_delta(ScrollDelta::Pixels(point(px(0.), px(-6.))), false),
            None
        );
        assert_eq!(
            glide_delta(ScrollDelta::Pixels(point(px(0.), px(-6.))), true),
            Some(px(-6.))
        );
    }
}
