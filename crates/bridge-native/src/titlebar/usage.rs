//! The plan rings in the end region, the card they open and the step-down notification
//! (`TitleBar.tsx` `PlanUsageFigures`, `PlanUsageLoading`, `LimitSection`; `downshift.tsx`).

use gpui::{
    anchored, canvas, deferred, div, point, prelude::*, px, Anchor, AnimationExt as _, AnyElement, Bounds, Context, FontWeight, Hsla,
    PathBuilder, Pixels, Point, Role, SharedString, svg,
};

use super::face::{offer_of, toast_of, Band, Harness, Hue, Limit, Reading, Remedy, Usage};
use super::parts::{glyph, kbd, mono, no_drag, small, tip, Btn, Weight};
use super::TitleBar;
use crate::assets::glyph_path;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// The glyph is 30 square: centre 15, the outer ring at radius 13 and the inner 4 inside it, 2.5 wide,
/// leaving room in the middle for the weekly percent.
const SIDE: f32 = 30.;
const OUTER: f32 = 13.;
const STEP: f32 = 4.;
const STROKE: f32 = 2.5;

/// With a harness beside the machine's own, each ring is a band of thin arcs, one a harness: the glyph grows to 34,
/// the five-hour band takes the outer slots and the weekly band the inner, with the weekly percent still in the middle.
const SIDE_NESTED: f32 = 34.;
const OUTSIDE: f32 = 16.25;
const PITCH: f32 = 2.;
const THIN: f32 = 1.5;
/// Space between the two bands, over the pitch between two arcs of one.
const BETWEEN: f32 = 1.;

fn tone_of(band: Band, look: &Look) -> Hsla {
    match band {
        Band::Normal => look.color(token::FG_MUTED),
        Band::Warning => look.color(token::STATUS_AWAITING_REVIEW),
        Band::Danger => look.color(token::STATUS_COMPLETED_FAILED),
    }
}

fn on_circle(centre: Point<Pixels>, radius: f32, turn: f32) -> Point<Pixels> {
    point(centre.x + px(radius * turn.sin()), centre.y - px(radius * turn.cos()))
}

/// A whole ring.
fn ring(centre: Point<Pixels>, radius: f32, stroke: f32) -> Option<gpui::Path<Pixels>> {
    let mut path = PathBuilder::stroke(px(stroke));
    path.move_to(point(centre.x + px(radius), centre.y));
    path.arc_to(point(px(radius), px(radius)), px(0.), false, true, point(centre.x - px(radius), centre.y));
    path.arc_to(point(px(radius), px(radius)), px(0.), false, true, point(centre.x + px(radius), centre.y));
    path.close();
    path.build().ok()
}

/// An arc starting `from` of a turn clockwise from twelve o'clock, running `run` of a turn.
fn arc(centre: Point<Pixels>, radius: f32, stroke: f32, from: f32, run: f32) -> Option<gpui::Path<Pixels>> {
    if run <= 0. {
        return None;
    }
    if run >= 0.999 {
        return ring(centre, radius, stroke);
    }
    let tau = std::f32::consts::TAU;
    let mut path = PathBuilder::stroke(px(stroke));
    path.move_to(on_circle(centre, radius, from * tau));
    path.arc_to(point(px(radius), px(radius)), px(0.), run > 0.5, true, on_circle(centre, radius, (from + run) * tau));
    path.build().ok()
}

/// A short stroke across a ring at `turn` of the way round: where the week's pace is.
fn tick(centre: Point<Pixels>, radius: f32, stroke: f32, turn: f32) -> Option<gpui::Path<Pixels>> {
    let tau = std::f32::consts::TAU;
    let reach = stroke / 2. + 0.75;
    let mut path = PathBuilder::stroke(px(1.));
    path.move_to(on_circle(centre, radius - reach, turn * tau));
    path.line_to(on_circle(centre, radius + reach, turn * tau));
    path.build().ok()
}

/// Where a ring's pace tick sits and the ink it is drawn in.
type Tick = Option<(f32, Hsla)>;

/// What one ring paints: its fill and how far it runs, from where.
struct Ring {
    ink: Hsla,
    from: f32,
    run: f32,
    tick: Tick,
}

fn rings(track: Hsla, rings: Vec<Ring>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let centre = bounds.center();
            for (at, one) in rings.iter().enumerate() {
                let radius = OUTER - STEP * at as f32;
                if let Some(path) = ring(centre, radius, STROKE) {
                    window.paint_path(path, track);
                }
                if let Some(path) = arc(centre, radius, STROKE, one.from, one.run) {
                    window.paint_path(path, one.ink);
                }
                if let Some(path) = one.tick.and_then(|(turn, ink)| tick(centre, radius, STROKE, turn).map(|path| (path, ink))) {
                    window.paint_path(path.0, path.1);
                }
            }
        },
    )
    .size_full()
}

/// One thin arc of a harness at its own radius, on its own track.
struct Slot {
    radius: f32,
    ink: Hsla,
    run: f32,
    tick: Tick,
}

/// The five-hour band's slots from the outside in, then the weekly band's, a harness each, in the table's order.
fn slots_of(harnesses: &[Harness], look: &Look) -> Vec<Slot> {
    let inks = |hue: Hue| look.color(hue_token(hue));
    let mark = look.color(token::FG_DEFAULT);
    let five: Vec<(Hue, f32, Tick)> = harnesses.iter().filter_map(|one| one.five.as_ref().map(|reading| (one.hue, reading.arc, None))).collect();
    let week: Vec<(Hue, f32, Tick)> = harnesses
        .iter()
        .filter_map(|one| one.week.as_ref().map(|reading| (one.hue, reading.arc, reading.pace.map(|pace| (pace.at, mark)))))
        .collect();
    let weekly_from = OUTSIDE - PITCH * five.len() as f32 - BETWEEN;
    let band = |from: f32, arcs: Vec<(Hue, f32, Tick)>| {
        arcs.into_iter().enumerate().map(|(at, (hue, run, tick))| Slot { radius: from - PITCH * at as f32, ink: inks(hue), run, tick }).collect::<Vec<_>>()
    };
    let mut slots = band(OUTSIDE, five);
    slots.extend(band(weekly_from, week));
    slots
}

fn nested(track: Hsla, slots: Vec<Slot>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let centre = bounds.center();
            for one in &slots {
                if let Some(path) = ring(centre, one.radius, THIN) {
                    window.paint_path(path, track);
                }
                if let Some(path) = arc(centre, one.radius, THIN, 0., one.run) {
                    window.paint_path(path, one.ink);
                }
                if let Some((turn, ink)) = one.tick {
                    if let Some(path) = tick(centre, one.radius, THIN, turn) {
                        window.paint_path(path, ink);
                    }
                }
            }
        },
    )
    .size_full()
}

/// A harness's colour: the series that says which harness it is, as a graph says which line (`chart.css`).
fn hue_token(hue: Hue) -> Token {
    match hue {
        Hue::Primary => token::CHART_2,
        Hue::Second => token::CHART_1,
        Hue::Proxy => token::CHART_3,
    }
}

/// What a row of the table says to VoiceOver: the harness, each window it has, and its Jobs.
fn harness_said(one: &Harness) -> String {
    let window = |name: &str, reading: &Option<Reading>| {
        reading.as_ref().map(|reading| match &reading.resets_in {
            Some(resets) => format!("{name} {}%, resets in {resets}", reading.percent),
            None => format!("{name} {}%", reading.percent),
        })
    };
    let mut parts = vec![one.name.to_string()];
    parts.extend(window("5-hour limit", &one.five));
    parts.extend(window("Weekly limit", &one.week));
    if one.week.as_ref().and_then(|reading| reading.pace).is_some_and(|pace| pace.ahead) {
        parts.push("ahead of pace".to_string());
    }
    parts.push(if one.jobs == 1 { "1 Job".to_string() } else { format!("{} Jobs", one.jobs) });
    parts.join(", ")
}

/// One window's cell: its percent in the band's tone, then when it resets. Empty where the harness has none.
fn reading_cell(look: &Look, id: (&'static str, usize), reading: Option<&Reading>) -> gpui::Stateful<gpui::Div> {
    let cell = div().id(id).flex_1().min_w_0().flex().items_baseline().gap(look.length(token::SPACE_2));
    let Some(reading) = reading else { return cell };
    let cell = cell
        .child(div().font_family(mono(look)).text_color(tone_of(reading.band, look)).child(format!("{}%", reading.percent)))
        .children(reading.resets_in.clone().map(|resets| {
            small(look).font_family(mono(look)).text_color(look.color(token::FG_SUBTLE)).child(resets)
        }));
    match reading.spend.clone() {
        Some(spend) => cell.tooltip(tip(spend)),
        None => cell,
    }
}

impl TitleBar {
    /// The rings, the loading glyph, or nothing.
    pub(super) fn meter(&self, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let side = px(SIDE);
        let track = look.color(token::BG_HOVER);
        let ring_ink = Self::focus_ring(look);
        match &self.face.usage {
            Usage::Hidden => None,
            Usage::Loading => {
                let ink = look.color(token::FG_MUTED);
                let period = look.duration(token::DURATION_PULSE).mul_f32(1.25);
                Some(
                    labelled(
                        no_drag(div()
                            .id("plan-usage-loading")
                            .flex_none()
                            .size(side)
                            .tooltip(tip("Analyzing Usage"))
                            .child(div().size(side).with_animation("plan-usage-sweep", gpui::Animation::new(period).repeat(), move |holder, at| {
                                // An arc of a quarter on each track: the outer clockwise, the inner reversed.
                                holder.child(rings(track, vec![Ring { ink, from: at, run: 0.25, tick: None }, Ring { ink, from: 1. - at, run: 0.25, tick: None }]))
                            }))),
                        Role::Image,
                        "Analyzing Usage",
                    )
                    .into_any_element(),
                )
            }
            Usage::Limits(limits) => {
                let name: SharedString = Usage::meter_name(limits).into();
                let drawn: Vec<Ring> = limits.iter().map(|one| Ring { ink: tone_of(one.band, look), from: 0., run: one.arc, tick: one.pace.map(|pace| (pace.at, look.color(token::FG_DEFAULT))) }).collect();
                // Beside the machine's own agent, each ring is a band of arcs in the harnesses' colours.
                let slots = (!self.face.harnesses.is_empty()).then(|| slots_of(&self.face.harnesses, look));
                let side = if slots.is_some() { px(SIDE_NESTED) } else { side };
                // The middle is narrower between the thin bands, so the weekly percent is set a point smaller.
                let figure_size = if slots.is_some() { px(8.) } else { px(9.) };
                let weekly: Option<(SharedString, Hsla)> = limits.iter().find(|one| one.name == "Weekly limit").map(|one| {
                    // The figure is plain text, and warns only for being ahead of the pace.
                    (one.percent.to_string().into(), if one.ahead() { tone_of(Band::Warning, look) } else { look.color(token::FG_DEFAULT) })
                });
                let bell = self.face.downshift.as_ref().and_then(|(state, until)| offer_of(state, until).attention);
                let at = std::rc::Rc::clone(&self.at.meter);
                Some(
                    labelled(
                        no_drag(div()
                            .id("plan-usage")
                            .relative()
                            .flex_none()
                            .h(look.length(token::H_CONTROL_LG))
                            .flex()
                            .items_center()
                            .gap(look.length(token::SPACE_1))
                            .px(look.length(token::SPACE_2))
                            .rounded(look.length(token::RADIUS_LG))
                            .border(look.length(token::BORDER_WIDTH))
                            .border_color(gpui::transparent_black())
                            .cursor_pointer()
                            .track_focus(&self.meter_focus)
                            .focus_visible(move |style| style.border_color(ring_ink))
                            .hover(|style| style.bg(look.color(token::BG_HOVER)))
                            // Esc puts a card the keys opened away, and the keys stay on the meter.
                            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                                if event.keystroke.key == "escape" && this.popup == Some(super::Popup::Usage { pinned: false }) {
                                    this.meter_quiet = true;
                                    this.meter_by_keys = false;
                                    this.shut(window, cx);
                                    cx.stop_propagation();
                                }
                            }))
                            .child(canvas(move |bounds, _, _| at.set(Some(bounds)), |_, _, _, _| {}).absolute().size_full())
                            .child(
                                div()
                                    .relative()
                                    .flex_none()
                                    .size(side)
                                    .child(div().absolute().top_0().left_0().size(side).map(|holder| match slots {
                                        Some(slots) => holder.child(nested(track, slots)),
                                        None => holder.child(rings(track, drawn)),
                                    }))
                                    .children(weekly.map(|(figure, figure_ink)| {
                                        div()
                                            .absolute()
                                            .top_0()
                                            .left_0()
                                            .size(side)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .font_family(mono(look))
                                            .text_size(figure_size)
                                            .line_height(px(10.))
                                            .text_color(figure_ink)
                                            .child(figure)
                                    })),
                            )
                            .children(bell.map(|said| {
                                labelled(
                                    div()
                                        .id("plan-usage-attention")
                                        .flex_none()
                                        .tooltip(tip(said.clone()))
                                        .child(glyph("bell-ring", px(12.), look.color(token::STATUS_AWAITING_REVIEW))),
                                    Role::Image,
                                    said,
                                )
                            }))
                            .on_hover(cx.listener(|this, over: &bool, window, cx| this.meter_hovered(*over, window, cx)))
                            .on_click(cx.listener(|this, _, window, cx| this.meter_pressed(window, cx)))),
                        Role::Button,
                        name,
                    )
                    .into_any_element(),
                )
            }
        }
    }

    /// The plan card: a head, a title, a section for each limit, and the keys that work in it.
    pub(super) fn usage_card(&self, limits: &[Limit], look: &Look, cx: &Context<Self>) -> AnyElement {
        let weekly_offer = self.face.downshift.as_ref().map(|(state, until)| offer_of(state, until));
        // With harnesses beside the machine's own, the table says every limit once; a section stays only for the
        // weekly limit while an offer stands on it, since its acts live there.
        let table = (!self.face.harnesses.is_empty()).then(|| self.harness_table(look));
        let sections: Vec<AnyElement> = limits
            .iter()
            .enumerate()
            .filter_map(|(at, one)| {
                let offer = (one.name == "Weekly limit").then(|| weekly_offer.clone()).flatten();
                (table.is_none() || offer.is_some()).then(|| self.limit_section(look, if table.is_some() { at.max(1) } else { at }, one, offer, cx))
            })
            .collect();
        labelled(
            div()
                .id("plan-card")
                .track_focus(&self.popup_focus)
                .capture_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                    "escape" => {
                        this.escape(window, cx);
                        cx.stop_propagation();
                    }
                    "enter" => {
                        // Keep open: the card stays and is pinned.
                        this.popup = Some(super::Popup::Usage { pinned: true });
                        cx.stop_propagation();
                        cx.notify();
                    }
                    _ => {}
                }))
                .on_hover(cx.listener(|this, over: &bool, _, cx| {
                    this.over_card = *over;
                    cx.notify();
                }))
                .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                    if this.menu.is_none() && this.dialog.is_none() {
                        this.shut(window, cx);
                    }
                }))
                .occlude()
                .child(
                    super::parts::card(look)
                        .w(look.length(token::W_TOOLTIP))
                        .gap(look.length(token::SPACE_3))
                        .p(look.length(token::SPACE_4))
                        .border_t(look.length(token::BORDER_WIDTH) * 2.)
                        .border_color(look.color(token::BORDER_DEFAULT))
                        .child(
                            small(look)
                                .flex()
                                .items_center()
                                .gap(look.length(token::SPACE_2))
                                .text_color(look.color(token::FG_MUTED))
                                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                                .child(glyph("activity", look.length(token::SPACE_4), look.color(token::FG_MUTED)))
                                .child("Plan"),
                        )
                        .child(
                            div()
                                .text_size(look.length(token::TEXT_SM))
                                .line_height(look.length(token::LEADING_SM))
                                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                                .child("Plan limits"),
                        )
                        .children(self.face.week_pace.as_ref().map(|week| super::pace_card::week(week, look)))
                        .children(table)
                        .children(sections)
                        .child(
                            small(look)
                                .flex()
                                .flex_wrap()
                                .gap_x(look.length(token::SPACE_3))
                                .gap_y(look.length(token::SPACE_1))
                                .pt(look.length(token::SPACE_3))
                                .border_t(look.length(token::BORDER_WIDTH))
                                .border_color(look.color(token::BORDER_SUBTLE))
                                .text_color(look.color(token::FG_MUTED))
                                .child(div().flex().items_center().gap(look.length(token::SPACE_1)).child(kbd("Enter", look)).child("Keep open"))
                                .child(div().flex().items_center().gap(look.length(token::SPACE_1)).child(kbd("Esc", look)).child("Close")),
                        ),
                ),
            Role::Region,
            "Plan limits",
        )
        .into_any_element()
    }

    /// The table the card opens with beside the machine's own agent: a row a harness, its mark, its two windows and the
    /// Jobs on it, in the same columns down the card. A window a harness has none of leaves its cell empty.
    fn harness_table(&self, look: &Look) -> AnyElement {
        let mark = look.length(token::SPACE_4);
        let jobs = look.length(token::SPACE_8);
        let gap = look.length(token::SPACE_2);
        let head = |label: &'static str| small(look).text_color(look.color(token::FG_SUBTLE)).child(label);
        let rows: Vec<AnyElement> = self
            .face
            .harnesses
            .iter()
            .enumerate()
            .map(|(at, one)| {
                let ink = look.color(hue_token(one.hue));
                let said: SharedString = harness_said(one).into();
                labelled(
                    div()
                        .id(("harness", at))
                        .flex()
                        .items_center()
                        .gap(gap)
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .child(labelled(
                            div()
                                .id(("harness-mark", at))
                                .flex_none()
                                .w(mark)
                                .flex()
                                .items_center()
                                .tooltip(tip(one.name.clone()))
                                .child(if one.icon.is_empty() {
                                    div().size(look.length(token::SPACE_2)).rounded_full().bg(ink).into_any_element()
                                } else {
                                    svg().path(glyph_path(&one.icon)).size(look.length(token::SPACE_3)).flex_none().text_color(ink).into_any_element()
                                }),
                            Role::Image,
                            one.name.clone(),
                        ))
                        .child(reading_cell(look, ("harness-five", at), one.five.as_ref()))
                        .child(reading_cell(look, ("harness-week", at), one.week.as_ref()))
                        .child(
                            div()
                                .flex_none()
                                .w(jobs)
                                .flex()
                                .justify_end()
                                .font_family(mono(look))
                                .text_color(look.color(if one.jobs == 0 { token::FG_SUBTLE } else { token::FG_DEFAULT }))
                                .child(one.jobs.to_string()),
                        ),
                    Role::Row,
                    said,
                )
                .into_any_element()
            })
            .collect();
        labelled(
            div()
                .id("harness-table")
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(gap)
                        .child(div().flex_none().w(mark))
                        .child(head("5-hour").flex_1().min_w_0())
                        .child(head("Weekly").flex_1().min_w_0())
                        .child(head("Jobs").flex_none().w(jobs).flex().justify_end()),
                )
                .children(rows),
            Role::Group,
            "Usage by agent",
        )
        .into_any_element()
    }

    /// One limit: its name and percent on a line, when it resets, any offer's fact and its acts.
    fn limit_section(&self, look: &Look, at: usize, one: &Limit, offer: Option<super::face::Offer>, cx: &Context<Self>) -> AnyElement {
        let tone = tone_of(one.band, look);
        let mut facts: Vec<(&'static str, SharedString, bool)> = Vec::new();
        if let Some(resets) = &one.resets_in {
            facts.push(("Resets in", resets.clone(), true));
        }
        if let Some(offer) = &offer {
            facts.push(("Default model", offer.default_model.clone(), false));
        }
        let acts: Vec<AnyElement> = offer
            .iter()
            .flat_map(|offer| offer.acts.iter().enumerate())
            .map(|(index, act)| {
                let remedy = act.remedy;
                let weight = if act.primary { Weight::Primary } else { Weight::Secondary };
                labelled(
                    Btn::new(("offer-act", index), act.label.clone(), weight)
                        .draw(look, cx)
                        .on_click(cx.listener(move |this, _, window, cx| this.remedy_pressed(remedy, window, cx))),
                    Role::Button,
                    act.label.clone(),
                )
                .into_any_element()
            })
            .collect();
        labelled(
            div()
                .id(("limit", at))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .when(at > 0, |section| {
                    section.pt(look.length(token::SPACE_3)).border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE))
                })
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .justify_between()
                        .gap(look.length(token::SPACE_3))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                        .child(one.name)
                        .child(div().font_family(mono(look)).text_color(tone).child(format!("{}%", one.percent))),
                )
                .children((!facts.is_empty()).then(|| {
                    div().flex().flex_col().gap(look.length(token::BORDER_WIDTH) * 2.).children(facts.into_iter().map(|(term, value, is_mono)| {
                        small(look)
                            .flex()
                            .gap(look.length(token::SPACE_2))
                            .child(div().text_color(look.color(token::FG_SUBTLE)).child(term))
                            .child(div().text_color(look.color(token::FG_DEFAULT)).when(is_mono, |value| value.font_family(mono(look))).child(value))
                    }))
                }))
                .children((!acts.is_empty()).then(|| {
                    div().flex().flex_wrap().gap(look.length(token::SPACE_2)).mt(look.length(token::SPACE_1)).children(acts)
                })),
            Role::Region,
            one.name,
        )
        .into_any_element()
    }

    /// The step-down notification at the window's bottom right: one sentence and one act.
    pub(super) fn toast(&self, look: &Look, viewport: gpui::Size<Pixels>, cx: &Context<Self>) -> Option<AnyElement> {
        let (state, _) = self.face.downshift.as_ref()?;
        let toast = toast_of(state)?;
        let remedy = toast.remedy;
        let chooses = toast.sentence_chooses;
        let inset = look.length(token::SPACE_6);
        let sentence = div()
            .id("toast-text")
            .flex_1()
            .min_w_0()
            .child(toast.text.clone())
            .when(chooses, |text| {
                text.cursor_pointer()
                    .hover(|style| style.underline())
                    .on_click(cx.listener(|this, _, window, cx| this.remedy_pressed(Remedy::Choose, window, cx)))
            });
        Some(
            deferred(
                anchored().position(point(viewport.width - inset, viewport.height - inset)).anchor(Anchor::BottomRight).child(labelled(
                    div().id("toast").child(
                        super::parts::card(look)
                            .max_w(look.length(token::W_TOAST))
                            .flex_row()
                            .items_center()
                            .gap(look.length(token::SPACE_4))
                            .p(look.length(token::SPACE_4))
                            .text_size(look.length(token::TEXT_SM))
                            .line_height(look.length(token::LEADING_SM))
                            .child(sentence)
                            .child(labelled(
                                div()
                                    .id("toast-action")
                                    .flex_none()
                                    .cursor_pointer()
                                    .focusable()
                                    .tab_stop(true)
                                    .text_size(look.length(token::TEXT_XS))
                                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                                    .text_color(look.color(token::ACCENT))
                                    .hover(|style| style.text_color(look.color(token::ACCENT_HOVER)))
                                    .child(toast.action.clone())
                                    .on_click(cx.listener(move |this, _, window, cx| this.remedy_pressed(remedy, window, cx))),
                                Role::Button,
                                toast.action.clone(),
                            )),
                    ),
                    Role::Status,
                    toast.text.clone(),
                )),
            )
            .with_priority(3)
            .into_any_element(),
        )
    }
}
