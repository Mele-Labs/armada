//! Armada: one window of modules (the rail, the Theme settings, the post bar and a Ready to try card) laid out by the dock, and
//! Customise over them. Picking a theme redraws the window at once and keeps the word in settings.json, where
//! Classic's Fleet keeps it too; what Customise changes is kept in look.toml, layout.json and words.toml.
//!
//! The look, the labels and the Theme section are copied from Classic (`crates/bridge-native`) by
//! `scripts/copy-part`; the modules each copy reached outside itself are the small stand-ins beside them
//! (`fleet`, `keymap`, `log`, `web`, `settings::overlay`, `settings::view`).
//!
//! Every word goes through `words::get`, and every colour and size through a token (`no_literals` holds both).

mod ask;
#[allow(dead_code)]
mod assets;
mod button_row;
mod capture;
mod cards;
mod customise;
mod feed;
mod fleet;
mod home_fixture;
mod keymap;
#[allow(dead_code)]
mod labels;
mod log;
#[allow(dead_code)]
mod look;
mod modules;
#[cfg(test)]
mod no_literals;
mod prefs;
mod ready;
#[allow(dead_code)]
mod settings;
mod shell;
mod thread;
pub mod walk;
mod web;
pub mod words;

use gpui::{prelude::*, TitlebarOptions, WindowOptions};

use customise::{Customise, Handle, Reach, Setup, Store};
use fleet::FleetConnection;
use look::LookController;
use modules::{Bar, Module, Rail};
use ready::ReadyCard;
use settings::overlay::SettingsOverlay;
use shell::Shell;

/// Open the window and run until it closes.
pub fn run() {
    prefs::load(fleet::support_dir().map(|dir| dir.join(prefs::OVERRIDES_FILE)).as_deref());
    words::load(fleet::support_dir().map(|dir| dir.join(words::OVERRIDES_FILE)).as_deref());
    gpui_platform::application().with_assets(assets::Assets).run(|cx| {
        gpui_component::init(cx);
        look::init(cx);
        shell::bind(cx);
        button_row::bind(cx);
        customise::toolbar::bind(cx);
        let options = WindowOptions { titlebar: Some(TitlebarOptions { title: Some(words::get("window.title").into()), ..Default::default() }), ..Default::default() };
        if std::env::args_os().any(|arg| arg == "--home-fixture") {
            open_home_fixture(options, cx);
            return;
        }
        let opened = cx.open_window(options, |window, cx| {
            // Held at launch, the recovery key opens on the defaults and keeps his own setup aside.
            let safe = shell::launch_key_held(&window.modifiers(), &prefs::get().recovery.launch_key);
            let store = if capture::requested() { None } else { Store::at(Reach::Everywhere) };
            let (mine, unread) = store.as_ref().map(Store::read).unwrap_or_else(|| (Setup::shipped(), Default::default()));
            let (setup, held) = if safe { (Setup::shipped(), Some(mine)) } else { (mine, None) };
            let customise = cx.new(|cx| {
                let mut customise = Customise::new(store, setup, held, unread, cx);
                customise.watch(cx);
                customise
            });
            cx.set_global(Handle(customise.clone()));
            cards::init(&customise, cx);
            let fleet = cx.new(FleetConnection::new);
            let look = cx.new(|cx| LookController::new(&fleet, window, cx));
            let themes = cx.new(|cx| SettingsOverlay::new(fleet, look, window, cx));
            let rail = cx.new(|cx| Rail::new(customise.clone(), cx));
            let bar = cx.new(|cx| Bar::new(customise.clone(), window, cx));
            let ready = cx.new(|cx| ReadyCard::new(customise.clone(), cx));
            let modules = [
                cx.new(|cx| Module::new("rail", rail.into(), cx)),
                cx.new(|cx| Module::new("themes", themes.into(), cx)),
                cx.new(|cx| Module::new("bar", bar.into(), cx)),
                cx.new(|cx| Module::new("ready", ready.into(), cx)),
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
        if let Some(handle) = opened.ok().filter(|_| capture::requested()) {
            cx.defer(move |cx| {
                let _ = cx.update_window(handle.into(), |_, window, cx| capture::save(window, cx));
            });
        }
        cx.activate(true);
    });
}

fn open_home_fixture(options: WindowOptions, cx: &mut gpui::App) {
    let opened = home_fixture::HomeFixture::create(cx).and_then(|view| {
        cx.open_window(options, |window, cx| {
            view.read(cx).focus.clone().focus(window, cx);
            view
        }).map_err(|why| why.to_string())
    });
    if let Err(why) = opened {
        log::warn("the Home fixture did not open", [("why", why.into())]);
        cx.quit();
        return;
    }
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    }).detach();
    cx.activate(true);
}
