mod api;
mod feed;
mod ingest;
mod local;
mod log;
mod model;
mod ui;

use std::borrow::Cow;

use gpui::{
    App, AppContext, Application, AssetSource, Bounds, SharedString, WindowBounds, WindowOptions,
    px, size,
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

const MIN_SIZE: gpui::Size<gpui::Pixels> = gpui::Size {
    width: px(970.),
    height: px(610.),
};

fn main() {
    Application::new().with_assets(Assets).run(|cx: &mut App| {
        let fonts = [
            "reaver-bold.otf",
            "radiance-regular.otf",
            "radiance-semibold.otf",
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
        let mut initial = size(px(1320.), px(910.)).map(|n| n * scale.factor());
        if let Some(display) = cx.primary_display() {
            let screen = display.bounds().size;
            initial.width = initial
                .width
                .min(screen.width - px(20.))
                .max(MIN_SIZE.width);
            initial.height = initial
                .height
                .min(screen.height - px(68.))
                .max(MIN_SIZE.height);
        }
        let bounds = Bounds::centered(None, initial, cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(MIN_SIZE),
                app_id: Some("deadlock-lab".into()),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Deadlock Lab");
                cx.new(|cx| ui::Tracker::new(local, scale, window, cx))
            },
        )
        .expect("open Deadlock Lab");
        cx.activate(true);
    });
}
