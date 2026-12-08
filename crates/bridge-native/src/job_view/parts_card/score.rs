//! A score vote: he picks one take, and keeps parts of the others he likes (his words of 4 Dec). Pick at a take's head picks
//! it, and every named part of it is kept; a press on a part of another take keeps it or lets it go. Send goes once a take is
//! picked, and sends every other named part as dropped. Sent, the takes stand back under his pick and the parts he kept, read
//! off the newest score Fleet kept for the vote.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use gpui::{div, prelude::*, px, AnyElement, ClickEvent, Context, FontWeight, KeyDownEvent, Pixels, Point, Role, SharedString, Window};
use ipc::{ArtifactPart, PartContent, PartTake, SceneKind, VoteCast, VoteForm, VoteMark, VoteResult};

use super::super::rows::tip;
use super::super::JobView;
use super::{effective, part_key, pick_mark, presses_on_enter, sheet_order, sheet_shown, sheet_step, split_key, Ctx, ANSWER_PART};
use crate::labels::labelled;
use crate::look::{token, Look};

/// His answer to one score vote: the take he picked, and the parts he kept on the others, by take id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::job_view) struct Marks {
    pub(in crate::job_view) pick: Option<String>,
    pub(in crate::job_view) kept: BTreeMap<String, BTreeSet<String>>,
}

impl Marks {
    /// The place of the picked take among `takes`.
    pub(in crate::job_view) fn pick_at(&self, takes: &[PartTake]) -> Option<usize> {
        let pick = self.pick.as_deref()?;
        takes.iter().position(|take| take.id == pick)
    }
}

/// A takes part of the score form, asking or not.
pub(in crate::job_view) fn is_scored(part: &ArtifactPart) -> bool {
    matches!(part.content, PartContent::Takes { form: VoteForm::Score, .. })
}

/// A score vote that still asks.
pub(in crate::job_view) fn is_score(part: &ArtifactPart) -> bool {
    part.is_open_ask() && is_scored(part)
}

/// The vote's named parts.
fn names_of(part: &ArtifactPart) -> &[String] {
    match &part.content {
        PartContent::Takes { parts, .. } => parts,
        _ => &[],
    }
}

pub(super) fn takes_of(part: &ArtifactPart) -> &[PartTake] {
    match &part.content {
        PartContent::Takes { takes, .. } => takes,
        _ => &[],
    }
}

/// The vote's names a take's picture carries, in the order its page holds them: what Tab walks and Send marks.
pub(super) fn take_names(take: &PartTake, names: &[String]) -> Vec<String> {
    let Some(scene) = take.scene.as_deref().and_then(|text| ipc::decode::<ipc::RawScene>("a take's scene", text.as_bytes()).ok()).and_then(|raw| raw.scene()) else { return Vec::new() };
    let mut found: Vec<String> = Vec::new();
    for html in scene.nodes.iter().filter(|node| node.kind == SceneKind::Mock).filter_map(|node| node.html.as_deref()) {
        for one in crate::scene::mock_page::outline(html) {
            // A `data-part` is the key, or the key with its place among the same name; words or a path are no name.
            let named = one.key == one.label || one.key.strip_prefix(one.label.as_str()).is_some_and(|rest| rest.starts_with('[') && rest.ends_with(']'));
            if named && names.contains(&one.label) && !found.contains(&one.label) {
                found.push(one.label);
            }
        }
    }
    found
}

/// The marks as Fleet takes them, once a take is picked: each take in the vote's order, each name its picture carries in the
/// vote's order, kept where it is on the picked take or he kept it, else dropped.
pub(super) fn vote_marks(takes: &[PartTake], names: &[String], marks: &Marks) -> Vec<VoteMark> {
    let Some(pick) = marks.pick.as_deref() else { return Vec::new() };
    let mut out = Vec::new();
    for take in takes {
        let carried = take_names(take, names);
        let kept = marks.kept.get(&take.id);
        for name in names.iter().filter(|name| carried.contains(name)) {
            let keep = take.id == pick || kept.is_some_and(|kept| kept.contains(name));
            out.push(VoteMark { take: take.id.clone(), part: name.clone(), keep });
        }
    }
    out
}

/// The newest score Fleet kept for vote `part`: the parts kept, by take, and the pick, which is the first take whose every
/// part was kept.
fn cast_marks(votes: &[VoteCast], part: &str) -> Option<Marks> {
    votes.iter().rev().filter(|cast| cast.vote == part).find_map(|cast| match &cast.result {
        VoteResult::Score { marks, .. } => {
            let mut out = Marks::default();
            for mark in marks.iter().filter(|mark| mark.keep) {
                out.kept.entry(mark.take.clone()).or_default().insert(mark.part.clone());
            }
            out.pick = marks.iter().map(|mark| &mark.take).find(|take| marks.iter().filter(|mark| &mark.take == *take).all(|mark| mark.keep)).cloned();
            Some(out)
        }
        _ => None,
    })
}

/// Where Pick stands: at a take's head while the vote asks, in the sheet's strip, or on a vote sent.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PickShown {
    Open,
    Strip,
    Sent,
}

const PICK_TIP: &str = "This take is your answer; press parts on the others to keep them too";

/// Pick's radio: a ring, filled in the accent hue on the picked take.
fn radio(look: &Look, picked: bool) -> gpui::Div {
    let accent = look.color(token::ACCENT);
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::SPACE_3))
        .rounded_full()
        .border(look.length(token::BORDER_WIDTH))
        .border_color(if picked { accent } else { look.color(token::BORDER_STRONG) })
        .when(picked, |radio| radio.child(div().size(look.length(token::SPACE_1) * 1.5).rounded_full().bg(accent)))
}

impl JobView {
    /// His answer on score vote `key` of Job `job`: the one he is making while it asks, else the newest score Fleet kept for it,
    /// else what he sent.
    pub(super) fn score_marks_in(&self, job: &str, key: &str, part: &ArtifactPart) -> Marks {
        if !part.is_open_ask() {
            let kept = split_key(key).and_then(|(artifact, _)| self.artifact_of(job, artifact)).and_then(|held| cast_marks(&held.votes, &part.id));
            if let Some(kept) = kept {
                return kept;
            }
        }
        self.pages.get(job).and_then(|page| page.cards.parts.scores.get(key).cloned()).unwrap_or_default()
    }

    /// The score vote `key` of the shown Job, while it asks.
    fn score_part(&self, key: &str) -> Option<ArtifactPart> {
        self.part_of_key(key).map(|(_, part)| part).filter(is_score)
    }

    /// His answer on score vote `key` of the shown Job, while he makes it.
    fn held_marks(&self, key: &str) -> Marks {
        self.pages.get(self.shown.as_deref().unwrap_or_default()).and_then(|page| page.cards.parts.scores.get(key)).cloned().unwrap_or_default()
    }

    /// The take in front of score vote `key`: in the sheet the one drawn large; in a card the one drawn large, else the one the
    /// arrows or a press put there.
    pub(super) fn score_front(&self, job: &str, key: &str, takes: &[PartTake], sheet: bool) -> usize {
        let Some(state) = self.pages.get(job).map(|page| &page.cards.parts) else { return 0 };
        let large = state.large.get(key).copied().filter(|at| *at < takes.len());
        if sheet {
            return sheet_shown(&sheet_order(takes), large, None);
        }
        large.or_else(|| state.score_at.get(key).map(|(at, _)| *at)).filter(|at| *at < takes.len()).unwrap_or(0)
    }

    /// What the picture of take `at` of score vote `key` draws over itself.
    pub(super) fn score_of(&self, c: &Ctx, key: &str, at: usize, part: &ArtifactPart, marks: &Marks) -> Rc<crate::scene::Score> {
        let takes = takes_of(part);
        let take = &takes[at];
        let front = self.score_front(&c.job, key, takes, c.sheet) == at;
        let focus = c.state().score_at.get(key).and_then(|(_, name)| name.clone()).filter(|_| front && part.is_open_ask());
        Rc::new(crate::scene::Score {
            take: pick_mark(&take.title).0.to_string(),
            names: names_of(part).to_vec(),
            kept: marks.kept.get(&take.id).cloned().unwrap_or_default(),
            picked: marks.pick.as_deref() == Some(take.id.as_str()),
            focus,
            sent: !part.is_open_ask(),
        })
    }

    fn score_changed(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some((artifact, _)) = split_key(key) {
            let artifact = artifact.to_string();
            self.parts_changed(&artifact, cx);
        }
    }

    /// A press on `name` of take `at`: kept where it was not, let go where it was. On the picked take every part is kept, and a
    /// press changes nothing.
    pub(in crate::job_view) fn toggle_kept(&mut self, key: &str, at: usize, name: &str, cx: &mut Context<Self>) {
        let Some(part) = self.score_part(key) else { return };
        let Some(take) = takes_of(&part).get(at).map(|take| take.id.clone()) else { return };
        if self.held_marks(key).pick.as_deref() == Some(take.as_str()) {
            return;
        }
        let Some(state) = self.parts_state_mut() else { return };
        let kept = state.scores.entry(key.to_string()).or_default().kept.entry(take).or_default();
        if !kept.remove(name) {
            kept.insert(name.to_string());
        }
        self.score_changed(key, cx);
    }

    /// Pick on take `at`: it is his answer, in place of the take picked before.
    pub(in crate::job_view) fn pick_scored(&mut self, key: &str, at: usize, cx: &mut Context<Self>) {
        let Some(part) = self.score_part(key) else { return };
        let Some(take) = takes_of(&part).get(at).map(|take| take.id.clone()) else { return };
        if let Some(state) = self.parts_state_mut() {
            state.scores.entry(key.to_string()).or_default().pick = Some(take);
            state.score_at.entry(key.to_string()).or_insert((at, None)).0 = at;
        }
        self.score_changed(key, cx);
    }

    /// Enter and P: the take in front is picked.
    fn pick_front(&mut self, key: &str, sheet: bool, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let Some(part) = self.score_part(key) else { return };
        let front = self.score_front(&job, key, takes_of(&part), sheet);
        self.pick_scored(key, front, cx);
    }

    /// K and Space: the name Tab is on is kept or let go; with none, the first of the take in front, which Tab is then on.
    fn keep_focused(&mut self, key: &str, sheet: bool, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let Some(part) = self.score_part(key) else { return };
        let takes = takes_of(&part);
        let front = self.score_front(&job, key, takes, sheet);
        let Some(take) = takes.get(front).cloned() else { return };
        let focused = self.pages.get(&job).and_then(|page| page.cards.parts.score_at.get(key)).and_then(|(_, name)| name.clone());
        let Some(name) = focused.or_else(|| take_names(&take, names_of(&part)).into_iter().next()) else { return };
        if let Some(state) = self.parts_state_mut() {
            state.score_at.insert(key.to_string(), (front, Some(name.clone())));
        }
        self.toggle_kept(key, front, &name, cx);
        self.score_changed(key, cx);
    }

    /// ← and →: the take before or after comes in front, with no part under Tab.
    pub(in crate::job_view) fn score_step(&mut self, key: &str, back: bool, sheet: bool, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let Some(part) = self.score_part(key) else { return };
        let takes = takes_of(&part);
        if takes.is_empty() {
            return;
        }
        let at = self.score_front(&job, key, takes, sheet);
        let large = self.pages.get(&job).is_some_and(|page| page.cards.parts.large.contains_key(key));
        let to = if sheet { sheet_step(&sheet_order(takes), at, if back { -1 } else { 1 }) } else if back { (at + takes.len() - 1) % takes.len() } else { (at + 1) % takes.len() };
        if to != at {
            crate::ui_sounds::moved();
        }
        if let Some(state) = self.parts_state_mut() {
            state.score_at.insert(key.to_string(), (to, None));
        }
        if sheet || large {
            self.large_take(key, Some(to), cx);
        } else {
            self.score_changed(key, cx);
        }
    }

    /// Tab and Shift+Tab: the next or the previous named part of the take in front. False past either end, where Tab goes on to
    /// the next control as it does everywhere.
    fn score_tab(&mut self, key: &str, back: bool, sheet: bool, cx: &mut Context<Self>) -> bool {
        let Some(job) = self.shown.clone() else { return false };
        let Some(part) = self.score_part(key) else { return false };
        let takes = takes_of(&part);
        let front = self.score_front(&job, key, takes, sheet);
        let Some(take) = takes.get(front) else { return false };
        let names = take_names(take, names_of(&part));
        let on = self.pages.get(&job).and_then(|page| page.cards.parts.score_at.get(key)).and_then(|(_, name)| name.as_ref()).and_then(|name| names.iter().position(|one| one == name));
        let to = match (on, back) {
            (None, false) => Some(0),
            (None, true) => names.len().checked_sub(1),
            (Some(at), false) => Some(at + 1).filter(|to| *to < names.len()),
            (Some(at), true) => at.checked_sub(1),
        };
        let name = to.and_then(|to| names.get(to).cloned());
        if let Some(state) = self.parts_state_mut() {
            state.score_at.insert(key.to_string(), (front, name.clone()));
        }
        self.score_changed(key, cx);
        name.is_some()
    }

    /// The keys of a score vote, while the keys are in its takes and not in a box: ← and → the take in front, Enter and P pick
    /// it, Tab its parts, K and Space keep one, ⌘↵ sends. True where the key was the vote's.
    pub(in crate::job_view) fn score_key(&mut self, key: &str, event: &KeyDownEvent, sheet: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if window.context_stack().iter().any(|context| context.contains(crate::keymap::TEXT_BOX)) {
            return false;
        }
        if self.score_part(key).is_none() {
            return false;
        }
        let modifiers = event.keystroke.modifiers;
        let pressed = event.keystroke.key.as_str();
        if pressed == "enter" && modifiers.platform && !modifiers.shift && !modifiers.alt && !modifiers.control {
            self.send_score(key, window, cx);
            return true;
        }
        if pressed == "tab" && !modifiers.platform && !modifiers.alt && !modifiers.control {
            return self.score_tab(key, modifiers.shift, sheet, cx);
        }
        if modifiers.modified() {
            return false;
        }
        match pressed {
            "left" | "right" => self.score_step(key, pressed == "left", sheet, cx),
            "enter" | "p" => self.pick_front(key, sheet, cx),
            "k" | "space" => self.keep_focused(key, sheet, cx),
            _ => return false,
        }
        true
    }

    /// A press on take `at`'s picture, drawn under `held`: the named part under it is kept or let go, and the take comes in front.
    pub(in crate::job_view) fn press_score(&mut self, held: &str, key: &str, at: usize, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(part) = self.score_part(key) else { return };
        let large = self.shown.as_ref().and_then(|job| self.pages.get(job)).is_some_and(|page| page.cards.parts.large.contains_key(key));
        if let Some(state) = self.parts_state_mut() {
            state.score_at.insert(key.to_string(), (at, None));
        }
        match crate::scene::named_at(held, position, names_of(&part)) {
            Some(name) => self.toggle_kept(key, at, &name, cx),
            None if !large => self.score_changed(key, cx),
            None => {}
        }
    }

    /// Send: his pick and the parts he kept go to the Job, every other named part dropped. False where nothing went, as before
    /// a take is picked.
    pub(in crate::job_view) fn send_score(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(artifact) = split_key(key).map(|(artifact, _)| artifact.to_string()) else { return false };
        let Some(part) = self.score_part(key) else { return false };
        let sent = vote_marks(takes_of(&part), names_of(&part), &self.held_marks(key));
        if sent.is_empty() {
            return false;
        }
        if let Some(state) = self.parts_state_mut() {
            state.score_at.remove(key);
        }
        self.answer_part_marked(&artifact, &part, sent, window, cx);
        true
    }

    // ---- drawn ----------------------------------------------------------------------------------------------------

    /// Pick at a take's head, one take picked at a time as a radio picks: on the picked take it reads Your pick, in the accent
    /// hue. In the sheet's strip and once sent, only the picked take's chip stands, and it takes no press.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn score_pick(&self, c: &Ctx, key: &str, at: usize, title: &str, picked: bool, shown: PickShown, cx: &Context<Self>) -> Option<AnyElement> {
        if shown != PickShown::Open && !picked {
            return None;
        }
        let look = c.look;
        let accent = look.color(token::ACCENT);
        let word = if picked { "Your pick" } else { "Pick" };
        let said = if shown == PickShown::Sent { "The take you picked" } else { PICK_TIP };
        let chip = div()
            .id(SharedString::from(format!("score-pick:{key}:{at}:{}", shown as u8)))
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .h(look.length(token::H_CONTROL_SM))
            .px(look.length(token::SPACE_2))
            .rounded_full()
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(if picked { accent } else { look.color(token::FG_MUTED) })
            .when(picked, |chip| chip.bg(accent.opacity(0.14)))
            .tooltip(tip(said))
            .child(radio(look, picked))
            .child(word);
        let name = format!("{word}: {}", pick_mark(title).0);
        if shown != PickShown::Open {
            return Some(labelled(chip, Role::Status, name).into_any_element());
        }
        let (key, job) = (key.to_string(), c.job.to_string());
        let chip = chip
            .cursor_pointer()
            .when(!picked, |chip| chip.hover(|style| style.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT))))
            .tab_index(0)
            .focus_visible(|style| style.border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::ACCENT)))
            .on_key_down(|event: &KeyDownEvent, _, cx| presses_on_enter(event, cx))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.as_job(&job, |this| {
                    this.pick_scored(&key, at, cx);
                    this.focus_card_of(&key, window, cx);
                });
            }));
        Some(labelled(chip, Role::RadioButton, name).into_any_element())
    }

    /// The picture of a take of a score vote made a button: a press marks the named part under it.
    pub(super) fn score_press(&self, c: &Ctx, key: &str, at: usize, take: &PartTake, held: &str, picture: AnyElement, cx: &Context<Self>) -> AnyElement {
        let (press, held, job) = (key.to_string(), held.to_string(), c.job.to_string());
        labelled(
            div()
                .id(SharedString::from(format!("take-picture:{key}:{at}")))
                .w_full()
                .cursor_pointer()
                .child(picture)
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    // A drag pans a picture drawn large; only a press that stayed put marks.
                    if let ClickEvent::Mouse(click) = event {
                        let travel = click.up.position - click.down.position;
                        if travel.x.abs() > px(4.) || travel.y.abs() > px(4.) {
                            return;
                        }
                    }
                    let Some(position) = event.mouse_position() else { return };
                    this.as_job(&job, |this| {
                        this.press_score(&held, &press, at, position, cx);
                        this.focus_card_of(&press, window, cx);
                    });
                })),
            Role::Group,
            format!("Picture: {}", pick_mark(&take.title).0),
        )
        .into_any_element()
    }

    /// Send, which waits until a take is picked.
    fn score_send(&self, c: &Ctx, key: &str, ready: bool, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let (send, job) = (key.to_string(), c.job.to_string());
        labelled(
            super::super::acts::button(look, SharedString::from(format!("send-score:{key}")), "Send", super::super::acts::Tone::Primary, false, None, ready).when(ready, |button| {
                button.tooltip(tip("Send your pick to the Job, \u{2318}\u{21b5}")).on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.as_job(&job, |this| this.send_score(&send, window, cx));
                }))
            }),
            Role::Button,
            "Send",
        )
        .into_any_element()
    }

    /// The vote's foot: the Judge, Dismiss and Send. In the Needs you card it is pinned under the takes; in a card of the thread
    /// it ends the part, with Send alone.
    pub(super) fn score_foot(&self, c: &Ctx, key: &str, part: &ArtifactPart, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let marks = self.score_marks_in(&c.job, key, part);
        let send = self.score_send(c, key, marks.pick.is_some(), cx);
        let row = div().id(SharedString::from(format!("score-foot:{key}"))).w_full().flex().items_center().gap(look.length(token::SPACE_1)).child(div().flex_1());
        let row = if c.asked.is_some() {
            let (ix, id) = (c.ix, c.id.to_string());
            let dismiss = labelled(
                super::super::acts::button(look, SharedString::from(format!("dismiss:{}", c.id)), "Dismiss", super::super::acts::Tone::Ghost, false, None, true)
                    .px(look.length(token::SPACE_2))
                    .tooltip(tip("Put it away with no answer"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.dismiss_parts(ix, &id, window, cx);
                    })),
                Role::Button,
                "Dismiss",
            );
            let judge = self.judge_on_parts(c.ix, c.id, c.page, look, cx).map(|judge| judge.press);
            row.children(judge).child(dismiss).child(send)
        } else {
            row.child(send)
        };
        super::super::acts::gated(row, self.off_shown_to(ANSWER_PART, cx)).into_any_element()
    }

    /// The bar's answer in the review sheet for a score vote: Send, once a take is picked.
    pub(in crate::job_view) fn score_ready(&self, job: &str, key: &str) -> bool {
        self.pages.get(job).and_then(|page| page.cards.parts.scores.get(key)).is_some_and(|marks| marks.pick.is_some())
    }

    /// The score vote that still asks in an artifact ask, by key.
    pub(in crate::job_view) fn sheet_score(&self, item: &super::super::review::Item) -> Option<String> {
        let artifact = super::super::reader_sheet::artifact_in(item)?;
        let page = self.pages.get(item.job.as_str())?;
        let held = self.artifact_of(&item.job, artifact)?;
        held.parts.iter().find(|part| is_score(&effective(part, &part_key(artifact, &part.id), &page.cards.parts))).map(|part| part_key(artifact, &part.id))
    }

    /// The keys are in the score vote's takes in the review sheet.
    pub(in crate::job_view) fn score_focused(&self, item: &super::super::review::Item, window: &Window, cx: &gpui::App) -> bool {
        let Some(key) = self.sheet_score(item) else { return false };
        self.pages.get(item.job.as_str()).and_then(|page| page.keys.spot_of(&format!("score:{key}"))).is_some_and(|spot| spot.focus.contains_focused(window, cx))
    }

    /// Where the keys stand in the sheet's score vote, for its Tab round.
    pub(in crate::job_view) fn score_stop(&self, item: &super::super::review::Item) -> Option<gpui::FocusHandle> {
        let key = self.sheet_score(item)?;
        self.pages.get(item.job.as_str())?.keys.spot_of(&format!("score:{key}")).map(|spot| spot.focus)
    }

    /// What an ask wants of him, as its row and its tooltip say it: a score vote is a pick and the parts kept of the others.
    pub(in crate::job_view) fn ask_wants(&self, item: &super::super::review::Item, ask: super::super::review::Ask) -> &'static str {
        let scored = ask == super::super::review::Ask::Takes
            && super::super::reader_sheet::artifact_in(item).and_then(|artifact| self.artifact_of(&item.job, artifact)).is_some_and(|held| held.parts.iter().any(is_scored));
        if scored {
            "Pick a take and keep parts"
        } else {
            ask.wants()
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{px, size, Focusable, Role};
    use ipc::PartHow;

    use super::super::super::parts_fold::{drawn, redraw, rooted_job};
    use super::*;
    use crate::mock_parts::{CHAT_MARK_JOB as JOB, SCORE_ID};

    const CARD: &str = "Takes: Which parts of each document stay?";

    /// `score-takes`' Job with the vote on its Needs you card, each take's page drawn by the walk's stand-in web view, which
    /// lays its named parts out one under another.
    fn score_job<'a>(cx: &'a mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &'a mut gpui::VisualTestContext) {
        cx.update(crate::scene::mock_view::hold_walk);
        let (view, cx) = rooted_job(cx, "score-takes", JOB, size(px(1400.), px(2400.)), |_| {});
        redraw(cx);
        (view, cx)
    }

    /// Every element drawn with this role whose name starts `prefix`, with where it stands.
    fn all(cx: &mut gpui::VisualTestContext, role: Role, prefix: &str) -> Vec<(String, gpui::Bounds<Pixels>)> {
        cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().filter(|one| one.role == role && one.name.starts_with(prefix)).map(|one| (one.name.to_string(), one.shown)).collect()
        })
    }

    fn press(cx: &mut gpui::VisualTestContext, role: Role, name: &str) {
        let (_, at) = all(cx, role, name).into_iter().find(|(said, _)| said == name).unwrap_or_else(|| panic!("{name} was not drawn"));
        cx.simulate_click(at.center(), gpui::Modifiers::none());
        redraw(cx);
    }

    fn names(cx: &mut gpui::VisualTestContext, prefix: &str) -> Vec<String> {
        all(cx, Role::Button, prefix).into_iter().map(|(said, _)| said).collect()
    }

    fn radios(cx: &mut gpui::VisualTestContext) -> Vec<String> {
        all(cx, Role::RadioButton, "").into_iter().map(|(said, _)| said).filter(|said| said.starts_with("Pick: ") || said.starts_with("Your pick: ")).collect()
    }

    fn groups(cx: &mut gpui::VisualTestContext, prefix: &str) -> Vec<String> {
        all(cx, Role::Group, prefix).into_iter().map(|(said, _)| said).collect()
    }

    fn card_send(cx: &mut gpui::VisualTestContext) -> gpui::Bounds<Pixels> {
        let card = all(cx, Role::Article, CARD)[0].1;
        all(cx, Role::Button, "Send").into_iter().find(|(said, at)| said == "Send" && card.contains(&at.center())).expect("Send on the card").1
    }

    #[gpui::test]
    fn pick_moves_from_take_to_take_and_every_part_of_the_picked_take_is_kept(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = score_job(cx);
        assert!(drawn(cx, Role::Article, CARD), "the vote stands on the Needs you card");
        assert_eq!(radios(cx), ["Pick: Design review", "Pick: Incident", "Pick: Weekly status"], "each take's head has Pick, and none is picked");
        press(cx, Role::RadioButton, "Pick: Design review");
        assert_eq!(radios(cx), ["Your pick: Design review", "Pick: Incident", "Pick: Weekly status"]);
        assert_eq!(groups(cx, "Design review:"), ["Design review: header, kept", "Design review: cards, kept", "Design review: cards, kept", "Design review: actions, kept"], "every part of the pick is kept, and takes no press");
        assert!(names(cx, "Design review:").is_empty());
        press(cx, Role::RadioButton, "Pick: Incident");
        assert_eq!(radios(cx), ["Pick: Design review", "Your pick: Incident", "Pick: Weekly status"], "picking another moves the pick");
        assert_eq!(names(cx, "Design review:"), ["Design review: header", "Design review: cards", "Design review: cards", "Design review: actions"], "the take left goes back to no marks");
        assert_eq!(groups(cx, "Incident:"), ["Incident: header, kept", "Incident: timeline, kept", "Incident: callout, kept"]);
    }

    #[gpui::test]
    fn a_press_on_a_part_of_a_take_not_picked_keeps_it_and_a_second_lets_it_go(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = score_job(cx);
        press(cx, Role::RadioButton, "Pick: Incident");
        for said in ["Design review: cards, kept", "Design review: cards"] {
            let (_, at) = all(cx, Role::Button, "Design review: cards")[1].clone();
            cx.simulate_click(at.center(), gpui::Modifiers::none());
            redraw(cx);
            assert_eq!(names(cx, "Design review: cards"), [said, said], "a press on one cards marks every cards of the take");
        }
        assert!(names(cx, "").iter().all(|said| !said.ends_with(", dropped")), "nothing reads as dropped");
        press(cx, Role::Button, "Design review: header");
        assert_eq!(names(cx, "Design review:"), ["Design review: header, kept", "Design review: cards", "Design review: cards", "Design review: actions"]);
        let (_, at) = all(cx, Role::Group, "Incident: timeline, kept")[0].clone();
        cx.simulate_click(at.center(), gpui::Modifiers::none());
        redraw(cx);
        assert_eq!(groups(cx, "Incident: timeline"), ["Incident: timeline, kept"], "a press on the picked take changes nothing");
    }

    #[gpui::test]
    fn send_waits_for_a_pick_then_sends_keep_for_the_pick_and_the_kept_parts_and_drop_for_the_rest(cx: &mut gpui::TestAppContext) {
        let (view, cx) = score_job(cx);
        press(cx, Role::Button, "Design review: header");
        let send = card_send(cx);
        cx.simulate_click(send.center(), gpui::Modifiers::none());
        redraw(cx);
        assert!(view.read_with(cx, |view, _| view.mock_part_posts().is_empty()), "Send waits until a take is picked");
        press(cx, Role::RadioButton, "Pick: Incident");
        let send = card_send(cx);
        cx.simulate_click(send.center(), gpui::Modifiers::none());
        redraw(cx);
        let posts = view.read_with(cx, |view, _| view.mock_part_posts().to_vec());
        assert_eq!(posts.len(), 1, "Send sends: {posts:?}");
        assert_eq!((posts[0].how, posts[0].take.as_deref()), (PartHow::Picked, None), "a score is picked with no take");
        let mark = |take: &str, part: &str, keep: bool| VoteMark { take: take.into(), part: part.into(), keep };
        assert_eq!(
            posts[0].marks,
            [
                mark("review", "header", true),
                mark("review", "cards", false),
                mark("review", "actions", false),
                mark("incident", "header", true),
                mark("incident", "timeline", true),
                mark("incident", "callout", true),
                mark("weekly", "header", false),
                mark("weekly", "metrics", false),
                mark("weekly", "table", false),
                mark("weekly", "actions", false),
            ]
        );
    }

    #[gpui::test]
    fn the_arrows_wrap_enter_and_p_pick_tab_walks_k_and_space_keep_and_a_key_typed_in_a_box_does_nothing(cx: &mut gpui::TestAppContext) {
        let (view, cx) = score_job(cx);
        view.update_in(cx, |view, window, cx| window.focus(&view.composer.input.read(cx).focus_handle(cx), cx));
        cx.simulate_keystrokes("p k space");
        redraw(cx);
        assert!(radios(cx).iter().all(|said| said.starts_with("Pick: ")) && names(cx, "").iter().all(|said| !said.ends_with(", kept")), "a key typed in a box is the box's");
        view.update_in(cx, |view, window, cx| window.focus(&view.dock_focus, cx));
        cx.simulate_keystrokes("left");
        redraw(cx);
        cx.simulate_keystrokes("enter");
        redraw(cx);
        assert_eq!(radios(cx)[2], "Your pick: Weekly status", "← from the first take wraps to the last, and Enter picks it");
        cx.simulate_keystrokes("right p");
        redraw(cx);
        assert_eq!(radios(cx)[..2], ["Your pick: Design review", "Pick: Incident"], "→ from the last wraps to the first, and P moves the pick to it");
        // K with no part under Tab keeps the first part of the take in front, and Tab is on it then.
        cx.simulate_keystrokes("right k tab space");
        redraw(cx);
        assert_eq!(names(cx, "Incident:"), ["Incident: header, kept", "Incident: timeline, kept", "Incident: callout"]);
        cx.simulate_keystrokes("space");
        redraw(cx);
        assert_eq!(names(cx, "Incident:")[1], "Incident: timeline", "Space again lets it go");
        assert!(view.read_with(cx, |view, _| view.mock_part_posts().is_empty()), "the keys pick and keep and send nothing");
        cx.simulate_keystrokes("cmd-enter");
        redraw(cx);
        assert!(view.read_with(cx, |view, _| view.mock_part_posts().len() == 1), "⌘↵ sends");
    }

    #[gpui::test]
    fn sent_the_takes_stand_back_under_his_pick_and_kept_parts_read_off_the_vote_with_no_send(cx: &mut gpui::TestAppContext) {
        let (view, cx) = score_job(cx);
        view.update(cx, |view, cx| {
            view.mock_parts_tuned(SCORE_ID, |artifact| {
                let part = &mut artifact.parts[0];
                part.state = ipc::PartState::Picked;
                part.answer = Some(ipc::PartAnswer::default());
                artifact.state = ipc::ArtifactState::Approved;
                artifact.item = None;
                let mark = |take: &str, part: &str, keep: bool| VoteMark { take: take.into(), part: part.into(), keep };
                let marks = vec![mark("review", "header", false), mark("review", "cards", true), mark("review", "actions", false), mark("incident", "header", true), mark("incident", "timeline", true), mark("incident", "callout", true)];
                artifact.votes.push(VoteCast { revision: 1, vote: "samples".into(), form: VoteForm::Score, result: VoteResult::Score { marks, notes: BTreeMap::new() }, at: ipc::Instant::carried("2026-12-03T09:20:00Z") });
            }, cx)
        });
        view.update_in(cx, |view, window, cx| assert!(view.open_named(SCORE_ID, window, cx)));
        redraw(cx);
        let group = |cx: &mut gpui::VisualTestContext, prefix: &str| all(cx, Role::Group, prefix).into_iter().map(|(said, _)| said).collect::<Vec<_>>();
        assert_eq!(group(cx, "Design review: cards"), ["Design review: cards, kept", "Design review: cards, kept"], "the parts he kept stand on the takes");
        assert_eq!(group(cx, "Design review: actions"), ["Design review: actions"], "a dropped part has no mark");
        let statuses: Vec<String> = all(cx, Role::Status, "").into_iter().map(|(said, _)| said).collect();
        assert!(statuses.iter().any(|said| said == "Your pick: Incident"), "the take whose every part was kept reads as his pick: {statuses:?}");
        assert!(names(cx, "Design review:").is_empty(), "sent, no part takes a press");
        // The composer's own Send stands outside the artifact; none stands inside it.
        let sends = cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().filter(|one| one.role == Role::Button && one.name == "Send" && one.path.iter().any(|outer| outer.contains("Sample documents"))).count()
        });
        assert_eq!(sends, 0, "nor Send");
        assert!(radios(cx).is_empty(), "nor Pick");
        let statuses: Vec<String> = all(cx, Role::Status, "").into_iter().map(|(said, _)| said).collect();
        assert!(statuses.iter().any(|said| said.contains("Marked") || said.contains("marked")), "the artifact says it was marked: {statuses:?}");
    }}
