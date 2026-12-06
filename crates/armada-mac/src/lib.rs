//! Armada: one window drawing the Theme settings, in the theme in force. Picking a theme redraws the window
//! at once and keeps the word in settings.json, where Classic's Fleet keeps it too.
//!
//! The look, the labels and the Theme section are copied from Classic (`crates/bridge-native`) by
//! `scripts/copy-part`; the modules each copy reached outside itself are the small stand-ins beside them
//! (`fleet`, `keymap`, `log`, `web`, `settings::overlay`, `settings::view`).
//!
//! Every word goes through `words::get`, and every colour and size through a token (`no_literals` holds both).

#[allow(dead_code)]
mod assets;
mod fleet;
mod keymap;
#[allow(dead_code)]
mod labels;
mod log;
#[allow(dead_code)]
mod look;
#[cfg(test)]
mod no_literals;
#[allow(dead_code)]
mod settings;
mod web;
pub mod words;

use gpui::{prelude::*, TitlebarOptions, WindowOptions};

use fleet::FleetConnection;
use look::LookController;
use settings::overlay::SettingsOverlay;

/// Open the window and run until it closes.
pub fn run() {
    words::load(fleet::support_dir().map(|dir| dir.join(words::OVERRIDES_FILE)).as_deref());
    gpui_platform::application().with_assets(assets::Assets).run(|cx| {
        gpui_component::init(cx);
        look::init(cx);
        let options = WindowOptions { titlebar: Some(TitlebarOptions { title: Some(words::get("window.title").into()), ..Default::default() }), ..Default::default() };
        let opened = cx.open_window(options, |window, cx| {
            let fleet = cx.new(FleetConnection::new);
            let look = cx.new(|cx| LookController::new(&fleet, window, cx));
            cx.new(|cx| SettingsOverlay::new(fleet, look, window, cx))
        });
        if let Err(why) = opened {
            log::warn("the window did not open", [("why", why.to_string().into())]);
            cx.quit();
            return;
        }
        cx.on_window_closed(|cx, _window| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
