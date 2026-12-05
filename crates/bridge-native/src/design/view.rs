//! The Design place drawn: the head row with its tile, the find box and the sort, then Needs your review and the library as cards
//! three across, each a live miniature over a footer with its name and where it stands. A component's page replaces the
//! grid: a band in its state's hue with Approve where it is proposed, its states drawn live three to a row, and About it: where
//! it is used, its files (each opens), its tokens and its last change.
//! Every value is a token.

use gpui::{canvas, div, prelude::*, AnyElement, Div, FontWeight, Hsla, IntoElement, Pixels, Render, Role, SharedString, Window};
use gpui_component::input::Input;

use super::mock;
use super::model::{ButtonFace, ChipFace, Component, Section, Specimen, Standing, ACROSS};
use super::{DesignScreen, Press};
use crate::generated::actions::ActionScope;
use crate::job_view::rank::{still, Pose};
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};
use crate::parts::button::{button, Kind as ButtonKind};
use crate::parts::chip::chip;
use crate::settings::view::{ring_colour, tip};
use crate::titlebar::parts::{glyph, kbd, mono, sans};

/// How many states stand across a row on a component's page.
const STATES_ACROSS: usize = 3;

/// How large a card draws its component.
const MINIATURE: f32 = 0.72;

/// How tall a card's miniature stands.
fn miniature_height(look: &Look) -> Pixels {
    look.length(token::SPACE_12) * 3.5
}

/// The width of About it's labels, so the values line up.
fn label_width(look: &Look) -> Pixels {
    look.length(token::SPACE_12) * 2.
}

/// The hue and wash of where a component stands: Needs you's own while it waits for him, caution once he asked for changes,
/// success once in the library.
fn standing_hue(look: &Look, standing: &Standing) -> (Hsla, Hsla) {
    match standing {
        Standing::Proposed { changes_asked: true, .. } => (look.color(token::NOTICE_CAUTION), look.color(token::NOTICE_CAUTION_BG)),
        Standing::Proposed { .. } => (look.color(token::OPERATOR), look.color(token::OPERATOR_MUTED)),
        Standing::Library => (look.color(token::STATUS_COMPLETED_SUCCESS), look.color(token::STATUS_COMPLETED_SUCCESS_BG)),
    }
}

/// The mark of where a component stands, named for VoiceOver with the component: a chip while it waits, a check once in
/// the library.
fn standing_mark(look: &Look, component: &Component, id: &str) -> AnyElement {
    let (hue, _) = standing_hue(look, &component.standing);
    match &component.standing {
        Standing::Proposed { changes_asked, by, .. } => {
            let (said, why) = if *changes_asked { ("Changes asked", format!("You asked {by} for changes")) } else { ("Needs review", format!("{by} proposed it. It joins the library when you approve it")) };
            labelled(chip(look, SharedString::from(format!("{id}-standing")), hue, (!changes_asked).then_some("eye"), said).tooltip(tip(why)), Role::Status, format!("{}: {said}", component.name)).into_any_element()
        }
        Standing::Library => labelled(
            div().id(SharedString::from(format!("{id}-standing"))).flex_none().tooltip(tip("In the library")).child(glyph("check", look.length(token::SPACE_4), hue)),
            Role::Image,
            format!("{}: In the library", component.name),
        )
        .into_any_element(),
    }
}

/// What a specimen draws where this build has no drawing for its key: one muted line saying so.
fn no_drawing(look: &Look, id: &str, key: String) -> AnyElement {
    let said = format!("No drawing for {key} in this build");
    labelled(
        div().id(SharedString::from(format!("{id}-no-drawing"))).text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(said.clone())),
        Role::Label,
        said,
    )
    .into_any_element()
}

fn heading(look: &Look, id: &str, said: &'static str, mark: Option<(&'static str, Hsla)>) -> AnyElement {
    labelled(
        div()
            .id(SharedString::from(id.to_string()))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .children(mark.map(|(name, ink)| glyph(name, look.length(token::SPACE_4), ink)))
            .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(said)),
        Role::Heading,
        said,
    )
    .into_any_element()
}

impl DesignScreen {
    /// A component drawn live. `small` draws it as its card does.
    fn specimen(&self, specimen: &Specimen, id: &str, small: bool, look: &Look) -> AnyElement {
        let scaled = if small { look.scaled(MINIATURE) } else { look.clone() };
        match specimen {
            Specimen::Page(_) | Specimen::RankLive => match self.page_of(specimen) {
                Some(view) => div().size_full().child(view).into_any_element(),
                None => no_drawing(look, id, specimen.key().unwrap_or_default()),
            },
            Specimen::Rank(pose) => {
                let name = match *pose {
                    Pose::Rest => "Rank at rest",
                    Pose::Lifted { .. } => "Rank while a row is dragged",
                    Pose::Keys { .. } => "Rank with the keys on a row",
                };
                div().w_full().when(small, |rank| rank.p(scaled.length(token::SPACE_4))).child(still(&scaled, format!("{id}-rank"), name, &mock::rank_items(), *pose)).into_any_element()
            }
            Specimen::Chip(face) => {
                let (ink, name, said) = match *face {
                    ChipFace::Merged => (look.color(token::STEP_ADVANCED), "git-merge", "Merged"),
                    ChipFace::Running => (look.color(token::STATUS_RUNNING), "circle-dot", "Running"),
                    ChipFace::Failed => (look.color(token::STATUS_COMPLETED_FAILED), "circle-x", "Failed"),
                    ChipFace::Queued => (look.color(token::FG_MUTED), "clock", "Queued"),
                    ChipFace::Held => (look.color(token::NOTICE_CAUTION), "pause", "Held"),
                };
                chip(look, SharedString::from(format!("{id}-chip")), ink, Some(name), said).into_any_element()
            }
            Specimen::Button(face) => {
                let (kind, name, said, off) = match *face {
                    ButtonFace::Primary => (ButtonKind::Primary, Some("check"), "Approve", false),
                    ButtonFace::Secondary => (ButtonKind::Secondary, None, "Ask for changes", false),
                    ButtonFace::Off => (ButtonKind::Primary, Some("check"), "Approve", true),
                };
                button(look, SharedString::from(format!("{id}-button")), kind, name, said, off).tab_stop(false).into_any_element()
            }
            Specimen::Unknown(key) => no_drawing(look, id, key.clone()),
            Specimen::Blank => div().into_any_element(),
        }
    }

    // ---- the grid ----------------------------------------------------------------------------

    fn render_head(&self, look: &Look, cx: &mut gpui::Context<Self>) -> AnyElement {
        let accent = look.color(token::ACCENT);
        let tile = div()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(look.length(token::SPACE_8))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(accent.opacity(0.4))
            .bg(accent.opacity(0.16))
            .child(glyph("swatch-book", look.length(token::SPACE_4), accent));
        let title = labelled(
            div().id("design-title").text_size(look.length(token::TEXT_LG)).line_height(look.length(token::LEADING_LG)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child("Design"),
            Role::Heading,
            "Design",
        );
        let field = labelled(
            div().id("design-find").flex_1().min_w_0().key_context(crate::keymap::TEXT_BOX).text_size(look.length(token::TEXT_SM)).child(Input::new(&self.search).appearance(false)),
            Role::SearchInput,
            "Find a component",
        );
        let find = div()
            .flex_none()
            .w(look.length(token::SPACE_12) * 6.)
            .h(look.length(token::H_CONTROL))
            .px(look.length(token::SPACE_2))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_SUNKEN))
            .child(glyph("search", look.length(token::SPACE_4), look.color(token::FG_SUBTLE)))
            .child(field)
            .child(kbd("\u{2318}F", look));
        let corner = self.sort_corner.clone();
        let probe = canvas(move |bounds, _, _| corner.set(bounds.bottom_right()), |_, _, _, _| {}).absolute().top_0().left_0().size_full();
        let sort = button(look, "design-sort", ButtonKind::Secondary, Some("arrow-down-up"), self.sort.said(), false)
            .track_focus(&self.sort_stop)
            .relative()
            .tooltip(tip("Sort the cards"))
            .on_click(cx.listener(|this, _, window, cx| {
                let at = this.sort_corner.get();
                this.open_sort(at, window, cx);
            }))
            .child(glyph("chevron-down", look.length(token::SPACE_3), look.color(token::FG_MUTED)))
            .child(probe);
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_4))
            .child(tile)
            .child(title)
            .child(find)
            .child(div().flex_1())
            .child(labelled(sort, Role::Button, format!("Sort: {}", self.sort.said())))
            .into_any_element()
    }

    fn render_card(&self, at: usize, look: &Look, window: &Window, cx: &mut gpui::Context<Self>) -> AnyElement {
        let component = &self.components[at];
        let id = format!("design-card-{at}");
        let focused = self.cards[at].is_focused(window);
        let (hue, _) = standing_hue(look, &component.standing);
        let edge = if component.proposed() { hue } else { look.color(token::BORDER_DEFAULT) };
        let inner = look.length(token::RADIUS_LG) - look.length(token::BORDER_WIDTH);
        let small = matches!(component.face, Specimen::Rank(_) | Specimen::Page(_));
        let body = div()
            .flex_none()
            .h(miniature_height(look))
            .w_full()
            .overflow_hidden()
            .rounded_t(inner)
            .bg(look.color(token::BG_BASE))
            .flex()
            .when(!small, |body| body.items_center().justify_center())
            .child(self.specimen(&component.face, &id, true, look));
        let by = match &component.standing {
            Standing::Proposed { by, ago, .. } => Some(format!("{by}, {ago} ago")),
            Standing::Library => None,
        };
        let foot = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .rounded_b(inner)
            .border_t(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_RAISED))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().truncate().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(component.name.clone())))
                    .children(by.map(|by| div().truncate().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(by)))),
            )
            .child(standing_mark(look, component, &id));
        let card = div()
            .id(SharedString::from(id.clone()))
            .track_focus(&self.cards[at])
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(edge)
            .bg(look.color(token::BG_RAISED))
            .shadow(look.shadows(token::SHADOW_CARD))
            .cursor_pointer()
            .when(focused, |card| card.border(look.length(token::FOCUS_RING_WIDTH)).border_color(ring_colour(look)))
            .on_click(cx.listener(move |this, _, window, cx| this.open(at, window, cx)))
            .child(body)
            .child(foot);
        labelled(card, Role::Button, component.name.clone()).into_any_element()
    }

    fn render_section(&self, section: Section, cards: &[usize], look: &Look, window: &Window, cx: &mut gpui::Context<Self>) -> AnyElement {
        let gap = look.length(token::SPACE_4);
        let mark = match section {
            Section::NeedsReview => Some(("eye", look.color(token::OPERATOR))),
            Section::Library => None,
        };
        let id = match section {
            Section::NeedsReview => "design-review",
            Section::Library => "design-library",
        };
        let rows: Vec<AnyElement> = cards
            .chunks(ACROSS)
            .map(|row| {
                let fill = ACROSS - row.len();
                div().flex().gap(gap).children(row.iter().map(|at| self.render_card(*at, look, window, cx))).children((0..fill).map(|_| div().flex_1().min_w_0())).into_any_element()
            })
            .collect();
        labelled(
            div().id(SharedString::from(format!("{id}-section"))).flex().flex_col().gap(look.length(token::SPACE_3)).child(heading(look, id, section.said(), mark)).child(div().flex().flex_col().gap(gap).children(rows)),
            Role::Group,
            section.said(),
        )
        .into_any_element()
    }

    fn render_grid(&self, look: &Look, window: &Window, cx: &mut gpui::Context<Self>) -> AnyElement {
        let sections: Vec<AnyElement> = self.sections().into_iter().map(|(section, cards)| self.render_section(section, &cards, look, window, cx)).collect();
        div()
            .id("design-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .gap(look.length(token::GAP_SECTION))
            .pb(look.length(token::SPACE_8))
            .children(sections)
            .into_any_element()
    }

    // ---- a component's page --------------------------------------------------------------------

    fn page_button(&self, press: Press, look: &Look, window: &Window, cx: &mut gpui::Context<Self>) -> AnyElement {
        let (kind, name, said, why) = match press {
            Press::Back => (ButtonKind::Ghost, Some("arrow-left"), "Back", "Back to the components (Esc)"),
            Press::AskForChanges => (ButtonKind::Secondary, None, "Ask for changes", "Send it back to the Job that proposed it"),
            Press::Approve => (ButtonKind::Primary, Some("check"), "Approve", "Add it to the library"),
        };
        let stop = self.presses.iter().find(|(one, _)| *one == press).map(|(_, stop)| stop.clone()).expect("every press has a stop");
        let focused = stop.is_focused(window);
        let id = match press {
            Press::Back => "design-back",
            Press::AskForChanges => "design-ask",
            Press::Approve => "design-approve",
        };
        let pressed = button(look, id, kind, name, said, false)
            .track_focus(&stop)
            .tooltip(tip(why))
            .when(focused, |pressed| pressed.border(look.length(token::FOCUS_RING_WIDTH)).border_color(ring_colour(look)))
            .on_click(cx.listener(move |this, _, window, cx| this.press(press, window, cx)));
        labelled(pressed, Role::Button, said).into_any_element()
    }

    fn render_band(&self, component: &Component, look: &Look, window: &Window, cx: &mut gpui::Context<Self>) -> AnyElement {
        let (hue, wash) = standing_hue(look, &component.standing);
        let tile = div()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(look.length(token::SPACE_12))
            .rounded(look.length(token::RADIUS_LG))
            .bg(hue.opacity(0.18))
            .child(glyph("swatch-book", look.length(token::SPACE_6), hue));
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .child(labelled(
                div().id("design-page-name").text_size(look.length(token::TEXT_XL)).line_height(look.length(token::LEADING_XL)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(component.name.clone())),
                Role::Heading,
                component.name.clone(),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .child(div().min_w_0().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(component.line())))
                    .when(component.proposed(), |line| line.child(standing_mark(look, component, "design-page"))),
            );
        let acts: Vec<AnyElement> = match &component.standing {
            Standing::Proposed { changes_asked: false, .. } => vec![self.page_button(Press::AskForChanges, look, window, cx), self.page_button(Press::Approve, look, window, cx)],
            Standing::Proposed { .. } => Vec::new(),
            Standing::Library => vec![standing_mark(look, component, "design-page")],
        };
        let band = div()
            .id("design-band")
            .flex_none()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .p(look.length(token::SPACE_4))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(hue.opacity(0.5))
            .bg(wash)
            .child(div().flex().child(self.page_button(Press::Back, look, window, cx)))
            .child(div().flex().items_center().gap(look.length(token::SPACE_4)).child(tile).child(words).child(div().flex_none().flex().items_center().gap(look.length(token::SPACE_2)).children(acts)));
        labelled(band, Role::Group, component.name.clone()).into_any_element()
    }

    /// Each state drawn live, three to a row at most: a panel is a third of the width less its gaps, and a short last row stands
    /// at the left with panels of the same width.
    fn render_states(&self, at: usize, component: &Component, look: &Look) -> AnyElement {
        let panels: Vec<AnyElement> = component
            .states
            .iter()
            .enumerate()
            .map(|(one, state)| {
                let id = format!("design-state-{at}-{one}");
                let centred = matches!(state.specimen, Specimen::Chip(_) | Specimen::Button(_) | Specimen::Unknown(_));
                let body = div()
                    .flex_1()
                    .min_h(miniature_height(look))
                    .p(look.length(token::SPACE_4))
                    .bg(look.color(token::BG_BASE))
                    .rounded_b(look.length(token::RADIUS_LG) - look.length(token::BORDER_WIDTH))
                    .flex()
                    .when(centred, |body| body.items_center().justify_center())
                    .child(self.specimen(&state.specimen, &id, false, look));
                let head = div()
                    .flex_none()
                    .px(look.length(token::SPACE_4))
                    .py(look.length(token::SPACE_2))
                    .border_b(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_SUBTLE))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::FG_MUTED))
                    .child(SharedString::from(state.label.clone()));
                labelled(
                    div()
                        .id(SharedString::from(id.clone()))
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .rounded(look.length(token::RADIUS_LG))
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(token::BORDER_DEFAULT))
                        .bg(look.color(token::BG_RAISED))
                        .shadow(look.shadows(token::SHADOW_CARD))
                        .child(head)
                        .child(body),
                    Role::Group,
                    state.label.clone(),
                )
                .into_any_element()
            })
            .collect();
        // One or two states share the width between them; three or more stand three across.
        let across = panels.len().clamp(1, STATES_ACROSS);
        let gap = look.length(token::SPACE_4);
        let mut rows = Vec::new();
        let mut left = panels.into_iter().peekable();
        while left.peek().is_some() {
            let row: Vec<AnyElement> = left.by_ref().take(across).collect();
            let fill = across - row.len();
            rows.push(div().flex().gap(gap).children(row).children((0..fill).map(|_| div().flex_1().min_w_0())).into_any_element());
        }
        div().flex().flex_col().gap(look.length(token::SPACE_3)).child(heading(look, "design-states", "States, live", None)).child(div().flex().flex_col().gap(gap).children(rows)).into_any_element()
    }

    /// Used in: a chip for each feature that uses it, which opens the feature's page in the catalog.
    fn render_used(&self, component: &Component, look: &Look, window: &Window, cx: &mut gpui::Context<Self>) -> AnyElement {
        let ink = look.color(token::ASK_FEATURES);
        let ring = ring_colour(look);
        let chips = component.used_in.iter().enumerate().map(|(at, used)| {
            let stop = self.used.get(at).cloned();
            let focused = stop.as_ref().is_some_and(|stop| stop.is_focused(window));
            let pressed = chip(look, SharedString::from(format!("design-used-{at}")), ink, Some("library"), used.title.clone())
                .when_some(stop, |chip, stop| chip.track_focus(&stop))
                .cursor_pointer()
                .tooltip(tip(format!("Open {} in the feature catalog", used.title)))
                .when(focused, |chip| chip.border_color(ring))
                .on_click(cx.listener(move |this, _, _, cx| this.open_feature(at, cx)));
            labelled(pressed, Role::Link, used.title.clone()).into_any_element()
        });
        let titles: Vec<&str> = component.used_in.iter().map(|used| used.title.as_str()).collect();
        labelled(
            div()
                .id("design-about-Used in")
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_4))
                .min_h(look.length(token::H_ROW))
                .py(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_4))
                .border_b(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(div().flex_none().w(label_width(look)).text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child("Used in"))
                .child(div().flex_1().min_w_0().flex().flex_wrap().items_center().gap(look.length(token::SPACE_2)).children(chips)),
            Role::Row,
            format!("Used in: {}", titles.join(", ")),
        )
        .into_any_element()
    }

    /// One row of About it: its label in the fixed column, then its value. `said` is what VoiceOver reads for the row.
    fn about_row(look: &Look, label: &'static str, said: String, value: impl IntoElement, top: bool) -> AnyElement {
        labelled(
            div()
                .id(SharedString::from(format!("design-about-{label}")))
                .flex()
                .when(top, |row| row.items_start().py(look.length(token::SPACE_1)))
                .when(!top, |row| row.items_center())
                .gap(look.length(token::SPACE_4))
                .min_h(look.length(token::H_ROW))
                .px(look.length(token::SPACE_4))
                .border_b(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(div().flex_none().w(label_width(look)).h(look.length(token::H_ROW_ACTION)).flex().items_center().text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child(label))
                .child(div().flex_1().min_w_0().child(value)),
            Role::Row,
            said,
        )
        .into_any_element()
    }

    /// Files: each file on a line of its own, its glyph, its path in mono and what it holds, and a press opens it.
    fn render_files(&self, component: &Component, look: &Look, window: &Window, cx: &mut gpui::Context<Self>) -> AnyElement {
        let ring = ring_colour(look);
        let lines = component.files.iter().enumerate().map(|(at, file)| {
            let stop = self.file_stops.get(at).cloned();
            let focused = stop.as_ref().is_some_and(|stop| stop.is_focused(window));
            let line = div()
                .id(SharedString::from(format!("design-file-{at}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_3))
                .h(look.length(token::H_ROW_ACTION))
                .px(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(if focused { ring } else { gpui::transparent_black() })
                .when_some(stop, |line, stop| line.track_focus(&stop))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tooltip(tip(format!("Open {}", file.path)))
                .on_click(cx.listener(move |this, _, _, cx| this.open_file(at, cx)))
                .child(glyph("file-text", look.length(token::SPACE_4), look.color(token::FG_MUTED)))
                .child(div().flex_shrink(1.).min_w_0().w(look.length(token::SPACE_12) * 10.).truncate().font_family(mono(look)).text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(file.path.clone())))
                .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(file.holds.clone())));
            labelled(line, Role::Link, file.path.clone()).into_any_element()
        });
        let said = format!("Files: {}", component.files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>().join(", "));
        Self::about_row(look, "Files", said, div().flex().flex_col().children(lines), true)
    }

    /// Tokens: a small chip for each, with a swatch of its value where it is a colour.
    fn render_tokens(component: &Component, look: &Look) -> AnyElement {
        let chips = component.tokens.iter().map(|name| {
            let swatch = look.color_named(name).ok().map(|value| div().flex_none().size(look.length(token::SPACE_3)).rounded_full().border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_DEFAULT)).bg(value));
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .h(look.length(token::H_BADGE))
                .px(look.length(token::SPACE_2))
                .rounded_full()
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_SUNKEN))
                .font_family(mono(look))
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_DEFAULT))
                .children(swatch)
                .child(SharedString::from(name.clone()))
        });
        let said = format!("Tokens: {}", component.tokens.join(", "));
        Self::about_row(look, "Tokens", said, div().flex().flex_wrap().items_center().gap(look.length(token::SPACE_2)).min_h(look.length(token::H_ROW_ACTION)).children(chips), true)
    }

    /// Changes: its latest pull requests, newest first, each with the Job that made it and when; a press opens it in Reviews.
    fn render_changes(&self, component: &Component, look: &Look, window: &Window, cx: &mut gpui::Context<Self>) -> AnyElement {
        let ring = ring_colour(look);
        let shown = &component.changes[..component.changes.len().min(super::CHANGES_SHOWN)];
        let lines = shown.iter().enumerate().map(|(at, change)| {
            let pressable = self.opens_in_reviews(change);
            let stop = self.change_stops.get(at).cloned().filter(|_| pressable);
            let focused = stop.as_ref().is_some_and(|stop| stop.is_focused(window));
            let name = format!("#{} {}", change.number, change.title);
            let line = div()
                .id(SharedString::from(format!("design-change-{at}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_3))
                .h(look.length(token::H_ROW_ACTION))
                .px(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(if focused { ring } else { gpui::transparent_black() })
                .when_some(stop, |line, stop| line.track_focus(&stop))
                .when(pressable, |line| {
                    line.cursor_pointer()
                        .hover(|style| style.bg(look.color(token::BG_HOVER)))
                        .tooltip(tip(format!("Open #{} in Reviews", change.number)))
                        .on_click(cx.listener(move |this, _, _, cx| this.open_change(at, cx)))
                })
                .text_size(look.length(token::TEXT_SM))
                .child(glyph("git-merge", look.length(token::SPACE_4), look.color(token::STEP_ADVANCED)))
                .child(div().flex_none().font_family(mono(look)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(format!("#{}", change.number))))
                .child(div().flex_shrink(1.).min_w_0().truncate().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(change.title.clone())))
                .child(div().flex_none().text_color(look.color(token::FG_MUTED)).child(SharedString::from(format!("{} \u{b7} {} ago", change.job, change.ago))));
            labelled(line, if pressable { Role::Link } else { Role::Label }, name).into_any_element()
        });
        let said = format!("Changes: {}", shown.iter().map(|change| format!("#{} {}, {}, {} ago", change.number, change.title, change.job, change.ago)).collect::<Vec<_>>().join("; "));
        Self::about_row(look, "Changes", said, div().flex().flex_col().children(lines), true)
    }

    fn render_about(&self, component: &Component, look: &Look, window: &Window, cx: &mut gpui::Context<Self>) -> AnyElement {
        let rows = div()
            .flex()
            .flex_col()
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_RAISED))
            .child(self.render_used(component, look, window, cx))
            .child(self.render_files(component, look, window, cx))
            .child(Self::render_tokens(component, look))
            .child(self.render_changes(component, look, window, cx));
        div().flex().flex_col().gap(look.length(token::SPACE_3)).child(heading(look, "design-about", "About it", None)).child(rows).into_any_element()
    }

    fn render_page(&self, at: usize, look: &Look, window: &Window, cx: &mut gpui::Context<Self>) -> AnyElement {
        let component = &self.components[at];
        div()
            .id("design-page")
            .track_focus(&self.page)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.page_scroll)
            .flex()
            .flex_col()
            .gap(look.length(token::GAP_SECTION))
            .pb(look.length(token::SPACE_8))
            .child(self.render_band(component, look, window, cx))
            .child(self.render_states(at, component, look))
            .child(self.render_about(component, look, window, cx))
            .into_any_element()
    }
}

impl Render for DesignScreen {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        let body: Div = match self.open {
            Some(at) => div().flex_1().min_h_0().flex().flex_col().child(self.render_page(at, &look, window, cx)),
            None => div().flex_1().min_h_0().flex().flex_col().gap(look.length(token::GAP_SECTION)).child(self.render_head(&look, cx)).child(self.render_grid(&look, window, cx)),
        };
        let menu = self.menu.as_ref().map(|(menu, _)| menu.clone());
        labelled(
            div()
                .id("design")
                .key_context(ActionScope::Design.key_context().unwrap_or_default())
                .track_focus(&self.within)
                .on_key_down(cx.listener(Self::on_key))
                .on_action(cx.listener(Self::on_act))
                .size_full()
                .flex()
                .flex_col()
                .px(look.length(token::SPACE_8))
                .pt(look.length(token::SPACE_6))
                .bg(look.color(token::BG_BASE))
                .font_family(sans(&look))
                .text_color(look.color(token::FG_DEFAULT))
                .child(body)
                .children(menu),
            Role::Region,
            "Design",
        )
    }
}
