//! A score vote: his keep or drop on each named part of each take (his answers to the quiz of 3 Dec). A press on a part of a
//! take's picture steps its mark keep, drop, none; Keep all and Drop all set every named part of one take; Send goes once
//! anything is marked, after a line naming any take he left blank. Sent, the takes stand back under his marks, read off the
//! newest score Fleet kept for the vote.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{div, prelude::*, px, AnyElement, ClickEvent, Context, FontWeight, KeyDownEvent, Pixels, Point, Role, SharedString, Window};
use ipc::{ArtifactPart, PartContent, PartTake, SceneKind, VoteCast, VoteForm, VoteMark, VoteResult};

use super::super::rows::{glyph, tip, Size};
use super::super::JobView;
use super::{effective, part_key, pick_mark, presses_on_enter, sheet_order, sheet_shown, sheet_step, split_key, Ctx, ANSWER_PART};
use crate::labels::labelled;
use crate::look::token;

/// His marks on one score vote: by take id, then part name, keep (true) or drop.
pub(in crate::job_view) type Marks = BTreeMap<String, BTreeMap<String, bool>>;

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

fn takes_of(part: &ArtifactPart) -> &[PartTake] {
    match &part.content {
        PartContent::Takes { takes, .. } => takes,
        _ => &[],
    }
}

/// The vote's names a take's picture carries, in the order its page holds them: what Tab walks and Keep all marks.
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

/// `A`, `A and B`, `A, B and C`.
fn joined(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The line naming the takes he left with no mark, where any is.
pub(super) fn untouched_line(takes: &[PartTake], marks: &Marks) -> Option<String> {
    let blank: Vec<String> = takes.iter().filter(|take| marks.get(&take.id).is_none_or(BTreeMap::is_empty)).map(|take| pick_mark(&take.title).0.to_string()).collect();
    match blank.len() {
        0 => None,
        1 => Some(format!("{} has no marks yet", blank[0])),
        _ => Some(format!("{} have no marks yet", joined(&blank))),
    }
}

/// The marks as Fleet takes them: each take in the vote's order, each name in the vote's order. A part left blank is no vote.
pub(super) fn vote_marks(takes: &[PartTake], names: &[String], marks: &Marks) -> Vec<VoteMark> {
    let mut out = Vec::new();
    for take in takes {
        let Some(held) = marks.get(&take.id) else { continue };
        for name in names {
            if let Some(keep) = held.get(name) {
                out.push(VoteMark { take: take.id.clone(), part: name.clone(), keep: *keep });
            }
        }
    }
    out
}

/// The newest score Fleet kept for vote `part`, by take and name.
fn cast_marks(votes: &[VoteCast], part: &str) -> Option<Marks> {
    votes.iter().rev().filter(|cast| cast.vote == part).find_map(|cast| match &cast.result {
        VoteResult::Score { marks, .. } => {
            let mut out = Marks::new();
            for mark in marks {
                out.entry(mark.take.clone()).or_default().insert(mark.part.clone(), mark.keep);
            }
            Some(out)
        }
        _ => None,
    })
}

/// Whether anything of the vote is marked.
fn any_marked(marks: &Marks) -> bool {
    marks.values().any(|take| !take.is_empty())
}

impl JobView {
    /// His marks on score vote `key` of Job `job`: those he is making while it asks, else the newest score Fleet kept for it,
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
        Rc::new(crate::scene::Score { take: pick_mark(&take.title).0.to_string(), names: names_of(part).to_vec(), marks: marks.get(&take.id).cloned().unwrap_or_default(), focus, sent: !part.is_open_ask() })
    }

    /// Put `mark` on `name` of take `at`, none taking it away.
    fn put_mark(&mut self, key: &str, take: &str, name: &str, mark: Option<bool>) {
        let Some(state) = self.parts_state_mut() else { return };
        let held = state.scores.entry(key.to_string()).or_default().entry(take.to_string()).or_default();
        match mark {
            Some(keep) => held.insert(name.to_string(), keep),
            None => held.remove(name),
        };
    }

    fn score_changed(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some((artifact, _)) = split_key(key) {
            let artifact = artifact.to_string();
            self.parts_changed(&artifact, cx);
        }
    }

    /// A press on `name` of take `at`: no mark becomes keep, keep becomes drop, drop becomes no mark.
    pub(in crate::job_view) fn cycle_mark(&mut self, key: &str, at: usize, name: &str, cx: &mut Context<Self>) {
        let Some(part) = self.score_part(key) else { return };
        let Some(take) = takes_of(&part).get(at).map(|take| take.id.clone()) else { return };
        let now = self.pages.get(self.shown.as_deref().unwrap_or_default()).and_then(|page| page.cards.parts.scores.get(key)).and_then(|marks| marks.get(&take)).and_then(|held| held.get(name)).copied();
        let next = match now {
            None => Some(true),
            Some(true) => Some(false),
            Some(false) => None,
        };
        self.put_mark(key, &take, name, next);
        self.score_changed(key, cx);
    }

    /// Keep all (`keep`) or Drop all on take `at`: every name its picture carries, over the marks made already. Keep all also
    /// drops each part of the other takes he has not marked, so one press picks a take; a part he marked stays as he marked it.
    pub(in crate::job_view) fn mark_take(&mut self, key: &str, at: usize, keep: bool, cx: &mut Context<Self>) {
        let Some(part) = self.score_part(key) else { return };
        let takes = takes_of(&part);
        let Some(take) = takes.get(at).cloned() else { return };
        for name in take_names(&take, names_of(&part)) {
            self.put_mark(key, &take.id, &name, Some(keep));
        }
        if keep {
            let held = self.pages.get(self.shown.as_deref().unwrap_or_default()).and_then(|page| page.cards.parts.scores.get(key)).cloned().unwrap_or_default();
            for other in takes.iter().enumerate().filter(|(one, _)| *one != at).map(|(_, other)| other) {
                for name in take_names(other, names_of(&part)) {
                    if !held.get(&other.id).is_some_and(|marked| marked.contains_key(&name)) {
                        self.put_mark(key, &other.id, &name, Some(false));
                    }
                }
            }
        }
        self.score_changed(key, cx);
    }

    /// K and D: the name Tab is on is kept or dropped; with none, the first of the take in front, which Tab is then on.
    fn mark_focused(&mut self, key: &str, keep: bool, sheet: bool, cx: &mut Context<Self>) {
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
        self.put_mark(key, &take.id, &name, Some(keep));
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

    /// The keys of a score vote, while the keys are in its takes and not in a box: ← and → the take in front, Tab its parts, K
    /// keeps and D drops, ⌘↵ sends. True where the key was the vote's.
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
            "k" => self.mark_focused(key, true, sheet, cx),
            "d" => self.mark_focused(key, false, sheet, cx),
            _ => return false,
        }
        true
    }

    /// A press on take `at`'s picture, drawn under `held`: the named part under it steps its mark, and the take comes in front.
    pub(in crate::job_view) fn press_score(&mut self, held: &str, key: &str, at: usize, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(part) = self.score_part(key) else { return };
        let large = self.shown.as_ref().and_then(|job| self.pages.get(job)).is_some_and(|page| page.cards.parts.large.contains_key(key));
        if let Some(state) = self.parts_state_mut() {
            state.score_at.insert(key.to_string(), (at, None));
        }
        match crate::scene::named_at(held, position, names_of(&part)) {
            Some(name) => self.cycle_mark(key, at, &name, cx),
            None if !large => self.score_changed(key, cx),
            None => {}
        }
    }

    /// Send: his marks go to the Job. Where a take has none, the line naming it comes up first, and the Send after its Dismiss
    /// sends. False where nothing went.
    pub(in crate::job_view) fn send_score(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(job) = self.shown.clone() else { return false };
        let Some(artifact) = split_key(key).map(|(artifact, _)| artifact.to_string()) else { return false };
        let Some(part) = self.score_part(key) else { return false };
        let Some(page) = self.pages.get(&job) else { return false };
        let marks = page.cards.parts.scores.get(key).cloned().unwrap_or_default();
        let sent = vote_marks(takes_of(&part), names_of(&part), &marks);
        if sent.is_empty() {
            return false;
        }
        let waved = page.cards.parts.score_line.get(key) == Some(&false);
        if untouched_line(takes_of(&part), &marks).is_some() && !waved {
            if let Some(state) = self.parts_state_mut() {
                state.score_line.insert(key.to_string(), true);
            }
            self.score_changed(key, cx);
            return false;
        }
        if let Some(state) = self.parts_state_mut() {
            state.score_line.remove(key);
            state.score_at.remove(key);
        }
        self.answer_part_marked(&artifact, &part, sent, window, cx);
        true
    }

    /// Dismiss on the line: it goes, and the next Send sends.
    pub(in crate::job_view) fn score_line_away(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some(state) = self.parts_state_mut() {
            state.score_line.insert(key.to_string(), false);
        }
        self.score_changed(key, cx);
    }

    // ---- drawn ----------------------------------------------------------------------------------------------------

    /// Keep all and Drop all at a take's head, while the vote asks.
    pub(super) fn score_tools(&self, c: &Ctx, key: &str, at: usize, title: &str, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let job = c.job.to_string();
        let one = |keep: bool| {
            let (word, icon, hue, said) = if keep { ("Keep all", "check", token::RUN_PASSED, "Keep every part of this take and drop the parts of the others you have not marked") } else { ("Drop all", "x", token::RUN_FAILED, "Drop every part of this take") };
            let (key, job) = (key.to_string(), job.clone());
            labelled(
                div()
                    .id(SharedString::from(format!("score-{}:{key}:{at}", if keep { "keep" } else { "drop" })))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .h(look.length(token::H_CONTROL_SM))
                    .px(look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_MD))
                    .text_size(look.length(token::TEXT_2XS))
                    .line_height(look.length(token::LEADING_2XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::FG_MUTED))
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT)))
                    .tab_index(0)
                    .focus_visible(|style| style.border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::ACCENT)))
                    .tooltip(tip(said))
                    .child(glyph(look, icon, Size::Small, look.color(hue)))
                    .child(word)
                    .on_key_down(|event: &KeyDownEvent, _, cx| presses_on_enter(event, cx))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.as_job(&job, |this| {
                            this.mark_take(&key, at, keep, cx);
                            this.focus_card_of(&key, window, cx);
                        });
                    })),
                Role::Button,
                format!("{word}: {}", pick_mark(title).0),
            )
            .into_any_element()
        };
        div().flex_none().flex().items_center().gap(look.length(token::SPACE_1)).child(one(true)).child(one(false)).into_any_element()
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

    /// The line naming the takes he left blank, with its Dismiss, where Send brought it up.
    pub(super) fn score_untouched(&self, c: &Ctx, key: &str, part: &ArtifactPart, marks: &Marks, cx: &Context<Self>) -> Option<AnyElement> {
        if c.state().score_line.get(key) != Some(&true) {
            return None;
        }
        let line = untouched_line(takes_of(part), marks)?;
        let look = c.look;
        let (away, job) = (key.to_string(), c.job.to_string());
        let dismiss = labelled(
            super::super::acts::button(look, SharedString::from(format!("score-line-dismiss:{key}")), "Dismiss", super::super::acts::Tone::Ghost, false, None, true)
                .px(look.length(token::SPACE_2))
                .tooltip(tip("Send with these takes left blank"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.as_job(&job, |this| this.score_line_away(&away, cx));
                })),
            Role::Button,
            "Dismiss",
        );
        Some(
            div()
                .id(SharedString::from(format!("score-line:{key}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_1))
                .rounded(look.length(token::RADIUS_MD))
                .bg(look.color(token::STATUS_AWAITING_REVIEW).opacity(0.12))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::STATUS_AWAITING_REVIEW).opacity(0.4))
                .child(glyph(look, "circle-dot", Size::Small, look.color(token::STATUS_AWAITING_REVIEW)))
                .child(labelled(
                    div().id(SharedString::from(format!("score-line-words:{key}"))).flex_1().min_w_0().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(line.clone())),
                    Role::Status,
                    line,
                ))
                .child(dismiss)
                .into_any_element(),
        )
    }

    /// Send, which waits until anything is marked.
    fn score_send(&self, c: &Ctx, key: &str, ready: bool, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let (send, job) = (key.to_string(), c.job.to_string());
        labelled(
            super::super::acts::button(look, SharedString::from(format!("send-score:{key}")), "Send", super::super::acts::Tone::Primary, false, None, ready).when(ready, |button| {
                button.tooltip(tip("Send your marks to the Job, \u{2318}\u{21b5}")).on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.as_job(&job, |this| this.send_score(&send, window, cx));
                }))
            }),
            Role::Button,
            "Send",
        )
        .into_any_element()
    }

    /// The vote's foot: the line naming blank takes where Send brought it up, then the Judge, Dismiss and Send. In the Needs you
    /// card it is pinned under the takes; in a card of the thread it ends the part, with Send alone.
    pub(super) fn score_foot(&self, c: &Ctx, key: &str, part: &ArtifactPart, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let marks = self.score_marks_in(&c.job, key, part);
        let send = self.score_send(c, key, any_marked(&marks), cx);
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
        let row = super::super::acts::gated(row, self.off_shown_to(ANSWER_PART, cx));
        div().flex().flex_col().gap(look.length(token::SPACE_2)).children(self.score_untouched(c, key, part, &marks, cx)).child(row).into_any_element()
    }

    /// The bar's answer in the review sheet for a score vote: Send, once anything is marked.
    pub(in crate::job_view) fn score_ready(&self, job: &str, key: &str) -> bool {
        self.pages.get(job).and_then(|page| page.cards.parts.scores.get(key)).is_some_and(any_marked)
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

    /// What an ask wants of him, as its row and its tooltip say it: a score vote is marked, not picked.
    pub(in crate::job_view) fn ask_wants(&self, item: &super::super::review::Item, ask: super::super::review::Ask) -> &'static str {
        let scored = ask == super::super::review::Ask::Takes
            && super::super::reader_sheet::artifact_in(item).and_then(|artifact| self.artifact_of(&item.job, artifact)).is_some_and(|held| held.parts.iter().any(is_scored));
        if scored {
            "Keep or drop parts"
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

    #[gpui::test]
    fn a_press_on_a_part_steps_keep_drop_and_none_on_every_element_of_its_name(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = score_job(cx);
        assert!(drawn(cx, Role::Article, CARD), "the vote stands on the Needs you card");
        assert_eq!(names(cx, "Design review: cards"), ["Design review: cards", "Design review: cards"], "both cards of the take are a part he can press");
        assert!(names(cx, "Incident: cards").is_empty(), "a name a take does not carry is nothing to press there");
        for said in ["Design review: cards, kept", "Design review: cards, dropped", "Design review: cards"] {
            let (_, at) = all(cx, Role::Button, "Design review: cards")[1].clone();
            cx.simulate_click(at.center(), gpui::Modifiers::none());
            redraw(cx);
            assert_eq!(names(cx, "Design review: cards"), [said, said], "a press on one cards marks every cards of the take");
        }
        assert_eq!(names(cx, "Design review: header"), ["Design review: header"], "the other parts keep no mark");
    }

    #[gpui::test]
    fn keep_all_marks_every_part_of_the_take_and_one_press_after_changes_only_that_part(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = score_job(cx);
        press(cx, Role::Button, "Keep all: Design review");
        assert_eq!(names(cx, "Design review:"), ["Design review: header, kept", "Design review: cards, kept", "Design review: cards, kept", "Design review: actions, kept"]);
        assert_eq!(names(cx, "Incident:"), ["Incident: header, dropped", "Incident: timeline, dropped", "Incident: callout, dropped"], "the other takes' blank parts are dropped");
        press(cx, Role::Button, "Design review: actions, kept");
        assert_eq!(names(cx, "Design review:"), ["Design review: header, kept", "Design review: cards, kept", "Design review: cards, kept", "Design review: actions, dropped"]);
        press(cx, Role::Button, "Drop all: Design review");
        assert_eq!(names(cx, "Design review:"), ["Design review: header, dropped", "Design review: cards, dropped", "Design review: cards, dropped", "Design review: actions, dropped"], "Drop all overwrites the marks made");
    }

    #[gpui::test]
    fn keep_all_on_one_take_drops_the_blank_parts_of_the_others_and_leaves_a_part_he_kept_by_hand(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = score_job(cx);
        press(cx, Role::Button, "Incident: timeline");
        assert_eq!(names(cx, "Incident:"), ["Incident: header", "Incident: timeline, kept", "Incident: callout"]);
        press(cx, Role::Button, "Keep all: Design review");
        assert_eq!(names(cx, "Design review:"), ["Design review: header, kept", "Design review: cards, kept", "Design review: cards, kept", "Design review: actions, kept"]);
        assert_eq!(names(cx, "Incident:"), ["Incident: header, dropped", "Incident: timeline, kept", "Incident: callout, dropped"], "his own mark stays, the blanks drop");
        assert!(names(cx, "Weekly status:").iter().all(|said| said.ends_with(", dropped")), "the third take's blanks drop too: {:?}", names(cx, "Weekly status:"));
        press(cx, Role::Button, "Incident: header, dropped");
        assert_eq!(names(cx, "Incident:")[0], "Incident: header", "his part-by-part marks still work after it");
    }

    #[gpui::test]
    fn the_arrows_wrap_from_the_first_take_to_the_last_and_back_from_wherever_the_keys_stand_on_the_card(cx: &mut gpui::TestAppContext) {
        for pressed in ["Design review: header", "Keep all: Design review", "Drop all: Design review"] {
            let (view, cx) = score_job(cx);
            press(cx, Role::Button, pressed);
            cx.simulate_keystrokes("left");
            redraw(cx);
            cx.simulate_keystrokes("tab k");
            redraw(cx);
            assert_eq!(names(cx, "Weekly status:")[0], "Weekly status: header, kept", "← from the first take wraps to the last, with the keys on {pressed}");
            cx.simulate_keystrokes("right");
            redraw(cx);
            cx.simulate_keystrokes("tab k");
            redraw(cx);
            assert_eq!(names(cx, "Design review:")[0].ends_with(", kept"), true, "→ from the last wraps to the first, with the keys on {pressed}");
            drop(view);
        }
    }

    #[gpui::test]
    fn send_names_the_takes_left_blank_and_after_dismiss_sends_the_marks(cx: &mut gpui::TestAppContext) {
        let (view, cx) = score_job(cx);
        let card = all(cx, Role::Article, CARD)[0].1;
        let send = all(cx, Role::Button, "Send").into_iter().find(|(said, at)| said == "Send" && card.contains(&at.center())).expect("Send on the card").1;
        cx.simulate_click(send.center(), gpui::Modifiers::none());
        redraw(cx);
        assert!(view.read_with(cx, |view, _| view.mock_part_posts().is_empty()), "Send waits until anything is marked");
        press(cx, Role::Button, "Design review: header");
        cx.simulate_click(send.center(), gpui::Modifiers::none());
        redraw(cx);
        assert!(drawn(cx, Role::Status, "Incident and Weekly status have no marks yet"), "the line names the takes left blank");
        assert!(view.read_with(cx, |view, _| view.mock_part_posts().is_empty()), "and nothing went");
        let away = all(cx, Role::Button, "Dismiss").into_iter().filter(|(said, at)| said == "Dismiss" && card.contains(&at.center())).min_by(|a, b| a.1.top().cmp(&b.1.top())).expect("the line's Dismiss").1;
        cx.simulate_click(away.center(), gpui::Modifiers::none());
        redraw(cx);
        assert!(!drawn(cx, Role::Status, "Incident and Weekly status have no marks yet"), "Dismiss puts the line away");
        let send = all(cx, Role::Button, "Send").into_iter().find(|(said, at)| said == "Send" && card.contains(&at.center())).expect("Send on the card").1;
        cx.simulate_click(send.center(), gpui::Modifiers::none());
        redraw(cx);
        let posts = view.read_with(cx, |view, _| view.mock_part_posts().to_vec());
        assert_eq!(posts.len(), 1, "the next Send sends: {posts:?}");
        assert_eq!((posts[0].how, posts[0].take.as_deref()), (PartHow::Picked, None), "a score is picked with no take");
        assert_eq!(posts[0].marks, [VoteMark { take: "review".into(), part: "header".into(), keep: true }]);
    }

    #[gpui::test]
    fn k_d_tab_and_the_arrows_mark_from_the_keys_and_a_k_typed_in_a_box_marks_nothing(cx: &mut gpui::TestAppContext) {
        let (view, cx) = score_job(cx);
        view.update_in(cx, |view, window, cx| window.focus(&view.composer.input.read(cx).focus_handle(cx), cx));
        cx.simulate_keystrokes("k d");
        redraw(cx);
        assert!(names(cx, "").iter().all(|said| !said.ends_with(", kept") && !said.ends_with(", dropped")), "a key typed in a box is the box's");
        view.update_in(cx, |view, window, cx| window.focus(&view.dock_focus, cx));
        // K with no part under Tab keeps the first part of the take in front, and Tab is on it then.
        cx.simulate_keystrokes("k tab d");
        redraw(cx);
        assert_eq!(names(cx, "Design review:"), ["Design review: header, kept", "Design review: cards, dropped", "Design review: cards, dropped", "Design review: actions"]);
        cx.simulate_keystrokes("right tab tab k");
        redraw(cx);
        assert_eq!(names(cx, "Incident:"), ["Incident: header", "Incident: timeline, kept", "Incident: callout"], "→ brings the next take in front, and Tab walks its parts");
        cx.simulate_keystrokes("left left d");
        redraw(cx);
        assert_eq!(names(cx, "Weekly status:")[0], "Weekly status: header, dropped", "← wraps to the last take");
        assert!(view.read_with(cx, |view, _| view.mock_part_posts().is_empty()), "the keys mark and send nothing");
        cx.simulate_keystrokes("cmd-enter");
        redraw(cx);
        assert!(view.read_with(cx, |view, _| view.mock_part_posts().len() == 1), "⌘↵ sends, every take being marked");
    }

    #[gpui::test]
    fn sent_the_takes_stand_back_under_his_marks_read_off_the_vote_with_no_send(cx: &mut gpui::TestAppContext) {
        let (view, cx) = score_job(cx);
        view.update(cx, |view, cx| {
            view.mock_parts_tuned(SCORE_ID, |artifact| {
                let part = &mut artifact.parts[0];
                part.state = ipc::PartState::Picked;
                part.answer = Some(ipc::PartAnswer::default());
                artifact.state = ipc::ArtifactState::Approved;
                artifact.item = None;
                let marks = vec![VoteMark { take: "review".into(), part: "cards".into(), keep: true }, VoteMark { take: "review".into(), part: "actions".into(), keep: false }];
                artifact.votes.push(VoteCast { revision: 1, vote: "samples".into(), form: VoteForm::Score, result: VoteResult::Score { marks, notes: BTreeMap::new() }, at: ipc::Instant::carried("2026-12-03T09:20:00Z") });
            }, cx)
        });
        view.update_in(cx, |view, window, cx| assert!(view.open_named(SCORE_ID, window, cx)));
        redraw(cx);
        let group = |cx: &mut gpui::VisualTestContext, prefix: &str| all(cx, Role::Group, prefix).into_iter().map(|(said, _)| said).collect::<Vec<_>>();
        assert_eq!(group(cx, "Design review: cards"), ["Design review: cards, kept", "Design review: cards, kept"], "his marks stand on the takes");
        assert_eq!(group(cx, "Design review: actions"), ["Design review: actions, dropped"]);
        assert!(names(cx, "Design review:").is_empty(), "sent, no part takes a press");
        // The composer's own Send stands outside the artifact; none stands inside it.
        let sends = cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().filter(|one| one.role == Role::Button && one.name == "Send" && one.path.iter().any(|outer| outer.contains("Sample documents"))).count()
        });
        assert_eq!(sends, 0, "nor Send");
        assert!(!drawn(cx, Role::Button, "Keep all: Design review") && !drawn(cx, Role::Button, "Drop all: Design review"), "nor Keep all or Drop all");
        let statuses: Vec<String> = all(cx, Role::Status, "").into_iter().map(|(said, _)| said).collect();
        assert!(statuses.iter().any(|said| said.contains("Marked") || said.contains("marked")), "the artifact says it was marked: {statuses:?}");
    }
}
