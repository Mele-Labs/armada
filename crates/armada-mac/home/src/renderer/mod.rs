//! A fixture-backed Home for visual review in Mac and in the native walk host.

mod editing;
mod picker;
mod view;

use std::{borrow::Cow, collections::BTreeMap, path::PathBuf, sync::Arc};

use gpui::{prelude::*, AnyElement, App, Bounds, Context, Div, FocusHandle, Hsla, Image, ImageFormat, Pixels, Role, ScrollHandle, SharedString, Stateful, Window};
use crate::{Home, Layout};
use armada_mac_ui::{navigation::{self, History}, tokens};

/// Shell services for translated labels, native accessibility, and reporting layout errors.
pub struct Host {
    pub word: fn(&'static str) -> &'static str,
    pub label: fn(Stateful<Div>, Role, SharedString) -> AnyElement,
    pub root: fn(AnyElement) -> AnyElement,
    pub bounds: fn(&Window, &App, Role, &str) -> Option<Bounds<Pixels>>,
    pub layout_error: fn(std::io::Error),
    pub fonts: [&'static [u8]; 2],
}


const FIXTURE: &str = include_str!("../../../design/fixtures/home/home.json");
const OPEN: &str = "home.open-sitting";
const BACK: &str = "sitting.back";

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Place {
    Home,
    Sitting,
}

/// Destinations the workspace host can open from Home.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Destination {
    CreatePage,
    Find,
    Home,
    Voyages,
    Inbox,
    PullRequests,
    Artifacts,
    Files,
    Skiffs,
    Crew,
    Sitting,
    Updates,
    ApplyUpdate,
    Debug,
    Settings,
    Foundation(armada_mac_ui::workspace_page::Page),
    Report,
    Page(crate::PageId),
}

pub struct HomeFixture {
    spec: Home,
    workspace: bool,
    setup_navigation: bool,
    compact_navigation: bool,
    workspace_destination: Option<Destination>,
    home_scroll: ScrollHandle,
    destination_focus: BTreeMap<Destination, FocusHandle>,
    host: Host,
    look: tokens::Tokens,
    avatars: BTreeMap<&'static str, Arc<Image>>,
    flagship: Arc<Image>,
    routes: History<Place>,
    pub focus: FocusHandle,
    action: FocusHandle,
    rail_width: Pixels,
    rail_collapsed: bool,
    rail_focus: FocusHandle,
    more_places: bool,
    places_scroll: ScrollHandle,
    more_places_focus: FocusHandle,
    find_focus: FocusHandle,
    project_menu_open: bool,
    update_entry: Option<bool>,
    update_includes_fleet: bool,
    rail_footer: crate::rail_footer::State,
    closed_folders: std::collections::BTreeSet<String>,
    pages_filter: Option<gpui::Entity<gpui_component::input::InputState>>,
    rail_drag: Option<armada_mac_ui::rail::Resize>,
    dragged_block: Option<String>,
    layout: Layout,
    defaults: Layout,
    layout_path: Option<std::path::PathBuf>,
    block_resize: Option<editing::Resize>,
    inspector: Option<editing::Inspector>,
    picker: Option<picker::Picker>,
}

pub fn review_size() -> (Pixels, Pixels) {
    let tokens = tokens::Tokens::load();
    (tokens.length("review-width"), tokens.length("review-height"))
}

impl gpui::EventEmitter<Destination> for HomeFixture {}

impl HomeFixture {
    pub fn create(cx: &mut App, host: Host, layout_path: Option<PathBuf>) -> Result<gpui::Entity<Self>, String> {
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
        cx.text_system().add_fonts(host.fonts.into_iter().map(Cow::Borrowed).collect())
            .map_err(|why| why.to_string())?;
        let avatars = [
            ("first-mate", include_bytes!("../../../design/fixtures/home/first-mate.png").as_slice()),
            ("navigator", include_bytes!("../../../design/fixtures/home/navigator.png").as_slice()),
            ("bosun", include_bytes!("../../../design/fixtures/home/bosun.png").as_slice()),
            ("carpenter", include_bytes!("../../../design/fixtures/home/carpenter.png").as_slice()),
            ("lookout", include_bytes!("../../../design/fixtures/home/lookout.png").as_slice()),
            ("surveyor", include_bytes!("../../../design/fixtures/home/surveyor.png").as_slice()),
        ].into_iter().map(|(name, bytes)| (name, Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())))).collect();
        let flagship = Arc::new(Image::from_bytes(
            ImageFormat::Png, include_bytes!("../../../design/flagship-formation.jpeg").to_vec(),
        ));
        navigation::bind(cx);
        let focus = cx.focus_handle();
        let look = tokens::Tokens::load();
        let overview = spec.slots.get("overview").ok_or("The Home fixture needs an overview slot.")?;
        let accepted: std::collections::BTreeSet<_> = spec.block_kinds.iter()
            .filter(|(_, kind)| overview.accepts.contains(kind)).map(|(id, _)| id.clone()).collect();
        let mut seen = std::collections::BTreeSet::new();
        if overview.children.iter().any(|id| !accepted.contains(id) || !seen.insert(id)) {
            return Err("The Home overview contains an invalid or repeated block.".into());
        }
        let defaults = Layout::with_options(overview.children.clone(), accepted);
        let layout = layout_path.as_ref().and_then(|path| Layout::read(path, &defaults).ok()).unwrap_or_else(|| defaults.clone());
        let rail_width = layout.rail_width().map(gpui::px).unwrap_or_else(|| look.length("rail-width"))
            .clamp(look.length("rail-min-width"), look.length("rail-max-width"));
        Ok(cx.new(|cx| Self {
            spec, host, look, workspace: false, setup_navigation: false, compact_navigation: false, workspace_destination: None, home_scroll: ScrollHandle::new(),
            destination_focus: [Destination::Home, Destination::Voyages, Destination::Inbox, Destination::PullRequests, Destination::Artifacts, Destination::Files, Destination::Skiffs, Destination::Crew, Destination::Sitting, Destination::Updates, Destination::Debug, Destination::Settings,
                Destination::Page(crate::PageId::FileViewerNotes), Destination::Page(crate::PageId::OfflineRecovery),
                Destination::Page(crate::PageId::SequoiaFocusSpec), Destination::Page(crate::PageId::ChangelogDraft)]
                .into_iter().chain(armada_mac_ui::workspace_page::Page::ALL.into_iter().map(Destination::Foundation))
                .map(|destination| (destination, cx.focus_handle())).collect(),
            avatars, flagship, routes: History::new(Place::Home), focus, action: cx.focus_handle(),
            rail_width, rail_collapsed: false, rail_focus: cx.focus_handle(), rail_drag: None, dragged_block: None, more_places: false, places_scroll: ScrollHandle::new(), more_places_focus: cx.focus_handle(), find_focus: cx.focus_handle(), project_menu_open: false, update_entry: None, update_includes_fleet: false, rail_footer: crate::rail_footer::State::new(cx),
            closed_folders: ["Window tree polish".to_owned(), "Release v1.4 notes".to_owned()].into(), pages_filter: None,
            layout, defaults, layout_path, block_resize: None, inspector: None, picker: None,
        }))
    }

    fn move_block(&mut self, id: &str, gap: usize) -> bool {
        if self.layout.move_block(id, gap) {
            self.save_layout();
            return true;
        }
        false
    }

    pub fn shows_sitting(&self) -> bool {
        self.place() == Place::Sitting
    }

    fn heading(&self, id: &str) -> String {
        self.spec.parts.get(id).map_or_else(String::new, |part| part.label.clone())
    }

    fn place(&self) -> Place {
        *self.routes.current()
    }

    pub fn set_rail_width(&mut self, width: Pixels, viewport: Pixels, cx: &mut Context<Self>) {
        self.rail_width = armada_mac_ui::rail::clamp(width, viewport, &self.look);
        self.layout.set_rail_width(f32::from(self.rail_width));
        self.save_layout();
        cx.notify();
    }

    pub fn set_update_entry(&mut self, available: Option<bool>, includes_fleet: bool, cx: &mut Context<Self>) {
        self.update_entry = available;
        self.update_includes_fleet = includes_fleet;
        cx.notify();
    }

    pub fn report_target(&self) -> Option<(String, String)> {
        self.inspector.as_ref().map(|inspector| (inspector.id.clone(), self.block_title(&inspector.id).to_string()))
    }

    pub fn attach_workspace(&mut self, project: &str, cx: &mut Context<Self>) {
        self.workspace = true;
        self.spec.fields.project = project.to_owned();
        cx.notify();
    }

    pub fn set_workspace_destination(&mut self, destination: Destination, cx: &mut Context<Self>) {
        if self.workspace_destination != Some(destination) {
            self.cancel_inspector();
            self.workspace_destination = Some(destination);
            cx.notify();
        }
    }

    pub fn set_chartroom_tokens(&mut self, tokens: tokens::Tokens, cx: &mut Context<Self>) {
        self.look = tokens;
        cx.notify();
    }

    pub fn set_flow_navigation(&mut self, setup: bool, compact: bool, cx: &mut Context<Self>) {
        if self.setup_navigation != setup || self.compact_navigation != compact {
            self.setup_navigation = setup;
            self.compact_navigation = compact;
            cx.notify();
        }
    }

    pub fn rail_width(&self) -> Pixels {
        if self.rail_collapsed { self.length("rail-toggle-size") + self.length("rail-padding") * 2. } else { self.rail_width }
    }

    pub fn rail_splitter_focus(&self) -> gpui::FocusHandle {
        self.rail_focus.clone()
    }

    fn rail_only(&self) -> bool {
        self.workspace && (self.setup_navigation || self.workspace_destination.is_some_and(|destination| destination != Destination::Home))
    }

    fn navigate(&mut self, destination: Destination, cx: &mut Context<Self>) {
        if self.workspace {
            self.project_menu_open = false;
            self.rail_footer.menu_open = false;
            cx.emit(destination);
            cx.notify();
        }
    }

    fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.workspace {
            self.navigate(Destination::Sitting, cx);
            return;
        }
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

    fn route_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picker = None;
        self.cancel_inspector();
        self.action.focus(window, cx);
        cx.notify();
    }

    fn keyboard(&mut self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && self.rail_footer.menu_open {
            self.rail_footer.menu_open = false;
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let key = &event.keystroke;
        if key.modifiers.platform && key.modifiers.shift && key.key.eq_ignore_ascii_case("i")
            && self.place() == Place::Home
        {
            self.inspect_next(window, cx);
            cx.stop_propagation();
            return;
        }
        if key.modifiers.platform || key.modifiers.control || key.modifiers.alt {
            return;
        }
        if self.picker.is_some() && key.key == "escape" {
            self.close_picker(window, cx);
            cx.stop_propagation();
            return;
        }
        if self.picker.is_some() {
            return;
        }
        if self.place() == Place::Home && (self.focus.is_focused(window) || self.action.is_focused(window))
            && matches!(key.key.as_str(), "/" | "slash")
        {
            self.open_picker(window, cx);
            cx.stop_propagation();
            return;
        }
        if self.inspector.is_some() {
            if key.key == "escape" {
                self.close_inspector(window, cx);
                cx.stop_propagation();
            }
            return;
        }
        if key.key == "tab" && self.workspace {
            cx.stop_propagation();
            if key.modifiers.shift {
                window.focus_prev(cx);
            } else {
                window.focus_next(cx);
            }
            cx.notify();
        } else if key.key == "tab" {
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

impl HomeFixture {
    fn word(&self, id: &'static str) -> &'static str {
        (self.host.word)(id)
    }

    fn label(&self, element: Stateful<Div>, role: Role, name: impl Into<SharedString>) -> AnyElement {
        (self.host.label)(element, role, name.into())
    }
}
