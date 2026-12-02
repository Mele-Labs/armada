//! A live prototype: a scene an agent writes in HTML-shaped markup naming the app's own parts,
//! drawn natively in a Prototype tab of the Job and redrawn each time the agent saves.
//!
//! The agent saves a scene file and fixture JSON; Fleet sends them as an artifact part and
//! [`PrototypeView::set_source`] reads them again. A press on a part that says `goes="id"` swaps
//! the state drawn, and the state Fleet names moves it too, so the agent can step him through.
//! Each `data-part` is a labelled element, so a note he writes with ⌥⌘A names the part.
//!
//! `markup` reads the file, `fixtures` its data through `ipc`, `style` the attributes any part
//! takes, `draw` the tree as `crate::parts`, `window` the pop-out. Nothing here is drawn from a
//! colour, spacing or font literal: a value the scene names is a token, or it is trouble.

pub mod draw;
pub mod fixtures;
pub mod markup;
pub mod pictures;
pub mod shots;
pub mod style;
#[cfg(test)]
mod tests;
pub mod window;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    canvas, div, prelude::*, Anchor, App, Bounds, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, Global, IntoElement, Pixels,
    Point, Render, Role, ScrollHandle, SharedString, Subscription, WeakEntity, Window, WindowId,
};

use self::fixtures::Fixtures;
use self::markup::Scene;
use crate::dropdown::{Dropdown, Entry, Picked, Row};
use crate::labels::{labelled, LabelBook};
use crate::look::{token, ActiveLook};
use crate::parts::{self, button::Kind, chip::chip, text::TextStyle, Tone};
use crate::settings::view::tip;

/// What a saved prototype carries: the scene, its markup, the fixture files as `(name, text)`, the
/// state the agent set and the trouble Fleet found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    pub scene: String,
    pub markup: String,
    pub fixtures: Vec<(String, String)>,
    pub state: Option<String>,
    pub trouble: Option<String>,
}

impl From<&ipc::PrototypePart> for Source {
    fn from(part: &ipc::PrototypePart) -> Source {
        Source {
            scene: part.scene.clone(),
            markup: part.markup.clone(),
            fixtures: part.fixtures.iter().map(|fixture| (fixture.name.clone(), fixture.text.clone())).collect(),
            state: part.scene_state.clone(),
            trouble: part.trouble.clone(),
        }
    }
}

/// What the view asks of whoever holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrototypeEvent {
    PopOut,
    /// The Job's Prototype tab for this scene, in front.
    OpenTab,
}

impl EventEmitter<PrototypeEvent> for PrototypeView {}

/// Whether the view is a tab of a Job, with Pop out, a part in the review sheet, with Open tab as well, or is the pop-out window itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Home {
    Tab,
    Sheet,
    Window,
    /// The scene alone, with no head and no trouble line: what the shot check draws to set against a built screen.
    Shot,
}

pub struct PrototypeView {
    source: Source,
    scene: Result<Scene, String>,
    fixtures: Fixtures,
    /// What reading and checking the scene found, then what Fleet said.
    trouble: Vec<String>,
    /// The state drawn.
    state: Option<String>,
    home: Home,
    /// The Job whose scene this is: a note made over it goes there (`prototype_at`).
    job: Option<SharedString>,
    /// Where the scene was drawn last, in its window.
    drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The scene's scroll, which knows how tall the scene was laid out, past the window too (`pictures`).
    scroll: ScrollHandle,
    /// The View menu while it is open, and where its button was drawn.
    menu: Option<(Entity<Dropdown>, [Subscription; 2])>,
    menu_at: Rc<Cell<Option<Bounds<Pixels>>>>,
    menu_key: FocusHandle,
    pub(crate) focus: FocusHandle,
}

/// The name the scene's whole drawing is labelled with: what a note made on it says it is in, and its band's chip.
const LABEL: &str = "Prototype";

/// What the band says where the scene has views to press.
const HINT: &str = "Views. Press one to see it below";

/// The most views drawn as tiles: past this, one View menu in the band lists them (25 Nov: eleven tiles crushed every name).
const MOST_TILES: usize = 5;

/// Every scene drawn for a Job, so a note made over one goes to its Job.
#[derive(Default)]
struct Drawn(Vec<WeakEntity<PrototypeView>>);

impl Global for Drawn {}

/// The Job and scene of the prototype drawn at `at` in `window` this frame, if one is. A view drawn
/// last frame and not this one (a tab behind another, a sheet closed) is not in the window's label
/// book, so it answers nothing.
pub fn prototype_at(window: WindowId, at: Point<Pixels>, cx: &App) -> Option<(SharedString, String)> {
    let drawn = cx.try_global::<Drawn>()?;
    let book = cx.try_global::<LabelBook>()?;
    let shown = book.drawn(window);
    drawn.0.iter().filter_map(|view| view.upgrade()).find_map(|view| {
        let view = view.read(cx);
        let job = view.job.clone()?;
        let bounds = view.drawn.get()?;
        shown
            .iter()
            .any(|one| one.role == Role::Group && one.name.as_ref() == LABEL && one.bounds.contains(&bounds.center()) && one.shown.contains(&at) && bounds.contains(&at))
            .then(|| (job, view.source.scene.clone()))
    })
}

impl PrototypeView {
    pub fn new(source: Source, home: Home, cx: &mut Context<Self>) -> PrototypeView {
        let mut view = PrototypeView {
            source: Source::default(),
            scene: Err(String::new()),
            fixtures: Fixtures::default(),
            trouble: Vec::new(),
            state: None,
            home,
            job: None,
            drawn: Rc::default(),
            scroll: ScrollHandle::new(),
            menu: None,
            menu_at: Rc::default(),
            menu_key: cx.focus_handle(),
            focus: cx.focus_handle(),
        };
        view.read(source, cx);
        let me = cx.entity().downgrade();
        let drawn = cx.default_global::<Drawn>();
        drawn.0.retain(|one| one.upgrade().is_some());
        drawn.0.push(me);
        view
    }

    /// The Job the scene belongs to, which a note made on it goes to.
    pub fn set_job(&mut self, job: SharedString) {
        self.job = Some(job);
    }

    /// The prototype saved again: the scene is read from its markup, and the state drawn is the
    /// person's own unless the agent set a different one this time.
    pub fn set_source(&mut self, source: Source, cx: &mut Context<Self>) {
        if self.source == source {
            return;
        }
        self.read(source, cx);
        cx.notify();
    }

    fn read(&mut self, source: Source, cx: &mut Context<Self>) {
        let look = cx.look();
        let mut trouble = Vec::new();
        self.scene = match markup::parse(&source.markup) {
            Ok(scene) => {
                let (fixtures, bad) = Fixtures::read(&scene.fixtures, &source.fixtures);
                trouble.extend(bad);
                trouble.extend(draw::check(look, &scene, &fixtures).into_lines());
                self.fixtures = fixtures;
                Ok(scene)
            }
            Err(why) => {
                self.fixtures = Fixtures::default();
                trouble.push(why.clone());
                Err(why)
            }
        };
        trouble.extend(source.trouble.clone());
        let declared = |state: &str| self.scene.as_ref().is_ok_and(|scene| scene.states.iter().any(|one| one == state));
        let moved = source.state.is_some() && source.state != self.source.state;
        // The agent's state moves the drawing when it is new; else what he pressed stays, where the scene still has it.
        let next = match source.state.as_deref() {
            Some(set) if moved && declared(set) => Some(set.to_string()),
            _ => self
                .state
                .clone()
                .filter(|state| declared(state))
                .or_else(|| source.state.clone().filter(|set| declared(set)))
                .or_else(|| self.scene.as_ref().ok().and_then(|scene| scene.opening()).map(str::to_string)),
        };
        if let (Some(set), true) = (source.state.as_deref(), moved) {
            if self.scene.is_ok() && !declared(set) {
                trouble.push(format!("The state {set} the agent set is not one the scene declares"));
            }
        }
        self.state = next;
        self.trouble = trouble;
        self.source = source;
    }

    /// A press on a part that says `goes`: that state is drawn.
    pub fn go(&mut self, state: &str, cx: &mut Context<Self>) {
        if self.scene.as_ref().is_ok_and(|scene| scene.states.iter().any(|one| one == state)) && self.state.as_deref() != Some(state) {
            self.state = Some(state.to_string());
            cx.notify();
        }
    }

    /// The ids of the states the scene declares, in the order it writes them.
    pub fn declared(&self) -> Vec<String> {
        self.scene.as_ref().map(|scene| scene.states.clone()).unwrap_or_default()
    }

    pub fn title(&self) -> String {
        self.scene.as_ref().map(|scene| scene.title.clone()).ok().filter(|title| !title.is_empty()).unwrap_or_else(|| self.source.scene.clone())
    }

    pub fn source(&self) -> &Source {
        &self.source
    }

    pub fn state(&self) -> Option<&str> {
        self.state.as_deref()
    }

    pub fn trouble(&self) -> &[String] {
        &self.trouble
    }

    /// How tall the scene was laid out at the last frame, in points, however much of it the window showed.
    pub fn scene_height(&self) -> Option<f32> {
        self.scroll.bounds_for_item(0).map(|bounds| f32::from(bounds.size.height))
    }

    /// The head: a band tinted in the accent naming it a Prototype, with its title, the hint where it has views to press, and Open
    /// tab and Pop out; under it a tile for each view, its name over what it shows, with the one drawn marked.
    fn head(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let accent = look.color(token::ACCENT);
        let views: Vec<markup::View> = self.scene.as_ref().map(|scene| scene.views.clone()).unwrap_or_default();
        let several = views.len() > 1 && views.len() <= MOST_TILES;
        let menu = (views.len() > MOST_TILES).then(|| self.views_button(&views, cx));
        let tiles: Vec<_> = if several { views.into_iter().map(|view| self.tile(view, cx)).collect() } else { Vec::new() };
        let open = (self.home == Home::Sheet).then(|| {
            labelled(
                parts::button::button(look, "prototype-open-tab", Kind::Secondary, Some("app-window"), "Open tab", false)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PrototypeEvent::OpenTab))),
                Role::Button,
                "Open tab",
            )
        });
        let pop = (self.home != Home::Window).then(|| {
            labelled(
                parts::button::button(look, "prototype-pop-out", Kind::Secondary, Some("maximize-2"), "Pop out", false)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PrototypeEvent::PopOut))),
                Role::Button,
                "Pop out",
            )
        });
        let hint = several.then(|| {
            div().flex_none().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_SUBTLE)).child(HINT)
        });
        let band = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_2))
            .bg(accent.opacity(0.1))
            .child(labelled(chip(look, "prototype-chip", accent, Some("app-window"), LABEL), Role::Label, LABEL))
            .child(div().flex_1().min_w_0().truncate().child(labelled(parts::text::text(look, "prototype-title", TextStyle::Heading, self.title()), Role::Heading, self.title())))
            .children(hint)
            .children(menu)
            .children(open)
            .children(pop);
        let row = several.then(|| {
            labelled(
                div()
                    .id("prototype-views")
                    .flex_none()
                    .flex()
                    .gap(look.length(token::SPACE_2))
                    .px(look.length(token::SPACE_4))
                    .py(look.length(token::SPACE_2))
                    .border_b(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_SUBTLE))
                    .children(tiles),
                Role::Group,
                "Views",
            )
        });
        div().flex_none().flex().flex_col().child(band).children(row)
    }

    /// The View menu's button, naming the view drawn: a press, Enter or Space opens the list.
    fn views_button(&self, views: &[markup::View], cx: &Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let shown = views.iter().find(|view| self.state.as_deref() == Some(view.id.as_str())).map_or_else(String::new, |view| view.title.clone());
        let said = format!("View: {shown}");
        let at = Rc::clone(&self.menu_at);
        labelled(
            parts::button::button(look, "prototype-views", Kind::Secondary, None, said.clone(), false)
                .track_focus(&self.menu_key)
                .child(parts::glyph("chevron-down", look.length(token::SPACE_3), look.color(token::FG_MUTED)))
                .child(canvas(move |bounds, _, _| at.set(Some(bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
                .relative()
                .on_click(cx.listener(|this, _, window, cx| this.open_views(window, cx)))
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space" | "down") && !event.keystroke.modifiers.modified() {
                        this.open_views(window, cx);
                        cx.stop_propagation();
                    }
                })),
            Role::Button,
            said,
        )
    }

    /// The View menu: each view by its title, what it shows under it, the one drawn ticked. Picking one draws it.
    pub fn open_views(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            return;
        }
        let views: Vec<markup::View> = self.scene.as_ref().map(|scene| scene.views.clone()).unwrap_or_default();
        let entries = views
            .iter()
            .map(|view| {
                let row = Row::new(crate::titlebar::id_of(format!("view:{}", view.id)), view.title.clone()).ticked(self.state.as_deref() == Some(view.id.as_str()));
                Entry::Row(match &view.says {
                    Some(says) => row.under(says.clone()),
                    None => row,
                })
            })
            .collect();
        let at = self.menu_at.get().map_or_else(|| window.mouse_position(), crate::dropdown::under);
        let dropdown = cx.new(|cx| Dropdown::new("Views", entries, at, Anchor::TopRight, true, cx));
        let picked = cx.subscribe_in(&dropdown, window, |this, _, picked: &Picked, window, cx| {
            let Picked::Entry { id, .. } = picked;
            this.menu = None;
            if let Some(state) = id.strip_prefix("view:") {
                let state = state.to_string();
                this.go(&state, cx);
            }
            window.focus(&this.menu_key, cx);
            cx.notify();
        });
        let dismissed = cx.subscribe_in(&dropdown, window, |this, _, _: &DismissEvent, window, cx| {
            this.menu = None;
            window.focus(&this.menu_key, cx);
            cx.notify();
        });
        let keys = dropdown.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.menu = Some((dropdown, [picked, dismissed]));
        cx.notify();
    }

    /// One view's tile: a press, Enter or Space draws it.
    fn tile(&self, view: markup::View, cx: &Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let current = self.state.as_deref() == Some(view.id.as_str());
        let accent = look.color(token::ACCENT);
        let (target, keyed) = (view.id.clone(), view.id.clone());
        let says = view.says.clone().map(|says| {
            div().truncate().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child(says)
        });
        let named = match (&view.says, current) {
            (Some(says), true) => format!("{}, shown. {says}", view.title),
            (Some(says), false) => format!("{}. {says}", view.title),
            (None, true) => format!("{}, shown", view.title),
            (None, false) => view.title.clone(),
        };
        labelled(
            div()
                .id(SharedString::from(format!("state-{}", view.id)))
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1) / 2.)
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(if current { accent } else { look.color(token::BORDER_DEFAULT) })
                .when(current, |tile| tile.bg(accent.opacity(0.1)))
                .when(!current, |tile| tile.hover(|tile| tile.bg(look.color(token::BG_HOVER))))
                .cursor_pointer()
                .focusable()
                .tab_stop(true)
                .focus_visible(|tile| tile.border_color(look.color(token::EDGE_FOCUS)))
                .when_some(view.says.clone(), |tile, says| tile.tooltip(tip(says)))
                .on_click(cx.listener(move |this, _, _, cx| this.go(&target, cx)))
                .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") && !event.keystroke.modifiers.modified() {
                        this.go(&keyed, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(
                    div()
                        .truncate()
                        .text_size(look.length(token::TEXT_SM))
                        .line_height(look.length(token::LEADING_SM))
                        .font_weight(gpui::FontWeight(look.number(token::WEIGHT_MEDIUM)))
                        .text_color(look.color(token::FG_DEFAULT))
                        .child(view.title.clone()),
                )
                .children(says),
            Role::Button,
            named,
        )
    }

    /// What went wrong, a line each, in the danger tint with its hairline.
    fn trouble_line(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        if self.trouble.is_empty() {
            return None;
        }
        let look = cx.look();
        let ink = Tone::Danger.ink(look);
        let lines: Vec<_> = self
            .trouble
            .iter()
            .map(|line| {
                div()
                    .flex()
                    .items_start()
                    .gap(look.length(token::SPACE_2))
                    .child(parts::glyph("triangle-alert", look.length(token::SPACE_4), ink))
                    .child(div().min_w_0().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(line.clone()))
            })
            .collect();
        Some(labelled(
            div()
                .id("prototype-trouble")
                .flex_none()
                .max_h(look.length(token::SPACE_12) * 4.)
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .mx(look.length(token::SPACE_4))
                .mt(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(ink.opacity(0.4))
                .bg(ink.opacity(0.1))
                .children(lines),
            Role::Alert,
            self.trouble.join(". "),
        ))
    }
}

impl Focusable for PrototypeView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for PrototypeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let body = match &self.scene {
            Ok(scene) => draw::draw(look, scene, &self.fixtures, self.state.as_deref().unwrap_or_default(), cx.entity().downgrade()).0,
            Err(_) => div().into_any_element(),
        };
        let shot = self.home == Home::Shot;
        let head = (!shot).then(|| self.head(cx));
        let trouble = if shot { None } else { self.trouble_line(cx) };
        let look = cx.look();
        let drawn = Rc::clone(&self.drawn);
        let root = div()
            .id("prototype")
            .track_focus(&self.focus)
            .when(self.home != Home::Window, |view| {
                view.key_context("prototype").on_action(cx.listener(|_, act: &crate::keymap::Act, _, cx| {
                    if act.is("prototype_pop_out") {
                        cx.emit(PrototypeEvent::PopOut);
                    } else {
                        cx.propagate();
                    }
                }))
            })
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(look.color(token::BG_BASE))
            // The frame: a full hairline in the accent marks where the build he approves ends and the Job's own words begin.
            .when(!shot, |root| root.overflow_hidden().rounded(look.length(token::RADIUS_MD)).border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::ACCENT)))
            .children(head)
            .children(trouble)
            .child(div().id("prototype-scene").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.scroll).child(body))
            .child(canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
            .children(self.menu.as_ref().map(|(menu, _)| menu.clone()));
        if shot {
            return root.into_any_element();
        }
        labelled(root, Role::Group, LABEL).into_any_element()
    }
}
