//! A feature's board, in the right column where a Job opens: its heading pressed, or Enter on it. Its title, what it is, the
//! sub projects that hold it, and What holds what: a row for each Job in it saying what that Job waits on now, as its record
//! says it, with Open. ↑ and ↓ move between them, Enter presses, Esc leaves. A sub project has no board: its head opens its
//! orchestrator, whose Sub project tab holds its goal, its Jobs and Ungroup.

use super::leads::Lead;
use super::*;
use crate::parts::button::{button, Kind};

/// A Job on the board: what its row draws.
struct Holding {
    id: SharedString,
    title: SharedString,
    glyph: &'static str,
    hue: crate::look::Token,
    state: SharedString,
    holds: SharedString,
    /// The why of a clash this Job waits on, for its second line's tooltip.
    why: SharedString,
}

/// What stands in the board's place of the Jobs: them, grey shapes while the feature's library is not held yet, or a line
/// where the library answered and the feature is not in it.
enum Fill {
    Rows,
    Loading,
    Gone,
}

/// What the board draws, read from the list.
struct Read {
    stand: Fill,
    title: SharedString,
    line: SharedString,
    chips: Vec<SharedString>,
    rows: Vec<Holding>,
    /// A feature's clashes among its Jobs, under its rows.
    clashes: Vec<super::board_clashes::Clash>,
}

pub(crate) struct LeadBoard {
    list: gpui::WeakEntity<JobsList>,
    lead: Lead,
    /// The heading's words when it was pressed: all the board has to say of a feature its library does not hold yet.
    title: SharedString,
    focus: FocusHandle,
    /// The card's body, which scrolls: a row the keys move to is brought into view.
    scroll: ScrollHandle,
    /// The stop the keys are on: each row's Open by its place.
    cursor: usize,
    _watch: Subscription,
}

impl LeadBoard {
    pub(super) fn new(list: &Entity<JobsList>, lead: Lead, title: SharedString, cx: &mut Context<Self>) -> Self {
        let watch = cx.observe(list, |_, _, cx| cx.notify());
        LeadBoard { list: list.downgrade(), lead, title, focus: cx.focus_handle(), scroll: ScrollHandle::new(), cursor: 0, _watch: watch }
    }

    pub(super) fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    #[cfg(test)]
    pub(super) fn lead(&self) -> &Lead {
        &self.lead
    }

    #[cfg(test)]
    pub(super) fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }

    fn read(&self, cx: &App) -> Option<Read> {
        let list = self.list.upgrade()?;
        let list = list.read(cx);
        let live: Vec<&SessionRecord> = list.jobs.iter().filter(|job| job.state == SessionState::Live).collect();
        let holding = |job: &SessionRecord, clashes: &[super::board_clashes::Clash]| {
            let (glyph, state) = mark_of(job).map(|mark| glyph_of(mark.state, None)).unwrap_or(("circle-dot", SharedString::default()));
            let held = leads::holds(job);
            let (holds, why) = match super::board_clashes::folded(clashes, job.id.as_str()) {
                Some((line, why)) if held.is_empty() => (line, why),
                Some((line, why)) => (format!("{held} \u{b7} {line}"), why),
                None => (held, String::new()),
            };
            Holding {
                id: job.id.as_str().to_string().into(),
                title: title_of(job),
                glyph,
                hue: mark_of(job).map_or(token::FG_MUTED, |mark| hue_of(mark.state)),
                state,
                holds: holds.into(),
                why: why.into(),
            }
        };
        match &self.lead {
            Lead::Feature { project, slug } => {
                let held = list.leads.libraries.iter().any(|library| library.project == *project);
                let Some((feature, area)) = list.leads.feature(project, slug) else {
                    let (stand, line) = if held { (Fill::Gone, format!("No feature {} in this project now", self.title)) } else { (Fill::Loading, String::new()) };
                    return Some(Read { stand, title: self.title.clone(), line: line.into(), chips: Vec::new(), rows: Vec::new(), clashes: Vec::new() });
                };
                let chips = list.leads.subs.iter().filter(|sub| sub.project == *project && sub.features.iter().any(|one| one == slug)).map(leads::heading_of).collect();
                let jobs: Vec<&SessionRecord> = feature.jobs_now.iter().filter_map(|one| live.iter().find(|job| job.id == one.session_id).copied()).collect();
                let clashes = super::board_clashes::clashes_of(&jobs);
                let rows = jobs.iter().map(|job| holding(job, &clashes)).collect();
                Some(Read { stand: Fill::Rows, title: feature.title.clone().into(), line: format!("Feature \u{b7} {area}").into(), chips, rows, clashes })
            }
            Lead::SubProject { .. } | Lead::Area | Lead::NoFeature => None,
        }
    }

    /// Press the row at `at`: its Open opens its Job.
    fn press(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(read) = self.read(cx) else { return };
        let Some(list) = self.list.upgrade() else { return };
        if let Some(row) = read.rows.get(at) {
            let id = row.id.clone();
            list.update(cx, |list, cx| list.open(id, cx));
        }
    }

    fn on_key(&mut self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let rows = self.read(cx).map_or(0, |read| read.rows.len());
        match event.keystroke.key.as_str() {
            "down" | "j" => self.cursor = (self.cursor + 1).min(rows.saturating_sub(1)),
            "up" | "k" => self.cursor = self.cursor.saturating_sub(1),
            "enter" => self.press(self.cursor, cx),
            "escape" => {
                if let Some(list) = self.list.upgrade() {
                    list.update(cx, |list, cx| list.close_board(window, cx));
                }
            }
            _ => return,
        }
        // The row under the keys comes into view.
        if matches!(event.keystroke.key.as_str(), "down" | "j" | "up" | "k") && self.cursor < rows {
            self.scroll.scroll_to_item(self.cursor);
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for LeadBoard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let Some(read) = self.read(cx) else { return div().size_full().into_any_element() };
        let keyed = self.focus.is_focused(window);
        let ring = look.edge(token::FOCUS_RING).map_or(look.color(token::ACCENT), |(_, colour)| colour);
        let cursor = self.cursor.min(read.rows.len().saturating_sub(1));
        let chips = (!read.chips.is_empty()).then(|| {
            div().flex().flex_wrap().gap(look.length(token::SPACE_2)).children(read.chips.iter().enumerate().map(|(at, name)| {
                labelled(crate::parts::chip::chip(look, ("board-sub", at), look.color(token::ACCENT), Some("boxes"), name.clone()), Role::Label, format!("In {name}"))
            }))
        });
        let holds = read.rows.into_iter().enumerate().map(|(at, row)| {
            let open = labelled(
                button(look, ("board-open", at), Kind::Secondary, None, "Open", false)
                    .when(keyed && cursor == at, |button| button.border_color(ring))
                    .on_click(cx.listener(move |this, _, _, cx| this.press(at, cx))),
                Role::Button,
                format!("Open {}", row.title),
            );
            let state = row.state.clone();
            let why = row.why.clone();
            labelled(
                div()
                    .id(("board-row", at))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_2))
                    .when(at > 0, |line| line.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
                    .child(labelled(
                        div()
                            .id(("board-state", at))
                            .flex_none()
                            .child(svg().path(icon_path(row.glyph)).size(look.length(token::SPACE_4)).text_color(look.color(row.hue)))
                            .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(state.clone()).build(window, cx)),
                        Role::Image,
                        row.state.clone(),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(look.length(token::SPACE_1))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap(look.length(token::SPACE_2))
                                    .child(div().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_DEFAULT)).child(row.title.clone())),
                            )
                            .child(
                                div()
                                    .id(("board-holds", at))
                                    .truncate()
                                    .text_size(look.length(token::TEXT_XS))
                                    .text_color(look.color(token::FG_MUTED))
                                    .child(row.holds.clone())
                                    .when(!why.is_empty(), |line| line.tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(why.clone()).build(window, cx))),
                            ),
                    )
                    .child(open),
                Role::Row,
                format!("{}, {}", row.title, row.holds),
            )
        });
        let (gone, loading) = (matches!(read.stand, Fill::Gone), matches!(read.stand, Fill::Loading));
        // Grey shapes where the rows will be, until the library is read: the width of a title and of what it waits on.
        let bones = loading.then(|| {
            let row = |at: usize| {
                div()
                    .id(("board-bone", at))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_2))
                    .child(crate::settings::view::bone(look, look.length(token::SPACE_4), look.length(token::SPACE_4)))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(look.length(token::SPACE_1))
                            .child(crate::settings::view::bone(look, look.length(token::SPACE_12) * 3., look.length(token::SPACE_3)))
                            .child(crate::settings::view::bone(look, look.length(token::SPACE_12) * 2., look.length(token::SPACE_3))),
                    )
            };
            labelled(div().id("board-loading").flex_none().flex().flex_col().children((0..3).map(row)), Role::Image, "Loading")
        });
        let card = (!gone).then(|| {
            // The card keeps the space the window leaves it and its head stays put; its body scrolls.
            crate::parts::card::card(look, "what-holds-what", None)
                .min_h_0()
                .child(crate::parts::card::head(look, "what-holds-what-head", None, "What holds what"))
                .child(
                    crate::parts::card::body(look, "what-holds-what-body")
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .gap(look.length(token::SPACE_1))
                        .children(holds)
                        .children(read.clashes.iter().filter(|clash| clash.open()).enumerate().map(|(at, clash)| super::board_clashes::clash_row(look, at, clash)))
                        .children(bones),
                )
        });
        let line = div().text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child(read.line.clone());
        let line = if gone { labelled(line.id("board-gone"), Role::Label, read.line.clone()).into_any_element() } else { line.into_any_element() };
        labelled(
            div()
                .id("lead-board")
                .key_context("board")
                .track_focus(&self.focus)
                .on_key_down(cx.listener(Self::on_key))
                .size_full()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_4))
                .p(look.length(token::SPACE_6))
                .font_family(look.font_stack(token::FONT_SANS).into_iter().next().unwrap_or_default())
                .text_color(look.color(token::FG_DEFAULT))
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_2))
                        .child(labelled(
                            div().id("board-title").text_size(look.length(token::TEXT_XL)).line_height(look.length(token::LEADING_XL)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(read.title.clone()),
                            Role::Heading,
                            read.title.clone(),
                        ))
                        .child(line)
                        .children(chips),
                )
                .children(card),
            Role::Region,
            read.title,
        )
        .into_any_element()
    }
}
