//! The agent's own `Agent` calls, whose rows carry the subagent each started, and the person's rows
//! written while a foreground one held the turn. armada-d3h.1.
//!
//! **A subagent's calls are never rows of the thread**, which would put its words in the agent's
//! mouth: its latest call is a line on the `Agent` row, put again by id.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use ipc::{Instant, SessionRow, ToolSubagent, ToolSubagentState};

use crate::daemon::Fleet;

/// How often a subagent's latest call puts its row again. A subagent can make several calls a second.
const LATEST_EVERY: Duration = Duration::from_secs(1);
/// How many calls are remembered. One that is never answered or settled is dropped oldest first.
const CALLS_AT_MOST: usize = 64;

/// In memory: a Fleet that restarts settles a row it kept from the thread itself.
#[derive(Default)]
pub struct CallRows {
    calls: VecDeque<Call>,
    /// The person's rows put `queued`, to be put again once the agent has read them.
    queued: Vec<SessionRow>,
    /// The rows of calls settled lately, by call: a latest call put outside the lock can land after
    /// one, and puts it again so it does not stand as running.
    settled: VecDeque<(String, SessionRow)>,
    /// The thread's stored rows were swept for words held before this Fleet started, which `queued` never saw.
    swept: bool,
}

struct Call {
    call: String,
    background: bool,
    answered: bool,
    row: Option<Drawn>,
    put_at: Option<std::time::Instant>,
    /// A latest call is held for [`LATEST_EVERY`], and one put is on its way.
    owed: bool,
    /// The mod told of the subagent before the stream drew its call: the two come by different pipes.
    early: Option<ToolSubagent>,
}

struct Drawn {
    id: String,
    at: Instant,
    text: String,
    description: Option<String>,
    subagent: Option<ToolSubagent>,
}

impl Drawn {
    fn row(&self) -> SessionRow {
        SessionRow::Tool {
            id: self.id.clone(),
            at: self.at.clone(),
            text: self.text.clone(),
            description: self.description.clone(),
            subagent: self.subagent.clone(),
            image: None,
            message: None,
        }
    }
}

/// What a subagent's latest call asks of its row.
pub enum Latest {
    Put(SessionRow),
    After(Duration),
    Held,
}

impl CallRows {
    pub fn spawned(&mut self, call: &str, background: bool) {
        self.call(call).background = background;
    }

    /// The call `call`, remembered from now where it was not. One the stream has not named yet is
    /// taken as background, so it holds no turn until it is.
    fn call(&mut self, call: &str) -> &mut Call {
        if let Some(at) = self.calls.iter().position(|one| one.call == call) {
            return &mut self.calls[at];
        }
        let one = Call { call: call.to_string(), background: true, answered: false, row: None, put_at: None, owed: false, early: None };
        self.calls.push_back(one);
        while self.calls.len() > CALLS_AT_MOST {
            self.calls.pop_front();
        }
        self.calls.back_mut().expect("a call was just pushed")
    }

    /// The agent's own call was drawn as row `id`: the row to put, where the call started a subagent.
    pub fn drawn(&mut self, call: &str, id: &str, at: &Instant, text: &str, description: Option<&str>) -> Option<SessionRow> {
        let one = self.calls.iter_mut().find(|one| one.call == call)?;
        let subagent = one.early.take();
        if subagent.is_some() {
            one.put_at = Some(std::time::Instant::now());
        }
        let drawn = Drawn {
            id: id.to_string(),
            at: at.clone(),
            text: text.to_string(),
            description: description.map(str::to_string),
            subagent,
        };
        let row = drawn.row();
        one.row = Some(drawn);
        Some(row)
    }

    /// A foreground subagent call is drawn and has not returned, so the CLI holds what the person writes.
    pub fn holds_the_turn(&self) -> bool {
        self.calls.iter().any(|one| !one.background && !one.answered && one.row.is_some())
    }

    pub fn queued(&mut self, row: SessionRow) {
        self.queued.push(row);
    }

    /// Whether a row of the person's is held behind the turn: what `send_now` cuts the turn off for.
    pub fn holds_his_words(&self) -> bool {
        !self.queued.is_empty()
    }

    /// The agent's own call `call` returned. The person's held rows, once nothing holds the turn and
    /// the agent takes words mid-turn (`takes_words`); one that does not reads them when the turn ends.
    pub fn answered(&mut self, call: &str, takes_words: bool) -> Vec<SessionRow> {
        if let Some(one) = self.calls.iter_mut().find(|one| one.call == call) {
            one.answered = true;
        }
        match self.reads_now(takes_words) {
            true => self.read(),
            false => Vec::new(),
        }
    }

    /// Whether the agent reads the person's held rows with a call's answer: it takes words mid-turn
    /// (`takes_words`) and nothing holds the turn.
    pub fn reads_now(&self, takes_words: bool) -> bool {
        takes_words && !self.holds_the_turn()
    }

    /// Whether the stored rows are yet to be swept for words held across a restart: true the first time.
    pub fn sweep_due(&mut self) -> bool {
        !std::mem::replace(&mut self.swept, true)
    }

    /// The person's held rows, read: the turn ended, or the process went.
    pub fn read(&mut self) -> Vec<SessionRow> {
        std::mem::take(&mut self.queued)
            .into_iter()
            .map(|mut row| {
                if let SessionRow::Message { queued, .. } = &mut row {
                    *queued = false;
                }
                row
            })
            .collect()
    }

    /// The person edited a row held here: the row put again once the agent has read it carries the
    /// new words. `false` where no row of `id` is held.
    pub fn edited(&mut self, id: &str, words: &str, at: &Instant) -> bool {
        let held = self.queued.iter_mut().find(|row| row.id() == id);
        match held {
            Some(SessionRow::Message { text, edited_at, .. }) => {
                *text = words.to_string();
                *edited_at = Some(at.clone());
                true
            }
            _ => false,
        }
    }

    /// The subagent call `call` started, running. Its row, where the call was drawn; else it waits for the row.
    pub fn started(&mut self, call: &str, subagent: ToolSubagent) -> Option<SessionRow> {
        if let Some(row) = self.resumed(call, &subagent) {
            return Some(row);
        }
        let one = self.call(call);
        let Some(drawn) = one.row.as_mut() else {
            one.early = Some(subagent);
            return None;
        };
        drawn.subagent = Some(subagent);
        one.put_at = Some(std::time::Instant::now());
        Some(drawn.row())
    }

    /// A settled subagent running again, sent a message or woken. No new `Agent` row draws it, so the row of
    /// the call that first started it runs again, remembered under that call. None where `call` drew a row
    /// of its own, or no settled row carries the subagent.
    fn resumed(&mut self, call: &str, subagent: &ToolSubagent) -> Option<SessionRow> {
        if self.calls.iter().any(|one| one.call == call && one.row.is_some()) {
            return None;
        }
        let at = self.settled.iter().rposition(|(_, row)| subagent_of(row).as_deref() == Some(subagent.id.as_str()))?;
        let (first, row) = self.settled.remove(at)?;
        let SessionRow::Tool { id, at, text, description, subagent: Some(was), .. } = row else { return None };
        let again = ToolSubagent { state: ToolSubagentState::Running, since: subagent.since.clone(), latest: None, ended: None, report: None, ..was };
        let one = self.call(&first);
        one.row = Some(Drawn { id, at, text, description, subagent: Some(again) });
        one.put_at = Some(std::time::Instant::now());
        one.row.as_ref().map(Drawn::row)
    }

    pub fn latest(&mut self, call: &str, latest: String, now: std::time::Instant) -> Latest {
        let Some(one) = self.calls.iter_mut().find(|one| one.call == call) else { return Latest::Held };
        let Some(subagent) = one.row.as_mut().and_then(|drawn| drawn.subagent.as_mut()) else { return Latest::Held };
        if subagent.state != ToolSubagentState::Running {
            return Latest::Held;
        }
        subagent.latest = Some(latest);
        if one.owed {
            return Latest::Held;
        }
        let since = one.put_at.map_or(LATEST_EVERY, |at| now.saturating_duration_since(at));
        if since < LATEST_EVERY {
            one.owed = true;
            return Latest::After(LATEST_EVERY - since);
        }
        one.put_at = Some(now);
        one.row.as_ref().map_or(Latest::Held, |drawn| Latest::Put(drawn.row()))
    }

    /// The put a held latest call was waiting for, unless it settled meanwhile.
    pub fn owed(&mut self, call: &str, now: std::time::Instant) -> Option<SessionRow> {
        let one = self.calls.iter_mut().find(|one| one.call == call && one.owed)?;
        one.owed = false;
        one.put_at = Some(now);
        let drawn = one.row.as_ref()?;
        drawn.subagent.as_ref().filter(|subagent| subagent.state == ToolSubagentState::Running)?;
        Some(drawn.row())
    }

    /// Subagent `target` settled, with what it handed back where it finished. Its row, where this Fleet
    /// drew it; the call is forgotten.
    pub fn settled(
        &mut self,
        target: &str,
        state: ToolSubagentState,
        ended: &Instant,
        report: Option<String>,
    ) -> Option<SessionRow> {
        let at = self.calls.iter().position(|one| {
            one.row.as_ref().and_then(|drawn| drawn.subagent.as_ref()).is_some_and(|subagent| subagent.id == target)
        })?;
        let mut one = self.calls.remove(at)?;
        let drawn = one.row.as_mut()?;
        let subagent = drawn.subagent.as_mut()?;
        subagent.state = state;
        subagent.ended = Some(ended.clone());
        subagent.report = report;
        let row = drawn.row();
        self.settled.push_back((one.call, row.clone()));
        while self.settled.len() > CALLS_AT_MOST {
            self.settled.pop_front();
        }
        Some(row)
    }

    /// The settled row of call `call`, where it settled while its latest call was being put.
    pub fn settled_since(&self, call: &str) -> Option<SessionRow> {
        self.settled.iter().find(|(one, _)| one == call).map(|(_, row)| row.clone())
    }

    /// The process went, and every call with it.
    pub fn forgotten(&mut self) {
        self.calls.clear();
    }
}

/// The id of the subagent a call's `row` carries, which `get_session_subagent` takes.
fn subagent_of(row: &SessionRow) -> Option<String> {
    match row {
        SessionRow::Tool { subagent: Some(subagent), .. } => Some(subagent.id.clone()),
        _ => None,
    }
}

/// `row`, settled, where it is a call whose subagent `pick` names and is still running.
fn settled_row(
    row: SessionRow,
    pick: impl Fn(&str) -> bool,
    state: ToolSubagentState,
    ended: &Instant,
    report: &Option<String>,
) -> Option<SessionRow> {
    match row {
        SessionRow::Tool { id, at, text, description, subagent: Some(mut subagent), image, message }
            if subagent.state == ToolSubagentState::Running && pick(&subagent.id) =>
        {
            subagent.state = state;
            subagent.ended = Some(ended.clone());
            subagent.report = report.clone();
            Some(SessionRow::Tool { id, at, text, description, subagent: Some(subagent), image, message })
        }
        _ => None,
    }
}

impl Fleet {
    /// The mod told of subagent `target`, started by the agent's call `call`: that call's row carries it.
    pub async fn subagent_started(&self, id: &str, target: &str, call: &str, detail: &BTreeMap<String, String>) {
        let runtime = self.hosts().of(id);
        let row = {
            let mut state = runtime.state();
            let agent_type = detail.get("type").cloned().or_else(|| state.spawns.kind_of(call).map(str::to_string));
            let subagent = ToolSubagent {
                id: target.to_string(),
                agent_type,
                task: detail.get("description").cloned().unwrap_or_default(),
                latest: None,
                state: ToolSubagentState::Running,
                since: self.instant(),
                ended: None,
                report: None,
            };
            state.call_rows.started(call, subagent)
        };
        if let Some(row) = row {
            self.row_put(id, row).await;
        }
    }

    /// Subagent `call`'s latest call, `latest`: its row is put again at most every [`LATEST_EVERY`].
    pub async fn subagent_called(self: &Arc<Self>, id: &str, call: &str, latest: String) {
        let runtime = self.hosts().of(id);
        let now = std::time::Instant::now();
        let said = runtime.state().call_rows.latest(call, latest, now);
        match said {
            Latest::Put(row) => self.latest_put(id, call, row).await,
            Latest::After(wait) => {
                let (fleet, id, call) = (Arc::clone(self), id.to_string(), call.to_string());
                tokio::spawn(async move {
                    tokio::time::sleep(wait).await;
                    let row = fleet.hosts().of(&id).state().call_rows.owed(&call, std::time::Instant::now());
                    if let Some(row) = row {
                        fleet.latest_put(&id, &call, row).await;
                    }
                });
            }
            Latest::Held => {}
        }
    }

    /// A running row put outside the lock: where its subagent settled meanwhile, the settled row again.
    async fn latest_put(&self, id: &str, call: &str, row: SessionRow) {
        let moved = subagent_of(&row);
        self.row_put(id, row).await;
        self.subagent_moved(id, moved);
        let settled = self.hosts().of(id).state().call_rows.settled_since(call);
        if let Some(row) = settled {
            self.row_put(id, row).await;
        }
    }

    /// Subagent `target` settled as `state`. **A row this Fleet did not draw is read off the thread**,
    /// so one a restart of Fleet came between still settles.
    pub async fn subagent_settled(&self, id: &str, target: &str, state: ToolSubagentState) {
        let ended = self.instant();
        let report = match state {
            ToolSubagentState::Finished => self.subagent_report(id, target).await,
            ToolSubagentState::Running | ToolSubagentState::CutOff => None,
        };
        let kept = self.hosts().of(id).state().call_rows.settled(target, state, &ended, report.clone());
        let rows = match kept {
            Some(row) => vec![row],
            None => self.running_rows(id, |one| one == target, state, &ended, report).await,
        };
        for row in rows {
            let moved = subagent_of(&row);
            self.row_put(id, row).await;
            self.subagent_moved(id, moved);
        }
    }

    /// **The parent's turn is over, so a subagent row still `running` whose own transcript ended is
    /// settled: cut off where it ended on the interrupt line, finished otherwise.** A subagent its parent
    /// stopped with `TaskStop` ends on that line and no `SubagentStop` follows, and the turn's end settles
    /// its attachment without a row (`readiness::turn_ended`): the row stood running for good (12 Nov 2026).
    pub async fn subagents_stopped(&self, id: &str) {
        let Ok(rows) = self.rows_of(id).await else { return };
        let running: Vec<String> = rows
            .iter()
            .filter_map(|row| match row {
                SessionRow::Tool { subagent: Some(subagent), .. } if subagent.state == ToolSubagentState::Running => {
                    Some(subagent.id.clone())
                }
                _ => None,
            })
            .collect();
        if running.is_empty() {
            return;
        }
        let (home, session) = (self.host().home.clone(), id.to_string());
        let ended = tokio::task::spawn_blocking(move || {
            running
                .into_iter()
                .filter(|target| adapters::terminal_thread::subagent_ended(&home, &session, target))
                .map(|target| {
                    let state = if adapters::terminal_thread::subagent_cut_off(&home, &session, &target) {
                        ToolSubagentState::CutOff
                    } else {
                        ToolSubagentState::Finished
                    };
                    (target, state)
                })
                .collect::<Vec<_>>()
        })
        .await
        .unwrap_or_default();
        for (target, state) in ended {
            self.subagent_settled(id, &target, state).await;
        }
    }

    /// What subagent `target` handed back, read off its transcript as `get_session_subagent` reads it.
    /// None where the transcript is not there or cannot be read.
    async fn subagent_report(&self, id: &str, target: &str) -> Option<String> {
        let home = self.host().home.clone();
        let threads = self.hosts().terminals().threads();
        let (session, subagent) = (id.to_string(), target.to_string());
        tokio::task::spawn_blocking(move || {
            let file = adapters::terminal_thread::find_subagent(&home, &session, &subagent)?;
            threads.subagent(&file, &session, &subagent).ok()?.report
        })
        .await
        .ok()
        .flatten()
    }

    /// Tell clients holding subagent `moved`'s thread that it moved.
    fn subagent_moved(&self, id: &str, moved: Option<String>) {
        if let Some(subagent_id) = moved {
            self.publish(ipc::Event::SessionSubagent(ipc::SessionSubagentChanged {
                session_id: ipc::SessionId::carried(id),
                subagent_id,
            }));
        }
    }

    /// The process went: every subagent still running on the thread is cut off, and the person's
    /// held rows are read, since what was written to the process is gone or sent again.
    pub async fn calls_let_go(&self, id: &str) {
        let read = {
            let runtime = self.hosts().of(id);
            let mut state = runtime.state();
            state.call_rows.forgotten();
            state.call_rows.read()
        };
        let ended = self.instant();
        let cut = self.running_rows(id, |_| true, ToolSubagentState::CutOff, &ended, None).await;
        for row in read.into_iter().chain(cut) {
            let moved = subagent_of(&row);
            self.row_put(id, row).await;
            self.subagent_moved(id, moved);
        }
    }

    /// The agent read the person's words, `read` being the rows just put: a row stored `queued` that this
    /// Fleet does not hold, since it restarted while the CLI held it, was read too. Once per thread.
    pub async fn forgotten_words_read(&self, id: &str, read: &[SessionRow]) {
        if !self.hosts().of(id).state().call_rows.sweep_due() {
            return;
        }
        let Ok(rows) = self.rows_of(id).await else { return };
        let held = rows.into_iter().filter(|row| matches!(row, SessionRow::Message { queued: true, .. }));
        for mut row in held.filter(|row| read.iter().all(|put| put.id() != row.id())) {
            if let SessionRow::Message { queued, .. } = &mut row {
                *queued = false;
            }
            self.row_put(id, row).await;
        }
    }

    async fn running_rows(
        &self,
        id: &str,
        pick: impl Fn(&str) -> bool,
        state: ToolSubagentState,
        ended: &Instant,
        report: Option<String>,
    ) -> Vec<SessionRow> {
        let Ok(rows) = self.rows_of(id).await else { return Vec::new() };
        rows.into_iter().filter_map(|row| settled_row(row, &pick, state, ended, &report)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running(since: &Instant) -> ToolSubagent {
        ToolSubagent {
            id: "a7".into(),
            agent_type: Some("bridge-engineer".into()),
            task: "Make the thread resizable".into(),
            latest: None,
            state: ToolSubagentState::Running,
            since: since.clone(),
            ended: None,
            report: None,
        }
    }

    fn state_of(row: &SessionRow) -> Option<ToolSubagentState> {
        match row {
            SessionRow::Tool { subagent: Some(subagent), .. } => Some(subagent.state),
            _ => None,
        }
    }

    /// The order the thread cannot be made to keep: [`Fleet::subagent_called`] takes the running row under
    /// the lock and puts it after letting go, and a settle comes between.
    #[test]
    fn a_latest_call_put_after_its_subagent_settled_is_followed_by_the_settled_row() {
        let at = Instant::carried("2026-10-29T13:48:29Z");
        let mut rows = CallRows::default();
        rows.spawned("toolu_50", false);
        rows.drawn("toolu_50", "r1", &at, "Agent Make the thread resizable", None);
        rows.started("toolu_50", running(&at));

        let later = std::time::Instant::now() + LATEST_EVERY * 2;
        let Latest::Put(taken) = rows.latest("toolu_50", "Bash pnpm vitest run".into(), later) else {
            panic!("a latest call a second after the last put is put at once")
        };
        assert_eq!(state_of(&taken), Some(ToolSubagentState::Running));

        let ended = Instant::carried("2026-10-29T14:02:46Z");
        rows.settled("a7", ToolSubagentState::CutOff, &ended, None).expect("the row this Fleet drew");

        let after = rows.settled_since("toolu_50").expect("the running row put late is put again settled");
        assert_eq!(after.id(), taken.id(), "the same row");
        let SessionRow::Tool { subagent: Some(subagent), .. } = after else { panic!("a subagent's row: {after:?}") };
        assert_eq!((subagent.state, subagent.ended), (ToolSubagentState::CutOff, Some(ended)));
    }

    /// The agent sent a finished subagent a message, so it ran again with no `Agent` call of its own: its
    /// first row stood `finished` and no thread showed it running (14 Nov 2026).
    #[test]
    fn a_subagent_sent_a_message_after_it_settled_runs_again_on_its_first_row() {
        let at = Instant::carried("2026-11-14T00:26:49Z");
        let mut rows = CallRows::default();
        rows.spawned("toolu_50", false);
        rows.drawn("toolu_50", "r1", &at, "Agent Build Needs you take A", None);
        rows.started("toolu_50", running(&at));
        let ended = Instant::carried("2026-11-14T01:15:49Z");
        rows.settled("a7", ToolSubagentState::Finished, &ended, Some("Built".into())).expect("the row this Fleet drew");

        // The SendMessage call was drawn before the mod told of the subagent, so no call of this Fleet's holds it.
        let again = Instant::carried("2026-11-14T01:16:12Z");
        let row = rows.started("toolu_51", running(&again)).expect("the first row, running again");
        assert_eq!(row.id(), "r1");
        let SessionRow::Tool { subagent: Some(subagent), .. } = &row else { panic!("a subagent's row: {row:?}") };
        assert_eq!((subagent.state, &subagent.since, &subagent.ended, &subagent.report), (ToolSubagentState::Running, &again, &None, &None));

        let done = Instant::carried("2026-11-14T01:59:20Z");
        let settled = rows.settled("a7", ToolSubagentState::Finished, &done, None).expect("its row is held again, so it settles again");
        assert_eq!((settled.id(), state_of(&settled)), ("r1", Some(ToolSubagentState::Finished)));
    }
}
