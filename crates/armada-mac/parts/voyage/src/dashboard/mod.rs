//! The Voyage pane: a Voyage's page in a project's window, drawn from its approved hi-fi sketch. The tree of places on the left, the
//! Voyage's plan and what depends on what in the middle with the First mate's talk box under them, and at the right who is crew now,
//! the week's meter, the signals, notes and ideas, and the last sitting.
//!
//! Mock first: it plays on `mock.rs` and reads no Fleet. The one thing that works is a note: Return in the add box keeps it.

mod mock;
use crate::inspect::Inspect;
use crate::editor::Document;

use gpui::{div, prelude::*, px, relative, AnyElement, Context, Entity, FocusHandle, Focusable as _, FontWeight, IntoElement, Render, Role, SharedString, Subscription, Window};
use gpui_component::input::{Input, InputEvent, InputState};

use crate::crew::{portrait, Crew};
use crate::labelled;
use crate::look::{token, ActiveLook, Look};
use crate::pane_parts::{block, caps, chip, context_chip, you, Tone};
use crate::ring_colour;
use crate::{glyph, sans, tip};
use mock::{Author, Item, Node, Place};

pub struct VoyagePane {
    chat: Entity<crate::VoyagePage>,
    doc: Entity<Document>,
    tab: &'static str,
    inspect: bool,
    memory: String,
    sampled: std::time::Instant,
    notes: Vec<(Author, String)>,
    add: Entity<InputState>,
    talk: Entity<InputState>,
    pub focus: FocusHandle,
    pub within: FocusHandle,
    _typed: Subscription,
}

impl VoyagePane {
    pub fn mock(chat: Entity<crate::VoyagePage>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let add = cx.new(|cx| InputState::new(window, cx).placeholder("Add a note, Return to keep"));
        let talk = cx.new(|cx| InputState::new(window, cx).placeholder("Talk to the First mate\u{2026}"));
        let typed = cx.subscribe_in(&add, window, |this, state, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.keep(state, window, cx);
            }
        });
        let capture=std::env::var("ARMADA_MAC_CAPTURE").unwrap_or_default();
        let tab=match capture.as_str() {"voyage-document"|"voyage-typing"=>"Page", "voyage-events"=>"Activity", "voyage-chat"|"voyage-avatars"|"voyage-scroll"=>"Conversation", _=>"Overview"};
        crate::metrics::event("voyage opened");
        VoyagePane { doc:cx.new(|cx| Document::new(window,cx)), tab, inspect:capture=="voyage-parts", memory:crate::metrics::memory(), sampled:std::time::Instant::now(), chat, notes: mock::notes(), add, talk, focus: cx.focus_handle(), within: cx.focus_handle(), _typed: typed }
    }

    /// Keep what the add box holds as a note of his, and empty the box.
    fn keep(&mut self, state: &Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) {
        let words = state.read(cx).value().trim().to_string();
        if words.is_empty() {
            return;
        }
        crate::metrics::event("note kept");
        self.notes.push((Author::You, words));
        state.update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }
}

/// The tree's width: forty-five of the smallest space, which is what the sketch gives it (180).
fn tree_width(look: &Look) -> gpui::Pixels {
    look.length(token::SPACE_1) * 45.
}

/// The right column's width: seventy of the smallest space (280).
fn side_width(look: &Look) -> gpui::Pixels {
    look.length(token::SPACE_1) * 70.
}

/// A numbered disc (`.num`).
fn number(look: &Look, n: usize) -> gpui::Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::H_BADGE))
        .rounded(look.length(token::H_BADGE) / 2.)
        .bg(look.color(token::BG_HOVER))
        .text_size(look.length(token::TEXT_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .text_color(look.color(token::FG_MUTED))
        .child(SharedString::from(n.to_string()))
}

/// The accent's mark that something waits, seven across.
fn mark(look: &Look) -> gpui::Div {
    let side = look.length(token::SPACE_2) - px(1.);
    div().flex_none().size(side).rounded(side / 2.).bg(look.color(token::ACCENT))
}

fn title_bar(look: &Look, developer: AnyElement) -> AnyElement {
    let project = div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1) + px(2.))
        .px(look.length(token::SPACE_2))
        .py(px(2.))
        .rounded(look.length(token::RADIUS_MD))
        .bg(look.color(token::ACCENT_FAINT))
        .text_color(look.color(token::ACCENT))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .child(glyph("layers", look.length(token::TEXT_XS), look.color(token::ACCENT)))
        .child("Armada");
    let crumb = div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .text_color(look.color(token::FG_MUTED))
        .child("Voyages")
        .child(glyph("chevron-right", look.length(token::TEXT_2XS), look.color(token::FG_MUTED)))
        .child(div().text_color(look.color(token::FG_DEFAULT)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child("File viewer"));
    let pause = labelled(
        div()
            .part("voyage-pause")
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1) + px(2.))
            .h(look.length(token::H_CONTROL_SM))
            .px(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_RAISED))
            .text_size(look.length(token::TEXT_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .tooltip(tip("Pause the Voyage"))
            .child(glyph("circle-pause", look.length(token::TEXT_2XS) + px(1.), look.color(token::FG_DEFAULT)))
            .child("Pause"),
        Role::Button,
        "Pause",
    );
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_3))
        .h(look.length(token::H_TITLE_BAR))
        .px(look.length(token::SPACE_4))
        .bg(look.color(token::BG_RAISED))
        .border_b(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE))
        .child(project)
        .child(crumb)
        .child(div().flex_1())
        .child(developer)
        .child(pause)
        .into_any_element()
}

fn place(look: &Look, at: &Place) -> AnyElement {
    let ink = if at.open { look.color(token::FG_DEFAULT) } else { look.color(token::FG_MUTED) };
    let row = div()
        .part(SharedString::from(format!("voyage-place-{}", at.words)))
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .py(look.length(token::SPACE_1) + px(1.))
        .px(look.length(token::SPACE_2))
        .when(at.sub, |row| row.pl(look.length(token::SPACE_6) + px(2.)))
        .rounded(look.length(token::RADIUS_MD))
        .text_color(ink)
        .when(at.open, |row| row.bg(look.color(token::BG_HOVER)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))))
        .children(at.glyph.map(|name| glyph(name, look.length(token::TEXT_SM), ink)))
        .child(at.words)
        .when(at.marked, |row| row.child(div().flex_1()).child(mark(look)));
    labelled(row, Role::TreeItem, at.words).into_any_element()
}

fn tree(look: &Look) -> AnyElement {
    let mut rows = div()
        .part("voyage-tree")
        .flex_none()
        .w(tree_width(look))
        .flex()
        .flex_col()
        .gap(px(1.))
        .px(look.length(token::SPACE_2))
        .py(look.length(token::SPACE_2) + px(2.))
        .bg(look.color(token::BG_SUNKEN))
        .border_r(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE));
    for at in &mock::TREE {
        rows = rows.child(place(look, at));
    }
    labelled(rows, Role::Tree, "Places").into_any_element()
}

fn plan_row(look: &Look, at: usize, item: &Item) -> AnyElement {
    let state = labelled(
        div().part(SharedString::from(format!("voyage-state-{at}"))).flex_none().tooltip(tip(item.state)).child(glyph(item.glyph, look.length(token::TEXT_BASE), item.tone.ink(look))),
        Role::Image,
        item.state,
    );
    let who = item.crew.map(|who| {
        labelled(
            portrait(look, who, look.length(token::H_CONTROL_SM), false, false).part(SharedString::from(format!("voyage-on-{at}"))).tooltip(tip(who.name())),
            Role::Image,
            who.name(),
        )
    });
    let words = div()
        .flex_1()
        .min_w_0()
        .text_color(if item.tone == Tone::Quiet { look.color(token::FG_MUTED) } else { look.color(token::FG_DEFAULT) })
        .child(item.words);
    let row = div()
        .part(SharedString::from(format!("voyage-plan-{at}")))
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2) + px(2.))
        .px(look.length(token::SPACE_3))
        .py(look.length(token::SPACE_2))
        .when(at > 0, |row| row.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
        .when(item.lit, |row| row.bg(Tone::Waiting.wash(look)))
        .child(number(look, at + 1))
        .child(state)
        .child(words)
        .children(who)
        .child(chip(look, item.tone, item.chip_glyph, item.chip));
    labelled(row, Role::Row, item.words).into_any_element()
}

fn plan(look: &Look) -> AnyElement {
    let who = labelled(
        portrait(look, Crew::Navigator, look.length(token::H_CONTROL_SM), false, false).part("voyage-plan-by").tooltip(tip(Crew::Navigator.name())),
        Role::Image,
        Crew::Navigator.name(),
    );
    let rows: Vec<AnyElement> = mock::PLAN.iter().enumerate().map(|(at, item)| plan_row(look, at, item)).collect();
    labelled(block(look, "voyage-plan", "scroll-text", "Plan", Some(who.into_any_element()), rows), Role::Region, "Plan").into_any_element()
}

fn node(look: &Look, at: &Node) -> AnyElement {
    let (edge, fill) = match at.tone {
        Some(tone) => (tone.ink(look), tone.wash(look)),
        None => (look.color(token::BORDER_DEFAULT), look.color(token::BG_RAISED)),
    };
    let one = div()
        .part(SharedString::from(format!("voyage-node-{}", at.n)))
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2) - px(1.))
        .px(look.length(token::SPACE_2))
        .py(look.length(token::SPACE_1) + px(2.))
        .rounded(look.length(token::RADIUS_LG))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(edge)
        .bg(fill)
        .text_size(look.length(token::TEXT_2XS))
        .child(number(look, at.n as usize))
        .child(at.words);
    labelled(one, Role::ListItem, at.words).into_any_element()
}

fn dependencies(look: &Look) -> AnyElement {
    let mut across = div()
        .part("voyage-depends")
        .flex()
        .items_center()
        .gap(look.length(token::GAP_PANEL))
        .px(look.length(token::SPACE_3))
        .py(look.length(token::SPACE_3) + px(2.));
    for (place, column) in mock::COLUMNS.iter().enumerate() {
        if place > 0 {
            across = across.child(
                div().flex_none().w(look.length(token::SPACE_4) + px(2.)).flex().justify_center().child(glyph("chevron-right", look.length(token::SPACE_4), look.color(token::FG_MUTED))),
            );
        }
        let mut stack = div().flex_1().min_w_0().flex().flex_col().gap(look.length(token::SPACE_2));
        for at in column.iter() {
            stack = stack.child(node(look, at));
        }
        across = across.child(stack);
    }
    let body = vec![labelled(across, Role::List, "Dependencies").into_any_element()];
    labelled(block(look, "voyage-dependencies", "git-branch", "What depends on what", None, body), Role::Region, "What depends on what").into_any_element()
}

/// A box that holds a text box, ringed while it holds the keys: the talk box, and the add-a-note box.
fn field(look: &Look, focused: bool) -> gpui::Div {
    let edge = if focused { ring_colour(look) } else { look.color(token::BORDER_DEFAULT) };
    div().flex().items_center().border(look.length(token::BORDER_WIDTH)).border_color(edge).bg(look.color(token::BG_RAISED))
}

impl VoyagePane {
    fn talk_bar(&self, look: &Look, window: &Window, cx: &gpui::App) -> AnyElement {
        let typing = self.talk.read(cx).focus_handle(cx).is_focused(window);
        let words = labelled(
            div().part("voyage-talk").flex_1().min_w_0().key_context(crate::TEXT_BOX).text_color(look.color(token::FG_SUBTLE)).child(Input::new(&self.talk).appearance(false)),
            Role::TextInput,
            "Talk to the First mate",
        );
        let mic = labelled(
            div()
                .part("voyage-mic")
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::H_CONTROL))
                .rounded(look.length(token::H_CONTROL) / 2.)
                .bg(look.color(token::ACCENT))
                .cursor_pointer()
                .tooltip(tip("Talk by voice"))
                .child(glyph("activity", look.length(token::TEXT_SM), look.color(token::TEXT_ON_ACCENT))),
            Role::Button,
            "Talk by voice",
        );
        let bar = field(look, typing)
            .gap(look.length(token::SPACE_2) + px(2.))
            .px(look.length(token::SPACE_2) + px(2.))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_LG))
            .child(portrait(look, Crew::FirstMate, look.length(token::H_CONTROL_SM), false, false))
            .child(context_chip(look, "scroll-text", "Plan \u{b7} item 4"))
            .child(words)
            .child(mic);
        div().flex_none().px(look.length(token::SPACE_6)).pb(look.length(token::SPACE_4)).child(bar).into_any_element()
    }

    fn middle(&self, look: &Look, window: &Window, cx: &gpui::App) -> AnyElement {
        let title = labelled(
            div()
                .part("voyage-title")
                .text_size(look.length(token::TEXT_XL))
                .line_height(look.length(token::LEADING_XL))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .child("File viewer"),
            Role::Heading,
            "File viewer",
        );
        let page = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_6))
            .py(look.length(token::SPACE_4) + px(4.))
            .child(title)
            .child(div().text_color(look.color(token::FG_MUTED)).child("Your files open in your own app: read, search, save, and press a path anywhere to open it."))
            .children(armada_mac_shell::voyage_slots::sections("voyage.plan-slot", vec![("voyage.plan",plan(look)),("voyage.dependencies",dependencies(look))],cx));
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .border_r(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(page)
            .child(self.talk_bar(look, window, cx))
            .into_any_element()
    }

    /// A note: whose mark, and what it says.
    fn note(&self, look: &Look, at: usize, by: Author, words: &str) -> AnyElement {
        let mark = match by {
            Author::You => you(look, "N").into_any_element(),
            Author::Crew(who) => portrait(look, who, look.length(token::H_CONTROL_SM), false, false).into_any_element(),
        };
        let row = div()
            .part(SharedString::from(format!("voyage-note-{at}")))
            .flex()
            .items_start()
            .gap(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1) + px(2.))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_2XS))
            .when(at > 0, |row| row.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
            .child(mark)
            .child(div().flex_1().min_w_0().child(SharedString::from(words.to_string())));
        labelled(row, Role::ListItem, words.to_string()).into_any_element()
    }

    fn side(&self, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let section = |id: &'static str, title: &str| div().part(id).flex_none().child(caps(look, title));

        let faces = mock::CREW_NOW.iter().fold(div().flex().gap(look.length(token::GAP_PANEL)), |faces, (who, up)| {
            let said = format!("{}, {}", who.name(), if *up { "at work" } else { "resting" });
            let name = who.name();
            let chat = self.chat.clone();
            faces.child(labelled(portrait(look, *who, look.length(token::H_CONTROL), *up, !*up).part(SharedString::from(format!("voyage-crew-{}", who.name()))).cursor_pointer().on_click(move |_, window, cx| chat.update(cx, |view, cx| view.open_post(name, window, cx))).tooltip(tip(said.clone())), Role::Button, said))
        });
        let crew = section("voyage-crew", "Crew now").child(faces).child(
            div().mt(look.length(token::SPACE_1) + px(2.)).text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_MUTED)).child("Carpenter fixed armada-9na0 at 09:40 \u{b7} wakes 18:00"),
        );

        let mark_wide = look.length(token::BORDER_WIDTH) * 2.;
        let over = look.length(token::SPACE_1) - px(1.);
        let meter = labelled(
            div()
                .part("voyage-meter")
                .relative()
                .h(look.length(token::SPACE_2))
                .mt(look.length(token::SPACE_1))
                .mb(look.length(token::SPACE_1) + px(2.))
                .rounded(look.length(token::SPACE_1))
                .bg(look.color(token::BG_SUNKEN))
                .child(div().absolute().top_0().bottom_0().left_0().w(relative(0.34)).rounded(look.length(token::SPACE_1)).bg(look.color(token::STATUS_RUNNING)))
                .child(div().absolute().left(relative(0.41)).top(-over).bottom(-over).w(mark_wide).bg(look.color(token::FG_MUTED))),
            Role::ProgressIndicator,
            "This Voyage 34%, pace mark 41%, cap 40%",
        );
        let week = section("voyage-week", "Week")
            .child(meter)
            .child(div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_MUTED)).child("This Voyage 34% \u{b7} pace mark 41% \u{b7} cap 40%"));

        let signal = div()
            .part("voyage-signal")
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1) + px(2.))
            .text_size(look.length(token::TEXT_2XS))
            .child(labelled(
                div().part("voyage-signal-state").flex_none().tooltip(tip("Green")).child(glyph("circle-check", look.length(token::TEXT_SM), Tone::Done.ink(look))),
                Role::Image,
                "Green",
            ))
            .child("Main's CI green")
            .child(div().flex_1())
            .child(portrait(look, Crew::Lookout, look.length(token::H_CONTROL_SM), false, true));
        let signals = section("voyage-signals", "Signals").child(labelled(signal, Role::ListItem, "Main's CI green"));

        let mut kept = div().part("voyage-notes-kept").flex().flex_col();
        for (at, (by, words)) in self.notes.iter().enumerate() {
            kept = kept.child(self.note(look, at, *by, words));
        }
        let typing = self.add.read(cx).focus_handle(cx).is_focused(window);
        let adding = field(look, typing)
            .mt(look.length(token::SPACE_1))
            .gap(look.length(token::SPACE_2) - px(2.))
            .px(look.length(token::SPACE_2))
            .h(look.length(token::H_CONTROL))
            .rounded(look.length(token::RADIUS_MD))
            .when(!typing, |add| add.border_dashed())
            .text_size(look.length(token::TEXT_2XS))
            .text_color(look.color(token::FG_SUBTLE))
            .child(glyph("plus", look.length(token::TEXT_2XS) + px(1.), look.color(token::FG_SUBTLE)))
            .child(div().flex_1().min_w_0().key_context(crate::TEXT_BOX).child(Input::new(&self.add).appearance(false)));
        let notes = section("voyage-notes", "Notes and ideas").child(labelled(kept, Role::List, "Notes")).child(labelled(
            div().part("voyage-add-note").child(adding),
            Role::TextInput,
            "Add a note",
        ));

        let last = labelled(
            div()
                .part("voyage-last-sitting")
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_2) + px(1.))
                .py(look.length(token::SPACE_1) + px(3.))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::BG_RAISED))
                .text_size(look.length(token::TEXT_2XS))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tooltip(tip("Open the last sitting"))
                .child(glyph("git-merge", look.length(token::TEXT_SM), Tone::Done.ink(look)))
                .child("Thursday 17:45 \u{b7} landed 1")
                .child(div().flex_1())
                .child(glyph("chevron-right", look.length(token::TEXT_SM), look.color(token::FG_MUTED))),
            Role::Button,
            "Thursday 17:45 \u{b7} landed 1",
        );
        let sitting = section("voyage-last", "Last sitting").child(last);

        div()
            .flex_none()
            .w(side_width(look))
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .p(look.length(token::SPACE_3) + px(2.))
            .bg(look.color(token::BG_BASE))
            .children(armada_mac_shell::voyage_slots::sections("voyage.side-slot",vec![
                ("voyage.crew",labelled(crew, Role::Region,"Crew now").into_any_element()),
                ("voyage.week",labelled(week, Role::Region,"Week").into_any_element()),
                ("voyage.signals",labelled(signals, Role::Region,"Signals").into_any_element()),
                ("voyage.notes",labelled(notes, Role::Region,"Notes and ideas").into_any_element()),
                ("voyage.sitting",labelled(sitting, Role::Region,"Last sitting").into_any_element()),
            ],cx))
            .into_any_element()
    }
}

impl Render for VoyagePane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        crate::inspect::ENABLED.set(self.inspect || window.modifiers().alt);
        use gpui_component::{button::Button, menu::{DropdownMenu, PopupMenuItem}};
        let pane = cx.weak_entity();
        let developer = Button::new("voyage-developer").label("Developer").dropdown_menu(move |mut menu, _, _| {
            for (label, surface) in [("Voyage pane", "Overview"), ("Editable page", "Page"), ("Activity", "Activity")] {
                let pane = pane.clone();
                menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                    let _ = pane.update(cx, |this, cx| {
                        this.tab = surface;
                        crate::metrics::reset();
                        crate::metrics::event(surface);
                        cx.notify();
                    });
                }));
            }
            menu
        }).into_any_element();
        let columns = div()
            .part("voyage-pane-keys")
            .track_focus(&self.focus)
            .flex_1()
            .min_h_0()
            .flex()
            .child(tree(&look))
            .child(self.middle(&look, window, cx))
            .child(self.side(&look, window, cx))
            .child(div().w(relative(0.30)).min_w(px(200.)).h_full().overflow_hidden()
                .border_l(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE))
                .child(self.chat.clone()));
        div()
            .part("voyage-pane")
            .track_focus(&self.within)
            .size_full()
            .flex()
            .flex_col()
            .bg(look.color(token::BG_BASE))
            .font_family(sans(&look))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .text_color(look.color(token::FG_DEFAULT))
            .child(title_bar(&look, developer))
            .on_modifiers_changed(|_,window,_|window.refresh())
            .child(match self.tab {
                "Conversation"=>self.chat.clone().into_any_element(),
                "Page"=>self.doc.clone().into_any_element(),
                "Activity"=>{
                    crate::metrics::frame();
                    if self.sampled.elapsed() >= std::time::Duration::from_secs(1) {
                        self.sampled = std::time::Instant::now();
                        let reading = cx.background_executor().spawn(async { crate::metrics::memory() });
                        cx.spawn(async move |this,cx| {
                            let memory=reading.await;
                            let _=this.update(cx,|this,_|{this.memory=memory;crate::metrics::event("frame sample");});
                        }).detach();
                    }
                    window.request_animation_frame();
                    div().part("voyage.activity").p(look.length(token::SPACE_4)).child(crate::metrics::summary(&self.memory)).into_any_element()
                },
                _=>columns.into_any_element(),
            })
    }
}
