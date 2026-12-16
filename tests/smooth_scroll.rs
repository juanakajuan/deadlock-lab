use std::{fs, path::Path};

const SMOOTH_PANE_FILES: &[&str] = &[
    "src/ui/history.rs",
    "src/ui/saved.rs",
    "src/ui/scoreboard.rs",
    "src/ui/builder/store.rs",
    "src/ui/builder/plan.rs",
];

const REVIEWED_POPUP_FILES: &[&str] = &["src/ui/search.rs", "src/ui/builder.rs"];

fn scan_scroll_containers(dir: &Path, violations: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            scan_scroll_containers(&path, violations);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let source = fs::read_to_string(&path).unwrap();
            for line in unregistered_scroll_lines(&path, &source) {
                violations.push(format!("{}:{line}", path.display()));
            }
        }
    }
}

fn unregistered_scroll_lines(path: &Path, source: &str) -> Vec<usize> {
    let display = path.to_string_lossy();
    let allowed = SMOOTH_PANE_FILES.contains(&display.as_ref())
        || REVIEWED_POPUP_FILES.contains(&display.as_ref());
    if allowed {
        return Vec::new();
    }
    let mut lines = Vec::new();
    for (idx, line) in source.lines().enumerate() {
        if line.contains(".overflow_y_scroll()") || line.contains(".track_scroll(") {
            lines.push(idx + 1);
        }
    }
    lines
}

fn check_scroll_isolation(scroll_source: &str) -> Vec<&'static str> {
    let mut errors = Vec::new();
    if scroll_source.contains("self.tracker.update(") {
        errors.push(
            "ScrollOverlay must not call self.tracker.update(...); scroll ticks must notify only the scrolling pane and ScrollOverlay so sibling cached panes stay reused",
        );
    }
    if !scroll_source.contains("ScrollDelta::Pixels")
        || !scroll_source.contains("ScrollDelta::Lines")
    {
        errors.push(
            "src/ui/scroll.rs must handle both ScrollDelta::Lines and ScrollDelta::Pixels so Wayland wheel events glide smoothly",
        );
    }
    if !scroll_source.contains("window.on_next_frame(") {
        errors.push(
            "ScrollOverlay::advance must schedule window.on_next_frame(...) notifying only the active pane and overlay, never Tracker",
        );
    }
    errors
}

fn check_pane_caching(mod_source: &str) -> Vec<&'static str> {
    let mut errors = Vec::new();
    for required in [
        "fn toolbar_cached(",
        "fn history_cached(",
        "fn saved_cached(",
        "fn details_cached(",
        "fn shop_cached(",
        "fn plan_cached(",
        ".cached(",
        "overlay.advance(",
        "self.show_scroll_overlay()",
    ] {
        if !mod_source.contains(required) {
            errors.push(required);
        }
    }
    errors
}

fn check_shop_virtualization(store_source: &str) -> bool {
    store_source.contains("uniform_list(") && store_source.contains(".track_scroll(b.shop_scroll")
}

#[test]
fn every_scrollable_container_is_registered_for_smooth_scrolling() {
    let mut violations = Vec::new();
    scan_scroll_containers(Path::new("src/ui"), &mut violations);
    violations.sort();
    assert!(
        violations.is_empty(),
        "Unregistered scrollable containers found. Wire each new scrollable pane into scroll::Pane, PaneViews (AnyView::cached), and tests/smooth_scroll.rs:\n{}",
        violations.join("\n")
    );
}

#[test]
fn smooth_scrolling_keeps_cached_panes_wayland_deltas_and_shop_virtualization() {
    let mod_source = fs::read_to_string("src/ui/mod.rs").unwrap();
    let missing_cache = check_pane_caching(&mod_source);
    assert!(
        missing_cache.is_empty(),
        "src/ui/mod.rs is missing required cached-pane smooth scrolling hooks: {:?}",
        missing_cache
    );

    let scroll_source = fs::read_to_string("src/ui/scroll.rs").unwrap();
    let scroll_errors = check_scroll_isolation(&scroll_source);
    assert!(
        scroll_errors.is_empty(),
        "src/ui/scroll.rs broke smooth-scroll isolation or Wayland handling:\n{}",
        scroll_errors.join("\n")
    );

    let store_source = fs::read_to_string("src/ui/builder/store.rs").unwrap();
    assert!(
        check_shop_virtualization(&store_source),
        "src/ui/builder/store.rs must keep uniform_list virtualization on b.shop_scroll so Builds scrolling stays fast at 240 Hz"
    );
}

#[test]
fn guards_catch_unregistered_scroll_containers_and_isolation_regressions() {
    assert_eq!(
        unregistered_scroll_lines(
            Path::new("src/ui/new_panel.rs"),
            "column()\n    .overflow_y_scroll()\n    .track_scroll(&self.scroll)\n",
        ),
        vec![2, 3]
    );
    assert!(
        unregistered_scroll_lines(
            Path::new("src/ui/history.rs"),
            "uniform_list().track_scroll(self.history_scroll.clone())",
        )
        .is_empty()
    );

    assert!(!check_scroll_isolation("self.tracker.update(cx, |_, cx| cx.notify());").is_empty());
    assert!(
        !check_scroll_isolation("let ScrollDelta::Lines(_) = event.delta else { return; };")
            .is_empty()
    );
    assert!(!check_shop_virtualization("column().overflow_y_scroll()"));
}
