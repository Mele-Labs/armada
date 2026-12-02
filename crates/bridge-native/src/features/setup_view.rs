//! The setup sheet drawn: the New project sheet's frame, a header band and a foot, centred over the Features page. Each value a token.

use gpui::{div, point, prelude::*, px, AnyElement, Context, Div, ExternalPaths, FocusHandle, FontWeight, Hsla, Pixels, Role, SharedString, Stateful, Toggled, Window};
use gpui_component::input::{Input, Textarea};

use super::dossier::tint;
use super::setup::{short, Home, Kind, Part, SetupSheet, StepState};
use crate::keymap::TEXT_BOX;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look, Token};
use crate::titlebar::parts::{glyph, mono, sans, spinner, tip, Btn, Weight};

/// The words of the box he tells the librarian in, which name it too.
pub const TELL: &str = "Tell the librarian what to learn from";

/// The focus ring: an outer ring set off from the control, as the dispatch sheet draws it.
fn ringed(look: &Look, control: Stateful<Div>, on: bool, radius: Pixels) -> Stateful<Div> {
    let ring = super::super::settings::view::ring_colour(look);
    let out = -(look.length(token::FOCUS_RING_WIDTH) + px(2.));
    control.relative().when(on, |control| control.child(div().absolute().top(out).bottom(out).left(out).right(out).rounded(radius - out).border(look.length(token::FOCUS_RING_WIDTH)).border_color(ring)))
}

/// A glyph on a square of its own hue, tinted, with a hairline of the hue round it.
fn mark(look: &Look, icon: &str, hue: Token) -> Div {
    let ground = look.color(token::BG_OVERLAY);
    div()
        .flex_none()
        .size(look.length(token::H_CONTROL_LG))
        .flex()
        .items_center()
        .justify_center()
        .rounded(look.length(token::RADIUS_MD))
        .bg(tint(look, ground, hue, 0.14))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(hue).opacity(0.38))
        .child(glyph(icon, look.length(token::SPACE_4) + look.length(token::SPACE_1) / 2., look.color(hue)))
}

/// A section's heading.
fn heading(look: &Look, id: &'static str, words: &'static str) -> AnyElement {
    labelled(
        div().id(id).text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(words),
        Role::Heading,
        words,
    )
    .into_any_element()
}

/// A chip of a name the sheet found: neutral, in mono where it is code.
fn found_chip(look: &Look, id: SharedString, icon: Option<&str>, words: &str, code: bool, on: bool) -> AnyElement {
    let ink = if on { look.color(token::FG_DEFAULT) } else { look.color(token::FG_SUBTLE) };
    let chip = div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .h(look.length(token::H_BADGE))
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::H_BADGE) / 2.)
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE))
        .bg(look.color(token::BG_HOVER))
        .text_color(ink)
        .text_size(look.length(token::TEXT_2XS))
        .when(code, |chip| chip.font_family(mono(look)))
        .children(icon.map(|icon| glyph(icon, look.length(token::SPACE_3), look.color(token::FG_MUTED))))
        .child(SharedString::from(words.to_string()));
    labelled(chip, Role::Label, words.to_string()).into_any_element()
}

/// An attachment's glyph and hue.
fn kind_look(kind: Kind) -> (&'static str, Token, &'static str) {
    match kind {
        Kind::Folder => ("folder", token::STATUS_AWAITING_REVIEW, "Folder"),
        Kind::File => ("file-text", token::KIND_STEP, "File"),
        Kind::Link => ("link", token::ACCENT, "Link"),
        Kind::Screenshot => ("image", token::STATUS_REJECTED, "Screenshot"),
    }
}

impl SetupSheet {
    fn head(&self, look: &Look) -> Div {
        let at = match self.part {
            Part::Where => "1 of 2",
            _ => "2 of 2",
        };
        let title = format!("Set up features for {}", self.name);
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_RAISED))
            .child(glyph("layers", look.length(token::SPACE_4), look.color(token::FG_DEFAULT)))
            .child(labelled(
                div()
                    .id("setup-title")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .child(SharedString::from(title.clone())),
                Role::Heading,
                title,
            ))
            .child(labelled(div().id("setup-part").flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(at), Role::Status, at))
    }

    // ---- where it lives --------------------------------------------------------------------------

    fn card(&self, home: Home, window: &Window, cx: &Context<Self>) -> AnyElement {
        let look = cx.look();
        let (icon, hue, said, line, handle, id) = match home {
            Home::Repository => ("git-branch", token::STATUS_COMPLETED_SUCCESS, "In the repository", "Files under .armada/features, committed. Every clone has it. Changes land with pull requests.", &self.at.repository, "setup-home-repository"),
            Home::Macs => ("lock", token::ACCENT, "Only on my Macs", "Kept by Fleet, never committed. Synced to your linked Macs.", &self.at.macs, "setup-home-macs"),
        };
        let on = self.home == home;
        let accent = look.color(token::ACCENT);
        let body = div()
            .id(id)
            .flex_1()
            .flex_basis(px(0.))
            .min_w_0()
            .track_focus(handle)
            .cursor_pointer()
            .p(look.length(token::SPACE_4))
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(if on { accent } else { look.color(token::BORDER_DEFAULT) })
            .bg(if on { tint(look, look.color(token::BG_RAISED), token::ACCENT, 0.10) } else { look.color(token::BG_RAISED) })
            .when(!on, |card| card.hover(|style| style.border_color(look.color(token::BORDER_STRONG))))
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .on_click(cx.listener(move |this, _, window, cx| {
                let handle = if home == Home::Repository { this.at.repository.clone() } else { this.at.macs.clone() };
                window.focus(&handle, cx);
                this.pick(home, cx);
            }))
            .child(mark(look, icon, hue))
            .child(div().pt(look.length(token::SPACE_1)).text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(said))
            .child(div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child(line));
        labelled(ringed(look, body, handle.is_focused(window), look.length(token::RADIUS_LG)), Role::RadioButton, said).into_any_element()
    }

    fn where_body(&self, window: &Window, cx: &Context<Self>) -> Div {
        let look = cx.look();
        let cards = div().id("setup-homes").flex().gap(look.length(token::SPACE_3)).child(self.card(Home::Repository, window, cx)).child(self.card(Home::Macs, window, cx));
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .p(look.length(token::SPACE_4))
            .child(heading(look, "setup-where", "Where does this catalog live?"))
            .child(labelled(cards, Role::RadioGroup, "Where does this catalog live?"))
    }

    // ---- what to learn from ----------------------------------------------------------------------

    /// A found source: its tick, a green circle-check while it is read, its title and its chips.
    fn found_row(&self, id: &'static str, title: &'static str, on: bool, handle: &FocusHandle, chips: Vec<AnyElement>, last: bool, window: &Window, cx: &Context<Self>) -> AnyElement {
        let look = cx.look();
        let modules = id == "setup-found-modules";
        let tick = if on { glyph("circle-check", look.length(token::SPACE_4), look.color(token::STATUS_COMPLETED_SUCCESS)) } else { glyph("circle", look.length(token::SPACE_4), look.color(token::FG_SUBTLE)) };
        let row = div()
            .id(id)
            .track_focus(handle)
            .cursor_pointer()
            .flex()
            .items_start()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_3) - px(2.))
            .when(!last, |row| row.border_b(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .tooltip(tip(if on { "Read by the librarian" } else { "Not read" }))
            .on_click(cx.listener(move |this, _, window, cx| {
                let handle = if modules { this.at.modules.clone() } else { this.at.docs.clone() };
                window.focus(&handle, cx);
                if modules {
                    this.toggle_modules(cx);
                } else {
                    this.toggle_docs(cx);
                }
            }))
            .child(div().flex_none().pt(px(1.)).child(tick))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_2))
                    .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(if on { look.color(token::FG_DEFAULT) } else { look.color(token::FG_MUTED) }).child(title))
                    .child(div().flex().flex_wrap().gap(look.length(token::SPACE_1) + px(2.)).children(chips)),
            );
        labelled(ringed(look, row, handle.is_focused(window), look.length(token::RADIUS_MD)), Role::CheckBox, title).into_any_element()
    }

    fn found(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let look = cx.look();
        let modules = self.found.modules.iter().map(|name| found_chip(look, SharedString::from(format!("setup-module-{name}")), None, name, true, self.modules_on)).collect();
        let docs = self
            .found
            .docs
            .iter()
            .map(|doc| found_chip(look, SharedString::from(format!("setup-doc-{doc}")), Some(if doc.ends_with('/') { "folder" } else { "file-text" }), doc, false, self.docs_on))
            .collect();
        let rows = div()
            .id("setup-found")
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_RAISED))
            .child(self.found_row("setup-found-modules", "Modules in the build files", self.modules_on, &self.at.modules, modules, false, window, cx))
            .child(self.found_row("setup-found-docs", "Docs", self.docs_on, &self.at.docs, docs, true, window, cx));
        labelled(rows, Role::Group, "Found in the project").into_any_element()
    }

    fn attachment(&self, at: usize, window: &Window, cx: &Context<Self>) -> AnyElement {
        let look = cx.look();
        let one = &self.attachments[at];
        let (icon, hue, kind) = kind_look(one.kind);
        let key = one.key;
        let ground = look.color(token::BG_SUNKEN);
        let focused = one.remove.is_focused(window);
        let remove = div()
            .id(SharedString::from(format!("setup-remove-{key}")))
            .track_focus(&one.remove)
            .flex_none()
            .size(look.length(token::SPACE_4))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .when(focused, |button| button.border(look.length(token::FOCUS_RING_WIDTH)).border_color(super::super::settings::view::ring_colour(look)))
            .tooltip(tip("Remove"))
            .on_click(cx.listener(move |this, _, window, cx| this.remove(key, window, cx)))
            .child(glyph("x", look.length(token::SPACE_3), look.color(token::FG_MUTED)));
        let chip = div()
            .id(SharedString::from(format!("setup-attachment-{key}")))
            .flex_none()
            .max_w(look.length(token::W_DIALOG) * 0.75)
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1) + px(2.))
            .h(look.length(token::H_CONTROL_SM))
            .pl(look.length(token::SPACE_2))
            .pr(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_MD))
            .bg(tint(look, ground, hue, 0.12))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(hue).opacity(0.38))
            .text_size(look.length(token::TEXT_XS))
            .tooltip(tip(one.said.clone()))
            .child(glyph(icon, look.length(token::SPACE_3) + px(2.), look.color(hue)))
            .child(div().min_w_0().truncate().child(SharedString::from(short(&one.said))))
            .child(labelled(remove, Role::Button, format!("Remove {}", short(&one.said))));
        labelled(chip, Role::Label, format!("{kind} {}", one.said)).into_any_element()
    }

    /// A quiet button in the box's bar, with its glyph.
    fn tool(&self, id: &'static str, icon: &'static str, words: &'static str, said: &'static str, handle: &FocusHandle, window: &Window, cx: &Context<Self>, press: fn(&mut SetupSheet, &mut Window, &mut Context<SetupSheet>)) -> AnyElement {
        let look = cx.look();
        let button = div()
            .id(id)
            .track_focus(handle)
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
            .text_size(look.length(token::TEXT_XS))
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .tooltip(tip(said))
            .on_click(cx.listener(move |this, _, window, cx| press(this, window, cx)))
            .child(glyph(icon, look.length(token::SPACE_3) + px(2.), look.color(token::FG_MUTED)))
            .child(words);
        labelled(ringed(look, button, handle.is_focused(window), look.length(token::RADIUS_MD)), Role::Button, words).into_any_element()
    }

    fn tell(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let look = cx.look();
        let words_focus = gpui::Focusable::focus_handle(self.words.read(cx), cx);
        let lit = words_focus.is_focused(window) || self.dropping;
        let accent = look.color(token::ACCENT);
        let me = cx.entity();
        let words = labelled(
            div()
                .id("setup-words")
                .key_context(TEXT_BOX)
                .text_size(look.length(token::TEXT_SM))
                .child(Textarea::new(&self.words).appearance(false).aria_label(TELL).on_paste(move |item, _, cx| me.update(cx, |this, cx| this.paste(item, cx)))),
            Role::TextInput,
            TELL,
        );
        let chips = (!self.attachments.is_empty()).then(|| {
            labelled(div().id("setup-attachments").flex().flex_wrap().gap(look.length(token::SPACE_2)).children((0..self.attachments.len()).map(|at| self.attachment(at, window, cx))), Role::Group, "Attached").into_any_element()
        });
        let link_field = self.linking.then(|| {
            let focused = gpui::Focusable::focus_handle(self.link_box.read(cx), cx).is_focused(window);
            labelled(
                div()
                    .id("setup-link-field")
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .h(look.length(token::H_CONTROL))
                    .px(look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_MD))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(if focused { accent } else { look.color(token::BORDER_DEFAULT) })
                    .bg(look.color(token::BG_BASE))
                    .text_size(look.length(token::TEXT_XS))
                    .child(glyph("link", look.length(token::SPACE_3) + px(2.), look.color(token::ACCENT)))
                    .child(div().flex_1().min_w_0().key_context(TEXT_BOX).child(Input::new(&self.link_box).appearance(false))),
                Role::TextInput,
                "Link",
            )
            .into_any_element()
        });
        let bar = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(self.tool("setup-files", "folder-open", "Files or folders", "Pick files or folders", &self.at.files, window, cx, SetupSheet::pick_files))
            .child(self.tool("setup-link", "link", "Link", "Add a link", &self.at.link, window, cx, SetupSheet::open_link))
            .child(self.tool("setup-screenshot", "image", "Screenshot", "Pick a picture", &self.at.screenshot, window, cx, SetupSheet::pick_screenshot))
            .child(div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child("or drop them here"));
        let field = div()
            .id("setup-tell")
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .p(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(if lit { accent } else { look.color(token::BORDER_DEFAULT) })
            .when(lit, |field| field.shadow(vec![gpui::BoxShadow { color: accent, offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: look.length(token::BORDER_WIDTH), inset: false }]))
            .bg(look.color(token::BG_SUNKEN))
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(accent))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| this.take_paths(paths.paths().to_vec(), cx)))
            .child(words)
            .children(chips)
            .children(link_field)
            .child(bar);
        labelled(field, Role::Group, "What the librarian learns from").into_any_element()
    }

    fn learn_body(&self, window: &Window, cx: &Context<Self>) -> Div {
        let look = cx.look();
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .p(look.length(token::SPACE_4))
            .child(heading(look, "setup-found-title", "Found in the project"))
            .child(self.found(window, cx))
            .child(div().h(look.length(token::SPACE_1)))
            .child(heading(look, "setup-tell-title", TELL))
            .child(self.tell(window, cx))
    }

    // ---- drafting ------------------------------------------------------------------------------

    fn drafting_body(&self, cx: &Context<Self>) -> Div {
        let look = cx.look();
        let rows = self.steps.iter().enumerate().map(|(at, step)| {
            let (state, mark): (&str, AnyElement) = match step.state {
                StepState::Done => ("Done", glyph("circle-check", look.length(token::SPACE_4), look.color(token::STATUS_COMPLETED_SUCCESS)).into_any_element()),
                StepState::Running => ("Running", spinner(SharedString::from(format!("setup-step-spin-{at}")), look.length(token::SPACE_4), look.color(token::STATUS_RUNNING), cx).into_any_element()),
                StepState::Waiting => ("Waiting", glyph("circle-dashed", look.length(token::SPACE_4), look.color(token::FG_SUBTLE)).into_any_element()),
            };
            let glyph_cell = labelled(div().id(SharedString::from(format!("setup-step-state-{at}"))).flex_none().tooltip(tip(state)).child(mark), Role::Image, state);
            let ink: Hsla = if step.state == StepState::Waiting { look.color(token::FG_MUTED) } else { look.color(token::FG_DEFAULT) };
            labelled(
                div()
                    .id(SharedString::from(format!("setup-step-{at}")))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .h(look.length(token::H_ROW))
                    .text_size(look.length(token::TEXT_SM))
                    .text_color(ink)
                    .child(glyph_cell)
                    .child(SharedString::from(step.said.clone())),
                Role::ListItem,
                step.said.clone(),
            )
            .into_any_element()
        });
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .p(look.length(token::SPACE_4))
            .child(heading(look, "setup-drafting", "Drafting features"))
            .child(labelled(div().id("setup-steps").flex().flex_col().children(rows), Role::List, "Drafting features"))
    }

    // ---- the foot ------------------------------------------------------------------------------

    fn button(&self, id: &'static str, words: &'static str, weight: Weight, off: bool, handle: &FocusHandle, window: &Window, cx: &Context<Self>, press: fn(&mut SetupSheet, &mut Window, &mut Context<SetupSheet>)) -> AnyElement {
        let look = cx.look();
        let focused = handle.is_focused(window);
        let button = Btn::new(id, words, weight)
            .disabled(off)
            .draw(look, cx)
            .track_focus(handle)
            .when(weight == Weight::Primary, |button| button.shadow(look.shadows(token::SHADOW_PRIMARY)))
            .when(focused, |button| button.border_color(if weight == Weight::Primary { look.color(token::FG_DEFAULT) } else { look.color(token::ACCENT) }))
            .when(!off, |button| button.on_click(cx.listener(move |this, _, window, cx| press(this, window, cx))));
        labelled(button, Role::Button, words).into_any_element()
    }

    fn foot(&self, window: &Window, cx: &Context<Self>) -> Option<Div> {
        let look = cx.look();
        let (first, second) = match self.part {
            Part::Where => (
                self.button("setup-cancel", "Cancel", Weight::Secondary, false, &self.at.cancel, window, cx, |this, _, cx| this.close(cx)),
                self.button("setup-next", "Next", Weight::Primary, false, &self.at.next, window, cx, SetupSheet::next),
            ),
            Part::Learn => {
                let none = !self.modules_on && !self.docs_on && self.words.read(cx).value().trim().is_empty() && self.attachments.is_empty();
                (
                    self.button("setup-back", "Back", Weight::Secondary, false, &self.at.back, window, cx, SetupSheet::back),
                    self.button("setup-draft", "Draft features", Weight::Primary, none, &self.at.draft, window, cx, SetupSheet::draft),
                )
            }
            Part::Drafting => return None,
        };
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_end()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_3))
                .border_t(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::BG_RAISED))
                .child(first)
                .child(second),
        )
    }
}

impl Render for SetupSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let view = window.viewport_size();
        let width = look.length(token::W_DIALOG_WIDE).min(view.width - look.length(token::SPACE_6) * 2.);
        let top = (view.height * 0.06).max(look.length(token::H_TITLE_BAR));
        let body = match self.part {
            Part::Where => self.where_body(window, cx),
            Part::Learn => self.learn_body(window, cx),
            Part::Drafting => self.drafting_body(cx),
        };
        let frame = div()
            .id("setup-frame")
            .track_focus(&self.at.frame)
            // A press on the sheet is not a press on the scrim.
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .w(width)
            .max_h(view.height - top - look.length(token::SPACE_6))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_OVERLAY))
            .shadow(look.shadows(token::SHADOW_OVERLAY))
            .text_color(look.color(token::FG_DEFAULT))
            .font_family(sans(look))
            .child(self.head(look))
            .child(div().id("setup-body").flex_1().min_h_0().overflow_y_scroll().child(body))
            .children(self.foot(window, cx));
        let scrim = div().id("setup-scrim").absolute().inset_0().occlude().bg(look.color(token::SCRIM)).on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, _, cx| this.close(cx)));
        let column = div().absolute().top(top).left((view.width - width) / 2.).child(frame);
        let name = format!("Set up features for {}", self.name);
        labelled(div().id("setup").absolute().inset_0().child(scrim).child(column), Role::Dialog, name)
    }
}

// ---- the page beside the list while the catalog is set up ----------------------------------------

impl super::FeaturesScreen {
    /// The keys' handle on Set up features, where the page draws it.
    pub(super) fn setup_again(&self) -> Option<FocusHandle> {
        let mode = self.setup_mode.as_ref().filter(|_| self.setting_up())?;
        (mode.home.is_none() && self.setup.is_none()).then(|| mode.again.clone())
    }

    /// The page in the place of a feature's while the catalog is set up: Syncing from the Mac that keeps it, Set up features
    /// once the sheet is put away, or what the drafted rows are.
    pub(super) fn render_setup_page(&self, look: &Look, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mode = self.setup_mode.as_ref().filter(|_| self.setting_up())?;
        let calm = |id: &'static str, icon: &'static str, hue: Token, said: String| {
            labelled(
                div()
                    .id(id)
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_MUTED))
                    .child(glyph(icon, look.length(token::SPACE_4), look.color(hue)))
                    .child(SharedString::from(said.clone())),
                Role::Status,
                said,
            )
            .into_any_element()
        };
        let inner = if let Some(mac) = mode.syncing_from {
            calm("features-setup-syncing", "refresh-cw", token::ACCENT, format!("Syncing from {mac}"))
        } else if mode.home.is_some() {
            calm("features-setup-drafted", "layers", token::OPERATOR, "Each drafted feature is Pending until you confirm it".into())
        } else {
            let again = mode.again.clone();
            let button = Btn::new("features-setup-again", "Set up features", Weight::Primary)
                .icon("layers")
                .draw(look, cx)
                .track_focus(&again)
                .focus_visible(|style| style.border_color(look.color(token::FG_DEFAULT)))
                .on_click(cx.listener(|this, _, window, cx| this.open_setup(window, cx)));
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(look.length(token::SPACE_3))
                .child(labelled(div().id("features-setup-none").text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child("No features yet"), Role::Heading, "No features yet"))
                .child(labelled(button, Role::Button, "Set up features"))
                .into_any_element()
        };
        Some(div().id("features-setup-page").size_full().flex().items_center().justify_center().child(inner).into_any_element())
    }
}
