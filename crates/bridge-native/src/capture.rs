//! Capture: the screen under a crosshair, as Electron's walk capture (`StudioCapture`) and its dev
//! annotation layer draw it. **One capture, two homes**: the walk window arms it over a walk's
//! screen, and the annotation layer (`annotate.rs`) arms it over the app. The element under the
//! pointer is outlined with its name; a press holds it, and a drag holds the box drawn instead, for
//! a spot that is not one element. The note is written in a card against what was held. Each goes
//! with a picture of the whole window, its area outlined and numbered by its place among the notes
//! sent, as Electron burns them (`burn.ts`).
//!
//! [`Capture`] is the entity both mount over their screen. It reads the labelled elements the
//! window drew (`labels.rs`), holds the pointer, takes the picture and writes the note, and tells its
//! home through [`CaptureEvent`] when a note is written or the person puts it away. What a note is
//! then, a held note for Send notes or a pin for a Job, is the home's.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    anchored, deferred, div, Anchor, point, prelude::*, Bounds, Context, CursorStyle, Entity, EventEmitter, ExternalPaths, FocusHandle,
    Focusable, MouseButton, Pixels, Point, Role, SharedString, Subscription, Task, Window,
};
use gpui_component::input::{Enter, InputEvent, Textarea, TextareaState};

use crate::annotate::tools::{self, Tools};
use crate::labels::{holds, labelled, Drawn, LabelBook};
use crate::look::{token, ActiveLook};
use crate::page_note::{self, Aim, PageHeld};
use crate::walk::bar::{button, Weight};

/// Below this, in each direction, a press that moved is still a press and not a box.
pub const SLOP: f32 = 4.;

/// What a note is written on.
#[derive(Clone, Debug)]
pub enum Held {
    Element(Drawn),
    Region(Bounds<Pixels>),
    /// The whole window, with the screen it was on: no element, so no outline and no pin.
    Window { bounds: Bounds<Pixels>, screen: Option<SharedString> },
    /// A part of a Job's page, read by the page's own layer: its box in the window, and what it is.
    Page(PageHeld),
}

impl Held {
    pub fn bounds(&self) -> Bounds<Pixels> {
        match self {
            Held::Element(drawn) => drawn.bounds,
            Held::Region(bounds) => *bounds,
            Held::Window { bounds, .. } => *bounds,
            Held::Page(page) => page.bounds,
        }
    }

    /// The words the card heads with, and the note's place carries: where the element is, and its
    /// role and name, or that it is a box.
    pub fn said(&self) -> SharedString {
        match self {
            Held::Element(drawn) => match place(drawn) {
                Some(place) => format!("{place} › {}", named(drawn)).into(),
                None => named(drawn),
            },
            Held::Region(_) => "A box you drew".into(),
            Held::Window { screen, .. } => format!("Whole window · {}", screen.as_deref().unwrap_or("no screen marked")).into(),
            Held::Page(page) => page.said.clone(),
        }
    }
}

/// An element's role and name, as the pointer's badge says it.
pub fn named(drawn: &Drawn) -> SharedString {
    match role_word(drawn.role) {
        Some(role) => format!("{role} · {}", drawn.name).into(),
        None => drawn.name.clone(),
    }
}

/// The elements an element is drawn in, as "Settings › Workflows": the three nearest, each cut short.
fn place(drawn: &Drawn) -> Option<String> {
    const LONGEST: usize = 40;
    let mut names: Vec<String> = Vec::new();
    for name in &drawn.path {
        let name = name.trim();
        let name = match name.char_indices().nth(LONGEST) {
            Some((cut, _)) => format!("{}…", name[..cut].trim_end()),
            None => name.to_string(),
        };
        if !name.is_empty() && *name != *drawn.name && names.last() != Some(&name) {
            names.push(name);
        }
    }
    let nearest = &names[names.len().saturating_sub(3)..];
    (!nearest.is_empty()).then(|| nearest.join(" › "))
}

/// A role in the words a walk step uses for it.
pub fn role_word(role: Role) -> Option<&'static str> {
    Some(match role {
        Role::Button => "Button",
        Role::Row => "Row",
        Role::List => "List",
        Role::ListItem => "List item",
        Role::Heading => "Heading",
        Role::TextInput | Role::SearchInput => "Field",
        Role::Toolbar => "Toolbar",
        Role::Status => "Status",
        Role::Link => "Link",
        Role::Menu => "Menu",
        Role::MenuItem | Role::MenuItemCheckBox => "Menu item",
        Role::Image => "Mark",
        Role::Dialog => "Dialog",
        Role::ListBox => "List",
        Role::ListBoxOption => "Option",
        Role::RadioGroup => "Choices",
        Role::RadioButton => "Choice",
        Role::Tab => "Tab",
        Role::TabList => "Tabs",
        Role::Group => "Group",
        _ => return None,
    })
}

/// The labelled element of `drawn` under `at` and inside `within`: of those painted on top, the
/// smallest that holds the point, so a row wins over its list and an overlay over the screen it covers.
pub fn element_at(drawn: &[Drawn], at: Point<Pixels>, within: Bounds<Pixels>) -> Option<Drawn> {
    let under: Vec<usize> = (0..drawn.len()).filter(|&one| drawn[one].shown.contains(&at)).collect();
    // Painted later and not drawn in it: something over it, such as an overlay or a menu.
    let covered = |one: usize| under.iter().any(|&over| drawn[over].painted > drawn[one].painted && !holds(drawn, one, over));
    under
        .iter()
        .copied()
        .filter(|&one| !drawn[one].name.is_empty() && within.contains(&drawn[one].bounds.center()) && !covered(one))
        .min_by(|&a, &b| area(drawn[a].bounds).total_cmp(&area(drawn[b].bounds)))
        .map(|one| drawn[one].clone())
}

fn area(bounds: Bounds<Pixels>) -> f32 {
    f32::from(bounds.size.width) * f32::from(bounds.size.height)
}

/// The box from `from` to `to`, whichever way it was dragged, or `None` for a press that barely moved.
pub fn region(from: Point<Pixels>, to: Point<Pixels>) -> Option<Bounds<Pixels>> {
    let (x, y) = ((f32::from(to.x) - f32::from(from.x)).abs(), (f32::from(to.y) - f32::from(from.y)).abs());
    if x < SLOP && y < SLOP {
        return None;
    }
    let origin = Point { x: from.x.min(to.x), y: from.y.min(to.y) };
    Some(Bounds { origin, size: gpui::size(gpui::px(x), gpui::px(y)) })
}

/// Digits three wide and five tall, a row to a `u8`, for the number burned beside a ring.
const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b010, 0b010, 0b010],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

/// The window's picture with `ring` outlined in `ink` and `number` in a pill at its top left, as a
/// PNG in base64. `scale` is the window's pixels per point.
pub fn ringed(picture: &image::RgbaImage, ring: Bounds<Pixels>, scale: f32, number: usize, ink: [u8; 4], on_ink: [u8; 4]) -> Option<String> {
    ringed_all(picture, &[(ring, number)], scale, ink, on_ink)
}

/// The window's picture with every one of `rings` outlined and numbered, as one PNG in base64: the notes taken
/// on a window share it, so a batch sends the window once. A later ring is drawn over an earlier one.
pub fn ringed_all(picture: &image::RgbaImage, rings: &[(Bounds<Pixels>, usize)], scale: f32, ink: [u8; 4], on_ink: [u8; 4]) -> Option<String> {
    let mut out = picture.clone();
    let (width, height) = (out.width() as i64, out.height() as i64);
    let mut fill = |x0: i64, y0: i64, x1: i64, y1: i64, color: [u8; 4]| {
        for y in y0.max(0)..y1.min(height) {
            for x in x0.max(0)..x1.min(width) {
                out.put_pixel(x as u32, y as u32, image::Rgba(color));
            }
        }
    };
    let at = |value: Pixels| (f32::from(value) * scale).round() as i64;
    for (ring, number) in rings.iter().copied() {
        let (x0, y0) = (at(ring.origin.x), at(ring.origin.y));
        let (x1, y1) = (x0 + at(ring.size.width), y0 + at(ring.size.height));
        let edge = (2. * scale).round().max(1.) as i64;
        fill(x0, y0, x1, y0 + edge, ink);
        fill(x0, y1 - edge, x1, y1, ink);
        fill(x0, y0, x0 + edge, y1, ink);
        fill(x1 - edge, y0, x1, y1, ink);
        // The pill: each digit cell `dot` wide, padded by two cells, above the ring where it fits.
        let digits: Vec<usize> = number.to_string().bytes().map(|digit| (digit - b'0') as usize).collect();
        let dot = (3. * scale).round().max(1.) as i64;
        let (pill_w, pill_h) = (dot * (4 * digits.len() as i64 + 3), dot * 9);
        let top = if y0 - pill_h >= 0 { y0 - pill_h } else { y0 };
        fill(x0, top, x0 + pill_w, top + pill_h, ink);
        for (place, digit) in digits.iter().enumerate() {
            for (row, bits) in DIGITS[*digit].iter().enumerate() {
                for column in 0..3 {
                    if bits & (0b100 >> column) != 0 {
                        let x = x0 + dot * (2 + 4 * place as i64 + column);
                        let y = top + dot * (2 + row as i64);
                        fill(x, y, x + dot, y + dot, on_ink);
                    }
                }
            }
        }
    }
    let mut png = std::io::Cursor::new(Vec::new());
    out.write_to(&mut png, image::ImageFormat::Png).ok()?;
    use base64::Engine as _;
    Some(base64::engine::general_purpose::STANDARD.encode(png.into_inner()))
}

/// The card's words, which differ between homes: a walk sends a note on to Send notes, the layer
/// saves it as a pin.
#[derive(Clone, Copy)]
pub struct Words {
    /// The card's confirming button.
    pub save: &'static str,
    /// A band over the card's path, with its crosshair: the layer's `New note`. A walk has none.
    pub band: Option<&'static str>,
    /// The card's own name, for VoiceOver and the walk's aim.
    pub card: &'static str,
    /// The layer's card carries the tools and the pictures; a walk's does not.
    pub tools: bool,
    /// The layer reaches into a Job's page under the pointer and holds it still while it is armed; a walk's does not.
    pub pages: bool,
}

/// A note written on what was held.
pub struct Noted {
    pub said: String,
    pub held: Held,
    /// The window drawn with nothing of Capture's over it, and its pixels per point.
    pub picture: Option<(Arc<image::RgbaImage>, f32)>,
    /// The card's tools, with the changes and pictures that stand in them.
    pub tools: Option<Entity<Tools>>,
    /// The url of the Job's page a box was drawn over, or the prototype a part or box is on, and that Job: a part of a page carries its own (`Held::Page`).
    pub address: Option<(String, SharedString)>,
}

pub enum CaptureEvent {
    Noted(Noted),
    /// Esc, or Cancel: the person put it away.
    Closed,
    /// Esc with nothing held or being drawn: the key is not Capture's, and goes on to what had the keys before.
    Passed,
}

impl EventEmitter<CaptureEvent> for Capture {}

/// Capture while it is armed: what the pointer is over, a box being dragged, and once a press
/// lets go, what is held, its picture and the note being written on it.
pub struct Capture {
    /// Where aim and a box may hold: the screen's own area, kept by whoever mounts this.
    within: Rc<Cell<Option<Bounds<Pixels>>>>,
    words: Words,
    /// The place the card's words are kept for, so a card put away and opened again finds them.
    keep: Option<String>,
    hover: Option<Drawn>,
    /// What the pointer is over in a Job's page, as the page's own layer answered (`aim_page`).
    hover_page: Option<Aim>,
    /// Where the pointer last was over a page and has not been asked of yet, and the asking while one is.
    aim_at: Option<Point<Pixels>>,
    aiming: Option<Task<()>>,
    /// A press on a page, until the page has answered what is under it.
    holding: Option<Task<()>>,
    /// The page a box was drawn over, and its Job.
    address: Option<(String, SharedString)>,
    /// The Job's pages, held still while this is armed.
    freeze: page_note::Freeze,
    from: Option<Point<Pixels>>,
    to: Option<Point<Pixels>>,
    held: Option<Held>,
    /// The frame drawn for the picture: nothing of Capture's over the screen.
    clean: bool,
    picture: Option<(Arc<image::RgbaImage>, f32)>,
    note: Option<(Entity<TextareaState>, Subscription)>,
    tools: Option<Entity<Tools>>,
    /// ⌘V reads a picture off the clipboard before the field sees it, while the card is up.
    paste: Option<Subscription>,
    focus: FocusHandle,
}

impl Focusable for Capture {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Capture {
    pub fn new(within: Rc<Cell<Option<Bounds<Pixels>>>>, words: Words, keep: Option<String>, cx: &mut Context<Self>) -> Self {
        // Armed, the Job's pages hold still as their pictures, and go live again when this is put away.
        let freeze = if words.pages { page_note::Freeze::new(cx) } else { page_note::Freeze::default() };
        cx.on_release(|this, cx| this.freeze.thaw(cx)).detach();
        Capture {
            within,
            words,
            keep,
            hover: None,
            hover_page: None,
            aim_at: None,
            aiming: None,
            holding: None,
            address: None,
            freeze,
            from: None,
            to: None,
            held: None,
            clean: false,
            picture: None,
            note: None,
            tools: None,
            paste: None,
            focus: cx.focus_handle(),
        }
    }

    /// The card's tools, while the card is up.
    pub fn tools(&self) -> Option<Entity<Tools>> {
        self.tools.clone()
    }

    /// A note on the whole window (⌥⌘S): the window as it stands is the picture, and the card opens
    /// for what he says. A note half written is not thrown away for it.
    pub fn whole_window(&mut self, screen: Option<SharedString>, cx: &mut Context<Self>) {
        if self.held.is_some() {
            return;
        }
        let Some(bounds) = self.within.get() else { return };
        self.hover = None;
        self.from = None;
        self.to = None;
        self.held = Some(Held::Window { bounds, screen });
        self.clean = true;
        cx.notify();
    }

    /// A note on the element under `at`, as a press on it would begin one: what a point menu's Report asks.
    pub fn element_at_point(&mut self, at: Point<Pixels>, window: &Window, cx: &mut Context<Self>) {
        if self.held.is_some() {
            return;
        }
        let drawn = cx.try_global::<LabelBook>().map(|book| book.drawn(window.window_handle().window_id()).to_vec()).unwrap_or_default();
        let Some(found) = self.within.get().and_then(|within| element_at(&drawn, at, within)) else { return };
        self.hover = None;
        self.from = None;
        self.to = None;
        self.held = Some(Held::Element(found));
        self.clean = true;
        cx.notify();
    }

    fn pointer_moved(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.held.is_some() {
            return;
        }
        if self.from.is_some() {
            self.to = Some(at);
        } else if self.words.pages && page_note::page_at(at, cx).is_some() {
            // Over a Job's page the page's own part is aimed at, which the page answers when it can.
            self.hover = None;
            self.aim_at = Some(at);
            self.aim_page(cx);
        } else {
            self.aim_at = None;
            self.hover_page = None;
            let drawn = cx.try_global::<LabelBook>().map(|book| book.drawn(window.window_handle().window_id()).to_vec()).unwrap_or_default();
            self.hover = self.within.get().and_then(|within| element_at(&drawn, at, within));
        }
        cx.notify();
    }

    /// Asks the page what is at the pointer, one ask at a time and the latest place last, as Classic's pane aims
    /// (`JobBrowserPane.tsx`: `aiming.busy`).
    fn aim_page(&mut self, cx: &mut Context<Self>) {
        if self.aiming.is_some() {
            return;
        }
        self.aiming = Some(cx.spawn(async move |this, cx| loop {
            let step = this
                .update(cx, |this, cx| match this.aim_at.take() {
                    None => {
                        this.aiming = None;
                        None
                    }
                    Some(at) => Some(page_note::page_at(at, cx).map(|over| (at, over.address(cx), over))),
                })
                .ok()
                .flatten();
            let Some(step) = step else { break };
            let Some((at, address, over)) = step else {
                if this.update(cx, |this, cx| {
                    this.hover_page = None;
                    cx.notify();
                })
                .is_err()
                {
                    break;
                }
                continue;
            };
            let aim = page_note::read_at(&over, at, false, cx).await.and_then(|answer| over.aim(&answer, &address));
            let kept = this.update(cx, |this, cx| {
                if this.held.is_none() && this.aim_at.is_none_or(|next| page_note::page_at(next, cx).is_some()) {
                    this.hover_page = aim;
                    cx.notify();
                }
            });
            if kept.is_err() {
                break;
            }
        }));
    }

    /// A press on a page: the part under it is read, and held once the page has answered. A page that answers nothing leaves the
    /// press to what the screen labels there, the page's own region.
    fn hold_page(&mut self, at: Point<Pixels>, over: page_note::Over, window: &mut Window, cx: &mut Context<Self>) {
        let address = over.address(cx);
        self.holding = Some(cx.spawn_in(window, async move |this, cx| {
            let held = page_note::read_at(&over, at, true, cx).await.and_then(|answer| over.held(&answer, address));
            let _ = this.update_in(cx, |this, window, cx| match held {
                Some(held) => this.begin_note(Held::Page(held), cx),
                None => {
                    let drawn = cx.try_global::<LabelBook>().map(|book| book.drawn(window.window_handle().window_id()).to_vec()).unwrap_or_default();
                    if let Some(found) = this.within.get().and_then(|within| element_at(&drawn, at, within)) {
                        this.begin_note(Held::Element(found), cx);
                    }
                }
            });
        }));
        cx.notify();
    }

    /// What was pressed is held: a note with nothing on it gives way to it, and the window draws once with nothing of Capture's
    /// over the screen, which is the note's picture.
    fn begin_note(&mut self, held: Held, cx: &mut Context<Self>) {
        self.note = None;
        self.tools = None;
        self.paste = None;
        self.hover_page = None;
        self.held = Some(held);
        self.clean = true;
        cx.notify();
    }

    /// Whether the person has put anything on the note: words, a change or a picture. A stray press does
    /// not throw that away, while a note with nothing on it moves to what is pressed next.
    fn begun(&self, cx: &gpui::App) -> bool {
        let words = self.note.as_ref().is_some_and(|(input, _)| !input.read(cx).value().trim().is_empty());
        let tools = self.tools.as_ref().is_some_and(|tools| {
            let tools = tools.read(cx);
            !tools.changes().is_empty() || !tools.examples().is_empty()
        });
        words || tools
    }

    fn pressed(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if self.held.is_some() && self.begun(cx) {
            return;
        }
        self.from = Some(at);
        self.to = Some(at);
        cx.notify();
    }

    /// A press lets go: a box if it was dragged, else the element under it. The window draws once
    /// with nothing of Capture's over the screen, and that frame is the note's picture.
    fn released(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.held.is_some() && self.begun(cx) {
            self.from = None;
            self.to = None;
            cx.notify();
            return;
        }
        let from = self.from.take().unwrap_or(at);
        self.to = None;
        let boxed = region(from, at);
        if boxed.is_none() && self.words.pages {
            if let Some(over) = page_note::page_at(at, cx) {
                self.hold_page(at, over, window, cx);
                return;
            }
        }
        self.address = boxed.and_then(|_| self.words.pages.then(|| page_note::page_at(from, cx)).flatten()).map(|over| (over.address(cx), over.job.clone()));
        // A press holds what is under it, which is what the last move aimed at when a pointer made both.
        let under = |this: &mut Self| {
            let drawn = cx.try_global::<LabelBook>().map(|book| book.drawn(window.window_handle().window_id()).to_vec()).unwrap_or_default();
            let under = this.within.get().and_then(|within| element_at(&drawn, at, within));
            this.hover.take().filter(|_| under.is_none()).or(under)
        };
        let held = boxed.map(Held::Region).or_else(|| under(self).map(Held::Element));
        let Some(held) = held else {
            cx.notify();
            return;
        };
        // A note with nothing on it gives way to what was pressed.
        self.note = None;
        self.tools = None;
        self.paste = None;
        self.held = Some(held);
        self.clean = true;
        cx.notify();
    }

    fn pictured(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let scale = window.scale_factor();
        self.picture = window.render_to_image().ok().map(|picture| (Arc::new(picture), scale));
        self.clean = false;
        let kept = self.keep.as_deref().and_then(|key| crate::drafts::kept(key, cx));
        let placeholder = "What should change here";
        let input = cx.new(|cx| {
            let mut state = TextareaState::new(window, cx).auto_grow(3, 8).placeholder(placeholder);
            if let Some(kept) = &kept {
                state.set_value(kept.clone(), window, cx);
            }
            state
        });
        let keep = self.keep.clone();
        let watch = cx.subscribe_in(&input, window, move |_, input, event: &InputEvent, _, cx| {
            if let (InputEvent::Change, Some(key)) = (event, &keep) {
                crate::drafts::keep(key, input.read(cx).value().as_ref(), cx);
            }
        });
        input.update(cx, |input, cx| input.focus(window, cx));
        self.note = Some((input, watch));
        self.tools = self.words.tools.then(|| self.held.as_ref().map(tools::scope_of)).flatten().map(|scope| cx.new(|_| Tools::new(scope)));
        if self.tools.is_some() {
            let me = cx.entity().downgrade();
            self.paste = Some(cx.intercept_keystrokes(move |event, window, cx| {
                let key = &event.keystroke;
                if key.key != "v" || !key.modifiers.platform || key.modifiers.alt || key.modifiers.shift {
                    return;
                }
                let Some(me) = me.upgrade() else { return };
                let taken = me.update(cx, |this, cx| {
                    this.focus.contains_focused(window, cx) && this.tools.clone().is_some_and(|tools| tools.update(cx, |tools, cx| tools.paste(cx)))
                });
                if taken {
                    cx.stop_propagation();
                }
            }));
        }
        cx.notify();
    }

    /// The card's words are the note. Nothing is written for blank words.
    fn write(&mut self, said: String, window: &mut Window, cx: &mut Context<Self>) {
        if said.trim().is_empty() {
            return;
        }
        let Some(held) = self.held.take() else { return };
        if let Some(key) = &self.keep {
            crate::drafts::clear(key, cx);
        }
        let picture = self.picture.take();
        self.paste = None;
        let tools = self.tools.take();
        let address = match &held {
            Held::Region(_) => self.address.take(),
            _ => None,
        };
        // A part of a prototype, or a box over one, goes to the prototype's own Job, wherever it is drawn.
        let address = address.or_else(|| match &held {
            Held::Element(_) | Held::Region(_) => crate::prototype::prototype_at(window.window_handle().window_id(), held.bounds().center(), cx)
                .map(|(job, scene)| (format!("armada://native/prototype/{scene}"), job)),
            _ => None,
        });
        cx.emit(CaptureEvent::Noted(Noted { said, held, picture, tools, address }));
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.paste = None;
        cx.emit(CaptureEvent::Closed);
    }
}

impl gpui::Render for Capture {
    /// What Capture draws over the screen: a crosshair cover that takes the pointer, the outline
    /// and name of what it is over or the box being dragged, and the note card on what is held.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let root = div()
            .id("capture")
            .key_context("capture")
            .track_focus(&self.focus)
            // The field would keep Esc for itself.
            .capture_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    if this.held.is_none() && this.from.is_none() {
                        cx.emit(CaptureEvent::Passed);
                    } else {
                        this.close(cx);
                    }
                }
            }))
            .absolute()
            .inset_0();
        let Some(within) = self.within.get() else { return root };
        let edge = look.length(token::FOCUS_RING_WIDTH);
        let outline = |bounds: Bounds<Pixels>| {
            div()
                .absolute()
                .left(bounds.origin.x)
                .top(bounds.origin.y)
                .w(bounds.size.width)
                .h(bounds.size.height)
                .border(edge)
                .border_color(look.color(token::ACCENT))
                .bg(look.color(token::ACCENT).opacity(0.08))
        };
        if self.clean {
            // This frame has nothing of Capture's over the screen: once it is drawn it is the picture.
            let this = cx.entity().downgrade();
            window.defer(cx, move |window, cx| {
                let _ = this.update(cx, |this, cx| {
                    if this.clean {
                        this.pictured(window, cx);
                    }
                });
            });
            return root;
        }
        let mut layer = root;
        // The cover takes the pointer while a note is held too, so a press outside it never reaches the screen.
        layer = layer.child(
            div()
                .id("capture-cover")
                .absolute()
                .left(within.origin.x)
                .top(within.origin.y)
                .w(within.size.width)
                .h(within.size.height)
                .cursor(CursorStyle::Crosshair)
                .occlude()
                .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, window, cx| this.pointer_moved(event.position, window, cx)))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| this.pressed(event.position, cx)))
                .on_mouse_up(MouseButton::Left, cx.listener(|this, event: &gpui::MouseUpEvent, window, cx| this.released(event.position, window, cx))),
        );
        let dragged = self.from.zip(self.to).and_then(|(from, to)| region(from, to));
        if let Some(bounds) = dragged {
            layer = layer.child(outline(bounds));
        } else if let Some((hover_bounds, name)) = self
            .hover
            .as_ref()
            .map(|hover| (hover.bounds, named(hover)))
            .or_else(|| self.hover_page.as_ref().map(|aim| (aim.bounds, aim.said.clone())))
            .filter(|_| self.held.is_none())
        {
            layer = layer.child(outline(hover_bounds)).child(
                div()
                    .absolute()
                    .left(hover_bounds.origin.x)
                    .top(hover_bounds.origin.y - look.length(token::H_BADGE) - edge)
                    .h(look.length(token::H_BADGE))
                    .px(look.length(token::SPACE_2))
                    .flex()
                    .items_center()
                    .rounded(look.length(token::RADIUS_SM))
                    .bg(look.color(token::ACCENT))
                    .text_size(look.length(token::TEXT_2XS))
                    .text_color(look.color(token::TEXT_ON_ACCENT))
                    .child(name),
            );
        }
        if let Some(held) = &self.held {
            let bounds = held.bounds();
            let whole = matches!(held, Held::Window { .. });
            if !whole {
                layer = layer.child(outline(bounds));
            }
            if let Some((input, _)) = &self.note {
                let input = input.clone();
                let sent = input.clone();
                let gap = look.length(token::SPACE_2);
                let band = self.words.band.map(|band| {
                    div()
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .text_size(look.length(token::TEXT_XS))
                        .font_weight(gpui::FontWeight(look.number(token::WEIGHT_HEADING)))
                        .text_color(look.color(token::ACCENT))
                        .child(gpui::svg().path(crate::assets::icon_path("crosshair")).size(look.length(token::SPACE_3) + look.length(token::SPACE_1) / 2.).flex_none().text_color(look.color(token::ACCENT)))
                        .child(band)
                });
                let tools = self.tools.clone();
                let dropped = self.tools.clone();
                let card = div()
                    .id("capture-card")
                    .occlude()
                    .key_context("capture-note")
                    .w(look.length(token::SPACE_8) * 11.)
                    .max_h(window.viewport_size().height - gap * 2.)
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_3))
                    .p(look.length(token::SPACE_4))
                    .rounded(look.length(token::RADIUS_LG))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_DEFAULT))
                    .bg(look.color(token::BG_OVERLAY))
                    .shadow(look.shadows(token::SHADOW_OVERLAY))
                    .children(band)
                    .child(labelled(
                        div()
                            .id("capture-said")
                            .truncate()
                            .text_size(look.length(token::TEXT_2XS))
                            .line_height(look.length(token::LEADING_2XS))
                            .text_color(look.color(token::FG_MUTED))
                            .child(held.said()),
                        Role::Label,
                        held.said(),
                    ))
                    // The text-box key context, so typing here fires no list key; the walk window and the annotation layer share this note box.
                    .child(labelled(
                        div()
                            .id("capture-note")
                            .key_context(crate::keymap::TEXT_BOX)
                            // ⌘↩ writes the note, taken before the text area puts a line break in.
                            .capture_action(cx.listener(|this, action: &Enter, window, cx| {
                                let Some(said) = action.secondary.then(|| this.note.as_ref().map(|(input, _)| input.read(cx).value().trim().to_string())).flatten() else { return };
                                cx.stop_propagation();
                                this.write(said, window, cx);
                            }))
                            .child(Textarea::new(&input)),
                        Role::TextInput,
                        "Note",
                    ))
                    .children(tools)
                    .on_drop(move |paths: &ExternalPaths, _, cx| {
                        if let Some(tools) = &dropped {
                            tools::dropped(tools, paths, cx);
                        }
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(look.length(token::SPACE_2))
                            .child(button("capture-cancel", "Cancel", Some("esc"), Weight::Quiet, true, cx, cx.listener(|this, _, _, cx| this.close(cx))))
                            .child(button("capture-send", self.words.save, Some("⌘↵"), Weight::Primary, true, cx, cx.listener(move |this, _, window, cx| {
                                let said = sent.read(cx).value().to_string();
                                this.write(said, window, cx);
                            }))),
                    );
                layer = layer.child(placed(bounds, whole, under_title(window, cx), gap, look.length(token::SPACE_8) * 11., labelled(card, Role::Dialog, self.words.card)));
            }
        }
        layer
    }
}

/// The window's room for a card: the walk's room, or the window, under the app's title bar.
pub fn under_title(window: &Window, cx: &gpui::App) -> Bounds<Pixels> {
    let room = crate::room::of(window, cx);
    let title = cx.look().length(token::H_TITLE_BAR);
    Bounds { origin: point(room.origin.x, room.origin.y + title), size: gpui::size(room.size.width, (room.size.height - title).max(gpui::px(0.))) }
}

thread_local! {
    /// The note card's size as last drawn, so the next frame places all of it. One card shows at a time.
    static CARD_SIZE: std::cell::Cell<Option<gpui::Size<Pixels>>> = const { std::cell::Cell::new(None) };
}

/// A card put where all of it is on screen, inside `room` (the window under its title bar): under
/// what it is about, else over it, else on the side with more room; at the top of the window for a
/// note on the whole of it. It reads its own size as drawn, so a tall card never runs off an edge.
pub fn placed(bounds: Bounds<Pixels>, whole: bool, room: Bounds<Pixels>, gap: Pixels, width: Pixels, card: impl IntoElement) -> impl IntoElement {
    let size = CARD_SIZE.with(|cell| cell.get()).filter(|size| size.width == width).unwrap_or(gpui::size(width, width * 0.6));
    let at = spot(bounds, whole, room, size, gap);
    let measured = div().relative().child(card).child(
        gpui::canvas(
            move |drawn, window, _| {
                if CARD_SIZE.with(|cell| cell.replace(Some(drawn.size))) != Some(drawn.size) {
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0(),
    );
    deferred(anchored().anchor(Anchor::TopLeft).position(at).snap_to_window_with_margin(gap).child(measured)).with_priority(crate::annotate::OVER)
}

/// Where a card of `card` size goes for a target at `bounds`, its top-left corner, kept inside `room`
/// with `gap` to spare. Below the target if it fits there, else above, else on the side with more room;
/// its left edge on the target's, or its right edge on the target's when that runs past the room.
fn spot(bounds: Bounds<Pixels>, whole: bool, room: Bounds<Pixels>, card: gpui::Size<Pixels>, gap: Pixels) -> Point<Pixels> {
    let (top, bottom) = (room.origin.y + gap, room.origin.y + room.size.height - gap);
    let (left, right) = (room.origin.x + gap, room.origin.x + room.size.width - gap);
    let (x, y) = if whole {
        (bounds.origin.x + (bounds.size.width - card.width) / 2., bounds.origin.y.max(room.origin.y) + gap * 2.)
    } else {
        let under = bounds.origin.y + bounds.size.height + gap;
        let over = bounds.origin.y - gap - card.height;
        let y = if under + card.height <= bottom {
            under
        } else if over >= top {
            over
        } else if bottom - under >= bounds.origin.y - gap - top {
            bottom - card.height
        } else {
            top
        };
        let x = if bounds.origin.x + card.width <= right { bounds.origin.x } else { bounds.origin.x + bounds.size.width - card.width };
        (x, y)
    };
    // Clamped last, the top and left winning when the card is larger than the room.
    point(x.min(right - card.width).max(left), y.min(bottom - card.height).max(top))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    fn inside(at: Point<Pixels>, card: gpui::Size<Pixels>, room: Bounds<Pixels>, gap: Pixels) {
        assert!(at.x >= room.origin.x + gap && at.y >= room.origin.y + gap, "{at:?} past the room's top or left");
        assert!(at.x + card.width <= room.origin.x + room.size.width - gap, "{at:?} past the room's right");
        assert!(at.y + card.height <= room.origin.y + room.size.height - gap, "{at:?} past the room's bottom");
    }

    #[test]
    fn a_note_card_stays_whole_inside_the_window_for_a_target_at_any_edge_or_corner() {
        let card = size(px(352.), px(260.));
        let gap = px(8.);
        for (w, h) in [(820., 820.), (1400., 820.)] {
            let room = Bounds { origin: point(px(0.), px(44.)), size: size(px(w), px(h - 44.)) };
            let (right, bottom) = (w - 120., h - 60.);
            let targets = [
                (0., 44., 120., 60.),
                (right, 44., 120., 60.),
                (0., bottom, 120., 60.),
                (right, bottom, 120., 60.),
                (w / 2., 44., 120., 60.),
                (w / 2., bottom, 120., 60.),
                (0., h / 2., 120., 60.),
                (right, h / 2., 120., 60.),
                // A whole pane at the top right, as in his shot: no room above or below it.
                (w / 2., 44., w / 2., h - 44.),
            ];
            for (x, y, tw, th) in targets {
                let bounds = Bounds { origin: point(px(x), px(y)), size: size(px(tw), px(th)) };
                inside(spot(bounds, false, room, card, gap), card, room, gap);
            }
            inside(spot(Bounds { origin: point(px(0.), px(0.)), size: size(px(w), px(h)) }, true, room, card, gap), card, room, gap);
        }
    }

    #[test]
    fn a_note_card_goes_under_its_target_where_it_fits_else_over_it() {
        let card = size(px(300.), px(200.));
        let room = Bounds { origin: point(px(0.), px(44.)), size: size(px(1400.), px(776.)) };
        let high = Bounds { origin: point(px(100.), px(100.)), size: size(px(80.), px(30.)) };
        assert_eq!(spot(high, false, room, card, px(8.)), point(px(100.), px(138.)));
        let low = Bounds { origin: point(px(100.), px(700.)), size: size(px(80.), px(30.)) };
        assert_eq!(spot(low, false, room, card, px(8.)), point(px(100.), px(492.)));
        let right = Bounds { origin: point(px(1300.), px(100.)), size: size(px(80.), px(30.)) };
        assert_eq!(spot(right, false, room, card, px(8.)).x, px(1080.));
    }

    #[gpui::test]
    fn escape_with_nothing_held_goes_on_and_with_a_box_begun_puts_the_box_away(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let words = Words { save: "Save note", band: Some("New note"), card: "New note", tools: false, pages: false };
        let (capture, cx) = cx.add_window_view(|_, cx| Capture::new(Rc::new(Cell::new(None)), words, None, cx));
        let heard = Rc::new(std::cell::RefCell::new(Vec::new()));
        cx.update(|window, cx| {
            let into = Rc::clone(&heard);
            cx.subscribe(&capture, move |_, event: &CaptureEvent, _| {
                into.borrow_mut().push(match event {
                    CaptureEvent::Noted(_) => "noted",
                    CaptureEvent::Closed => "closed",
                    CaptureEvent::Passed => "passed",
                })
            })
            .detach();
            window.focus(&capture.read(cx).focus_handle(cx), cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        assert_eq!(*heard.borrow(), ["passed"], "nothing held: the key is the panel's under it, and the layer stays on");
        capture.update(cx, |capture, _| capture.from = Some(point(px(10.), px(10.))));
        cx.simulate_keystrokes("escape");
        assert_eq!(*heard.borrow(), ["passed", "closed"], "a box begun: Esc puts it away");
    }

    /// A Job's thread, and that Job's prototype under it while `shown`, as the review sheet draws one for another Job.
    struct Sheet {
        prototype: Entity<crate::prototype::PrototypeView>,
        shown: bool,
    }

    impl gpui::Render for Sheet {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let prototype = self.shown.then(|| div().flex_1().child(self.prototype.clone()));
            crate::labels::label_root(
                div().size_full().flex().flex_col().child(labelled(div().id("thread").h(px(100.)).w_full(), Role::Region, "Thread")).children(prototype),
            )
        }
    }

    #[gpui::test]
    fn a_note_on_a_prototype_part_goes_to_the_prototypes_own_job_and_names_the_part(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let markup = r#"<scene title="Needs"><state id="one"><card title="Need" data-part="Need card"><button data-part="Review button">Review</button></card></state></scene>"#;
        let source = crate::prototype::Source { scene: "needs-first.html".into(), markup: markup.into(), ..Default::default() };
        let (sheet, cx) = cx.add_window_view(move |_, cx| {
            let prototype = cx.new(|cx| {
                let mut view = crate::prototype::PrototypeView::new(source, crate::prototype::Home::Sheet, cx);
                view.set_job("job-spine-story".into());
                view
            });
            Sheet { prototype, shown: true }
        });
        let words = Words { save: "Save note", band: Some("New note"), card: "New note", tools: false, pages: false };
        let capture = cx.update(|_, cx| cx.new(|cx| Capture::new(Rc::new(Cell::new(None)), words, None, cx)));
        let heard: Rc<std::cell::RefCell<Vec<(SharedString, Option<(String, SharedString)>)>>> = Rc::default();
        cx.update(|_, cx| {
            let into = Rc::clone(&heard);
            cx.subscribe(&capture, move |_, event: &CaptureEvent, _| {
                if let CaptureEvent::Noted(noted) = event {
                    into.borrow_mut().push((noted.held.said(), noted.address.clone()));
                }
            })
            .detach();
        });
        cx.run_until_parked();
        let note_at = |cx: &mut gpui::VisualTestContext, role: Role, name: &str| {
            cx.update(|window, cx| {
                let at = cx.global::<LabelBook>().find(window.window_handle().window_id(), role, name).map(|drawn| drawn.bounds.center()).expect("drawn");
                let within = Bounds { origin: point(px(0.), px(0.)), size: window.viewport_size() };
                capture.update(cx, |capture, cx| {
                    capture.within.set(Some(within));
                    capture.element_at_point(at, window, cx);
                    capture.write("Make it lead".into(), window, cx);
                });
            });
        };
        note_at(cx, Role::Button, "Review button");
        let (said, address) = heard.borrow()[0].clone();
        assert!(said.ends_with("Review button"), "the note names the part by its data-part: {said}");
        assert_eq!(address, Some(("armada://native/prototype/needs-first.html".to_string(), SharedString::from("job-spine-story"))), "the prototype's own Job, not a pick");
        note_at(cx, Role::Region, "Thread");
        assert_eq!(heard.borrow()[1].1, None, "a note on the Job's own screen beside it names no Job");
        sheet.update(cx, |sheet, cx| {
            sheet.shown = false;
            cx.notify();
        });
        cx.run_until_parked();
        let gone = cx.update(|window, cx| crate::prototype::prototype_at(window.window_handle().window_id(), point(px(10.), px(300.)), cx));
        assert_eq!(gone, None, "a prototype no longer drawn takes no note");
    }

    fn drawn(name: &str, role: Role, x: f32, y: f32, w: f32, h: f32) -> Drawn {
        let bounds = Bounds { origin: point(px(x), px(y)), size: size(px(w), px(h)) };
        Drawn { role, name: name.to_string().into(), bounds, shown: bounds, radius: None, parent: None, path: Vec::new(), painted: 0 }
    }

    #[test]
    fn the_smallest_element_under_the_pointer_is_the_one_held() {
        let screen = Bounds { origin: point(px(0.), px(100.)), size: size(px(800.), px(600.)) };
        let all = vec![
            drawn("Jobs", Role::List, 10., 110., 300., 500.),
            drawn("Audit the docs index", Role::Row, 20., 200., 280., 36.),
            drawn("Walk", Role::Toolbar, 0., 0., 800., 88.),
        ];
        assert_eq!(element_at(&all, point(px(50.), px(210.)), screen).map(|one| one.name), Some("Audit the docs index".into()));
        assert_eq!(element_at(&all, point(px(50.), px(500.)), screen).map(|one| one.name), Some("Jobs".into()));
        // The walk bar is not the screen.
        assert!(element_at(&all, point(px(50.), px(40.)), screen).is_none());
    }

    #[test]
    fn an_overlay_painted_over_the_screen_covers_what_is_under_it_and_the_note_names_its_path() {
        let screen = Bounds { origin: point(px(0.), px(0.)), size: size(px(800.), px(600.)) };
        let at = |drawn: Drawn, parent: Option<usize>, path: &[&str], painted: usize| Drawn { parent, path: path.iter().map(|one| SharedString::from(*one)).collect(), painted, ..drawn };
        let all = vec![
            at(drawn("Jobs", Role::List, 0., 0., 300., 600.), None, &[], 1),
            at(drawn("Audit the docs index", Role::Row, 0., 100., 300., 36.), Some(0), &["Jobs"], 2),
            // The Settings overlay, drawn later and over both: its scrim has no name, its box does.
            at(drawn("", Role::Unknown, 0., 0., 800., 600.), None, &[], 3),
            at(drawn("Settings", Role::Dialog, 200., 50., 400., 500.), Some(2), &[], 4),
            at(drawn("Workflows", Role::Group, 220., 80., 360., 200.), Some(3), &["Settings"], 5),
            at(drawn("bug", Role::Button, 240., 100., 120., 30.), Some(4), &["Settings", "Workflows"], 6),
        ];
        let held = element_at(&all, point(px(250.), px(110.)), screen).expect("the button in the overlay");
        assert_eq!(held.name, SharedString::from("bug"));
        assert_eq!(Held::Element(held).said(), SharedString::from("Settings › Workflows › Button · bug"));
        // On the scrim, the row under it is covered and nothing is held.
        assert!(element_at(&all, point(px(50.), px(110.)), screen).is_none());
    }

    #[test]
    fn a_drag_past_the_slop_is_a_box_either_way_and_a_press_is_not() {
        assert!(region(point(px(10.), px(10.)), point(px(12.), px(13.))).is_none());
        let drawn = region(point(px(100.), px(80.)), point(px(40.), px(20.))).expect("a box");
        assert_eq!(drawn.origin, point(px(40.), px(20.)));
        assert_eq!(drawn.size, size(px(60.), px(60.)));
    }

    #[test]
    fn a_ring_is_burned_at_the_windows_scale_with_its_number_and_a_ring_past_the_edge_is_cut() {
        let picture = image::RgbaImage::new(200, 200);
        let ink = [255, 0, 0, 255];
        let ring = Bounds { origin: point(px(20.), px(40.)), size: size(px(30.), px(40.)) };
        let burned = ringed(&picture, ring, 2., 12, ink, [255; 4]).expect("a picture");
        use base64::Engine as _;
        let bytes = base64::engine::general_purpose::STANDARD.decode(burned).expect("base64");
        let back = image::load_from_memory(&bytes).expect("a PNG").to_rgba8();
        assert_eq!((back.width(), back.height()), (200, 200), "the whole window, not a crop");
        assert_eq!(back.get_pixel(40, 140).0, ink, "the ring's left edge, at twice the points");
        assert_eq!(back.get_pixel(70, 120).0, [0; 4], "inside the ring is left as it was");
        assert_eq!(back.get_pixel(41, 79).0, ink, "the number's pill stands above the ring");
        assert!(ringed(&picture, Bounds { origin: point(px(90.), px(40.)), size: size(px(50.), px(50.)) }, 2., 1, ink, [255; 4]).is_some());
    }

    fn page_part(bounds: Bounds<Pixels>) -> PageHeld {
        use crate::page_note::read::{Rect, Read, Words};
        PageHeld {
            bounds,
            said: "fast.com › button · Google Search".into(),
            address: "https://fast.com/".into(),
            job: "job-1".into(),
            document: None,
            read: Read {
                rect: Rect { x: 10., y: 20., width: 50., height: 30. },
                words: Words { role: "button".into(), name: "Google Search".into(), tag: "input".into() },
                text: String::new(),
                label: None,
                selector: "form > input".into(),
                component: None,
                owners: Vec::new(),
                screen: None,
                layer: None,
                location: "/".into(),
                nearby: Vec::new(),
                stamp: None,
                selected: Vec::new(),
            },
        }
    }

    #[test]
    fn a_part_of_a_job_page_is_said_by_the_page_and_held_at_its_box_in_the_window() {
        let bounds = Bounds { origin: point(px(110.), px(70.)), size: size(px(50.), px(30.)) };
        let held = Held::Page(page_part(bounds));
        assert_eq!(held.said(), SharedString::from("fast.com › button · Google Search"));
        assert_eq!(held.bounds(), bounds);
        // The window's picture carries the page as it was held, so the ring burned at the part's place in the window rings it.
        let picture = image::RgbaImage::new(400, 300);
        let ink = [0, 128, 255, 255];
        let burned = ringed(&picture, held.bounds(), 2., 1, ink, [255; 4]).expect("a picture");
        use base64::Engine as _;
        let back = image::load_from_memory(&base64::engine::general_purpose::STANDARD.decode(burned).expect("base64")).expect("a PNG").to_rgba8();
        assert_eq!(back.get_pixel(220, 160).0, ink, "the part's left edge, at twice the points");
        assert_eq!(back.get_pixel(260, 150).0, [0; 4], "inside the ring is the page as it was");
    }
}
