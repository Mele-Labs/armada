//! The first mate's Record: every act it made through Fleet's door (`list_first_mate_acts`), with Undo on what can still be
//! undone (`undo_first_mate_act`): what he can still undo on top, the newest first, and the rest folded under Earlier. Reads
//! are not acts and never show. A catch-up card stands over them only where there is a catch-up sentence, which the wire does
//! not carry yet. Approved 2 Dec 2026 (the Record tab) and 3 Dec (the long Record); his notes of 3 Dec on #4291 took the card
//! of every call away and gave each act its own words.

use chrono::{DateTime, Local};
use gpui::{px, AnyElement, Task};
use gpui_component::input::{Input, InputState};
use ipc::{FirstMateAct, FirstMateActOutcome, UndoChoice, UndoFirstMateAct};

use super::*;

/// When he last looked at the Record, per project: the catch-up holds what came after.
fn seen_key(project: &str) -> String {
    format!("first-mate:seen:{project}")
}

/// Fleet's refusal of a read of what his other Mac keeps while the link to it is down.
const MAC_UNREACHABLE: &str = "fleet.other_mac_unreachable";

/// What an Undo of an act needs from him, by its operation, as `undo_first_mate_act` has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Needs {
    Nothing,
    /// His real answer, sent to the Job.
    Answer,
    /// What becomes of a Job it started.
    Choice,
    /// It cannot be undone.
    Never,
}

pub(super) fn needs(act: &FirstMateAct) -> Needs {
    match (act.operation.as_str(), act.detail.as_deref()) {
        ("pause_session" | "wait_on_job" | "set_hold" | "lift_hold" | "tell_session", _) => Needs::Nothing,
        // A start it folded, dropped or queued goes back to held; one it started or filed is past undoing.
        ("settle_start", Some("folded" | "dropped" | "queued")) => Needs::Nothing,
        ("command_started_sessions" | "answer" | "approve", _) => Needs::Answer,
        ("start_another_session", _) => Needs::Choice,
        _ => Needs::Never,
    }
}

/// When a wake comes, from the `at` or `daily_at` it was set with: a daily one every day at its time, a once one at its
/// local time.
fn wake_at(detail: &str) -> String {
    match DateTime::parse_from_rfc3339(detail) {
        Ok(at) => format!("at {}", at.with_timezone(&Local).format("%H:%M")),
        Err(_) => format!("every day at {detail}"),
    }
}

/// Whether he can still undo the act: Fleet did it, he has not undone it, and its operation has an Undo.
pub(super) fn undoable(act: &FirstMateAct) -> bool {
    act.outcome == FirstMateActOutcome::Done && act.undone_at.is_none() && needs(act) != Needs::Never
}

/// The act as one line, by its operation: `words` is the message, the rule or the started Job's title where Fleet keeps
/// those, and the call's body otherwise, which is left out.
pub(super) fn line(act: &FirstMateAct, job: Option<&str>) -> String {
    let job = job.unwrap_or("a Job");
    let words = act.words.trim();
    match act.operation.as_str() {
        "tell_session" => format!("Told {job}: {words}"),
        "command_started_sessions" => format!("Answered {job} for you: {words}"),
        "answer" => format!("Answered {job} for you"),
        "approve" => format!("Approved for you in {job}"),
        "set_hold" => format!("Held: {words}"),
        "lift_hold" => format!("Lifted the hold: {words}"),
        "start_another_session" if act.outcome == FirstMateActOutcome::Done => format!("Started {words}"),
        "start_another_session" => "Started a Job".to_string(),
        "pause_session" => format!("Paused {job}"),
        "resume_session" => format!("Resumed {job}"),
        "wait_on_job" => format!("Made {job} wait"),
        "stop_session" => format!("Stopped {job}'s turn"),
        // A start a Job asked for: `job` is the Job that asked, `words` the start's title.
        "settle_start" => match act.detail.as_deref() {
            Some("queued") if words.starts_with("Queued") => words.to_string(),
            Some("queued") => format!("Queued past the cap, {words}"),
            Some("started") => format!("Started {words}, for {job}"),
            Some("allowed") => format!("Let {job} start {words}"),
            Some("folded") => format!("Folded {words} into a running Job, for {job}"),
            Some("filed") => format!("Filed {words}, for {job}"),
            Some("dropped") => format!("Dropped {words}, for {job}"),
            _ => format!("Settled {words}, for {job}"),
        },
        "set_reminder" => match act.detail.as_deref() {
            Some(at) => format!("Set itself a wake {}: {words}", wake_at(at)),
            None => format!("Set itself a wake: {words}"),
        },
        "drop_reminder" => format!("Dropped a wake: {words}"),
        "set_errand" => format!("Took an errand: {}", own_words(act)),
        "end_errand" => format!("Ended an errand: {}", own_words(act)),
        "dispute_fleet" => format!("Disputed a Fleet notice: {}", own_words(act)),
        "report_bug" => format!("Reported a bug in Armada: {}", own_words(act)),
        // A kind with no label of its own reads as its own words, never a stock line.
        other => {
            let words = own_words(act);
            if !words.is_empty() {
                return words;
            }
            let mut said = other.replace('_', " ");
            if let Some(first) = said.get(..1) {
                said.replace_range(..1, &first.to_uppercase());
            }
            said
        }
    }
}

/// Whether the call made something happen. Fleet keeps every call the first mate makes through its door, so a read, a list or
/// an ask is kept too; none of them did anything, so none is an act.
pub(super) fn is_act(act: &FirstMateAct) -> bool {
    let operation = act.operation.as_str();
    !(operation == ipc::door::ASKS_A_PERSON || operation == "recall" || ["list_", "get_", "search_"].iter().any(|read| operation.starts_with(read)))
}

/// An act's own words: Fleet keeps the call's body where it has no case for the operation, so the first of its words fields
/// stands for it, and a body with none reads as nothing.
fn own_words(act: &FirstMateAct) -> String {
    let words = act.words.trim();
    if !words.starts_with('{') {
        return words.to_string();
    }
    ["text", "words", "title", "why", "sentence", "summary", "question", "message", "rule"].iter().find_map(|field| field_in(words, field)).unwrap_or_default()
}

/// A string field of a JSON body, by a scan of its text: `"field":"value"`, with `\"` and `\\` read back.
fn field_in(body: &str, field: &str) -> Option<String> {
    let key = format!("\"{field}\"");
    let mut rest = &body[body.find(&key)? + key.len()..];
    rest = rest.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let mut said = String::new();
    let mut chars = rest.chars();
    while let Some(one) = chars.next() {
        match one {
            '"' => return Some(said.trim().to_string()).filter(|said| !said.is_empty()),
            '\\' => match chars.next()? {
                'n' | 't' => said.push(' '),
                other => said.push(other),
            },
            other => said.push(other),
        }
    }
    None
}

/// The Record's state in the first mate's view.
pub(in crate::jobs) struct Record {
    acts: Option<Result<Vec<FirstMateAct>, String>>,
    /// When he last looked before this visit: the catch-up holds what came after.
    since: Option<DateTime<Local>>,
    earlier: bool,
    /// The act whose Undo asks for his answer or his choice, open under it.
    asking: Option<String>,
    answer: Entity<InputState>,
    undoing: Option<String>,
    refused: Option<(String, String)>,
    /// The record is kept on his other Mac and the link to it is down, so it could not be read (`MAC_UNREACHABLE`).
    away: bool,
    /// Acts opened to their whole words and refusal; each is cut to two lines until he does.
    opened: std::collections::HashSet<String>,
    /// Your notes in place of its acts, and the notes as Fleet answered.
    mine: bool,
    notes: Option<Result<Vec<ipc::FirstMateNote>, String>>,
    _read: Option<Task<()>>,
    _undo: Option<Task<()>>,
    _notes: Option<Task<()>>,
}

impl Record {
    pub(super) fn new(window: &mut Window, cx: &mut Context<MateView>) -> Record {
        let answer = cx.new(|cx| InputState::new(window, cx).placeholder("Your real answer"));
        Record { acts: None, since: None, earlier: false, asking: None, answer, undoing: None, refused: None, away: false, opened: Default::default(), mine: false, notes: None, _read: None, _undo: None, _notes: None }
    }
}

impl MateView {
    fn project(&self, cx: &App) -> Option<String> {
        self.record(cx)?.hosted.as_ref()?.project.clone()
    }

    /// The Record opens: its acts are read, and the catch-up holds what came after his last look, which is now.
    pub(super) fn open_record(&mut self, cx: &mut Context<Self>) {
        let Some(project) = self.project(cx) else { return };
        if let Some(mock) = Self::mock(cx) {
            self.log.acts.get_or_insert(Ok(mock.acts));
            self.log.since = mock.seen.as_deref().and_then(|at| DateTime::parse_from_rfc3339(at).ok()).map(|at| at.with_timezone(&Local));
            return;
        }
        let key = seen_key(&project);
        self.log.since = crate::drafts::kept(&key, cx).and_then(|at| DateTime::parse_from_rfc3339(&at).ok()).map(|at| at.with_timezone(&Local));
        crate::drafts::keep(&key, &Local::now().to_rfc3339(), cx);
        let Some(port) = self.list.upgrade().and_then(|list| list.read(cx).port(cx)) else { return };
        let route = format!("/projects/project/{project}/first_mate/acts");
        // Whether the refusal is the link to the Mac that keeps it being down.
        let read = cx.background_executor().spawn(async move {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| (false, why.to_string()))?;
            match runtime.block_on(crate::transport::get(port, &route)).map_err(|why| (false, why))? {
                (200, bytes) => ipc::decode::<ipc::FirstMateActs>("FirstMateActs", &bytes).map(|acts| acts.acts).map_err(|why| (false, why.to_string())),
                (status, bytes) => {
                    let refused = crate::refusal::Refusal::read("GET", &route, status, &bytes);
                    Err((refused.code.as_deref() == Some(MAC_UNREACHABLE), refused.to_string()))
                }
            }
        });
        self.log._read = Some(cx.spawn(async move |this, cx| {
            let acts = read.await;
            let _ = this.update(cx, |this, cx| {
                this.log.away = acts.as_ref().err().is_some_and(|(away, _)| *away);
                this.log.acts = Some(acts.map_err(|(_, why)| why));
                cx.notify();
            });
        }));
    }

    /// Your notes: every note he left, with what the first mate did with it.
    fn show_notes(&mut self, mine: bool, cx: &mut Context<Self>) {
        self.log.mine = mine;
        cx.notify();
        if !mine {
            return;
        }
        if let Some(mock) = Self::mock(cx) {
            self.log.notes = Some(Ok(mock.notes));
            return;
        }
        let Some(port) = self.list.upgrade().and_then(|list| list.read(cx).port(cx)) else { return };
        let read = cx.background_executor().spawn(crate::annotate::settled::read(port));
        self.log._notes = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| {
                this.log.notes = Some(read);
                cx.notify();
            });
        }));
    }

    fn render_notes(&self, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let project = self.project(cx);
        let notes = match &self.log.notes {
            None => return div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child("Reading your notes").into_any_element(),
            Some(Err(why)) => return div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::STATUS_COMPLETED_FAILED)).child(why.clone()).into_any_element(),
            Some(Ok(notes)) => notes.clone(),
        };
        let mut mine: Vec<ipc::FirstMateNote> = notes.into_iter().filter(|note| note.kind == ipc::NoteKind::Annotation && (note.project.is_none() || note.project == project)).collect();
        mine.reverse();
        if mine.is_empty() {
            return div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child("No notes yet").into_any_element();
        }
        let rows: Vec<AnyElement> = mine
            .iter()
            .map(|note| {
                let outcome = crate::annotate::settled::outcome_line(note, |id| self.job_title(Some(id), cx));
                let when = DateTime::parse_from_rfc3339(&note.held_at).ok().map(|at| crate::settings::time::clock(at.with_timezone(&Local))).unwrap_or_default();
                labelled(
                    div()
                        .id(SharedString::from(format!("note-{}", note.id)))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_3))
                        .py(px(6.))
                        .border_t(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(token::BORDER_SUBTLE))
                        .text_size(look.length(token::TEXT_XS))
                        .child(glyph("map-pin", look.length(token::SPACE_3), look.color(token::ACCENT)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(div().truncate().child(note.title.clone()))
                                .child(div().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_MUTED)).child(outcome.clone())),
                        )
                        .child(div().flex_none().w(look.length(token::SPACE_12) * 1.75).whitespace_nowrap().text_right().text_color(look.color(token::FG_SUBTLE)).child(when)),
                    Role::ListItem,
                    format!("{}: {outcome}", note.title),
                )
                .into_any_element()
            })
            .collect();
        div().flex().flex_col().children(rows).into_any_element()
    }

    /// What it did, or your notes.
    fn render_filter(&self, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let chip = |id: &'static str, name: &'static str, mine: bool, cx: &mut Context<Self>| {
            let on = self.log.mine == mine;
            labelled(
                div()
                    .id(id)
                    .px(look.length(token::SPACE_3))
                    .py(px(2.))
                    .rounded_full()
                    .text_size(look.length(token::TEXT_2XS))
                    .cursor_pointer()
                    .when(on, |chip| chip.bg(look.color(token::BG_OVERLAY)).text_color(look.color(token::FG_DEFAULT)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))))
                    .when(!on, |chip| chip.text_color(look.color(token::FG_MUTED)).hover(|style| style.text_color(look.color(token::FG_DEFAULT))))
                    .on_click(cx.listener(move |this, _, _, cx| this.show_notes(mine, cx)))
                    .child(name),
                Role::RadioButton,
                name,
            )
        };
        labelled(
            div().id("record-filter").flex().gap(look.length(token::SPACE_1)).child(chip("record-acts", "What it did", false, cx)).child(chip("record-notes", "Your notes", true, cx)),
            Role::RadioGroup,
            "Show",
        )
        .into_any_element()
    }

    /// Undo on an act: one that needs his answer or his choice opens them under it first.
    fn undo(&mut self, act: &FirstMateAct, window: &mut Window, cx: &mut Context<Self>) {
        match needs(act) {
            Needs::Never => {}
            Needs::Nothing => self.send_undo(act.id.clone(), UndoFirstMateAct::default(), cx),
            Needs::Answer | Needs::Choice => {
                self.log.asking = Some(act.id.clone());
                self.log.refused = None;
                self.log.answer.update(cx, |input, cx| input.set_value(String::new(), window, cx));
                if needs(act) == Needs::Answer {
                    let focus = self.log.answer.read(cx).focus_handle(cx);
                    window.focus(&focus, cx);
                }
                cx.notify();
            }
        }
    }

    fn send_undo(&mut self, id: String, undo: UndoFirstMateAct, cx: &mut Context<Self>) {
        self.log.undoing = Some(id.clone());
        self.log.refused = None;
        cx.notify();
        let Some(project) = self.project(cx) else { return };
        let port = self.list.upgrade().and_then(|list| list.read(cx).port(cx));
        let Some(port) = port else {
            // On mock data the act reads undone at once, as Fleet answers it.
            if let Some(Ok(acts)) = self.log.acts.as_mut() {
                for act in acts.iter_mut().filter(|act| act.id == id) {
                    act.undone_at = Some(Local::now().to_rfc3339());
                }
            }
            self.log.undoing = None;
            self.log.asking = None;
            return;
        };
        let route = format!("/projects/project/{project}/first_mate/acts/{id}/undo");
        let Ok(body) = ipc::encode(&undo) else { return };
        let sent = cx.background_executor().spawn(async move {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
            match runtime.block_on(crate::transport::post(port, &route, body))? {
                (status, bytes) if (200..300).contains(&status) => ipc::decode::<FirstMateAct>("FirstMateAct", &bytes).map_err(|why| why.to_string()),
                (status, bytes) => Err(crate::refusal::Refusal::read("POST", &route, status, &bytes).to_string()),
            }
        });
        self.log._undo = Some(cx.spawn(async move |this, cx| {
            let answered = sent.await;
            let _ = this.update(cx, |this, cx| {
                this.log.undoing = None;
                match answered {
                    Ok(done) => {
                        if let Some(Ok(acts)) = this.log.acts.as_mut() {
                            for act in acts.iter_mut().filter(|act| act.id == done.id) {
                                *act = done.clone();
                            }
                        }
                        this.log.asking = None;
                    }
                    Err(why) => this.log.refused = Some((id, why)),
                }
                cx.notify();
            });
        }));
    }

    fn job_title(&self, job: Option<&str>, cx: &App) -> Option<String> {
        let id = job?;
        let list = self.list.upgrade()?;
        let list = list.read(cx);
        Some(list.record(id).map(|one| titled(one.title.as_deref())).unwrap_or_else(|| id.to_string()))
    }

    fn render_act(&self, act: &FirstMateAct, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let said = line(act, self.job_title(act.job.as_deref(), cx).as_deref());
        let when = DateTime::parse_from_rfc3339(&act.at).ok().map(|at| crate::settings::time::clock(at.with_timezone(&Local))).unwrap_or_default();
        // A refusal's words go under the act's, where they wrap: beside it, one long unbroken line took the whole row.
        let (state, why): (Option<SharedString>, Option<String>) = match (&act.outcome, &act.undone_at) {
            (FirstMateActOutcome::Refused, _) => (Some("Refused".into()), act.why.clone().filter(|why| !why.trim().is_empty())),
            (_, Some(_)) => (Some("Undone".into()), None),
            _ => (None, None),
        };
        let open = self.log.opened.contains(&act.id);
        let toggled = act.id.clone();
        let can = undoable(act);
        let pending = self.log.undoing.as_deref() == Some(act.id.as_str());
        let undo = can.then(|| {
            let held = act.clone();
            labelled(
                Btn::new(SharedString::from(format!("undo-{}", act.id)), "Undo", Weight::Ghost)
                    .pending(pending)
                    .draw(look, cx)
                    .on_click(cx.listener(move |this, _, window, cx| this.undo(&held, window, cx)))
                    .tooltip(tip("Undo what the first mate did")),
                Role::Button,
                format!("Undo: {said}"),
            )
        });
        let asking = (self.log.asking.as_deref() == Some(act.id.as_str())).then(|| self.render_asking(act, look, cx));
        // Fleet's words when his Undo did not take, on the line he pressed it on.
        let refused = self.log.refused.as_ref().filter(|(id, _)| *id == act.id).map(|(_, why)| {
            labelled(
                div().id(SharedString::from(format!("undo-refused-{}", act.id))).text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::STATUS_COMPLETED_FAILED)).child(why.clone()),
                Role::Alert,
                why.clone(),
            )
        });
        labelled(
            div()
                .id(SharedString::from(format!("act-{}", act.id)))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .py(px(6.))
                .border_t(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(look.length(token::SPACE_3))
                        .text_size(look.length(token::TEXT_XS))
                        .child(
                            // Its words and its refusal, two lines each until he opens the act with a press.
                            div()
                                .id(SharedString::from(format!("act-words-{}", act.id)))
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !this.log.opened.remove(&toggled) {
                                        this.log.opened.insert(toggled.clone());
                                    }
                                    cx.notify();
                                }))
                                .child(div().when(!can, |words| words.text_color(look.color(token::FG_MUTED))).when(!open, |words| words.line_clamp(2).text_ellipsis()).child(said.clone()))
                                .children(why.map(|why: String| {
                                    let line = div().id(SharedString::from(format!("act-why-{}", act.id))).text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::STATUS_COMPLETED_FAILED)).when(!open, |why| why.line_clamp(2).text_ellipsis()).child(why);
                                    labelled(line, Role::Paragraph, "Why it was refused")
                                })),
                        )
                        .children(state.map(|state| div().flex_none().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(state)))
                        .child(div().flex_none().w(look.length(token::SPACE_12) * 1.75).whitespace_nowrap().text_right().text_color(look.color(token::FG_SUBTLE)).child(when))
                        .child(div().flex_none().w(look.length(token::SPACE_12) * 1.5).flex().justify_end().children(undo)),
                )
                .children(asking)
                .children(refused),
            Role::ListItem,
            said,
        )
        .into_any_element()
    }

    /// Under an act whose Undo needs more: his real answer, or what becomes of the Job it started.
    fn render_asking(&self, act: &FirstMateAct, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let id = act.id.clone();
        if needs(act) == Needs::Choice {
            let choice = |name: &'static str, label: &'static str, said: &'static str, choice: UndoChoice, cx: &mut Context<Self>| {
                let id = id.clone();
                labelled(
                    Btn::new(SharedString::from(format!("undo-{name}")), label, Weight::Secondary)
                        .draw(look, cx)
                        .on_click(cx.listener(move |this, _, _, cx| this.send_undo(id.clone(), UndoFirstMateAct { answer: None, choice: Some(choice) }, cx)))
                        .tooltip(tip(said)),
                    Role::Button,
                    label,
                )
            };
            return div()
                .flex()
                .gap(look.length(token::SPACE_2))
                .child(choice("end", "End it", "End the Job it started", UndoChoice::End, cx))
                .child(choice("keep", "Keep its work", "Stop its turn and pause it", UndoChoice::Keep, cx))
                .child(choice("let-go", "Let it run", "Mark it undone and change nothing", UndoChoice::LetGo, cx))
                .into_any_element();
        }
        let ready = !self.log.answer.read(cx).value().trim().is_empty();
        div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(labelled(div().id("undo-answer").flex_1().min_w_0().child(Input::new(&self.log.answer)), Role::TextInput, "Your real answer"))
            .child(labelled(
                Btn::new("undo-send", "Undo and send", Weight::Secondary).disabled(!ready).draw(look, cx).when(ready, |button| {
                    button.on_click(cx.listener(move |this, _, _, cx| {
                        let answer = this.log.answer.read(cx).value().trim().to_string();
                        this.send_undo(id.clone(), UndoFirstMateAct { answer: Some(answer), choice: None }, cx);
                    }))
                }),
                Role::Button,
                "Undo and send",
            ))
            .into_any_element()
    }

    /// The Record: the catch-up card, what he can still undo, and Earlier folded.
    pub(super) fn render_record(&self, cx: &mut Context<Self>) -> AnyElement {
        let look = cx.look().clone();
        let filter = self.render_filter(&look, cx);
        if self.log.mine {
            let notes = self.render_notes(&look, cx);
            return div().flex().flex_col().gap(look.length(token::SPACE_3)).child(filter).child(notes).into_any_element();
        }
        let acts = match &self.log.acts {
            None => return div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child("Reading its record").into_any_element(),
            // Kept on his other Mac with the link down: grey, in Fleet's words, as the row over the list is.
            Some(Err(why)) if self.log.away => {
                return labelled(
                    div()
                        .id("record-away")
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .text_size(look.length(token::TEXT_XS))
                        .text_color(look.color(token::FG_SUBTLE))
                        .child(glyph("unplug", look.length(token::SPACE_3), look.color(token::FG_SUBTLE)))
                        .child(div().min_w_0().child(why.clone())),
                    Role::Status,
                    why.clone(),
                )
                .into_any_element()
            }
            Some(Err(why)) => return div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::STATUS_COMPLETED_FAILED)).child(why.clone()).into_any_element(),
            Some(Ok(acts)) => acts.clone(),
        };
        let (mut still, mut earlier): (Vec<FirstMateAct>, Vec<FirstMateAct>) = acts.into_iter().filter(is_act).partition(undoable);
        still.reverse();
        earlier.reverse();
        let sentence = Self::mock(cx).and_then(|mock| mock.catch_up);
        let since = self.log.since.map(|at| format!("Since {}", crate::settings::time::clock(at))).unwrap_or_else(|| "What it did".to_string());
        let heading = |words: &'static str| div().mt(look.length(token::SPACE_2)).text_size(look.length(token::TEXT_2XS)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_MUTED)).child(words);
        let still_rows: Vec<AnyElement> = still.iter().map(|act| self.render_act(act, &look, cx)).collect();
        let earlier_rows: Vec<AnyElement> = if self.log.earlier { earlier.iter().map(|act| self.render_act(act, &look, cx)).collect() } else { Vec::new() };
        // The catch-up stands only with a sentence of what changed since his last look.
        let card = sentence.map(|sentence| labelled(
            div()
                .id("mate-catch-up")
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .p(look.length(token::SPACE_4))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::OPERATOR_EDGE))
                .bg(look.color(token::OPERATOR_FAINT))
                .child(div().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(since.clone()))
                .child(div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).child(sentence)),
            Role::Region,
            "Catch-up",
        ));
        let fold = (!earlier.is_empty()).then(|| {
            let open = self.log.earlier;
            labelled(
                div()
                    .id("mate-earlier")
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .mt(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_2XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(look.color(token::FG_MUTED))
                    .cursor_pointer()
                    .hover(|style| style.text_color(look.color(token::FG_DEFAULT)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.log.earlier = !this.log.earlier;
                        cx.notify();
                    }))
                    .child(glyph(if open { "chevron-down" } else { "chevron-right" }, look.length(token::SPACE_3), look.color(token::FG_SUBTLE)))
                    .child("Earlier"),
                Role::Button,
                "Earlier",
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .child(div().mb(look.length(token::SPACE_2)).child(filter))
            .children(card)
            .when(still_rows.is_empty() && earlier.is_empty(), |record| record.child(div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child("Nothing yet")))
            .when(!still_rows.is_empty(), |record| record.child(heading("You can still undo")).children(still_rows))
            .children(fold)
            .children(earlier_rows)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(operation: &str, outcome: FirstMateActOutcome, undone: bool) -> FirstMateAct {
        FirstMateAct {
            id: "a1".into(),
            project: "armada".into(),
            at: "2026-12-03T09:00:00Z".into(),
            operation: operation.into(),
            job: Some("s-1".into()),
            words: "Keep the 40 ms tick".into(),
            outcome,
            why: None,
            undone_at: undone.then(|| "2026-12-03T10:00:00Z".into()),
            detail: None,
        }
    }

    fn settled(kind: &str, words: &str) -> FirstMateAct {
        FirstMateAct { operation: "settle_start".into(), words: words.into(), detail: Some(kind.into()), ..act("", FirstMateActOutcome::Done, false) }
    }

    #[test]
    fn only_a_done_act_not_undone_with_an_undo_can_be_undone() {
        assert!(undoable(&act("tell_session", FirstMateActOutcome::Done, false)));
        assert!(!undoable(&act("tell_session", FirstMateActOutcome::Done, true)));
        assert!(!undoable(&act("tell_session", FirstMateActOutcome::Refused, false)));
        assert!(!undoable(&act("set_priority", FirstMateActOutcome::Done, false)));
        assert_eq!(needs(&act("start_another_session", FirstMateActOutcome::Done, false)), Needs::Choice);
        assert_eq!(needs(&act("approve", FirstMateActOutcome::Done, false)), Needs::Answer);
        assert!(undoable(&settled("queued", "Push relay")));
        assert!(undoable(&settled("dropped", "Push relay")));
        assert!(!undoable(&settled("started", "Push relay")));
        assert!(!undoable(&settled("filed", "Push relay")));
        assert!(!undoable(&settled("allowed", "Push relay")));
    }

    #[test]
    fn a_line_names_the_job_and_leaves_out_a_raw_body() {
        assert_eq!(line(&act("tell_session", FirstMateActOutcome::Done, false), Some("Pebble ticks")), "Told Pebble ticks: Keep the 40 ms tick");
        assert_eq!(line(&act("pause_session", FirstMateActOutcome::Done, false), Some("Docs audit")), "Paused Docs audit");
        // A kind with no label reads as its own words, never as its operation and a stock Job.
        assert_eq!(line(&act("set_priority", FirstMateActOutcome::Done, false), Some("Docs audit")), "Keep the 40 ms tick");
    }

    /// His notes of 3 Dec on #4291: every row read "Ask the person, a Job" over a call's raw body, and the reads it made stood
    /// among its acts. A read never shows, and an act with no label reads as its own words.
    #[test]
    fn a_read_is_no_act_and_an_unlabelled_act_reads_as_its_own_words() {
        for read in ["list_jobs", "get_feature_brief", "search_issues", "recall", "ask_the_person"] {
            assert!(!is_act(&act(read, FirstMateActOutcome::Done, false)), "{read} did nothing, so it is no act");
        }
        for done in ["tell_session", "dispute_fleet", "settle_start", "set_priority"] {
            assert!(is_act(&act(done, FirstMateActOutcome::Done, false)), "{done} is an act");
        }
        let body = |operation: &str, words: &str| FirstMateAct { operation: operation.into(), words: words.into(), ..act("", FirstMateActOutcome::Done, false) };
        assert_eq!(line(&body("dispute_fleet", r#"{"notice_words":"Fleet says","why":"It names a \"paused\" Job"}"#), None), r#"Disputed a Fleet notice: It names a "paused" Job"#);
        assert_eq!(line(&body("move_job", r#"{"session_id":"s-1","title":"Pocket sign-in"}"#), None), "Pocket sign-in", "the body's own words");
        assert_eq!(line(&body("move_job", r#"{"session_id":"s-1"}"#), None), "Move job", "a body with no words reads as what it did, with no stock Job");
    }

    #[test]
    fn a_settled_start_and_a_wake_read_as_what_was_done() {
        assert_eq!(line(&settled("queued", "Queued past the cap of 4, Push relay"), Some("Pocket sync")), "Queued past the cap of 4, Push relay");
        assert_eq!(line(&settled("queued", "Push relay"), Some("Pocket sync")), "Queued past the cap, Push relay");
        assert_eq!(line(&settled("dropped", "Push relay"), Some("Pocket sync")), "Dropped Push relay, for Pocket sync");
        let wake = FirstMateAct { operation: "set_reminder".into(), words: "Check the nightly build".into(), detail: Some("07:30".into()), ..act("", FirstMateActOutcome::Done, false) };
        assert_eq!(line(&wake, None), "Set itself a wake every day at 07:30: Check the nightly build");
    }
}
