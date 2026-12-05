//! The viewer: one file, coloured and editable, under a head that says which file and which copy of it. The copy
//! switch offers the person's checkout and each live Job's copy; Save writes the copy shown. An edit to the
//! checkout can go to a new Job, which puts the checkout back. Pictures show as pictures, Markdown can be read
//! rendered.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{
    div, img, prelude::*, px, relative, AnyElement, App, Context, DismissEvent, ElementId, Entity, FocusHandle, Focusable, FontWeight, HighlightStyle, ObjectFit, Render, Role, SharedString, Subscription, Task,
    Window,
};
use gpui_component::input::{Editor, EditorState, InputEvent, Position, RangeDecoration, RangeDecorationCollection, RangeDecorationStyle, RopeExt};
use gpui_component::text::{TextView, TextViewStyle};

use super::colour;
use super::files::{self, Body, Copy, CopyChoice, Place, Read, Root, Saved};
use crate::dropdown::{Dropdown, Entry, Picked, Row};
use crate::generated::actions::ActionScope;
use crate::keymap::Act;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};
use crate::parts::button::{button, Kind};
use crate::settings::rows::{segment, segment_track, Pick};
use crate::titlebar::parts::tip;

/// Where the viewer is drawn, which decides how it closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hosted {
    /// Over the place he was in: Close and Esc give it back.
    Over,
    /// A view tab of a Job: the tab closes it.
    Tab,
    /// A pane its caller hosts.
    Beside,
}

/// The copy menu's ids: one for each copy it offers, in order.
const COPY_IDS: [&str; 12] = ["copy:0", "copy:1", "copy:2", "copy:3", "copy:4", "copy:5", "copy:6", "copy:7", "copy:8", "copy:9", "copy:10", "copy:11"];

enum Shown {
    Loading,
    Missing,
    /// There, but not shown: why.
    Refused(&'static str),
    Text(Entity<EditorState>),
    Picture(Arc<gpui::Image>),
}

/// What the last act came to, said under the head.
enum Notice {
    /// Written to the person's checkout.
    Saved,
    /// Written to a Job's copy, and its agent told: the Job's title.
    Told(SharedString),
    /// The copy changed since it was read, so nothing was written.
    Stale,
    /// A new Job holds the edit, and the checkout is back: the Job's title.
    Started(SharedString),
}

pub struct Viewer {
    place: Place,
    lines: Option<(u32, u32)>,
    copy: Copy,
    copies: Vec<CopyChoice>,
    hosted: Hosted,
    /// Where the keys go back to when the viewer over the place shuts.
    pub back: Option<FocusHandle>,
    focus: FocusHandle,
    shown: Shown,
    /// The text as it was read, so an edit is known.
    base: String,
    stamp: u64,
    edited: bool,
    /// Each copy's unsaved edit, kept while another copy is shown.
    drafts: HashMap<Copy, String>,
    /// The Markdown drawn rendered, with the text it was drawn from.
    rendered: Option<SharedString>,
    notice: Option<Notice>,
    menu: Option<(Entity<Dropdown>, Vec<Subscription>)>,
    keys: Option<Subscription>,
    _edits: Option<Subscription>,
    _marks: Option<RangeDecorationCollection>,
    /// The marked line, until the editor has laid out and it is scrolled a third of the way down.
    centre: Option<usize>,
    _centring: Option<Subscription>,
    _work: Task<()>,
}

impl Viewer {
    pub fn new(place: Place, lines: Option<(u32, u32)>, copy: Copy, hosted: Hosted, back: Option<FocusHandle>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut viewer = Viewer {
            place,
            lines,
            copy,
            copies: Vec::new(),
            hosted,
            back,
            focus: cx.focus_handle(),
            shown: Shown::Loading,
            base: String::new(),
            stamp: 0,
            edited: false,
            drafts: HashMap::new(),
            rendered: None,
            notice: None,
            menu: None,
            keys: None,
            _edits: None,
            _marks: None,
            centre: None,
            _centring: None,
            _work: Task::ready(()),
        };
        viewer.load(window, cx);
        viewer
    }

    /// Give the viewer the keys: the text where it is read, else the viewer itself. Over the place, Esc closes it.
    pub fn take_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.shown {
            Shown::Text(editor) if self.rendered.is_none() => editor.update(cx, |editor, cx| editor.focus(window, cx)),
            _ => window.focus(&self.focus, cx),
        }
        if self.hosted == Hosted::Over && self.keys.is_none() {
            let (me, here) = (cx.entity().downgrade(), window.window_handle().window_id());
            self.keys = Some(cx.intercept_keystrokes(move |event, window, cx| {
                let keystroke = &event.keystroke;
                let mods = keystroke.modifiers;
                if window.window_handle().window_id() != here || keystroke.key != "escape" || mods.platform || mods.shift || mods.alt || mods.control {
                    return;
                }
                let Some(me) = me.upgrade() else { return };
                let closed = me.update(cx, |viewer, cx| {
                    if viewer.menu.is_some() || !viewer.focus.contains_focused(window, cx) {
                        return false;
                    }
                    viewer.close(window, cx);
                    true
                });
                if closed {
                    cx.stop_propagation();
                }
            }));
        }
    }

    pub fn holds_keys(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keys = None;
        self.menu = None;
        if self.hosted == Hosted::Over {
            super::viewer_closed(self.back.clone(), window, cx);
        }
    }

    fn repository(&self) -> Option<&str> {
        match &self.place.root {
            Root::Repository(id) => Some(id),
            Root::Mac => None,
        }
    }

    fn markdown(&self) -> bool {
        let name = super::name_of(&self.place.path).to_ascii_lowercase();
        name.ends_with(".md") || name.ends_with(".markdown")
    }

    /// Read the copy shown, and its colours, off the main thread; the copies on offer come with it.
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let had_keys = self.focus.contains_focused(window, cx);
        self.shown = Shown::Loading;
        self.edited = false;
        self.rendered = None;
        self._edits = None;
        self._marks = None;
        let source = files::source(cx);
        let (place, wanted, repository) = (self.place.clone(), self.copy.clone(), self.repository().map(str::to_string));
        let drafts = self.drafts.clone();
        self._work = cx.spawn_in(window, async move |this, cx| {
            let (copy, read, copies, reading) = cx
                .background_executor()
                .spawn(async move {
                    let copies = repository.map(|repository| source.copies(&repository)).unwrap_or_default();
                    // A Job's copy not on offer, as a Job with none of this repository's or one that ended, shows the checkout.
                    let copy = match wanted {
                        Copy::Job(_) if !copies.iter().any(|one| one.copy == wanted) => Copy::Checkout,
                        wanted => wanted,
                    };
                    let read = source.read(&place, &copy);
                    let draft = drafts.get(&copy);
                    let reading = match (&read, draft) {
                        (Some(Read { body: Body::Text(_), .. }), Some(draft)) => colour::read(&place.path, draft),
                        (Some(Read { body: Body::Text(text), .. }), None) => colour::read(&place.path, text),
                        _ => None,
                    };
                    (copy, read, copies, reading)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.copy = copy;
                this.loaded(read, copies, reading, had_keys, window, cx)
            });
        });
        cx.notify();
    }

    fn loaded(&mut self, read: Option<Read>, copies: Vec<CopyChoice>, reading: Option<colour::Reading>, had_keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.copies = copies;
        let Some(read) = read else {
            self.shown = Shown::Missing;
            cx.notify();
            return;
        };
        self.stamp = read.stamp;
        match read.body {
            Body::Picture(picture) => self.shown = Shown::Picture(picture),
            Body::Refused(said) => self.shown = Shown::Refused(said),
            Body::Text(text) => {
                let shown = self.drafts.get(&self.copy).cloned().unwrap_or_else(|| text.clone());
                self.edited = shown != text;
                self.base = text;
                let factory = reading.map(|reading| colour::factory(reading, cx.look()));
                let editor = cx.new(|cx| {
                    let mut editor = EditorState::new(window, cx).line_number(true).folding(false).soft_wrap(false);
                    if let Some(factory) = factory {
                        editor.set_highlighter_factory(factory, cx);
                    }
                    editor.set_value(shown, window, cx);
                    editor
                });
                self._edits = Some(cx.subscribe_in(&editor, window, |this, editor, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        let edited = editor.read(cx).value().as_ref() != this.base;
                        if edited != this.edited {
                            this.edited = edited;
                            cx.notify();
                        }
                    }
                }));
                // The lines asked for are marked, and the cursor stands on the first of them.
                if let Some((from, to)) = self.lines {
                    let fill = cx.look().color(token::ACCENT_MUTED);
                    let (marks, first) = editor.update(cx, |editor, cx| {
                        let text = editor.text().clone();
                        let rows = text.lines_len();
                        let (first, last) = ((from as usize).saturating_sub(1).min(rows.saturating_sub(1)), (to as usize).saturating_sub(1).min(rows.saturating_sub(1)));
                        let start = text.line_start_offset(first);
                        let end = text.line_end_offset(last);
                        let marks = editor.create_range_decorations_collection(vec![RangeDecoration::new(start..end).with_style(RangeDecorationStyle::Fill).with_color(fill)], cx);
                        editor.set_cursor_position(Position { line: first as u32, character: 0 }, window, cx);
                        (marks, first)
                    });
                    self._marks = Some(marks);
                    // The cursor only scrolls the line into the last row; once the rows have a height it is moved up
                    // to a third of the way down, a whole row from the top so none is cut.
                    self.centre = Some(first);
                    self._centring = Some(cx.observe(&editor, |this, editor, cx| {
                        let Some(line) = this.centre else { return };
                        let (Some(row), Some(rows)) = (editor.read(cx).line_height(), editor.read(cx).visible_row_range()) else { return };
                        this.centre = None;
                        let top = line.saturating_sub(rows.len() / 3) as f32;
                        editor.update(cx, |editor, cx| editor.set_scroll_offset(gpui::point(gpui::px(0.), -(row * top)), cx));
                    }));
                } else if had_keys {
                    editor.update(cx, |editor, cx| editor.focus(window, cx));
                }
                self.shown = Shown::Text(editor);
            }
        }
        if had_keys && !matches!(self.shown, Shown::Text(_)) {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    fn text_now(&self, cx: &App) -> Option<String> {
        match &self.shown {
            Shown::Text(editor) => Some(editor.read(cx).value().to_string()),
            _ => None,
        }
    }

    fn label_of(choice: &CopyChoice) -> SharedString {
        match &choice.job {
            Some(title) => title.clone(),
            None => "Your checkout".into(),
        }
    }

    fn choice(&self) -> Option<&CopyChoice> {
        self.copies.iter().find(|one| one.copy == self.copy)
    }

    /// The copy switch's name, as its face reads.
    fn switch_name(&self) -> SharedString {
        match self.choice() {
            // Fleet serves no branch for his checkout yet, so it is named alone.
            Some(choice) if choice.branch.is_empty() => Self::label_of(choice),
            Some(choice) => format!("{}, {}", Self::label_of(choice), choice.branch).into(),
            None => "Your checkout".into(),
        }
    }

    fn open_copies(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.copies.len() < 2 || self.menu.is_some() {
            return;
        }
        let at = crate::settings::view::bounds_of(window, cx, Role::Button, &self.switch_name()).map(crate::dropdown::under).unwrap_or_else(|| {
            let room = crate::room::of(window, cx);
            gpui::point(room.origin.x + room.size.width / 2., room.origin.y + cx.look().length(token::H_TITLE_BAR) * 2.)
        });
        let mut entries = vec![Entry::Label("Show the copy in")];
        for (at, choice) in self.copies.iter().enumerate().take(COPY_IDS.len()) {
            let icon = if choice.job.is_some() { "git-branch" } else { "folder-git-2" };
            entries.push(Entry::Row(Row::new(COPY_IDS[at], Self::label_of(choice)).icon(icon).under(choice.branch.clone()).ticked(choice.copy == self.copy)));
        }
        let menu = cx.new(|cx| Dropdown::new("Copies", entries, at, gpui::Anchor::TopRight, true, cx).wide());
        let picked = cx.subscribe_in(&menu, window, |this, _, picked: &Picked, window, cx| {
            let Picked::Entry { id, .. } = picked;
            this.menu = None;
            if let Some(at) = COPY_IDS.iter().position(|one| one == id) {
                this.switch(at, window, cx);
            }
            cx.notify();
        });
        let dismissed = cx.subscribe_in(&menu, window, |this, _, _: &DismissEvent, window, cx| {
            this.menu = None;
            this.take_keys(window, cx);
            cx.notify();
        });
        let keys = menu.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.menu = Some((menu, vec![picked, dismissed]));
        cx.notify();
    }

    /// Show another copy; an edit to the one left is kept for when it is shown again.
    fn switch(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(choice) = self.copies.get(at).cloned() else { return };
        if let Some(text) = self.text_now(cx) {
            if self.edited {
                self.drafts.insert(self.copy.clone(), text);
            } else {
                self.drafts.remove(&self.copy);
            }
        }
        self.copy = choice.copy;
        self.notice = None;
        window.focus(&self.focus, cx);
        self.load(window, cx);
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.text_now(cx) else { return };
        if !self.edited {
            return;
        }
        let source = files::source(cx);
        let (place, copy, stamp) = (self.place.clone(), self.copy.clone(), self.stamp);
        let job = self.choice().and_then(|choice| choice.job.clone());
        self._work = cx.spawn_in(window, async move |this, cx| {
            let written = text.clone();
            let saved = cx.background_executor().spawn(async move { source.save(&place, &copy, &written, stamp) }).await;
            let _ = this.update(cx, |this, cx| {
                match saved {
                    Saved::Kept { stamp, told } => {
                        this.stamp = stamp;
                        this.base = text;
                        this.edited = false;
                        this.drafts.remove(&this.copy);
                        this.notice = Some(match (told, job) {
                            (true, Some(title)) => Notice::Told(title),
                            _ => Notice::Saved,
                        });
                    }
                    Saved::Stale => this.notice = Some(Notice::Stale),
                    Saved::Failed(why) => crate::toasts::tell(format!("The file was not saved: {why}"), cx),
                }
                cx.notify();
            });
        });
    }

    /// Read the copy again, letting the unsaved edit go: the answer to a stale save.
    fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drafts.remove(&self.copy);
        self.notice = None;
        window.focus(&self.focus, cx);
        self.load(window, cx);
    }

    /// Hand the checkout's edit to a new Job, and put the checkout back as it was. The edit is saved first, guarded as
    /// ⌘S is, since the Job starts from what the checkout's file holds.
    fn start_job(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.copy != Copy::Checkout || !self.edited {
            return;
        }
        let Some(text) = self.text_now(cx) else { return };
        let source = files::source(cx);
        let (place, stamp) = (self.place.clone(), self.stamp);
        self._work = cx.spawn_in(window, async move |this, cx| {
            let started = cx
                .background_executor()
                .spawn(async move {
                    let saved = source.save(&place, &Copy::Checkout, &text, stamp);
                    let started = matches!(saved, Saved::Kept { .. }).then(|| source.start_job(&place));
                    (saved, started)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match started {
                (_, Some(Ok(title))) => {
                    this.drafts.remove(&Copy::Checkout);
                    window.focus(&this.focus, cx);
                    this.load(window, cx);
                    this.notice = Some(Notice::Started(title));
                }
                // The edit is on disk now, so the checkout is read again: it shows as saved, and no Job holds it.
                (_, Some(Err(why))) => {
                    this.drafts.remove(&Copy::Checkout);
                    window.focus(&this.focus, cx);
                    this.load(window, cx);
                    crate::toasts::tell(format!("No Job was started: {why}"), cx);
                }
                (Saved::Stale, None) => {
                    this.notice = Some(Notice::Stale);
                    cx.notify();
                }
                (Saved::Failed(why), None) => crate::toasts::tell(format!("The file was not saved: {why}"), cx),
                (Saved::Kept { .. }, None) => {}
            });
        });
    }

    fn toggle_rendered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.markdown() {
            return;
        }
        let Shown::Text(editor) = &self.shown else { return };
        self.rendered = match self.rendered {
            Some(_) => None,
            None => Some(editor.read(cx).value()),
        };
        self.take_keys(window, cx);
        cx.notify();
    }

    fn show_rendered(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.rendered.is_some() != on {
            self.toggle_rendered(window, cx);
        }
    }

    fn on_act(&mut self, act: &Act, window: &mut Window, cx: &mut Context<Self>) {
        match act.id {
            "file_save" => self.save(window, cx),
            "file_rendered" => self.toggle_rendered(window, cx),
            "file_copy" => self.open_copies(window, cx),
            "file_start_job" => self.start_job(window, cx),
            _ => cx.propagate(),
        }
    }
}

// ---- drawing ---------------------------------------------------------------------------------

/// A name filled in its own hue, as the finder's rows wear it.
fn filled(look: &Look, said: impl Into<SharedString>, hue: gpui::Hsla) -> gpui::Div {
    div()
        .flex_none()
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_SM))
        .bg(hue.opacity(0.16))
        .text_color(hue)
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .child(said.into())
}

/// Markdown in the thread's prose style, with a quote on a faint ground and no rule down its side.
fn rendered(id: &str, text: SharedString, look: &Look) -> AnyElement {
    let base = look.length(token::TEXT_SM);
    let mut style = TextViewStyle::default()
        .heading_font_size(|level, base| match level {
            1 => base * 1.5,
            2 => base * 1.3,
            3 => base * 1.15,
            _ => base,
        })
        .inline_code(HighlightStyle { background_color: Some(look.color(token::BG_SUNKEN)), ..Default::default() });
    style.heading_base_font_size = base;
    TextView::markdown(ElementId::Name(SharedString::from(id.to_string())), text)
        .w_full()
        .text_size(base)
        .line_height(relative(1.6))
        .text_color(look.color(token::FG_DEFAULT))
        .blockquote_style(gpui::StyleRefinement::default().px(look.length(token::SPACE_3)).py(look.length(token::SPACE_2)).rounded(look.length(token::RADIUS_MD)).bg(look.color(token::ACCENT_FAINT)).text_color(look.color(token::FG_DEFAULT)))
        .style(style)
        .selectable(true)
        .into_any_element()
}

impl Viewer {
    fn render_head(&self, look: &Look, cx: &Context<Self>) -> AnyElement {
        let path = &self.place.path;
        let (icon, hue) = super::kind_of(path);
        let name_at = path.len() - super::name_of(path).len();
        let (folder, name) = path.split_at(name_at);
        let place = match &self.place.root {
            Root::Repository(id) => filled(look, id.clone(), look.color(crate::job_parts::boat::tint_of(id))),
            Root::Mac => filled(look, "This Mac", look.color(token::FG_MUTED)),
        };
        let text = matches!(self.shown, Shown::Text(_));
        // The copy switch: whose copy, then its branch.
        let switch = self.choice().map(|choice| {
            let said = Self::label_of(choice);
            let many = self.copies.len() > 1;
            let tip_said = if many { format!("Show another copy of this file ({})", crate::keymap::shown("file_copy")) } else { "No Job is working in this repository".to_string() };
            // The title keeps its room up to a bound, and the branch takes what is left; in a pane both give way to Save.
            let narrow = self.hosted != Hosted::Over;
            let branch = div().min_w_0().truncate().when(narrow, |branch| branch.flex_shrink(8.)).font_family(look.font_stack(token::FONT_MONO).into_iter().next().unwrap_or_default()).text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(choice.branch.clone());
            labelled(
                button(look, "file-copy", Kind::Secondary, Some(if choice.job.is_some() { "git-branch" } else { "folder-git-2" }), "", !many)
                    .max_w(look.length(token::SPACE_12) * 7.)
                    .when(narrow, |button| button.flex_shrink_1().min_w_0())
                    .child(div().flex_none().max_w(look.length(token::SPACE_12) * 5.).truncate().when(narrow, |title| title.flex_shrink_1().min_w_0()).child(said))
                    .child(branch)
                    .when(many, |button| button.child(crate::titlebar::parts::glyph("chevron-down", look.length(token::SPACE_3), look.color(token::FG_MUTED))))
                    .tooltip(tip(tip_said))
                    .when(many, |button| button.on_click(cx.listener(|this, _, window, cx| this.open_copies(window, cx)))),
                Role::Button,
                self.switch_name(),
            )
        });
        // Markdown reads as Text or Rendered, a segmented pair; ⇧⌘M goes to the other.
        let toggle = (self.markdown() && text).then(|| {
            let on = self.rendered.is_some();
            let key = crate::keymap::shown("file_rendered");
            let mut track = segment_track(look, "file-rendered");
            for (rendered, word, glyph, said) in [(false, "Text", "file-text", "Show the Markdown as text"), (true, "Rendered", "eye", "Show the Markdown rendered")] {
                let picked = rendered == on;
                let ink = look.color(if picked { token::FG_DEFAULT } else { token::FG_MUTED });
                let face = div().flex().items_center().gap(look.length(token::SPACE_1)).child(crate::titlebar::parts::glyph(glyph, look.length(token::SPACE_3), ink)).child(word);
                let one = segment(look, SharedString::from(format!("file-rendered-{word}")), SharedString::default(), if picked { Pick::Set } else { Pick::No }, false)
                    .child(face)
                    .aria_toggled(if picked { gpui::Toggled::True } else { gpui::Toggled::False })
                    .tooltip(tip(format!("{said} ({key})")))
                    .on_click(cx.listener(move |this, _, window, cx| this.show_rendered(rendered, window, cx)));
                track = track.child(labelled(one, Role::RadioButton, word));
            }
            labelled(track, Role::RadioGroup, "Read as")
        });
        let start = (text && self.copy == Copy::Checkout && self.edited).then(|| {
            labelled(
                button(look, "file-start-job", Kind::Secondary, Some("plus"), "Start a Job", false)
                    .tooltip(tip(format!("Hand this edit to a new Job and put your checkout back ({})", crate::keymap::shown("file_start_job"))))
                    .on_click(cx.listener(|this, _, window, cx| this.start_job(window, cx))),
                Role::Button,
                "Start a Job",
            )
        });
        let save = text.then(|| {
            let whose = self.choice().map_or_else(|| "this file".to_string(), |choice| match &choice.job {
                Some(title) => format!("{title}'s copy"),
                None => "your checkout".to_string(),
            });
            labelled(
                button(look, "file-save", if self.edited { Kind::Primary } else { Kind::Secondary }, None, "Save", !self.edited)
                    .tooltip(tip(if self.edited { format!("Write this to {whose} ({})", crate::keymap::shown("file_save")) } else { "Nothing edited".to_string() }))
                    .when(self.edited, |button| button.on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))),
                Role::Button,
                "Save",
            )
        });
        let close = (self.hosted == Hosted::Over).then(|| {
            labelled(
                button(look, "file-close", Kind::Ghost, Some("x"), "Close", false).tooltip(tip("Back to where you were (Esc)")).on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
                Role::Button,
                "Close",
            )
        });
        let edited = (text && self.edited).then(|| {
            labelled(
                div().id("file-edited").flex_none().tooltip(tip("Edited, not saved")).child(crate::titlebar::parts::glyph("circle-dot", look.length(token::SPACE_3), look.color(token::NOTICE_CAUTION))),
                Role::Image,
                "Edited, not saved",
            )
        });
        let row = || div().flex().items_center().gap(look.length(token::SPACE_3));
        let named = row()
            .min_w_0()
            .flex_1()
            .child(crate::titlebar::parts::glyph(icon, look.length(token::SPACE_4), look.color(hue)))
            .child(place)
            .child(
                labelled(
                    div()
                        .id("file-path")
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .items_baseline()
                        .truncate()
                        .text_size(look.length(token::TEXT_BASE))
                        .line_height(look.length(token::LEADING_BASE))
                        .child(div().min_w_0().truncate().text_color(look.color(token::FG_MUTED)).child(SharedString::from(folder.to_string())))
                        .child(div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(name.to_string())))
                        .children(edited.map(|edited| div().flex_none().ml(look.length(token::SPACE_2)).child(edited))),
                    Role::Heading,
                    path.clone(),
                ),
            );
        let head = div().flex_none().px(look.length(token::SPACE_4)).bg(look.color(token::BG_RAISED)).border_b(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_DEFAULT));
        if self.hosted == Hosted::Over {
            return head.h(look.length(token::H_CONTROL_LG) + look.length(token::SPACE_4)).child(row().size_full().child(named).children(switch).children(toggle).children(start).children(save).children(close)).into_any_element();
        }
        // A pane is narrow: the path has its own line, and the copy switch and Save go under it.
        let line = look.length(token::H_CONTROL_LG);
        head.py(look.length(token::SPACE_2))
            .child(row().h(line).child(named))
            .child(row().h(line).children(switch).child(div().flex_1()).children(toggle).children(start).children(save))
            .into_any_element()
    }

    fn render_notice(&self, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let notice = self.notice.as_ref()?;
        let (icon, ink, ground, said): (&str, _, _, SharedString) = match notice {
            Notice::Saved => ("circle-check", token::STATUS_READY, token::STATUS_READY_BG, "Saved to your checkout.".into()),
            Notice::Told(title) => ("circle-check", token::STATUS_READY, token::STATUS_READY_BG, format!("Saved to {title}'s copy. Its agent was told what changed.").into()),
            Notice::Stale => ("triangle-alert", token::NOTICE_CAUTION, token::NOTICE_CAUTION_BG, "This copy changed since you opened it, so nothing was written.".into()),
            Notice::Started(title) => ("circle-check", token::STATUS_READY, token::STATUS_READY_BG, format!("Started {title} with your edit. Your checkout is back as it was.").into()),
        };
        let reload = matches!(notice, Notice::Stale).then(|| {
            labelled(
                button(look, "file-reload", Kind::Secondary, Some("rotate-ccw"), "Reload", false)
                    .tooltip(tip("Read the copy as it is now, letting your edit go"))
                    .on_click(cx.listener(|this, _, window, cx| this.reload(window, cx))),
                Role::Button,
                "Reload",
            )
        });
        Some(
            labelled(
                div()
                    .id("file-notice")
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .px(look.length(token::SPACE_4))
                    .py(look.length(token::SPACE_2))
                    .bg(look.color(ground))
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(crate::titlebar::parts::glyph(icon, look.length(token::SPACE_4), look.color(ink)))
                    .child(div().flex_1().min_w_0().child(said.clone()))
                    .children(reload),
                Role::Status,
                said,
            )
            .into_any_element(),
        )
    }

    fn render_body(&self, look: &Look) -> AnyElement {
        match &self.shown {
            // Placeholder lines hold the page's shape while the file is read.
            Shown::Loading => labelled(
                div().id("file-loading").size_full().flex().flex_col().gap(look.length(token::SPACE_3)).p(look.length(token::SPACE_6)).children([9., 6., 11., 4., 8., 10., 5., 7.].into_iter().map(|wide: f32| {
                    div().h(look.length(token::SPACE_3)).w(look.length(token::SPACE_12) * wide * 0.5).rounded(look.length(token::RADIUS_SM)).bg(look.color(token::BG_HOVER))
                })),
                Role::ProgressIndicator,
                "Reading the file",
            )
            .into_any_element(),
            Shown::Missing | Shown::Refused(_) => {
                let said: SharedString = match (&self.shown, &self.copy) {
                    (Shown::Refused(why), _) => SharedString::new_static(*why),
                    (_, Copy::Job(_)) if self.repository().is_some() => "This file is not in this copy.".into(),
                    _ => "No file at this path.".into(),
                };
                labelled(
                    div().id("file-missing").p(look.length(token::SPACE_6)).text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child(said.clone()),
                    Role::Alert,
                    said,
                )
                .into_any_element()
            }
            Shown::Picture(picture) => labelled(
                div()
                    .id("file-picture")
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(look.length(token::SPACE_8))
                    .bg(look.color(token::BG_SUNKEN))
                    .child(img(picture.clone()).max_w_full().max_h_full().size_full().object_fit(ObjectFit::ScaleDown)),
                Role::Image,
                self.place.path.clone(),
            )
            .into_any_element(),
            Shown::Text(editor) => match &self.rendered {
                Some(text) => labelled(
                    div()
                        .id("file-rendered-page")
                        .size_full()
                        .overflow_y_scroll()
                        .child(div().max_w(look.length(token::SPACE_12) * 16.).mx_auto().px(look.length(token::SPACE_8)).py(look.length(token::SPACE_6)).child(rendered(&format!("file-md:{}", self.place.path), text.clone(), look))),
                    Role::Group,
                    format!("{}, rendered", self.place.path),
                )
                .into_any_element(),
                None => labelled(
                    div().id("file-text").size_full().child(Editor::new(editor).appearance(false).bordered(false).size_full().aria_label(self.place.path.clone())),
                    Role::Group,
                    format!("{}, text", self.place.path),
                )
                .into_any_element(),
            },
        }
    }
}

impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let page = div()
            .id("file-viewer")
            .track_focus(&self.focus)
            .key_context(ActionScope::FileViewer.key_context().unwrap_or_default())
            .on_action(cx.listener(Self::on_act))
            .flex()
            .flex_col()
            .bg(look.color(token::BG_BASE))
            .text_color(look.color(token::FG_DEFAULT))
            .child(self.render_head(look, cx))
            .children(self.render_notice(look, cx))
            .child(div().flex_1().min_h_0().child(self.render_body(look)))
            .children(self.menu.as_ref().map(|(menu, _)| menu.clone()));
        let page = match self.hosted {
            Hosted::Over => {
                // Over the place, under the title bar: the bar stays, so he can see where he is.
                let room = crate::room::of(window, cx);
                let top = look.length(token::H_TITLE_BAR);
                page.absolute().left(room.origin.x).top(room.origin.y + top).w(room.size.width).h((room.size.height - top).max(px(0.))).occlude()
            }
            Hosted::Tab | Hosted::Beside => page.size_full(),
        };
        labelled(page, Role::Group, format!("File {}", self.place.path))
    }
}
