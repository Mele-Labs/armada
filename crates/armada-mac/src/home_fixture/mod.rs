//! A fixture-backed Home for visual review in Mac and in the native walk host.

mod model;
mod view;

use std::{borrow::Cow, collections::BTreeMap, sync::Arc};

use gpui::{prelude::*, App, Context, FocusHandle, Hsla, Image, ImageFormat, Pixels, Window};
use model::Home;

use crate::look::home_fixture_tokens as tokens;
use crate::navigation::{self, History};

const FIXTURE: &str = include_str!("../../design/fixtures/home/home.json");
const OPEN: &str = "home.open-sitting";
const BACK: &str = "sitting.back";

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Place {
    Home,
    Sitting,
}

pub struct HomeFixture {
    spec: Home,
    look: tokens::Tokens,
    avatars: BTreeMap<&'static str, Arc<Image>>,
    flagship: Arc<Image>,
    routes: History<Place>,
    pub focus: FocusHandle,
    action: FocusHandle,
    rail_width: Pixels,
    more_places: bool,
    update_notice: bool,
    closed_folders: std::collections::BTreeSet<String>,
    pages_filter: Option<gpui::Entity<gpui_component::input::InputState>>,
    rail_drag: Option<(Pixels, Pixels)>,
    dragged_block: Option<String>,
}

pub fn review_size() -> (Pixels, Pixels) {
    let tokens = tokens::Tokens::load();
    (tokens.length("review-width"), tokens.length("review-height"))
}

impl HomeFixture {
    pub fn create(cx: &mut App) -> Result<gpui::Entity<Self>, String> {
        let spec: Home = ipc::decode("Home fixture", FIXTURE.as_bytes()).map_err(|why| why.to_string())?;
        if spec.spec_version != 1 || spec.kind != "workspace-home" {
            return Err("The Home fixture needs workspace-home spec version 1.".into());
        }
        for (id, operation) in [(OPEN, "sitting.open"), (BACK, "home.return")] {
            if spec.parts.get(id).and_then(|part| part.operation.as_deref()) != Some(operation) {
                return Err(format!("The Home fixture is missing the {operation} binding."));
            }
        }
        if !spec.focus.iter().any(|id| id == OPEN) {
            return Err("Open sitting must be in the Home focus order.".into());
        }
        const MONA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/home-title.ttf"));
        const COMMISSIONER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/home-body.ttf"));
        cx.text_system().add_fonts(vec![Cow::Borrowed(MONA), Cow::Borrowed(COMMISSIONER)])
            .map_err(|why| why.to_string())?;
        let avatars = [
            ("first-mate", include_bytes!("../../design/fixtures/home/first-mate.png").as_slice()),
            ("navigator", include_bytes!("../../design/fixtures/home/navigator.png").as_slice()),
            ("bosun", include_bytes!("../../design/fixtures/home/bosun.png").as_slice()),
            ("carpenter", include_bytes!("../../design/fixtures/home/carpenter.png").as_slice()),
            ("lookout", include_bytes!("../../design/fixtures/home/lookout.png").as_slice()),
            ("surveyor", include_bytes!("../../design/fixtures/home/surveyor.png").as_slice()),
        ].into_iter().map(|(name, bytes)| (name, Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())))).collect();
        let flagship = Arc::new(Image::from_bytes(
            ImageFormat::Png, include_bytes!("../../design/flagship-formation.jpeg").to_vec(),
        ));
        navigation::bind(cx);
        let focus = cx.focus_handle();
        let look = tokens::Tokens::load();
        let rail_width = look.length("rail-width");
        Ok(cx.new(|cx| Self {
            spec, look, avatars, flagship, routes: History::new(Place::Home), focus, action: cx.focus_handle(),
            rail_width, rail_drag: None, dragged_block: None, more_places: false, update_notice: true,
            closed_folders: ["Window tree polish".to_owned(), "Release v1.4 notes".to_owned()].into(), pages_filter: None,
        }))
    }

    fn move_block(&mut self, id: &str, gap: usize) -> bool {
        let Some(slot) = self.spec.slots.get_mut("overview") else { return false };
        let Some(source) = slot.children.iter().position(|child| child == id) else { return false };
        if gap > slot.children.len() || gap == source || gap == source + 1 {
            return false;
        }
        let block = slot.children.remove(source);
        slot.children.insert(gap - usize::from(source < gap), block);
        true
    }

    pub(crate) fn shows_sitting(&self) -> bool {
        self.place() == Place::Sitting
    }

    fn heading(&self, id: &str) -> String {
        self.spec.parts.get(id).map_or_else(String::new, |part| part.label.clone())
    }

    fn place(&self) -> Place {
        *self.routes.current()
    }

    fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.place() {
            Place::Home => {
                if self.routes.open(Place::Sitting) {
                    self.route_changed(window, cx);
                }
            }
            Place::Sitting => self.back(window, cx),
        }
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.routes.back() {
            self.route_changed(window, cx);
        }
    }

    fn forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.routes.forward() {
            self.route_changed(window, cx);
        }
    }

    fn route_changed(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.action.focus(window, cx);
        cx.notify();
    }

    fn keyboard(&mut self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.platform || key.modifiers.control || key.modifiers.alt {
            return;
        }
        if key.key == "tab" {
            if self.action.is_focused(window) && key.modifiers.shift {
                self.focus.focus(window, cx);
            } else {
                self.action.focus(window, cx);
            }
            cx.notify();
        } else if self.action.is_focused(window) {
            let id = if self.place() == Place::Home { OPEN } else { BACK };
            let enabled = self.spec.parts.get(id).and_then(|part| part.keys.as_ref())
                .is_some_and(|keys| keys.iter().any(|bound| bound.eq_ignore_ascii_case(&key.key)));
            if enabled {
                self.activate(window, cx);
            } else {
                return;
            }
        } else {
            return;
        }
        cx.stop_propagation();
    }

    fn color(&self, token: &str) -> Hsla {
        let token = self.spec.tokens.get(token).map_or(token, String::as_str);
        self.look.color(token)
    }

    fn length(&self, token: &str) -> Pixels {
        self.look.length(token)
    }
}

/// Opens the fixture through the new app's normal entry point, without a Fleet review session.
pub fn open(cx: &mut App) {
    let options = gpui::WindowOptions {
        titlebar: Some(gpui::TitlebarOptions {
            title: Some(crate::words::get("window.title").into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let opened = HomeFixture::create(cx).and_then(|view| {
        cx.open_window(options, |window, cx| {
            view.read(cx).focus.clone().focus(window, cx);
            view
        }).map_err(|why| why.to_string())
    });
    if let Err(why) = opened {
        crate::log::warn("the Home fixture did not open", [("why", why.into())]);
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
