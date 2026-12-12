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
        let mut initial = size(px(1320.), px(910.));
        if let Some(display) = cx.primary_display() {
            let screen = display.bounds().size;
            initial.width = initial.width.min(screen.width - px(20.)).max(px(970.));
            initial.height = initial.height.min(screen.height - px(68.)).max(px(610.));
        }
        let bounds = Bounds::centered(None, initial, cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(970.), px(610.))),
                app_id: Some("deadlock-lab".into()),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Deadlock Lab");
                cx.new(|cx| ui::Tracker::new(window, cx))
            },
        )
        .expect("open Deadlock Lab");
        cx.activate(true);
    });
}
