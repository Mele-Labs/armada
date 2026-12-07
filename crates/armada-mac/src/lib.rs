//! Armada: one window of modules (the rail, the Theme settings and the post bar) laid out by the dock, and
//! Customise over them. Picking a theme redraws the window at once and keeps the word in settings.json, where
//! Classic's Fleet keeps it too; what Customise changes is kept in look.toml, layout.toml and words.toml.
//!
//! The look, the labels and the Theme section are copied from Classic (`crates/bridge-native`) by
//! `scripts/copy-part`; the modules each copy reached outside itself are the small stand-ins beside them
//! (`fleet`, `keymap`, `log`, `web`, `settings::overlay`, `settings::view`).
//!
//! Every word goes through `words::get`, and every colour and size through a token (`no_literals` holds both).

#[allow(dead_code)]
mod assets;
mod customise;
mod fleet;
mod keymap;
#[allow(dead_code)]
mod labels;
use armada_mac_observability as log;
#[allow(dead_code)]
mod look;
mod modules;
#[cfg(test)]
mod no_literals;
mod prefs;
#[allow(dead_code)]
mod settings;
mod shell;
mod web;
pub mod words;

use gpui::{prelude::*, TitlebarOptions, WindowOptions};

use customise::{Customise, Handle, Reach, Setup, Store};
use fleet::FleetConnection;
use look::LookController;
use modules::{Bar, Module, Rail};
use settings::overlay::SettingsOverlay;
use shell::Shell;

/// Open the window and run until it closes.
pub fn run(make_voyage: fn(&mut gpui::App) -> gpui::AnyView) {
    prefs::load(fleet::support_dir().map(|dir| dir.join(prefs::OVERRIDES_FILE)).as_deref());
    words::load(fleet::support_dir().map(|dir| dir.join(words::OVERRIDES_FILE)).as_deref());
    gpui_platform::application().with_assets(assets::Assets).run(move |cx| {
        gpui_component::init(cx);
        look::init(cx);
        shell::bind(cx);
        let options = WindowOptions { titlebar: Some(TitlebarOptions { title: Some(words::get("window.title").into()), ..Default::default() }), ..Default::default() };
        let opened = cx.open_window(options, move |window, cx| {
            // Held at launch, the recovery key opens on the defaults and keeps his own setup aside.
            let safe = shell::launch_key_held(&window.modifiers(), &prefs::get().recovery.launch_key);
            let store = Store::at(Reach::Everywhere);
            let (mine, unread) = store.as_ref().map(Store::read).unwrap_or_else(|| (Setup::shipped(), Default::default()));
            let (setup, held) = if safe { (Setup::shipped(), Some(mine)) } else { (mine, None) };
            let customise = cx.new(|cx| {
                let mut customise = Customise::new(store, setup, held, unread, cx);
                customise.watch(cx);
                customise
            });
            cx.set_global(Handle(customise.clone()));
            let fleet = cx.new(FleetConnection::new);
            let look = cx.new(|cx| LookController::new(&fleet, window, cx));
            let themes = cx.new(|cx| SettingsOverlay::new(fleet, look, window, cx));
            let rail = cx.new(|cx| Rail::new(customise.clone(), cx));
            let bar = cx.new(|cx| Bar::new(customise.clone(), window, cx));
            let voyage = make_voyage(cx);
            let modules = [
                cx.new(|cx| Module::new("voyage", voyage, cx)),
                cx.new(|cx| Module::new("rail", rail.into(), cx)),
                cx.new(|cx| Module::new("themes", themes.into(), cx)),
                cx.new(|cx| Module::new("bar", bar.into(), cx)),
            ];
            modules::register(&modules, cx);
            cx.new(|cx| Shell::new(customise, window, cx))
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
