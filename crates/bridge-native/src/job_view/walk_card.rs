//! The viewer card of a native walk, pinned at the end of its Job's thread after the builds to try (the owner's pick, 30 Nov 2026).
//!
//! A walk Fleet built from the Job's branch waits on him as one card: a head band with the Walk chip, its title, where it stands and
//! a fold; the Job's line on it; one short picture of the step in view, with "1 of 6" and ‹ › on its bottom right and the step's words
//! in one line under it; and a foot: Open walk and Ask for changes on the left, and on the right a quiet Skip and Ship it as the pick, whose
//! caret opens a menu of Ship it and Approve and preview. Folded it is one line. A walk with takes has Open walk alone, since
//! he picks a take in its window. The pictures are the ones Fleet took by playing the walk headless once the build was Ready
//! (`WalkBuild::shots`); with none, as while it builds, the card is its head, the Job's line and the foot.
//!
//! **Ask for changes** sends the Job his note and folds the card to one line: a pencil, Changes asked, his note, the time and a
//! chevron that opens the card again. His message draws that line where the thread keeps it, so it stays there as the Job shows the
//! walk again, and the new card stands below it.
//!
//! **Where the walk stands is [`read_of`]**, one pure function: a walk whose build carries his notes is held, at the build he walked, until the Job
//! shows it again; any other stands as its build does. The card, its row in Needs you and the chips all read it, so they never disagree.
//!
//! **Skip** sends the Job `Skipped: <address>`: the walk ends with no answer, leaves Needs you, and the Job is told he skipped it.
//!
//! **Keys.** Tab reaches the card. ← and → step the picture, Enter is Open walk, ↑ folds the card and ↓ opens it again; the same keys
//! work from any button on it, and leave the keys typed in its Ask for changes box to the box. A press on the walk's row in Needs you brings the thread to the card and opens it.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use chrono::{DateTime, Local};
use gpui::{div, img, prelude::*, AnyElement, Context, Focusable, FontWeight, KeyDownEvent, ObjectFit, Role, SharedString, Window};
use ipc::{SessionRow, SessionVoice, ThreadItem, WalkBuild, WalkBuildState, WalkShot};

use super::acts::Mode;
use super::dock::filled;
use super::row_tabs::is_native;
use super::rows::{glyph, tip, Size};
use super::walks_tab::{same_walk, spinning, walks_in, Stand, Walked};
use super::{Extra, JobView, Page};
use crate::labels::labelled;
use crate::look::{token, Look, Token};
use crate::card::card_frame;
use crate::card::kind::WALK_KIND;
use crate::card::press::{chip, kind_chip, press, pressed, Weight};
use crate::job_parts::glyphs::RichTip;

/// Where a walk stands, as the card and its row say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Read {
    /// His notes reached the Job: Fleet holds the walk at the build he walked until the Job shows it again.
    Held,
    /// Fleet is building the walk from the Job's branch.
    Building,
    /// Built, and he has sent no notes on it.
    Ready,
    /// The build failed: the Job was told, and he was not.
    Failed,
}

/// Where a walk stands, from its build alone, in this order: held for his notes, a build under way, a failed one, then a built walk.
/// A walk with no build, as a row written before builds, stands as Ready.
pub(super) fn read_of(build: Option<&WalkBuild>) -> Read {
    let Some(build) = build else { return Read::Ready };
    match (build.state, build.noted.as_ref()) {
        (_, Some(_)) => Read::Held,
        (WalkBuildState::Building, None) => Read::Building,
        (WalkBuildState::Failed, None) => Read::Failed,
        (WalkBuildState::Ready, None) => Read::Ready,
    }
}

impl Read {
    /// The state chip's word.
    pub(super) fn word(self) -> &'static str {
        match self {
            Read::Held => "Changes asked",
            Read::Building => "Building",
            Read::Ready => "Ready",
            Read::Failed => "Not ready",
        }
    }

    /// What the chip's tooltip says.
    fn tip(self) -> &'static str {
        match self {
            Read::Held => "The Job has your notes. The walk comes back when the Job shows it again",
            Read::Building => "Fleet is building this walk from the Job's branch",
            Read::Ready => "The walk is built and waits on you",
            Read::Failed => "The build failed and the Job was told",
        }
    }

    /// The words of the walk's row in Needs you.
    pub(super) fn said(self) -> &'static str {
        match self {
            Read::Held => "Changes asked",
            Read::Building => "Not ready to walk yet",
            Read::Ready => "Waiting for you to walk",
            Read::Failed => "Not ready",
        }
    }

    /// The line under the head that says what his notes came to, where he sent notes.
    fn line(self, noted: Option<&ipc::WalkNoted>, now: DateTime<Local>) -> Option<String> {
        match self {
            Read::Held => noted.map(|noted| format!("The Job has your notes from {}", minute(noted.at.as_str(), now))),
            _ => None,
        }
    }

    /// The chip's words and the fill under them.
    fn hue(self) -> (Token, Token) {
        match self {
            Read::Building => (token::STATUS_RUNNING, token::STATUS_RUNNING_BG),
            Read::Ready => (token::STATUS_AWAITING_REVIEW, token::STATUS_AWAITING_REVIEW_BG),
            Read::Held => (token::FG_MUTED, token::BG_HOVER),
            Read::Failed => (token::FG_SUBTLE, token::BG_HOVER),
        }
    }

    /// Whether the mark turns: Fleet is building the walk for him.
    fn works(self) -> bool {
        matches!(self, Read::Building)
    }

    /// Whether Approve and Ship it take a press: a built walk he has sent no notes on.
    fn answers(self) -> bool {
        matches!(self, Read::Ready)
    }
}

/// When his notes reached the Job, to the minute, in the clock he set: the time alone where it is today.
fn minute(at: &str, now: DateTime<Local>) -> String {
    let Ok(then) = DateTime::parse_from_rfc3339(at) else { return at.to_string() };
    let format = crate::settings::time::held();
    crate::settings::time::stamp_of(then.with_timezone(&Local), ipc::time_format::TimeFormat { seconds: false, ..format }, now)
}

/// What Ask for changes sends the Job, which the thread keeps as his message: the walk's address, then his note.
const ASKED: &str = "Changes asked on the walk ";

fn asked_text(url: &str, note: &str) -> String {
    format!("{ASKED}{url}:\n\n{note}")
}

/// What Skip sends the Job: the line, then the walk's address. Fleet reads it in `crates/fleet/src/session_host/walking.rs`, whose
/// prefix must match this one.
const SKIPPED: &str = "Skipped: ";

fn skipped_text(url: &str) -> String {
    format!("{SKIPPED}{url}")
}

/// The walk and his note, where his words are an Ask for changes sent from a walk's card.
pub(super) fn asked_of(text: &str) -> Option<(&str, &str)> {
    let (url, note) = text.strip_prefix(ASKED)?.split_once(":\n")?;
    (!url.is_empty() && !url.contains(char::is_whitespace)).then(|| (url, note.trim()))
}

/// What a press on the card's answers sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Approve,
    Ship,
    Skip,
}

/// His Ask for changes on a walk: his note, and when he sent it.
#[derive(Clone, Debug, PartialEq)]
struct Asked {
    note: String,
    at: String,
    /// The thread holds his message, which draws the line in its place.
    kept: bool,
}

/// His Ask for changes on the walk at `url` since the walk was last shown: none once the Job shows it again.
fn asked_since_shown<'a>(rows: impl Iterator<Item = &'a SessionRow>, url: &str) -> Option<Asked> {
    let mut asked = None;
    for row in rows {
        match row {
            SessionRow::Window { url: shown, .. } if same_walk(shown, url) => asked = None,
            SessionRow::Message { at, from: SessionVoice::You, text, .. } => {
                if let Some((_, note)) = asked_of(text).filter(|(on, _)| same_walk(on, url)) {
                    asked = Some(Asked { note: note.to_string(), at: at.as_str().to_string(), kept: true });
                }
            }
            _ => {}
        }
    }
    asked
}

/// The row that last showed the walk at `url`.
fn last_shown<'a>(rows: impl Iterator<Item = &'a SessionRow>, url: &str) -> Option<String> {
    rows.filter_map(|row| match row {
        SessionRow::Window { id, url: shown, .. } if same_walk(shown, url) => Some(id.clone()),
        _ => None,
    })
    .last()
}

/// Every row a thread holds, in order, the calls' and a Fleet turn's among them, none copied.
pub(super) fn rows_of(items: &[ThreadItem]) -> impl Iterator<Item = &SessionRow> + Clone {
    items.iter().flat_map(|item| match item {
        ThreadItem::Row { row } => std::slice::from_ref(row).iter(),
        ThreadItem::Calls { rows, .. } => rows.iter(),
        ThreadItem::FleetTurn { rows, .. } => rows.iter(),
        _ => [].iter(),
    })
}

/// Whether the walk stands as a card: a native one that waits on him and did not fail to build.
fn stands(walk: &Walked) -> bool {
    walk.stand == Stand::Waits && is_native(&walk.url) && read_of(walk.build.as_ref()) != Read::Failed
}

/// What the card of a walk draws, so a change in any of it measures the card again.
fn signature(walk: &Walked, asked: bool) -> String {
    let shots = walk.build.as_ref().map_or(0, |build| build.shots.len());
    format!("{:?}|{shots}|{}|{}|{asked}", read_of(walk.build.as_ref()), walk.brief.is_some(), walk.takes)
}

/// The cards the thread ends in, one for each walk that stands, in the order they were shown.
pub(super) fn cards(items: &[ThreadItem]) -> Vec<Extra> {
    let rows = rows_of(items);
    walks_in(rows.clone()).into_iter().filter(stands).map(|walk| Extra::Walk(walk.url.clone(), signature(&walk, asked_since_shown(rows.clone(), &walk.url).is_some()))).collect()
}

/// What the cards remember, by the walk's address.
#[derive(Default)]
pub(super) struct State {
    /// The step each walk's picture shows.
    step: HashMap<String, usize>,
    /// The walks whose card he folded to one line.
    folded: HashSet<String>,
    /// The walks he opened again after the card folded itself, as it does once he has sent the Job words on the walk.
    unfolded: HashSet<String>,
    /// What he sent from the card, so it asks once.
    sent: HashMap<String, &'static str>,
    /// His Ask for changes from the card, until the thread holds his message: the line stands for the card meanwhile.
    asking: HashMap<String, Pending>,
}

/// An Ask for changes Fleet took and the thread does not hold yet: his note, when, and the row that showed the walk then, so a
/// walk shown again since is not taken for the one he asked on.
struct Pending {
    note: String,
    at: String,
    shown: Option<String>,
}

/// The key the card's focus and Fleet's refusal are kept under.
fn card_key(url: &str) -> String {
    format!("walk-card:{url}")
}

/// A picture of the walk, drawn to fill its box, from the copy of the size `folder` holds beside it where the build
/// made one (`walk::check::SMALL`, `VIEW`): every picture drawn stays in memory while the app runs.
fn picture(shot: &WalkShot, folder: &str) -> gpui::Img {
    let whole = PathBuf::from(&shot.picture);
    let sized = whole.parent().zip(whole.file_name()).map(|(dir, name)| dir.join(folder).join(name)).filter(|path| path.is_file());
    img(sized.unwrap_or(whole)).size_full().object_fit(ObjectFit::Contain)
}

/// The chip that says where the walk stands: its words on their fill, with a turning mark while it is worked on.
fn state_chip(read: Read, key: &str, look: &Look) -> AnyElement {
    let (ink, ground) = (look.color(read.hue().0), look.color(read.hue().1));
    let mark = read.works().then(|| spinning(glyph(look, "loader-circle", Size::Small, ink), key, look));
    let chip = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .h(look.length(token::H_BADGE))
        .px(look.length(token::SPACE_2))
        .rounded_full()
        .bg(ground)
        .text_color(ink)
        .text_size(look.length(token::TEXT_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .children(mark)
        .child(read.word());
    labelled(div().id(SharedString::from(format!("walk-state:{key}"))).flex_none().tooltip(tip(read.tip())).child(chip), Role::Status, read.word()).into_any_element()
}

impl JobView {
    /// The walk at `url` as the shown Job's thread holds it.
    fn walk_held(&self, url: &str, cx: &gpui::App) -> Option<Walked> {
        let held = self.thread(self.shown.as_deref()?, cx)?;
        walks_in(rows_of(&held.items)).into_iter().find(|walk| walk.url == url)
    }

    /// Whether the thread draws a card for the walk at `url`: its row in Needs you stands in for the walk, and the band over the box
    /// leaves it out.
    pub(super) fn walk_card_stands(&self, id: &str, url: &str) -> bool {
        self.pages.get(id).is_some_and(|page| page.extras.iter().any(|extra| matches!(extra, Extra::Walk(at, _) if at == url)))
    }

    /// Where the card stands among the thread's elements, as the list counts them.
    fn walk_at(page: &Page, url: &str) -> Option<usize> {
        page.extras.iter().position(|extra| matches!(extra, Extra::Walk(at, _) if at == url)).map(|at| page.items + at)
    }

    /// The step in view, held to the steps the walk has.
    fn walk_step_of(&self, url: &str, page: &Page, steps: usize) -> usize {
        page.cards.walks.step.get(url).copied().unwrap_or(0).min(steps.saturating_sub(1))
    }

    /// Show step `to` of the walk, held to its first and last.
    fn walk_show(&mut self, url: &str, to: isize, cx: &mut Context<Self>) {
        let steps = self.walk_held(url, cx).and_then(|walk| walk.build).map_or(0, |build| build.shots.len());
        let Some(page) = self.shown.clone().and_then(|job| self.pages.get_mut(&job)) else { return };
        if steps == 0 {
            return;
        }
        let to = to.clamp(0, steps as isize - 1) as usize;
        if page.cards.walks.step.insert(url.to_string(), to).unwrap_or(0) != to {
            crate::ui_sounds::moved();
        }
        cx.notify();
    }

    /// Step the picture by `by`.
    fn walk_move(&mut self, url: &str, by: isize, cx: &mut Context<Self>) {
        let at = self.shown.as_ref().and_then(|job| self.pages.get(job)).map_or(0, |page| page.cards.walks.step.get(url).copied().unwrap_or(0));
        self.walk_show(url, at as isize + by, cx);
    }

    /// Fold the card to its line, or open it again. The card measures again, as its height changed.
    /// The step the card shows, opened full size over the window: ← and → move through every step, Esc closes it.
    fn walk_enlarged(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(walk) = self.walk_held(url, cx) else { return };
        let shots = walk.build.as_ref().map(|build| build.shots.clone()).unwrap_or_default();
        let Some(page) = self.shown.as_ref().and_then(|job| self.pages.get(job)) else { return };
        let at = self.walk_step_of(url, page, shots.len());
        let ring: Vec<(String, String)> = shots
            .iter()
            .enumerate()
            .map(|(n, shot)| (if shot.say.is_empty() { format!("Step {} of {}", n + 1, shots.len()) } else { format!("Step {} of {}: {}", n + 1, shots.len(), shot.say) }, shot.picture.clone()))
            .collect();
        if ring.is_empty() {
            return;
        }
        let hue = crate::look::ActiveLook::look(&**cx).color(token::OPERATOR);
        crate::option_pictures::enlarge_files(&card_key(url), &ring, at, hue, window, cx);
    }

    /// His Ask for changes on the walk at `url` since it was last shown: the thread's message, else the one Fleet took that the
    /// thread does not hold yet.
    fn walk_asked(&self, url: &str, page: &Page, cx: &gpui::App) -> Option<Asked> {
        let held = self.thread(self.shown.as_deref()?, cx)?;
        if let Some(asked) = asked_since_shown(rows_of(&held.items), url) {
            return Some(asked);
        }
        let pending = page.cards.walks.asking.get(url)?;
        (last_shown(rows_of(&held.items), url) == pending.shown).then(|| Asked { note: pending.note.clone(), at: pending.at.clone(), kept: false })
    }

    /// Whether his keys are in the card's Ask for changes box, so the card's own keys leave them to it.
    fn walk_note_typing(&self, url: &str, window: &Window, cx: &gpui::App) -> bool {
        self.shown
            .as_ref()
            .and_then(|job| self.pages.get(job))
            .and_then(|page| page.cards.boxes.get(&format!("{}:{:?}", card_key(url), Mode::Note)))
            .is_some_and(|area| area.read(cx).focus_handle(cx).contains_focused(window, cx))
    }

    fn walk_fold(&mut self, url: &str, fold: bool, cx: &mut Context<Self>) {
        let asked = self.shown.as_ref().and_then(|job| self.pages.get(job)).is_some_and(|page| self.walk_asked(url, page, cx).is_some());
        let Some(page) = self.shown.clone().and_then(|job| self.pages.get_mut(&job)) else { return };
        let changed = if fold {
            let opened = page.cards.walks.unfolded.remove(url);
            // A card he asked changes on folds back to his line, so the walk shown again opens whole.
            if asked { opened } else { page.cards.walks.folded.insert(url.to_string()) }
        } else {
            page.cards.walks.unfolded.insert(url.to_string());
            page.cards.walks.folded.remove(url)
        };
        if changed {
            if let Some(at) = Self::walk_at(page, url) {
                page.remeasure(at);
            }
            cx.notify();
        }
    }

    /// A press on the walk's row in Needs you: the card opens if it was folded, the thread scrolls to it and it takes the keys.
    pub(super) fn go_to_walk(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.shown.clone().and_then(|job| self.pages.get_mut(&job)) else { return };
        let Some(at) = Self::walk_at(page, url) else { return };
        page.cards.walks.folded.remove(url);
        page.cards.walks.unfolded.insert(url.to_string());
        page.remeasure(at);
        page.list.scroll_to(gpui::ListOffset { item_ix: page.entry(at), offset_in_item: gpui::px(0.) });
        if let Some(spot) = page.keys.spot_of(&card_key(url)) {
            window.focus(&spot.focus, cx);
        }
        cx.notify();
    }

    /// Approve, Ship it or Skip: the Job is sent the line the walk's own bar sends, which Fleet reads as it reads that one. Skip sends
    /// `Skipped:`, which ends the walk with no answer.
    fn walk_verdict(&mut self, url: &str, verdict: Verdict, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        if self.pages.get(&job).is_some_and(|page| page.cards.walks.sent.contains_key(url)) {
            return;
        }
        let (text, said) = match verdict {
            Verdict::Ship => (crate::walk::fleet::shipped(url, None), "Ship it"),
            Verdict::Approve => (crate::walk::fleet::approved(url, None), "Approve"),
            Verdict::Skip => (skipped_text(url), "Skip"),
        };
        let key = card_key(url);
        if let Some(page) = self.pages.get_mut(&job) {
            page.cards.said.remove(&key);
        }
        let held = url.to_string();
        self.send_to_job(job.to_string(), text, key, window, cx, move |this, _, cx| {
            if let Some(page) = this.shown.clone().and_then(|job| this.pages.get_mut(&job)) {
                page.cards.walks.sent.insert(held.clone(), said);
                if let Some(at) = Self::walk_at(page, &held) {
                    page.remeasure(at);
                }
            }
            cx.notify();
        });
    }

    /// Ask for changes opens a note under the card: what should change, with Cancel and Send.
    fn walk_ask(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.shown.as_ref().and_then(|job| self.pages.get(job)).and_then(|page| Self::walk_at(page, url)) else { return };
        self.open_note(at, &card_key(url), "What should change?", window, cx);
    }

    fn walk_ask_shut(&mut self, url: &str, cx: &mut Context<Self>) {
        let Some(at) = self.shown.as_ref().and_then(|job| self.pages.get(job)).and_then(|page| Self::walk_at(page, url)) else { return };
        self.close_box(at, &card_key(url), cx);
    }

    /// Send the Job what should change in the walk, as a message that names the walk, and fold the card to his line.
    fn walk_ask_send(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let key = card_key(url);
        let words = self.typed_in(&key, Mode::Note, cx).trim().to_string();
        if words.is_empty() || self.pages.get(&job).is_some_and(|page| page.cards.walks.sent.contains_key(url)) {
            return;
        }
        let text = asked_text(url, &words);
        let shown = self.thread(&job, cx).and_then(|held| last_shown(rows_of(&held.items), url));
        if let Some(page) = self.pages.get_mut(&job) {
            page.cards.said.remove(&key);
        }
        let held = url.to_string();
        self.send_to_job(job.to_string(), text, key.clone(), window, cx, move |this, _, cx| {
            let at = this.shown.as_ref().and_then(|job| this.pages.get(job)).and_then(|page| Self::walk_at(page, &held));
            if let Some(at) = at {
                this.close_box(at, &key, cx);
            }
            if let Some(page) = this.shown.clone().and_then(|job| this.pages.get_mut(&job)) {
                let at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
                page.cards.walks.asking.insert(held.clone(), Pending { note: words, at, shown });
                page.cards.walks.unfolded.remove(&held);
                page.cards.walks.folded.remove(&held);
                if let Some(at) = Self::walk_at(page, &held) {
                    page.remeasure(at);
                }
            }
            cx.notify();
        });
    }

    /// The viewer card of the walk at `url`, drawn at the thread's end. None where the walk no longer stands.
    pub(super) fn walk_card(&self, url: &str, page: &Page, look: &Look, now: DateTime<Local>, cx: &Context<Self>) -> Option<AnyElement> {
        let walk = self.walk_held(url, cx).filter(stands)?;
        let read = read_of(walk.build.as_ref());
        let build = walk.build.as_ref();
        let shots: &[WalkShot] = build.map_or(&[], |build| build.shots.as_slice());
        let state = &page.cards.walks;
        let sent = state.sent.get(url).copied();
        // His Ask for changes folds the card to his line: the line his message draws in the thread, or the card's own until it comes.
        let asked = self.walk_asked(url, page, cx);
        let asked_line = match asked.as_ref().filter(|_| !state.unfolded.contains(url)) {
            Some(asked) if asked.kept => return None,
            Some(asked) => Some(asked.clone()),
            None => None,
        };
        // Once he has sent the Job words on the walk, or the Job is changing it for his notes, the card folds itself to its line.
        let settled = sent.is_some() || read == Read::Held;
        let folded = state.folded.contains(url) || (settled && !state.unfolded.contains(url));
        let spot = page.keys.spot(&card_key(url), cx);
        let may_answer = read.answers() && !walk.takes && sent.is_none() && asked.is_none();
        let key = url.to_string();

        let fold_button = {
            let (said, icon) = if folded { (format!("Unfold {}", walk.title), "chevron-down") } else { (format!("Fold {}", walk.title), "chevron-up") };
            let target = key.clone();
            labelled(
                pressed(
                    div()
                        .id(SharedString::from(format!("walk-fold:{key}")))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(look.length(token::H_CONTROL_SM))
                        .rounded(look.length(token::RADIUS_MD))
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(gpui::transparent_black())
                        .cursor_pointer()
                        .hover(|style| style.bg(look.color(token::BG_HOVER)))
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                        .tooltip(tip(if folded { "Open the card" } else { "Fold the card to one line" }))
                        .child(glyph(look, icon, Size::Small, look.color(token::FG_MUTED))),
                    cx,
                    move |this, _, cx| this.walk_fold(&target, !folded, cx),
                ),
                Role::Button,
                said,
            )
        };

        let title = walk.title.clone();
        let button = |id: &str, label: &'static str, weight: Weight, why: &'static str, on: bool, act: Box<dyn Fn(&mut JobView, &mut Window, &mut Context<JobView>)>| {
            let base = press(SharedString::from(format!("{id}:{key}")), label.into(), None, None, weight, look).tooltip(tip(why));
            let base = if on { pressed(base, cx, act) } else { base.opacity(0.45).cursor_default().tab_stop(false) };
            labelled(base, Role::Button, format!("{label} {title}")).into_any_element()
        };
        let ship_it = |url: &str| {
            let target = url.to_string();
            button("walk-ship", "Ship it", Weight::Pick, "Lands the change without previewing it in the app", may_answer, Box::new(move |this, window, cx| this.walk_verdict(&target, Verdict::Ship, window, cx)))
        };

        let frame = card_frame(&card_key(url), look).track_focus(&spot.focus).on_key_down(cx.listener({
            let key = key.clone();
            move |this, event: &KeyDownEvent, window, cx| {
                // Keys typed in the Ask for changes box are its words: a space there must not open the step full size.
                if event.keystroke.modifiers.modified() || this.walk_note_typing(&key, window, cx) {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "left" => this.walk_move(&key, -1, cx),
                    "right" => this.walk_move(&key, 1, cx),
                    "up" => this.walk_fold(&key, true, cx),
                    "down" => this.walk_fold(&key, false, cx),
                    "enter" => this.open_walk(&key, false, window, cx),
                    "space" => this.walk_enlarged(&key, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }
        }));
        let name = format!("Walk: {}, {}", walk.title, read.word());

        if let Some(asked) = asked_line {
            let line = self.asked_line(&key, url, &walk.title, &asked.note, &asked.at, true, look, now, cx);
            return Some(labelled(frame.child(line), Role::Article, format!("Walk: {}, Changes asked", walk.title)).into_any_element());
        }

        if folded {
            let first = shots.first().map(|shot| div().flex_none().w(look.length(token::SPACE_12) - look.length(token::SPACE_2)).h(look.length(token::SPACE_6) + look.length(token::SPACE_2)).rounded(look.length(token::RADIUS_SM)).overflow_hidden().bg(look.color(token::BG_SUNKEN)).child(picture(shot, crate::walk::check::SMALL)));
            let steps = (!shots.is_empty()).then(|| div().flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(format!("{} steps", shots.len()))));
            let ship = (!walk.takes && read.answers() && sent.is_none()).then(|| ship_it(url));
            let sent_chip = sent.map(|said| div().flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(format!("{said} sent"))));
            let line = div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_3))
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_2))
                .bg(look.color(token::OPERATOR_FAINT))
                .child(kind_chip(WALK_KIND, look))
                .children(first)
                .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_BASE)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(SharedString::from(walk.title.clone())))
                .children(steps)
                .child(state_chip(read, url, look))
                .children(sent_chip)
                .children(ship)
                .child(fold_button);
            return Some(labelled(frame.child(line), Role::Article, name).into_any_element());
        }

        // The Operator card's head band, in one row: a narrow thread cuts the title short before it moves the state or the fold down.
        let head = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .bg(look.color(token::OPERATOR_FAINT))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::OPERATOR_EDGE))
            .child(kind_chip(WALK_KIND, look))
            .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_LG)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(SharedString::from(walk.title.clone())))
            .child(state_chip(read, url, look))
            .child(fold_button);
        let brief = walk.brief.clone().map(|brief| div().px(look.length(token::SPACE_4)).pt(look.length(token::SPACE_3)).text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(brief)));
        let (ink, _) = read.hue();
        let said = read
            .line(build.and_then(|build| build.noted.as_ref()), now)
            .or_else(|| asked.as_ref().map(|asked| format!("Changes asked at {}", minute(&asked.at, now))))
            .or_else(|| sent.map(|said| format!("{said} sent to the Job")));
        let said = said.map(|said| {
            labelled(
                div().id(SharedString::from(format!("walk-line:{key}"))).px(look.length(token::SPACE_4)).pt(look.length(token::SPACE_2)).text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(ink)).child(SharedString::from(said.clone())),
                Role::Status,
                said,
            )
        });
        let refused = page.cards.said.get(&card_key(url)).cloned().map(|why| {
            labelled(
                div().id(SharedString::from(format!("walk-refused:{key}"))).px(look.length(token::SPACE_4)).pt(look.length(token::SPACE_2)).text_size(look.length(token::TEXT_XS)).text_color(look.color(token::STATUS_COMPLETED_FAILED)).child(why.clone()),
                Role::Alert,
                why,
            )
        });

        let at = self.walk_step_of(url, page, shots.len());
        let view = shots.get(at).map(|shot| {
            let arrow = |icon: &'static str, by: isize, on: bool| {
                let said = format!("{} step of {}", if by < 0 { "Previous" } else { "Next" }, walk.title);
                let target = key.clone();
                let button = div()
                    .id(SharedString::from(format!("walk-{}:{key}", if by < 0 { "previous" } else { "next" })))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(look.length(token::H_CONTROL_SM))
                    .rounded_full()
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(gpui::transparent_black())
                    .child(glyph(look, icon, Size::Small, look.color(token::FG_DEFAULT)));
                let button = if on {
                    // The arrows stand on the picture, whose own press opens it full size: a press on one stops here.
                    pressed(
                        button.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))).focusable().tab_stop(true).focus_visible(|style| style.border_color(look.color(token::ACCENT))),
                        cx,
                        move |this, _, cx| {
                            cx.stop_propagation();
                            this.walk_move(&target, by, cx);
                        },
                    )
                } else {
                    button.opacity(0.35)
                };
                labelled(button.tooltip(tip(if by < 0 { "Previous step" } else { "Next step" })), Role::Button, said)
            };
            let place = format!("{} of {}", at + 1, shots.len());
            let place = div()
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .pl(look.length(token::SPACE_3))
                .pr(look.length(token::SPACE_1))
                .py(look.length(token::SPACE_1))
                .rounded_full()
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_STRONG))
                .bg(look.color(token::BG_RAISED))
                .shadow(look.shadows(token::SHADOW_CARD))
                .child(labelled(
                    div().id(SharedString::from(format!("walk-place:{key}"))).flex_none().text_size(look.length(token::TEXT_XS)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(place.clone())),
                    Role::Label,
                    place,
                ))
                .child(arrow("chevron-left", -1, at > 0))
                .child(arrow("chevron-right", 1, at + 1 < shots.len()));
            // The step's words stand on the picture's bottom left in one line, beside its place: the picture is short, and the walk's
            // screens are wider than it is tall, so both sit in the room a picture leaves at its sides.
            let said = if shot.say.is_empty() { format!("Step {} of {}", at + 1, shots.len()) } else { format!("Step {} of {}: {}", at + 1, shots.len(), shot.say) };
            let words = (!shot.say.is_empty()).then(|| {
                labelled(
                    div()
                        .id(SharedString::from(format!("walk-step:{key}")))
                        .min_w_0()
                        .truncate()
                        .px(look.length(token::SPACE_2))
                        .py(look.length(token::SPACE_1))
                        .rounded(look.length(token::RADIUS_MD))
                        .bg(look.color(token::BG_RAISED))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .text_color(look.color(token::FG_DEFAULT))
                        .tooltip(tip(shot.say.clone()))
                        .child(SharedString::from(shot.say.clone())),
                    Role::Status,
                    said.clone(),
                )
            });
            let target = key.clone();
            let shown = div()
                .id(SharedString::from(format!("walk-shown:{key}")))
                .relative()
                .w_full()
                .h(look.length(token::SPACE_12) * 2.5)
                .cursor_pointer()
                .tooltip(tip("Full size"))
                .on_click(cx.listener(move |this, _, window, cx| this.walk_enlarged(&target, window, cx)))
                .rounded(look.length(token::RADIUS_LG))
                .overflow_hidden()
                .bg(look.color(token::BG_SUNKEN))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(picture(shot, crate::walk::check::VIEW))
                .child(
                    div()
                        .absolute()
                        .left(look.length(token::SPACE_2))
                        .right(look.length(token::SPACE_2))
                        .bottom(look.length(token::SPACE_2))
                        .flex()
                        .items_end()
                        .justify_between()
                        .gap(look.length(token::SPACE_2))
                        .children(words.map(|words| div().min_w_0().flex().child(words)))
                        .child(div().flex_1())
                        .child(place),
                );
            let shown = labelled(shown, Role::Button, format!("Full size of {}", walk.title));
            div().flex().flex_col().px(look.length(token::SPACE_4)).pt(look.length(token::SPACE_3)).child(shown)
        });

        // The foot keeps one row: where it was last drawn too narrow for its four buttons with their words, Open walk and Ask for
        // changes draw their glyphs alone, and their tooltips name them. A width that crosses the line draws once more.
        let measure = page.keys.spot(&format!("walk-foot:{url}"), cx).bounds;
        let roomy = look.length(token::SPACE_12) * 10.;
        let drawn = measure.get().size.width;
        let words = drawn == gpui::px(0.) || drawn >= roomy;
        let alone = |base: gpui::Stateful<gpui::Div>| base.gap(gpui::px(0.)).px(look.length(token::SPACE_2));
        let open = {
            let target = key.clone();
            let building = read == Read::Building;
            let does = if building { "Opens once built" } else { "Opens the walk in its own window" };
            let base = press(SharedString::from(format!("walk-open:{key}")), if words { "Open walk".into() } else { SharedString::default() }, Some("eye"), None, Weight::Plain, look);
            let base = if words { base.tooltip(tip(does)) } else { alone(base).tooltip(RichTip::new("eye", "Open walk", format!("{does}.")).build()) };
            let base = pressed(if building { base.opacity(0.6) } else { base }, cx, move |this, window, cx| this.open_walk(&target, false, window, cx));
            labelled(base, Role::Button, if building { format!("Open walk {}, opens once built", walk.title) } else { format!("Open walk {}", walk.title) }).into_any_element()
        };
        let asking = page.cards.boxes.contains_key(&format!("{}:{:?}", card_key(url), Mode::Note));
        let ask = (!walk.takes).then(|| {
            let target = url.to_string();
            let (does, on) = ("Sends it back to the Job with what should change", may_answer && !asking);
            let act = move |this: &mut JobView, window: &mut Window, cx: &mut Context<JobView>| this.walk_ask(&target, window, cx);
            if words {
                return button("walk-ask", "Ask for changes", Weight::Plain, does, on, Box::new(act));
            }
            let base = alone(press(SharedString::from(format!("walk-ask:{key}")), SharedString::default(), Some("pencil"), None, Weight::Plain, look)).tooltip(RichTip::new("pencil", "Ask for changes", format!("{does}.")).build());
            let base = if on { pressed(base, cx, act) } else { base.opacity(0.45).cursor_default().tab_stop(false) };
            labelled(base, Role::Button, format!("Ask for changes {}", walk.title)).into_any_element()
        });
        let skip = (!walk.takes).then(|| {
            let target = url.to_string();
            button("walk-skip", "Skip", Weight::Bare, "Ends the walk without an answer. The Job is told you skipped it", may_answer, Box::new(move |this, window, cx| this.walk_verdict(&target, Verdict::Skip, window, cx)))
        });
        let ship = (!walk.takes).then(|| self.ship_split(url, &walk.title, may_answer, page, look, cx));
        let note = asking.then(|| {
            let blank = self.typed_in(&card_key(url), Mode::Note, cx).trim().is_empty();
            let (cancel, send) = (url.to_string(), url.to_string());
            page.keys.commit(&card_key(url), Some(std::rc::Rc::new({
                let send = send.clone();
                move |this: &mut JobView, window: &mut Window, cx: &mut Context<JobView>| this.walk_ask_send(&send, window, cx)
            })));
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_4))
                .pt(look.length(token::SPACE_3))
                .child(div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_MUTED)).child("What should change?"))
                .children(self.box_of(&card_key(url), Mode::Note, "What should change?", look, cx))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(look.length(token::SPACE_2))
                        .child(button("walk-ask-cancel", "Cancel", Weight::Plain, "Keep the walk as it is", true, Box::new(move |this, _, cx| this.walk_ask_shut(&cancel, cx))))
                        .child(button("walk-ask-send", "Send", Weight::Pick, "Send it back with this note", !blank, Box::new(move |this, window, cx| this.walk_ask_send(&send, window, cx)))),
                )
        });
        let foot = div()
            .relative()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .mt(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .border_t(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(
                gpui::canvas(
                    move |bounds, window, _| {
                        if (bounds.size.width >= roomy) != words {
                            window.request_animation_frame();
                        }
                        measure.set(bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(open)
            .children(ask)
            .child(div().flex_1())
            .children(skip)
            .children(ship);

        Some(labelled(frame.child(head).children(brief).children(said).children(refused).children(view.filter(|_| !asking)).children(note).child(foot), Role::Article, name).into_any_element())
    }

    /// Ship it as the pick, with a caret that opens a menu of Ship it and Approve and preview: one control in two parts, as the walk bar's
    /// Send notes is. Both parts are off together while the walk takes no answer.
    fn ship_split(&self, url: &str, title: &str, on: bool, page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (ship, menu) = (url.to_string(), url.to_string());
        let ring = look.edge(token::FOCUS_RING).map_or(look.color(token::ACCENT), |(_, colour)| colour);
        let measure = page.keys.spot(&format!("walk-split:{url}"), cx).bounds;
        let main = press(SharedString::from(format!("walk-ship:{url}")), "Ship it".into(), None, None, Weight::Pick, look).tooltip(tip("Lands the change without previewing it in the app")).rounded_r(gpui::px(0.));
        let main = if on { pressed(main, cx, move |this, window, cx| this.walk_verdict(&ship, Verdict::Ship, window, cx)) } else { main.cursor_default().tab_stop(false) };
        let caret = div()
            .id(SharedString::from(format!("walk-ship-menu:{url}")))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(look.length(token::H_CONTROL_LG))
            .rounded_r(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::OPERATOR))
            .bg(look.color(token::OPERATOR))
            .child(glyph(look, "chevron-down", Size::Small, look.color(token::FG_INVERSE)))
            .tooltip(tip("More ways to answer"));
        let caret = if on {
            pressed(caret.cursor_pointer().hover(|style| style.opacity(0.9)).focusable().tab_stop(true).focus_visible(move |style| style.border_color(ring)), cx, move |this, window, cx| this.open_ship_menu(&menu, window, cx))
        } else {
            caret.cursor_default().tab_stop(false)
        };
        div()
            .relative()
            .flex_none()
            .flex()
            .gap(look.length(token::BORDER_WIDTH))
            .when(!on, |split| split.opacity(0.45))
            .child(gpui::canvas(move |bounds, _, _| measure.set(bounds), |_, _, _, _| {}).absolute().size_full())
            .child(labelled(main, Role::Button, format!("Ship it {title}")))
            .child(labelled(caret, Role::Button, format!("More ways to answer {title}")))
            .into_any_element()
    }

    /// The menu under Ship it's caret: Ship it, and Approve and preview.
    fn open_ship_menu(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        use crate::dropdown::{Dropdown, Entry, Picked};
        let Some(page) = self.shown.as_ref().and_then(|job| self.pages.get(job)) else { return };
        let bounds = page.keys.spot(&format!("walk-split:{url}"), cx).bounds.get();
        let entries = vec![
            Entry::Item { id: "ship", label: "Ship it".into(), icon: Some("rocket"), danger: false, key: None, off: None },
            Entry::Item { id: "approve", label: "Approve and preview".into(), icon: Some("eye"), danger: false, key: None, off: None },
        ];
        let at = gpui::point(bounds.origin.x + bounds.size.width, bounds.origin.y + bounds.size.height + crate::look::ActiveLook::look(&**cx).length(token::SPACE_1));
        let back = window.focused(cx);
        let menu = cx.new(|cx| {
            Dropdown::new("Answer the walk", entries, at, gpui::Anchor::TopRight, true, cx)
                .tipped("ship", "Lands the change without previewing it in the app")
                .tipped("approve", "Previews it in the app before landing it")
        });
        let target = url.to_string();
        let again = back.clone();
        let picked = cx.subscribe_in(&menu, window, move |this, _, picked: &Picked, window, cx| {
            let Picked::Entry { id, .. } = picked;
            this.tabs_menu = None;
            if let Some(back) = again.as_ref() {
                window.focus(back, cx);
            }
            this.walk_verdict(&target, if *id == "approve" { Verdict::Approve } else { Verdict::Ship }, window, cx);
        });
        let dismissed = cx.subscribe_in(&menu, window, move |this, _, _: &gpui::DismissEvent, window, cx| {
            this.tabs_menu = None;
            if let Some(back) = back.as_ref() {
                window.focus(back, cx);
            }
            cx.notify();
        });
        let keys = gpui::Focusable::focus_handle(menu.read(cx), cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.tabs_menu = Some(super::tabs::AddMenu { menu, _subs: vec![picked, dismissed] });
        cx.notify();
    }

    /// His Ask for changes as one line: the pencil, the Changes asked chip, his note cut to the line, the time, and where the walk's
    /// card still stands, the chevron that opens it again.
    #[allow(clippy::too_many_arguments)]
    fn asked_line(&self, key: &str, url: &str, title: &str, note: &str, at: &str, opens: bool, look: &Look, now: DateTime<Local>, cx: &Context<Self>) -> gpui::Div {
        let (ink, ground) = (look.color(token::STATUS_AWAITING_REVIEW), look.color(token::STATUS_AWAITING_REVIEW_BG));
        let mark = labelled(div().id(SharedString::from(format!("walk-asked-mark:{key}"))).flex_none().flex().tooltip(tip("Changes asked")).child(glyph(look, "pencil", Size::Small, ink)), Role::Image, "Changes asked");
        let note_said = note.lines().find(|line| !line.trim().is_empty()).unwrap_or_default().trim().to_string();
        let words = labelled(
            div()
                .id(SharedString::from(format!("walk-asked-note:{key}")))
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(look.length(token::TEXT_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .tooltip(tip(note.to_string()))
                .child(SharedString::from(note_said)),
            Role::Label,
            note.to_string(),
        );
        let time = div().flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(minute(at, now)));
        let open = opens.then(|| {
            let target = url.to_string();
            labelled(
                pressed(
                    div()
                        .id(SharedString::from(format!("walk-asked-open:{key}")))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(look.length(token::H_CONTROL_SM))
                        .rounded(look.length(token::RADIUS_MD))
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(gpui::transparent_black())
                        .cursor_pointer()
                        .hover(|style| style.bg(look.color(token::BG_HOVER)))
                        .focusable()
                        .tab_stop(true)
                        .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                        .tooltip(tip("Open the card"))
                        .child(glyph(look, "chevron-down", Size::Small, look.color(token::FG_MUTED))),
                    cx,
                    move |this, window, cx| this.go_to_walk(&target, window, cx),
                ),
                Role::Button,
                format!("Unfold {title}"),
            )
        });
        div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_2))
            .child(mark)
            .child(chip("Changes asked", ink, ground, look))
            .child(words)
            .child(time)
            .children(open)
    }

    /// His Ask for changes where the thread keeps it, as his line: it stays there once the Job shows the walk again, and the new
    /// card stands below it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn walk_asked_row(&self, id: &str, url: &str, note: &str, at: &ipc::Instant, look: &Look, now: DateTime<Local>, cx: &Context<Self>) -> AnyElement {
        let title = self.walk_held(url, cx).map_or_else(|| "a walk".to_string(), |walk| walk.title);
        let opens = self.shown.as_ref().is_some_and(|job| self.walk_card_stands(job, url));
        let line = self.asked_line(id, url, &title, note, at.as_str(), opens, look, now, cx);
        labelled(card_frame(&format!("walk-asked:{id}"), look).child(line), Role::Article, format!("Walk: {title}, Changes asked")).into_any_element()
    }

    /// The walk's row in Needs you, which stands in for it where the thread holds its card: the Walk chip, where it stands in words,
    /// and the state chip. A press brings the thread to the card.
    pub(super) fn walk_needs_row(&self, url: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let walk = self.walk_held(url, cx)?;
        let read = read_of(walk.build.as_ref());
        let target = url.to_string();
        let said = read.said();
        let ink = if read.answers() { look.color(token::FG_DEFAULT) } else { look.color(token::FG_MUTED) };
        let row = filled(look, div().id(SharedString::from(format!("walk-needs:{url}"))))
            .tab_index(0)
            .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
            .tooltip(tip(walk.title.clone()))
            .child(kind_chip(WALK_KIND, look))
            .child(div().flex_1().min_w_0().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(ink).child(said))
            .child(state_chip(read, &format!("needs:{url}"), look))
            .on_click(cx.listener(move |this, _, window, cx| this.go_to_walk(&target, window, cx)));
        Some(labelled(row, Role::Button, format!("Go to walk {}, {}", walk.title, read.word())).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::super::parts_fold::{drawn, redraw, rooted_job};
    use super::*;
    use gpui::{px, size, Bounds, Modifiers, Pixels, VisualTestContext};

    const STRIP: &str = "armada://walk/stripMarks";
    const NOTE: &str = "make it bigger";

    fn bounds(cx: &mut VisualTestContext, role: Role, name: &str) -> Bounds<Pixels> {
        cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds))
            .unwrap_or_else(|| panic!("{name} was not drawn"))
    }

    fn press_named(cx: &mut VisualTestContext, role: Role, name: &str) {
        let at = bounds(cx, role, name).center();
        cx.simulate_click(at, Modifiers::none());
        redraw(cx);
    }

    /// The walk-builds Job with the Strip marks card in view, his note typed in its Ask for changes box key by key, and sent.
    fn asked(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &mut VisualTestContext) {
        let (view, cx) = rooted_job(cx, "walk-builds", "tool-edit", size(px(1440.), px(1400.)), |_| {});
        cx.update(|window, cx| view.update(cx, |view, cx| view.go_to_walk(STRIP, window, cx)));
        redraw(cx);
        press_named(cx, Role::Button, "Ask for changes Strip marks");
        cx.simulate_keystrokes("m a k e space i t space b i g g e r");
        redraw(cx);
        let typed = view.update(cx, |view, cx| view.typed_in(&card_key(STRIP), Mode::Note, cx));
        assert_eq!(typed, NOTE, "a space typed in the box is a space in his note, and opens no picture");
        press_named(cx, Role::Button, "Send Strip marks");
        (view, cx)
    }

    /// A build carrying his notes is held, whatever its state or whether the Job is still changing it.
    #[test]
    fn a_build_with_his_notes_is_held_in_every_state() {
        let build = |state: &str, changing: bool, noted: bool| {
            let noted = if noted { format!(r#","noted":{{"at":"2026-11-15T14:02:00Z","on":"3f9c2ab","changing":{changing}}}"#) } else { String::new() };
            let wire = format!(r#"{{"state":"{state}","commit":"1a2b3c4","at":"2026-11-15T14:26:00Z"{noted}}}"#);
            ipc::decode::<WalkBuild>("walk build", wire.as_bytes()).expect("the build decodes")
        };
        for state in ["building", "ready", "failed"] {
            for changing in [true, false] {
                assert_eq!(read_of(Some(&build(state, changing, true))), Read::Held, "{state}, changing {changing}");
            }
        }
        assert_eq!(read_of(Some(&build("ready", false, false))), Read::Ready);
        assert_eq!(read_of(Some(&build("building", false, false))), Read::Building);
        assert_eq!(read_of(Some(&build("failed", false, false))), Read::Failed);
        assert!(!Read::Held.works() && !Read::Held.answers(), "a held walk turns nothing and answers nothing");
    }

    /// The arrow stands on the large picture: a press on it moves to the next step and leaves the picture where it is, so the
    /// presses after it reach the card and not a full-size view laid over the window.
    #[gpui::test]
    fn the_next_step_arrow_moves_the_step_and_opens_no_full_size(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "walk-builds", "tool-edit", size(px(1440.), px(1400.)), |_| {});
        cx.update(|window, cx| view.update(cx, |view, cx| view.go_to_walk(STRIP, window, cx)));
        redraw(cx);
        press_named(cx, Role::Button, "Next step of Strip marks");
        assert!(drawn(cx, Role::Status, "Step 2 of 6: Press a Job that is building"), "the arrow moves to the next step");
        let full = cx.update(|window, cx| crate::option_pictures::over(window, cx).is_some());
        assert!(!full, "a press on the arrow opens no full-size view");
    }

    /// The walk-builds Job with the Strip marks card in view.
    fn strip_card(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &mut VisualTestContext) {
        let (view, cx) = rooted_job(cx, "walk-builds", "tool-edit", size(px(1440.), px(1400.)), |_| {});
        cx.update(|window, cx| view.update(cx, |view, cx| view.go_to_walk(STRIP, window, cx)));
        redraw(cx);
        (view, cx)
    }

    fn sent_lines(view: &gpui::Entity<JobView>, cx: &mut VisualTestContext) -> Vec<String> {
        view.read_with(cx, |view, _| view.mock_posted.iter().filter(|(path, _)| path == "/sessions/message").map(|(_, body)| body.clone()).collect())
    }

    /// The card is one short picture with its place and arrows on it, and no strip of thumbnails; with the Job's line on it, all of it
    /// stands well under the height a thread with Needs you open leaves it.
    #[gpui::test]
    fn the_card_holds_one_short_picture_with_no_strip_and_stands_under_the_height_a_thread_leaves(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = strip_card(cx);
        assert!(!drawn(cx, Role::List, "Steps"), "no strip of thumbnails is drawn");
        assert!(!drawn(cx, Role::Button, "Step 3: Its walk waits behind the thread"), "and no thumbnail is a button");
        assert!(drawn(cx, Role::Label, "1 of 6"), "the picture says where it stands in the steps");
        assert!(drawn(cx, Role::Button, "Next step of Strip marks") && drawn(cx, Role::Button, "Previous step of Strip marks"), "with its two arrows");
        let card = bounds(cx, Role::Article, "Walk: Strip marks, Ready");
        let picture = bounds(cx, Role::Button, "Full size of Strip marks");
        let arrow = bounds(cx, Role::Button, "Next step of Strip marks");
        assert!(card.size.height < px(420.), "the whole card is under 420 points tall: {card:?}");
        assert!(arrow.origin.y >= picture.origin.y && arrow.origin.y + arrow.size.height <= picture.origin.y + picture.size.height, "the arrows stand on the picture: {arrow:?} {picture:?}");
        assert!(arrow.origin.x + arrow.size.width <= picture.origin.x + picture.size.width, "at its right: {arrow:?} {picture:?}");
    }

    /// At the size a walk's pictures are taken at, the whole card stands in the thread once the row in Needs you has brought it up, held
    /// or not: no step has to scroll the thread so that only a button shows.
    #[gpui::test]
    fn the_whole_card_stands_in_the_thread_at_the_walk_window_size(cx: &mut gpui::TestAppContext) {
        for (job, url, title, read) in [("tool-edit", STRIP, "Strip marks", "Ready"), ("tool-search", "armada://walk/queueSearch", "Queue search", "Changes asked")] {
            let (view, cx) = rooted_job(cx, "walk-builds", job, size(px(1100.), px(820.)), |_| {});
            cx.update(|window, cx| view.update(cx, |view, cx| view.go_to_walk(url, window, cx)));
            redraw(cx);
            let thread = view.read_with(cx, |view, _| view.pages[job].list.viewport_bounds());
            let inside = |card: Bounds<Pixels>, what: &str| {
                assert!(
                    card.origin.y >= thread.origin.y && card.origin.y + card.size.height <= thread.origin.y + thread.size.height,
                    "{title}, {what}: the card {card:?} stands inside the thread {thread:?}"
                );
            };
            inside(bounds(cx, Role::Article, &format!("Walk: {title}, {read}")), "open");
            for name in ["Skip", "Ship it", "More ways to answer", "Open walk", "Full size of"] {
                inside(bounds(cx, Role::Button, &format!("{name} {title}")), name);
            }
        }
    }

    /// While Ask for changes is open its box takes the picture's place, so the card keeps its height and stands whole in the thread at
    /// the walk's window size; Cancel brings the picture back.
    #[gpui::test]
    fn the_note_box_takes_the_pictures_place_and_the_whole_card_stands_in_the_thread(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "walk-builds", "tool-edit", size(px(1100.), px(820.)), |_| {});
        cx.update(|window, cx| view.update(cx, |view, cx| view.go_to_walk(STRIP, window, cx)));
        redraw(cx);
        let thread = view.read_with(cx, |view, _| view.pages["tool-edit"].list.viewport_bounds());
        let shut = bounds(cx, Role::Article, "Walk: Strip marks, Ready");
        press_named(cx, Role::Button, "Ask for changes Strip marks");
        assert!(!drawn(cx, Role::Button, "Full size of Strip marks") && !drawn(cx, Role::Button, "Next step of Strip marks"), "the box takes the picture's place, arrows and all");
        let card = bounds(cx, Role::Article, "Walk: Strip marks, Ready");
        let send = bounds(cx, Role::Button, "Send Strip marks");
        let within = |one: Bounds<Pixels>| one.origin.y >= thread.origin.y && one.origin.y + one.size.height <= thread.origin.y + thread.size.height;
        assert!(within(card) && within(send), "the head, at the card's top, and Send stand in the thread {thread:?}: card {card:?}, Send {send:?}");
        assert!(card.size.height <= shut.size.height + px(24.), "the card keeps its height: {:?} open, {:?} with the picture", card.size.height, shut.size.height);
        press_named(cx, Role::Button, "Cancel Strip marks");
        assert!(drawn(cx, Role::Button, "Full size of Strip marks"), "Cancel brings the picture back");
        assert!(!drawn(cx, Role::TextInput, "What should change?"), "and the box goes");
    }

    /// Skip sends the Job one `Skipped:` line with the walk's address, and the card marks it sent as Approve did.
    #[gpui::test]
    fn skip_sends_the_job_the_skipped_line_and_marks_it_sent(cx: &mut gpui::TestAppContext) {
        let (view, cx) = strip_card(cx);
        press_named(cx, Role::Button, "Skip Strip marks");
        let sent = sent_lines(&view, cx);
        assert_eq!(sent.iter().filter(|body| body.contains("Skipped: armada://walk/stripMarks")).count(), 1, "the Job is sent the line once: {sent:?}");
        assert!(view.read_with(cx, |view, _| view.pages["tool-edit"].cards.walks.sent.get(STRIP) == Some(&"Skip")), "the card remembers Skip was sent");
        press_named(cx, Role::Button, "Skip Strip marks");
        let sent = sent_lines(&view, cx);
        assert_eq!(sent.iter().filter(|body| body.contains("Skipped:")).count(), 1, "a second press sends nothing: {sent:?}");
    }

    /// The caret opens a menu of Ship it and Approve and preview, and the keys reach it.
    #[gpui::test]
    fn the_ship_it_caret_opens_a_menu_of_ship_it_and_approve_and_preview(cx: &mut gpui::TestAppContext) {
        let (view, cx) = strip_card(cx);
        assert!(!drawn(cx, Role::Button, "Approve Strip marks"), "Approve is no button of its own");
        press_named(cx, Role::Button, "More ways to answer Strip marks");
        assert!(drawn(cx, Role::MenuItem, "Ship it"), "the menu has Ship it");
        assert!(drawn(cx, Role::MenuItem, "Approve and preview"), "and Approve and preview");
        cx.simulate_keystrokes("down enter");
        redraw(cx);
        let sent = sent_lines(&view, cx);
        assert!(sent.iter().any(|body| body.contains("Approved: armada://walk/stripMarks")), "↓ and Enter pick Approve and preview: {sent:?}");
        assert!(!sent.iter().any(|body| body.contains("Shipped:") || body.contains("Skipped:")), "and nothing else was sent: {sent:?}");
    }

    #[gpui::test]
    fn ship_it_in_the_menu_sends_the_shipped_line(cx: &mut gpui::TestAppContext) {
        let (view, cx) = strip_card(cx);
        press_named(cx, Role::Button, "More ways to answer Strip marks");
        press_named(cx, Role::MenuItem, "Ship it");
        let sent = sent_lines(&view, cx);
        assert!(sent.iter().any(|body| body.contains("Shipped: armada://walk/stripMarks")), "{sent:?}");
    }

    /// A walk held for his notes answers nothing: Skip and Ship it, and the caret, are greyed and send nothing.
    #[gpui::test]
    fn a_held_card_greys_skip_ship_it_and_the_menu(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "walk-builds", "tool-search", size(px(1440.), px(1400.)), |_| {});
        const QUEUE: &str = "armada://walk/queueSearch";
        cx.update(|window, cx| view.update(cx, |view, cx| view.go_to_walk(QUEUE, window, cx)));
        redraw(cx);
        for name in ["Skip Queue search", "Ship it Queue search", "More ways to answer Queue search"] {
            press_named(cx, Role::Button, name);
        }
        assert!(sent_lines(&view, cx).is_empty(), "a greyed button sends nothing: {:?}", sent_lines(&view, cx));
        assert!(!drawn(cx, Role::MenuItem, "Approve and preview"), "and the caret opens no menu");
    }

    #[gpui::test]
    fn ask_for_changes_folds_the_card_to_the_changes_asked_line_holding_his_note(cx: &mut gpui::TestAppContext) {
        let (view, cx) = asked(cx);
        let sent: Vec<String> = view.read_with(cx, |view, _| view.mock_posted.iter().filter(|(path, _)| path == "/sessions/message").map(|(_, body)| body.clone()).collect());
        assert!(sent.iter().any(|body| body.contains("Changes asked on the walk armada://walk/stripMarks:") && body.contains(NOTE)), "the Job is sent his note on the walk: {sent:?}");
        assert!(drawn(cx, Role::Article, "Walk: Strip marks, Changes asked"), "the card is one Changes asked line");
        assert!(!drawn(cx, Role::Article, "Walk: Strip marks, Ready"), "and no longer the whole card");
        assert!(drawn(cx, Role::Label, NOTE), "the line holds his note");
        assert!(drawn(cx, Role::Image, "Changes asked"), "after the pencil");
        press_named(cx, Role::Button, "Unfold Strip marks");
        assert!(drawn(cx, Role::Article, "Walk: Strip marks, Ready"), "the chevron opens the card again");
        assert!(drawn_status(cx, "Changes asked at"), "which says changes were asked");
        press_named(cx, Role::Button, "Fold Strip marks");
        assert!(drawn(cx, Role::Article, "Walk: Strip marks, Changes asked"), "and folds back to his line");
    }

    fn drawn_status(cx: &mut VisualTestContext, prefix: &str) -> bool {
        !super::super::parts_fold::drawn_like(cx, Role::Status, prefix).is_empty()
    }

    #[gpui::test]
    fn a_walk_shown_after_his_ask_leaves_his_line_and_draws_the_new_card_below_it(cx: &mut gpui::TestAppContext) {
        let (view, cx) = asked(cx);
        // Fleet's thread takes his message, and the Job shows the walk again with its changes.
        let message = format!(
            r#"{{"kind":"row","row":{{"kind":"message","id":"m-asked","at":"2026-11-15T14:30:00Z","from":{{"kind":"you"}},"text":{}}}}}"#,
            serde_json::to_string(&asked_text(STRIP, NOTE)).expect("the words encode")
        );
        let shown = r#"{"kind":"row","row":{"kind":"window","id":"win-wb-2-again","at":"2026-11-15T14:40:00Z","title":"Strip marks","url":"armada://walk/stripMarks","build":{"state":"ready","commit":"4d5e6f7","at":"2026-11-15T14:41:00Z"}}}"#;
        view.update(cx, |view, cx| {
            let thread = view.mock.get_mut("tool-edit").expect("the Job's thread");
            for wire in [message.as_str(), shown] {
                thread.items.push(ipc::decode::<ThreadItem>("row", wire.as_bytes()).expect("the row decodes"));
                let at = thread.items.len() - 1;
                thread.mark_dirty(at);
            }
            thread.version += 1;
            cx.notify();
        });
        redraw(cx);
        let line = bounds(cx, Role::Article, "Walk: Strip marks, Changes asked");
        let card = bounds(cx, Role::Article, "Walk: Strip marks, Ready");
        assert!(drawn(cx, Role::Label, NOTE), "his line stays, with his note");
        assert!(card.origin.y >= line.origin.y + line.size.height, "the new card stands below his line: {line:?} {card:?}");
    }
}
