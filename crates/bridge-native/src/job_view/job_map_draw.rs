//! The map of the Jobs below a Job, drawn: one surface pinned under the thread's header, whose first line is the card's header
//! and which opens downward to the card's body, which the Child Jobs tab draws too. One body, two places (`job_map.rs` sorts
//! what it draws).
//!
//! **The map is Fleet's and is read, never kept**: `get_job_map` when the Job is shown, again on each `job_map.changed` and
//! on a resync (`fleet.rs`, `read_job_map`). Every box and every row is a Job and a press opens it; the arrow keys move
//! between them and Enter opens one. A state is a registry glyph with a tooltip.
//!
//! **Boxes are tints, not frames.** Now and Next are boxes in a grid of two, each a tint of its state's hue over the sunken
//! ground, with no border and no stripe; Later and Done are rows on one grid of glyph, title, meta and pull request.

use std::{rc::Rc, sync::Arc};

use chrono::Utc;
use gpui::{div, prelude::*, AnyElement, App, Context, Div, FontFeatures, FontWeight, Hsla, KeyDownEvent, Pixels, Role, SharedString, Window};
use ipc::{JobMap, JobMapBand, JobMapEdge, JobMapNode, JobMapPull, JobMapPullState, JobMapState};

use super::job_map::{self as model};
use super::rows::{chevron, glyph, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, ActiveLook as _, Look};

fn dot_hue(look: &Look, state: JobMapState) -> Hsla {
    look.color(model::state_look(state).1)
}

/// A box's fill: its state's hue mixed a little into the sunken ground, more for the box of the Job the thread is of.
fn tint(look: &Look, hue: Hsla, this: bool) -> Hsla {
    look.color(token::BG_SUNKEN).blend(hue.opacity(if this { 0.22 } else { 0.12 }))
}

/// A part of a folded line that is drawn whole where it fits and not at all where it does not, never clipped partway. It is a
/// wrapping line one row tall: where the part is wider than the room, it wraps under the line and the clip hides all of it.
fn drops_whole(look: &Look, shrink: f32, part: impl IntoElement) -> Div {
    let row = look.length(token::H_ROW_ACTION);
    div().flex_shrink(shrink).min_w_0().h(row).overflow_hidden().flex().flex_wrap().content_start().items_center().child(div().flex_none().h(row)).child(part)
}

/// The glyph column every row of the card shares: 18 px, so a title starts at the same place in a box and in a row.
fn lead_width(look: &Look) -> Pixels {
    look.length(token::SPACE_4) + look.length(token::BORDER_WIDTH) * 2.
}

/// The fixed right column of a row, which holds its pull request: 64 px.
fn pull_width(look: &Look) -> Pixels {
    look.length(token::SPACE_12) + look.length(token::SPACE_4)
}

/// What a box's lines under its title are indented by: the glyph column and the gap after it.
fn indent(look: &Look) -> Pixels {
    lead_width(look) + look.length(token::SPACE_2)
}

/// How fast the parts of a folded line give up their width on a narrow card. The "asks you" chip goes first, then the "Started by"
/// label, and the starter's title in a tree path truncates before the Job's own; each of the first two is drawn whole or not at all.
const ASKS_DROPS_FIRST: f32 = 1000.;
const LABEL_DROPS_SECOND: f32 = 500.;
const PARENT_TITLE_SHRINKS_FIRST: f32 = 4.;

/// How much of its ink the rest of the starter's map keeps in the tree, so the Job the thread is of reads first.
const DIMMED: f32 = 0.55;

/// What a card's header calls it: the Jobs the Job started, the Job that started it, or both as one path.
enum Head {
    Started,
    StartedBy(SharedString),
    /// A Job that was started and has started Jobs: its starter's title, then its own.
    Tree(SharedString, SharedString),
}

impl JobView {
    /// The map of the Jobs below `id`: Fleet's, or on mock data the scenario's. `None` until it has been read.
    pub(super) fn job_map_of<'a>(&'a self, id: &str, cx: &'a App) -> Option<&'a JobMap> {
        match &self.fleet {
            Some(fleet) => fleet.read(cx).held().job_maps.get(id),
            None => self.job_maps_state.mock.iter().find(|map| map.session_id.as_str() == id),
        }
    }

    /// Ask Fleet for the Job's map once it is on screen; `job_map.changed` keeps it current after.
    pub(super) fn want_job_map(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        if self.shown.as_ref() != Some(id) {
            return;
        }
        if let Some(fleet) = self.fleet.clone() {
            // The starter's map too: the Started by card draws it.
            let starter = self.record(id, cx).and_then(|job| job.attachments.iter().find(|one| one.kind == "started_by")).map(|one| one.target.clone());
            fleet.update(cx, |fleet, cx| {
                fleet.read_job_map(id, cx);
                if let Some(starter) = &starter {
                    fleet.read_job_map(starter, cx);
                }
            });
        }
    }

    fn toggle_map(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.job_maps_state.open.remove(id) {
            self.job_maps_state.open.insert(id.to_string());
        }
        cx.notify();
    }

    /// Resume a Job the map shows paused: the act the Job's own head and the Jobs list's menu send.
    fn resume_child(&mut self, job: &str, window: &mut Window, cx: &mut Context<Self>) {
        let session_id = Self::session_id(&SharedString::from(job.to_string()));
        self.post("/sessions/resume".into(), ipc::encode(&ipc::ResumeSession { session_id }), window, cx, Box::new(|_, _, _, cx| cx.notify()));
    }

    /// The number the card draws: the press in flight while the map still says what it said before, else the map's own.
    fn shown_places(&self, map: &JobMap) -> u8 {
        match self.job_maps_state.places.get(map.session_id.as_str()) {
            Some(&(from, to)) if map.places == from => to,
            _ => map.places,
        }
    }

    /// Set how many Jobs below `job` run at once. The number rises at once and Fleet's map confirms it; a refusal puts it back
    /// and is said in a toast, as a press Fleet did not take is.
    fn change_places(&mut self, job: &str, from: u8, to: u8, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.job_maps_state.places.get(job).filter(|(was, _)| *was == from).map_or(from, |(was, _)| *was);
        self.job_maps_state.places.insert(job.to_string(), (held, to));
        cx.notify();
        let body = ipc::encode(&ipc::ChangePlaces { session_id: Some(Self::session_id(&SharedString::from(job.to_string()))), places: to });
        let job = job.to_string();
        self.post(
            "/sessions/change_places".into(),
            body,
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                if let Err(why) = answer {
                    this.job_maps_state.places.remove(&job);
                    this.tell_failed("The places were not changed", why, cx);
                }
                cx.notify();
            }),
        );
    }

    /// A press in flight is done once the map says anything but what it said before it.
    pub(super) fn places_settled(&mut self, cx: &App) {
        let Some(fleet) = self.fleet.clone() else { return };
        let held = fleet.read(cx).held();
        self.job_maps_state.places.retain(|job, (from, _)| held.job_maps.get(job).is_some_and(|map| map.places == *from));
    }

    // ---- the pinned surfaces -----------------------------------------------------------------

    /// The Job that started this one, as the card names it: its id and its title from the Jobs the app holds. None where it has no
    /// title yet, for a card never names a bare id.
    fn starter_of(&self, id: &str, cx: &App) -> Option<(String, SharedString)> {
        let (parent, title) = model::starter(self.record(id, cx)?, |other| self.record(other, cx))?;
        Some((parent, title.into()))
    }

    /// The Job's `Started by` card draws: it was started, the starter has a title, and the starter's map has been read and has a
    /// node. Then the thread's ledger line of the same Job is not drawn.
    pub(super) fn started_by_card_draws(&self, id: &str, cx: &App) -> bool {
        self.starter_of(id, cx).is_some_and(|(parent, _)| self.job_map_of(&parent, cx).is_some_and(|map| !map.nodes.is_empty()))
    }

    /// What stands under the thread's header: this Job's `Jobs it started` card, or its `Started by` card, or where it has both,
    /// the one tree card. Nothing for a Job with neither.
    pub(super) fn render_map_pin(&self, id: &SharedString, cx: &Context<Self>) -> Option<AnyElement> {
        let look = cx.look();
        if let Some(tree) = self.tree_card(id, look, cx) {
            return Some(div().flex_none().flex().flex_col().child(tree).into_any_element());
        }
        let own = self.own_card(id, look, cx);
        let by = self.starter_of(id, cx).and_then(|(parent, title)| {
            let map = self.job_map_of(&parent, cx).filter(|map| !map.nodes.is_empty())?;
            Some(self.map_card(look, format!("by:{id}"), "by", Head::StartedBy(title), map, None, Some(id.as_ref()), cx))
        });
        if own.is_none() && by.is_none() {
            return None;
        }
        Some(div().flex_none().flex().flex_col().children(own).children(by).into_any_element())
    }

    /// The one card of a Job that was started and has started Jobs: its starter's map with this Job's box first, and this Job's
    /// own Jobs inside it. None until both maps are read, and where the starter's map does not hold this Job.
    fn tree_card(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let (parent, title) = self.starter_of(id, cx)?;
        let above = self.job_map_of(&parent, cx).filter(|map| !map.nodes.is_empty())?;
        let own = self.job_map_of(id, cx).filter(|map| !map.nodes.is_empty())?;
        let mine = above.nodes.iter().find(|node| node.session_id.as_ref().is_some_and(|job| job.as_str() == id.as_ref()))?;
        Some(self.map_card(look, id.to_string(), "tree", Head::Tree(title, mine.title.clone().into()), above, Some(own), Some(id.as_ref()), cx))
    }

    /// The card of the Jobs this one started: its map, or the shape of one until the map is read.
    fn own_card(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        match self.job_map_of(id, cx) {
            Some(map) if map.nodes.is_empty() => None,
            Some(map) => Some(self.map_card(look, id.to_string(), "pin", Head::Started, map, None, None, cx)),
            // A Job known to have started others draws the surface's shape until its map is read.
            None => (!self.children_of(id, cx).is_empty()).then(|| {
                let bar = div().p(look.length(token::SPACE_3)).child(skeleton_bar(look, 0.5));
                self.map_pin_frame(look, vec![bar.into_any_element()])
            }),
        }
    }

    /// One surface: a header line that is the card's header, and under it the card's body while it is open. `uid` tells this
    /// card's elements and its open state from the Job's other card; `this` is the Job the thread is of, marked where the map holds
    /// it; `own` is the map of that Job's own Jobs, which the tree draws inside its box.
    #[allow(clippy::too_many_arguments)]
    fn map_card(&self, look: &Look, uid: String, place: &str, head: Head, map: &JobMap, own: Option<&JobMap>, this: Option<&str>, cx: &Context<Self>) -> AnyElement {
        let open = self.job_maps_state.open.contains(uid.as_str());
        let now = Utc::now();
        // Folded, the line says who asks the person, else the newest working Job and its step; open, the card says both.
        let amber = look.color(token::STATUS_AWAITING_REVIEW);
        let asks = model::asking(map).filter(|_| !open).map(|node| {
            let said = format!("{} asks you", node.title);
            drops_whole(
                look,
                ASKS_DROPS_FIRST,
                labelled(
                    div()
                        .id(SharedString::from(format!("map-asks:{uid}")))
                        .flex_none()
                        .max_w(look.length(token::SPACE_12) * 5.)
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_1))
                        .px(look.length(token::SPACE_2))
                        .h(look.length(token::H_BADGE))
                        .rounded(look.length(token::RADIUS_MD))
                        .bg(look.color(token::STATUS_AWAITING_REVIEW_BG))
                        .text_size(look.length(token::TEXT_XS))
                        .text_color(amber)
                        .tooltip(tip(said.clone()))
                        .child(glyph(look, "message-circle-question-mark", Size::Small, amber))
                        .child(div().min_w_0().truncate().child(SharedString::from(said.clone()))),
                    Role::Status,
                    said,
                ),
            )
        });
        let step = div()
            .min_w_0()
            .flex_1()
            .truncate()
            .text_size(look.length(token::TEXT_XS))
            .text_color(look.color(token::FG_MUTED))
            .children((!open && asks.is_none()).then(|| model::newest_working(map)).flatten().map(SharedString::from));
        // Folded, a dot for each Job still going, up to a dozen; one mark for every Job that is done, and one for the rest.
        let fold = model::fold(map, this);
        let dots = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .children(fold.dots.iter().map(|node| {
                let (_, _, words) = model::state_look(node.state);
                let said = format!("{}, {}", node.title, words.to_lowercase());
                let hue = dot_hue(look, node.state);
                let size = look.length(token::SPACE_2);
                let dot = div().id(SharedString::from(format!("map-dot:{uid}:{}", node.id))).flex_none().size(size).rounded_full();
                let dot = if node.state == JobMapState::Planned { dot.border(look.length(token::BORDER_WIDTH)).border_dashed().border_color(hue) } else { dot.bg(hue) };
                let is_this = this.is_some() && node.session_id.as_ref().map(|job| job.as_str()) == this;
                if is_this {
                    // This Job's dot: a gap of two, then a ring in its hue.
                    div()
                        .id(SharedString::from(format!("map-this-dot:{uid}")))
                        .flex_none()
                        .p(look.length(token::BORDER_WIDTH) * 2.)
                        .rounded_full()
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(hue)
                        .tooltip(tip(format!("{said}, this Job")))
                        .child(dot)
                        .into_any_element()
                } else {
                    dot.tooltip(tip(said)).into_any_element()
                }
            }))
            .children(fold.more.then(|| {
                labelled(
                    div().id(SharedString::from(format!("map-more:{uid}"))).flex_none().tooltip(tip("More in the map")).child(glyph(look, "ellipsis", Size::Small, look.color(token::FG_MUTED))),
                    Role::Status,
                    "More in the map",
                )
            }))
            .children(fold.done.then(|| {
                labelled(
                    div().id(SharedString::from(format!("map-done:{uid}"))).flex_none().tooltip(tip("Done Jobs")).child(glyph(look, "circle-check", Size::Small, dot_hue(look, JobMapState::Merged))),
                    Role::Status,
                    "Done Jobs",
                )
            }));
        let key = uid.clone();
        let press = uid.clone();
        let state = if open { "open" } else { "folded" };
        let verb = if open { "Fold" } else { "Open" };
        let (name, said) = match &head {
            Head::Started => (format!("Jobs it started, {state}"), format!("{verb} the Jobs it started")),
            Head::StartedBy(title) => (format!("Started by {title}, {state}"), format!("{verb} the Jobs {title} started")),
            Head::Tree(parent, this) => (format!("{this}, started by {parent}, {state}"), format!("{verb} the Jobs {parent} started")),
        };
        let heading = FontWeight(look.number(token::WEIGHT_HEADING));
        let words = |text: SharedString, ink: Hsla| div().min_w_0().truncate().text_size(look.length(token::TEXT_XS)).text_color(ink).child(text);
        // The words that drop out whole on a narrow line come first and the title after them, which truncates last.
        let (before, title) = match &head {
            Head::Started => (None, words("Jobs it started".into(), look.color(token::FG_DEFAULT)).font_weight(heading).into_any_element()),
            Head::StartedBy(title) => (
                Some(drops_whole(look, LABEL_DROPS_SECOND, div().flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child("Started by"))),
                words(title.clone(), look.color(token::FG_DEFAULT)).font_weight(heading).into_any_element(),
            ),
            Head::Tree(parent, this) => (
                None,
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .child(words(parent.clone(), look.color(token::FG_MUTED)).flex_shrink(PARENT_TITLE_SHRINKS_FIRST))
                    .child(div().flex_none().child(glyph(look, "chevron-right", Size::Small, look.color(token::FG_MUTED))))
                    .child(words(this.clone(), look.color(token::FG_DEFAULT)).font_weight(heading))
                    .into_any_element(),
            ),
        };
        let line = labelled(
            div()
                .id(SharedString::from(format!("map-pin:{uid}")))
                .flex_none()
                .overflow_hidden()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .h(look.length(token::H_ROW_ACTION))
                .px(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_LG))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tab_index(0)
                .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
                .tooltip(tip(said))
                .child(div().w(lead_width(look)).flex_none().flex().justify_center().child(glyph(look, "git-branch", Size::Large, look.color(token::FG_MUTED))))
                .children(before)
                .child(title)
                .children(asks)
                .child(step)
                .child(dots)
                .child(chevron(look, open))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") && !event.keystroke.modifiers.modified() {
                        cx.stop_propagation();
                        this.toggle_map(&key, cx);
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_map(&press, cx))),
            Role::Button,
            name,
        )
        .into_any_element();
        let body = open.then(|| {
            div()
                .id(SharedString::from(format!("map-card:{uid}")))
                .flex_none()
                .max_h(look.length(token::SPACE_12) * 12.)
                .overflow_y_scroll()
                .px(look.length(token::SPACE_3))
                .pt(look.length(token::SPACE_1))
                .pb(look.length(token::SPACE_3))
                .child(self.map_body(place, map, matches!(head, Head::Started), now, this, own, look, cx))
                .into_any_element()
        });
        self.map_pin_frame(look, [line].into_iter().chain(body).collect())
    }

    /// The one surface: a step above the thread, rounded, with no border, as wide as the thread's own column.
    fn map_pin_frame(&self, look: &Look, parts: Vec<AnyElement>) -> AnyElement {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .mx(look.length(token::SPACE_4))
            .mt(look.length(token::SPACE_2))
            .mb(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_LG))
            // The thread itself is BG_RAISED, so the card takes the next step up or only its hovered head shows.
            .bg(look.color(token::BG_OVERLAY))
            .children(parts)
            .into_any_element()
    }

    // ---- the Child Jobs tab ------------------------------------------------------------------

    /// The tab: the card's body. A Job that started none draws nothing; one whose map is not read yet draws its shapes.
    pub(super) fn pane_children(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let body = match self.job_map_of(id, cx) {
            Some(map) if map.nodes.is_empty() => return None,
            Some(map) => self.map_body("tab", map, true, Utc::now(), None, None, look, cx),
            None if self.children_of(id, cx).is_empty() => return None,
            None => div().flex().flex_col().gap(look.length(token::SPACE_3)).child(skeleton_bar(look, 0.3)).child(skeleton_bar(look, 0.9)).child(skeleton_bar(look, 0.7)).into_any_element(),
        };
        Some(labelled(div().id(SharedString::from(format!("pane-children:{id}"))).flex().flex_col().p(look.length(token::SPACE_2)).child(body), Role::Group, "Child Jobs").into_any_element())
    }

    // ---- the body ----------------------------------------------------------------------------

    /// The bands, top to bottom; a band with nothing in it is not drawn. `place` tells the two draws of one map apart, so their
    /// elements never share an id. With `own` set the map is the starter's of the Job the thread is of, drawn as the tree: that
    /// Job's box first in its band and across the card, its own Jobs inside it, and every other box and row dimmed.
    #[allow(clippy::too_many_arguments)]
    fn map_body(&self, place: &str, map: &JobMap, stepper: bool, now: chrono::DateTime<Utc>, this: Option<&str>, own: Option<&JobMap>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let mut shape = model::shape(map);
        let gap = look.length(token::SPACE_3);
        // Two to a row where the card has the thread's width; the rail's column is too narrow for a box to read, so one.
        let per_row = if place == "tab" { 1 } else { 2 };
        let dim = own.is_some();
        let mut mine = own.zip(this).and_then(|(own, job)| shape.take(job).map(|node| (node.band, self.this_box(place, node, own, now, look, cx))));
        let mut first = |band: JobMapBand| if mine.as_ref().is_some_and(|(at, _)| *at == band) { mine.take().map(|(_, drawn)| drawn) } else { None };
        let mut bands: Vec<AnyElement> = Vec::new();
        let first_now = first(JobMapBand::Now);
        if !shape.now.is_empty() || first_now.is_some() {
            let cells = shape.now.iter().map(|boxed| self.job_box(place, boxed.node, &boxed.inside, map, now, this, dim, look, cx)).collect::<Vec<_>>();
            let rows = stacked(first_now, (!cells.is_empty()).then(|| grid(cells, gap, per_row)), gap);
            // Only the Job the map is of sets its number: the family card names it and holds no control.
            if stepper {
                bands.push(band_with(look, "NOW \u{b7}".into(), Some(self.places_stepper(place, map, look, cx)), rows));
            } else {
                bands.push(band(look, format!("NOW \u{b7} {} at a time", map.places), rows));
            }
        }
        let first_next = first(JobMapBand::Next);
        if !shape.next.is_empty() || first_next.is_some() {
            let cells = shape.next.iter().map(|node| self.job_box(place, node, &[], map, now, this, dim, look, cx)).collect::<Vec<_>>();
            bands.push(band(look, "NEXT \u{b7} in order".into(), stacked(first_next, (!cells.is_empty()).then(|| grid(cells, gap, per_row)), gap)));
        }
        let first_later = first(JobMapBand::Later);
        if !shape.later.is_empty() || first_later.is_some() {
            bands.push(band(look, "LATER \u{b7} planned".into(), stacked(first_later, (!shape.later.is_empty()).then(|| self.job_lines(place, &shape.later, map, dim, look, cx)), gap)));
        }
        let first_done = first(JobMapBand::Done);
        if !shape.done.is_empty() || first_done.is_some() {
            bands.push(band(look, "DONE".into(), stacked(first_done, (!shape.done.is_empty()).then(|| self.job_lines(place, &shape.done, map, dim, look, cx)), gap)));
        }
        div().flex().flex_col().gap(look.length(token::SPACE_4)).children(bands).into_any_element()
    }

    /// The box of the Job the thread is of in its starter's map: first in its band and across the card, its hue's tint at the
    /// strong step with a hairline outline all round, and under its steps the Jobs it started, with the number it runs at once.
    fn this_box(&self, place: &str, node: &JobMapNode, own: &JobMap, now: chrono::DateTime<Utc>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (_, hue_token, _) = model::state_look(node.state);
        let hue = look.color(hue_token);
        let key = format!("{place}:{}", node.id);
        let order = node.order.filter(|_| matches!(node.state, JobMapState::Queued | JobMapState::Held));
        let under = |part: AnyElement| div().pl(indent(look)).child(part).into_any_element();
        let content = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .child(self.title_row(&key, node, order, true, look))
            .children(track_row(look, node, hue).map(under))
            .children(self.status_line(&key, node, hue, now, look, cx).map(under))
            .child(self.own_jobs(place, own, now, look, cx));
        self.node_frame(&key, node, content.into_any_element(), tint(look, hue, true), Some(hue), false, look, cx)
    }

    /// What a Job started, inside its own box: a band's head with its stepper, then a compact row for each Job, its done Jobs folded
    /// into one row where there are more than a few.
    fn own_jobs(&self, place: &str, own: &JobMap, now: chrono::DateTime<Utc>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = format!("{place}-own");
        let nodes = model::started_here(own);
        let (done, live): (Vec<&JobMapNode>, Vec<&JobMapNode>) = nodes.into_iter().partition(|node| node.band == JobMapBand::Done);
        let fold = done.len() > model::MOST_DONE_ROWS;
        let rows = live
            .iter()
            .chain(done.iter().filter(|_| !fold))
            .map(|node| self.own_row(&key, node, own, now, look, cx))
            .chain((fold && !done.is_empty()).then(|| done_row(look, &key)))
            .collect::<Vec<_>>();
        band_with(look, "JOBS IT STARTED \u{b7}".into(), Some(self.places_stepper(&key, own, look, cx)), div().flex().flex_col().gap(look.length(token::SPACE_1)).children(rows).into_any_element())
    }

    /// A Job inside the Job the thread is of, compact: its state's glyph (or its place in the queue), its title, one line of what
    /// it is doing or why it waits, and the pull request of one that is done.
    fn own_row(&self, key: &str, node: &JobMapNode, own: &JobMap, now: chrono::DateTime<Utc>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (_, hue_token, words) = model::state_look(node.state);
        let hue = look.color(hue_token);
        let name = format!("{}, {}", node.title, words.to_lowercase());
        let order = node.order.filter(|_| matches!(node.state, JobMapState::Queued | JobMapState::Held));
        let since = node.activity.as_ref().and_then(|activity| activity.since.as_ref()).and_then(|since| model::elapsed(since.as_str(), now));
        let (meta, ink) = match node.state {
            JobMapState::Working => (node.activity.as_ref().map(|activity| activity.text.clone()), look.color(token::FG_MUTED)),
            JobMapState::Stuck => (node.activity.as_ref().map(|activity| activity.text.clone()), hue),
            JobMapState::Asking => (node.ask.as_ref().map(|ask| ask.text.clone()), look.color(token::FG_DEFAULT)),
            JobMapState::Paused => (Some(since.map_or("Paused by you".to_string(), |since| format!("Paused by you \u{b7} {since}"))), look.color(token::FG_MUTED)),
            JobMapState::Held => (Some("On its start card".to_string()), look.color(token::FG_MUTED)),
            JobMapState::Queued | JobMapState::Planned => {
                let waits: Vec<String> = model::into_node(own, node).iter().map(|edge| model::wait_words(own, edge)).collect();
                ((!waits.is_empty()).then(|| format!("after {}", waits.join(", "))), look.color(token::FG_MUTED))
            }
            JobMapState::Merged | JobMapState::Ended => (None, look.color(token::FG_MUTED)),
        };
        let open = node.session_id.as_ref().map(|job| job.as_str().to_string());
        let press = open.clone();
        let row = div()
            .id(SharedString::from(format!("map-own:{key}:{}", node.id)))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_2))
            .h(look.length(token::H_ROW_ACTION))
            .rounded(look.length(token::RADIUS_MD))
            .bg(look.color(token::BG_BASE))
            .text_size(look.length(token::TEXT_XS))
            .tab_index(0)
            .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
            .tooltip(tip(name.clone()))
            .child(state_lead(look, key, node, order, Size::Small))
            .child(div().min_w_0().flex_shrink(4.).truncate().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(node.title.clone())))
            .child(div().min_w_0().flex_1().truncate().text_size(look.length(token::TEXT_2XS)).text_color(ink).children(meta.map(SharedString::from)))
            .children(node.pull.as_ref().filter(|_| node.band == JobMapBand::Done).map(|pull| div().flex_none().child(pull_number(look, &format!("{key}:{}", node.id), pull))))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| this.map_key(event, press.as_deref(), window, cx)));
        let row = if open.is_some() {
            row.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))).on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                if let Some(job) = &open {
                    this.open_job(job.clone(), cx);
                }
            }))
        } else {
            row
        };
        labelled(row, Role::Button, name).into_any_element()
    }

    /// `[-] 2 at a time [+]`, in the Now band's head: the number of Jobs below this one that run at once, which its person sets
    /// from 1 to 8. Plain words in the card's ink, so only the band's name stays small capitals.
    fn places_stepper(&self, place: &str, map: &JobMap, look: &Look, cx: &Context<Self>) -> AnyElement {
        let job = map.session_id.as_str();
        let at = self.shown_places(map);
        let said = format!("{at} at a time");
        let less = self.places_button(place, job, map.places, "minus", "Fewer at once", at.saturating_sub(1), at <= 1, look, cx);
        let more = self.places_button(place, job, map.places, "plus", "More at once", at + 1, at >= 8, look, cx);
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .font_weight(FontWeight(look.number(token::WEIGHT_BODY)))
            .text_color(look.color(token::FG_DEFAULT))
            .child(less)
            .child(labelled(div().id(SharedString::from(format!("map-places:{place}:{job}"))).flex_none().child(SharedString::from(said.clone())), Role::Status, said))
            .child(more)
            .into_any_element()
    }

    /// One of the stepper's two squares. Off, it draws in the faint ink and does nothing, but stays on the Tab path so focus is
    /// never lost when a press reaches an end.
    #[allow(clippy::too_many_arguments)]
    fn places_button(&self, place: &str, job: &str, from: u8, glyph_name: &'static str, name: &'static str, to: u8, off: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let act: MapAct = {
            let job = job.to_string();
            Rc::new(move |this, window, cx| this.change_places(&job, from, to, window, cx))
        };
        let by_key = act.clone();
        let ink = look.color(if off { token::FG_SUBTLE } else { token::FG_DEFAULT });
        labelled(
            div()
                .id(SharedString::from(format!("map-places-{glyph_name}:{place}:{job}")))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(lead_width(look))
                .rounded(look.length(token::RADIUS_SM))
                .bg(look.color(token::BG_SUNKEN))
                .tab_index(0)
                .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
                .tooltip(tip(name))
                .child(glyph(look, glyph_name, Size::Small, ink))
                .when(!off, |button| {
                    button
                        .cursor_pointer()
                        .hover(|style| style.bg(look.color(token::BG_HOVER)))
                        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                            if matches!(event.keystroke.key.as_str(), "enter" | "space") && !event.keystroke.modifiers.modified() {
                                cx.stop_propagation();
                                by_key(this, window, cx);
                            }
                        }))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            act(this, window, cx);
                        }))
                })
                .when(off, |button| button.cursor_default()),
            Role::Button,
            name,
        )
        .into_any_element()
    }

    /// One Job of Now or Next as a box: its title row, its steps, then the one line of what it is doing, what it asks, what it
    /// waits on or why it is held; and the Jobs it started that run inside it.
    #[allow(clippy::too_many_arguments)]
    fn job_box(&self, place: &str, node: &JobMapNode, inside: &[&JobMapNode], map: &JobMap, now: chrono::DateTime<Utc>, this: Option<&str>, dim: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (_, hue_token, _) = model::state_look(node.state);
        let hue = look.color(hue_token);
        let key = format!("{place}:{}", node.id);
        // The Job the thread is of, in its starter's map: a stronger tint and a chip.
        let is_this = this.is_some() && node.session_id.as_ref().map(|job| job.as_str()) == this;
        let queued = matches!(node.state, JobMapState::Queued | JobMapState::Held);
        let order = node.order.filter(|_| queued);
        let under = |part: AnyElement| div().pl(indent(look)).child(part).into_any_element();
        let waits = model::into_node(map, node);
        let chips = (queued && !waits.is_empty()).then(|| under(div().flex().flex_wrap().gap(look.length(token::SPACE_1)).children(waits.iter().map(|edge| wait_chip(look, &key, map, edge))).into_any_element()));
        let content = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .child(self.title_row(&key, node, order, is_this, look))
            .children(chips)
            .children(track_row(look, node, hue).map(under))
            .children(self.status_line(&key, node, hue, now, look, cx).map(under))
            .children(inside.iter().map(|inner| under(self.inner_row(&key, inner, look, cx))));
        self.node_frame(&key, node, content.into_any_element(), tint(look, hue, is_this), None, dim, look, cx)
    }

    /// The line under a box's steps, by state: the question and Answer; what the Job is doing; why it is stuck; how long it has
    /// been paused, with Resume; or that it sits on its start card. A queued Job has none: its waits are the chips above.
    fn status_line(&self, key: &str, node: &JobMapNode, hue: Hsla, now: chrono::DateTime<Utc>, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let line = || div().flex().items_center().gap(look.length(token::SPACE_2)).min_w_0();
        let muted = |text: String| div().min_w_0().flex_1().truncate().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(text));
        let open = node.session_id.as_ref().map(|job| job.as_str().to_string());
        let since = |node: &JobMapNode| node.activity.as_ref().and_then(|activity| activity.since.as_ref()).and_then(|since| model::elapsed(since.as_str(), now));
        match node.state {
            JobMapState::Asking => {
                let ask = node.ask.as_ref()?;
                let said = div().min_w_0().flex_1().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(ask.text.clone()));
                let job = open.clone();
                let act: MapAct = Rc::new(move |this, _, cx| {
                    if let Some(job) = &job {
                        this.open_job(job.clone(), cx);
                    }
                });
                let answer = self.map_button(format!("map-answer:{key}"), "Answer", format!("Answer {}", node.title), format!("Open {} on its question", node.title), hue, act, look, cx);
                Some(line().child(said).child(answer).into_any_element())
            }
            JobMapState::Working => {
                let activity = node.activity.as_ref()?;
                let text = match since(node) {
                    Some(since) => format!("{} \u{b7} {since}", activity.text),
                    None => activity.text.clone(),
                };
                Some(line().child(muted(text)).into_any_element())
            }
            JobMapState::Stuck => {
                let activity = node.activity.as_ref()?;
                Some(line().child(div().min_w_0().flex_1().truncate().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(hue).child(SharedString::from(activity.text.clone()))).into_any_element())
            }
            JobMapState::Paused => {
                let said = match since(node) {
                    Some(since) => format!("Paused by you \u{b7} {since}"),
                    None => "Paused by you".to_string(),
                };
                let job = open.clone()?;
                let act: MapAct = Rc::new(move |this, window, cx| this.resume_child(&job, window, cx));
                let resume = self.map_button(format!("map-resume:{key}"), "Resume", format!("Resume {}", node.title), format!("Resume {}", node.title), hue, act, look, cx);
                Some(line().child(muted(said)).child(resume).into_any_element())
            }
            JobMapState::Held => Some(line().child(muted("On its start card".to_string())).into_any_element()),
            _ => None,
        }
    }

    /// A button inside a box, filled with the box's hue. A press, Enter or Space does its own act and never opens the box.
    fn map_button(&self, id: String, text: &'static str, name: String, tooltip: String, hue: Hsla, act: MapAct, look: &Look, cx: &Context<Self>) -> AnyElement {
        let by_key = act.clone();
        labelled(
            div()
                .id(SharedString::from(id))
                .flex_none()
                .flex()
                .items_center()
                .px(look.length(token::SPACE_3))
                .h(look.length(token::H_CONTROL_SM))
                .rounded(look.length(token::RADIUS_MD))
                .bg(hue)
                .text_size(look.length(token::TEXT_XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(look.color(token::FG_INVERSE))
                .cursor_pointer()
                .tab_index(0)
                .focus_visible(|style| style.border_2().border_color(look.color(token::ACCENT)))
                .tooltip(tip(tooltip))
                .child(text)
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") && !event.keystroke.modifiers.modified() {
                        cx.stop_propagation();
                        by_key(this, window, cx);
                    }
                }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    act(this, window, cx);
                })),
            Role::Button,
            name,
        )
        .into_any_element()
    }

    /// A Job inside its starter's box: a small flat row, `Vault probe · Build`.
    fn inner_row(&self, key: &str, node: &JobMapNode, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (glyph_name, hue_token, words) = model::state_look(node.state);
        let said = match model::step_of(node) {
            Some(step) => format!("{} \u{b7} {step}", node.title),
            None => node.title.clone(),
        };
        let name = format!("{said}, {}", words.to_lowercase());
        let open = node.session_id.as_ref().map(|job| job.as_str().to_string());
        let press = open.clone();
        labelled(
            div()
                .id(SharedString::from(format!("map-inner:{key}:{}", node.id)))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_2))
                .h(look.length(token::H_ROW_ACTION))
                .rounded(look.length(token::RADIUS_MD))
                .bg(look.color(token::BG_BASE))
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_MUTED))
                .cursor_pointer()
                .tab_index(0)
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
                .tooltip(tip(name.clone()))
                .child(glyph(look, glyph_name, Size::Small, look.color(hue_token)))
                .child(div().min_w_0().truncate().child(SharedString::from(said)))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| this.map_key(event, press.as_deref(), window, cx)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(job) = &open {
                        this.open_job(job.clone(), cx);
                    }
                })),
            Role::Button,
            name,
        )
        .into_any_element()
    }

    /// The rows of Later or Done: one grid of a glyph, the title, a muted word of meta and the pull request, so the titles and
    /// the pull requests of every row stand in the same columns.
    fn job_lines(&self, place: &str, nodes: &[&JobMapNode], map: &JobMap, dim: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let rows = nodes.iter().map(|node| {
            let key = format!("{place}:{}", node.id);
            let open = node.session_id.as_ref().map(|job| job.as_str().to_string());
            let press = open.clone();
            let (glyph_name, _, words) = model::state_look(node.state);
            let name = format!("{}, {}", node.title, words.to_lowercase());
            let (ink, title_ink) = match node.state {
                JobMapState::Merged => (look.color(token::STATUS_COMPLETED_SUCCESS), look.color(token::FG_DEFAULT)),
                _ => (look.color(token::FG_MUTED), look.color(token::FG_MUTED)),
            };
            let meta = match node.state {
                JobMapState::Ended => Some("ended, nothing to land".to_string()),
                JobMapState::Planned => {
                    let waits: Vec<String> = model::into_node(map, node).iter().map(|edge| model::wait_words(map, edge)).collect();
                    (!waits.is_empty()).then(|| format!("after {}", waits.join(", ")))
                }
                _ => None,
            };
            let row = div()
                .id(SharedString::from(format!("map-row:{key}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .h(look.length(token::H_ROW))
                .px(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .text_size(look.length(token::TEXT_XS))
                .tab_index(0)
                .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
                .tooltip(tip(name.clone()))
                .child(div().w(lead_width(look)).flex_none().flex().justify_center().child(glyph(look, glyph_name, Size::Large, ink)))
                .child(div().min_w_0().truncate().text_color(title_ink).child(SharedString::from(node.title.clone())))
                .child(div().min_w_0().flex_1().truncate().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_MUTED)).children(meta.map(SharedString::from)))
                .child(div().w(pull_width(look)).flex_none().flex().justify_end().children(node.pull.as_ref().map(|pull| pull_number(look, &key, pull))))
                .when(dim, |row| row.opacity(DIMMED))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| this.map_key(event, press.as_deref(), window, cx)));
            let row = if open.is_some() {
                row.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))).on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(job) = &open {
                        this.open_job(job.clone(), cx);
                    }
                }))
            } else {
                row
            };
            labelled(row, Role::Button, name)
        });
        div().flex().flex_col().children(rows).into_any_element()
    }

    /// The title row of a box: its state's glyph (or its place in the queue), its title and its pull request.
    fn title_row(&self, key: &str, node: &JobMapNode, order: Option<u32>, is_this: bool, look: &Look) -> AnyElement {
        let hue = look.color(model::state_look(node.state).1);
        let lead = state_lead(look, key, node, order, Size::Large);
        div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(lead)
            .child(div().min_w_0().flex_1().truncate().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(node.title.clone())))
            .children(node.pull.as_ref().map(|pull| pull_chip(look, key, pull)))
            .children(is_this.then(|| this_chip(look, key, hue)))
            .into_any_element()
    }

    /// A box that opens its Job on a press and Enter, and takes the arrow keys. A plan group has no Job: it is read and not opened.
    #[allow(clippy::too_many_arguments)]
    fn node_frame(&self, key: &str, node: &JobMapNode, content: AnyElement, fill: Hsla, outline: Option<Hsla>, dim: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let open = node.session_id.as_ref().map(|job| job.as_str().to_string());
        let press = open.clone();
        let (_, _, words) = model::state_look(node.state);
        let name = format!("{}, {}", node.title, words.to_lowercase());
        let drawn = div()
            .id(SharedString::from(format!("map-node:{key}")))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2) + look.length(token::SPACE_1) / 2.)
            .rounded(look.length(token::RADIUS_MD))
            .bg(fill)
            // A hairline all round in the box's hue, never a stripe on one side.
            .when_some(outline, |frame, hue| frame.border(look.length(token::BORDER_WIDTH)).border_color(hue))
            .when(dim, |frame| frame.opacity(DIMMED))
            .tab_index(0)
            .focus_visible(|style| style.border_2().border_color(look.color(token::ACCENT)))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| this.map_key(event, press.as_deref(), window, cx)))
            .child(content);
        let drawn = if open.is_some() {
            drawn.cursor_pointer().hover(|style| style.bg(fill.blend(look.color(token::BG_HOVER)))).on_click(cx.listener(move |this, _, _, cx| {
                if let Some(job) = &open {
                    this.open_job(job.clone(), cx);
                }
            }))
        } else {
            drawn
        };
        labelled(drawn, Role::Button, name).into_any_element()
    }

    /// Enter and Space open the Job; the arrow keys move to the box before or after in reading order.
    fn map_key(&mut self, event: &KeyDownEvent, job: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        match event.keystroke.key.as_str() {
            "enter" | "space" => {
                if let Some(job) = job {
                    cx.stop_propagation();
                    self.open_job(job.to_string(), cx);
                }
            }
            "left" | "up" => {
                cx.stop_propagation();
                window.focus_prev(cx);
            }
            "right" | "down" => {
                cx.stop_propagation();
                window.focus_next(cx);
            }
            _ => {}
        }
    }
}

/// The first column of a Job's row or box title: its state's glyph, or its place in the queue where it waits in order.
fn state_lead(look: &Look, key: &str, node: &JobMapNode, order: Option<u32>, size: Size) -> AnyElement {
    let (glyph_name, hue_token, words) = model::state_look(node.state);
    let hue = look.color(hue_token);
    match order {
        Some(order) => div()
            .id(SharedString::from(format!("map-order:{key}:{}", node.id)))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(lead_width(look))
            .rounded_full()
            .bg(hue.opacity(0.22))
            .text_size(look.length(token::TEXT_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .text_color(hue)
            .tooltip(tip(format!("{words}, number {order} in order")))
            .child(SharedString::from(order.to_string()))
            .into_any_element(),
        None => div()
            .id(SharedString::from(format!("map-state:{key}:{}", node.id)))
            .w(lead_width(look))
            .flex_none()
            .flex()
            .justify_center()
            .tooltip(tip(words))
            .child(glyph(look, glyph_name, size, hue))
            .into_any_element(),
    }
}

/// Where a Job started many that are done: one row, `Done` and the done glyph, for them all.
fn done_row(look: &Look, key: &str) -> AnyElement {
    let hue = look.color(token::STATUS_COMPLETED_SUCCESS);
    labelled(
        div()
            .id(SharedString::from(format!("map-own-done:{key}")))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_2))
            .h(look.length(token::H_ROW_ACTION))
            .rounded(look.length(token::RADIUS_MD))
            .bg(look.color(token::BG_BASE))
            .text_size(look.length(token::TEXT_XS))
            .text_color(look.color(token::FG_MUTED))
            .tooltip(tip("Done Jobs"))
            .child(div().w(lead_width(look)).flex_none().flex().justify_center().child(glyph(look, "circle-check", Size::Small, hue)))
            .child("Done"),
        Role::Status,
        "Done Jobs",
    )
    .into_any_element()
}

/// A band's rows with one box first, across the whole card, ahead of the rest.
fn stacked(first: Option<AnyElement>, rest: Option<AnyElement>, gap: Pixels) -> AnyElement {
    div().flex().flex_col().gap(gap).children(first).children(rest).into_any_element()
}

/// What a button of a box does: on the view, from a press or from Enter.
type MapAct = Rc<dyn Fn(&mut JobView, &mut Window, &mut Context<JobView>)>;

/// A band: its head, in the muted small capitals of the card, over its rows.
fn band(look: &Look, label: String, rows: AnyElement) -> AnyElement {
    band_with(look, label, None, rows)
}

/// A band whose head carries something after its words, on the line they stand on.
fn band_with(look: &Look, label: String, after: Option<AnyElement>, rows: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
        .child(
            div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .text_size(look.length(token::TEXT_2XS))
                .line_height(look.length(token::LEADING_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(look.color(token::FG_MUTED))
                .child(SharedString::from(label))
                .children(after),
        )
        .child(rows)
        .into_any_element()
}

/// Cells `per_row` to a row, the last row's empty places kept so every cell is as wide.
fn grid(cells: Vec<AnyElement>, gap: Pixels, per_row: usize) -> AnyElement {
    let mut rows = Vec::new();
    let mut cells = cells.into_iter();
    while let Some(first) = cells.next() {
        let mut row = vec![first];
        row.extend(cells.by_ref().take(per_row - 1));
        row.extend((row.len()..per_row).map(|_| div().flex_1().min_w_0().into_any_element()));
        rows.push(div().flex().items_stretch().gap(gap).children(row).into_any_element());
    }
    div().flex().flex_col().gap(gap).children(rows).into_any_element()
}

/// The workflow's steps as small segments: the ones behind tinted, the one it is on filled, each with its name under it.
fn track_row(look: &Look, node: &JobMapNode, hue: Hsla) -> Option<AnyElement> {
    let track = node.track.as_ref().filter(|track| !track.steps.is_empty())?;
    let current = track.current.map(|at| at as usize);
    let segments = track.steps.iter().enumerate().map(|(at, step)| {
        let here = current == Some(at);
        let fill = match current {
            Some(_) if here => hue,
            Some(now) if at < now => hue.opacity(0.45),
            _ => look.color(token::BORDER_DEFAULT),
        };
        let name = div().truncate().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(if here { token::FG_DEFAULT } else { token::FG_MUTED }));
        div()
            .id(SharedString::from(format!("map-step:{}:{at}", node.id)))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .tooltip(tip(step.clone()))
            .child(div().h(look.length(token::SPACE_1)).rounded_full().bg(fill))
            .child(if here { name.font_weight(FontWeight(look.number(token::WEIGHT_HEADING))) } else { name }.child(SharedString::from(step.clone())))
    });
    Some(div().flex().gap(look.length(token::SPACE_1)).children(segments).into_any_element())
}

/// The mark on the box of the Job the thread is of, filled with its hue.
fn this_chip(look: &Look, key: &str, hue: Hsla) -> AnyElement {
    labelled(
        div()
            .id(SharedString::from(format!("map-this:{key}")))
            .flex_none()
            .flex()
            .items_center()
            .px(look.length(token::SPACE_2))
            .h(look.length(token::H_BADGE))
            .rounded(look.length(token::RADIUS_MD))
            .bg(hue)
            .text_size(look.length(token::TEXT_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .text_color(look.color(token::FG_INVERSE))
            .child("This Job"),
        Role::Status,
        "This Job",
    )
    .into_any_element()
}

/// The pull request of a Job in a box: its glyph, its number and where its checks stand, a merge glyph once it merged.
fn pull_chip(look: &Look, key: &str, pull: &JobMapPull) -> AnyElement {
    let (lead, state, hue_token, words) = match pull.state {
        JobMapPullState::Running => ("git-pull-request", Some("circle-dot"), token::STATUS_RUNNING, "checks running"),
        JobMapPullState::Passed => ("git-pull-request", Some("check"), token::STATUS_COMPLETED_SUCCESS, "checks passed"),
        JobMapPullState::Failed => ("git-pull-request", Some("x"), token::STATUS_COMPLETED_FAILED, "checks failed"),
        JobMapPullState::Merged => ("git-merge", None, token::STATUS_COMPLETED_SUCCESS, "merged"),
    };
    let hue = look.color(hue_token);
    div()
        .id(SharedString::from(format!("map-pull:{key}")))
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .px(look.length(token::SPACE_2))
        .h(look.length(token::H_BADGE))
        .rounded(look.length(token::RADIUS_MD))
        .bg(hue.opacity(0.14))
        .text_size(look.length(token::TEXT_2XS))
        .text_color(hue)
        .tooltip(tip(format!("Pull request {}: {words}", pull.number)))
        .child(glyph(look, lead, Size::Small, hue))
        .child(SharedString::from(pull.number.to_string()))
        .children(state.map(|name| glyph(look, name, Size::Small, hue)))
        .into_any_element()
}

/// The pull request of a row: the merge glyph and the number in the success hue, in figures of one width so the column lines up.
fn pull_number(look: &Look, key: &str, pull: &JobMapPull) -> AnyElement {
    let (lead, hue_token, words) = match pull.state {
        JobMapPullState::Merged => ("git-merge", token::STATUS_COMPLETED_SUCCESS, "merged"),
        JobMapPullState::Running => ("git-pull-request", token::FG_MUTED, "checks running"),
        JobMapPullState::Passed => ("git-pull-request", token::FG_MUTED, "checks passed"),
        JobMapPullState::Failed => ("git-pull-request", token::FG_MUTED, "checks failed"),
    };
    let hue = look.color(hue_token);
    div()
        .id(SharedString::from(format!("map-pull:{key}")))
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .text_size(look.length(token::TEXT_2XS))
        .font_features(FontFeatures(Arc::new(vec![("tnum".to_string(), 1)])))
        .text_color(hue)
        .tooltip(tip(format!("Pull request {}: {words}", pull.number)))
        .child(glyph(look, lead, Size::Small, hue))
        .child(SharedString::from(pull.number.to_string()))
        .into_any_element()
}

/// What a waiting Job waits on, as a small chip under its title: the glyph of the Job it waits on and the words of the wait,
/// in the awaiting-review hue where that Job waits on the person.
fn wait_chip(look: &Look, key: &str, map: &JobMap, edge: &JobMapEdge) -> AnyElement {
    let hue = look.color(if edge.held_on_you {
        token::STATUS_AWAITING_REVIEW
    } else if edge.met {
        token::STATUS_COMPLETED_SUCCESS
    } else {
        token::FG_MUTED
    });
    let said = if edge.met {
        "done"
    } else if edge.held_on_you {
        "waits for you"
    } else {
        "not yet"
    };
    let named = format!("Waits for {}: {} {said}", model::waited_on(map, edge), model::condition_words(edge));
    labelled(
        div()
            .id(SharedString::from(format!("map-wait:{key}:{}", edge.from.as_str())))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_2))
            .h(look.length(token::H_BADGE))
            .max_w_full()
            .rounded(look.length(token::RADIUS_SM))
            .bg(look.color(token::BG_RAISED))
            .text_size(look.length(token::TEXT_2XS))
            .text_color(if edge.held_on_you { hue } else { look.color(token::FG_MUTED) })
            .tooltip(tip(named.clone()))
            .child(glyph(look, model::waited_glyph(map, edge), Size::Small, hue))
            .child(div().min_w_0().truncate().child(SharedString::from(model::wait_words(map, edge)))),
        Role::Group,
        named,
    )
    .into_any_element()
}

/// A bar of the shapes a panel draws while its read has not landed.
fn skeleton_bar(look: &Look, width: f32) -> gpui::Div {
    div().h(look.length(token::SPACE_3)).w(gpui::relative(width)).rounded(look.length(token::RADIUS_SM)).bg(look.color(token::FG_DEFAULT).opacity(0.07))
}

#[cfg(test)]
mod tests {
    use gpui::Role;

    use super::super::column_strip::tests::drawn::{fresh, opened};
    use super::super::parts_fold::{drawn, drawn_like};

    /// A press on what the last frame drew with this role and name.
    fn press(cx: &mut gpui::VisualTestContext, role: Role, name: &str) {
        let at = cx
            .update(|window, cx| cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().rev().find(|one| one.role == role && one.name == name).map(|one| one.bounds))
            .unwrap_or_else(|| panic!("{name} was not drawn"))
            .center();
        cx.simulate_click(at, gpui::Modifiers::none());
        fresh(cx);
    }

    #[gpui::test]
    fn a_job_that_started_others_pins_one_folded_line_that_opens_to_the_card_and_folds_again(cx: &mut gpui::TestAppContext) {
        let (_, cx) = opened(cx, "mock-19");
        assert!(drawn(cx, Role::Button, "Jobs it started, folded"));
        assert!(drawn(cx, Role::Status, "Environments asks you"), "folded, the line names who asks the person");
        assert!(drawn_like(cx, Role::Button, "Answer").is_empty(), "folded, the card is not drawn");
        press(cx, Role::Button, "Jobs it started, folded");
        assert!(drawn(cx, Role::Button, "Jobs it started, open"));
        assert!(drawn_like(cx, Role::Status, "asks you").is_empty(), "open, the pill goes: the box says it");
        assert!(drawn(cx, Role::Button, "Answer Environments"), "an asking Job is amber with its question and an Answer");
        assert!(drawn(cx, Role::Button, "Vault probe · Build, working"), "a grandchild is a row inside its starter's box");
        assert!(drawn(cx, Role::Button, "Schema cleanup, merged"), "what is done stands in the Done rows");
        assert!(drawn(cx, Role::Button, "Rate limits, planned"), "what is planned stands in the Later rows");
        assert!(drawn(cx, Role::Group, "Waits for Environments: PR pushed waits for you"), "a wait held on the person says so");
        press(cx, Role::Button, "Jobs it started, open");
        assert!(drawn(cx, Role::Button, "Jobs it started, folded"));
        assert!(drawn_like(cx, Role::Button, "Answer").is_empty());
    }

    #[gpui::test]
    fn a_job_with_no_map_pins_nothing(cx: &mut gpui::TestAppContext) {
        let (_, cx) = opened(cx, "mock-18");
        assert!(drawn_like(cx, Role::Button, "Jobs it started").is_empty());
    }

    #[gpui::test]
    fn the_open_card_is_remembered_for_its_job_and_the_answer_opens_the_child(cx: &mut gpui::TestAppContext) {
        let (view, cx) = opened(cx, "mock-19");
        press(cx, Role::Button, "Jobs it started, folded");
        press(cx, Role::Button, "Answer Environments");
        assert_eq!(view.read_with(cx, |view, cx| view.list.read(cx).opened_id()).as_deref(), Some("env-job"), "the child is opened on its question");
        view.update_in(cx, |view, _, cx| view.open_job("mock-19".into(), cx));
        fresh(cx);
        assert!(drawn(cx, Role::Button, "Jobs it started, open"), "the card stays open for the Job");
    }

    #[gpui::test]
    fn the_child_jobs_tab_draws_the_same_map_in_one_column(cx: &mut gpui::TestAppContext) {
        let (view, cx) = opened(cx, "mock-19");
        view.update_in(cx, |view, _, cx| view.open_kind("children", cx));
        fresh(cx);
        assert!(drawn(cx, Role::Group, "Child Jobs"));
        assert!(drawn(cx, Role::Button, "Answer Environments"));
        assert!(drawn(cx, Role::Button, "Deliver the child tab, working"));
        assert!(drawn(cx, Role::Button, "Rate limits, planned"), "a plan group is read and has no Job to open");
        assert!(drawn(cx, Role::Group, "Waits for Deliver the child tab: lands not yet"));
    }

    #[gpui::test]
    fn a_stuck_a_paused_and_a_held_job_draw_their_own_lines_and_only_the_paused_one_has_an_act(cx: &mut gpui::TestAppContext) {
        let (_, cx) = opened(cx, "mock-20");
        assert!(drawn(cx, Role::Button, "Jobs it started, open"), "the mock opens this Job's card");
        assert!(drawn(cx, Role::Button, "Queue worker, stuck"));
        assert!(drawn(cx, Role::Button, "Backoff tuning, paused"));
        assert!(drawn(cx, Role::Button, "Resume Backoff tuning"), "a paused Job can be resumed from its box");
        assert!(drawn(cx, Role::Button, "Dead-letter store, on its start card"));
        assert!(drawn_like(cx, Role::Button, "Start Dead-letter").is_empty(), "no act starts a held Job from the map, so none is drawn");
        assert!(drawn(cx, Role::Button, "Webhook signing, merged"));
        assert!(drawn(cx, Role::Button, "Replay tool, ended"), "a Job that ended without landing is a row too");
    }

    #[gpui::test]
    fn a_map_of_only_done_jobs_draws_the_done_band_alone(cx: &mut gpui::TestAppContext) {
        let (view, cx) = opened(cx, "mock-22");
        press(cx, Role::Button, &format!("{TREE}, open"));
        view.update_in(cx, |view, _, cx| view.open_kind("children", cx));
        fresh(cx);
        assert!(drawn(cx, Role::Button, "Tax table, merged"));
        assert!(drawn_like(cx, Role::Button, "Answer").is_empty());
        assert!(drawn_like(cx, Role::Group, "Waits for").is_empty());
    }

    const TREE: &str = "Deliver the child tab, started by Move the review sheet into its own pane";

    /// Where the last frame drew what has this role and name.
    fn bounds_of(cx: &mut gpui::VisualTestContext, role: Role, name: &str) -> gpui::Bounds<gpui::Pixels> {
        cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().rev().find(|one| one.role == role && one.name == name).map(|one| one.bounds))
            .unwrap_or_else(|| panic!("{name} was not drawn"))
    }

    #[gpui::test]
    fn a_job_that_was_started_and_started_jobs_draws_one_card_and_not_two(cx: &mut gpui::TestAppContext) {
        let (view, cx) = opened(cx, "mock-22");
        assert!(drawn(cx, Role::Button, &format!("{TREE}, open")), "the tree is the one card, open as the mock leaves it");
        assert!(drawn_like(cx, Role::Button, "Jobs it started").is_empty(), "its own card is not drawn beside it");
        assert!(drawn_like(cx, Role::Button, "Started by").is_empty(), "nor the family card");
        assert_eq!(drawn_like(cx, Role::Button, "Deliver the child tab, started by").len(), 1);
        assert!(view.read_with(cx, |view, cx| view.started_by_card_draws("mock-22", cx)), "the ledger leaves its line out");
        press(cx, Role::Button, &format!("{TREE}, open"));
        assert!(drawn(cx, Role::Button, &format!("{TREE}, folded")));
        assert!(drawn_like(cx, Role::Status, "This Job").is_empty(), "folded, no box is drawn to mark");
        assert!(drawn(cx, Role::Status, "Environments asks you"), "the pill rule is the starter's map's");
        press(cx, Role::Button, &format!("{TREE}, folded"));
        assert!(drawn(cx, Role::Status, "This Job"));
        assert!(drawn_like(cx, Role::Status, "asks you").is_empty(), "open, the pill goes");
    }

    #[gpui::test]
    fn the_box_of_the_job_comes_first_and_spans_the_card_and_its_own_jobs_stand_inside_it(cx: &mut gpui::TestAppContext) {
        let (_, cx) = opened(cx, "mock-32");
        press(cx, Role::Button, "Keymap source, started by Native Rebuild Orchestrator, folded");
        let mine = bounds_of(cx, Role::Button, "Keymap source, working");
        let other = bounds_of(cx, Role::Button, "Fold the job map line, working");
        assert!(mine.top() < other.top(), "this Job's box is first in its band");
        assert!(mine.size.width > other.size.width * 1.5, "it spans both columns: {:?} against {:?}", mine.size.width, other.size.width);
        for row in ["Read the action table, working", "Bind the palette keys, stuck", "Rebind in Settings, queued", "Declare the actions, merged", "Load the keymap source, merged"] {
            let inside = bounds_of(cx, Role::Button, row);
            assert!(mine.contains(&inside.origin) && mine.contains(&inside.bottom_right()), "{row} is inside this Job's box");
        }
        assert!(drawn(cx, Role::Status, "This Job"));
    }

    #[gpui::test]
    fn the_stepper_inside_the_box_sets_the_places_of_this_job_and_the_starters_number_is_plain(cx: &mut gpui::TestAppContext) {
        let (view, cx) = opened(cx, "mock-32");
        press(cx, Role::Button, "Keymap source, started by Native Rebuild Orchestrator, folded");
        assert!(drawn_like(cx, Role::Status, "3 at a time").is_empty(), "the starter's number is band text, no stepper's status");
        assert!(drawn(cx, Role::Status, "2 at a time"), "this Job's own number is the stepper's");
        assert_eq!(drawn_like(cx, Role::Button, "More at once").len(), 1, "one stepper, this Job's");
        press(cx, Role::Button, "More at once");
        assert_eq!(asked(&view, cx), [(Some("mock-32".to_string()), 3)]);
        assert!(drawn(cx, Role::Status, "3 at a time"));
    }

    #[gpui::test]
    fn the_done_jobs_of_a_job_fold_into_one_row_past_three(cx: &mut gpui::TestAppContext) {
        let (_, cx) = opened(cx, "mock-22");
        assert_eq!(drawn_like(cx, Role::Status, "Done Jobs").len(), 2, "the line's mark, and one row inside the box for the six done Jobs");
        assert!(!drawn(cx, Role::Button, "Tax table, merged"));
    }

    #[gpui::test]
    fn a_job_with_few_done_jobs_keeps_a_row_for_each(cx: &mut gpui::TestAppContext) {
        let (_, cx) = opened(cx, "mock-32");
        press(cx, Role::Button, "Keymap source, started by Native Rebuild Orchestrator, folded");
        assert!(drawn(cx, Role::Button, "Declare the actions, merged"), "two done Jobs keep a row each");
        assert!(drawn_like(cx, Role::Status, "Done Jobs").len() == 1, "only the line's mark: no folded row");
    }

    #[gpui::test]
    fn a_job_that_was_only_started_keeps_the_family_card_with_the_dots_of_many_jobs_folded(cx: &mut gpui::TestAppContext) {
        let (view, cx) = opened(cx, "mock-31");
        assert!(drawn(cx, Role::Button, "Started by Native Rebuild Orchestrator, folded"));
        assert!(drawn_like(cx, Role::Button, "Fold the job map line, started by").is_empty(), "no tree: it started none");
        assert!(drawn(cx, Role::Status, "Done Jobs"), "fifty-two done Jobs are one mark");
        assert!(drawn_like(cx, Role::Status, "More in the map").is_empty(), "eight Jobs are still going and all have a dot");
        view.update(cx, |view, _| {
            let map = view.job_maps_state.mock.iter_mut().find(|map| map.session_id.as_str() == "mock-30").expect("a map");
            let template = map.nodes[1].clone();
            for at in 0..10 {
                let mut extra = template.clone();
                extra.id = format!("extra-{at}");
                extra.session_id = Some(ipc::SessionId::carried(&extra.id));
                map.nodes.push(extra);
            }
        });
        fresh(cx);
        assert!(drawn(cx, Role::Status, "More in the map"), "past a dozen going, an ellipsis stands for the rest");
        assert!(drawn(cx, Role::Status, "Done Jobs"));
    }

    #[gpui::test]
    fn a_started_job_whose_starter_has_no_map_keeps_the_line_above_its_thread(cx: &mut gpui::TestAppContext) {
        let (view, cx) = opened(cx, "mock-03");
        assert!(!view.read_with(cx, |view, cx| view.started_by_card_draws("mock-03", cx)));
        assert!(drawn_like(cx, Role::Button, "Started by Native Bridge foundation, ").is_empty());
        assert!(drawn(cx, Role::Button, "Started by Native Bridge foundation"), "no card says it, so the line does");
    }

    #[gpui::test]
    fn a_job_nobody_started_draws_no_started_by_card(cx: &mut gpui::TestAppContext) {
        let (view, cx) = opened(cx, "mock-19");
        assert!(drawn_like(cx, Role::Button, "Started by").is_empty());
        assert!(!view.read_with(cx, |view, cx| view.started_by_card_draws("mock-19", cx)));
    }

    /// The Jobs the mock Fleet was asked to set the number for, in order.
    fn asked(view: &gpui::Entity<super::super::JobView>, cx: &mut gpui::VisualTestContext) -> Vec<(Option<String>, u8)> {
        view.read_with(cx, |view, _| {
            view.mock_posted
                .iter()
                .filter(|(path, _)| path == "/sessions/change_places")
                .map(|(_, body)| {
                    let call = ipc::decode::<ipc::ChangePlaces>("ChangePlaces", body.as_bytes()).expect("a change_places call");
                    (call.session_id.map(|id| id.as_str().to_string()), call.places)
                })
                .collect()
        })
    }

    #[gpui::test]
    fn the_stepper_in_the_now_band_sends_the_number_one_up_or_one_down_and_draws_it(cx: &mut gpui::TestAppContext) {
        let (view, cx) = opened(cx, "mock-19");
        press(cx, Role::Button, "Jobs it started, folded");
        assert!(drawn(cx, Role::Status, "2 at a time"));
        press(cx, Role::Button, "More at once");
        assert_eq!(asked(&view, cx), [(Some("mock-19".to_string()), 3)]);
        assert!(drawn(cx, Role::Status, "3 at a time"), "the number rises at once, before the map answers");
        press(cx, Role::Button, "Fewer at once");
        press(cx, Role::Button, "Fewer at once");
        assert_eq!(asked(&view, cx).iter().map(|(_, places)| *places).collect::<Vec<_>>(), [3, 2, 1]);
        assert!(drawn(cx, Role::Status, "1 at a time"));
    }

    #[gpui::test]
    fn the_stepper_stops_at_one_and_at_eight(cx: &mut gpui::TestAppContext) {
        let (view, cx) = opened(cx, "mock-19");
        press(cx, Role::Button, "Jobs it started, folded");
        view.update(cx, |view, _| view.job_maps_state.mock.iter_mut().find(|map| map.session_id.as_str() == "mock-19").expect("a map").places = 1);
        fresh(cx);
        press(cx, Role::Button, "Fewer at once");
        assert!(asked(&view, cx).is_empty(), "at one, Fewer does nothing");
        assert!(drawn(cx, Role::Status, "1 at a time"));
        view.update(cx, |view, _| view.job_maps_state.mock.iter_mut().find(|map| map.session_id.as_str() == "mock-19").expect("a map").places = 8);
        fresh(cx);
        press(cx, Role::Button, "More at once");
        assert!(asked(&view, cx).is_empty(), "at eight, More does nothing");
        assert!(drawn(cx, Role::Status, "8 at a time"));
        press(cx, Role::Button, "Fewer at once");
        assert_eq!(asked(&view, cx), [(Some("mock-19".to_string()), 7)]);
    }

    #[gpui::test]
    fn the_started_by_card_draws_the_number_plain_with_no_stepper(cx: &mut gpui::TestAppContext) {
        let (_, cx) = opened(cx, "mock-31");
        press(cx, Role::Button, "Started by Native Rebuild Orchestrator, folded");
        assert!(drawn(cx, Role::Button, "Started by Native Rebuild Orchestrator, open"));
        assert!(drawn_like(cx, Role::Button, "More at once").is_empty(), "the family card draws the number plain");
        assert!(drawn_like(cx, Role::Button, "Fewer at once").is_empty());
        assert!(drawn(cx, Role::Button, "Rail tab, working"), "the card is open and drawn, only its stepper is not");
    }

    #[gpui::test]
    fn the_child_jobs_tab_draws_the_stepper_of_its_own_job(cx: &mut gpui::TestAppContext) {
        let (view, cx) = opened(cx, "mock-19");
        view.update_in(cx, |view, _, cx| view.open_kind("children", cx));
        fresh(cx);
        assert!(drawn(cx, Role::Button, "More at once"), "the tab is of the Job's own map");
    }
}
