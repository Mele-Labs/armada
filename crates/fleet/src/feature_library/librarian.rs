//! The librarian: Fleet work that keeps a project's catalog current. `docs/concepts/feature-catalog.md`, *Librarian*.
//!
//! **On demand until the owner says otherwise.** `features.librarianRuns` ships as `on_press`, and under it nothing here
//! starts a run: [`Fleet::librarians_due`] returns before it looks at a project. A press of Catch up is `run_librarian`.
//! `after_merges` and `nightly` are read only where the owner has set them, and a word that is neither reads as `on_press`.
//!
//! **This is the frame.** A run keeps its record (`librarian_runs`) and does the enabled parts that are built: a later group
//! adds its part to [`BUILT`] with the work it does. **A part that writes with a model spends from the night's share**
//! (`features.librarianModelShare`, in model calls for one project, a night being the machine's local midnight to midnight),
//! and where the share is spent the part is left out and the run says so.
//!
//! **Fleet's half.** `fleet_feature_library::librarian` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use api::Refusal;
use config::settings::{self as keys};
use ipc::{Instant, LibrarianPart, LibrarianRan, LibrarianState, LibrarianStep, LibrarianStepMoved, LibrarianStepState, LibrarianStopping, RunLibrarian, StopLibrarian};
use super::doc_drift;
use super::librarian_steps as steps;
use super::since_paragraph::Since;
use super::upkeep;
use store::{feature_link_kind, librarian_run_by, KeptLibrarianRun, Store, WriteError};
use crate::daemon::Fleet;

pub use fleet_feature_library::librarian::*;

/// The feature catalog is switched off in Settings (`features.featureCatalog`). A 422.
const CATALOG_OFF: &str = "fleet.feature_catalog_off";

impl Fleet {
    /// `run_librarian`: the enabled parts for one project, now. **Whatever the setting says, a press runs.**
    pub(super) async fn librarian_pressed(&self, caller: Option<api::Caller>, run: RunLibrarian) -> Result<LibrarianRan, Refusal> {
        self.owner_or_operator_called(caller)?;
        self.librarian_ran(run.project.trim(), librarian_run_by::PRESS).await
    }

    /// One run for `project`, started by `by`, and its record. **Each step is told on the stream as it moves**, and a
    /// press of Stop skips the steps after the one running. One run of a project goes at a time.
    async fn librarian_ran(&self, project: &str, by: &str) -> Result<LibrarianRan, Refusal> {
        if !self.feature_catalog_on() {
            return Err(self.hosted_refusal(CATALOG_OFF, "the feature catalog is switched off in Settings, so the librarian does not run"));
        }
        let Some(roots) = self.seed_roots(project) else {
            return Err(self.hosted_refusal(super::seeding::PROJECT, &format!("no project is named `{project}`")));
        };
        let at = self.now().as_str().to_string();
        let run = Instant::carried(at.clone());
        let Some(held) = self.feature_library().running().begin(project, &run) else {
            return Err(Refusal::IllegalMove(ipc::WireError::raised(RUNNING, format!("the librarian is already running for project `{project}`"), self.run_id())));
        };
        let set = self.librarian_set();
        let commit = match roots.first().cloned() {
            Some(root) => tokio::task::spawn_blocking(move || adapters::feature_commits::head(&root)).await.ok().flatten().unwrap_or_default(),
            None => String::new(),
        };
        let night = self.feature_library().night_of(&at).await;
        let (state, last, spent, docs, counts) = {
            let store = self.store().lock().await;
            let state = state_of(&store, project).map_err(|why| self.ledger_fault(why))?;
            let last = store.librarian_last_run(project).map_err(|why| self.ledger_fault(why))?;
            let docs = doc_drift::linked_docs(&store, project).map_err(|why| self.ledger_fault(why))?;
            let counts = counts_of(&store, project, docs.len()).map_err(|why| self.ledger_fault(why))?;
            (state, last, super::doc_checking::night_spent(&store, project, &night).map_err(|why| self.ledger_fault(why))?, docs, counts)
        };
        let share = set.model_share;
        let steps = steps::steps_of(&set.parts, BUILT, &state, share, spent, counts);
        let tell = |step: &str, state: LibrarianStepState, said: String| {
            held.moved(step, state, &said);
            self.publish(ipc::Event::LibrarianStep(LibrarianStepMoved { project: project.to_string(), run: run.clone(), step: step.to_string(), state, said }));
        };
        let failed = |step: &str, why: WriteError| {
            tell(step, LibrarianStepState::Failed, "The store could not be read".to_string());
            self.ledger_fault(why)
        };
        let mut ran: Vec<LibrarianPart> = Vec::new();
        let mut skipped: Vec<LibrarianPart> = Vec::new();
        let mut paragraph = String::new();
        let mut calls: u32 = 0;
        let mut stopped = false;
        // Where the run read through: the run before's, until its own `read_through` step reads the newest merge.
        let mut through = last.as_ref().filter(|run| run.through_pr > 0).map(|run| (run.through_pr, run.through_at.clone()));
        let mut read_through = false;
        for step in &steps {
            stopped = stopped || held.stop_asked();
            if stopped {
                tell(&step.id, LibrarianStepState::Skipped, steps::STOPPED.to_string());
                continue;
            }
            tell(&step.id, LibrarianStepState::Running, String::new());
            match step.id.as_str() {
                steps::READ_MERGES => {
                    let since = last.as_ref().map_or("", |run| run.ran_at.as_str());
                    let sections = self.store().lock().await.sections_written_since(project, since).map_err(|why| failed(&step.id, why))?;
                    tell(&step.id, LibrarianStepState::Done, steps::merges_said(state.merged_since.len(), sections));
                }
                steps::READ_THROUGH => {
                    let newest = self.store().lock().await.project_links(project, feature_link_kind::MERGE).map_err(|why| failed(&step.id, why))?;
                    through = newest.first().and_then(|link| link.target.parse::<u64>().ok().map(|number| (number, link.at.clone())));
                    read_through = true;
                }
                steps::CHECK_DRIFT => {
                    let (inspected, checking) = (roots.clone(), docs.clone());
                    let found = tokio::task::spawn_blocking(move || doc_drift::check_docs(&inspected, &checking)).await.unwrap_or_default();
                    let flagged = doc_drift::keep_checked(&mut *self.store().lock().await, project, &at, found).map_err(|why| failed(&step.id, why))?;
                    ran.push(LibrarianPart::Drift);
                    tell(&step.id, LibrarianStepState::Done, steps::drift_said(flagged));
                }
                steps::CHECK_UPKEEP => {
                    let now = self.now().epoch_millis().unwrap_or(0);
                    let asked = upkeep::asked(&*self.store().lock().await, project, &docs, now, self.machine_settings().now().get(keys::FEATURE_UNUSED_DAYS)).map_err(|why| failed(&step.id, why))?;
                    let (inspected, asking) = (roots.clone(), asked.clone());
                    let seen = tokio::task::spawn_blocking(move || upkeep::inspect(&inspected, &asking)).await.ok().flatten();
                    let Some(seen) = seen else {
                        tell(&step.id, LibrarianStepState::Skipped, steps::UPKEEP_UNREAD.to_string());
                        continue;
                    };
                    let counted = upkeep::keep(&mut *self.store().lock().await, project, &at, &asked, &seen).map_err(|why| failed(&step.id, why))?;
                    ran.extend(set.parts.iter().copied().filter(|part| matches!(part, LibrarianPart::Links | LibrarianPart::Retire)));
                    tell(&step.id, LibrarianStepState::Done, steps::upkeep_said(counted));
                }
                steps::TAKE_PICTURES => {
                    let taken = self.pictures_taken(project, &roots).await.map_err(|why| failed(&step.id, why))?;
                    let (state, said) = match (taken.screens, taken.tied, taken.took, taken.failed.first()) {
                        (0, ..) => (LibrarianStepState::Skipped, steps::PICTURES_UNTIED.to_string()),
                        (_, 0, ..) => (LibrarianStepState::Skipped, steps::PICTURES_UNREACHED.to_string()),
                        (_, _, 0, Some(why)) if taken.current == 0 => (LibrarianStepState::Failed, format!("No picture could be taken: {why}")),
                        _ => {
                            ran.push(LibrarianPart::Pictures);
                            (LibrarianStepState::Done, steps::pictures_said(taken.took, taken.current, &taken.failed))
                        }
                    };
                    tell(&step.id, state, said);
                }
                steps::WRITE_GISTS => {
                    let calls_left = share.saturating_sub(spent.saturating_add(calls));
                    let done = self.gist_docs(project, calls_left).await.map_err(|why| failed(&step.id, why))?;
                    calls += done.calls;
                    let used = spent + calls;
                    if done.found > 0 && done.calls == 0 {
                        skipped.push(LibrarianPart::Gists);
                        tell(&step.id, LibrarianStepState::Skipped, steps::share_spent_said(share));
                        continue;
                    }
                    if done.left > 0 {
                        skipped.push(LibrarianPart::Gists);
                    }
                    if done.calls > 0 && done.wrote == 0 {
                        tell(&step.id, LibrarianStepState::Failed, steps::gists_failed_said(used, share));
                        continue;
                    }
                    ran.push(LibrarianPart::Gists);
                    let said = match (done.found, done.lacking) {
                        (0, 0) => steps::GISTS_NONE.to_string(),
                        (0, _) => steps::GISTS_UNREAD.to_string(),
                        _ => steps::gists_said(done.wrote, used, share),
                    };
                    tell(&step.id, LibrarianStepState::Done, said);
                }
                name => {
                    let Some(part) = LibrarianPart::from_name(name) else { continue };
                    let since = self.store().lock().await.librarian_last_ran_part(project, name).map_err(|why| failed(&step.id, why))?;
                    let calls_left = share.saturating_sub(spent.saturating_add(calls));
                    if part == LibrarianPart::SinceYouLooked {
                        let (state, said) = match self.since_paragraph(project, since.as_deref(), calls_left).await {
                            Since::NoFacts => {
                                ran.push(part);
                                (LibrarianStepState::Skipped, steps::NOTHING_NEW.to_string())
                            }
                            Since::ShareSpent => {
                                skipped.push(part);
                                (LibrarianStepState::Skipped, steps::share_spent_said(share))
                            }
                            Since::Wrote(words) => {
                                calls += 1;
                                let said = steps::wrote_said(&words, spent + calls, share);
                                paragraph = words;
                                ran.push(part);
                                (LibrarianStepState::Done, said)
                            }
                            Since::Failed => {
                                calls += 1;
                                (LibrarianStepState::Failed, steps::failed_said(spent + calls, share))
                            }
                        };
                        tell(&step.id, state, said);
                    }
                }
            }
        }
        let kept = self.store().lock().await.keep_librarian_run(&KeptLibrarianRun {
            project: project.to_string(),
            ran_at: at.clone(),
            by: by.to_string(),
            through_pr: through.as_ref().map_or(0, |(number, _)| *number),
            through_at: through.as_ref().map(|(_, at)| at.clone()).unwrap_or_default(),
            at_commit: commit,
            parts: ran.iter().map(|part| part.name().to_string()).collect(),
            paragraph,
            night,
            model_calls: calls,
            skipped: skipped.iter().map(|part| part.name().to_string()).collect(),
            stopped,
        });
        if read_through {
            kept.map_err(|why| failed(steps::READ_THROUGH, why))?;
            tell(steps::READ_THROUGH, LibrarianStepState::Done, steps::through_said(through.as_ref().map(|(number, _)| *number)));
        } else {
            kept.map_err(|why| self.ledger_fault(why))?;
        }
        let read_through = through.filter(|_| read_through).map(|(number, _)| number);
        Ok(LibrarianRan { project: project.to_string(), ran_at: run, ran, read_through, skipped_for_share: skipped, stopped })
    }

    /// The steps a run of `project` would take now, for the listing. `night` is [`Fleet::librarian_night`]'s.
    pub(super) fn librarian_steps(&self, store: &Store, project: &str, state: &LibrarianState, night: &str) -> Result<Vec<LibrarianStep>, Refusal> {
        let set = self.librarian_set();
        let spent = super::doc_checking::night_spent(store, project, night).map_err(|why| self.ledger_fault(why))?;
        let docs = doc_drift::linked_docs(store, project).map_err(|why| self.ledger_fault(why))?;
        let counts = counts_of(store, project, docs.len()).map_err(|why| self.ledger_fault(why))?;
        Ok(steps::steps_of(&set.parts, BUILT, state, set.model_share, spent, counts))
    }

    /// `stop_librarian`: the project's running run stops before its next step.
    pub(super) fn librarian_stop_pressed(&self, caller: Option<api::Caller>, stop: StopLibrarian) -> Result<LibrarianStopping, Refusal> {
        self.owner_or_operator_called(caller)?;
        let project = stop.project.trim();
        if self.seed_roots(project).is_none() {
            return Err(self.hosted_refusal(super::seeding::PROJECT, &format!("no project is named `{project}`")));
        }
        Ok(LibrarianStopping { project: project.to_string(), stopping: self.feature_library().running().stop(project) })
    }

    /// Once a tick: the projects whose librarian the setting says is due, run. **Under `on_press` this returns first, and
    /// nothing is read.**
    pub async fn librarians_due(&self) {
        let set = self.librarian_set();
        if set.runs == Runs::OnPress || !self.feature_catalog_on() {
            return;
        }
        let projects: Vec<String> = self.projects_held().running().map(|one| one.id().as_str().to_string()).collect();
        for project in projects {
            let due = {
                let store = self.store().lock().await;
                if !store.project_has_features(&project).unwrap_or(false) {
                    continue;
                }
                let Ok(state) = state_of(&store, &project) else { continue };
                match set.runs {
                    Runs::OnPress => false,
                    Runs::AfterMerges => !state.merged_since.is_empty(),
                    Runs::Nightly => match &state.last_run {
                        None => true,
                        Some(at) => match (self.now().epoch_millis(), at.to_domain().epoch_millis()) {
                            (Some(now), Some(then)) => now - then >= A_DAY_MILLIS,
                            _ => false,
                        },
                    },
                }
            };
            if due {
                if let Err(refused) = self.librarian_ran(&project, set.runs.by()).await {
                    eprintln!("fleet: the librarian did not run for project {project}: {}", refused.error().message);
                }
            }
        }
    }
}
