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

impl Tracker {
    pub(super) fn wheel(
        &mut self,
        event: &ScrollWheelEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let history = self.history_scroll.0.borrow();
        let (handle, motion) = if history.base_handle.bounds().contains(&event.position) {
            (&history.base_handle, &mut self.history_glide)
        } else if self.details_scroll.bounds().contains(&event.position) {
            (&self.details_scroll, &mut self.details_glide)
        } else {
            return;
        };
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
    use super::Glide;
    use gpui::px;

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
