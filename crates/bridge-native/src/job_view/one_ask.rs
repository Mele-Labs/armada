//! The one place a Job asks: the Needs you card over the message box (his ruling of 1 Dec 2026, reversing the thread's quick
//! cards of 25 Nov). Of every ask the Job has open, then those of the Jobs it started, each marked with that Job's title, the
//! ask in front stands whole: its kind, the question, why it is first and its answers. The dots in the band stand for each ask,
//! with ‹ and › to step through them (his ruling of 2 Dec 2026, in place of Next and Then). Answered, the next steps up. The
//! thread draws an ask as a quiet line where it was raised, and a press on the line brings it to the front here.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, KeyDownEvent, MouseButton, Pixels, Role, SharedString, Window};
use ipc::{AnswerWaiting, NeedsYouRow, SessionId, SessionRow};

use std::rc::Rc;

use super::acts::{Mode, SHEET};
use super::band_card::{Act, Do, Foot};
use super::dock::{row_options, Thing};
use super::first_card::glyph_button;
use super::reader_sheet::artifact_in;
use super::review::{Item, Kind};
use super::rows::{glyph, tip, Size};
use crate::job_parts::glyphs::RichTip;
use super::sketch_card::Kind as Press;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};
use crate::card::press::{chip, pressed};
use crate::ways;

/// How tall a draft's words stand on the card, in lines of its body text, before they fade and Read it whole opens them.
const PREVIEW_LINES: f32 = 7.;
/// The share of the window a quiz round or a vote among takes may take: the options read whole and the takes stand large,
/// with the thread's last lines and the box still in view. Any other ask takes up to 0.55.
const ROOMY_SHARE: f32 = 0.65;

/// The card's note box for an ask: the sheet's own key for that ask's note (`review::note_key`), so the words are the one note.
fn ask_note_key(item: &Item) -> String {
    format!("review:{}", item.id)
}

/// One ask in the card's queue, and the started Job it came from, by id and title. None for the Job's own.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Queued {
    pub item: Item,
    pub from: Option<(String, String)>,
}

impl Queued {
    /// The Job the ask waits in: the started Job's, else the shown Job's.
    pub(super) fn job(&self) -> &str {
        self.from.as_ref().map_or(self.item.job.as_str(), |(job, _)| job.as_str())
    }
}

/// A Job's asks as the card drew them while its list and its thread head agreed, and the rows of that list. After an answer
/// Fleet's record, the thread head and the Needs you view come one at a time: between them the card keeps this, less what
/// he answered, so the next ask is drawn once, in its place.
#[derive(Clone, Debug, Default)]
pub(super) struct Agreed {
    queue: Vec<Queued>,
    rows: std::collections::HashSet<String>,
}

/// The call of a card's row, `ask:<call>`, `ask:<call>#<n>` or `perm:<call>`. None for any other row.
pub(super) fn call_of(item: &str) -> Option<&str> {
    match item.strip_prefix("ask:") {
        Some(rest) => Some(rest.split_once('#').map_or(rest, |(call, _)| call)),
        None => item.strip_prefix("perm:"),
    }
}

/// What `dock.hidden` holds for a call he answered every question of: it stays put away until the thread head drops the call.
pub(super) fn call_key(call: &str) -> String {
    format!("call:{call}")
}

/// A button of words alone, as the card's second answer stands beside its first.
fn text_press(look: &Look, id: String, said: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(SharedString::from(id))
        .flex_none()
        .flex()
        .items_center()
        .h(look.length(token::H_CONTROL))
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_STRONG))
        .bg(look.color(token::BG_OVERLAY))
        .hover(|style| style.bg(look.color(token::BG_HOVER)))
        .cursor_pointer()
        .tab_index(0)
        .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
        .text_size(look.length(token::TEXT_SM))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .text_color(look.color(token::FG_DEFAULT))
        .child(said)
}

/// A square button of a glyph alone, its words in its tooltip and its name.
fn icon_press(look: &Look, id: String, icon: &'static str) -> gpui::Stateful<gpui::Div> {
    let ink = look.color(token::FG_MUTED);
    div()
        .id(SharedString::from(id))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::H_CONTROL))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(gpui::transparent_black())
        .hover(|style| style.bg(look.color(token::BG_HOVER)))
        .cursor_pointer()
        .tab_index(0)
        .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
        .child(glyph(look, icon, Size::Large, ink))
}

/// What the card holds for its row `row`: the row, the call or the lapsed call it stands for.
fn thing_for<'a, 'b>(things: &'b [Thing<'a>], row: &str) -> Option<&'b Thing<'a>> {
    let call = call_of(row);
    things.iter().find(|thing| match thing {
        Thing::Row(one) => one.id == row,
        Thing::Ask(ask) => call == Some(ask.call.call.as_str()),
        Thing::Lapsed(lapsed) => lapsed.id == row,
        Thing::Sheet(_) => false,
    })
}

/// A row Fleet sent with options to choose from, a started Job's question and a handoff among them, which the card draws as its
/// own question. A build to try keeps its own card.
fn asks_question(row: &NeedsYouRow) -> bool {
    row.source != ipc::WaitingSource::ReadyToTry && !row_options(row).is_empty()
}

/// A press on an option of a question, by its place.
type AnswerAt = Rc<dyn Fn(&mut JobView, usize, &mut Window, &mut Context<JobView>)>;

impl JobView {
    /// The asks the card steps through, in Fleet's order. While the Job's list and its thread head disagree, half of an update
    /// come, the ones it drew last stand, less what he answered since (`Agreed`).
    pub(super) fn ask_queue(&self, job: &str, cx: &gpui::App) -> Vec<Queued> {
        if !self.asks_agree(job, cx) {
            let held = self.agreed.borrow().get(job).map(|held| held.queue.clone());
            if let Some(held) = held {
                let hidden = self.dock_of(job).map(|dock| &dock.hidden);
                let mut queue: Vec<Queued> = held.iter().filter(|one| !hidden.is_some_and(|hidden| hidden.contains(&one.item.id))).cloned().collect();
                // An ask that came since stands behind them: the ones drawn keep their places, and none he can see is hidden.
                let came: Vec<Queued> = self.ask_queue_now(job, cx).into_iter().filter(|one| !queue.iter().any(|kept| kept.job() == one.job() && super::ask_line::same_item(&kept.item.id, &one.item.id))).collect();
                queue.extend(came);
                return queue;
            }
        }
        let queue = self.ask_queue_now(job, cx);
        let rows = self.record(job, cx).map(|record| record.waiting_for.iter().map(|one| one.id.clone()).collect()).unwrap_or_default();
        self.agreed.borrow_mut().insert(job.to_string(), Agreed { queue: queue.clone(), rows });
        queue
    }

    /// Whether Job `job`'s list, thread head and Needs you view tell one story: none of them is a step behind the others.
    pub(super) fn asks_agree(&self, job: &str, cx: &gpui::App) -> bool {
        let Some(record) = self.record(job, cx) else { return true };
        let hidden = self.dock_of(job).map(|dock| &dock.hidden);
        let asked = self.thread(job, cx).and_then(|held| held.head.asked.as_ref()).map(|ask| ask.call.call.as_str());
        let known = self.agreed.borrow();
        let rows = known.get(job).map(|one| &one.rows);
        let listed = |call: &str| record.waiting_for.iter().any(|one| call_of(&one.id) == Some(call));
        // The list dropped the call the head still asks, which he did not answer here: the head is behind the list.
        let head_behind = asked.is_some_and(|call| {
            let answered_here = hidden.is_some_and(|hidden| hidden.contains(&call_key(call)));
            let was_listed = rows.is_some_and(|rows| rows.iter().any(|one| call_of(one) == Some(call)));
            !answered_here && was_listed && !listed(call)
        });
        // The list holds a new question of a call the head does not ask yet: the head is behind the list.
        let list_ahead = record.waiting_for.iter().any(|one| one.id.starts_with("ask:") && call_of(&one.id) != asked && rows.is_some_and(|rows| !rows.contains(&one.id)));
        // Fleet's Needs you, which holds the quiz rounds, was read for another list, and the read for this one is under way. A
        // read that failed or was never asked brings nothing, so the view held stands as it is.
        let needs_behind = self.fleet.as_ref().is_some_and(|fleet| {
            let fleet = fleet.read(cx);
            let key = self.needs_read_key(job, record, cx);
            fleet.held().needs.contains_key(job) && !fleet.held().needs_current(job, &key) && fleet.needs_coming(job, &key)
        });
        !(head_behind || list_ahead || needs_behind)
    }

    /// The asks as the list, thread head and Needs you view hold them now, in Fleet's order: the Job's own, and each started
    /// Job's at the place Fleet gives it, ahead of the Job's own ask at that place. Until Fleet sends a needs row's `from`, the
    /// started Jobs are the mock's (`mock::asks_from_started`).
    fn ask_queue_now(&self, job: &str, cx: &gpui::App) -> Vec<Queued> {
        let mut queue: Vec<(u32, Queued)> = self.job_asks(job, None, cx).into_iter().map(|item| (self.fleet_place(job, &item, cx).0, Queued { item, from: None })).collect();
        queue.extend(self.quiz_asks(job, cx).into_iter().map(|one| (self.fleet_place(one.job(), &one.item, cx).0, one)));
        // Whatever else waits on him is an ask of the card too: one item with a dot, never a list.
        let held: Vec<Item> = queue.iter().map(|(_, one)| one.item.clone()).collect();
        queue.extend(self.row_asks(job, &held, cx).into_iter().map(|one| (self.fleet_place(one.job(), &one.item, cx).0, one)));
        let hidden = self.dock_of(job).map(|dock| &dock.hidden);
        for (started, place) in crate::data_source::get().asks_from_started(job) {
            let title = self.record(started, cx).and_then(|record| record.title.clone()).unwrap_or_else(|| "New Job".into());
            let asks = self.job_asks(started, None, cx).into_iter().filter(|item| !hidden.is_some_and(|hidden| hidden.contains(&item.id)));
            let asks: Vec<Item> = asks.filter(|item| !queue.iter().any(|(_, one)| one.item.job == item.job && one.item.id == item.id)).collect();
            queue.extend(asks.into_iter().map(|item| (*place, Queued { item, from: Some((started.to_string(), title.clone())) })));
        }
        // An ask with no place stands last.
        queue.sort_by_key(|(place, one)| (if *place == 0 { u32::MAX } else { *place }, one.from.is_none()));
        // A first mate's area chip brings that area's items first, in the same order otherwise.
        if let Some(area) = self.list.read(cx).mate_area().filter(|_| self.is_mate(job, cx)) {
            let elsewhere = |one: &Queued| self.record(job, cx).and_then(|record| record.waiting_for.iter().find(|item| item.id == one.item.id)).and_then(|item| item.area.as_deref()) != Some(area);
            queue.sort_by_key(|(_, one)| elsewhere(one));
        }
        queue.into_iter().map(|(_, one)| one).collect()
    }

    /// Where the ask in front stands in the queue: the one brought to the front while it still waits, else the first.
    pub(super) fn front_at(&self, job: &str, queue: &[Queued]) -> usize {
        let dock = self.dock_of(job);
        let chosen = dock.and_then(|dock| dock.ask_front.as_deref());
        let found = queue.iter().position(|one| Some(one.item.id.as_str()) == chosen);
        // The ask in front was answered or put away: the next one takes its place, the last one the one before it.
        let at = found.unwrap_or_else(|| if chosen.is_some() { dock.map_or(0, |dock| dock.ask_front_at.get()).min(queue.len().saturating_sub(1)) } else { 0 });
        if let Some(dock) = dock {
            dock.ask_front_at.set(at);
        }
        at
    }

    /// The ask `item` comes to the front of the card, unfolded, with the keys on it. Where the card does not hold it, the sheet
    /// opens on it.
    pub(super) fn ask_to_front(&mut self, item: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let held = self.ask_queue(&job, cx).into_iter().find(|one| super::ask_line::same_item(&one.item.id, item) || (item.starts_with("plan:") && one.item.kind == Kind::Plan && one.from.is_none()));
        let Some(held) = held else {
            self.open_ask(item, window, cx);
            return;
        };
        if let Some(dock) = self.dock_mut() {
            dock.ask_front = Some(held.item.id);
            dock.ask_folded = false;
            dock.new_since_fold.clear();
            dock.new_chip_at.set(None);
        }
        window.focus(&self.dock_focus, cx);
        cx.notify();
    }

    /// He starts on the ask in front, by a press or a key on the card: it stays in front while he answers it, whatever Fleet then
    /// asks or reorders. Until then Fleet's order moves it.
    pub(super) fn hold_front(&mut self, cx: &gpui::App) {
        let Some(job) = self.shown.clone() else { return };
        let queue = self.ask_queue(&job, cx);
        let held = self.dock_of(&job).and_then(|dock| dock.ask_front.as_ref()).is_some_and(|front| queue.iter().any(|one| &one.item.id == front));
        if held {
            return;
        }
        let Some(now) = queue.first().map(|one| one.item.id.clone()) else { return };
        if let Some(dock) = self.dock_mut() {
            dock.ask_front = Some(now);
        }
    }

    /// Esc on the card folds it to its band; a press on the band opens it again.
    pub(super) fn fold_ask(&mut self, folded: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(dock) = self.dock_mut() {
            dock.ask_folded = folded;
            if !folded {
                dock.new_since_fold.clear();
                dock.new_chip_at.set(None);
            }
        }
        if folded {
            self.composer.input.update(cx, |input, cx| input.focus(window, cx));
        } else {
            window.focus(&self.dock_focus, cx);
        }
        cx.notify();
    }

    /// Notice the asks that came in since the card's queue was last read. One that comes while the band stands folded keeps it folded,
    /// comes to the band's front, and is marked New (`new_since_fold`) until he opens the card. The first read of a Job marks nothing.
    pub(super) fn note_arrivals(&mut self, job: &SharedString, cx: &gpui::App) {
        let ids: Vec<String> = self.ask_queue(job, cx).iter().map(|one| one.item.id.clone()).collect();
        let Some(dock) = self.pages.get_mut(job).map(|page| &mut page.dock) else { return };
        if let Some(known) = dock.asks_known.take().filter(|_| dock.ask_folded) {
            let arrived: Vec<String> = ids.iter().filter(|id| !known.contains(*id) && !dock.new_since_fold.contains(*id)).cloned().collect();
            if let Some(newest) = arrived.last() {
                dock.ask_front = Some(newest.clone());
            }
            dock.new_since_fold.extend(arrived);
        }
        dock.new_since_fold.retain(|id| ids.contains(id));
        if dock.new_since_fold.is_empty() {
            dock.new_chip_at.set(None);
        }
        dock.asks_known = Some(ids.into_iter().collect());
    }

    /// The rows of Job `job`'s Needs you that stand on the card as asks of their own: every row no other ask of the card stands for,
    /// the Job's own and those of the Jobs below it. A restart is a key of the band, and the agent's done is no ask.
    fn row_asks(&self, job: &str, held: &[Item], cx: &gpui::App) -> Vec<Queued> {
        use ipc::{NeedsYouAct, NeedsYouSectionKind as Section, WaitingSource};
        let Some(view) = self.needs_of(job, cx) else { return Vec::new() };
        let hidden = self.dock_of(job).map(|dock| &dock.hidden);
        let record = self.record(job, cx);
        // A restart is asked once per command, whichever items ask it, as the key it draws presses one command.
        let mut restarting: Vec<&str> = Vec::new();
        let asks: Vec<Queued> = view
            .sections
            .iter()
            .filter(|section| section.kind != Section::Done)
            .flat_map(|section| &section.rows)
            .filter(|row| !hidden.is_some_and(|hidden| hidden.contains(&row.id)))
            .filter(|row| match &row.act {
                NeedsYouAct::Restart { command, .. } => {
                    let new = !restarting.contains(&command.as_str());
                    restarting.push(command);
                    new
                }
                _ => true,
            })
            // A round has its own ask. A plan, a drawing, a page, a draft and a build of this Job have theirs where the sheet holds
            // them; where it does not, and for a started Job's, the row is a dot of the card as any row is, and never a list's.
            .filter(|row| row.source != WaitingSource::Quiz)
            .filter(|row| {
                let sheet = matches!(row.source, WaitingSource::Plan | WaitingSource::Sketch | WaitingSource::Document | WaitingSource::Draft | WaitingSource::ReadyToTry);
                // Standing beside other asks, such a row is the sheet's, or already answered here while Fleet still lists it.
                !(sheet
                    && row.from.is_none()
                    && (!held.is_empty()
                        || self.sheet_item(job, &row.id, cx).is_some()
                        || (row.source == WaitingSource::ReadyToTry && held.iter().any(|item| item.kind == Kind::Build))
                        || (row.source == WaitingSource::Plan && held.iter().any(|item| item.kind == Kind::Plan))))
            })
            // A walk the thread draws a card for is that card's.
            .filter(|row| !matches!(&row.act, NeedsYouAct::Walk { url } if self.walk_card_stands(job, url)))
            .filter(|row| !held.iter().any(|item| super::ask_line::same_item(&item.id, &row.id)))
            // A pull request's checks and what its reviews left stand as the asks they are, and so does an artifact of parts, or one
            // an ask of the card stands for. A question naming any other artifact is a dot of its own.
            .filter(|row| {
                let parts = |artifact: &str| self.artifact_of(job, artifact).is_some_and(|one| !one.parts.is_empty());
                let stands = |artifact: &str| parts(artifact) || held.iter().any(|item| super::reader_sheet::artifact_in(item) == Some(artifact) || item.id == artifact);
                row.from.is_some()
                    || record
                        .and_then(|record| record.waiting_for.iter().find(|one| one.id == row.id))
                        .is_none_or(|one| one.check_ask.is_none() && one.check_leftovers.is_none() && one.artifact.as_deref().is_none_or(|artifact| !stands(artifact)))
            })
            .map(|row| {
                let from = row.from.as_ref().map(|from| (from.session_id.as_str().to_string(), from.title.clone()));
                let owner = from.as_ref().map_or_else(|| job.to_string(), |(owner, _)| owner.clone());
                // A started Job's build to try is that Job's newest open build, read from its thread; until it is read, its row.
                let build = (row.source == WaitingSource::ReadyToTry && from.is_some()).then(|| self.thread(&owner, cx).and_then(|held| super::review::builds_to_try(&owner, &held.items).pop())).flatten();
                // A walk's row is named by the walk's title, never by its address.
                let walk_name = match &row.act {
                    NeedsYouAct::Walk { url } => self.walk_title(&owner, url, &row.text, cx),
                    _ => row.text.clone(),
                };
                let item = build.unwrap_or_else(|| Item { job: owner, id: row.id.clone(), kind: Kind::Row, name: walk_name, since: row.since.as_str().to_string(), for_line: None, revision: None, send_back: false, read: false, artifact: None });
                Queued { item, from }
            })
            .collect();
        // To dos alone raise no Needs you (`todo_strip.rs`): they stand among the asks while something else asks.
        let todo = |one: &Queued| view.sections.iter().flat_map(|section| &section.rows).any(|row| row.id == one.item.id && matches!(row.act, NeedsYouAct::Done { .. }));
        if held.is_empty() && asks.iter().all(todo) {
            return Vec::new();
        }
        asks
    }

    /// A restart row of Fleet's Restart section by its id: what its key presses, and the row's words.
    fn restart_row(&self, job: &str, row: &str, cx: &gpui::App) -> Option<(String, ipc::BuildSource, bool, SharedString, String)> {
        let view = self.needs_of(job, cx)?;
        view.sections.iter().filter(|section| section.kind == ipc::NeedsYouSectionKind::Restart).flat_map(|section| &section.rows).find_map(|one| match &one.act {
            ipc::NeedsYouAct::Restart { label, build, adopt, command } if one.id == row => Some((command.clone(), *build, *adopt, SharedString::from(label.clone()), one.text.clone())),
            _ => None,
        })
    }

    /// A row in the card: as the panel's item view draws it where it has answers of its own, a permission, a lapsed question, a
    /// choice, else as its row, with its press, its Done or its ×.
    fn row_in_card(&self, id: &SharedString, now: &Queued, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let row = &now.item.id;
        // A restart is its words with its key beside them: the key the band used to carry, with its Running, Passed and Failed marks.
        if let Some((command, build, adopt, label, text)) = self.restart_row(id, row, cx) {
            return Some(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .child(div().flex_1().min_w_0().text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(text)))
                    .child(div().flex_none().h(look.length(token::SPACE_6)).child(self.restart_key(id, command, build, adopt, label, super::dock::Round::All(look.length(token::RADIUS_MD)), look, cx)))
                    .into_any_element(),
            );
        }
        // A command and a procedure are drawn whole, as are a row with no act at all: no row of the card is a bare title that a
        // press cannot open.
        let wire = self.needs_of(id, cx).and_then(|view| view.sections.iter().flat_map(|section| &section.rows).find(|one| one.id == *row));
        match wire.map(|wire| (wire, &wire.act)) {
            Some((wire, ipc::NeedsYouAct::Run { command })) => return Some(self.look_command(id, wire, Some(command), &[], look, cx)),
            Some((wire, ipc::NeedsYouAct::Steps { steps, command })) => return Some(self.look_command(id, wire, command.as_deref(), steps, look, cx)),
            Some((wire, ipc::NeedsYouAct::None)) if wire.source != ipc::WaitingSource::Handoff => {
                let words = div().flex_1().min_w_0().text_size(look.length(token::TEXT_BASE)).line_height(look.length(token::LEADING_BASE)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(wire.text.clone()));
                return Some(div().flex().items_start().gap(look.length(token::SPACE_3)).child(words).children(self.away_button(wire, look, cx)).into_any_element());
            }
            _ => {}
        }
        let (things, _) = self.things(id, cx);
        // A row of a page to review, which the card holds as it holds any row: as its line, and its press opens the sheet on it.
        let own;
        let thing = match thing_for(&things, row) {
            Some(thing) => thing,
            None => {
                own = self.needs_of(id, cx).and_then(|view| view.sections.iter().flat_map(|section| &section.rows).find(|one| one.id == *row)).map(Thing::Row)?;
                &own
            }
        };
        let said = self.dock_of(id).and_then(|dock| dock.said.get(&Self::thing_key(thing)).cloned());
        // A question Fleet sent as a row is drawn as the card's own question, flat in the card: no frame or head of its own.
        if let Thing::Row(one) = thing {
            if asks_question(one) {
                let question = self.question_in_card(id, one, look, cx);
                return Some(div().flex().flex_col().gap(look.length(token::SPACE_3)).child(question).children(said.map(|why| super::acts::refusal(look, "dock", why))).into_any_element());
            }
        }
        let answers = match thing {
            Thing::Row(one) => one.source == ipc::WaitingSource::Handoff || super::needs_card::on_card(one) || !row_options(one).is_empty(),
            _ => true,
        };
        if !answers {
            return Some(self.thing_row(id, thing, look, cx));
        }
        let pinned = self.thing_pinned(id, thing, look, cx);
        // A call of one question is titled by it on the card, so its deck does not say it again; with more, its head names the one
        // in front.
        let titled = match thing {
            Thing::Ask(ask) => ask.call.questions.len() == 1,
            Thing::Lapsed(lapsed) => lapsed.questions.len() == 1,
            _ => false,
        };
        Some(
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_3))
                .children(pinned.stepper)
                .children(pinned.head.filter(|_| !titled))
                .child(pinned.body)
                .children(pinned.foot)
                .children(said.map(|why| super::acts::refusal(look, "dock", why)))
                .into_any_element(),
        )
    }

    /// Which asks of `queue` are questions the card titles and answers as its own although Fleet sent them as rows: a started
    /// Job's question, a handoff, a call's questions. Each is named Question, never Needs you, which the band already says.
    fn rows_asking(&self, job: &str, queue: &[Queued], cx: &gpui::App) -> Vec<bool> {
        if !queue.iter().any(|one| one.item.kind == Kind::Row) {
            return vec![false; queue.len()];
        }
        let (things, _) = self.things(job, cx);
        let view = self.needs_of(job, cx);
        queue
            .iter()
            .map(|one| {
                one.item.kind == Kind::Row
                    && match thing_for(&things, &one.item.id) {
                        Some(Thing::Ask(ask)) => !ask.call.questions.is_empty(),
                        Some(Thing::Lapsed(_)) => true,
                        Some(Thing::Row(row)) => asks_question(row),
                        Some(Thing::Sheet(_)) => false,
                        None => view.and_then(|view| view.sections.iter().flat_map(|section| &section.rows).find(|row| row.id == one.item.id)).is_some_and(asks_question),
                    }
            })
            .collect()
    }

    /// The ask's kind as the card and its dot name it.
    fn ask_in_card(&self, one: &Queued, asking: bool) -> super::review::Ask {
        if asking {
            super::review::Ask::Question
        } else {
            self.ask_of(&one.item)
        }
    }

    /// A question Fleet sent as a row, drawn as the card's own question: what it names, its options as the card's numbered buttons
    /// with the Job's pick marked, Answer in words where it takes words, and Remove or Skip where Fleet gives one. Its words are
    /// the card's title.
    fn question_in_card(&self, id: &SharedString, row: &NeedsYouRow, look: &Look, cx: &Context<Self>) -> AnyElement {
        let options = row_options(row);
        // Options the asker drew as stills show them above the buttons; a press on a still opens it large.
        let stills = crate::option_pictures::stills(&row.id, options, None, self.port(cx), look.color(token::STEP_WAITING), look, &|at| {
            let item = row.id.clone();
            Box::new(cx.listener(move |this, _, window, cx| this.answer_row(&item, at, window, cx)))
        }, cx);
        let item = row.id.clone();
        let buttons = self.option_presses(options, Rc::new(move |this, at, window, cx| this.answer_row(&item, at, window, cx)), look, cx);
        let words = matches!(row.act, ipc::NeedsYouAct::Answer { other: true, .. }).then(|| self.answer_in_words(&row.id, look, cx));
        // Explain goes to the Job that asked: a started Job's question is that Job's, and its talk names it.
        let key = format!("ask:{}", row.id);
        let owner = row.from.as_ref().map_or_else(|| id.to_string(), |from| from.session_id.as_str().to_string());
        let ask = self.explain_ask(key.clone(), row.text.clone(), owner, Some(row.id.clone()), cx);
        let answers = div()
            .id("ask-options")
            .flex()
            .flex_wrap()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .children(buttons)
            .children(words)
            .child(self.explain_press(ask, look, cx))
            .children(self.question_away(row, look, cx));
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .children(self.question_names(id, row, look, cx).map(|names| div().flex().child(names)))
            .children(stills)
            .child(labelled(answers, Role::Toolbar, "Answers"))
            .children(self.explain_talk(&key, look, cx))
            .children(self.row_box_under(id, &row.id, look, cx))
            .into_any_element()
    }

    /// Remove, or Skip, where Fleet gives a question a way to be put away: Remove asks a reason where Fleet wants one.
    fn question_away(&self, row: &NeedsYouRow, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        use ipc::NeedsYouDismiss as Dismiss;
        let (word, icon, said) = match row.dismiss {
            Dismiss::Plain => ("Remove", "x", "Remove"),
            Dismiss::Reason => ("Remove", "x", "Remove, with a reason"),
            Dismiss::Skip => ("Skip", "skip-forward", "Skip"),
            Dismiss::None | Dismiss::NotAQuestion => return None,
        };
        let (item, reason) = (row.id.clone(), row.dismiss == Dismiss::Reason);
        let button = glyph_button(look, format!("ask-away:{}", row.id), word, icon, Press::Ghost, true).tooltip(tip(said));
        Some(
            labelled(
                pressed(button, cx, move |this, window, cx| {
                    if reason {
                        this.open_row_box(&item, super::dock::RowBoxFor::Reason, window, cx);
                    } else {
                        this.dismiss_row(&item, None, false, window, cx);
                    }
                }),
                Role::Button,
                word,
            )
            .into_any_element(),
        )
    }

    /// Remove on what the review tools left: the whole card off Needs you, as Remove puts a question away. Fleet dismisses each
    /// finding on it and tells the Job nothing. The sheet has its own Dismiss, so this stands on the Needs you card alone.
    fn leftovers_away(&self, item: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        let button = glyph_button(look, format!("ask-away:{item}"), "Remove", "x", Press::Ghost, true).tooltip(tip("Takes this review off Needs you. The Job is not told."));
        let item = item.to_string();
        labelled(pressed(button, cx, move |this, window, cx| this.dismiss_row(&item, None, false, window, cx)), Role::Button, "Remove").into_any_element()
    }

    /// Answer in words: the caret goes in the Job's box, which then answers the question.
    fn answer_in_words(&self, item: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        let item = item.to_string();
        labelled(
            pressed(glyph_button(look, "ask-words".into(), "Answer in words", "message-square", Press::Ghost, true).tooltip(tip("Answer in your own words in the message box")), cx, move |this, window, cx| {
                this.discuss_question(&item, window, cx)
            }),
            Role::Button,
            "Answer in words",
        )
        .into_any_element()
    }

    /// The ask in front of the shown Job's card, as the Job it waits in and its id: where Review all opens the sheet.
    pub(super) fn front_ask(&self, cx: &gpui::App) -> Option<(String, String)> {
        let job = self.shown.as_ref()?;
        let queue = self.ask_queue(job, cx);
        let now = queue.get(self.front_at(job, &queue))?;
        Some((now.job().to_string(), now.item.id.clone()))
    }

    /// The name of the ask in front, which the folded band shows.
    pub(super) fn front_ask_name(&self, job: &str, cx: &gpui::App) -> Option<SharedString> {
        let mut queue = self.ask_queue(job, cx);
        let at = self.front_at(job, &queue);
        (at < queue.len()).then(|| SharedString::from(queue.swap_remove(at).item.name))
    }

    /// Whether the card stands folded to its band.
    pub(super) fn ask_folded(&self, job: &str) -> bool {
        self.dock_of(job).is_some_and(|dock| dock.ask_folded)
    }

    /// The dots in the band, one for each ask in the queue between ‹ and ›, which step through them. The one in front is filled; a
    /// press on a dot brings its ask to the front, and its tooltip names the ask's kind and question.
    pub(super) fn ask_dots(&self, job: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let queue = self.ask_queue(job, cx);
        if queue.len() < 2 {
            return None;
        }
        let front = self.front_at(job, &queue);
        let asking = self.rows_asking(job, &queue, cx);
        let ink = look.color(token::FG_INVERSE);
        let dots = queue.iter().enumerate().map(|(at, one)| {
            let on = at == front;
            let said = match &one.from {
                Some((_, title)) => format!("{}, from {title}", one.item.name),
                None => one.item.name.clone(),
            };
            let ask = self.ask_in_card(one, asking[at]);
            let (icon, word, hue) = ask.mark();
            let does = match &one.from {
                Some((_, title)) => format!("{word}: {}, asked by {title}.", self.ask_wants(&one.item, ask)),
                None => format!("{word}: {}.", self.ask_wants(&one.item, ask)),
            };
            let tooltip = RichTip::new(icon, one.item.name.clone(), does).then("A press brings it to the front.").hue(hue).build();
            let item = one.item.id.clone();
            let new = self.dock_of(job).is_some_and(|dock| dock.new_since_fold.contains(&one.item.id));
            let dot = div()
                .id(SharedString::from(format!("ask-dot:{at}")))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::H_BADGE))
                .rounded_full()
                .cursor_pointer()
                .tab_index(0)
                .border(look.length(token::BORDER_WIDTH))
                .border_color(gpui::transparent_black())
                .hover(|style| style.border_color(ink.opacity(0.7)).bg(ink.opacity(0.2)))
                .focus_visible(|style| style.border_color(ink))
                .tooltip(tooltip)
                .child(
                    div()
                        .size(look.length(token::SPACE_2))
                        .rounded_full()
                        .when(on && !new, |dot| dot.bg(ink))
                        .when(!on && !new, |dot| dot.border(look.length(token::BORDER_WIDTH)).border_color(ink.opacity(0.7)))
                        // A new ask's dot is filled dark with a white ring.
                        .when(new, |dot| dot.bg(look.color(token::BG_BASE)).border(look.length(token::BORDER_WIDTH)).border_color(ink)),
                );
            // The band under the dots folds the card on a press; a dot's press is the dot's alone.
            let dot = pressed(dot.on_click(|_, _, cx| cx.stop_propagation()), cx, move |this, window, cx| this.ask_to_front(&item, window, cx));
            labelled(dot, Role::Button, if on { format!("Now: {word}: {said}") } else { format!("{word}: {said}") }).into_any_element()
        });
        let step = |name: &'static str, icon: &'static str, to: Option<usize>| {
            let button = div()
                .id(name)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::H_BADGE))
                .rounded(look.length(token::RADIUS_SM))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(gpui::transparent_black())
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(glyph(look, icon, Size::Small, ink));
            let button = match to.and_then(|to| queue.get(to)).map(|one| one.item.id.clone()) {
                Some(item) => {
                    let button = button.cursor_pointer().tab_index(0).hover(|style| style.bg(ink.opacity(0.2))).focus_visible(|style| style.border_color(ink)).tooltip(tip(name));
                    pressed(button, cx, move |this, window, cx| this.ask_to_front(&item, window, cx))
                }
                // At either end the arrow stays where it is, greyed, so the dots do not move.
                None => button.opacity(0.4),
            };
            labelled(button, Role::Button, name).into_any_element()
        };
        let back = step("Previous ask", "chevron-left", front.checked_sub(1));
        let on = step("Next ask", "chevron-right", Some(front + 1));
        Some(labelled(div().id("ask-dots").flex_none().flex().items_center().child(back).children(dots).child(on), Role::List, "Asks").into_any_element())
    }

    /// A Job's plan as the card names it: its headline (else the summary's first sentence), and a line under it, what he will
    /// see change or else what the summary says past the headline.
    fn plan_words(&self, job: &str, cx: &gpui::App) -> Option<(String, Option<String>)> {
        let plan = self.record(job, cx)?.plan.as_ref()?;
        let headline = plan.headline.clone().map(|line| line.trim().to_string()).filter(|line| !line.is_empty()).unwrap_or_else(|| super::plan_track::first_sentence(&plan.summary));
        if headline.is_empty() {
            return None;
        }
        let snippet = plan
            .you_see
            .clone()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .or_else(|| {
                // What the summary says past the headline, where the headline is its own first sentence.
                let rest = plan.summary.trim().strip_prefix(headline.as_str()).unwrap_or(plan.summary.as_str());
                rest.lines().map(str::trim).find(|line| !line.is_empty() && *line != headline).map(str::to_string)
            });
        Some((headline, snippet))
    }

    /// The card under the band: the ask in front whole. None where nothing asks, or folded.
    pub(super) fn render_one_ask(&self, id: &SharedString, room: Pixels, cx: &Context<Self>) -> Option<AnyElement> {
        let queue = self.ask_queue(id, cx);
        if queue.is_empty() || self.ask_folded(id) {
            return None;
        }
        let look = cx.look();
        let at = self.front_at(id, &queue);
        let now = &queue[at];
        // A draft is a card of its own, as he picked it on 4 Dec 2026.
        if now.item.kind == Kind::Draft && now.from.is_none() {
            return Some(self.draft_ask_card(id, now, room, cx));
        }
        // A question Fleet sent as a row is titled and named as the card's own question is.
        let asking = now.item.kind == Kind::Row && self.rows_asking(id, std::slice::from_ref(now), cx)[0];
        let ask = self.ask_in_card(now, asking);
        let (icon, word, hue) = ask.mark();
        let hue = look.color(hue);
        let kind = labelled(
            div().id("ask-kind").flex_none().tooltip(tip(self.ask_wants(&now.item, ask))).child(chip(word, hue, hue.opacity(0.16), look).child(glyph(look, icon, Size::Small, hue))),
            Role::Label,
            word,
        );
        let from = now.from.as_ref().map(|(_, title)| {
            labelled(
                // A long title gives way before the age does.
                div()
                    .id("ask-from")
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .h(look.length(token::H_BADGE))
                    .px(look.length(token::SPACE_2))
                    .rounded_full()
                    .bg(look.color(token::BG_HOVER))
                    .text_color(look.color(token::FG_DEFAULT))
                    .text_size(look.length(token::TEXT_2XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .tooltip(tip(format!("Asked by {title}, a Job this Job started")))
                    .child(div().min_w_0().truncate().child(SharedString::from(title.clone())))
                    .child(div().flex_none().child(glyph(look, "corner-down-right", Size::Small, look.color(token::FG_MUTED)))),
                Role::Label,
                format!("From {title}"),
            )
        });
        let age = super::rows::age(&now.item.since, chrono::Local::now()).map(|age| div().flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(age));
        // A build to try of this Job is named by the band's line over the card, so the card has no kind chip: its title carries the time.
        let build = now.item.kind == Kind::Build && now.from.is_none();
        let (age, title_age) = if build { (None, age) } else { (age, None) };
        // The band's Review all is the one way to the sheet, at this ask. A started Job's ask names that Job once, beside the time.
        let head = div().flex().items_center().gap(look.length(token::SPACE_2)).child(kind).child(div().flex_1()).children(from).children(age);
        let (_, why) = self.fleet_place(now.job(), &now.item, cx);
        // A plan is named by what it gives him, with a line of it under: "Approve this plan?" and "The work waits on your answer"
        // tell him nothing about which plan it is, least of all while he is still iterating on it.
        let plan_words = (now.item.kind == Kind::Plan).then(|| self.plan_words(now.job(), cx)).flatten();
        let (name, why) = match plan_words {
            Some((headline, snippet)) => (headline, snippet.unwrap_or(why)),
            None => (now.item.name.clone(), why),
        };
        let why = why.trim().to_string();
        let question = labelled(
            div()
                .id("ask-question")
                .text_size(look.length(token::TEXT_LG))
                .line_height(look.length(token::LEADING_LG))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(look.color(token::FG_DEFAULT))
                .child(SharedString::from(name.clone())),
            Role::Heading,
            name.clone(),
        );
        let why = (!why.is_empty()).then(|| {
            labelled(
                div().id("ask-why").text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(why.clone())),
                Role::Label,
                why,
            )
        });
        // A first mate's ask is its own card: the question, the Jobs, its read and the answer rows (`mate_card`).
        let mate = now.from.is_none() && now.item.kind == Kind::Question && self.is_mate(id, cx);
        // While the first mate talks plainly its item waits as one quiet line (`mate_talk`).
        if mate && self.mate_aside(id, &now.item.id, cx) {
            return Some(self.mate_aside_line(now, look, cx));
        }
        let body = if mate { None } else { self.ask_body(id, now, look, cx) };
        // A round names itself and its question in its own band, so the card does not say them again.
        let quiz = now.item.kind == Kind::Quiz;
        // A round and a row draw their own words: the question stands in the body, not over it. A row that asks a question is
        // titled by it as the card's own question is.
        let own_words = quiz || (now.item.kind == Kind::Row && !asking);
        let share = if quiz || ask == super::review::Ask::Takes { ROOMY_SHARE } else { 0.55 };
        // The takes' pick row stands at the card's foot and only the takes scroll above it, so Send pick is never off screen.
        let foot = match (&now.item.kind, now.from.is_none(), self.pages.get(id)) {
            (Kind::Artifact, true, Some(page)) => artifact_in(&now.item).and_then(|artifact| self.asked_pick_row(SHEET, artifact, &now.item.name, page, look, cx)),
            _ => None,
        };
        let body = if foot.is_some() {
            body.map(|body| div().id("one-ask-takes").flex_shrink(1.).min_h_0().overflow_y_scroll().child(body).into_any_element())
        } else {
            body.map(|body| div().flex_none().child(body).into_any_element())
        };
        let card = div()
            .id("one-ask")
            .when(!self.needs_up(id, cx), |card| card.track_focus(&self.dock_focus))
            .on_key_down(cx.listener(Self::on_ask_key))
            .on_action(cx.listener(Self::on_ask_act))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.hold_front(cx)))
            .flex_none()
            .max_h(room * 0.55)
            .overflow_y_scroll()
            .when_some(self.dock_of(id).map(|dock| dock.ask_scroll.clone()), |card, scroll| card.track_scroll(&scroll))
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .pt(look.length(token::SPACE_3))
            .pb(look.length(token::SPACE_4))
            .bg(look.color(token::BG_RAISED))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            // A round or takes may stand taller, and with the pick row pinned at the foot only the takes scroll, not the card.
            .max_h(room * share)
            .when(foot.is_some(), |card| card.overflow_y_hidden())
            // Each part keeps its height and the card scrolls, so nothing in it is squeezed under the next.
            .when(!mate, |card| {
                card.when(!build, |card| card.child(head.flex_none())).when(!own_words, |card| {
                    let title = div().flex().items_center().gap(look.length(token::SPACE_2)).child(div().flex_1().min_w_0().child(question)).children(title_age);
                    card.child(div().flex_none().flex().flex_col().gap(look.length(token::SPACE_1)).child(title).children(why))
                })
            })
            .when(mate, |card| card.child(div().flex_none().child(self.mate_ask(now, cx))))
            .children(body)
            .children(foot.map(|foot| div().flex_none().child(foot)));
        let said = if mate { now.item.name.clone() } else { format!("{word}: {}", now.item.name) };
        let card = labelled(card, Role::Article, said).into_any_element();
        Some(if quiz { self.quiz_focused(format!("{id}:{}", now.item.id), card) } else { card })
    }

    /// The ask's own answers, as its kind has them: a question's options, the takes, a plan's track and Approve, a draft's
    /// words and Approve, the builds to try.
    fn ask_body(&self, id: &SharedString, now: &Queued, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let item = &now.item;
        let page = self.pages.get(id)?;
        match item.kind {
            Kind::Quiz => self.quiz_in_card(id, &item.id, look, cx),
            Kind::Row => self.row_in_card(id, now, look, cx),
            Kind::Question => Some(self.option_buttons(now, look, cx)),
            Kind::Leftovers => self.leftovers_answers(now.job(), &item.id, look, cx).map(|body| {
                let away = self.leftovers_away(&item.id, look, cx);
                div().flex().flex_col().gap(look.length(token::SPACE_3)).child(body).child(labelled(div().id("leftovers-answers").flex().child(away), Role::Toolbar, "Answers")).into_any_element()
            }),
            Kind::CheckAsk => self.check_ask_answers(now.job(), &item.id, look, cx),
            Kind::Artifact if now.from.is_none() => self.parts_inside(SHEET, artifact_in(item)?, Some(&item.name), page, look, cx),
            Kind::Build => self.build_answers(item, look, cx),
            Kind::Plan if now.from.is_none() => {
                let record = self.record(id, cx)?;
                let card = self.thread(id, cx).and_then(|held| held.head.plan.clone());
                let plan = record.plan.as_ref();
                let track = plan.and_then(super::plan_small::Mini::of).map(|mini| super::plan_small::mini_track(look, "ask-plan", &mini, None));
                // Its name and a line of it stand over the question (`plan_words`), so only its track and answers are drawn here.
                let own = card.filter(|card| plan.is_some_and(|plan| plan.version == card.version)).map(|card| (SHEET, card.id.clone(), card.version));
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_3))
                        .children(track)
                        .child(self.card_answers(item, own, look, cx))
                        .into_any_element(),
                )
            }
            _ if now.from.is_none() => Some(self.card_answers(item, None, look, cx)),
            _ => None,
        }
    }

    /// A build to try: what it is, where the car stands while the train runs, else where it stands against the preview, then one row
    /// of answers: the Refresh keys while the preview does not hold it, Looks good, Ask for changes, and More, whose menu holds Show me
    /// how, Skip, Switch off while the train runs, and Remind me.
    fn build_answers(&self, item: &Item, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        use super::ready_card::{Parts, RefreshKeys};
        let card = self.build_card(item, cx)?;
        let preview = self.preview_of(&card, cx);
        let tried = super::ready_card::live(&card);
        let about = div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(card.about.clone()));
        let state = preview.word().map(|word| {
            labelled(
                div()
                    .id("ask-build-state")
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .text_size(look.length(token::TEXT_XS))
                    .text_color(look.color(token::STATUS_AWAITING_REVIEW))
                    .tooltip(tip(preview.tip()))
                    .child(glyph(look, "circle-dashed", Size::Small, look.color(token::STATUS_AWAITING_REVIEW)))
                    .child(word),
                Role::Status,
                word,
            )
        });
        let refresh = (!tried).then(|| self.refresh_preview_keys(&format!("ask:{}", card.id), &RefreshKeys { ready: preview.refreshes(), why: preview.tip() }, look, cx));
        let wait = "Waits until your preview holds this build";
        let how_off = build_how_off(&card);
        let run = |act: super::band_card::Act| {
            let held = card.clone();
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                let run = this.ready_run(SHEET, &held, Parts::of(&held));
                run(this, act, window, cx);
            }
        };
        // Looks good waits, as the sheet's does, until the preview or his slot holds the build; Ask for changes answers it either
        // way. While the train runs it counts at once, and the Job lands the build once its tests pass.
        let live = super::ready_card::live(&card);
        let good = glyph_button(look, "ask-build-good".into(), "Looks good", "check", Press::Primary, true).tooltip(tip(if live { super::ready_card::good_said(&card) } else { wait }));
        let good = if live { pressed(good, cx, run(super::band_card::Act::Approve)) } else { good.opacity(0.5).cursor_default() };
        // The answers stand in one row: where the Refresh keys lead it in a narrow thread, Ask for changes and More keep only their
        // glyphs, with their words in the tooltip and the name.
        let words = refresh.is_none() || self.pane.is_none_or(|pane| f32::from(pane) >= ROW_ROOM);
        let changes = pressed(glyph_button(look, "ask-build-changes".into(), "Ask for changes", "pencil", Press::Secondary, words).tooltip(tip("Send it back with what should change")), cx, run(super::band_card::Act::Ask));
        // More's menu opens under it, and Remind me's in the same place, so its edges are kept as the card's are.
        let held = card.clone();
        let more = pressed(glyph_button(look, "ask-build-more".into(), "More", "ellipsis", Press::Secondary, words).tooltip(tip(super::ready_card::more_said(&card))), cx, move |this, window, cx| {
            this.open_build_more(SHEET, &held, how_off, false, window, cx)
        });
        let explain_key = format!("ask:{}", item.id);
        let ask = self.explain_ask(explain_key.clone(), card.about.clone(), item.job.clone(), Some(item.id.clone()), cx);
        let discuss_ask = ask.clone();
        let explain = pressed(glyph_button(look, "ask-build-explain".into(), "Explain", super::explain::GLYPH, Press::Secondary, words).tooltip(tip(super::explain::TIP)), cx, move |this, window, cx| this.explain(ask.clone(), window, cx));
        // Discuss opens the same talk with nothing sent, for his own question.
        let discuss = pressed(glyph_button(look, "ask-build-discuss".into(), "Discuss", super::explain::DISCUSS_GLYPH, Press::Secondary, words).tooltip(tip(super::explain::DISCUSS_TIP)), cx, move |this, window, cx| {
            this.discuss(discuss_ask.clone(), window, cx)
        });
        let drawn = self.shown.as_ref().and_then(|job| self.pages.get(job)).map(|page| page.keys.spot(&format!("remind:{}", card.id), cx).bounds);
        let more = div().relative().flex_none().child(labelled(more, Role::Button, "More")).children(drawn.map(|drawn| gpui::canvas(move |bounds, _, _| drawn.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full()));
        // In a narrow card the row wraps, so Explain and Discuss go under the rest rather than past the card's edge.
        let answers = div()
            .id("ask-build-answers")
            .flex()
            .flex_wrap()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .children(refresh)
            .child(labelled(good, Role::Button, "Looks good"))
            .child(labelled(changes, Role::Button, "Ask for changes"))
            .child(more)
            .child(labelled(explain, Role::Button, "Explain"))
            .child(labelled(discuss, Role::Button, "Discuss"));
        // Fleet's reason, where it refused a Skip or a Remind me pressed here, stands under the buttons.
        let page = self.shown.as_ref().and_then(|job| self.pages.get(job));
        let refused = page.and_then(|page| page.cards.said.get(&card.id).cloned()).map(|why| super::acts::refusal(look, &card.id, why));
        // Ask for changes opens the build's note under the answers; Send there sends it back with his words.
        let note = page.filter(|page| page.cards.modes.get(card.id.as_str()) == Some(&Mode::Note)).map(|page| {
            let foot = Foot { ix: SHEET, key: card.id.clone(), asking: true, archivable: false, openable: false, commit: true, route: super::ready_card::ANSWER_READY, run: self.ready_run(SHEET, &card, Parts::of(&card)) };
            self.note_under(&foot, true, page, look, cx)
        });
        // While the train runs, the car's tests, and its stage where that is not his build, stand under what it is.
        let car = card.lane.as_ref().map(|lane| self.ready_car(SHEET, &card, lane, &preview, look, cx));
        let state = state.filter(|_| car.is_none());
        let talk = self.explain_talk(&explain_key, look, cx);
        Some(div().flex().flex_col().gap(look.length(token::SPACE_2)).child(about).children(car).children(state).child(labelled(answers, Role::Toolbar, "Answers")).children(note).children(refused).children(talk).into_any_element())
    }

    /// A question's options as buttons, each with its number, the Job's pick marked; then Answer in words.
    fn option_buttons(&self, now: &Queued, look: &Look, cx: &Context<Self>) -> AnyElement {
        let options = self.record(now.job(), cx).and_then(|record| record.waiting_for.iter().find(|one| one.id == now.item.id).map(|one| one.options.clone())).unwrap_or_default();
        let held = now.clone();
        let buttons = self.option_presses(&options, Rc::new(move |this, at, window, cx| this.answer_queued(&held, at, window, cx)), look, cx);
        let words = (now.from.is_none()).then(|| self.answer_in_words(&now.item.id, look, cx));
        // Explain goes to the Job that asked: a started Job's question is that Job's, and its talk names it.
        let key = format!("ask:{}", now.item.id);
        let ask = self.explain_ask(key.clone(), now.item.name.clone(), now.job().to_string(), Some(now.item.id.clone()), cx);
        let answers = labelled(div().id("ask-options").flex().flex_wrap().items_center().gap(look.length(token::SPACE_2)).children(buttons).children(words).child(self.explain_press(ask, look, cx)), Role::Toolbar, "Answers");
        div().flex().flex_col().gap(look.length(token::SPACE_3)).child(answers).children(self.explain_talk(&key, look, cx)).into_any_element()
    }

    /// Explain beside a question's answers: one press asks the Job that owns it to explain it in plain words.
    fn explain_press(&self, ask: super::explain::Ask, look: &Look, cx: &Context<Self>) -> AnyElement {
        labelled(
            pressed(glyph_button(look, "ask-explain".into(), "Explain", super::explain::GLYPH, Press::Ghost, true).tooltip(tip(super::explain::TIP)), cx, move |this, window, cx| this.explain(ask.clone(), window, cx)),
            Role::Button,
            "Explain",
        )
        .into_any_element()
    }

    /// A question's options as the card's buttons, each with its number, the Job's pick marked; a press answers with it.
    fn option_presses(&self, options: &[ipc::WaitingOption], answer: AnswerAt, look: &Look, cx: &Context<Self>) -> Vec<AnyElement> {
        let pick = ways::pick_of(options);
        options.iter().enumerate().map(|(at, option)| {
            let name = ways::name_of(&option.label).to_string();
            let picked = pick == Some(at);
            let answer = answer.clone();
            let number = div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::LEADING_SM))
                .rounded(look.length(token::RADIUS_SM))
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(look.color(token::FG_MUTED))
                .child(SharedString::from((at + 1).to_string()));
            let button = div()
                .id(SharedString::from(format!("ask-option:{at}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .h(look.length(token::H_CONTROL))
                .pl(look.length(token::SPACE_1))
                .pr(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(if picked { token::ACCENT } else { token::BORDER_STRONG }))
                .bg(look.color(token::BG_OVERLAY))
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .cursor_pointer()
                .tab_index(0)
                .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                .text_size(look.length(token::TEXT_SM))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(look.color(token::FG_DEFAULT))
                .child(number)
                .child(SharedString::from(name.clone()))
                .when(picked, |button| button.child(div().text_size(look.length(token::TEXT_XS)).font_weight(FontWeight(look.number(token::WEIGHT_BODY))).text_color(look.color(token::FG_MUTED)).child("Job's pick")))
                .when_some(ways::button_tip(options, at), |button, said| button.tooltip(tip(said)));
            labelled(pressed(button, cx, move |this, window, cx| answer(this, at, window, cx)), Role::Button, name).into_any_element()
        })
        .collect()
    }

    /// A draft on the Needs you card, his pick of 4 Dec 2026 (`Draft card in Needs you`, "Ask on top, then the pull request"):
    /// one surface, a hairline between its rows. The ask, naming the pull request the draft describes, else what the draft is
    /// for; that pull request's row; the words, denser, cut to the card with a fade; then the answers, and Ask for changes'
    /// note box under them.
    fn draft_ask_card(&self, id: &SharedString, now: &Queued, room: Pixels, cx: &Context<Self>) -> AnyElement {
        let look = cx.look();
        let item = &now.item;
        let row = item.id.strip_prefix("draft:").unwrap_or(&item.id).to_string();
        let held = self.thread(id, cx).and_then(|held| super::review::draft_row(&held.items, &row).cloned());
        let (replaces, for_line) = match &held {
            Some(SessionRow::Draft { before, for_line, .. }) => (before.is_some(), for_line.as_ref().and_then(|line| line.text.clone()).filter(|text| !text.trim().is_empty())),
            _ => (false, None),
        };
        let number = self.record(now.job(), cx).and_then(|job| job.pull_request_drafts.iter().find(|one| one.draft == row).map(|one| one.number));
        let pull = number.and_then(|number| self.pulls_of(now.job(), cx).into_iter().find(|pull| pull.number == number));
        let rule = |row: gpui::Div| row.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE));

        // The ask: the pull request's number in its hue, or the draft's For line, else its title.
        let said = match number {
            Some(number) => format!("Approve this description for #{number}"),
            None => for_line.unwrap_or_else(|| item.name.clone()),
        };
        let words = match number {
            Some(number) => {
                let from = said.len() - format!("#{number}").len();
                let hue = gpui::HighlightStyle { color: Some(look.color(token::STEP_RUNNING)), ..Default::default() };
                gpui::StyledText::new(said.clone()).with_highlights([(from..said.len(), hue)]).into_any_element()
            }
            None => SharedString::from(said.clone()).into_any_element(),
        };
        let setup = look.color(token::KIND_SETUP);
        let kind = labelled(div().id("ask-draft-kind").flex_none().flex().tooltip(tip("Draft")).child(glyph(look, "file-text", Size::Mark, setup)), Role::Image, "Draft");
        let age = super::rows::age(&item.since, chrono::Local::now()).map(|age| {
            let at = chrono::DateTime::parse_from_rfc3339(&item.since).map(|at| at.with_timezone(&chrono::Local).format("%H:%M").to_string()).unwrap_or_default();
            div().id("ask-draft-age").flex_none().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).tooltip(tip(format!("Written at {at}"))).child(age)
        });
        let ask = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .child(kind)
            .child(labelled(
                div()
                    .id("ask-question")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(look.length(token::TEXT_BASE))
                    .line_height(look.length(token::LEADING_BASE))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .tooltip(tip(said.clone()))
                    .child(words),
                Role::Heading,
                said,
            ))
            .children(age);
        let pull = pull.map(|pull| self.pull_line_row(&pull, look, cx));

        // The words, labelled, with what they replace where they replace any.
        let label = if number.is_some() { "Proposed description" } else { "Proposed text" };
        let what = if number.is_some() { "description" } else { "text" };
        let swap = replaces.then(|| {
            let said = format!("Replaces the current {what}");
            let why = match number {
                Some(number) => format!("#{number} has a description now; this one takes its place"),
                None => "There is text there now; this takes its place".to_string(),
            };
            div().flex_none().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).child(labelled(
                crate::job_parts::pulls::state_chip(look, "ask-draft-swap".into(), "refresh-cw", why, said.clone(), token::STATUS_AWAITING_REVIEW),
                Role::Status,
                said,
            ))
        });
        let head = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .pt(look.length(token::SPACE_2))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .text_color(setup)
            .child(glyph(look, "file-text", Size::Small, setup))
            .child(label)
            .child(div().flex_1())
            .children(swap);
        let preview = rule(div().flex().flex_col().bg(look.color(token::BG_BASE))).child(head).child(self.draft_preview(id, &item.id, &row, look, cx));

        // The answers: Approve and Ask for changes, then Copy and Read it whole at the far end.
        let asks = !item.read && self.item_asks(item, cx);
        let approve = asks.then(|| {
            let held = item.clone();
            let button = glyph_button(look, format!("first-approve:{}", item.id), "Approve", "check", Press::Primary, true).tooltip(super::first_card::approve_tip(super::review::Ask::Draft).build());
            labelled(pressed(button, cx, move |this, window, cx| this.first_approve(held.clone(), window, cx)), Role::Button, "Approve")
        });
        let changes = (asks && item.send_back).then(|| {
            let held = item.clone();
            let button = text_press(look, format!("first-changes:{}", item.id), "Ask for changes").tooltip(super::first_card::changes_tip(super::review::Ask::Draft, true).build());
            labelled(pressed(button, cx, move |this, window, cx| this.open_ask_note(&held, window, cx)), Role::Button, "Ask for changes")
        });
        // The words his Approve hands the Job: with his edits in place, where he made any.
        let copy = self.draft_fixed_words(now.job(), &item.id, cx).or_else(|| self.draft_markdown(now.job(), &item.id, cx)).map(|markdown| {
            let key = format!("ask:{}", item.id);
            let said = if self.draft_copied(&key) { "Copied" } else { "Copy" };
            let held = key.clone();
            let button = icon_press(look, format!("copy:{key}"), if said == "Copied" { "check" } else { "copy" }).tooltip(tip("Copy the Markdown")).on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.draft_copy(&held, &markdown, cx)
            }));
            labelled(button, Role::Button, said)
        });
        let on = item.id.clone();
        let read = labelled(pressed(icon_press(look, format!("first-read:{}", item.id), "eye").tooltip(tip("Read it whole")), cx, move |this, window, cx| this.open_review_on(&on, window, cx)), Role::Button, "Read it whole");
        let buttons = labelled(
            div().id(SharedString::from(format!("first-answers:{}", item.id))).flex().items_center().gap(look.length(token::SPACE_2)).children(approve).children(changes).child(div().flex_1()).children(copy).child(read),
            Role::Toolbar,
            "Answers",
        );
        let actions = rule(div().flex().flex_col().gap(look.length(token::SPACE_3)).px(look.length(token::SPACE_3)).py(look.length(token::SPACE_2))).child(buttons).children(self.ask_note_box(item, look, cx));

        let card = div()
            .id("one-ask")
            .when(!self.needs_up(id, cx), |card| card.track_focus(&self.dock_focus))
            .on_key_down(cx.listener(Self::on_ask_key))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.hold_front(cx)))
            .flex_none()
            .max_h(room * 0.55)
            .overflow_y_scroll()
            .when_some(self.dock_of(id).map(|dock| dock.ask_scroll.clone()), |card, scroll| card.track_scroll(&scroll))
            .flex()
            .flex_col()
            .bg(look.color(token::BG_RAISED))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(ask)
            .children(pull)
            .child(preview)
            .child(actions);
        labelled(card, Role::Article, format!("Draft: {}", item.name)).into_any_element()
    }

    /// The draft's words, denser, cut after a few lines with a fade where they run on. A press reads them whole in the sheet.
    fn draft_preview(&self, job: &str, item: &str, row: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        let tall = self.dock_of(job).map(|dock| dock.ask_body_tall.clone()).unwrap_or_default();
        let most = look.length(token::LEADING_SM) * PREVIEW_LINES;
        let cut = tall.get() > most;
        let me = cx.entity().downgrade();
        let measure = gpui::canvas(
            move |bounds, _, cx| {
                if tall.replace(bounds.size.height) != bounds.size.height {
                    let me = me.clone();
                    cx.defer(move |cx| {
                        let _ = me.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let drawn = self.draft_drawn("ask", job, row).unwrap_or_else(|| div().into_any_element());
        let base = look.color(token::BG_BASE);
        let fade = cut.then(|| div().absolute().left_0().right_0().bottom_0().h(look.length(token::SPACE_8)).bg(gpui::linear_gradient(180., gpui::linear_color_stop(base.opacity(0.), 0.), gpui::linear_color_stop(base, 1.))));
        let on = item.to_string();
        let words = div()
            .id("ask-draft-words")
            .relative()
            .max_h(most)
            .overflow_hidden()
            .px(look.length(token::SPACE_3))
            .pt(look.length(token::SPACE_2))
            .pb(look.length(token::SPACE_3))
            .cursor_pointer()
            .tooltip(tip("Read it whole"))
            .child(div().relative().flex_none().child(drawn).child(measure))
            .children(fade);
        labelled(pressed(words, cx, move |this, window, cx| this.open_review_on(&on, window, cx)), Role::Group, "Draft").into_any_element()
    }

    /// A plan's, a drawing's, a page's or a draft's answers in the card, and under them the note box Ask for changes opens.
    fn card_answers(&self, item: &Item, plan: Option<(usize, String, u32)>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let answers = self.first_answers(item, plan, true, cx);
        div().flex().flex_col().gap(look.length(token::SPACE_3)).child(answers).children(self.ask_note_box(item, look, cx)).into_any_element()
    }

    /// The note box Ask for changes opens under the card's answers, while it is open.
    fn ask_note_box(&self, item: &Item, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let key = ask_note_key(item);
        let page = self.shown.as_ref().and_then(|job| self.pages.get(job));
        page.filter(|page| page.cards.modes.get(&key) == Some(&Mode::Note)).map(|page| {
            let held = item.clone();
            let run: Do = Rc::new(move |this, act, window, cx| match act {
                Act::Send => this.send_ask_note(&held, window, cx),
                Act::Cancel => this.close_ask_note(&held, window, cx),
                _ => {}
            });
            let foot = Foot { ix: SHEET, key: key.clone(), asking: true, archivable: false, openable: false, commit: true, route: "/sessions/items/answer", run };
            self.note_under(&foot, true, page, look, cx)
        })
    }

    /// Ask for changes in the card: its note box opens under the answers, holding what he last typed in it or in the sheet's.
    pub(super) fn open_ask_note(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        self.open_note(SHEET, &ask_note_key(item), "What should change?", window, cx);
    }

    /// Send: the ask goes back with his words, as the sheet's Ask for changes sends it. With none typed nothing goes.
    fn send_ask_note(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        let key = ask_note_key(item);
        let words = self.typed_in(&key, Mode::Note, cx).trim().to_string();
        if words.is_empty() && self.draft_item_notes(&item.job, &item.id).is_empty() {
            return;
        }
        let extras = self.extras_of(&key, Mode::Note, cx);
        self.send_back(item.clone(), &words, extras, window, cx);
        self.close_box(SHEET, &key, cx);
        window.focus(&self.dock_focus, cx);
    }

    /// Cancel, and Esc in the box: it shuts, and his words stay for the next time, here or in the sheet.
    fn close_ask_note(&mut self, item: &Item, window: &mut Window, cx: &mut Context<Self>) {
        self.close_box_kept(SHEET, &ask_note_key(item), cx);
        window.focus(&self.dock_focus, cx);
    }

    /// An option pressed, or its number: the pick goes to the Job that asked, and the next ask steps up.
    fn answer_queued(&mut self, one: &Queued, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let body = ipc::encode(&AnswerWaiting { session_id: SessionId::carried(one.job().to_string()), item_id: one.item.id.clone(), choice: u32::try_from(at).ok(), text: None, mode: None, fixed: None, extras: Default::default() });
        self.settle_row(&one.item.id, "/sessions/waiting/answer", body.map_err(|why| format!("{why:?}")), window, cx);
        window.focus(&self.dock_focus, cx);
    }

    /// ⌘ and a number adds that option to the picks of the quiz question in front. It is the registry's tab key, so it is
    /// taken here, where a round is in front and the card holds the keys, and goes on to the tabs everywhere else.
    fn on_ask_act(&mut self, act: &crate::keymap::Act, window: &mut Window, cx: &mut Context<Self>) {
        let taken = act.is("deck_tabs") && self.dock_focus.is_focused(window) && act.digit.is_some_and(|digit| {
            let Some(id) = self.shown.clone() else { return false };
            let queue = self.ask_queue(&id, cx);
            let Some(now) = queue.get(self.front_at(&id, &queue)).cloned() else { return false };
            now.item.kind == Kind::Quiz && self.quiz_digit(&id, &now.item.id, usize::from(digit), true, window, cx)
        });
        if !taken {
            cx.propagate();
        }
    }

    /// The card's keys: a number answers the option or picks the take, Esc folds the card. The takes keep their own keys.
    fn on_ask_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        if !self.dock_focus.contains_focused(window, cx) || self.explain_typing(window, cx) {
            return;
        }
        self.hold_front(cx);
        let queue = self.ask_queue(&id, cx);
        let Some(now) = queue.get(self.front_at(&id, &queue)).cloned() else { return };
        let key = event.keystroke.key.as_str();
        let plain = !event.keystroke.modifiers.modified();
        if now.item.kind == Kind::Artifact {
            if let Some(artifact) = artifact_in(&now.item).map(str::to_string) {
                let large = self.pages.get(&id).is_some_and(|page| page.cards.parts.any_large());
                if !(key == "escape" && !large) {
                    // Enter sends the take he chose, as ⌘↩ does.
                    if key == "enter" && plain && self.send_chosen_take(&artifact, window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    self.parts_key(&artifact, event, window, cx);
                    return;
                }
            }
        }
        match key {
            "escape" if plain => {
                cx.stop_propagation();
                self.fold_ask(true, window, cx);
            }
            // A number picks an option of the round's question in front, unless it is typed in the round's note or Other.
            digit if plain && now.item.kind == Kind::Quiz && self.dock_focus.is_focused(window) && digit.len() == 1 && digit.chars().all(|c| c.is_ascii_digit()) && digit != "0" => {
                if self.quiz_digit(&id, &now.item.id, digit.parse::<usize>().unwrap_or(0), false, window, cx) {
                    cx.stop_propagation();
                }
            }
            digit if plain && now.item.kind == Kind::Question && now.from.is_none() && digit.len() == 1 && digit.chars().all(|c| c.is_ascii_digit()) && self.is_mate(&id, cx) => {
                if self.mate_key(&now, digit.parse::<usize>().unwrap_or(0), window, cx) {
                    cx.stop_propagation();
                }
            }
            // A build's keys, unless they are typed in its note: its answers' numbers, and ⇧F10 for More.
            _ if now.item.kind == Kind::Build && now.from.is_none() => {
                let Some(card) = self.build_card(&now.item, cx) else { return };
                let typing = self.pages.get(&id).is_some_and(|page| page.cards.modes.get(card.id.as_str()) == Some(&Mode::Note));
                if !typing && self.build_key(SHEET, &card, build_how_off(&card), event, window, cx) {
                    cx.stop_propagation();
                }
            }
            digit if plain && now.item.kind == Kind::Question && digit.len() == 1 && digit.chars().all(|c| c.is_ascii_digit()) => {
                let count = self.record(now.job(), cx).and_then(|record| record.waiting_for.iter().find(|one| one.id == now.item.id).map(|one| one.options.len())).unwrap_or(0);
                let n = digit.parse::<usize>().unwrap_or(0);
                if (1..=count).contains(&n) {
                    cx.stop_propagation();
                    self.answer_queued(&now, n - 1, window, cx);
                }
            }
            // A question Fleet sent as a row takes its numbers as the card's own question does.
            digit if plain && now.item.kind == Kind::Row && digit.len() == 1 && digit.chars().all(|c| c.is_ascii_digit()) => {
                let count = {
                    let (things, _) = self.things(&id, cx);
                    let row = match thing_for(&things, &now.item.id) {
                        Some(Thing::Row(row)) => Some(*row),
                        Some(_) => None,
                        None => self.needs_of(&id, cx).and_then(|view| view.sections.iter().flat_map(|section| &section.rows).find(|row| row.id == now.item.id)),
                    };
                    row.filter(|row| asks_question(row)).map_or(0, |row| row_options(row).len())
                };
                let n = digit.parse::<usize>().unwrap_or(0);
                if (1..=count).contains(&n) {
                    cx.stop_propagation();
                    self.answer_row(&now.item.id, n - 1, window, cx);
                    window.focus(&self.dock_focus, cx);
                }
            }
            _ => {}
        }
    }
}

/// The thread's width under which a build's answers, led by the Refresh keys, keep only the glyphs of Ask for changes and More.
const ROW_ROOM: f32 = 640.;

/// Why Show me how cannot run on a build to try: the preview does not hold it yet and the Job's slot does not run it, or no step of it has an act.
fn build_how_off(card: &ipc::ThreadReadyToTry) -> Option<&'static str> {
    if !super::ready_card::live(card) {
        Some("Waits until your preview holds this build")
    } else if super::ready_card::Parts::of(card).first_go().is_none() {
        Some(super::ready_card::NO_STEPS)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn show_me_how_on_a_build_in_the_jobs_slot_never_waits_on_his_preview() {
        let mut card = super::super::ready_card::tests::card(r#","state":"open""#);
        card.in_build = false;
        card.in_slot = true;
        assert_ne!(super::build_how_off(&card), Some("Waits until your preview holds this build"), "a build in the Job's own slot is never in his preview");
    }
}
