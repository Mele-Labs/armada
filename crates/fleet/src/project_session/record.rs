//! The first mate's record: every call of a project's first mate through the door that is not a read, kept as it was made,
//! done or refused. **Kept by mechanism at the door** (`api::door`'s `operator_served`), so what the first mate did is not
//! what it says it did. It reads the record back (`list_first_mate_acts`) for a catch-up or a retro, and he undoes an act
//! by its id (`undo`). `.armada/documents/first-mate.html`, *The record*.

use api::{Caller, Refusal};
use ipc::door::{named_in, Call};
use ipc::{FirstMateAct, FirstMateActOutcome, FirstMateActs, SessionHeld, SessionsHeld, SettleStart, StartOutcome, StartedAct, StartedAnswers, StartedCommands};
use store::KeptFirstMateAct;

use super::gate::segments;
use crate::daemon::Fleet;

/// How much of what it said an act keeps.
const WORDS: usize = 2000;

/// Calls a first mate makes that change nothing, so are no act: its hook asking whether a tool call may run, which
/// carries every read it makes, and joining a talk.
const NOT_ACTS: &[&str] = &["ask_the_person", "join_talk"];

/// What the store keeps for an act Fleet did, and for one it refused.
pub(super) const DONE: &str = "done";
const REFUSED: &str = "refused";

/// One act of a call, before it is kept. A call may be several: a batch of commands, or Jobs started together.
struct Draft {
    job: Option<String>,
    words: String,
    outcome: Result<(), String>,
    detail: Option<String>,
    start: Option<String>,
}

/// The held start a `settle_start` named, read as its act is kept: the asking Job, its title, and the building cap where it
/// was queued with as many of the project's Jobs building as the cap allows.
struct Settled {
    id: String,
    job: String,
    title: String,
    past_cap: Option<u32>,
}

/// The `kind` a settle names its outcome by on the wire.
pub(super) fn kind_of(outcome: &StartOutcome) -> &'static str {
    match outcome {
        StartOutcome::Started { .. } => "started",
        StartOutcome::Folded { .. } => "folded",
        StartOutcome::Filed { .. } => "filed",
        StartOutcome::Queued => "queued",
        StartOutcome::Allowed => "allowed",
        StartOutcome::Dropped { .. } => "dropped",
    }
}

fn cut(text: &str) -> String {
    text.chars().take(WORDS).collect()
}

/// What `command_started_sessions` did to a Job, as an Undo reads it back. Anything else is `other`.
fn act_name(act: &StartedAct) -> &'static str {
    match act {
        StartedAct::Answer => "answer",
        StartedAct::Approve => "approve",
        StartedAct::Pause => "pause",
        _ => "other",
    }
}

/// The Jobs a start answered with, each started or refused.
fn started_in(answer: &[u8]) -> Vec<Result<SessionHeld, String>> {
    if let Ok(many) = ipc::decode_body::<SessionsHeld>("jobs started", answer) {
        return many
            .jobs
            .into_iter()
            .map(|one| match (one.held, one.refused) {
                (Some(held), _) => Ok(held),
                (None, Some(refused)) => Err(refused.message),
                (None, None) => Err(String::from("it started no Job")),
            })
            .collect();
    }
    ipc::decode_body::<SessionHeld>("a job started", answer).map(|held| vec![Ok(held)]).unwrap_or_default()
}

/// The acts a call made, from what it asked and how it was answered.
fn drafted(call: &Call, foreseen: Option<String>, settled: Option<Settled>, outcome: Result<&[u8], &str>) -> Vec<Draft> {
    let body = call.body.as_deref().unwrap_or_default();
    let said = |field: &str| named_in(body, field);
    let overall = || -> Result<(), String> { outcome.map(|_| ()).map_err(str::to_string) };
    let one = |job: Option<String>, words: String, detail: Option<String>| vec![Draft { job, words: cut(&words), outcome: overall(), detail, start: None }];
    match call.operation {
        "tell_session" => one(said("session_id"), said("text").unwrap_or_else(|| body.to_string()), None),
        "set_hold" => {
            let made = outcome.ok().and_then(|answer| std::str::from_utf8(answer).ok()).and_then(|answer| named_in(answer, "id"));
            one(None, said("rule").unwrap_or_default(), made)
        }
        "lift_hold" => one(None, foreseen.clone().unwrap_or_default(), foreseen),
        "set_errand" => one(None, said("words").unwrap_or_else(|| body.to_string()), None),
        "end_errand" => one(None, said("why").unwrap_or_else(|| body.to_string()), None),
        "set_reminder" => one(None, said("words").unwrap_or_else(|| body.to_string()), said("at").or_else(|| said("daily_at"))),
        "drop_reminder" => {
            let id = segments(&call.path).get(5).map(|id| id.to_string()).unwrap_or_default();
            one(None, foreseen.unwrap_or(id), Some(String::from("dropped")))
        }
        "settle_start" => {
            let kind = ipc::decode_body::<SettleStart>("a settle", body.as_bytes()).ok().map(|settle| kind_of(&settle.outcome).to_string());
            let Some(settled) = settled else { return one(None, body.to_string(), kind) };
            let words = match settled.past_cap {
                Some(cap) => format!("Queued past the cap of {cap}, {}", settled.title),
                None => settled.title,
            };
            vec![Draft { job: Some(settled.job), words: cut(&words), outcome: overall(), detail: kind, start: Some(settled.id) }]
        }
        "read_item" => one(said("session_id"), said("read").or_else(|| said("area")).unwrap_or_else(|| body.to_string()), said("item")),
        "start_another_session" => match outcome {
            Ok(answer) => {
                let started = started_in(answer);
                if started.is_empty() {
                    return one(None, said("title").unwrap_or_else(|| body.to_string()), None);
                }
                started
                    .into_iter()
                    .map(|each| match each {
                        Ok(held) => Draft { job: Some(held.session_id.as_str().to_string()), words: cut(&held.title), outcome: Ok(()), detail: None, start: None },
                        Err(why) => Draft { job: None, words: cut(&why), outcome: Err(why), detail: None, start: None },
                    })
                    .collect()
            }
            Err(_) => one(None, said("title").unwrap_or_else(|| body.to_string()), None),
        },
        "command_started_sessions" => {
            let Ok(commands) = ipc::decode_body::<StartedCommands>("commands", body.as_bytes()) else {
                return one(None, body.to_string(), None);
            };
            let answers = outcome.ok().and_then(|answer| ipc::decode_body::<StartedAnswers>("answers", answer).ok());
            commands
                .commands
                .into_iter()
                .enumerate()
                .map(|(at, command)| {
                    let each = match (outcome, answers.as_ref().and_then(|answers| answers.commands.get(at))) {
                        (Err(why), _) => Err(why.to_string()),
                        (Ok(_), Some(answer)) => answer.refused.as_ref().map_or(Ok(()), |refused| Err(refused.message.clone())),
                        (Ok(_), None) => Ok(()),
                    };
                    let words = command.text.or(command.why).or(command.choice.map(|choice| format!("option {choice}"))).or(command.item_id).unwrap_or_default();
                    Draft {
                        job: Some(command.session_id.as_str().to_string()),
                        words: cut(&words),
                        outcome: each,
                        detail: Some(act_name(&command.act).to_string()),
                        start: None,
                    }
                })
                .collect()
        }
        _ => one(said("session_id"), plain_words(body, call.operation), None),
    }
}

/// What a call with no reading of its own says, in words: the first field a person would read, or the act's name. Never
/// the call's raw body, which the Record would show him as JSON.
fn plain_words(body: &str, operation: &str) -> String {
    ["title", "text", "message", "why", "sentence", "for"].iter().find_map(|field| named_in(body, field)).unwrap_or_else(|| operation.replace('_', " "))
}

pub(super) fn act_of(kept: KeptFirstMateAct) -> FirstMateAct {
    let outcome = if kept.outcome == REFUSED { FirstMateActOutcome::Refused } else { FirstMateActOutcome::Done };
    FirstMateAct {
        id: kept.id,
        project: kept.project,
        at: kept.at,
        operation: kept.operation,
        job: kept.job,
        words: kept.words,
        detail: kept.detail,
        outcome,
        why: kept.why,
        undone_at: kept.undone_at,
    }
}

impl Fleet {
    /// The first mate's session and its project, where `caller` is one.
    async fn first_mate_placed(&self, caller: &Caller) -> Option<(String, String)> {
        let (session, _) = self.session_placed(caller)?;
        if !self.session_is_the_operator(&session) {
            return None;
        }
        let project = self.operator_project_of(&session).await?;
        Some((session, project))
    }

    /// `Admitting::first_mate_foresees`: what a first mate's call is about to drop, which its act keeps. The rule of the
    /// hold it lifts, and the words of the reminder it drops.
    pub async fn first_mate_foresaw(&self, caller: Caller, call: &Call) -> Option<String> {
        if !matches!(call.operation, "lift_hold" | "drop_reminder") {
            return None;
        }
        let (_, project) = self.first_mate_placed(&caller).await?;
        // `/projects/project/:project/holds/:hold/lift` and `/projects/project/:project/first_mate/reminders/:reminder/drop`.
        let path = segments(&call.path);
        let lifts = call.operation == "lift_hold";
        let id = *path.get(if lifts { 4 } else { 5 })?;
        let store = self.store().lock().await;
        match lifts {
            true => store.project_holds(&project).ok()?.into_iter().find(|one| one.id == id).map(|one| one.rule),
            false => store.first_mate_reminders_of(&project).ok()?.into_iter().find(|one| one.id == id).map(|one| one.words),
        }
    }

    /// The held start of `project` a `settle_start` names in its path, with the cap where it was queued past it.
    async fn start_settled_of(&self, project: &str, mate: &str, call: &Call) -> Option<Settled> {
        let id = segments(&call.path).get(5)?.to_string();
        let kept = self.store().lock().await.first_mate_start(&id).ok().flatten().filter(|one| one.project == project)?;
        let queued = ipc::decode_body::<SettleStart>("a settle", call.body.as_deref().unwrap_or_default().as_bytes()).is_ok_and(|settle| settle.outcome == StartOutcome::Queued);
        let past_cap = match queued {
            true => match self.first_mate_of(project).await.ok().and_then(|contract| contract.building_cap) {
                Some(cap) if self.jobs_building(project, mate).await >= cap as usize => Some(cap),
                _ => None,
            },
            false => None,
        };
        Some(Settled { id, job: kept.job, title: kept.title, past_cap })
    }

    /// `Admitting::first_mate_acted`: the acts of a first mate's call kept, one each. Nothing for a caller that is not one.
    pub async fn first_mate_act_kept(&self, caller: Caller, call: &Call, foreseen: Option<String>, outcome: Result<&[u8], &str>) {
        if NOT_ACTS.contains(&call.operation) {
            return;
        }
        let Some((session, project)) = self.first_mate_placed(&caller).await else { return };
        let at = self.now().as_str().to_string();
        let settled = match call.operation {
            "settle_start" => self.start_settled_of(&project, &session, call).await,
            _ => None,
        };
        for draft in drafted(call, foreseen, settled, outcome) {
            let (outcome, why) = match draft.outcome {
                Ok(()) => (DONE, None),
                Err(why) => (REFUSED, Some(why)),
            };
            let act = KeptFirstMateAct {
                id: self.mint().ulid().as_str().to_lowercase(),
                project: project.clone(),
                at: at.clone(),
                operation: call.operation.to_string(),
                job: draft.job,
                words: draft.words,
                outcome: outcome.to_string(),
                why,
                detail: draft.detail,
                undone_at: None,
                start: draft.start,
            };
            if let Err(why) = self.store().lock().await.keep_first_mate_act(&act) {
                self.session_warned(&session, "an act of the first mate was not kept", format!("{why:?}"));
            }
        }
    }

    /// `list_first_mate_acts`: the project's acts, the oldest first, those after `since` where it is given. **On a copy of a
    /// project his other Mac holds, read from that Mac through the link** each time, since the Record is kept where its
    /// first mate runs; nothing is kept here.
    pub async fn first_mate_acts_listed(&self, project: String, since: Option<String>) -> Result<FirstMateActs, Refusal> {
        if !self.project_own(&project) {
            if let Some(mac) = self.copy_of_project(Some(&project)).await? {
                let mut path = format!("/other_mac/first_mate_acts?project={}", ipc::door::encoded(&project));
                if let Some(since) = &since {
                    path.push_str(&format!("&since={}", ipc::door::encoded(since)));
                }
                return self.read_from_other_mac(&mac, &path, "a first mate's Record").await;
            }
        }
        let project = self.operator_project_known(&project).await?;
        let kept = self.store().lock().await.first_mate_acts(&project, since.as_deref()).map_err(|why| self.ledger_fault(why))?;
        // Calls kept as acts before #4293 stay in the store and are never read back: a retro counted them as moves.
        Ok(FirstMateActs { acts: kept.into_iter().filter(|one| !NOT_ACTS.contains(&one.operation.as_str())).map(act_of).collect() })
    }
}
