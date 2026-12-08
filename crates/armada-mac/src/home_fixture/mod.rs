//! App shell entry point for Home and its fixture.

use std::path::PathBuf;

use gpui::{prelude::*, App, Entity};

pub use armada_mac_home::{review_size, HomeFixture};

pub fn create(cx: &mut App) -> Result<Entity<HomeFixture>, String> {
    with_layout(cx, None)
}

pub(crate) fn with_layout(cx: &mut App, layout: Option<PathBuf>) -> Result<Entity<HomeFixture>, String> {
    if cx.try_global::<gpui_component::Theme>().is_none() {
        gpui_component::init(cx);
    }
    let host = armada_mac_home::Host {
        word: crate::words::get,
        label: |element, role, name| crate::labels::labelled(element, role, name).into_any_element(),
        root: |child| crate::labels::label_root(child).into_any_element(),
        bounds: |window, cx, role, name| cx.try_global::<crate::labels::LabelBook>()?
            .find(window.window_handle().window_id(), role, name).map(|drawn| drawn.bounds),
        layout_error: |why| crate::log::warn("Home layout could not be saved", [("why", why.to_string().into())]),
        fonts: [
            include_bytes!(concat!(env!("OUT_DIR"), "/home-title.ttf")),
            include_bytes!(concat!(env!("OUT_DIR"), "/home-body.ttf")),
        ],
    };
    HomeFixture::create(cx, host, layout)
}

pub fn open(cx: &mut App) {
    let options = gpui::WindowOptions {
        titlebar: Some(gpui::TitlebarOptions {
            title: Some(crate::words::get("window.title").into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let layout = crate::fleet::support_dir().map(|dir| dir.join("armada-mac/home-layout.json"));
    let opened = with_layout(cx, layout).and_then(|view| {
        cx.open_window(options, |window, cx| {
            view.read(cx).focus.clone().focus(window, cx);
            view
        }).map_err(|why| why.to_string())
    });
    if let Err(why) = opened {
        crate::log::warn("the Home fixture did not open", [("why", why.into())]);
        if cx.windows().is_empty() {
            cx.quit();
        }
        return;
    }
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    }).detach();
    cx.activate(true);
}
