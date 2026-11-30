//! The map of the Jobs below a Job, drawn: the folded line pinned under the thread's header, which opens to the card, and the
//! body of that card, which the Child Jobs tab draws too. One body, two places (`job_map.rs` sorts what it draws).
//!
//! **The map is Fleet's and is read, never kept**: `get_job_map` when the Job is shown, again on each `job_map.changed` and
//! on a resync (`fleet.rs`, `read_job_map`). Every box is a Job and a press opens it; the arrow keys move between boxes and
//! Enter opens one. A state is a registry glyph with a tooltip.
//!
//! **Arrows are vertical connectors.** The line to a waiting Job ends at the top of its box, with the condition on a chip, a
//! dashed amber line where the Job waited on waits for the person.

use chrono::Utc;
use gpui::{div, prelude::*, AnyElement, App, Context, FontWeight, Hsla, KeyDownEvent, Role, SharedString, Window};
use ipc::{JobMap, JobMapEdge, JobMapNode, JobMapPull, JobMapPullState, JobMapState};

use super::job_map::{self as model, Boxed};
use super::rows::{chevron, glyph, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, ActiveLook as _, Look};

/// The two ends of a frame: its hairline in the state's hue, and a tint of the hue over the raised ground.
fn frame_of(look: &Look, hue: Hsla) -> (Hsla, Hsla) {
    (hue, look.color(token::BG_RAISED).blend(hue.opacity(0.10)))
}

fn dot_hue(look: &Look, state: JobMapState) -> Hsla {
    look.color(model::state_look(state).1)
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
        if self.shown.as_ref() != Some(id) || id.as_ref() == super::UNSTARTED {
            return;
        }
        if let Some(fleet) = self.fleet.clone() {
            fleet.update(cx, |fleet, cx| fleet.read_job_map(id, cx));
        }
    }

    fn toggle_map(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.job_maps_state.open.remove(id) {
            self.job_maps_state.open.insert(id.to_string());
        }
        cx.notify();
    }

    // ---- the folded line ---------------------------------------------------------------------

    /// The line under the thread's header, and the card under it while it is open. Nothing for a Job whose map has no node.
    pub(super) fn render_map_pin(&self, id: &SharedString, cx: &Context<Self>) -> Option<AnyElement> {
        let look = cx.look();
        let map = match self.job_map_of(id, cx) {
            Some(map) if map.nodes.is_empty() => return None,
            Some(map) => map,
            None => {
                // A Job known to have started others draws the line's shape until its map is read.
                return (!self.children_of(id, cx).is_empty()).then(|| self.map_pin_frame(look, [skeleton_bar(look, 0.5).into_any_element()].into_iter().collect()));
            }
        };
        let open = self.job_maps_state.open.contains(id.as_ref());
        let now = Utc::now();
        let asking = model::asking(map);
        let amber = look.color(token::STATUS_AWAITING_REVIEW);
        let pill = asking.map(|node| {
            let said = format!("{} asks you", node.title);
            labelled(
                div()
                    .id(SharedString::from(format!("map-asks:{id}")))
                    .flex_none()
                    .max_w(look.length(token::SPACE_12) * 5.)
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .px(look.length(token::SPACE_2))
                    .h(look.length(token::H_BADGE))
                    .rounded(look.length(token::RADIUS_MD))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(amber)
                    .bg(look.color(token::STATUS_AWAITING_REVIEW_BG))
                    .text_size(look.length(token::TEXT_XS))
                    .text_color(amber)
                    .tooltip(tip(said.clone()))
                    .child(glyph(look, "message-circle-question-mark", Size::Small, amber))
                    .child(div().min_w_0().truncate().child(SharedString::from(said.clone()))),
                Role::Status,
                said,
            )
        });
        let step = div().min_w_0().flex_1().truncate().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).children(model::newest_working(map).map(SharedString::from));
        let dots = div().flex_none().flex().items_center().gap(look.length(token::SPACE_1)).children(model::in_band_order(map).into_iter().map(|node| {
            let (_, _, words) = model::state_look(node.state);
            let said = format!("{}, {}", node.title, words.to_lowercase());
            let hue = dot_hue(look, node.state);
            let size = look.length(token::SPACE_2);
            let dot = div().id(SharedString::from(format!("map-dot:{id}:{}", node.id))).flex_none().size(size).rounded_full().tooltip(tip(said));
            if node.state == JobMapState::Planned {
                dot.border(look.length(token::BORDER_WIDTH)).border_dashed().border_color(hue)
            } else {
                dot.bg(hue)
            }
        }));
        let key = id.to_string();
        let press = key.clone();
        let line = labelled(
            div()
                .id(SharedString::from(format!("map-pin:{id}")))
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .h(look.length(token::H_ROW))
                .px(look.length(token::SPACE_4))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tab_index(0)
                .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
                .tooltip(tip(if open { "Fold the Jobs it started" } else { "Open the Jobs it started" }))
                .child(glyph(look, "git-branch", Size::Large, look.color(token::FG_MUTED)))
                .children(pill)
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
            format!("Jobs it started, {}", if open { "open" } else { "folded" }),
        )
        .into_any_element();
        let card = open.then(|| {
            div()
                .id(SharedString::from(format!("map-card:{id}")))
                .flex_none()
                // The phone card's proportions: stretched across the thread, a lone box sits in half an empty row.
                .max_w(look.length(token::SPACE_12) * 12.)
                .max_h(look.length(token::SPACE_12) * 12.)
                .overflow_y_scroll()
                .mx(look.length(token::SPACE_4))
                .mb(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::BG_RAISED))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .px(look.length(token::SPACE_4))
                        .h(look.length(token::H_ROW_HEADER))
                        .border_b(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(token::BORDER_SUBTLE))
                        .bg(look.color(token::BG_SUNKEN))
                        .text_size(look.length(token::TEXT_XS))
                        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                        .text_color(look.color(token::FG_DEFAULT))
                        .child(glyph(look, "git-branch", Size::Large, look.color(token::FG_MUTED)))
                        .child("Jobs it started"),
                )
                .child(div().p(look.length(token::SPACE_3)).child(self.map_body("pin", map, now, look, cx)))
                .into_any_element()
        });
        Some(self.map_pin_frame(look, [line].into_iter().chain(card).collect()))
    }

    fn map_pin_frame(&self, look: &Look, parts: Vec<AnyElement>) -> AnyElement {
        div().flex_none().flex().flex_col().border_b(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)).children(parts).into_any_element()
    }

    // ---- the Child Jobs tab ------------------------------------------------------------------

    /// The tab: the card's body. A Job that started none draws nothing; one whose map is not read yet draws its shapes.
    pub(super) fn pane_children(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let body = match self.job_map_of(id, cx) {
            Some(map) if map.nodes.is_empty() => return None,
            Some(map) => self.map_body("tab", map, Utc::now(), look, cx),
            None if self.children_of(id, cx).is_empty() => return None,
            None => div().flex().flex_col().gap(look.length(token::SPACE_3)).child(skeleton_bar(look, 0.3)).child(skeleton_bar(look, 0.9)).child(skeleton_bar(look, 0.7)).into_any_element(),
        };
        Some(labelled(div().id(SharedString::from(format!("pane-children:{id}"))).flex().flex_col().p(look.length(token::SPACE_2)).child(body), Role::Group, "Child Jobs").into_any_element())
    }

    // ---- the body ----------------------------------------------------------------------------

    /// The bands, top to bottom. `place` tells the two draws of one map apart, so their elements never share an id.
    fn map_body(&self, place: &str, map: &JobMap, now: chrono::DateTime<Utc>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let shape = model::shape(map);
        let gap = look.length(token::SPACE_3);
        // Two to a row where the card has the thread's width; the rail's column is too narrow for a box to read, so one.
        let per_row = if place == "tab" { 1 } else { 2 };
        let mut bands: Vec<AnyElement> = Vec::new();
        if !shape.now.is_empty() {
            // An empty place is drawn only where a queued Job will take it.
            let bays = shape.now.len() + (map.places as usize).saturating_sub(shape.now.len()).min(shape.next.len());
            let mut cells: Vec<AnyElement> = shape.now.iter().map(|boxed| self.bay(look, Some(self.running_box(place, boxed, now, look, cx)))).collect();
            cells.extend((shape.now.len()..bays).map(|_| self.bay(look, None)));
            let places = format!("{} at a time", map.places);
            bands.push(band(look, "Now", Some(&places), pairs(cells, gap, per_row)));
        }
        if !shape.next.is_empty() {
            let cells = shape.next.iter().map(|node| self.waiting_cell(place, node, map, look, cx)).collect();
            bands.push(band(look, "Next", Some("in order"), pairs(cells, gap, per_row)));
        }
        if !shape.later.is_empty() {
            let cells = shape.later.iter().map(|node| self.waiting_cell(place, node, map, look, cx)).collect();
            bands.push(band(look, "Later", Some("planned"), pairs(cells, gap, per_row)));
        }
        if !shape.done.is_empty() {
            bands.push(self.done_strip(place, &shape.done, look, cx));
        }
        div().flex().flex_col().gap(look.length(token::SPACE_4)).children(bands).into_any_element()
    }

    /// A dashed bay of the Now band: a place where a Job runs, empty while none does.
    fn bay(&self, look: &Look, inside: Option<AnyElement>) -> AnyElement {
        div()
            .flex_1()
            .min_w_0()
            .min_h(look.length(token::SPACE_12))
            .p(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_dashed()
            .border_color(look.color(token::BORDER_DEFAULT))
            .children(inside)
            .into_any_element()
    }

    /// One Job of the Now band, in a frame of its state's hue: its title and pull request, its steps, then what it is doing, or
    /// what it asks, and the Jobs it started.
    fn running_box(&self, place: &str, boxed: &Boxed<'_>, now: chrono::DateTime<Utc>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let node = boxed.node;
        let (_, hue_token, _) = model::state_look(node.state);
        let hue = look.color(hue_token);
        let (edge, fill) = frame_of(look, hue);
        let key = format!("{place}:{}", node.id);
        let asks = node.ask.as_ref().filter(|_| node.state == JobMapState::Asking);
        let doing = asks.map(|ask| {
            let open = node.session_id.as_ref().map(|job| job.as_str().to_string());
            let amber = look.color(token::STATUS_AWAITING_REVIEW);
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .child(div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(ask.text.clone())))
                .child(
                    div().flex().child(labelled(
                        div()
                            .id(SharedString::from(format!("map-answer:{key}")))
                            .flex_none()
                            .flex()
                            .items_center()
                            .px(look.length(token::SPACE_3))
                            .h(look.length(token::H_CONTROL_SM))
                            .rounded(look.length(token::RADIUS_MD))
                            .border(look.length(token::BORDER_WIDTH))
                            .border_color(amber)
                            .bg(look.color(token::STATUS_AWAITING_REVIEW_BG))
                            .text_size(look.length(token::TEXT_XS))
                            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                            .text_color(amber)
                            .cursor_pointer()
                            .tab_index(0)
                            .focus_visible(|style| style.border_2())
                            .tooltip(tip(format!("Open {} on its question", node.title)))
                            .child("Answer")
                            .on_key_down(cx.listener({
                                let open = open.clone();
                                move |this, event: &KeyDownEvent, _, cx| {
                                    if matches!(event.keystroke.key.as_str(), "enter" | "space") && !event.keystroke.modifiers.modified() {
                                        cx.stop_propagation();
                                        if let Some(job) = &open {
                                            this.open_job(job.clone(), cx);
                                        }
                                    }
                                }
                            }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(job) = &open {
                                    this.open_job(job.clone(), cx);
                                }
                            })),
                        Role::Button,
                        format!("Answer {}", node.title),
                    )),
                )
                .into_any_element()
        });
        let activity = (doing.is_none()).then(|| node.activity.as_ref()).flatten().map(|activity| {
            let since = activity.since.as_ref().and_then(|since| model::elapsed(since.as_str(), now));
            div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .child(div().flex_none().size(look.length(token::SPACE_2) - look.length(token::BORDER_WIDTH)).rounded_full().bg(look.color(token::STATUS_RUNNING)))
                .child(div().min_w_0().flex_1().truncate().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(activity.text.clone())))
                .children(since.map(|since| div().flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(format!("· {since}")))))
                .into_any_element()
        });
        let inside = boxed.inside.iter().map(|inner| self.inner_row(&key, inner, look, cx));
        let content = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .child(self.title_row(&key, node, None, look))
            .children(track_row(look, node, hue))
            .children(doing)
            .children(activity)
            .children(inside);
        self.node_frame(&key, node, content.into_any_element(), Some((edge, fill)), look, cx)
    }

    /// A Job inside its starter's box: a small row, `Vault probe · Build`.
    fn inner_row(&self, key: &str, node: &JobMapNode, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (glyph_name, hue_token, words) = model::state_look(node.state);
        let said = match model::step_of(node) {
            Some(step) => format!("{} · {step}", node.title),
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

    /// A cell of Next or Later: the connectors of the arrows into the Job, then its box.
    fn waiting_cell(&self, place: &str, node: &JobMapNode, map: &JobMap, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = format!("{place}:{}", node.id);
        let edges = model::into_node(map, node);
        let planned = node.state == JobMapState::Planned;
        let (_, hue_token, _) = model::state_look(node.state);
        let order = node.order.filter(|_| !planned);
        let chips = edges.iter().map(|edge| wait_chip(look, &key, map, edge));
        let content = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .child(self.title_row(&key, node, order, look))
            .when(!edges.is_empty() && !planned, |box_| box_.child(div().flex().flex_wrap().gap(look.length(token::SPACE_1)).children(chips)))
            .into_any_element();
        let frame = if planned { None } else { Some(frame_of(look, look.color(hue_token))) };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .child(div().flex().justify_center().gap(look.length(token::SPACE_3)).children(edges.iter().map(|edge| connector(look, &key, map, edge))))
            .child(self.node_frame(&key, node, content, frame, look, cx))
            .into_any_element()
    }

    /// The Done strip: each Job that ended, with its merge chip where it merged.
    fn done_strip(&self, place: &str, done: &[&JobMapNode], look: &Look, cx: &Context<Self>) -> AnyElement {
        let success = look.color(token::STATUS_COMPLETED_SUCCESS);
        let items = done.iter().map(|node| {
            let key = format!("{place}:{}", node.id);
            let open = node.session_id.as_ref().map(|job| job.as_str().to_string());
            let press = open.clone();
            let (glyph_name, _, words) = model::state_look(node.state);
            let name = format!("{}, {}", node.title, words.to_lowercase());
            labelled(
                div()
                    .id(SharedString::from(format!("map-done:{key}")))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .px(look.length(token::SPACE_2))
                    .h(look.length(token::H_ROW_ACTION))
                    .rounded(look.length(token::RADIUS_MD))
                    .text_size(look.length(token::TEXT_XS))
                    .text_color(look.color(token::FG_DEFAULT))
                    .cursor_pointer()
                    .tab_index(0)
                    .hover(|style| style.bg(look.color(token::BG_HOVER)))
                    .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
                    .tooltip(tip(name.clone()))
                    .child(glyph(look, glyph_name, Size::Small, success))
                    .child(div().min_w_0().truncate().child(SharedString::from(node.title.clone())))
                    .children(node.pull.as_ref().map(|pull| pull_chip(look, &key, pull)))
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| this.map_key(event, press.as_deref(), window, cx)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(job) = &open {
                            this.open_job(job.clone(), cx);
                        }
                    })),
                Role::Button,
                name,
            )
        });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .p(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_LG))
            .bg(look.color(token::BG_SUNKEN))
            .children(items)
            .into_any_element()
    }

    /// The title row of a box: its state's glyph (or its place in the queue), its title and its pull request.
    fn title_row(&self, key: &str, node: &JobMapNode, order: Option<u32>, look: &Look) -> AnyElement {
        let (glyph_name, hue_token, words) = model::state_look(node.state);
        let hue = look.color(hue_token);
        let lead = match order {
            Some(order) => div()
                .id(SharedString::from(format!("map-order:{key}")))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::SPACE_4))
                .rounded_full()
                .border(look.length(token::BORDER_WIDTH))
                .border_color(hue)
                .text_size(look.length(token::TEXT_2XS))
                .text_color(hue)
                .tooltip(tip(format!("{words}, number {order} in order")))
                .child(SharedString::from(order.to_string()))
                .into_any_element(),
            None => div()
                .id(SharedString::from(format!("map-state:{key}")))
                .flex_none()
                .tooltip(tip(words))
                .child(glyph(look, glyph_name, Size::Large, hue))
                .into_any_element(),
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(lead)
            .child(div().min_w(look.length(token::SPACE_12) * 2.).flex_1().truncate().text_size(look.length(token::TEXT_XS)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(node.title.clone())))
            .children(node.pull.as_ref().map(|pull| pull_chip(look, key, pull)))
            .into_any_element()
    }

    /// A box that opens its Job on a press and Enter, and takes the arrow keys. A plan group has no Job: it is read and not opened.
    fn node_frame(&self, key: &str, node: &JobMapNode, content: AnyElement, frame: Option<(Hsla, Hsla)>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let open = node.session_id.as_ref().map(|job| job.as_str().to_string());
        let press = open.clone();
        let (_, _, words) = model::state_look(node.state);
        let name = format!("{}, {}", node.title, words.to_lowercase());
        let base = div()
            .id(SharedString::from(format!("map-node:{key}")))
            .flex()
            .flex_col()
            .p(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .tab_index(0)
            .focus_visible(|style| style.border_2().border_color(look.color(token::ACCENT)))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| this.map_key(event, press.as_deref(), window, cx)))
            .child(content);
        let drawn = match frame {
            Some((edge, fill)) => base.border_color(edge).bg(fill),
            None => base.border_dashed().border_color(look.color(token::BORDER_DEFAULT)),
        };
        let drawn = if open.is_some() {
            drawn.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))).on_click(cx.listener(move |this, _, _, cx| {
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

/// A band: its head, with what it adds in muted words, over its rows.
fn band(look: &Look, name: &str, said: Option<&str>, rows: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(look.length(token::SPACE_2))
                .text_size(look.length(token::TEXT_XS))
                .child(div().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(name.to_string())))
                .children(said.map(|said| div().text_color(look.color(token::FG_MUTED)).child(SharedString::from(format!("· {said}"))))),
        )
        .child(rows)
        .into_any_element()
}

/// Cells `per_row` to a row, the last row's empty places kept so every cell is as wide.
fn pairs(cells: Vec<AnyElement>, gap: gpui::Pixels, per_row: usize) -> AnyElement {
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

/// The workflow's steps as small segments: the ones behind tinted, the one it is on filled.
fn track_row(look: &Look, node: &JobMapNode, hue: Hsla) -> Option<AnyElement> {
    let track = node.track.as_ref().filter(|track| !track.steps.is_empty())?;
    let current = track.current.map(|at| at as usize);
    let segments = track.steps.iter().enumerate().map(|(at, step)| {
        let (fill, ink) = match current {
            Some(now) if at == now => (hue, look.color(token::FG_DEFAULT)),
            Some(now) if at < now => (hue.opacity(0.35), look.color(token::FG_MUTED)),
            _ => (look.color(token::BORDER_DEFAULT), look.color(token::FG_SUBTLE)),
        };
        div()
            .id(SharedString::from(format!("map-step:{}:{at}", node.id)))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .tooltip(tip(step.clone()))
            .child(div().h(look.length(token::SPACE_1)).rounded_full().bg(fill))
            .child(div().truncate().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(ink).child(SharedString::from(step.clone())))
    });
    Some(div().flex().gap(look.length(token::SPACE_1)).children(segments).into_any_element())
}

/// The pull request of a Job: its glyph, its number and where its checks stand, a merge glyph once it merged.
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

/// What a waiting Job waits on, as a chip in its box: the Job, with a dot while it holds and a check once it does.
fn wait_chip(look: &Look, key: &str, map: &JobMap, edge: &JobMapEdge) -> AnyElement {
    let from = model::waited_on(map, edge);
    let (name, hue_token, said) = if edge.met {
        ("circle-check", token::STATUS_COMPLETED_SUCCESS, "done")
    } else if edge.held_on_you {
        ("circle-dot", token::STATUS_AWAITING_REVIEW, "waits for you")
    } else {
        ("circle-dot", token::STATUS_READY, "not yet")
    };
    let hue = look.color(hue_token);
    let named = format!("Waits for {from}: {} {said}", model::condition_words(edge));
    labelled(
        div()
            .id(SharedString::from(format!("map-wait:{key}:{}", edge.from.as_str())))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_2))
            .h(look.length(token::H_BADGE))
            .max_w_full()
            .rounded(look.length(token::RADIUS_MD))
            .bg(look.color(token::BG_BASE))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .text_size(look.length(token::TEXT_2XS))
            .text_color(look.color(token::FG_MUTED))
            .tooltip(tip(named.clone()))
            .child(glyph(look, name, Size::Small, hue))
            .child(div().min_w_0().truncate().child(SharedString::from(from.to_string()))),
        Role::Group,
        named,
    )
    .into_any_element()
}

/// The arrow into a box from above: a line to its top with the condition on a chip, dashed and amber where the Job waited
/// on waits for the person.
fn connector(look: &Look, key: &str, map: &JobMap, edge: &JobMapEdge) -> AnyElement {
    let hue = look.color(if edge.held_on_you {
        token::STATUS_AWAITING_REVIEW
    } else if edge.met {
        token::STATUS_COMPLETED_SUCCESS
    } else {
        token::BORDER_STRONG
    });
    let dash = look.length(token::SPACE_1);
    let width = look.length(token::BORDER_WIDTH);
    let line = div().flex().flex_col().items_center().gap(dash).children((0..if edge.held_on_you { 3 } else { 1 }).map(|_| {
        if edge.held_on_you {
            div().w(width).h(dash).bg(hue)
        } else {
            div().w(width).h(dash * 3. + dash * 2.).bg(hue)
        }
    }));
    let said = format!("Waits for {}: {}", model::waited_on(map, edge), model::condition_words(edge));
    let label = format!("{}{}", model::condition_words(edge), edge.part.as_ref().map(|part| format!(" {part}")).unwrap_or_default());
    labelled(
        div()
            .id(SharedString::from(format!("map-edge:{key}:{}", edge.from.as_str())))
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .px(look.length(token::SPACE_2))
                    .h(look.length(token::H_BADGE))
                    .flex()
                    .items_center()
                    .rounded(look.length(token::RADIUS_MD))
                    .border(width)
                    .border_color(hue)
                    .bg(look.color(token::BG_SUNKEN))
                    .text_size(look.length(token::TEXT_2XS))
                    .text_color(hue)
                    .child(SharedString::from(label)),
            )
            .child(line)
            .child(glyph(look, "arrow-down", Size::Small, hue))
            .tooltip(tip(said)),
        Role::Group,
        format!("Arrow, {}", model::condition_words(edge)),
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
        assert!(drawn(cx, Role::Status, "Environments asks you"), "who asks the person is named on the line");
        assert!(drawn_like(cx, Role::Button, "Answer").is_empty(), "folded, the card is not drawn");
        press(cx, Role::Button, "Jobs it started, folded");
        assert!(drawn(cx, Role::Button, "Jobs it started, open"));
        assert!(drawn(cx, Role::Button, "Answer Environments"), "an asking Job is amber with its question and an Answer");
        assert!(drawn(cx, Role::Button, "Vault probe · Build, working"), "a grandchild is a row inside its starter's box");
        assert!(drawn(cx, Role::Button, "Schema cleanup, merged"), "what is done stands in the Done strip");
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
        assert!(drawn(cx, Role::Button, "Test library, working"));
        assert!(drawn(cx, Role::Button, "Rate limits, planned"), "a plan group is read and has no Job to open");
        assert!(drawn(cx, Role::Group, "Waits for Test library: lands not yet"));
    }
}
