mod api;
mod averages;
mod backoff;
mod builds;
mod collection;
mod feed;
mod ingest;
mod local;
mod log;
mod model;
mod performance;
mod shop;
mod ui;

use std::borrow::Cow;

use gpui::{
    App, AppContext, Application, AssetSource, Bounds, Pixels, SharedString, Size, WindowBounds,
    WindowOptions, px, size,
};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "assets/"]
struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(Self::get(path).map(|asset| asset.data))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Self::iter()
            .filter(|p| p.starts_with(path))
            .map(|p| p.into_owned().into())
            .collect())
    }
}

const MIN_SIZE: Size<Pixels> = Size {
    width: px(970.),
    height: px(610.),
};

const WINDOW_KEY: &str = "window-state";

#[derive(serde::Serialize, serde::Deserialize)]
struct WindowState {
    width: u32,
    height: u32,
    maximized: bool,
}

impl WindowState {
    fn capture(bounds: WindowBounds) -> Self {
        let size = bounds.get_bounds().size;
        Self {
            width: size.width.round().into(),
            height: size.height.round().into(),
            maximized: matches!(bounds, WindowBounds::Maximized(_)),
        }
    }

    fn initial(
        saved: Option<Self>,
        scale: ui::Scale,
        screen: Option<Size<Pixels>>,
    ) -> (Size<Pixels>, bool) {
        if let Some(state) = saved.filter(|s| s.width > 0 && s.height > 0) {
            let requested = size(Pixels::from(state.width), Pixels::from(state.height));
            let available = screen.unwrap_or(requested);
            return (requested.min(&available).max(&MIN_SIZE), state.maximized);
        }
        let default = size(px(1320.), px(910.)).map(|n| n * scale.factor());
        let available = screen
            .map(|s| s - size(px(20.), px(68.)))
            .unwrap_or(default);
        (default.min(&available).max(&MIN_SIZE), false)
    }
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--collect-match")) {
        if let Err(error) = collection::command(args.collect()) {
            eprintln!("{error:#}");
            std::process::exit(1);
        }
        return;
    }
    Application::new().with_assets(Assets).run(|cx: &mut App| {
        let fonts = [
            "reaver-bold.otf",
            "radiance-regular.otf",
            "radiance-semibold.otf",
            "radiance-bold.otf",
        ]
        .into_iter()
        .filter_map(|p| Assets::get(p).map(|a| a.data))
        .collect();
        cx.text_system()
            .add_fonts(fonts)
            .expect("load interface fonts");
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let local = local::Local::discover();
        let scale = ui::Scale::load(&local);
        let (initial, maximized) = WindowState::initial(
            local.load(WINDOW_KEY).ok().flatten(),
            scale,
            cx.primary_display().map(|display| display.bounds().size),
        );
        let bounds = Bounds::centered(None, initial, cx);
        let bounds = if maximized {
            WindowBounds::Maximized(bounds)
        } else {
            WindowBounds::Windowed(bounds)
        };
        cx.open_window(
            WindowOptions {
                window_bounds: Some(bounds),
                window_min_size: Some(MIN_SIZE),
                app_id: Some("deadlock-lab".into()),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Deadlock Lab");
                let settings = local.clone();
                window.on_window_should_close(cx, move |window, _| {
                    let state = WindowState::capture(window.window_bounds());
                    if let Err(error) = settings.save(WINDOW_KEY, &state) {
                        eprintln!("Could not save window size: {error}");
                    }
                    true
                });
                cx.new(|cx| ui::Tracker::new(local, scale, window, cx))
            },
        )
        .expect("open Deadlock Lab");
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_normal_size_with_or_without_maximization() {
        let bounds = Bounds {
            origin: Default::default(),
            size: size(px(1280.), px(880.)),
        };
        for (window, maximized) in [
            (WindowBounds::Windowed(bounds), false),
            (WindowBounds::Maximized(bounds), true),
        ] {
            let json = serde_json::to_vec(&WindowState::capture(window)).unwrap();
            let saved = serde_json::from_slice(&json).unwrap();
            assert_eq!(
                WindowState::initial(
                    Some(saved),
                    ui::Scale::ExtraLarge,
                    Some(size(px(1290.), px(900.)))
                ),
                (bounds.size, maximized)
            );
        }
    }

    #[test]
    fn invalid_size_uses_scaled_default_and_oversized_window_fits_screen() {
        let state = WindowState {
            width: 0,
            height: 900,
            maximized: true,
        };
        assert_eq!(
            WindowState::initial(Some(state), ui::Scale::ExtraLarge, None),
            (size(px(1980.), px(1365.)), false)
        );
        let state = WindowState {
            width: 2000,
            height: 1300,
            maximized: false,
        };
        let screen = size(px(1200.), px(800.));
        assert_eq!(
            WindowState::initial(Some(state), ui::Scale::Normal, Some(screen)),
            (screen, false)
        );
    }
}
