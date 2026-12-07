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
mod keymap;
#[allow(dead_code)]
mod labels;
use armada_mac_observability as log;
#[allow(dead_code)]
pub mod look;
mod modules;
#[cfg(test)]
mod no_literals;
mod prefs;
mod ready;
#[allow(dead_code)]
mod settings;
mod shell;
mod thread;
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
pub fn run(make_voyage: fn(&mut gpui::Window, &mut gpui::App) -> gpui::AnyView) {
    prefs::load(fleet::support_dir().map(|dir| dir.join(prefs::OVERRIDES_FILE)).as_deref());
    words::load(fleet::support_dir().map(|dir| dir.join(words::OVERRIDES_FILE)).as_deref());
    gpui_platform::application().with_assets(assets::Assets).run(move |cx| {
        gpui_component::init(cx);
        look::init(cx);
        shell::bind(cx);
        button_row::bind(cx);
        customise::toolbar::bind(cx);
        let options = WindowOptions { titlebar: Some(TitlebarOptions { title: Some(words::get("window.title").into()), ..Default::default() }), ..Default::default() };
        let opened = cx.open_window(options, move |window, cx| {
            // Held at launch, the recovery key opens on the defaults and keeps his own setup aside.
            let safe = shell::launch_key_held(&window.modifiers(), &prefs::get().recovery.launch_key);
            let store = if capture::requested() { None } else { Store::at(Reach::Everywhere) };
            let (mine, unread) = store.as_ref().map(Store::read).unwrap_or_else(|| (Setup::shipped(), Default::default()));
            let (setup, held) = if safe { (Setup::shipped(), Some(mine)) } else { (mine, None) };
            let mut setup = setup;
            if capture::voyage() {
                let layout = ipc::decode("Voyage capture layout", br#"{"name":"Voyage","dock":{"tabs":["voyage"]}}"#)
                    .expect("the fixture describes a Voyage tab");
                setup.layouts.layouts.push(layout);
                setup.layouts.current = "Voyage".into();
            }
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
            let voyage = make_voyage(window, cx);
            let modules = [
                cx.new(|cx| Module::new("voyage", voyage, cx)),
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

/// Shared drawing primitives used by page crates.
pub mod page_parts {
    pub use crate::{assets::icon_path, customise::kit::tip, keymap::TEXT_BOX, labels::labelled};
}

/// Section placement and picking use the same Customise state as the playground cards.
pub mod voyage_slots {
    use gpui::{div, prelude::*, AnyElement, App, Context, Window};
    use crate::customise::{self, blocks::Block, pick::{Part,NameIn},pickable,placed::{Placed,Spot}};
    use crate::look::ActiveLook;

    #[derive(Clone)]
    struct Drag(&'static str);
    impl Render for Drag {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { div().child(self.0) }
    }

    pub fn sections(slot: &'static str, mut items: Vec<(&'static str,AnyElement)>, cx:&App) -> Vec<AnyElement> {
        let Some(handle)=customise::handle(cx) else {return items.into_iter().map(|(_,item)|item).collect()};
        let shipped=vec![(slot,items.iter().map(|(id,_)|(*id,Block{kind:"panel",home:"voyage"})).collect())];
        let placed=Placed::of(&shipped,None,handle.read(cx).slots());
        let mut result=Vec::new();
        for &id in placed.slot(slot) {
            let Some(at)=items.iter().position(|(key,_)|*key==id) else {continue};
            let (_,body)=items.remove(at);
            let c=handle.read(cx);
            if c.is_hidden("voyage",id) && !c.on(){continue;}
            let part=Part::new(id,"panel","voyage",NameIn::Field("name"),false,true,
                [("name".to_string(),serde_json::Value::String(id.to_owned()))].into_iter().collect());
            let saved=handle.clone();
            let layout=shipped.clone();
            let face=div().id(id).child(body).when(c.on(),|face| face.cursor_grab()
                .on_drag(Drag(id),|drag,_,_,cx|cx.new(|_|drag.clone()))
                .on_drop(move |drag:&Drag,_,cx|saved.update(cx,|c,cx|{
                    let placed=Placed::of(&layout,None,c.slots());
                    if let Some(pos)=placed.spot(id) {
                        if let Some(next)=placed.moved(drag.0,Spot{slot,at:pos.at}) {c.place_slots(next.kept(),cx);}
                    }
                })));
            result.push(pickable::pickable(face,&handle,part,None,cx.look(),cx).into_any_element());
        }
        result
    }
}
