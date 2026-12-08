//! The card of an artifact that holds parts, in the Band look the owner approved on 14 Nov 2026 (take A, "each ask
//! answered on its own"): the band over a stack of parts in the order the Job added them, each with its caption and
//! a tag, and a footer that holds Dismiss.
//!
//! **Each part that asks is answered alone.** Words, a drawing and a page get Approve and Ask for changes. Takes are
//! a vote: a pick, with 1 to 6 choosing a take and Send pick sending it, and never an Approve, which Fleet refuses on
//! them. A buttons part acts when a button is pressed and asks nothing. The band reads Asking until every ask is in,
//! then the state the artifact settled in. A press shows its answer at once and a refusal takes it back, with Fleet's
//! sentence on that part's row (`answer_part`, `press_page_action`).

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use gpui::{canvas, div, prelude::*, px, AnyElement, ClickEvent, Context, Entity, FontWeight, Focusable, KeyDownEvent, MouseButton, Role, SharedString, Window};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::text::TextView;
use ipc::{AnswerPart, ArtifactPart, ArtifactState, DismissWaiting, JobArtifact, PartAction, PartAnswer, PartContent, PartHow, PartKind, PartState, PartTake, PressDid, PressPageAction, SessionId, VoteForm};

use super::acts::{refusal, Answer, Mode};
use super::artifacts_tab::{Picture, PictureKey};
use super::band_card::{band, band_for_id, foot_box, frame, ghost, most, revision_said, shapes, well, Act, Do, Foot, Head, Stand};
use super::reader_sheet::artifact_in;
use super::review::{Ask, Item};
use super::rows::{glyph, tip, Size};
use super::sketch_card::{act, mixed, Kind};
use super::{Extra, JobView, Page};
use crate::labels::labelled;
use crate::look::{token, Look};

mod score;
pub(super) use score::{is_score, is_scored};

/// The route `answer_part` is posted to.
pub(super) const ANSWER_PART: &str = "/sessions/artifacts/part/answer";
/// The route a buttons part's press goes to, as a page's does (`press_page_action`).
pub(super) const PRESS: &str = crate::web::kit::PRESS;
/// What joins an artifact's id to a part's id in the key a part is kept under.
const JOIN: char = '\u{1f}';
/// The most takes one row holds.
const ACROSS: usize = 3;
/// The least a take is drawn wide side by side with another in the reading column, in points. Narrower, they stand one a row.
const SIDE_BY_SIDE: f32 = 520.;
/// The same in the Needs you card, where the takes are compared side by side, two or three across, and never shown one at a time.
const SIDE_BY_SIDE_ASKED: f32 = 300.;
/// How long Copy reads Copied after a press.
const COPIED_FOR: std::time::Duration = std::time::Duration::from_millis(1500);
/// How tall a picture may stand in the reading column, against the pane it is read in. In the review panel it is `reader_sheet::TALL_SHARE`.
const TALL_SHARE: f32 = 0.6;
/// How tall a picture may stand in the Needs you card, against the window.
const ASKED_TALL_SHARE: f32 = 0.4;
/// How tall the take drawn large in the review sheet may stand, against the sheet.
const LARGE_SHARE: f32 = 0.55;

/// The order the sheet shows takes in: the Job's pick first, the rest in the order the Job gave them.
pub(super) fn sheet_order(takes: &[PartTake]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..takes.len()).collect();
    order.sort_by_key(|at| !pick_mark(&takes[*at].title).1);
    order
}

/// The take the sheet draws large: the one he last put large, else the one chosen, else the first in `order`.
pub(super) fn sheet_shown(order: &[usize], large: Option<usize>, chosen: Option<usize>) -> usize {
    large.or(chosen).filter(|at| order.contains(at)).or_else(|| order.first().copied()).unwrap_or(0)
}

/// The take ← (`by` -1) or → (`by` 1) puts large from `at`, walking `order` and wrapping at either end.
pub(super) fn sheet_step(order: &[usize], at: usize, by: isize) -> usize {
    let Some(place) = order.iter().position(|one| *one == at) else { return order.first().copied().unwrap_or(0) };
    let len = order.len() as isize;
    order[((place as isize + by).rem_euclid(len)) as usize]
}

/// How many takes one row holds in a body `room` points wide with `gap` between: as many as would each be `least` wide, and
/// never more than `ACROSS`. Four stand two and two.
fn across_in(room: f32, gap: f32, least: f32, takes: usize) -> usize {
    let fit = (((room + gap) / (least + gap)).floor() as usize).clamp(1, ACROSS);
    let across = fit.min(takes.max(1));
    if takes == 4 && across > 2 {
        2
    } else {
        across
    }
}

/// The key a part is kept under in a Job's page: its artifact and its own id.
pub(super) fn part_key(artifact: &str, part: &str) -> String {
    format!("{artifact}{JOIN}{part}")
}

/// `element`, whose presses are its own: they do not reach the card under it, so a press on a control never also opens the card.
fn held_press(element: AnyElement) -> AnyElement {
    div().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(element).into_any_element()
}

pub(super) fn split_key(key: &str) -> Option<(&str, &str)> {
    key.split_once(JOIN)
}

/// What the cards of one Job's artifacts of parts remember.
#[derive(Default)]
pub(super) struct PartsState {
    /// The take chosen in a takes part and not yet sent, by part, as its place in the part.
    chosen: HashMap<String, usize>,
    /// The take drawn large, by part.
    large: HashMap<String, usize>,
    /// What he answered, by part, read at once and until Fleet's own part says it: the `drawn` it was answered on, the
    /// state it moved to, and his words.
    sent: HashMap<String, (String, PartState, PartAnswer)>,
    /// What a button said when pressed, by part and action, until Fleet's press says it.
    went: HashMap<String, String>,
    /// The one-line note on a pick, by takes part.
    notes: HashMap<String, Entity<InputState>>,
    typing: HashMap<String, gpui::Subscription>,
    /// Fleet's reason for the last act on a part it refused, by part.
    said: HashMap<String, SharedString>,
    /// Words parts he opened past their cut with Read more, by part.
    whole: std::collections::HashSet<String>,
    /// The words part whose Copy reads Copied, and the wait that turns it back.
    copied: Option<String>,
    _copying: Option<gpui::Task<()>>,
    /// His pick and the parts he kept of the other takes of a score vote, by part: kept past Send, so a refusal finds them.
    scores: HashMap<String, score::Marks>,
    /// The take in front of a score vote and the part Tab is on, by part.
    score_at: HashMap<String, (usize, Option<String>)>,
}

impl PartsState {
    /// The take he put large in takes part `key`, if he did.
    pub(super) fn large_of(&self, key: &str) -> Option<usize> {
        self.large.get(key).copied()
    }

    /// The takes note that has the keys and words in it, by its part.
    pub(super) fn typed_note(&self, window: &Window, cx: &gpui::App) -> Option<String> {
        self.notes.iter().find(|(_, input)| {
            let input = input.read(cx);
            input.focus_handle(cx).contains_focused(window, cx) && !input.value().trim().is_empty()
        }).map(|(key, _)| key.clone())
    }

    /// Whether any take is drawn large, so Esc puts it back before it folds the Needs you card.
    pub(super) fn any_large(&self) -> bool {
        !self.large.is_empty()
    }
}

/// The part as he reads it: his answer on it where Fleet's list has not caught up, on the revision he answered.
fn effective(part: &ArtifactPart, key: &str, state: &PartsState) -> ArtifactPart {
    match state.sent.get(key) {
        Some((drawn, now, answer)) if part.state == PartState::Open && *drawn == part.drawn => ArtifactPart { state: *now, answer: Some(answer.clone()), ..part.clone() },
        _ => part.clone(),
    }
}

/// The part as the card reads it, for the review panel's list: which artifacts still ask.
pub(super) fn effective_part(part: &ArtifactPart, key: &str, page: &Page) -> ArtifactPart {
    effective(part, key, &page.cards.parts)
}

/// Where the artifact stands as its card reads it: Asking while any part still asks, then Fleet's state, or the one his
/// answers settle it in where Fleet's list is behind them.
pub(super) fn stand_of(parts: &[ArtifactPart], fleet: ArtifactState) -> Stand {
    // His Dismiss leaves the parts open and Fleet reads the artifact Dismissed over them (`group_state`): it asks no more
    // (24 Nov: a dismissed vote came back each time he opened the sheet).
    if fleet == ArtifactState::Dismissed {
        return Stand::of(fleet);
    }
    if parts.iter().any(ArtifactPart::is_open_ask) {
        return Stand::Asking;
    }
    if fleet != ArtifactState::Asking {
        return Stand::of(fleet);
    }
    let answered: Vec<&ArtifactPart> = parts.iter().filter(|part| part.asks && matches!(part.state, PartState::Approved | PartState::SentBack | PartState::Picked)).collect();
    match (answered.is_empty(), answered.iter().any(|part| part.state == PartState::SentBack)) {
        (true, _) => Stand::Reading,
        (false, true) => Stand::SentBack,
        (false, false) => Stand::Approved,
    }
}

/// A take's title and whether the Job marked it as its pick, as an item's form reads it too.
pub(super) use crate::to_review_form::pick_mark;

/// The take a key chooses: 1 is the first. None where the key is no digit or the part holds no such take.
pub(super) use crate::to_review_form::take_of_digit as take_of_key;

/// The kinds that still ask, in the words the footer's line uses: `the words and the takes`.
fn asked_of(parts: &[ArtifactPart]) -> Option<String> {
    let mut kinds: Vec<&'static str> = Vec::new();
    for part in parts.iter().filter(|part| part.is_open_ask()) {
        let (_, name) = kind_look(part.content.kind());
        if !kinds.contains(&name) {
            kinds.push(name);
        }
    }
    (!kinds.is_empty()).then(|| kinds.iter().map(|name| format!("the {}", name.to_lowercase())).collect::<Vec<_>>().join(" and "))
}

/// The line in the footer while asks remain: what still has to be answered. An artifact with one ask says nothing its head
/// does not (30 Nov: "Settles when the words are answered" was noise on a draft).
pub(super) fn settles_line(parts: &[ArtifactPart]) -> Option<String> {
    if parts.iter().filter(|part| part.asks).count() < 2 {
        return None;
    }
    let answered = parts.iter().any(|part| part.asks && matches!(part.state, PartState::Approved | PartState::SentBack | PartState::Picked));
    let asked = asked_of(parts)?;
    // `the drawing` and `the page` are one thing; `the words`, `the takes` and any pair are several.
    let verb = if asked.contains(" and ") || asked.ends_with('s') { "are" } else { "is" };
    Some(format!("Settles when {asked} {verb} answered{}", if answered { " too" } else { "" }))
}

/// The glyph and the name of a part's kind, which its caption draws.
/// The caption of a Words part in an artifact that holds a prototype.
const FROM_THE_JOB: &str = "From the Job";

pub(super) fn kind_look(kind: PartKind) -> (&'static str, &'static str) {
    match kind {
        PartKind::Words => ("file-text", "Words"),
        PartKind::Takes => ("scale", "Takes"),
        PartKind::Drawing => ("git-branch", "Drawing"),
        PartKind::Buttons => ("zap", "Buttons"),
        PartKind::Page => ("scroll-text", "Page"),
        PartKind::Prototype => ("app-window", "Prototype"),
        PartKind::Table => ("table", "Table"),
    }
}

/// How a part stands for its tag: informs, asks him, or acts when pressed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tag {
    Informs,
    Asks,
    /// It asked, and he has answered.
    Asked,
    Acts,
}

impl Tag {
    fn of(part: &ArtifactPart) -> Tag {
        match (part.content.kind(), part.asks, part.state) {
            (PartKind::Buttons, _, _) => Tag::Acts,
            (_, true, PartState::Open) => Tag::Asks,
            (_, true, _) => Tag::Asked,
            (_, false, _) => Tag::Informs,
        }
    }

    /// The word of a tag that is the same for every part. An answered part says how it stands instead (`stands`).
    fn word(self) -> &'static str {
        match self {
            Tag::Informs => "Informs",
            Tag::Asks => "Asks you",
            Tag::Acts => "Acts",
            Tag::Asked => "Answered",
        }
    }

    fn tip(self) -> &'static str {
        match self {
            Tag::Informs => "Shown to you, with no answer asked",
            Tag::Asks => "Waiting on your answer",
            Tag::Asked => "You answered it",
            Tag::Acts => "Each button acts when you press it",
        }
    }
}

/// How an answered part stands, in the glyph, hue, word and tooltip its one-line answer and its tag share.
fn stands(state: PartState) -> (&'static str, crate::look::Token, &'static str, &'static str) {
    match state {
        PartState::Approved => ("badge-check", token::STATUS_COMPLETED_SUCCESS, "Approved", "You approved it"),
        PartState::SentBack => ("reply", token::STATUS_REJECTED, "Sent back", "You sent it back with changes"),
        PartState::Picked => ("check", token::STATUS_COMPLETED_SUCCESS, "Picked", "You picked a take"),
        PartState::Withdrawn => ("ban", token::STATUS_KILLED, "Taken back", "The Job took it back"),
        PartState::Dismissed => ("x", token::STATUS_KILLED, "Dismissed", "You passed on it"),
        PartState::Open => ("circle-dot", token::STATUS_AWAITING_REVIEW, "Asking", "Waiting on your answer"),
    }
}

/// How an answered part stands: a score vote's answer reads as his marks, not a pick.
fn stands_of(part: &ArtifactPart) -> (&'static str, crate::look::Token, &'static str, &'static str) {
    if part.state == PartState::Picked && is_scored(part) {
        return ("check", token::STATUS_COMPLETED_SUCCESS, "Marked", "You picked a take and the parts to keep");
    }
    stands(part.state)
}

/// The take a part's answer picked, by the words its tile carries.
pub(super) fn picked_take(part: &ArtifactPart) -> Option<String> {
    match (&part.content, part.answer.as_ref().and_then(|answer| answer.take.as_deref())) {
        (PartContent::Takes { takes, .. }, Some(id)) => takes.iter().find(|one| one.id == id).map(|one| pick_mark(&one.title).0.to_string()),
        _ => None,
    }
}

/// What a part's tag says and its hue: where it has been answered, how, in the one-line answer's words and colour.
fn tag_of(part: &ArtifactPart) -> (String, Option<crate::look::Token>) {
    let tag = Tag::of(part);
    if tag != Tag::Asked {
        return (tag.word().to_string(), None);
    }
    let (_, ink, word, _) = stands_of(part);
    let word = match (part.state, picked_take(part)) {
        (PartState::Picked, Some(take)) => format!("{word} {take}"),
        _ => word.to_string(),
    };
    (word, Some(ink))
}

/// What the card needs while it draws one part.
struct Ctx<'a> {
    ix: usize,
    id: &'a str,
    job: SharedString,
    page: &'a Page,
    look: &'a Look,
    /// Drawn in the artifact's own tab, where a drawing is large and nothing folds.
    tab: bool,
    /// Drawn in the review panel's detail: prose keeps its measure, pictures take the sheet's width, and no frame is round it.
    sheet: bool,
    /// The part the keys A and C answer, and the takes part 1 to 6 and Cmd-Enter answer: the first of each still asking.
    words: Option<String>,
    takes: Option<String>,
    /// Two or more votes still ask: each keeps its note box, and one Send picks in the foot sends them all.
    several: bool,
    /// The artifact holds a prototype: its words are captioned as the Job's own, apart from the build he approves.
    prototype: bool,
    /// The artifact holds one part, so its head already says what it is and that it asks: the part draws no kind or tag.
    lone: bool,
    /// Drawn in the Needs you card under this question: a take is one line, and a question the head says is not said again.
    asked: Option<&'a str>,
}

impl PartsState {
    /// The words box of a takes part, where it has been made.
    #[cfg(test)]
    pub(super) fn notes(&self, key: &str) -> Option<Entity<InputState>> {
        self.notes.get(key).cloned()
    }

    /// What he answered a part, as it was sent and not yet read back from Fleet.
    #[cfg(test)]
    pub(super) fn answer_sent(&self, key: &str) -> Option<&PartAnswer> {
        self.sent.get(key).map(|(_, _, answer)| answer)
    }
}

impl Ctx<'_> {
    fn state(&self) -> &PartsState {
        &self.page.cards.parts
    }
}

fn is_takes(part: &ArtifactPart) -> bool {
    matches!(part.content, PartContent::Takes { .. })
}

/// A part Approve and Ask for changes answer: words, a drawing or a page that asks.
fn is_words_like(part: &ArtifactPart) -> bool {
    part.is_open_ask() && !matches!(part.content, PartContent::Takes { .. } | PartContent::Buttons { .. })
}

/// A part a pick answers: a takes part of the `pick` form that asks.
/// A round icon button for the edge of a picture: the take before or after. Its tooltip names where it goes.
fn edge_button(look: &Look, id: String, icon: &'static str, said: String) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::H_CONTROL))
        .rounded_full()
        .bg(look.color(token::BG_RAISED))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE))
        .cursor_pointer()
        .hover(|style| style.bg(look.color(token::BG_HOVER)).border_color(look.color(token::BORDER_STRONG)))
        .tooltip(tip(SharedString::from(said)))
        .child(glyph(look, icon, Size::Small, look.color(token::FG_DEFAULT)))
}

/// `button` stood at the left edge of a picture, or its right, with its middle on the picture's middle.
fn edge(look: &Look, before: bool, button: AnyElement) -> gpui::Div {
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .when(before, |side| side.left(look.length(token::SPACE_2)))
        .when(!before, |side| side.right(look.length(token::SPACE_2)))
        .flex()
        .items_center()
        .child(button)
}

fn is_pick(part: &ArtifactPart) -> bool {
    part.is_open_ask() && matches!(part.content, PartContent::Takes { form: VoteForm::Pick, .. })
}

/// Whether two or more votes of an artifact still ask, so their picks are sent together.
/// Whether a prototype part draws its scene where it stands: in the review sheet, or in the thread's first card while the sheet
/// is shut; never in an artifact's tab, where the Prototype tab beside it already draws it.
fn scene_shown(sheet: bool, tab: bool, review_open: bool) -> bool {
    sheet || (!tab && !review_open)
}

fn several_picks(parts: &[ArtifactPart]) -> bool {
    parts.iter().filter(|part| is_pick(part)).count() > 1
}

/// A key that stops where a button takes Enter and Space as a press, so the card's own Enter does not open its page too.
fn presses_on_enter(event: &KeyDownEvent, cx: &mut gpui::App) {
    if !event.keystroke.modifiers.modified() && matches!(event.keystroke.key.as_str(), "enter" | "space") {
        cx.stop_propagation();
    }
}

impl JobView {
    /// The artifacts of the Job that hold parts and are not folded away, the oldest first.
    pub(super) fn parts_artifacts(&self, job: &str) -> Vec<&JobArtifact> {
        let mut held: Vec<&JobArtifact> = self.artifacts_of(job).into_iter().filter(|one| !one.parts.is_empty() && one.archived.is_none()).collect();
        held.sort_by(|a, b| a.parts[0].added.as_str().cmp(b.parts[0].added.as_str()));
        held
    }

    /// Whether a sketch, draft or page the thread holds a card for is an artifact of parts or one of its parts, which its card draws.
    pub(super) fn is_part(&self, job: &str, id: &str) -> bool {
        self.parts_artifacts(job).iter().any(|one| one.id == id || one.parts.iter().any(|part| part.id == id))
    }

    /// A part by its key, as he reads it, with the id of the artifact it belongs to.
    pub(super) fn part_of_key(&self, key: &str) -> Option<(String, ArtifactPart)> {
        self.part_of_key_in(self.shown.as_ref()?, key)
    }

    /// The same, of Job `job`'s artifact: the review sheet from the Jobs list holds other Jobs' asks.
    fn part_of_key_in(&self, job: &str, key: &str) -> Option<(String, ArtifactPart)> {
        let (artifact, part) = split_key(key)?;
        let page = self.pages.get(job)?;
        let held = self.artifact_of(job, artifact)?.parts.iter().find(|held| held.id == part)?;
        Some((artifact.to_string(), effective(held, key, &page.cards.parts)))
    }

    /// The takes of a takes part, whether a pick is still asked for, and the take he has chosen or picked, by its place.
    pub(super) fn takes_of_key(&self, key: &str) -> Option<(Vec<PartTake>, bool, Option<usize>)> {
        self.takes_of_key_in(self.shown.as_ref()?, key)
    }

    /// The same, of Job `job`'s artifact.
    pub(super) fn takes_of_key_in(&self, job: &str, key: &str) -> Option<(Vec<PartTake>, bool, Option<usize>)> {
        let (_, part) = self.part_of_key_in(job, key)?;
        let PartContent::Takes { takes, form, .. } = &part.content else { return None };
        let open = part.is_open_ask() && *form == VoteForm::Pick;
        let picked = part.answer.as_ref().and_then(|answer| answer.take.as_deref()).and_then(|id| takes.iter().position(|one| one.id == id));
        let chosen = if open { self.pages.get(job)?.cards.parts.chosen.get(key).copied().filter(|at| *at < takes.len()) } else { picked };
        Some((takes.clone(), open, chosen))
    }

    /// What stands under a picture of a part he is asked about: Send pick, with its note, under a vote that asks, and Approve and
    /// Ask for changes under a drawing that asks. `None` where the part asks nothing.
    pub(super) fn part_acts(&self, key: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let (artifact, part) = self.part_of_key(key)?;
        let job = self.shown.clone()?;
        let page = self.pages.get(&job)?;
        let held = self.artifact_of(&job, &artifact)?;
        let parts: Vec<ArtifactPart> = held.parts.iter().map(|part| effective(part, &part_key(&artifact, &part.id), &page.cards.parts)).collect();
        let c = Ctx {
            ix: super::acts::SHEET,
            id: &artifact,
            job,
            page,
            look,
            tab: true,
            sheet: false,
            words: parts.iter().find(|part| is_words_like(part)).map(|part| part.id.clone()),
            takes: parts.iter().find(|part| is_pick(part)).map(|part| part.id.clone()),
            several: false,
            prototype: parts.iter().any(|part| matches!(part.content, PartContent::Prototype(_))),
            lone: parts.len() == 1,
            asked: None,
        };
        if is_pick(&part) {
            let ready = self.takes_of_key(key).is_some_and(|(_, _, chosen)| chosen.is_some());
            return Some(self.pick_row(&c, key, ready, c.takes.as_deref() == Some(part.id.as_str()), cx));
        }
        (is_words_like(&part) && matches!(part.content, PartContent::Drawing { .. })).then(|| self.approve_row(&c, key, &part, cx))
    }

    /// The list place of the card of an artifact's newest revision: under the item it was kept after, or among the extras.
    pub(super) fn parts_ix(&self, artifact: &str) -> Option<usize> {
        let job = self.shown.as_ref()?;
        let page = self.pages.get(job)?;
        let newest = self.artifact_of(job, artifact)?.revisions.last()?.number;
        if let Some(held) = page.anchors.iter().find(|one| one.artifact == artifact && one.revision == newest) {
            return Some(held.item);
        }
        page.extras.iter().position(|extra| matches!(extra, Extra::Parts(id, number) if id == artifact && *number == newest)).map(|at| page.items + at)
    }

    /// An artifact that still asks, and the sheet holds, is answered only there: in its own tab it is read only.
    pub(super) fn reads_only(&self, artifact: &str, cx: &gpui::App) -> bool {
        let Some(job) = self.shown.clone() else { return false };
        let (Some(page), Some(held)) = (self.pages.get(&job), self.artifact_of(&job, artifact)) else { return false };
        let parts: Vec<ArtifactPart> = held.parts.iter().map(|part| effective(part, &part_key(artifact, &part.id), &page.cards.parts)).collect();
        let asking = page.cards.answers.get(artifact) != Some(&Answer::Withdrawn) && stand_of(&parts, held.state) == Stand::Asking;
        asking && self.asking_item(&job, artifact, cx).and_then(|item| self.held_item(&job, &item, cx)).is_some()
    }

    pub(super) fn parts_changed(&mut self, artifact: &str, cx: &mut Context<Self>) {
        match self.parts_ix(artifact) {
            Some(ix) => self.card_changed(ix, cx),
            None => cx.notify(),
        }
    }

    /// Fleet's list of the Job's artifacts moved: the thread's cards are worked out again once this draw is over, since the
    /// list decides which artifacts of parts stand in it.
    pub(super) fn parts_arrived(&mut self, job: &SharedString, cx: &mut Context<Self>) {
        let (me, job) = (cx.entity().downgrade(), job.clone());
        cx.defer(move |cx| {
            let _ = me.update(cx, |this, cx| {
                this.sync(&job, cx);
                this.sync_prototypes(&job, cx);
                this.parts_redrawn(&job, cx);
            });
        });
    }

    /// Every card of parts of this Job is measured again: Fleet's list of its artifacts changed.
    pub(super) fn parts_redrawn(&mut self, job: &str, cx: &mut Context<Self>) {
        if let Some(page) = self.pages.get(job) {
            for (at, extra) in page.extras.iter().enumerate() {
                if matches!(extra, Extra::Parts(..)) {
                    page.remeasure(page.items + at);
                }
            }
            for held in &page.anchors {
                page.remeasure(held.item);
            }
        }
        cx.notify();
    }

    fn parts_state_mut(&mut self) -> Option<&mut PartsState> {
        self.cards_mut().map(|cards| &mut cards.parts)
    }

    /// The note field of each takes part that asks, made before the card draws since a field is an entity.
    pub(super) fn tend_parts(&mut self, job: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let wanted: Vec<String> = self.parts_artifacts(job).iter().flat_map(|one| one.parts.iter().filter(|part| is_pick(part)).map(|part| part_key(&one.id, &part.id))).collect();
        for key in wanted {
            if self.pages.get(job).is_none_or(|page| page.cards.parts.notes.contains_key(&key)) {
                continue;
            }
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("Note"));
            let sent = key.clone();
            let typing = cx.subscribe_in(&input, window, move |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    match split_key(&sent).map(|(artifact, _)| artifact.to_string()) {
                        Some(artifact) if this.several_ask(&artifact) => this.send_picks(&artifact, window, cx),
                        _ => this.send_pick(&sent, window, cx),
                    }
                }
            });
            if let Some(page) = self.pages.get_mut(job) {
                page.cards.parts.notes.insert(key.clone(), input);
                page.cards.parts.typing.insert(key, typing);
            }
        }
        // The panel's page parts are pages, which are live entities too.
        self.sync_panel_pages(window, cx);
    }

    /// Whether he is typing in a part's note or in the box of Ask for changes: the keys are the box's own then.
    pub(super) fn parts_typing(&self, artifact: &str, window: &Window, cx: &gpui::App) -> bool {
        let Some(page) = self.shown.as_ref().and_then(|job| self.pages.get(job)) else { return false };
        let prefix = format!("{artifact}{JOIN}");
        page.cards.parts.notes.iter().any(|(key, input)| key.starts_with(&prefix) && input.read(cx).focus_handle(cx).is_focused(window)) || page.cards.modes.keys().any(|key| key.starts_with(&prefix))
    }

    /// Esc in a part's box: an open Ask for changes box closes, its words kept as drafts, and the card has the keys again.
    pub(super) fn close_parts_boxes(&mut self, artifact: &str, window: &mut Window, cx: &mut Context<Self>) {
        // A list open over the words goes first; the box shuts on the next Esc.
        if self.close_note_lists(cx) {
            return;
        }
        let prefix = format!("{artifact}{JOIN}");
        let open: Vec<String> = self.shown.as_ref().and_then(|job| self.pages.get(job)).map(|page| page.cards.modes.keys().filter(|key| key.starts_with(&prefix)).cloned().collect()).unwrap_or_default();
        // Parts read in the review panel stand on its own place, not a card's in the thread.
        for key in &open {
            self.close_box_kept(super::acts::SHEET, key, cx);
        }
        self.focus_card(artifact, window, cx);
    }

    // ---- what he does ------------------------------------------------------------------------------------------

    /// Answer a part: it reads the answer in this frame and Fleet is told. A refusal takes the answer back, and the part's
    /// row says why.
    #[allow(clippy::too_many_arguments)]
    fn answer_part(&mut self, artifact: &str, part: &ArtifactPart, how: PartHow, take: Option<String>, words: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.answer_part_with(artifact, part, how, take, words, None, window, cx);
    }

    /// [`Self::answer_part`] with `extras` in place of what the part's own box holds: the sheet's box sends them.
    #[allow(clippy::too_many_arguments)]
    fn answer_part_with(&mut self, artifact: &str, part: &ArtifactPart, how: PartHow, take: Option<String>, words: Option<String>, extras: Option<ipc::AnswerExtras>, window: &mut Window, cx: &mut Context<Self>) {
        self.answer_part_full(artifact, part, how, take, words, extras, Vec::new(), window, cx);
    }

    /// A score vote's answer: his marks, picked.
    fn answer_part_marked(&mut self, artifact: &str, part: &ArtifactPart, marks: Vec<ipc::VoteMark>, window: &mut Window, cx: &mut Context<Self>) {
        self.answer_part_full(artifact, part, PartHow::Picked, None, None, None, marks, window, cx);
    }

    #[allow(clippy::too_many_arguments)]
    fn answer_part_full(&mut self, artifact: &str, part: &ArtifactPart, how: PartHow, take: Option<String>, words: Option<String>, extras: Option<ipc::AnswerExtras>, marks: Vec<ipc::VoteMark>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let key = part_key(artifact, &part.id);
        // Read before the box goes.
        let extras = extras.unwrap_or_else(|| self.extras_of(&key, Mode::Note, cx));
        if let Some(ix) = self.parts_ix(artifact) {
            self.close_box(ix, &key, cx);
        }
        let now = match how {
            PartHow::Approved => PartState::Approved,
            PartHow::SentBack => PartState::SentBack,
            PartHow::Picked => PartState::Picked,
        };
        let answer = PartAnswer { words: words.clone(), take: take.clone(), notes: BTreeMap::new(), at: None };
        if let Some(state) = self.parts_state_mut() {
            state.sent.insert(key.clone(), (part.drawn.clone(), now, answer));
            state.said.remove(&key);
            state.large.remove(&key);
        }
        // Once this answer leaves no ask open, what he said of the revision is kept for the line it is when the Job draws the next.
        let settled = self.pages.get(&job).zip(self.artifact_of(&job, artifact)).map(|(page, held)| {
            (held.parts.iter().map(|one| effective(one, &part_key(artifact, &one.id), &page.cards.parts)).collect::<Vec<ArtifactPart>>(), held.words.clone())
        });
        if let Some((parts, words)) = settled {
            self.keep_settled(&job, artifact, &parts, words.as_deref(), cx);
        }
        self.parts_changed(artifact, cx);
        let said = AnswerPart { session_id: SessionId::carried(job.to_string()), artifact: artifact.to_string(), part: part.id.clone(), drawn: part.drawn.clone(), how, take, words, notes: BTreeMap::new(), marks, extras };
        let body = ipc::encode(&said).map_err(|why| format!("{why:?}"));
        let back = job.clone();
        self.post_with(job, ANSWER_PART, body, move |this, why, cx| this.part_refused(&back, &key, why, cx), window, cx);
    }

    /// Fleet did not take it: the answer is taken back and its sentence stands on the part's row.
    pub(super) fn part_refused(&mut self, job: &SharedString, key: &str, why: SharedString, cx: &mut Context<Self>) {
        if let Some(page) = self.pages.get_mut(job) {
            page.cards.parts.sent.remove(key);
            page.cards.parts.went.retain(|went, _| !went.starts_with(key));
            page.cards.parts.said.insert(key.to_string(), why);
        }
        if let Some((artifact, _)) = split_key(key) {
            let artifact = artifact.to_string();
            if let Some(newest) = self.artifact_of(job, &artifact).and_then(|held| held.revisions.last()).map(|last| last.number) {
                crate::drafts::clear(&super::parts_fold::kept_key(job, &artifact, newest), cx);
            }
            self.parts_changed(&artifact, cx);
        }
    }

    /// D on the artifact in the review panel: Dismiss while it asks, Archive once it does not.
    pub(super) fn dismiss_artifact(&mut self, artifact: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let Some(held) = self.artifact_of(&job, artifact).cloned() else { return };
        let asking = self.pages.get(&job).is_some_and(|page| {
            let parts: Vec<ArtifactPart> = held.parts.iter().map(|part| effective(part, &part_key(artifact, &part.id), &page.cards.parts)).collect();
            page.cards.answers.get(artifact) != Some(&Answer::Withdrawn) && stand_of(&parts, held.state) == Stand::Asking
        });
        if asking {
            self.dismiss_parts(super::acts::SHEET, artifact, window, cx);
        } else {
            self.archive_card(super::acts::SHEET, artifact, artifact, window, cx);
        }
    }

    /// Dismiss the artifact: it reads Dismissed in this frame and Fleet is told. A refusal takes it back (`undo`).
    fn dismiss_parts(&mut self, ix: usize, artifact: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let Some(held) = self.artifact_of(&job, artifact).cloned() else { return };
        let item = held.item.clone().unwrap_or_else(|| held.id.clone());
        if let Some(newest) = held.revisions.last().map(|last| last.number) {
            let verdict = super::parts_fold::Verdict { stand: Stand::Dismissed, word: Stand::Dismissed.word().into(), note: None };
            self.keep_verdict(&job, artifact, newest, &verdict, cx);
        }
        let body = ipc::encode(&DismissWaiting { session_id: SessionId::carried(job.to_string()), item_id: item, reason: None, misread: false }).map_err(|why| format!("{why:?}"));
        self.settle(ix, artifact.to_string(), Answer::Withdrawn, "/sessions/waiting/dismiss", body, window, cx);
    }

    /// Send the pick: the take he chose, and the words in the note beside it.
    pub(super) fn send_pick(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((artifact, part)) = split_key(key) else { return };
        let (artifact, part) = (artifact.to_string(), part.to_string());
        let Some(job) = self.shown.clone() else { return };
        let Some(held) = self.artifact_of(&job, &artifact).and_then(|one| one.parts.iter().find(|held| held.id == part)).cloned() else { return };
        let PartContent::Takes { takes, .. } = &held.content else { return };
        let Some(page) = self.pages.get(&job) else { return };
        if !effective(&held, key, &page.cards.parts).is_open_ask() {
            return;
        }
        let Some(take) = page.cards.parts.chosen.get(key).and_then(|chosen| takes.get(*chosen)).map(|take| take.id.clone()) else { return };
        let words = page.cards.parts.notes.get(key).map(|input| input.read(cx).value().trim().to_string()).filter(|words| !words.is_empty());
        self.answer_part(&artifact, &held, PartHow::Picked, Some(take), words, window, cx);
    }

    /// Enter on the Needs you card: each take chosen on the artifact's votes goes, as Send pick sends it. False where nothing is
    /// chosen, or the keys are in the note.
    pub(super) fn send_chosen_take(&mut self, artifact: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.parts_typing(artifact, window, cx) {
            return false;
        }
        if self.picks_made(artifact).is_empty() {
            return false;
        }
        self.send_picks(artifact, window, cx);
        true
    }

    /// Send every pick he has made on an artifact's votes, one answer to each with its own note. A vote with no pick keeps asking.
    pub(super) fn send_picks(&mut self, artifact: &str, window: &mut Window, cx: &mut Context<Self>) {
        for key in self.picks_made(artifact) {
            self.send_pick(&key, window, cx);
        }
    }

    /// Whether two or more votes of an artifact still ask.
    fn several_ask(&self, artifact: &str) -> bool {
        let Some(job) = self.shown.as_ref() else { return false };
        let (Some(held), Some(page)) = (self.artifact_of(job, artifact), self.pages.get(job)) else { return false };
        let parts: Vec<ArtifactPart> = held.parts.iter().map(|part| effective(part, &part_key(artifact, &part.id), &page.cards.parts)).collect();
        several_picks(&parts)
    }

    /// The keys of the votes of an artifact that ask and have a take chosen.
    fn picks_made(&self, artifact: &str) -> Vec<String> {
        let Some(job) = self.shown.as_ref() else { return Vec::new() };
        let (Some(held), Some(page)) = (self.artifact_of(job, artifact), self.pages.get(job)) else { return Vec::new() };
        held.parts
            .iter()
            .filter(|part| is_pick(&effective(part, &part_key(artifact, &part.id), &page.cards.parts)))
            .map(|part| part_key(artifact, &part.id))
            .filter(|key| self.takes_of_key(key).is_some_and(|(_, _, chosen)| chosen.is_some()))
            .collect()
    }

    /// Choose a take of a takes part, as a press or a digit does. It stays a choice until Send pick.
    pub(super) fn choose_take(&mut self, key: &str, take: usize, cx: &mut Context<Self>) {
        if let Some(state) = self.parts_state_mut() {
            state.chosen.insert(key.to_string(), take);
        }
        if let Some((artifact, _)) = split_key(key) {
            let artifact = artifact.to_string();
            self.parts_changed(&artifact, cx);
        }
    }

    /// A take drawn large, or the takes again where `to` is none.
    pub(super) fn large_take(&mut self, key: &str, to: Option<usize>, cx: &mut Context<Self>) {
        // Each take drawn large starts at fit, in the sheet's zoomer or, in the Needs you card, one of its own.
        if to.is_some() {
            match self.detail_zoom.as_mut() {
                Some(detail) => detail.zoom = super::zoomer::Zoomer::default(),
                None => self.detail_zoom = Some(super::reader_sheet::DetailZoom::new()),
            }
        }
        if let Some(state) = self.parts_state_mut() {
            match to {
                Some(take) => state.large.insert(key.to_string(), take),
                None => state.large.remove(key),
            };
        }
        if let Some((artifact, _)) = split_key(key) {
            let artifact = artifact.to_string();
            self.parts_changed(&artifact, cx);
        }
    }

    /// Press a button of a buttons part: it reads sent at once, and Fleet runs the act (`press_page_action`).
    fn press_button(&mut self, artifact: &str, part: &ArtifactPart, action: &PartAction, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let key = part_key(artifact, &part.id);
        if let Some(state) = self.parts_state_mut() {
            state.went.insert(format!("{key}{JOIN}{}", action.id), format!("Sent to the Job: {}", action.label));
            state.said.remove(&key);
        }
        self.parts_changed(artifact, cx);
        let pressed = PressPageAction { session_id: SessionId::carried(job.to_string()), artifact: artifact.to_string(), revision: part.revision, action: action.id.clone(), words: None };
        let body = ipc::encode(&pressed).map_err(|why| format!("{why:?}"));
        let back = job.clone();
        self.post_with(job, PRESS, body, move |this, why, cx| this.part_refused(&back, &key, why, cx), window, cx);
    }

    /// Ask for changes on a part: its note box opens under it.
    pub(super) fn part_ask_for_changes(&mut self, artifact: &str, part: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.review_open().then_some(super::acts::SHEET).or_else(|| self.parts_ix(artifact)) else { return };
        self.ask_in_note(ix, &part_key(artifact, part), window, cx);
    }

    /// The keys go back to the card, once its box has shut: the card in the thread, or the reader's own in a tab.
    pub(super) fn focus_card(&mut self, artifact: &str, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.shown.as_ref().and_then(|job| self.pages.get(job));
        let reader = page.and_then(|page| page.keys.spot_of(&format!("reader:{artifact}")));
        // With the sheet open the keys stay in it: the thread's card behind it would take Esc away from the sheet.
        let open = self.review_open();
        let spot = if open { reader } else { reader.or_else(|| page.and_then(|page| page.keys.spot_of(&format!("card:{artifact}")))) };
        match spot {
            Some(spot) => window.focus(&spot.focus, cx),
            None if open => window.focus(&self.review_focus.list, cx),
            // The Needs you card holds the keys of an artifact it draws, as it does for the rest of what it holds.
            None => window.focus(&self.dock_focus, cx),
        }
    }

    /// The same, from a part's key: the pressed control is gone once the take opens or shuts, and the keys must not go with it.
    fn focus_card_of(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((artifact, _)) = split_key(key) {
            let artifact = artifact.to_string();
            self.focus_card(&artifact, window, cx);
        }
    }

    /// The keys on a card holding the keys: A and C answer the first words that ask, 1 to 6 choose a take, ← and → move the
    /// choice (or the take drawn large) and Cmd-Enter sends the pick, F draws a take large and Esc puts it back, D puts the artifact away and Enter reads it on its own.
    pub(super) fn parts_key(&mut self, artifact: &str, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        if self.parts_typing(artifact, window, cx) {
            return;
        }
        let Some(held) = self.artifact_of(&job, artifact).cloned() else { return };
        // A score vote's own keys go first: Enter and P pick a take there, K and Space keep a part, and neither reads the
        // artifact on its own.
        let scored = self.pages.get(&job).and_then(|page| held.parts.iter().find(|part| is_score(&effective(part, &part_key(artifact, &part.id), &page.cards.parts))));
        let score_card = scored.is_some();
        if let Some(key) = scored.map(|part| part_key(artifact, &part.id)) {
            if self.score_key(&key, event, false, window, cx) {
                cx.stop_propagation();
                return;
            }
        }
        let Some(page) = self.pages.get(&job) else { return };
        let parts: Vec<ArtifactPart> = held.parts.iter().map(|part| effective(part, &part_key(artifact, &part.id), &page.cards.parts)).collect();
        let words = parts.iter().find(|part| is_words_like(part)).cloned();
        let takes = parts.iter().find(|part| is_pick(part)).cloned();
        let asking = parts.iter().any(ArtifactPart::is_open_ask);
        let modifiers = event.keystroke.modifiers;
        // D dropped a part of a score vote until 4 Dec; on one that still asks it does nothing, so the old habit cannot put it away.
        if score_card && asking && !modifiers.modified() && event.keystroke.key == "d" {
            cx.stop_propagation();
            return;
        }
        let pressed = event.keystroke.key.as_str();
        let take_key = takes.as_ref().map(|part| part_key(artifact, &part.id));
        let large = take_key.as_ref().and_then(|key| page.cards.parts.large.get(key).copied());
        let chosen = take_key.as_ref().and_then(|key| page.cards.parts.chosen.get(key).copied());
        let count = takes.as_ref().map_or(0, |part| match &part.content {
            PartContent::Takes { takes, .. } => takes.len(),
            _ => 0,
        });
        let plain = !modifiers.modified();
        let handled = if large.is_some() && modifiers.platform && matches!(pressed, "0" | "=" | "+" | "-") {
            // ⌘0 fits the take drawn large, ⌘= and ⌘- zoom it.
            super::zoomer::keyed(self, &event.keystroke, window, cx)
        } else if pressed == "enter" && modifiers.platform {
            if several_picks(&parts) {
                self.send_picks(artifact, window, cx);
            } else if let Some(key) = take_key.as_deref() {
                self.send_pick(key, window, cx);
            }
            true
        } else if plain && take_of_key(pressed, count).is_some() && take_key.is_some() {
            if let (Some(key), Some(take)) = (take_key.as_deref(), take_of_key(pressed, count)) {
                self.choose_take(key, take, cx);
            }
            true
        } else if plain && pressed == "a" && words.is_some() {
            if let Some(part) = words {
                self.answer_part(artifact, &part, PartHow::Approved, None, None, window, cx);
            }
            true
        } else if plain && pressed == "c" && words.is_some() {
            if let Some(part) = words {
                self.part_ask_for_changes(artifact, &part.id, window, cx);
            }
            true
        } else if plain && pressed == "f" && take_key.is_some() {
            if let Some(key) = take_key.as_deref() {
                self.large_take(key, if large.is_some() { None } else { Some(chosen.unwrap_or(0)) }, cx);
            }
            true
        } else if plain && pressed == "escape" && large.is_some() {
            if let Some(key) = take_key.as_deref() {
                self.large_take(key, None, cx);
            }
            true
        } else if plain && matches!(pressed, "left" | "right") && large.is_some() && count > 0 {
            if let (Some(key), Some(at)) = (take_key.as_deref(), large) {
                let to = if pressed == "left" { (at + count - 1) % count } else { (at + 1) % count };
                if to != at {
                    crate::ui_sounds::moved();
                }
                self.large_take(key, Some(to), cx);
            }
            true
        } else if plain && matches!(pressed, "left" | "right") && count > 0 && take_key.is_some() {
            // Side by side, ← and → move the choice from take to take; nothing is sent until Send pick.
            if let Some(key) = take_key.as_deref() {
                let to = match (chosen, pressed == "left") {
                    (Some(at), true) => (at + count - 1) % count,
                    (Some(at), false) => (at + 1) % count,
                    (None, true) => count - 1,
                    (None, false) => 0,
                };
                if chosen != Some(to) {
                    crate::ui_sounds::moved();
                }
                self.choose_take(key, to, cx);
            }
            true
        } else if plain && pressed == "d" {
            if let Some(ix) = self.parts_ix(artifact) {
                if asking {
                    self.dismiss_parts(ix, artifact, window, cx);
                } else {
                    self.archive_card(ix, artifact, artifact, window, cx);
                }
            }
            true
        } else if plain && pressed == "enter" {
            self.open_named(artifact, window, cx);
            true
        } else {
            false
        };
        if handled {
            cx.stop_propagation();
        }
    }

    // ---- the card ----------------------------------------------------------------------------------------------

    /// The card of revision `revision` of artifact `id`: one line for an older revision, or for the newest once nothing is left to
    /// ask of him, else its band, its parts and its footer. In the artifact's own tab (`tab`) it is never folded.
    pub(super) fn parts_card(&self, ix: usize, id: &str, revision: u32, tab: bool, sheet: bool, page: &Page, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let job = self.shown.clone()?;
        let artifact = self.artifact_of(&job, id)?;
        let last = artifact.revisions.last();
        if !tab && last.is_some_and(|last| revision < last.number) {
            return self.past_card(ix, artifact, revision, page, look, cx);
        }
        let parts: Vec<ArtifactPart> = artifact.parts.iter().map(|part| effective(part, &part_key(id, &part.id), &page.cards.parts)).collect();
        let dismissed = page.cards.answers.get(id) == Some(&Answer::Withdrawn);
        let stand = if dismissed { Stand::Dismissed } else { stand_of(&parts, artifact.state) };
        let asking = stand == Stand::Asking;
        // An answer folds the card at once, on the answer itself; a refusal takes the answer back and the card stands whole again.
        if !tab && matches!(stand, Stand::Approved | Stand::SentBack | Stand::Dismissed | Stand::Withdrawn) {
            let verdict = super::parts_fold::Verdict::of(stand, &parts, artifact.words.as_deref());
            let said = last.map_or_else(String::new, |last| revision_said(last.number, last.by, last.at.as_str()));
            let fold = super::parts_fold::Fold { ix, artifact: id, title: &artifact.title, form: artifact.form, revision: last.map_or(1, |last| last.number), numbered: artifact.revisions.len() > 1, verdict, said };
            return Some(self.folded_parts(fold, page, look, cx));
        }
        // Only the Job's first open ask stands as a card, the thread's first card (`first_card`): while this one asks it is one line.
        if !tab && !sheet && asking && self.asking_item(&job, id, cx).is_some() && self.typing_artifact(&job).is_none_or(|typed| typed != id) {
            return self.parts_pointer("thread", id, look, cx);
        }
        // In its own tab it is read only, under the same line: no pick, verdict or Dismiss is drawn there.
        let pointer = if tab && !sheet && self.reads_only(id, cx) { self.parts_pointer("reader", id, look, cx) } else { None };
        let read_only = pointer.is_some();
        let parts: Vec<ArtifactPart> = if read_only {
            parts
                .into_iter()
                .map(|mut part| {
                    part.asks = false;
                    part
                })
                .collect()
        } else {
            parts
        };
        let revision = last.map(|last| (last.number, revision_said(last.number, last.by, last.at.as_str())));
        let head = band(
            look,
            Head { key: id, title: &artifact.title, form: artifact.form, stand, words: artifact.words.as_deref(), revision, yours: None, for_line: artifact.for_line.as_ref(), named: None },
            self.for_unfolded(&band_for_id(id)),
            cx,
        );
        let ctx = Ctx {
            ix,
            id,
            job,
            page,
            look,
            tab,
            sheet,
            words: parts.iter().find(|part| is_words_like(part)).map(|part| part.id.clone()),
            takes: parts.iter().find(|part| is_pick(part)).map(|part| part.id.clone()),
            several: several_picks(&parts),
            prototype: parts.iter().any(|part| matches!(part.content, PartContent::Prototype(_))),
            lone: parts.len() == 1,
            asked: None,
        };
        let blocks: Vec<AnyElement> = parts.iter().enumerate().map(|(at, part)| self.part_block(&ctx, part, at == 0, cx)).collect();
        let spot = page.keys.spot(&format!("{}:{id}", if tab { "reader" } else { "card" }), cx);
        let artifact_id = id.to_string();
        let named = format!("{}: {}, Revision {}", if tab { "Reader" } else { "Artifact" }, artifact.title, last.map_or(1, |last| last.number));
        // In the sheet the parts stand on its own ground: the head, the foot and the frame are the sheet's.
        if sheet {
            let column = div()
                .id(SharedString::from(format!("artifact:{id}")))
                .track_focus(&spot.focus)
                .w_full()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_4))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| this.parts_key(&artifact_id, event, window, cx)))
                .children(blocks);
            return Some(labelled(column, Role::Region, named).into_any_element());
        }
        let footer = (!read_only).then(|| held_press(self.parts_footer(ix, id, &parts, asking, None, true, false, page, look, cx)));
        // A press anywhere on the card that is not on one of its controls, and did not travel, grows it out over the app.
        let (opened, kept, store) = (id.to_string(), id.to_string(), self.pictures.cards.clone());
        let card = frame(look, self.band_narrow(look))
            .id(SharedString::from(format!("artifact:{id}")))
            .relative()
            .track_focus(&spot.focus)
            .in_focus(|style| style.border_color(look.color(token::ACCENT)))
            .cursor_pointer()
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                // Read only, Enter opens the sheet on it and no key answers it here.
                if !read_only {
                    this.parts_key(&artifact_id, event, window, cx);
                } else if !event.keystroke.modifiers.modified() && event.keystroke.key == "enter" {
                    cx.stop_propagation();
                    this.open_artifact_review(&artifact_id, window, cx);
                }
            }))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if let ClickEvent::Mouse(press) = event {
                    let travel = press.up.position - press.down.position;
                    if travel.x.abs() > px(4.) || travel.y.abs() > px(4.) {
                        return;
                    }
                }
                this.open_card(&opened, window, cx);
            }))
            .child(canvas(move |bounds, _, _| { store.borrow_mut().insert(kept.clone(), bounds); }, |_, _, _, _| {}).absolute().size_full())
            .child(head)
            .children(blocks)
            .children(footer);
        let card = labelled(card, if tab { Role::Region } else { Role::Article }, named).into_any_element();
        Some(match pointer {
            Some(pointer) => div().w_full().flex().flex_col().gap(look.length(token::SPACE_2)).child(pointer).child(card).into_any_element(),
            None => card,
        })
    }

    /// The parts of artifact `id` and its footer as its card draws them under its head, for the thread's first card at list
    /// place `ix` while the artifact is the Job's first ask, or for the Needs you card under the question `asked`. None once it
    /// no longer asks.
    pub(super) fn parts_inside(&self, ix: usize, id: &str, asked: Option<&str>, page: &Page, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let job = self.shown.clone()?;
        let artifact = self.artifact_of(&job, id)?;
        let parts: Vec<ArtifactPart> = artifact.parts.iter().map(|part| effective(part, &part_key(id, &part.id), &page.cards.parts)).collect();
        let dismissed = page.cards.answers.get(id) == Some(&Answer::Withdrawn);
        if dismissed || stand_of(&parts, artifact.state) != Stand::Asking {
            return None;
        }
        let ctx = Ctx {
            ix,
            id,
            job,
            page,
            look,
            tab: false,
            sheet: false,
            words: parts.iter().find(|part| is_words_like(part)).map(|part| part.id.clone()),
            takes: parts.iter().find(|part| is_pick(part)).map(|part| part.id.clone()),
            several: several_picks(&parts),
            prototype: parts.iter().any(|part| matches!(part.content, PartContent::Prototype(_))),
            lone: parts.len() == 1,
            asked,
        };
        let blocks: Vec<AnyElement> = parts.iter().enumerate().map(|(at, part)| self.part_block(&ctx, part, at == 0, cx)).collect();
        let footer = held_press(self.parts_footer(ix, id, &parts, true, None, true, asked.is_some(), page, look, cx));
        let artifact_id = id.to_string();
        Some(
            div()
                .id(SharedString::from(format!("first-parts:{id}")))
                .flex()
                .flex_col()
                .when(asked.is_some(), |parts| parts.gap(look.length(token::SPACE_3)))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| this.parts_key(&artifact_id, event, window, cx)))
                .children(blocks)
                .child(footer)
                .into_any_element(),
        )
    }

    /// The takes' note, Send pick and Dismiss, which the Needs you card pins under its scrolling takes so Send pick is always in
    /// view. None where no single vote of artifact `id` asks for a pick.
    pub(super) fn asked_pick_row(&self, ix: usize, id: &str, asked: &str, page: &Page, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let job = self.shown.clone()?;
        let artifact = self.artifact_of(&job, id)?;
        let parts: Vec<ArtifactPart> = artifact.parts.iter().map(|part| effective(part, &part_key(id, &part.id), &page.cards.parts)).collect();
        if page.cards.answers.get(id) == Some(&Answer::Withdrawn) || stand_of(&parts, artifact.state) != Stand::Asking || several_picks(&parts) {
            return None;
        }
        let part = parts.iter().find(|part| is_pick(part) || is_score(part))?;
        let PartContent::Takes { takes, .. } = &part.content else { return None };
        let c = Ctx {
            ix,
            id,
            job,
            page,
            look,
            tab: false,
            sheet: false,
            words: parts.iter().find(|part| is_words_like(part)).map(|part| part.id.clone()),
            takes: Some(part.id.clone()),
            several: false,
            prototype: parts.iter().any(|part| matches!(part.content, PartContent::Prototype(_))),
            lone: parts.len() == 1,
            asked: Some(asked),
        };
        let key = part_key(id, &part.id);
        if is_score(part) {
            return Some(self.score_foot(&c, &key, part, cx));
        }
        let chosen = c.state().chosen.get(&key).is_some_and(|at| *at < takes.len());
        Some(self.pick_row(&c, &key, chosen, true, cx))
    }

    /// The footer of the artifact in the review panel, pinned under its parts and read as the card would read it.
    pub(super) fn parts_pinned_footer(&self, ix: usize, id: &str, page: &Page, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let artifact = self.artifact_of(self.shown.as_ref()?, id)?;
        let parts: Vec<ArtifactPart> = artifact.parts.iter().map(|part| effective(part, &part_key(id, &part.id), &page.cards.parts)).collect();
        let dismissed = page.cards.answers.get(id) == Some(&Answer::Withdrawn);
        let asking = !dismissed && stand_of(&parts, artifact.state) == Stand::Asking;
        // A takes part's pick row stands over the footer. For an artifact of one drawing (drawn whole in the focus view, so its
        // own bar is not drawn), that drawing's Approve and Ask for changes stand in the footer's row beside Dismiss, and only
        // the note box Ask for changes opens takes a row of its own.
        let lone_drawing = match parts.as_slice() {
            [part] if is_words_like(part) && matches!(part.content, PartContent::Drawing { .. }) => Some(part),
            _ => None,
        };
        let lone_noting = lone_drawing.is_some_and(|part| page.cards.modes.get(&part_key(id, &part.id)) == Some(&Mode::Note));
        let inline = lone_drawing.filter(|_| !lone_noting).and_then(|part| self.part_acts(&part_key(id, &part.id), look, cx));
        let footer = self.parts_footer(ix, id, &parts, asking, inline, false, false, page, look, cx);
        let above = parts.iter().find(|part| is_pick(part)).filter(|_| !several_picks(&parts)).or(lone_drawing.filter(|_| lone_noting));
        let pick = above.and_then(|part| self.part_acts(&part_key(id, &part.id), look, cx));
        Some(match pick {
            Some(pick) => div()
                .flex()
                .flex_col()
                .child(div().px(look.length(token::SPACE_4)).pt(look.length(token::SPACE_3)).child(pick))
                .child(footer)
                .into_any_element(),
            None => footer,
        })
    }

    /// The card's footer: what settles it, the refusal he last had, `acts` where the footer carries a part's own, the Judge
    /// where `judged` (the sheet's bar has its own) with what it found above the row, and Dismiss or Archive. In the focus view it
    /// is pinned below the reader instead of ending the card. `bare` draws it with no edge or padding of its own, for the Needs
    /// you card, which pads its own.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn parts_footer(&self, ix: usize, id: &str, parts: &[ArtifactPart], asking: bool, acts: Option<AnyElement>, judged: bool, bare: bool, page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        let judge = if judged { self.judge_on_parts(ix, id, page, look, cx) } else { None };
        let (judge_press, judge_notes) = judge.map_or((None, None), |judge| (Some(judge.press), judge.notes));
        // In the Needs you card a lone vote's pick row ends in Dismiss and the Judge, so the footer draws neither.
        let in_pick_row = bare && asking && !several_picks(parts) && parts.iter().any(|part| is_pick(part) || is_score(part));
        let judge_press = judge_press.filter(|_| !in_pick_row);
        let run: Do = {
            let id = id.to_string();
            Rc::new(move |this, act, window, cx| match act {
                Act::Dismiss => this.dismiss_parts(ix, &id, window, cx),
                Act::Archive => this.archive_card(ix, &id, &id, window, cx),
                _ => {}
            })
        };
        let foot = Foot { ix, key: id.to_string(), asking, archivable: !asking, openable: false, commit: false, route: "/sessions/waiting/dismiss", run };
        let line = settles_line(parts).filter(|_| asking);
        let picks = (asking && several_picks(parts)).then(|| self.send_picks_button(id, look, cx));
        let away = if in_pick_row {
            None
        } else if asking {
            Some(ghost(look, &foot, "dismiss", "Dismiss", "D", "Put it away with no answer", Act::Dismiss, cx))
        } else {
            Some(ghost(look, &foot, "archive", "Archive", "D", "Fold it away from your list", Act::Archive, cx))
        };
        let boxed = if bare { div().flex().flex_col().gap(look.length(token::SPACE_2)) } else { foot_box(look) };
        // A row with nothing in it is not drawn, so it leaves no gap under the pick row.
        let empty = line.is_none() && picks.is_none() && acts.is_none() && judge_press.is_none() && away.is_none();
        let footer = boxed.children(judge_notes).children(page.cards.said.get(id).map(|why| refusal(look, id, why.clone()))).when(!empty, |footer| footer.child(
            div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .child(
                    div()
                        .id(SharedString::from(format!("settles:{id}")))
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(look.length(token::TEXT_2XS))
                        .line_height(look.length(token::LEADING_2XS))
                        .text_color(look.color(token::FG_MUTED))
                        .when_some(line, |one, line| one.tooltip(tip(line.clone())).child(SharedString::from(line))),
                )
                .children(picks)
                .children(acts.map(|acts| div().flex_none().child(acts)))
                .children(judge_press.map(|press| div().flex_none().child(press)))
                .children(away.map(|away| div().flex_none().child(away))),
        ));
        footer.into_any_element()
    }

    /// The Judge of an artifact of parts, read as the form it is: a draft, a sketch or a document.
    fn judge_on_parts(&self, ix: usize, id: &str, page: &Page, look: &Look, cx: &Context<Self>) -> Option<super::judge_cards::OnCard> {
        let artifact = self.artifact_of(self.shown.as_ref()?, id)?;
        let kind = match artifact.form {
            ipc::ArtifactForm::Draft => ipc::JudgeKind::Draft,
            ipc::ArtifactForm::Sketch => ipc::JudgeKind::Sketch,
            ipc::ArtifactForm::Page => ipc::JudgeKind::Doc,
        };
        self.judge_on_card(ix, id, ipc::JudgeArtifact { kind, id: id.to_string(), title: artifact.title.clone() }, page, look, cx)
    }

    /// Send picks: one button for every vote of the artifact that has a pick. It waits until one does.
    fn send_picks_button(&self, id: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        let ready = !self.picks_made(id).is_empty();
        let artifact = id.to_string();
        super::acts::gated(
            div().id(SharedString::from(format!("send-picks:{id}"))).flex_none().child(labelled(
                act(look, format!("send-picks-button:{id}"), "Send picks", Kind::Primary, "\u{2318}\u{21b5}", ready).when(ready, |button| {
                    button.tooltip(tip("Send your picks to the Job")).on_click(cx.listener(move |this, _, window, cx| this.send_picks(&artifact, window, cx)))
                }),
                Role::Button,
                "Send picks",
            )),
            self.off_shown_to(ANSWER_PART, cx),
        )
        .into_any_element()
    }

    /// One part: its caption and tag, what it holds and, where it asks, how he answers it.
    fn part_block(&self, c: &Ctx, part: &ArtifactPart, first: bool, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let key = part_key(c.id, &part.id);
        let (mark, name) = kind_look(part.content.kind());
        // Beside a prototype, the Job's words are told apart from the build he approves.
        let name = if c.prototype && matches!(part.content, PartContent::Words { .. }) { FROM_THE_JOB } else { name };
        let body = match &part.content {
            PartContent::Words { text } => self.words_body(c, &key, text, part, cx),
            PartContent::Takes { question, form, takes, .. } => self.takes_body(c, &key, part, question.as_deref(), *form, takes, cx),
            PartContent::Drawing { scene } => self.drawing_body(c, &key, part, scene, cx),
            PartContent::Buttons { actions } => self.buttons_body(c, &key, part, actions, cx),
            PartContent::Page { path } => self.page_body(c, &key, part, path, cx),
            PartContent::Prototype(prototype) => self.prototype_line(c, &key, prototype),
            PartContent::Table { columns, rows } => crate::to_review_form::table(&key, columns, rows, look),
        };
        // Takes draw their own pick row, since it is the vote's. The other parts that ask end in Approve or his answer; in the
        // sheet the bar at its foot answers every part at once, so a part draws no Approve of its own (24 Nov: two Approves).
        let answer = match (part.asks, part.state, is_takes(part)) {
            (true, PartState::Open, false) if !c.sheet => Some(self.approve_row(c, &key, part, cx)),
            (true, PartState::Open, false) => None,
            (true, state, false) if state != PartState::Open => Some(self.answered_line(c, &key, part)),
            _ => None,
        };
        let said = c.state().said.get(&key).map(|why| refusal(look, &key, why.clone()));
        // Words, buttons and a still of a page stand at the measure in the sheet; takes, a drawing and a live page take its width.
        let live = c.sheet && matches!(&part.content, PartContent::Page { path } if self.panel_page(&c.job, path, part.revision, cx).is_some());
        let body = if live || matches!(part.content, PartContent::Takes { .. } | PartContent::Drawing { .. } | PartContent::Prototype(_)) { body } else { self.measured(c, body) };
        labelled(
            div()
                .id(SharedString::from(format!("part:{key}")))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_3))
                // The Needs you card pads its own edges.
                .when(!c.sheet && c.asked.is_none(), |block| block.px(look.length(token::SPACE_4)).py(look.length(token::SPACE_4)))
                .when((c.sheet || c.asked.is_some()) && !first, |block| block.pt(look.length(token::SPACE_4)))
                .when(!first, |block| block.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
                .child(self.measured(c, self.caption(c, &key, mark, name, part, cx)))
                .child(if matches!(part.content, PartContent::Words { .. } | PartContent::Drawing { .. }) { body } else { held_press(body) })
                .children(answer.map(|answer| held_press(self.measured(c, answer))))
                .children(said.map(|said| self.measured(c, said))),
            Role::Group,
            name,
        )
        .into_any_element()
    }

    /// Prose in the sheet stands at its measure, at the left, where a picture beside it takes the width; elsewhere it is as it was.
    fn measured(&self, c: &Ctx, element: AnyElement) -> AnyElement {
        if c.sheet {
            div().w_full().max_w(super::reader_sheet::measure(c.look)).child(element).into_any_element()
        } else {
            element
        }
    }

    /// The small caps caption with the kind's glyph, and the tag at the right.
    fn caption(&self, c: &Ctx, key: &str, mark: &'static str, name: &'static str, part: &ArtifactPart, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let tag = Tag::of(part);
        let (said, answered) = tag_of(part);
        let ink = match (tag, answered) {
            (_, Some(token)) => look.color(token),
            (Tag::Asks, _) => look.color(token::STATUS_AWAITING_REVIEW),
            (Tag::Acts, _) => look.color(token::KIND_SETUP),
            _ => look.color(token::FG_MUTED),
        };
        let pill = labelled(
            div()
                .id(SharedString::from(format!("tag:{key}")))
                .flex_none()
                .px(look.length(token::SPACE_2))
                .rounded_full()
                .border(look.length(token::BORDER_WIDTH))
                .border_color(if matches!(tag, Tag::Asks | Tag::Acts | Tag::Asked) { ink.opacity(0.5) } else { look.color(token::BORDER_DEFAULT) })
                .when(tag == Tag::Asks, |pill| pill.bg(ink.opacity(0.12)))
                .text_size(look.length(token::TEXT_2XS))
                .line_height(look.length(token::LEADING_XS))
                .text_color(ink)
                .tooltip(tip(if answered.is_some() { stands_of(part).3 } else { tag.tip() }))
                .child(SharedString::from(said.clone())),
            Role::Label,
            said,
        );
        let caption = div()
            .id(SharedString::from(format!("caption:{key}")))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_2XS))
            .text_color(look.color(token::FG_SUBTLE))
            .child(glyph(look, mark, Size::Small, look.color(token::FG_SUBTLE)))
            .child(name.to_uppercase());
        let copy = matches!(part.content, PartContent::Words { .. }).then(|| self.copy_button(c, key, cx));
        if c.lone {
            return div().flex().justify_end().children(copy).into_any_element();
        }
        div().flex().items_center().gap(look.length(token::SPACE_2)).child(labelled(caption, Role::Heading, name)).child(pill).children(copy).into_any_element()
    }

    /// Copy at the end of a words part's caption, which puts the words on the pasteboard with their formatting.
    fn copy_button(&self, c: &Ctx, key: &str, cx: &Context<Self>) -> AnyElement {
        let said: &'static str = if c.state().copied.as_deref() == Some(key) { "Copied" } else { "Copy" };
        let (job, held) = (c.job.clone(), key.to_string());
        labelled(
            act(c.look, format!("words-copy:{key}"), said, Kind::Ghost, "", true)
                .tooltip(tip("Copy with formatting"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    // The press is the button's alone, never the card's.
                    cx.stop_propagation();
                    this.copy_words(&job, &held, cx)
                })),
            Role::Button,
            said,
        )
        .into_any_element()
    }

    /// The words of a part put on the pasteboard as markdown and as HTML, and its Copy reading Copied for a moment.
    pub(super) fn copy_words(&mut self, job: &str, key: &str, cx: &mut Context<Self>) {
        let Some((artifact, id)) = split_key(key) else { return };
        let text = self.artifact_of(job, artifact).and_then(|one| one.parts.iter().find(|part| part.id == id)).and_then(|part| match &part.content {
            PartContent::Words { text } => Some(text.clone()),
            _ => None,
        });
        let Some(text) = text else { return };
        crate::pasteboard::copy_words(&text, cx);
        let (artifact, held) = (artifact.to_string(), key.to_string());
        let back = {
            let artifact = artifact.clone();
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(COPIED_FOR).await;
                let _ = this.update(cx, |this, cx| {
                    if let Some(state) = this.parts_state_mut().filter(|state| state.copied.as_deref() == Some(held.as_str())) {
                        state.copied = None;
                    }
                    this.parts_changed(&artifact, cx);
                });
            })
        };
        if let Some(state) = self.parts_state_mut() {
            state.copied = Some(key.to_string());
            state._copying = Some(back);
        }
        self.parts_changed(&artifact, cx);
    }

    // ---- words ---------------------------------------------------------------------------------------------------

    /// Words the Job wrote, as markdown. Long ones are cut as a page's first screen is.
    fn words_body(&self, c: &Ctx, key: &str, text: &str, part: &ArtifactPart, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let words = TextView::markdown(gpui::ElementId::Name(format!("words:{}:{key}:{}", c.job, part.drawn).into()), text.to_string())
            .w_full()
            .text_size(look.length(token::TEXT_SM))
            .text_color(look.color(token::FG_DEFAULT));
        // The review panel and the artifact's own tab are where he reads it whole; only the thread's card cuts.
        let long = text.chars().count() > 600 || text.lines().count() > 8;
        if !long || c.tab || c.sheet {
            return div().w_full().child(words).into_any_element();
        }
        let open = c.state().whole.contains(key);
        let said: &'static str = if open { "Show less" } else { "Read more" };
        let held = key.to_string();
        let press = labelled(
            act(look, format!("words-whole:{key}"), said, Kind::Ghost, "", true)
                .tooltip(tip(if open { "Cut the words back to their first screen" } else { "Show the rest of the words here" }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    // The press is the button's alone, never the card's, which would grow the whole card.
                    cx.stop_propagation();
                    this.flip_whole_words(&held, cx)
                })),
            Role::Button,
            said,
        );
        let body = if open {
            div().px(look.length(token::SPACE_4)).py(look.length(token::SPACE_3)).child(words).into_any_element()
        } else {
            well(look, true, words.into_any_element())
        };
        div().w_full().flex().flex_col().child(body).child(div().px(look.length(token::SPACE_4)).flex().child(press)).into_any_element()
    }

    /// Words opened past their cut, or cut back.
    pub(super) fn flip_whole_words(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some(state) = self.parts_state_mut() {
            if !state.whole.remove(key) {
                state.whole.insert(key.to_string());
            }
        }
        if let Some((artifact, _)) = split_key(key) {
            let artifact = artifact.to_string();
            self.parts_changed(&artifact, cx);
        }
    }

    /// Approve and Ask for changes under words, a drawing or a page that asks, or the note box in their place.
    fn approve_row(&self, c: &Ctx, key: &str, part: &ArtifactPart, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let target = c.words.as_deref() == Some(part.id.as_str());
        if c.page.cards.modes.get(key) == Some(&Mode::Note) {
            let (ix, artifact, id, held) = (c.ix, c.id.to_string(), part.id.clone(), key.to_string());
            let run: Do = Rc::new(move |this, act, window, cx| match act {
                Act::Send => {
                    let note = this.typed_in(&held, Mode::Note, cx).trim().to_string();
                    let part = this.shown.clone().and_then(|job| this.artifact_of(&job, &artifact).and_then(|one| one.parts.iter().find(|one| one.id == id)).cloned());
                    if let (false, Some(part)) = (note.is_empty(), part) {
                        this.answer_part(&artifact, &part, PartHow::SentBack, None, Some(note), window, cx);
                        this.focus_card(&artifact, window, cx);
                    }
                }
                Act::Cancel => {
                    this.shut_band_note(ix, &held, window, cx);
                    this.focus_card(&artifact, window, cx);
                }
                _ => {}
            });
            let foot = Foot { ix: c.ix, key: key.to_string(), asking: true, archivable: false, openable: false, commit: true, route: ANSWER_PART, run };
            return self.note_under(&foot, c.asked.is_some(), c.page, look, cx);
        }
        let (artifact, held) = (c.id.to_string(), part.clone());
        let (ask_artifact, ask_part) = (c.id.to_string(), part.id.clone());
        super::acts::gated(
            div()
                .id(SharedString::from(format!("answers:{key}")))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .child(labelled(
                    act(look, format!("approve:{key}"), "Approve", Kind::Approve, if target { "A" } else { "" }, true).tooltip(tip("Approve it as it stands")).on_click(cx.listener(move |this, _, window, cx| {
                        this.answer_part(&artifact, &held, PartHow::Approved, None, None, window, cx);
                    })),
                    Role::Button,
                    "Approve",
                ))
                .child(labelled(
                    act(look, format!("ask:{key}"), "Ask for changes", Kind::Secondary, if target { "C" } else { "" }, true).tooltip(tip("Send it back with a note")).on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.part_ask_for_changes(&ask_artifact, &ask_part, window, cx);
                        },
                    )),
                    Role::Button,
                    "Ask for changes",
                ))
                // In the thread a prototype is drawn at the card's width; the sheet draws it larger, which the card did not say
                // by itself (his note of 26 Nov).
                .when(matches!(part.content, PartContent::Prototype(_)) && !c.sheet && !c.tab, |row| {
                    let artifact = c.id.to_string();
                    row.child(labelled(
                        super::first_card::glyph_button(look, format!("larger:{key}"), "See it larger", "maximize-2", Kind::Secondary, true)
                            .tooltip(tip("Open the prototype in the review sheet"))
                            .on_click(cx.listener(move |this, _, window, cx| this.open_review_at(Some(&artifact), window, cx))),
                        Role::Button,
                        "See it larger",
                    ))
                }),
            self.off_shown_to(ANSWER_PART, cx),
        )
        .into_any_element()
    }

    /// What he answered, on one line where the buttons were: its glyph and word in the state's colour, and his words.
    fn answered_line(&self, c: &Ctx, key: &str, part: &ArtifactPart) -> AnyElement {
        let look = c.look;
        let (mark, ink, word, tipped) = stands_of(part);
        let take = picked_take(part);
        let words = part.answer.as_ref().and_then(|answer| answer.words.as_deref()).map(|words| words.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|words| !words.is_empty());
        let said = [take, words].into_iter().flatten().collect::<Vec<_>>().join(": ");
        let (_, kind) = kind_look(part.content.kind());
        let ink = look.color(ink);
        labelled(
            div()
                .id(SharedString::from(format!("answered:{key}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .min_w_0()
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .tooltip(tip(tipped))
                .child(glyph(look, mark, Size::Large, ink))
                .child(div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(ink).child(word))
                .when(!said.is_empty(), |line| {
                    let full = SharedString::from(said.clone());
                    line.child(div().id(SharedString::from(format!("answered-words:{key}"))).flex_1().min_w_0().truncate().text_color(look.color(token::FG_MUTED)).tooltip(tip(full.clone())).child(full))
                }),
            Role::Status,
            format!("{kind} {}", word.to_lowercase()),
        )
        .into_any_element()
    }

    // ---- takes ---------------------------------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn takes_body(&self, c: &Ctx, key: &str, part: &ArtifactPart, question: Option<&str>, form: VoteForm, takes: &[PartTake], cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let open = part.is_open_ask() && form == VoteForm::Pick;
        let picked = part.answer.as_ref().and_then(|answer| answer.take.as_deref()).and_then(|id| takes.iter().position(|one| one.id == id));
        let chosen = if open { c.state().chosen.get(key).copied().filter(|at| *at < takes.len()) } else { picked };
        let large = c.state().large.get(key).copied().filter(|at| *at < takes.len());
        let target = c.takes.as_deref() == Some(part.id.as_str());
        // A score vote's chosen take is his pick; the one in front wears the focus ring while it asks.
        let scored = form == VoteForm::Score;
        let marks = if scored { self.score_marks_in(&c.job, key, part) } else { score::Marks::default() };
        let chosen = if scored { marks.pick_at(takes) } else { chosen };
        let said_above = |said: &str| c.asked.is_some_and(|asked| c.lone || asked.trim() == said.trim());
        let question = question.filter(|said| !said_above(*said)).map(|said| {
            div()
                .id(SharedString::from(format!("question:{key}")))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(look.color(token::FG_DEFAULT))
                .child(SharedString::from(said.to_string()))
        });
        let shown = match large {
            Some(at) => self.large_take_view(c, key, part, takes, at, chosen, open, &marks, cx),
            None => {
                // A narrow thread leaves a take too little room for its title: they stand one under another there.
                let least = if c.asked.is_some() { SIDE_BY_SIDE_ASKED } else { SIDE_BY_SIDE };
                let across = across_in(f32::from(self.part_room(c)), f32::from(look.length(token::SPACE_3)), least, takes.len());
                let rows: Vec<AnyElement> = takes
                    .chunks(across)
                    .enumerate()
                    .map(|(row, chunk)| {
                        let tiles: Vec<AnyElement> = chunk.iter().enumerate().map(|(at, take)| self.take_tile(c, key, part, row * across + at, take, chosen == Some(row * across + at), open, target, &marks, cx)).collect();
                        let fill = (0..across - chunk.len()).map(|_| div().flex_1().min_w_0().into_any_element());
                        div().flex().gap(look.length(token::SPACE_3)).children(tiles).children(fill).into_any_element()
                    })
                    .collect();
                div().flex().flex_col().gap(look.length(token::SPACE_3)).children(rows).into_any_element()
            }
        };
        // In the review panel the words box and Send pick stand in its foot beside the answers, so the pick is never off screen.
        // In the Needs you card it is pinned to the card's foot instead (`asked_pick_row`), under the takes as they scroll.
        let send = if scored {
            (part.is_open_ask() && !c.sheet && c.asked.is_none()).then(|| self.score_foot(c, key, part, cx))
        } else if c.several {
            open.then(|| self.note_row(c, key))
        } else {
            (open && !c.sheet && c.asked.is_none()).then(|| self.pick_row(c, key, chosen.is_some(), target, cx))
        };
        let answered = (!part.is_open_ask() && part.asks).then(|| self.answered_line(c, key, part));
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .children(question.map(|question| self.measured(c, question.into_any_element())))
            .child(shown)
            .children(send.map(|send| self.measured(c, send)))
            .children(answered.map(|answered| self.measured(c, answered)))
            .into_any_element()
    }

    /// One take: its radio and title, the way to see it larger, and its picture. A press chooses it.
    #[allow(clippy::too_many_arguments)]
    fn take_tile(&self, c: &Ctx, key: &str, part: &ArtifactPart, at: usize, take: &PartTake, on: bool, open: bool, target: bool, marks: &score::Marks, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let (title, marked) = pick_mark(&take.title);
        let scored = is_scored(part);
        let front = scored && part.is_open_ask() && self.score_front(&c.job, key, score::takes_of(part), false) == at;
        // A take that cannot be picked here is named by its title alone, so nothing reads as a pick he can make.
        let name = if scored {
            format!("Take {}", take.title)
        } else if on {
            format!("Chosen: {}", take.title)
        } else if open {
            format!("Pick {}", take.title)
        } else {
            format!("Take {}", take.title)
        };
        let radio = div()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(look.length(token::SPACE_4))
            .rounded_full()
            .border(look.length(token::BORDER_WIDTH) * 2.)
            .border_color(look.color(if on { token::ACCENT } else { token::BORDER_STRONG }))
            .when(on, |radio| radio.child(div().size(look.length(token::SPACE_2)).rounded_full().bg(look.color(token::ACCENT))));
        let expand_key = key.to_string();
        let expand = labelled(
            div()
                .id(SharedString::from(format!("expand:{key}:{at}")))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::H_CONTROL_SM))
                .rounded(look.length(token::RADIUS_MD))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tab_index(0)
                .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                .tooltip(tip(if target { "See it larger, F" } else { "See it larger" }))
                .child(glyph(look, "eye", Size::Small, look.color(token::FG_MUTED)))
                .on_key_down(|event: &KeyDownEvent, _, cx| presses_on_enter(event, cx))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.large_take(&expand_key, Some(at), cx);
                    this.focus_card_of(&expand_key, window, cx);
                })),
            Role::Button,
            format!("See {title} larger"),
        );
        // In the sheet the picture fills its tile edge to edge; in a card it stands in the tile's own padding. In the Needs you
        // card the takes stand side by side to be compared, and a press on a picture chooses its take.
        let score = scored.then(|| self.score_of(c, key, at, part, marks));
        let thumb = self.take_flat(c, key, at, take, c.asked.is_some(), score, cx).map(|picture| (if c.sheet { div().child(picture) } else { div().px(look.length(token::SPACE_3)).pb(look.length(token::SPACE_3)).child(picture) }).into_any_element());
        let mark = marked.then(|| ("(Job's pick)", look.color(token::FG_MUTED)));
        let tile = crate::to_review_form::take_tile(
            crate::to_review_form::Tile {
                key,
                at,
                title,
                whole: &take.title,
                mark,
                // A score vote's head carries Pick, at its end, while it asks; sent, the picked take's chip.
                lead: (!scored).then(|| radio.into_any_element()),
                tail: Some(if scored {
                    let shown = if part.is_open_ask() { score::PickShown::Open } else { score::PickShown::Sent };
                    div().flex_none().flex().items_center().gap(look.length(token::SPACE_1)).children(self.score_pick(c, key, at, &take.title, on, shown, cx)).child(expand).into_any_element()
                } else {
                    expand.into_any_element()
                }),
                thumb,
                on,
                front,
                open,
                focus: None,
            },
            look,
        );
        let (press_key, key_key) = (key.to_string(), key.to_string());
        // In the Needs you card Enter on the chosen take goes on to the card, which sends it.
        let sends = on && c.asked.is_some();
        let tile = if open {
            tile.on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                if !event.keystroke.modifiers.modified() && matches!(event.keystroke.key.as_str(), "enter" | "space") && !(sends && event.keystroke.key == "enter") {
                    cx.stop_propagation();
                    this.choose_take(&key_key, at, cx);
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.choose_take(&press_key, at, cx)))
        } else {
            tile
        };
        labelled(tile, if scored { Role::Group } else { Role::RadioButton }, name).into_any_element()
    }

    /// What a part's body has to stand in, in the reader or a thread card: the card's width less the part's own padding.
    fn part_room(&self, c: &Ctx) -> gpui::Pixels {
        let look = c.look;
        if c.sheet {
            return (self.sheet.get().width - look.length(token::SPACE_6) * 2. - look.length(token::BORDER_WIDTH) * 2.).max(px(1.));
        }
        let held = if c.tab { self.body_scroll.bounds().size.width } else { self.pane.unwrap_or(px(0.)) };
        let card = if held > px(0.) { (held - look.length(token::SPACE_4) * 2.).min(self.column(look)) } else { self.column(look) };
        (card - look.length(token::SPACE_4) * 2. - look.length(token::BORDER_WIDTH) * 2.).max(px(1.))
    }

    /// The tallest a picture stands in the reading column: three fifths of the pane it is read in.
    fn tall_most(&self, c: &Ctx) -> gpui::Pixels {
        if c.sheet {
            return self.sheet.get().height * super::reader_sheet::TALL_SHARE;
        }
        // In the Needs you card the thread's height is no measure: the card shrinks the thread, so a picture sized from it
        // would size the card, and so itself, again every frame. The window's height does not move with the card.
        if c.asked.is_some() && self.window_height > px(0.) {
            return self.window_height * ASKED_TALL_SHARE;
        }
        let tab = c.tab;
        let pane = if tab { self.body_scroll.bounds().size.height } else { px(0.) };
        let pane = if pane > px(0.) { pane } else { self.pane_height.unwrap_or(px(600.)) };
        pane * TALL_SHARE
    }

    /// A take's picture filling the reading column: the width of its place, the height its own shape gives, no taller than
    /// `tall_most`, and no frame round it. Where it `chooses`, a press on it chooses its take.
    #[allow(clippy::too_many_arguments)]
    fn take_flat(&self, c: &Ctx, key: &str, at: usize, take: &PartTake, chooses: bool, score: Option<Rc<crate::scene::Score>>, cx: &Context<Self>) -> Option<AnyElement> {
        let text = take.scene.as_deref()?;
        let held = format!("part:{}:{key}:{at}:{}:column", c.job, text.len());
        if let Some(score) = score {
            let picture = crate::to_review_form::scene_scored(&held, text, self.tall_most(c), c.look, c.sheet, c.asked.is_some(), score)?;
            return Some(self.score_press(c, key, at, take, &held, picture, cx));
        }
        let picture = if c.asked.is_some() {
            // Compared side by side in the Needs you card, a take fills its tile's width, a mock too.
            crate::to_review_form::scene_filling(&held, text, self.tall_most(c), c.look)?
        } else {
            self.scene_column(&held, text, self.tall_most(c), c.look, c.sheet)?
        };
        Some(self.take_press(c, key, at, take, picture, chooses, cx))
    }

    /// A take's picture made a button: a press reads it large over the app, and a press beside it still chooses the take. In the
    /// review panel, in the Needs you card and on a take drawn large the press chooses the take, as an ask never opens over the app.
    #[allow(clippy::too_many_arguments)]
    fn take_press(&self, c: &Ctx, key: &str, at: usize, take: &PartTake, picture: AnyElement, chooses: bool, cx: &Context<Self>) -> AnyElement {
        let press = key.to_string();
        let sheet = (c.sheet || chooses).then(|| c.job.to_string());
        labelled(
            div()
                .id(SharedString::from(format!("take-picture:{key}:{at}")))
                .w_full()
                .cursor_pointer()
                .child(picture)
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    match &sheet {
                        Some(job) => this.as_job(job, |this| this.choose_take(&press, at, cx)),
                        None => this.open_take(&press, at, window, cx),
                    }
                })),
            Role::Button,
            format!("Picture: {}", pick_mark(&take.title).0),
        )
        .into_any_element()
    }

    /// A scene's JSON drawn to fill its width: it stands as tall as its canvas's own shape asks, up to `tall`, and is centred
    /// where that leaves room at the sides.
    fn scene_column(&self, key: &str, text: &str, tall: gpui::Pixels, look: &Look, flat: bool) -> Option<AnyElement> {
        crate::to_review_form::scene_column(key, text, tall, look, flat)
    }

    /// One take drawn large: its title and Back over it, then its picture with the take before and the take after at its sides.
    /// The picture zooms in place: a pinch or ⌘ and the wheel, a drag, a double press, ⌘0, ⌘= and ⌘-.
    #[allow(clippy::too_many_arguments)]
    fn large_take_view(&self, c: &Ctx, key: &str, part: &ArtifactPart, takes: &[PartTake], at: usize, chosen: Option<usize>, open: bool, marks: &score::Marks, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let take = &takes[at];
        let (title, marked) = pick_mark(&take.title);
        let (prev, next) = ((at + takes.len() - 1) % takes.len(), (at + 1) % takes.len());
        let step = |to: usize, icon: &'static str, cap: &'static str, name: &'static str, before: bool| {
            let held = key.to_string();
            let button = edge_button(look, format!("large-step:{key}:{to}"), icon, format!("{}, {cap}", pick_mark(&takes[to].title).0)).on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.large_take(&held, Some(to), cx);
                this.focus_card_of(&held, window, cx);
            }));
            edge(look, before, labelled(button, Role::Button, name).into_any_element())
        };
        let back_key = key.to_string();
        let back = labelled(
            div()
                .id(SharedString::from(format!("large-back:{key}")))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::H_CONTROL_SM))
                .rounded(look.length(token::RADIUS_MD))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tooltip(tip("Back to the takes, Esc"))
                .child(glyph(look, "minimize-2", Size::Small, look.color(token::FG_MUTED)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.large_take(&back_key, None, cx);
                    this.focus_card_of(&back_key, window, cx);
                })),
            Role::Button,
            "Back",
        );
        let scored = is_scored(part);
        let on = chosen == Some(at) && !scored;
        let whole = SharedString::from(title.to_string());
        let heading = div()
            .id(SharedString::from(format!("large-title:{key}")))
            .flex_1()
            .min_w_0()
            .flex()
            .items_start()
            .gap(look.length(token::SPACE_2))
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(look.color(token::FG_DEFAULT))
            .tooltip(tip(whole.clone()))
            .when(on, |line| line.child(glyph(look, "check", Size::Small, look.color(token::ACCENT))))
            .child(div().min_w_0().line_clamp(2).child(whole))
            .when(marked, |line| line.child(div().flex_none().text_color(look.color(token::FG_MUTED)).child("(Job's pick)")));
        let shown = if part.is_open_ask() { score::PickShown::Open } else { score::PickShown::Sent };
        let tools = scored.then(|| self.score_pick(c, key, at, &take.title, marks.pick_at(takes) == Some(at), shown, cx)).flatten();
        let bar = div().flex().items_center().gap(look.length(token::SPACE_2)).child(labelled(heading, Role::Heading, title.to_string())).children(tools).child(back);
        // A press on the picture chooses the take; Send pick at the card's foot sends it.
        let held = format!("part:{}:{key}:{at}:{}:large", c.job, take.scene.as_deref().map_or(0, str::len));
        let fit = if c.asked.is_some() { crate::scene::Fit::Fill } else { crate::scene::Fit::Column };
        let score = scored.then(|| self.score_of(c, key, at, part, marks));
        let zoomed = take.scene.as_deref().and_then(|text| self.zoomed_scored(&format!("large-take:{key}"), &held, text, self.part_room(c), self.tall_most(c), fit, score.clone(), look, cx));
        let picture = match (zoomed, score) {
            (Some(zoomed), Some(_)) => Some(self.score_press(c, key, at, take, &held, zoomed, cx)),
            (Some(zoomed), None) => Some(self.take_press(c, key, at, take, zoomed, open, cx)),
            (None, score) => self.take_flat(c, key, at, take, open, score, cx),
        };
        let several = takes.len() > 1;
        let stage = div()
            .relative()
            .w_full()
            .children(picture)
            .when(several, |stage| stage.child(step(prev, "chevron-left", "\u{2190}", "Previous take", true)).child(step(next, "chevron-right", "\u{2192}", "Next take", false)));
        div().flex().flex_col().gap(look.length(token::SPACE_3)).child(bar).child(stage).into_any_element()
    }

    /// The note that goes with a pick, in a box of its own: under each vote where several ask.
    fn note_row(&self, c: &Ctx, key: &str) -> AnyElement {
        div().id(SharedString::from(format!("pick-note:{key}"))).flex().items_center().children(self.note_field(c, key)).into_any_element()
    }

    fn note_field(&self, c: &Ctx, key: &str) -> Option<AnyElement> {
        let look = c.look;
        c.state().notes.get(key).map(|input| {
            labelled(
                div()
                    .id(SharedString::from(format!("note:{key}")))
                    .flex_1()
                    .min_w_0()
                    .h(look.length(token::H_CONTROL))
                    .flex()
                    .items_center()
                    .px(look.length(token::SPACE_3))
                    .rounded(look.length(token::RADIUS_MD))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_DEFAULT))
                    .bg(look.color(token::BG_SUNKEN))
                    .text_size(look.length(token::TEXT_XS))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(Input::new(input).appearance(false).cleanable(false)),
                Role::TextInput,
                "Note on your pick",
            )
            .into_any_element()
        })
    }

    /// The note beside the pick and Send pick, which sends it: the vote's one act. In the Needs you card it is the quiz's foot
    /// row: the note grows, and the Judge, Dismiss and Send pick stand at the right with their keys in their tooltips.
    fn pick_row(&self, c: &Ctx, key: &str, ready: bool, target: bool, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let field = self.note_field(c, key);
        let send_key = key.to_string();
        let row = div().id(SharedString::from(format!("pick:{key}"))).w_full().flex().items_center().gap(look.length(token::SPACE_2)).children(field);
        // Explain asks the Job about the takes' question, as the head or the artifact's title says it.
        let explain_key = format!("takes:{key}");
        let about = c.asked.map(str::to_string).or_else(|| self.artifact_of(&c.job, c.id).map(|held| held.title.clone())).unwrap_or_default();
        let item = self.record(&c.job, cx).and_then(|record| record.waiting_for.iter().find(|one| one.artifact.as_deref() == Some(c.id))).map(|one| one.id.clone());
        let ask = self.explain_ask(explain_key.clone(), about, c.job.to_string(), item, cx);
        let explain = labelled(
            crate::card::press::pressed(super::explain::small_button(look, SharedString::from(format!("explain:{key}")), super::acts::Tone::Ghost), cx, move |this, window, cx| this.explain(ask.clone(), window, cx)),
            Role::Button,
            "Explain",
        );
        let row = if c.asked.is_some() {
            use super::acts::{button, Tone};
            let send = labelled(
                button(look, SharedString::from(format!("send-pick:{key}")), "Send pick", Tone::Primary, false, None, ready)
                    .when(ready, |button| button.tooltip(tip("Send your pick to the Job, \u{2318}\u{21b5}")).on_click(cx.listener(move |this, _, window, cx| this.send_pick(&send_key, window, cx)))),
                Role::Button,
                "Send pick",
            );
            let (ix, id) = (c.ix, c.id.to_string());
            let dismiss = labelled(
                button(look, SharedString::from(format!("dismiss:{}", c.id)), "Dismiss", Tone::Ghost, false, None, true)
                    .px(look.length(token::SPACE_2))
                    .tooltip(tip("Put it away with no answer, D"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.dismiss_parts(ix, &id, window, cx);
                    })),
                Role::Button,
                "Dismiss",
            );
            // The Judge is an act of its own, an icon with its tooltip: it sends a judge to read the takes before he picks.
            let judge = self.judge_on_parts(c.ix, c.id, c.page, look, cx).map(|judge| judge.press);
            row.child(div().flex_none().ml_auto().flex().items_center().gap(look.length(token::SPACE_1)).child(explain).children(judge).child(dismiss).child(send))
        } else {
            row.child(explain).child(labelled(
                act(look, format!("send-pick:{key}"), "Send pick", Kind::Primary, if target { "\u{2318}\u{21b5}" } else { "" }, ready)
                    .flex_none()
                    .when(ready, |button| button.tooltip(tip("Send your pick to the Job")).on_click(cx.listener(move |this, _, window, cx| this.send_pick(&send_key, window, cx)))),
                Role::Button,
                "Send pick",
            ))
        };
        let row = super::acts::gated(row, self.off_shown_to(ANSWER_PART, cx));
        match self.explain_talk(&explain_key, look, cx) {
            Some(talk) => div().w_full().flex().flex_col().gap(look.length(token::SPACE_2)).child(row).child(talk).into_any_element(),
            None => row.into_any_element(),
        }
    }

    // ---- drawing, buttons and page -----------------------------------------------------------------------------

    /// A drawing: its scene, in a sunken box. A press on it, or its eye, reads it large in the artifact's own tab, where it zooms.
    fn drawing_body(&self, c: &Ctx, key: &str, part: &ArtifactPart, scene: &str, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let held = format!("part:{}:{key}:{}", c.job, part.drawn);
        if c.tab {
            return self.drawing_large(c, key, &held, scene, cx);
        }
        let Some(drawn) = self.scene_column(&format!("{held}:column"), scene, self.tall_most(c), look, c.sheet) else { return div().into_any_element() };
        let (artifact, press) = (c.id.to_string(), key.to_string());
        let grows = !c.sheet && !c.tab;
        let name = format!("See {} larger", kind_look(part.content.kind()).1.to_lowercase());
        let eye = labelled(
            div()
                .id(SharedString::from(format!("expand:{key}")))
                .absolute()
                .top(look.length(token::SPACE_2))
                .right(look.length(token::SPACE_2))
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::H_CONTROL_SM))
                .rounded(look.length(token::RADIUS_MD))
                .bg(look.color(token::BG_RAISED).opacity(0.85))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tab_index(0)
                .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
                .tooltip(tip("See it larger"))
                .child(glyph(look, "eye", Size::Small, look.color(token::FG_MUTED)))
                .on_key_down(|event: &KeyDownEvent, _, cx| presses_on_enter(event, cx))
                .on_click(cx.listener({
                    let artifact = artifact.clone();
                    move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.open_named(&artifact, window, cx);
                    }
                })),
            Role::Button,
            name,
        );
        labelled(
            div()
                .id(SharedString::from(format!("drawing:{key}")))
                .relative()
                .w_full()
                .cursor_pointer()
                .child(drawn)
                .child(eye)
                .on_click(cx.listener(move |this, _, window, cx| {
                    // In the thread the drawing grows out of its card, as a press anywhere on the card does.
                    cx.stop_propagation();
                    if grows {
                        this.grow_drawing(&press, window, cx);
                    } else {
                        this.open_drawing(&press, window, cx);
                    }
                })),
            Role::Button,
            "Drawing",
        )
        .into_any_element()
    }

    /// The drawing read large in the artifact's tab: the width of the column, as tall as its own shape asks.
    fn drawing_large(&self, c: &Ctx, key: &str, held: &str, scene: &str, cx: &Context<Self>) -> AnyElement {
        // In the review panel one drawing zooms where it stands, the first until another is pressed; a press on another moves the
        // zoom to it, as an ask never opens over the app. Outside the panel a press reads it over the app.
        if c.sheet && self.in_place_drawing(&c.job, c.id).as_deref() == Some(key) {
            if let Some(drawn) = self.drawing_in_place(key, &format!("{held}:column"), scene, self.part_room(c), self.tall_most(c), c.look, cx) {
                return drawn;
            }
        }
        let Some(drawn) = self.scene_column(&format!("{held}:column"), scene, self.tall_most(c), c.look, c.sheet) else { return div().into_any_element() };
        let (press, sheet) = (key.to_string(), c.sheet);
        labelled(
            div().id(SharedString::from(format!("drawing:{key}"))).w_full().cursor_pointer().child(drawn).on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                if sheet {
                    this.zoom_drawing_in_place(&press, cx);
                } else {
                    this.open_drawing(&press, window, cx);
                }
            })),
            Role::Button,
            "Drawing",
        )
        .into_any_element()
    }

    /// Buttons in the Kept look: a row each, its words at the left and the button in a column of its own at the right. A
    /// pressed one reads what was sent, on the row's green edge.
    fn buttons_body(&self, c: &Ctx, key: &str, part: &ArtifactPart, actions: &[PartAction], cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let held = self.artifact_of(&c.job, c.id);
        let green = look.color(token::STATUS_COMPLETED_SUCCESS);
        let rows: Vec<AnyElement> = actions
            .iter()
            .map(|action| {
                let sent = c.state().went.get(&format!("{key}{JOIN}{}", action.id)).cloned().or_else(|| {
                    held.and_then(|one| one.presses.iter().rev().find(|press| press.action == action.id && press.revision == part.revision)).map(|press| match &press.did {
                        PressDid::Sent => format!("Sent to the Job: {}", action.label),
                        PressDid::Started { .. } => format!("{}: started a Job", action.label),
                        PressDid::Answered { .. } => format!("{}: answered its ask", action.label),
                        PressDid::Closed { .. } => format!("{}: closed in its tracker", action.label),
                    })
                });
                let (artifact, owner, pressed) = (c.id.to_string(), part.clone(), action.clone());
                let button = labelled(
                    div()
                        .id(SharedString::from(format!("press:{key}:{}", action.id)))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(look.length(token::H_CONTROL))
                        .px(look.length(token::SPACE_3))
                        .rounded(look.length(token::RADIUS_MD))
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(token::BORDER_STRONG))
                        .bg(look.color(token::BG_OVERLAY))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                        .text_color(look.color(token::FG_DEFAULT))
                        .cursor_pointer()
                        .hover(|style| style.bg(look.color(token::BG_HOVER)))
                        .tab_index(0)
                        .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                        .tooltip(tip(crate::to_review_form::act_tip(action.act)))
                        .child(SharedString::from(action.label.clone()))
                        .on_key_down(|event: &KeyDownEvent, _, cx| presses_on_enter(event, cx))
                        .on_click(cx.listener(move |this, _, window, cx| this.press_button(&artifact, &owner, &pressed, window, cx))),
                    Role::Button,
                    action.label.clone(),
                );
                let words = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_1))
                    .child(div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(action.item.clone().unwrap_or_default())))
                    .children(sent.clone().map(|said| {
                        labelled(
                            div()
                                .id(SharedString::from(format!("sent:{key}:{}", action.id)))
                                .flex()
                                .items_center()
                                .gap(look.length(token::SPACE_1))
                                .text_size(look.length(token::TEXT_2XS))
                                .line_height(look.length(token::LEADING_2XS))
                                .text_color(green)
                                .tooltip(tip("The Job has it"))
                                .child(glyph(look, "check", Size::Small, green))
                                .child(SharedString::from(said.clone())),
                            Role::Status,
                            said,
                        )
                    }));
                div()
                    .id(SharedString::from(format!("action:{key}:{}", action.id)))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_2))
                    .px(look.length(token::SPACE_3))
                    .rounded(look.length(token::RADIUS_MD))
                    .when(sent.is_some(), |row| row.bg(mixed(look, token::STATUS_COMPLETED_SUCCESS, 0.13)).border_l(look.length(token::BORDER_WIDTH) * 3.).border_color(green))
                    .child(words)
                    .child(super::acts::gated(
                        div().id(SharedString::from(format!("button-column:{key}:{}", action.id))).flex_none().w(look.length(token::SPACE_12) * 2.).flex().justify_end().child(button),
                        self.off_shown_to(PRESS, cx),
                    ))
                    .into_any_element()
            })
            .collect();
        div().flex().flex_col().gap(look.length(token::SPACE_1)).children(rows).into_any_element()
    }

    /// A page: in the review panel the live page itself, the detail's width and as tall as a picture stands there, which scrolls
    /// inside; elsewhere its first screen in a well, which a press opens in its own tab.
    /// A prototype: in the review sheet, and in the thread's first card while the sheet is shut, the scene itself, drawn as the
    /// Job's Prototype tab draws it, with its states, Open tab and Pop out; in an artifact's tab its scene's file name. The one
    /// scene stands in one place at a time, so the first card gives it up while the sheet holds it.
    fn prototype_line(&self, c: &Ctx, key: &str, prototype: &ipc::PrototypePart) -> AnyElement {
        let look = c.look;
        let scene = scene_shown(c.sheet, c.tab, self.review_open()).then(|| self.row_tabs.get(&c.job).and_then(|tabs| tabs.sheets.get(c.id))).flatten();
        if let Some((view, _)) = scene {
            // The scene draws its own frame.
            return div().id(SharedString::from(format!("prototype:{key}"))).w_full().h(self.tall_most(c)).child(view.clone()).into_any_element();
        }
        div()
            .id(SharedString::from(format!("prototype:{key}")))
            .font_family(look.font_stack(token::FONT_MONO).into_iter().next().unwrap_or_default())
            .text_size(look.length(token::TEXT_XS))
            .text_color(look.color(token::FG_MUTED))
            .child(SharedString::from(prototype.scene.clone()))
            .into_any_element()
    }

    fn page_body(&self, c: &Ctx, key: &str, part: &ArtifactPart, path: &str, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        if ipc::blocks::is_block_document(path) {
            return self.blocks_page_body(c, key, part, path, cx);
        }
        if let Some(live) = c.sheet.then(|| self.panel_page(&c.job, path, part.revision, cx)).flatten() {
            return div()
                .id(SharedString::from(format!("page:{key}")))
                .w_full()
                .h(self.tall_most(c))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(live)
                .into_any_element();
        }
        let width = self.first_screen_width(look);
        let want = PictureKey { job: c.job.to_string(), page: path.to_string(), revision: part.revision, width, dark: look.tone() == crate::look::Tone::Dark };
        let screen = match self.picture_of(&want) {
            Some(Picture::Ready(image, height)) => {
                let (image, height) = (image.clone(), *height);
                Some(well(look, height > f32::from(most(look)) - f32::from(look.length(token::SPACE_3)) * 2., gpui::img(image).w(px(width as f32)).h(px(height)).rounded(look.length(token::RADIUS_SM)).into_any_element()))
            }
            Some(Picture::Failed) => None,
            _ => Some(self.asking_picture(&want, well(look, true, shapes(look)), cx)),
        };
        // The page and the rest of its card are one press: both open where the card does.
        let artifact = c.id.to_string();
        labelled(
            div().id(SharedString::from(format!("page:{key}"))).w_full().cursor_pointer().children(screen).on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.open_card(&artifact, window, cx);
            })),
            Role::Button,
            format!("Open page {path}"),
        )
        .into_any_element()
    }
}

impl JobView {
    /// A page part written as blocks: in the sheet the page drawn from its blocks, elsewhere its kind and first words, one
    /// press with the rest of its card. It has no web page to draw or take a picture of.
    fn blocks_page_body(&self, c: &Ctx, key: &str, part: &ArtifactPart, path: &str, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        if let Some(live) = c.sheet.then(|| self.blocks_sheet_page(&c.job, path)).flatten() {
            return div()
                .id(SharedString::from(format!("page:{key}")))
                .w_full()
                .h(self.tall_most(c))
                .flex()
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(live)
                .into_any_element();
        }
        let preview = self.blocks_preview(&c.job, path, part.revision, look);
        let artifact = c.id.to_string();
        labelled(
            div().id(SharedString::from(format!("page:{key}"))).w_full().cursor_pointer().children(preview).on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.open_card(&artifact, window, cx);
            })),
            Role::Button,
            format!("Open page {path}"),
        )
        .into_any_element()
    }
}

// ---- the review sheet's ask ------------------------------------------------------------------------------------

impl JobView {
    /// The vote the review sheet answers for an artifact ask: its first takes part still asking for a pick, by key. None for an
    /// ask that is no artifact.
    pub(super) fn sheet_vote(&self, item: &Item) -> Option<String> {
        let artifact = artifact_in(item)?;
        let page = self.pages.get(item.job.as_str())?;
        let held = self.artifact_of(&item.job, artifact)?;
        held.parts.iter().find(|part| is_pick(&effective(part, &part_key(artifact, &part.id), &page.cards.parts))).map(|part| part_key(artifact, &part.id))
    }

    /// What an artifact ask reads as on the sheet: a vote where any part is takes, else a prototype, a drawing, a page or words.
    pub(super) fn artifact_ask(&self, item: &Item) -> Ask {
        let Some(held) = artifact_in(item).and_then(|artifact| self.artifact_of(&item.job, artifact)) else { return Ask::Draft };
        let any = |is: fn(&PartContent) -> bool| held.parts.iter().any(|part| is(&part.content));
        if any(|content| matches!(content, PartContent::Takes { .. })) {
            Ask::Takes
        } else if any(|content| matches!(content, PartContent::Prototype(_))) {
            Ask::Prototype
        } else if any(|content| matches!(content, PartContent::Drawing { .. })) {
            Ask::Drawing
        } else if any(|content| matches!(content, PartContent::Page { .. })) {
            Ask::Page
        } else {
            Ask::Draft
        }
    }

    /// The sheet's answer to an artifact ask: every part still asking approved, and each vote sent with the take chosen; or, with
    /// `words`, every part still asking sent back with them. False where nothing was sent: a vote with no take chosen holds the
    /// whole answer back. The parts' acts answer the shown Job, so another Job's ask is answered under `as_job`.
    pub(super) fn sheet_answer_parts(&mut self, item: &Item, words: Option<(String, ipc::AnswerExtras)>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(artifact) = artifact_in(item).map(str::to_string) else { return false };
        if self.shown.as_deref() != Some(item.job.as_str()) {
            return false;
        }
        let (Some(held), Some(page)) = (self.artifact_of(&item.job, &artifact), self.pages.get(item.job.as_str())) else { return false };
        let asking: Vec<ArtifactPart> = held.parts.iter().map(|part| effective(part, &part_key(&artifact, &part.id), &page.cards.parts)).filter(ArtifactPart::is_open_ask).collect();
        if asking.is_empty() {
            return false;
        }
        match words {
            Some((words, extras)) => {
                // What he attached goes once, with the first part sent back: the Job reads one message for each part.
                let mut extras = Some(extras);
                for part in &asking {
                    self.answer_part_with(&artifact, part, PartHow::SentBack, None, Some(words.clone()), extras.take(), window, cx);
                }
            }
            None => {
                let unchosen = asking.iter().any(|part| is_pick(part) && self.takes_of_key(&part_key(&artifact, &part.id)).is_none_or(|(_, _, chosen)| chosen.is_none()));
                if unchosen {
                    return false;
                }
                // A score vote goes first: until a take is picked, nothing else is answered yet.
                for part in asking.iter().filter(|part| is_score(part)) {
                    if !self.send_score(&part_key(&artifact, &part.id), window, cx) {
                        return false;
                    }
                }
                for part in &asking {
                    if is_pick(part) {
                        self.send_pick(&part_key(&artifact, &part.id), window, cx);
                    } else if is_words_like(part) {
                        self.answer_part(&artifact, part, PartHow::Approved, None, None, window, cx);
                    }
                }
            }
        }
        true
    }

    /// The takes of an artifact ask for the review sheet: a strip of small cards across the top, the Job's pick first, and the
    /// take he is on drawn large under it to fill the sheet (his pick on "Zoom for takes", 24 Nov: three side by side were too
    /// small to read). A press on a card, a digit, or ← and → puts that take large and, while the vote is open, chooses it; the
    /// bar's answer sends it. Fleet's sentence stands under them where it refused the last answer.
    pub(super) fn sheet_takes(&self, item: &Item, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let artifact = artifact_in(item)?;
        let job = SharedString::from(item.job.clone());
        let page = self.pages.get(&job)?;
        let held = self.artifact_of(&job, artifact)?;
        let part = held.parts.iter().map(|part| effective(part, &part_key(artifact, &part.id), &page.cards.parts)).find(is_takes)?;
        let PartContent::Takes { takes, form, .. } = &part.content else { return None };
        if takes.is_empty() {
            return None;
        }
        let key = part_key(artifact, &part.id);
        let c = Ctx { ix: super::acts::SHEET, id: artifact, job: job.clone(), page, look, tab: false, sheet: true, words: None, takes: Some(part.id.clone()), several: false, prototype: false, lone: false, asked: None };
        let open = part.is_open_ask() && *form == VoteForm::Pick;
        let picked = part.answer.as_ref().and_then(|answer| answer.take.as_deref()).and_then(|id| takes.iter().position(|one| one.id == id));
        let chosen = if open { c.state().chosen.get(&key).copied().filter(|at| *at < takes.len()) } else { picked };
        let order = sheet_order(takes);
        let shown = sheet_shown(&order, c.state().large.get(&key).copied(), chosen);
        let gap = look.length(token::SPACE_3);
        let wide = (self.part_room(&c) - gap * (order.len() as f32 - 1.)) / order.len() as f32;
        let scored = *form == VoteForm::Score;
        let marks = if scored { self.score_marks_in(&job, &key, &part) } else { score::Marks::default() };
        // A score vote's strip carries his pick's chip; Pick itself stands under the take drawn large.
        let yours = |at: usize| (marks.pick_at(takes) == Some(at)).then(|| self.score_pick(&c, &key, at, &takes[at].title, true, if part.is_open_ask() { score::PickShown::Strip } else { score::PickShown::Sent }, cx)).flatten();
        let cards: Vec<AnyElement> = order.iter().map(|at| self.sheet_take(&c, &key, *at, &takes[*at], chosen == Some(*at), *at == shown, open, wide, yours(*at), cx)).collect();
        let strip = labelled(
            div().id(SharedString::from(format!("sheet-strip:{key}"))).w_full().flex().items_stretch().gap(gap).children(cards),
            if open { Role::RadioGroup } else { Role::Group },
            item.name.clone(),
        );
        let place = order.iter().position(|at| *at == shown).unwrap_or(0);
        let large = self.sheet_large(&c, &key, &part, takes, &order, shown, place, open, &marks, cx);
        let said = c.state().said.get(&key).map(|why| refusal(look, &key, why.clone()));
        // A settled vote is read, not answered: the take he picked stands over the takes, which carry no radios.
        let settled = (!open).then_some(picked).flatten().map(|at| {
            let line = format!("Picked: {}", pick_mark(&takes[at].title).0);
            labelled(
                div()
                    .id(SharedString::from(format!("sheet-picked:{key}")))
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(SharedString::from(line.clone())),
                Role::Status,
                line,
            )
        });
        let body = div().id(SharedString::from(format!("sheet-takes:{key}"))).w_full().flex().flex_col().gap(gap).children(settled).child(strip).child(large).children(said);
        if !scored {
            return Some(body.into_any_element());
        }
        // A score vote takes its own keys while they are in its takes: ← and →, Enter and P, Tab, K and Space, and ⌘↵.
        let marked = (!part.is_open_ask()).then(|| {
            let (mark, ink, word, tipped) = stands_of(&part);
            labelled(
                div()
                    .id(SharedString::from(format!("sheet-marked:{key}")))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(ink))
                    .tooltip(tip(tipped))
                    .child(glyph(look, mark, Size::Small, look.color(ink)))
                    .child(word),
                Role::Status,
                word,
            )
        });
        let spot = page.keys.spot(&format!("score:{key}"), cx);
        let (keyed, held_job) = (key.clone(), job.to_string());
        Some(
            div()
                .id(SharedString::from(format!("sheet-score:{key}")))
                .track_focus(&spot.focus)
                .w_full()
                .flex()
                .flex_col()
                .gap(gap)
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if this.as_job(&held_job, |this| this.score_key(&keyed, event, true, window, cx)) {
                        cx.stop_propagation();
                    }
                }))
                .children(marked)
                .child(body)
                .into_any_element(),
        )
    }

    /// The take he is on, drawn as large as the sheet's width and height let it, with which of how many it is, its title and,
    /// where there are others, the keys that switch.
    #[allow(clippy::too_many_arguments)]
    fn sheet_large(&self, c: &Ctx, key: &str, part: &ArtifactPart, takes: &[PartTake], order: &[usize], at: usize, place: usize, open: bool, marks: &score::Marks, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let take = &takes[at];
        let count = order.len();
        let (title, marked) = pick_mark(&take.title);
        let held = format!("part:{}:{key}:{at}:{}:large", c.job, take.scene.as_deref().map_or(0, str::len));
        let tall = self.sheet.get().height * LARGE_SHARE;
        // It zooms in place with the one zoomer: a pinch or ⌘ and the wheel, a drag, a double press, ⌘0, ⌘= and ⌘-.
        let room = self.part_room(c) - look.length(token::SPACE_4) * 2.;
        let score = is_scored(part).then(|| self.score_of(c, key, at, part, marks));
        let picture = take.scene.as_deref().and_then(|text| {
            self.zoomed_scored(&format!("sheet-large-picture:{key}"), &held, text, room, tall, crate::scene::Fit::Column, score.clone(), look, cx).or_else(|| match score.clone() {
                Some(score) => crate::to_review_form::scene_scored(&held, text, tall, look, false, false, score),
                None => self.scene_column(&held, text, tall, look, false),
            })
        });
        // A press on a part of a score vote's take keeps it or lets it go; the keys go to the takes with it.
        let picture = match (picture, score.is_some()) {
            (Some(picture), true) => Some(self.score_press(c, key, at, take, &held, picture, cx)),
            (picture, _) => picture,
        };
        let shown = if part.is_open_ask() { score::PickShown::Open } else { score::PickShown::Sent };
        let tools = is_scored(part).then(|| self.score_pick(c, key, at, &take.title, marks.pick_at(takes) == Some(at), shown, cx)).flatten();
        // The take before and after in the strip's order, at the picture's edges, as ← and → go.
        let step = |by: usize, icon: &'static str, cap: &'static str, name: &'static str, before: bool| {
            let to = order[(place + by) % count];
            let (press_key, press_job) = (key.to_string(), c.job.to_string());
            let button = edge_button(look, format!("sheet-step:{key}:{to}"), icon, format!("{}, {cap}", pick_mark(&takes[to].title).0))
                .on_click(cx.listener(move |this, _, _, cx| this.as_job(&press_job, |this| this.sheet_view_take(&press_key, to, open, cx))));
            edge(look, before, labelled(button, Role::Button, name).into_any_element())
        };
        let well = div()
            .id(SharedString::from(format!("sheet-large:{key}")))
            .relative()
            .w_full()
            .p(look.length(token::SPACE_4))
            .flex()
            .items_center()
            .justify_center()
            .rounded(look.length(token::RADIUS_LG))
            .bg(look.color(token::SURFACE_WELL))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .children(picture)
            .when(count > 1, |well| well.child(step(count - 1, "chevron-left", "\u{2190}", "Previous take", true)).child(step(1, "chevron-right", "\u{2192}", "Next take", false)));
        let name = format!("{} of {count} \u{b7} {title}", place + 1);
        let chip = marked.then(|| self.sheet_pick_chip(look, &format!("sheet-large-pick:{key}")));
        let caption = div()
            .flex()
            .items_start()
            .gap(look.length(token::SPACE_3))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_start()
                    .gap(look.length(token::SPACE_2))
                    .child(
                        div()
                            .min_w_0()
                            .text_size(look.length(token::TEXT_SM))
                            .line_height(look.length(token::LEADING_SM))
                            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                            .text_color(look.color(token::FG_DEFAULT))
                            .child(SharedString::from(name.clone())),
                    )
                    .children(chip),
            )
            .children(tools);
        labelled(div().id(SharedString::from(format!("sheet-large-take:{key}"))).w_full().flex().flex_col().gap(look.length(token::SPACE_2)).child(well).child(caption), Role::Group, name)
            .into_any_element()
    }

    /// The chip that marks the take the Job would pick.
    fn sheet_pick_chip(&self, look: &Look, id: &str) -> AnyElement {
        labelled(
            div()
                .id(SharedString::from(id.to_string()))
                .flex_none()
                .px(look.length(token::SPACE_2))
                .rounded_full()
                .bg(look.color(token::ACCENT).opacity(0.14))
                .text_size(look.length(token::TEXT_2XS))
                .line_height(look.length(token::LEADING_XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(look.color(token::ACCENT))
                .tooltip(tip("The take the Job would pick"))
                .child("Job's pick"),
            Role::Status,
            "Job's pick",
        )
        .into_any_element()
    }

    /// One take in the strip: a small picture in a well, then its radio, its title wrapped whole and, on the Job's pick, a chip;
    /// on a score vote's pick, `yours`. The one drawn large wears the accent outline; a press puts it large and, while the vote
    /// is open, chooses it.
    #[allow(clippy::too_many_arguments)]
    fn sheet_take(&self, c: &Ctx, key: &str, at: usize, take: &PartTake, on: bool, shown: bool, open: bool, wide: gpui::Pixels, yours: Option<AnyElement>, cx: &Context<Self>) -> AnyElement {
        let look = c.look;
        let (title, marked) = pick_mark(&take.title);
        let name = match (open, on) {
            (true, true) => format!("Chosen: {title}"),
            (true, false) => format!("Pick {title}"),
            (false, true) => format!("Picked: {title}"),
            (false, false) => title.to_string(),
        };
        let radio = div()
            .flex_none()
            .mt(look.length(token::SPACE_1) / 2.)
            .flex()
            .items_center()
            .justify_center()
            .size(look.length(token::SPACE_4))
            .rounded_full()
            .border(look.length(token::BORDER_WIDTH) * 2.)
            .border_color(look.color(if on { token::ACCENT } else { token::BORDER_STRONG }))
            .when(on, |radio| radio.child(div().size(look.length(token::SPACE_2)).rounded_full().bg(look.color(token::ACCENT))));
        let chip = marked.then(|| self.sheet_pick_chip(look, &format!("sheet-take-pick:{key}:{at}")));
        let held = format!("part:{}:{key}:{at}:{}:sheet", c.job, take.scene.as_deref().map_or(0, str::len));
        let small = (wide * 0.4).min(look.length(token::SPACE_6) * 4.);
        let picture = take.scene.as_deref().and_then(|text| self.scene_column(&held, text, small, look, false));
        // Every well is one height, the picture centred in it, so the cards stand level whatever their shapes.
        let well = picture.map(|picture| {
            div()
                .m(look.length(token::SPACE_2))
                .mb_0()
                .p(look.length(token::SPACE_1))
                .h(small + look.length(token::SPACE_1) * 2.)
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .rounded(look.length(token::RADIUS_MD))
                .bg(look.color(token::SURFACE_WELL))
                .child(picture)
        });
        let head = div()
            .flex()
            .items_start()
            .gap(look.length(token::SPACE_2))
            .p(look.length(token::SPACE_2))
            .when(open, |head| head.child(radio))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(SharedString::from(title.to_string())),
            )
            .children(chip)
            .children(yours);
        let (press_key, key_key) = (key.to_string(), key.to_string());
        // A take of another Job's ask is chosen on that Job's page.
        let (press_job, key_job) = (c.job.to_string(), c.job.to_string());
        let hovered = look.color(if shown { token::ACCENT } else { token::BORDER_STRONG });
        let card = div()
            .id(SharedString::from(format!("sheet-take:{key}:{at}")))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(look.length(token::RADIUS_LG))
            .bg(look.color(token::SURFACE_CARD))
            .border(look.length(token::BORDER_WIDTH) * if shown { 2. } else { 1. })
            .border_color(look.color(if shown { token::ACCENT } else { token::BORDER_SUBTLE }))
            .when(shown, |card| card.shadow(look.shadows(token::SHADOW_CARD)))
            .children(well)
            .child(head)
            .cursor_pointer()
            .hover(move |style| style.border_color(hovered))
            .tab_index(0)
            .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                if !event.keystroke.modifiers.modified() && matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    this.as_job(&key_job, |this| this.sheet_view_take(&key_key, at, open, cx));
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.as_job(&press_job, |this| this.sheet_view_take(&press_key, at, open, cx))));
        labelled(card, if open { Role::RadioButton } else { Role::Button }, name).into_any_element()
    }

    /// Put a take large in the sheet and, while its vote is open, choose it.
    pub(super) fn sheet_view_take(&mut self, key: &str, at: usize, open: bool, cx: &mut Context<Self>) {
        if open {
            if let Some(state) = self.parts_state_mut() {
                state.chosen.insert(key.to_string(), at);
            }
        }
        self.large_take(key, Some(at), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prototype_draws_its_scene_in_the_sheet_and_in_the_first_card_while_the_sheet_is_shut() {
        assert!(super::scene_shown(true, false, true), "the sheet draws it");
        assert!(super::scene_shown(false, false, false), "the first card draws it while the sheet is shut");
        assert!(!super::scene_shown(false, false, true), "and gives it up while the sheet holds it");
        assert!(!super::scene_shown(false, true, false), "an artifact's tab names it, beside the Prototype tab");
    }

    fn part(id: &str, content: PartContent, asks: bool, state: PartState) -> ArtifactPart {
        ArtifactPart { id: id.into(), content, asks, state, revision: 1, drawn: format!("{id}-1"), added: ipc::Instant::carried("2026-11-14T10:00:00Z"), answer: None, question: None }
    }

    fn words(id: &str, asks: bool, state: PartState) -> ArtifactPart {
        part(id, PartContent::Words { text: "words".into() }, asks, state)
    }

    fn takes(state: PartState) -> ArtifactPart {
        let take = |id: &str| PartTake { id: id.into(), title: id.into(), scene: None };
        part("vote", PartContent::Takes { question: None, form: VoteForm::Pick, takes: vec![take("a"), take("b")], parts: Vec::new() }, true, state)
    }

    #[test]
    fn the_band_reads_asking_until_every_ask_is_answered_then_the_state_it_settled_in() {
        let open = [words("w", true, PartState::Open), takes(PartState::Open)];
        assert_eq!(stand_of(&open, ArtifactState::Asking), Stand::Asking);
        let one_in = [words("w", true, PartState::Approved), takes(PartState::Open)];
        assert_eq!(stand_of(&one_in, ArtifactState::Asking), Stand::Asking, "the takes still ask");
        let all_in = [words("w", true, PartState::Approved), takes(PartState::Picked)];
        assert_eq!(stand_of(&all_in, ArtifactState::Asking), Stand::Approved, "his answers settle it before Fleet's list says so");
        assert_eq!(stand_of(&all_in, ArtifactState::Approved), Stand::Approved);
        let sent_back = [words("w", true, PartState::SentBack), takes(PartState::Picked)];
        assert_eq!(stand_of(&sent_back, ArtifactState::Asking), Stand::SentBack);
        assert_eq!(stand_of(&all_in, ArtifactState::Dismissed), Stand::Dismissed, "a state Fleet settled stands as it is");
    }

    #[test]
    fn a_vote_he_dismissed_asks_no_more_though_its_takes_are_still_open() {
        let open = [takes(PartState::Open)];
        assert_eq!(stand_of(&open, ArtifactState::Dismissed), Stand::Dismissed, "Fleet keeps the parts open and reads the artifact Dismissed");
    }

    #[test]
    fn a_part_he_dismissed_reads_dismissed_and_settles_nothing() {
        let gone = [takes(PartState::Dismissed)];
        assert_eq!(tag_of(&gone[0]), ("Dismissed".to_string(), Some(token::STATUS_KILLED)), "tagged as his dismissal, never the amber ask");
        assert_eq!(stand_of(&gone, ArtifactState::Asking), Stand::Reading, "a dismissed part is no answer, so it settles nothing");
        assert_eq!(stand_of(&gone, ArtifactState::Dismissed), Stand::Dismissed);
    }

    #[test]
    fn the_strip_puts_the_jobs_pick_first_and_arrows_walk_it_wrapping() {
        let take = |title: &str| PartTake { id: title.into(), title: title.into(), scene: None };
        let takes = [take("A"), take("B (Job's pick)"), take("C")];
        let order = sheet_order(&takes);
        assert_eq!(order, [1, 0, 2], "the Job's pick leads, the rest keep their order");
        assert_eq!(sheet_shown(&order, None, None), 1, "with nothing chosen the pick is drawn large");
        assert_eq!(sheet_shown(&order, None, Some(2)), 2, "the chosen take is drawn large");
        assert_eq!(sheet_shown(&order, Some(0), Some(2)), 0, "the one he put large stands over the chosen");
        assert_eq!(sheet_shown(&order, Some(9), None), 1, "a place past the end falls back to the first");
        assert_eq!(sheet_step(&order, 1, 1), 0);
        assert_eq!(sheet_step(&order, 2, 1), 1, "→ from the last wraps to the first");
        assert_eq!(sheet_step(&order, 1, -1), 2, "← from the first wraps to the last");
    }

    #[test]
    fn a_part_that_only_informs_never_holds_the_band_asking() {
        let parts = [words("w", false, PartState::Open), part("flow", PartContent::Drawing { scene: "{}".into() }, false, PartState::Open)];
        assert_eq!(stand_of(&parts, ArtifactState::Reading), Stand::Reading);
    }

    #[test]
    fn his_answer_reads_on_the_revision_he_answered_and_not_on_one_the_job_drew_since() {
        let mut state = PartsState::default();
        let held = words("w", true, PartState::Open);
        state.sent.insert(part_key("a", "w"), (held.drawn.clone(), PartState::Approved, PartAnswer::default()));
        assert_eq!(effective(&held, &part_key("a", "w"), &state).state, PartState::Approved);
        let redrawn = ArtifactPart { drawn: "w-2".into(), ..held.clone() };
        assert_eq!(effective(&redrawn, &part_key("a", "w"), &state).state, PartState::Open, "the Job put it again: it asks again");
        let answered = ArtifactPart { state: PartState::SentBack, ..held };
        assert_eq!(effective(&answered, &part_key("a", "w"), &state).state, PartState::SentBack, "Fleet's own answer wins");
    }

    #[test]
    fn a_key_chooses_the_take_it_names_and_none_past_the_last() {
        assert_eq!(take_of_key("1", 3), Some(0));
        assert_eq!(take_of_key("3", 3), Some(2));
        assert_eq!(take_of_key("4", 3), None);
        assert_eq!(take_of_key("0", 3), None);
        assert_eq!(take_of_key("a", 3), None);
        assert_eq!(take_of_key("1", 0), None, "a card with no takes asking has nothing to choose");
    }

    #[test]
    fn the_jobs_pick_is_the_words_it_wrote_in_the_title() {
        assert_eq!(pick_mark("B Rail (Job's pick)"), ("B Rail", true));
        assert_eq!(pick_mark("A Bar"), ("A Bar", false));
    }

    #[test]
    fn takes_stand_one_a_row_until_each_would_be_five_hundred_and_twenty_wide_side_by_side() {
        let gap = 12.;
        assert_eq!(across_in(700., gap, SIDE_BY_SIDE, 3), 1, "a column of seven hundred has no room for two");
        assert_eq!(across_in(1051., gap, SIDE_BY_SIDE, 3), 1, "one short of two takes of 520 and the gap between");
        assert_eq!(across_in(1052., gap, SIDE_BY_SIDE, 3), 2);
        assert_eq!(across_in(1600., gap, SIDE_BY_SIDE, 3), 3);
        assert_eq!(across_in(2600., gap, SIDE_BY_SIDE, 2), 2, "never more across than there are takes");
        assert_eq!(across_in(1600., gap, SIDE_BY_SIDE, 4), 2, "four stand two and two");
        assert_eq!(across_in(1052., gap, SIDE_BY_SIDE, 4), 2);
        assert_eq!(across_in(700., gap, SIDE_BY_SIDE, 4), 1);
    }

    #[test]
    fn in_the_needs_you_card_takes_stand_two_or_three_across_and_one_fills_a_narrow_card() {
        let gap = 12.;
        assert_eq!(across_in(700., gap, SIDE_BY_SIDE_ASKED, 3), 2, "a card of seven hundred holds two side by side");
        assert_eq!(across_in(1000., gap, SIDE_BY_SIDE_ASKED, 3), 3);
        assert_eq!(across_in(600., gap, SIDE_BY_SIDE_ASKED, 3), 1, "too narrow for two: a take fills the width");
    }

    #[test]
    fn the_footer_names_what_still_asks_and_says_too_once_something_was_answered() {
        let open = [words("w", true, PartState::Open), takes(PartState::Open)];
        assert_eq!(settles_line(&open).as_deref(), Some("Settles when the words and the takes are answered"));
        let one_in = [words("w", true, PartState::Approved), takes(PartState::Open)];
        assert_eq!(settles_line(&one_in).as_deref(), Some("Settles when the takes are answered too"));
        let done = [words("w", true, PartState::Approved), takes(PartState::Picked)];
        assert_eq!(settles_line(&done), None);
        let lone = [words("w", true, PartState::Open), words("n", false, PartState::Open)];
        assert_eq!(settles_line(&lone), None, "one ask says nothing the head does not");
    }

    #[test]
    fn a_part_is_tagged_as_it_informs_asks_or_acts() {
        assert_eq!(Tag::of(&words("w", false, PartState::Open)), Tag::Informs);
        assert_eq!(Tag::of(&words("w", true, PartState::Open)), Tag::Asks);
        assert_eq!(Tag::of(&words("w", true, PartState::Approved)), Tag::Asked, "answered, it is no longer the amber ask");
        assert_eq!(Tag::of(&part("b", PartContent::Buttons { actions: Vec::new() }, false, PartState::Open)), Tag::Acts);
        assert_eq!([Tag::Informs, Tag::Asks, Tag::Acts].map(Tag::word), ["Informs", "Asks you", "Acts"]);
    }

    #[test]
    fn an_answered_part_tags_how_it_stands_and_never_asks_you() {
        let answered = crate::mock_parts::artifact(true);
        let tags: Vec<(String, String)> = answered.parts.iter().filter(|part| part.asks).map(|part| (part.id.clone(), tag_of(part).0)).collect();
        assert_eq!(tags, [("intro".to_string(), "Approved".to_string()), ("bar".to_string(), "Picked B \u{b7} Rail".to_string()), ("flow".to_string(), "Approved".to_string())]);
        assert!(answered.parts.iter().all(|part| tag_of(part).0 != "Asks you"), "no answered part is still the amber ask");
        let (_, green) = tag_of(&answered.parts[0]);
        assert_eq!(green, Some(token::STATUS_COMPLETED_SUCCESS), "approved in the one-line answer's green");
        assert_eq!(tag_of(&words("w", true, PartState::SentBack)), ("Sent back".to_string(), Some(token::STATUS_REJECTED)));
        assert_eq!(tag_of(&words("w", true, PartState::Open)), ("Asks you".to_string(), None), "one still asking keeps its amber tag");
    }

    #[test]
    fn approve_answers_words_and_never_takes() {
        assert!(is_words_like(&words("w", true, PartState::Open)));
        assert!(!is_words_like(&words("w", false, PartState::Open)), "words that only inform have nothing to answer");
        assert!(!is_words_like(&takes(PartState::Open)), "takes are a vote: Fleet refuses an Approve on them");
        assert!(is_pick(&takes(PartState::Open)));
        assert!(!is_pick(&takes(PartState::Picked)));
    }

    #[test]
    fn a_part_is_kept_under_its_artifact_and_its_own_id() {
        let key = part_key("sketch:Step bar", "bar");
        assert_eq!(split_key(&key), Some(("sketch:Step bar", "bar")));
        assert_ne!(part_key("a", "b/c"), part_key("a/b", "c"));
    }

    use super::super::parts_fold::{drawn, drawn_like, folds_job, redraw};
    use crate::mock_parts::JOB;

    fn held_part(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext, artifact: &str, part: &str) -> ArtifactPart {
        view.read_with(cx, |view, _| view.artifact_of(JOB, artifact).and_then(|one| one.parts.iter().find(|held| held.id == part)).cloned().expect("the artifact holds the part"))
    }

    #[gpui::test]
    fn long_words_on_the_thread_card_open_whole_with_read_more_and_cut_back_with_show_less(cx: &mut gpui::TestAppContext) {
        let (view, cx) = folds_job(cx, |_| {});
        assert!(!drawn(cx, gpui::Role::Button, "Read more"), "short words stand whole with no Read more");
        view.update(cx, |view, cx| {
            let part = view.artifact_mut(JOB, "draft:Commit words").and_then(|one| one.parts.first_mut()).expect("the card holds its words");
            part.content = PartContent::Words { text: (1..=14).map(|line| format!("Line {line} of a long reply.")).collect::<Vec<_>>().join("\n\n") };
            view.parts_changed("draft:Commit words", cx);
        });
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Button, "Read more"), "long words are cut and say so");
        let key = part_key("draft:Commit words", "commit");
        view.update(cx, |view, cx| view.flip_whole_words(&key, cx));
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Button, "Show less"), "opened, the words stand whole");
        assert!(!drawn(cx, gpui::Role::Button, "Read more"));
        view.update(cx, |view, cx| view.flip_whole_words(&key, cx));
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Button, "Read more"), "Show less cuts them back");
    }

    /// 30 Nov: on a draft, "Words", "Asks you" and its footer line were noise the card's head already says.
    #[gpui::test]
    fn a_draft_of_one_part_draws_no_kind_or_tag_and_keeps_copy_and_the_judge(cx: &mut gpui::TestAppContext) {
        let (view, cx) = folds_job(cx, |_| {});
        assert!(drawn(cx, gpui::Role::Button, "Copy"), "its words still carry Copy");
        assert!(!drawn(cx, gpui::Role::Heading, "Words"), "no kind caption");
        assert!(!drawn(cx, gpui::Role::Label, "Asks you"), "no tag");
        // 30 Nov: the card lost the Judge the draft card it replaced had.
        assert!(drawn(cx, gpui::Role::Button, "Judge"), "its foot carries the Judge");
        let judged = view.read_with(cx, |view, _| view.pages.get(JOB).is_some_and(|page| page.cards.judgeable.borrow().contains_key("draft:Commit words")));
        assert!(judged, "the Judge reads the draft");
    }

    #[gpui::test]
    fn copy_on_words_puts_them_on_the_clipboard_and_reads_copied_for_a_moment(cx: &mut gpui::TestAppContext) {
        let (view, cx) = folds_job(cx, |_| {});
        assert!(drawn(cx, gpui::Role::Button, "Copy"), "words carry Copy");
        assert!(!drawn(cx, gpui::Role::Button, "Copied"));
        let key = part_key("draft:Commit words", "commit");
        view.update(cx, |view, cx| view.copy_words(JOB, &key, cx));
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Button, "Copied"), "the press says it took");
        let text = match held_part(&view, cx, "draft:Commit words", "commit").content {
            PartContent::Words { text } => text,
            _ => unreachable!("the commit part is words"),
        };
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()), Some(text), "the markdown as written");
        cx.executor().advance_clock(COPIED_FOR);
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Button, "Copy"), "and goes back to Copy");
        assert!(!drawn(cx, gpui::Role::Button, "Copied"));
    }

    #[gpui::test]
    fn approve_folds_the_card_to_one_line_with_its_state_word_and_open(cx: &mut gpui::TestAppContext) {
        let (view, cx) = folds_job(cx, |_| {});
        assert!(!drawn(cx, gpui::Role::Status, "Commit words: Approved"), "asking, the card stands whole");
        let part = held_part(&view, cx, "draft:Commit words", "commit");
        view.update_in(cx, |view, window, cx| view.answer_part("draft:Commit words", &part, PartHow::Approved, None, None, window, cx));
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Status, "Commit words: Approved"));
        assert!(drawn(cx, gpui::Role::Article, "Artifact: Commit words, Revision 1"));
        assert!(drawn(cx, gpui::Role::Button, "Open"), "Open is on the line");
    }

    #[gpui::test]
    fn send_back_folds_the_card_with_his_note_and_the_job_drawing_it_again_is_a_new_card(cx: &mut gpui::TestAppContext) {
        let (view, cx) = folds_job(cx, |_| {});
        let part = held_part(&view, cx, "draft:Page title", "title");
        view.update_in(cx, |view, window, cx| view.answer_part("draft:Page title", &part, PartHow::SentBack, None, Some("Name it for the question.".into()), window, cx));
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Status, "Page title: Sent back"), "revision 1 stands as one line");
        assert!(view.read_with(cx, |view, cx| view.asking_item(JOB, "draft:Page title", cx).is_some()), "the Job's next drawing asks again");
        // While it asks, revision 2 is a line in the thread: the Needs you card over the box is where it is answered.
        assert!(!drawn(cx, gpui::Role::Article, "Artifact: Page title, Revision 2"), "revision 2 is no card in the thread while it asks");
        view.read_with(cx, |view, cx| {
            let verdict = view.verdict_kept(JOB, "draft:Page title", 1, cx).expect("his words were kept under revision 1");
            assert_eq!(verdict.note.as_deref(), Some("Name it for the question."));
        });
    }

    #[gpui::test]
    fn send_pick_folds_the_card_naming_the_take(cx: &mut gpui::TestAppContext) {
        let (view, cx) = folds_job(cx, |_| {});
        let key = part_key("sketch:Rollout order", "order");
        view.update_in(cx, |view, _, cx| view.choose_take(&key, 1, cx));
        view.update_in(cx, |view, window, cx| view.send_pick(&key, window, cx));
        redraw(cx);
        let mut said = drawn_like(cx, gpui::Role::Status, "Rollout order: Picked");
        said.dedup();
        assert_eq!(said, ["Rollout order: Picked B \u{b7} Votes first"], "the fold names the take he picked");
    }

    #[gpui::test]
    fn a_vote_is_picked_on_the_needs_you_card_and_leaves_the_sheet(cx: &mut gpui::TestAppContext) {
        // The Job put the vote first, so the Needs you card over the box holds it, titled by the Job's words for it.
        let (view, cx) = folds_job(cx, |jobs| {
            let job = jobs.iter_mut().find(|job| job.id.as_str() == JOB).expect("the Job");
            let wire = br#"{"id":"agent-rollout","text":"Pick the rollout order","since":"2026-11-14T10:05:00Z","source":"agent","artifact":"sketch:Rollout order","order":1,"why":"The rollout waits on your pick"}"#;
            job.waiting_for.insert(0, ipc::decode::<ipc::WaitingItem>("vote item", wire).expect("the vote item decodes"));
        });
        let held = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.artifact_items(JOB, None).iter().any(|one| one.artifact.as_deref() == Some("sketch:Rollout order")));
        assert!(held(&view, cx), "the sheet holds the vote while it waits");
        let card = labelled_bounds(cx, gpui::Role::Article, "Takes: Pick the rollout order");
        // The take's head, where its radio stands: the picture under it opens the take larger.
        let take = labelled_in(cx, gpui::Role::RadioButton, "Pick B", card);
        cx.simulate_click(take.origin + gpui::point(px(16.), px(16.)), gpui::Modifiers::none());
        redraw(cx);
        let card = labelled_bounds(cx, gpui::Role::Article, "Takes: Pick the rollout order");
        let send = labelled_in(cx, gpui::Role::Button, "Send pick", card);
        cx.simulate_click(send.center(), gpui::Modifiers::none());
        redraw(cx);
        assert!(!view.read_with(cx, |view, _| view.review_open()), "it answers in place, with no sheet");
        let mut said = drawn_like(cx, gpui::Role::Status, "Rollout order: Picked");
        said.dedup();
        assert_eq!(said, ["Rollout order: Picked B \u{b7} Votes first"], "the card folds naming the take he picked");
        assert!(!held(&view, cx), "picked on its card, the vote leaves the sheet");
    }

    /// The bounds of the first `role` whose name starts `prefix`.
    fn labelled_bounds(cx: &mut gpui::VisualTestContext, role: gpui::Role, prefix: &str) -> gpui::Bounds<gpui::Pixels> {
        cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().find(|one| one.role == role && one.name.starts_with(prefix)).map(|one| one.bounds))
            .unwrap_or_else(|| panic!("{prefix} was not drawn"))
    }

    /// The bounds of the `role` whose name starts `prefix`, drawn inside `card`.
    fn labelled_in(cx: &mut gpui::VisualTestContext, role: gpui::Role, prefix: &str, card: gpui::Bounds<gpui::Pixels>) -> gpui::Bounds<gpui::Pixels> {
        cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().filter(|one| one.role == role && one.name.starts_with(prefix)).map(|one| one.bounds).find(|one| card.contains(&one.center()))
        })
        .unwrap_or_else(|| panic!("{prefix} was not drawn in its card"))
    }

    #[gpui::test]
    fn dismiss_folds_the_card_reading_dismissed(cx: &mut gpui::TestAppContext) {
        let (view, cx) = folds_job(cx, |_| {});
        let ix = view.read_with(cx, |view, _| view.parts_ix("sketch:Step flow")).expect("the card has a place");
        view.update_in(cx, |view, window, cx| view.dismiss_parts(ix, "sketch:Step flow", window, cx));
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Status, "Step flow: Dismissed"));
    }

    #[gpui::test]
    fn a_refusal_unfolds_the_card_and_keeps_fleets_sentence(cx: &mut gpui::TestAppContext) {
        let (view, cx) = folds_job(cx, |_| {});
        // Sent back with no note: the mock Fleet refuses it, as Fleet does.
        let part = held_part(&view, cx, "draft:Commit words", "commit");
        view.update_in(cx, |view, window, cx| view.answer_part("draft:Commit words", &part, PartHow::SentBack, None, None, window, cx));
        redraw(cx);
        assert!(!drawn(cx, gpui::Role::Status, "Commit words: Sent back"), "the card stands whole again");
        view.read_with(cx, |view, _| {
            let page = view.pages.get(JOB).expect("the page");
            assert!(page.cards.parts.said.get(&part_key("draft:Commit words", "commit")).is_some_and(|why| why.contains("note")), "Fleet's own sentence stands on the part");
        });
    }
}
