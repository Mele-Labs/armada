//! The writes a saved rule makes to a tracker and a forge: whether this Job's repository can make
//! each, and making it.
//!
//! **Two doors.** A rule the owner saved counts as his say, so its planned act may write to his tracker
//! or forge on his behalf, at once under Acts and on his Do it under Asks. His own press of a page's
//! `close` button closes the issues it lists. Nothing else in Fleet reaches `Trackers::writer` or
//! `request_reviewers`, which `only_a_rule_or_his_press_reaches_the_trackers_writes` holds by name.
//! Doing a rule's act is [`super::acting`]'s; asking is `session_host::rule_asks`'s; the press is
//! `session_host::page_actions`'.
//!
//! **Asked before it is planned.** [`Writes::carries`] is pure, so an act the repository's tracker or
//! forge cannot make is kept as not carried, with the reason in a sentence, and raises nothing: the
//! owner is never asked to press what cannot be done.

use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Forge, IssueWrite, Merged, ReadOnly, TrackerWrites, Vcs, WorkProduct};
use core_model::rule::{Act, ForgeWrite, TrackerWrite};
use core_model::{Lifecycle, LifecycleState, StateRead};
use store::{KeptRuleAct, Store};

use super::keeping::{PULL_REQUEST, TICKET};
use super::saying::thing;
use crate::daemon::Fleet;

/// What one repository's tracker and forge can write, for a rule's acts to be planned against.
pub struct Writes {
    here: Result<(), String>,
    tracker: Arc<dyn TrackerWrites + Send + Sync>,
    reviewers: Result<(), String>,
}

impl Writes {
    pub fn new(tracker: Arc<dyn TrackerWrites + Send + Sync>, reviewers: Result<(), String>) -> Writes {
        Writes { here: Ok(()), tracker, reviewers }
    }

    /// Nothing to write to, for a Job in no repository this Fleet serves.
    pub fn nowhere(why: &str) -> Writes {
        Writes { here: Err(why.to_string()), tracker: Arc::new(ReadOnly), reviewers: Err(why.to_string()) }
    }

    /// Whether this Fleet does `act`, done to `on` (a lifecycle and a key), and in a sentence why
    /// not where it does not. `lifecycles` are the Job's own, for the tracker's word for a state.
    ///
    /// **A kind of act Fleet has no door for is `Err` too**, so the reason is kept with it.
    pub fn carries(&self, act: &Act, on: Option<(&str, &str)>, lifecycles: &[Lifecycle]) -> Result<(), String> {
        match act {
            Act::StartWatch { .. } | Act::Tell { .. } | Act::Wake | Act::StartJob { .. } | Act::Draft { .. } | Act::RunReviewTools { .. } => Ok(()),
            Act::Tracker { write, .. } => {
                self.here.clone()?;
                self.tracker.can(&tracker_write(write, on, lifecycles)?.as_write())
            }
            Act::Forge { write, .. } => {
                self.here.clone()?;
                pull_number(on)?;
                match write {
                    ForgeWrite::RequestReviewers { .. } => self.reviewers.clone(),
                    ForgeWrite::MarkReady | ForgeWrite::Merge | ForgeWrite::AutoMerge => Ok(()),
                }
            }
            Act::RunCommand { .. } | Act::RunSkill { .. } | Act::RunDrone { .. } => {
                Err(String::from("Fleet does not do this kind of act"))
            }
        }
    }
}

/// A tracker write with the tracker's own word put in, owned so it can go to a blocking thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Resolved {
    Move(String),
    Assign(String),
    Close(Option<String>),
}

impl Resolved {
    pub(crate) fn as_write(&self) -> IssueWrite<'_> {
        match self {
            Resolved::Move(status) => IssueWrite::Move { status },
            Resolved::Assign(to) => IssueWrite::Assign { to },
            Resolved::Close(status) => IssueWrite::Close { status: status.as_deref() },
        }
    }
}

/// The first word the ticket lifecycle lists, in the tracker's own, for `state`.
fn first_word(state: &LifecycleState) -> Option<String> {
    match state.read() {
        StateRead::Tracker(words) => words.as_slice().first().cloned(),
        _ => None,
    }
}

/// The key of the ticket `on` names, or why it names none.
fn ticket<'a>(on: Option<(&'a str, &'a str)>) -> Result<&'a str, String> {
    match on {
        Some((TICKET, key)) => Ok(key),
        Some(_) => Err(String::from("a tracker write is done to a ticket, and this is not one")),
        None => Err(String::from("this tracker write names no ticket")),
    }
}

/// `write` as the tracker is asked to make it. **A move writes the first of the target state's
/// words**, which the Job's own ticket lifecycle gives, so the Project says what its tracker calls it.
pub(crate) fn tracker_write(write: &TrackerWrite, on: Option<(&str, &str)>, lifecycles: &[Lifecycle]) -> Result<Resolved, String> {
    ticket(on)?;
    let tickets = lifecycles.iter().find(|one| one.id().as_str() == TICKET);
    match write {
        TrackerWrite::Assign { to } => Ok(Resolved::Assign(to.as_str().to_string())),
        TrackerWrite::Move { to } => {
            let lifecycle = tickets.ok_or("the Job has no ticket lifecycle")?;
            let state = lifecycle.state(to).ok_or_else(|| format!("the ticket lifecycle has no state {}", to.as_str()))?;
            first_word(state)
                .map(Resolved::Move)
                .ok_or_else(|| format!("The ticket lifecycle names no tracker word for {}", state.label().as_str()))
        }
        TrackerWrite::Close => Ok(Resolved::Close(closed_word(lifecycles))),
    }
}

/// The word for closed, where the ticket lifecycle gives one: the first of an end state that lists any.
fn closed_word(lifecycles: &[Lifecycle]) -> Option<String> {
    let tickets = lifecycles.iter().find(|one| one.id().as_str() == TICKET)?;
    tickets.ends().iter().filter_map(|end| tickets.state(end)).find_map(first_word)
}

/// What his press of a page's `close` button did: each issue closed, and each the tracker refused with its sentence.
#[derive(Debug, Default)]
pub(crate) struct IssuesClosed {
    pub closed: Vec<String>,
    pub failed: Vec<(String, String)>,
}

/// The number of the pull request `on` names. **Only a plain number**: a key that names another
/// repository's pull request would write to this one's.
fn pull_number<'a>(on: Option<(&'a str, &'a str)>) -> Result<&'a str, String> {
    match on {
        Some((PULL_REQUEST, key)) => {
            let number = key.trim_start_matches('#');
            match !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()) {
                true => Ok(number),
                false => Err(format!("`{key}` is not a pull request of this repository")),
            }
        }
        Some(_) => Err(String::from("a forge write is done to a pull request, and this is not one")),
        None => Err(String::from("this forge write names no pull request")),
    }
}

/// Make `write` to the ticket `on` names, through `tracker`, and say what was done. **Blocking**:
/// the tracker runs a program or makes a request.
pub fn tracker_written(
    tracker: &dyn TrackerWrites,
    in_repo: &str,
    write: &TrackerWrite,
    on: Option<(&str, &str)>,
    lifecycles: &[Lifecycle],
) -> Result<String, String> {
    let resolved = tracker_write(write, on, lifecycles)?;
    let reference = ticket(on)?;
    tracker.write(in_repo, reference, &resolved.as_write()).map_err(|not| not.said)?;
    Ok(match resolved {
        Resolved::Move(status) => format!("Moved {reference} to {status}"),
        Resolved::Assign(to) => format!("Assigned {reference} to {to}"),
        Resolved::Close(_) => format!("Closed {reference}"),
    })
}

/// Make `write` to the pull request `on` names, through `forge`, and say what was done. **Blocking**.
///
/// **A merge is `Forge::merge` and nothing else**: where the base has a merge queue the forge
/// enqueues it, and nothing here asks to skip the queue, squash, or push the base.
pub fn forge_written<F: Forge + ?Sized>(forge: &F, in_repo: &str, write: &ForgeWrite, on: Option<(&str, &str)>) -> Result<String, String> {
    let number = pull_number(on)?;
    let pull = thing(PULL_REQUEST, number);
    match write {
        ForgeWrite::MarkReady => forge.mark_ready(in_repo, number).map(|()| format!("Marked {pull} ready")),
        ForgeWrite::AutoMerge => forge.enable_auto_merge(in_repo, number).map(|()| format!("Turned on auto-merge for {pull}")),
        ForgeWrite::Merge => forge.merge(in_repo, number).map_err(|not| not.said()).map(|merged| match merged {
            Merged::Taken => format!("The forge took the merge of {pull}"),
            Merged::AlreadyMerged => format!("{pull} was already merged"),
        }),
        ForgeWrite::RequestReviewers { from } => {
            let names: Vec<&str> = from.iter().map(|one| one.as_str()).collect();
            forge.request_reviewers(in_repo, number, &names).map(|()| format!("Asked {} to review {pull}", names.join(", ")))
        }
    }
}

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// What a Job can write, where it is in `project`: **the project's tracker's** where it names one.
    pub(crate) fn writes_in(&self, manifest: Option<&str>, project: Option<&str>) -> Writes {
        let Some(served) = manifest.and_then(|id| self.repositories().serving(id)) else {
            return Writes::nowhere("the Job is in no repository this Fleet serves");
        };
        Writes::new(self.trackers().writer(&self.choice_in(&served, project)), self.vcs().can_request_reviewers())
    }

    /// What the Job `session` can write, as its repository and its project say.
    pub(crate) fn writes_for_job(&self, store: &Store, session: &str) -> Writes {
        let manifest = store.session(session).ok().flatten().and_then(|one| one.manifest_id);
        self.writes_in(manifest.as_deref(), crate::job_tracking::job_project(store, session).as_deref())
    }

    /// Whether the tracker of a Job in the repository `manifest` and `project` closes an issue, and why not.
    /// Runs nothing, so a page's close button is named as one that will not run when the page is kept.
    pub(crate) fn closes_in(&self, manifest: &str, project: Option<&str>) -> Result<(), String> {
        let served = self.repositories().serving(manifest).ok_or_else(|| String::from("it names no repository this Fleet serves"))?;
        let status = closed_word(&self.lifecycles_that_apply(manifest));
        self.trackers().writer(&self.choice_in(&served, project)).can(&IssueWrite::Close { status: status.as_deref() })
    }

    /// Close each of `issues` in the tracker of the repository `manifest` and `project`, **only on his press** of a
    /// page's `close` button, with the word for closed a saved rule's close writes. `Err` where it closes none.
    pub(crate) async fn issues_closed_on_his_press(&self, manifest: &str, project: Option<&str>, issues: &[String]) -> Result<IssuesClosed, String> {
        let served = self.repositories().serving(manifest).ok_or_else(|| String::from("it names no repository this Fleet serves"))?;
        let status = closed_word(&self.lifecycles_that_apply(manifest));
        let (root, tracker) = (served.root().to_string(), self.trackers().writer(&self.choice_in(&served, project)));
        tracker.can(&IssueWrite::Close { status: status.as_deref() })?;
        let issues = issues.to_vec();
        tokio::task::spawn_blocking(move || {
            let close = IssueWrite::Close { status: status.as_deref() };
            let mut done = IssuesClosed::default();
            for reference in issues {
                match tracker.write(&root, &reference, &close) {
                    Ok(()) => done.closed.push(reference),
                    Err(not) => done.failed.push((reference, not.said)),
                }
            }
            done
        })
        .await
        .map_err(|why| why.to_string())
    }

    /// Whether the repository the Job of `row` is in still carries `act`, and why not. Asked before
    /// each try, so an act is not tried against a tracker that can no longer make it.
    pub(super) fn rule_act_carried(&self, store: &Store, row: &KeptRuleAct, act: &Act, lifecycles: &[Lifecycle]) -> Result<(), String> {
        let on = row.on.as_ref().map(|(lifecycle, key)| (lifecycle.as_str(), key.as_str()));
        self.writes_for_job(store, &row.session_id).carries(act, on, lifecycles)
    }

    /// The repository the Job `row` belongs to.
    async fn rule_repository(&self, row: &KeptRuleAct) -> Result<(crate::repositories::Served, Option<String>), String> {
        let (manifest, project) = {
            let store = self.store().lock().await;
            let manifest = store.session(&row.session_id).map_err(|why| why.to_string())?.and_then(|one| one.manifest_id);
            (manifest, crate::job_tracking::job_project(&store, &row.session_id))
        };
        let served = manifest
            .as_deref()
            .and_then(|id| self.repositories().serving(id))
            .ok_or_else(|| String::from("the Job is in no repository this Fleet serves"))?;
        Ok((served, project))
    }

    /// Make the write to the ticket the act is done to, in the Job's repository's tracker.
    pub(super) async fn rule_tracker_written(
        self: &Arc<Self>,
        row: &KeptRuleAct,
        write: &TrackerWrite,
        lifecycles: &[Lifecycle],
    ) -> Result<String, String> {
        let (served, project) = self.rule_repository(row).await?;
        let (root, tracker) = (served.root().to_string(), self.trackers().writer(&self.choice_in(&served, project.as_deref())));
        let (write, lifecycles, on) = (write.clone(), lifecycles.to_vec(), row.on.clone());
        tokio::task::spawn_blocking(move || {
            let on = on.as_ref().map(|(lifecycle, key)| (lifecycle.as_str(), key.as_str()));
            tracker_written(&*tracker, &root, &write, on, &lifecycles)
        })
        .await
        .map_err(|why| why.to_string())?
    }

    /// Make the write to the pull request the act is done to, through the forge Fleet holds.
    pub(super) async fn rule_forge_written(self: &Arc<Self>, row: &KeptRuleAct, write: &ForgeWrite) -> Result<String, String> {
        let root = self.rule_repository(row).await?.0.root().to_string();
        let (write, on) = (write.clone(), row.on.clone());
        self.forge_asked(&root, move |vcs: &V, root: &str| {
            let on = on.as_ref().map(|(lifecycle, key)| (lifecycle.as_str(), key.as_str()));
            forge_written(vcs, root, &write, on)
        })
        .await
    }
}
