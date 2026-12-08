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
use armada_mac_ui::chartroom;
mod customise;
mod home_fixture;
mod feed;
mod fleet;
#[cfg(test)]
mod interchange_fixture;
mod keymap;
#[allow(dead_code)]
mod labels;
mod log;
#[allow(dead_code)]
mod look;
mod modules;
use armada_mac_ui::navigation;
#[cfg(test)]
mod no_literals;
mod onboarding;
mod prefs;
mod ready;
pub mod preview_update;
#[allow(dead_code)]
mod settings;
mod shell;
mod thread;
mod voyage_row_fixture;
mod web;
pub mod words;
pub mod walk;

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
    if let Some(path) = std::env::var_os("ARMADA_ONBOARDING_PNG") {
        if let Err(why) = onboarding::capture(std::path::Path::new(&path)) {
            log::warn("onboarding capture failed", [("why", why.into())]);
            std::process::exit(1);
        }
        return;
    }
    gpui_platform::application().with_assets(assets::Assets).run(|cx| {
        gpui_component::init(cx);
        look::init(cx);
        if std::env::args_os().any(|arg| arg == "--home-fixture") {
            home_fixture::open(cx);
            return;
        }
        if std::env::args_os().any(|arg| arg == "--onboarding-fixture") || preview_update::Install::current().is_some() {
            onboarding::open(cx);
            return;
        }
        shell::bind(cx);
        button_row::bind(cx);
        customise::toolbar::bind(cx);
        let options = WindowOptions { titlebar: Some(TitlebarOptions { title: Some(words::get("window.title").into()), ..Default::default() }), ..Default::default() };
        if std::env::args_os().any(|arg| arg == "--voyage-row-fixture") {
            open_voyage_row(options, cx);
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

/// Open the same fixture renderer in the Mac app during development.
fn open_voyage_row(options: gpui::WindowOptions, cx: &mut gpui::App) {

    let opened = (|| -> Result<(), String> {
        voyage_row_fixture::load_fonts(cx)?;
        let spec = ipc::decode("edited Voyage row", voyage_row_fixture::EDITED.as_bytes()).map_err(|why| why.to_string())?;
        cx.open_window(options, |window, cx| cx.new(|cx| VoyageRowPreview::new(spec, window, cx)))
            .map_err(|why| why.to_string())?;
        Ok(())
    })();
    if let Err(why) = opened {
        crate::log::warn("the Voyage row fixture did not open", [("why", why.into())]);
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

struct VoyageRowPreview {
    row: gpui::Entity<voyage_row_fixture::VoyageRow>,
    focus: gpui::FocusHandle,
}

impl VoyageRowPreview {
    fn new(spec: serde_json::Value, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> Self {
        let row = cx.new(|cx| voyage_row_fixture::VoyageRow::new(spec, cx));
        cx.observe(&row, |_, _, cx| cx.notify()).detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self { row, focus }
    }
}

impl Render for VoyageRowPreview {
    fn render(&mut self, _: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let row = self.row.read(cx);
        let action = row.focus.clone();
        let mut column = gpui::div().w(gpui::px(voyage_row_fixture::REVIEW_WIDTH)).child(self.row.clone());
        if row.invoked.as_deref() == Some("voyage.review") {
            const ACTIVATED: &str = "Review Voyage activated";
            column = column.child(labels::labelled(
                gpui::div().id("fixture-result").child(ACTIVATED),
                gpui::Role::Status,
                ACTIVATED,
            ));
        }
        labels::label_root(
            gpui::div().id("voyage-row-fixture").track_focus(&self.focus)
                .size_full().flex().justify_center().items_center().child(column)
                .on_key_down(move |event, window, cx| {
                    if event.keystroke.key == "tab" && event.keystroke.modifiers == gpui::Modifiers::none() {
                        action.focus(window, cx);
                        cx.stop_propagation();
                    }
                }),
        )
    }
}
