//! When the review tools of a Job's rule run: at the moments each tool's `on` names. `opened` is the rule's
//! own act (`lifecycles::reviewing`); `push` is a new head the pull reading finds ([`Fleet::check_head_seen`]);
//! `ready` is the Job's `ready_for_checks`. Every trigger starts its tools through [`Fleet::check_tools_started`],
//! so each keeps one set and is told as the rule's are. `docs/concepts/pull-review.md`, *Agent runs*.
//!
//! **No loop of its own.** A push is seen where the pull reading already reads each pull request's head, and
//! the head last acted on is kept in the store, so two readings of one push run its tools once.

use std::sync::Arc;

use core_model::rule::{Act, Narrowing, ReviewToolPick, ReviewTrigger};
use ipc::{ManifestId, ReviewRunKind, StartReviewRun};
use store::{KeptCheckSet, Store};

use crate::daemon::Fleet;
use crate::lifecycles::copying::copy_of;

/// `ready_for_checks` could not start anything: no pull request, or no repository.
const NOT_STARTED: &str = "fleet.checks_not_started";

/// The review tools a Job's rules run, from every `run_review_tools` act of the copy it froze, and the
/// spend cap the first act that names one sets.
#[derive(Clone, Debug, Default)]
pub struct ReviewRule {
    pub picks: Vec<ReviewToolPick>,
    pub cap_cents: Option<u32>,
}

impl ReviewRule {
    /// The tools that run at `moment`. A tool switched off runs at none.
    pub fn at(&self, moment: ReviewTrigger) -> impl Iterator<Item = &ReviewToolPick> {
        self.picks.iter().filter(move |pick| !pick.off && pick.on.contains(&moment))
    }

    pub fn pick(&self, tool: &str) -> Option<&ReviewToolPick> {
        self.picks.iter().find(|pick| pick.id.as_str() == tool)
    }
}

/// What one trigger started: the set it kept, at which head, and each tool that would not start, with why.
#[derive(Debug, Default)]
pub struct Started {
    pub set: Option<KeptCheckSet>,
    pub tools: Vec<String>,
    pub refused: Vec<String>,
}

/// Whether a change touched a tool's scope, its `only.paths`. **No scope reads every change**, and so does a
/// change the forge would not compare (`None`), since what it touched is not known.
pub fn scope_touched(pick: &ReviewToolPick, changed: Option<&[String]>) -> bool {
    let Some(changed) = changed else { return true };
    let paths: Vec<&str> = changed.iter().map(String::as_str).collect();
    let scope = Narrowing { paths: pick.only.paths.clone(), ..Narrowing::default() };
    scope.admits(None, &paths, &[])
}

/// The live Jobs holding pull request `number` of `manifest`.
pub fn live_holders(store: &Store, manifest: &str, number: u64) -> Vec<String> {
    store
        .attachments_at(crate::pull_requesting::PR, &number.to_string(), Some(manifest))
        .unwrap_or_default()
        .into_iter()
        .filter(|held| held.state != store::AttachmentState::GivenBack)
        .map(|held| held.holder.id)
        .filter(|id| store.session(id).ok().flatten().is_some_and(|row| row.state != store::SessionState::Ended))
        .collect()
}

impl Fleet {
    /// The review tools `job`'s frozen rules run. `None` where none of its rules runs any.
    pub fn review_rule_of(&self, store: &Store, job: &str) -> Option<ReviewRule> {
        let copy = copy_of(store, job, self.built_in_lifecycles_of_job(store, job))?;
        let mut rule: Option<ReviewRule> = None;
        for act in copy.rules.iter().flat_map(|one| one.does().iter()) {
            let Act::RunReviewTools { tools, cap_cents } = act else { continue };
            let held = rule.get_or_insert_with(ReviewRule::default);
            for pick in tools {
                if held.pick(pick.id.as_str()).is_none() {
                    held.picks.push(pick.clone());
                }
            }
            held.cap_cents = held.cap_cents.or(*cap_cents);
        }
        rule
    }

    /// The tools of `picks` whose narrowing admits the Job: its workflow, the files pull request `number` changes
    /// and the features those files belong to. `Err` where the forge would not give the files.
    pub async fn tools_admitted(&self, job: &str, manifest: &str, number: u64, picks: &[&ReviewToolPick]) -> Result<Vec<String>, String> {
        let workflow = self.store().lock().await.hosting(job).map_err(|why| why.to_string())?.and_then(|one| one.workflow);
        let served = self.repositories().serving(manifest).ok_or("the Job is in no repository this Fleet serves")?;
        let diff = self
            .forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root: &str| vcs.pull_request_diff(root, &number.to_string()))
            .await
            .ok_or_else(|| format!("the forge would not give the files of pull request {number}"))?;
        // What a narrowing by feature reads is the library's, and only read where one asks.
        let features = match picks.iter().any(|pick| !pick.only.features.is_empty()) {
            true => self.feature_library().feature_slugs_of_paths(job, manifest, &diff.files, &self.projects_held()).await,
            false => Vec::new(),
        };
        let paths: Vec<&str> = diff.files.iter().map(String::as_str).collect();
        let slugs: Vec<&str> = features.iter().map(String::as_str).collect();
        let mut admitted: Vec<String> = Vec::new();
        for pick in picks {
            if pick.only.admits(workflow.as_deref(), &paths, &slugs) && !admitted.iter().any(|one| one == pick.id.as_str()) {
                admitted.push(pick.id.as_str().to_string());
            }
        }
        Ok(admitted)
    }

    /// `ready_for_checks`: start the tools the Job's rules run on `ready`, on the newest pull request it holds.
    pub async fn checks_readied(self: &Arc<Self>, caller: Option<api::Caller>, ready: ipc::ReadyForChecks) -> Result<ipc::ChecksStarted, api::Refusal> {
        let id = self.waiting_session(caller, ready.session_id.as_ref())?;
        let (session, _) = self.session_and_hosting(&id).await?;
        if session.state == store::SessionState::Ended {
            return Err(self.closed(&id));
        }
        let refused = |why: String| self.hosted_refusal(NOT_STARTED, &why);
        let (number, rule) = {
            let store = self.store().lock().await;
            let held = store.attachments_of(&store::Holder::session(&id)).map_err(|why| self.ledger_fault(why))?;
            let number = held
                .into_iter()
                .filter(|one| one.kind == crate::pull_requesting::PR && one.state != store::AttachmentState::GivenBack)
                .filter_map(|one| one.target.parse::<u64>().ok())
                .last();
            (number, self.review_rule_of(&store, &id))
        };
        let number = number.ok_or_else(|| refused(String::from("this job holds no pull request to run review tools on")))?;
        let manifest = session.manifest_id.clone().ok_or_else(|| refused(String::from("this job is in no repository")))?;
        let picks: Vec<&ReviewToolPick> = rule.iter().flat_map(|rule| rule.at(ReviewTrigger::Ready)).collect();
        let tools = match picks.is_empty() {
            true => Vec::new(),
            false => self.tools_admitted(&id, &manifest, number, &picks).await.map_err(refused)?,
        };
        let tools = self.check_asks_split(&id, &manifest, number, tools).await;
        let started = self.check_tools_started(&id, &manifest, number, &tools, false).await;
        Ok(ipc::ChecksStarted { number, head: started.set.map(|set| set.head), tools: started.tools, refused: started.refused })
    }

    /// The head of a pull request as the forge says now.
    pub async fn pull_head(&self, manifest: &str, number: u64) -> Option<String> {
        let served = self.repositories().serving(manifest)?;
        let page = self
            .forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root: &str| vcs.pull_request_page(root, &number.to_string()))
            .await?;
        page.head.filter(|head| !head.trim().is_empty())
    }

    /// The paths a push changed, from `before` to `after`. `None` where the forge would not compare them.
    pub async fn paths_pushed(&self, manifest: &str, before: &str, after: &str) -> Option<Vec<String>> {
        let served = self.repositories().serving(manifest)?;
        let (before, after) = (before.to_string(), after.to_string());
        let compared = self
            .forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root: &str| vcs.pull_request_compare(root, &before, &after))
            .await?;
        match compared {
            adapter_traits::ComparedPatches::Patches(files) => Some(files.into_iter().map(|file| file.path).collect()),
            adapter_traits::ComparedPatches::BaseGone => None,
        }
    }

    /// Start `tools` on the Job's pull request at the head the forge says, and keep them as one set. **A tool
    /// with a result kept for that head answers it** and spends nothing; any other runs again, since a result
    /// kept for an older head is not an answer for this one. A tool added to a set the Job was told the end of
    /// opens it again, so the Job is told once more with the whole set. **A `rerun` set re-runs a fix round** and is
    /// told to nobody (`crate::check_rounds`).
    pub async fn check_tools_started(self: &Arc<Self>, job: &str, manifest: &str, number: u64, tools: &[String], rerun: bool) -> Started {
        let mut out = Started::default();
        if tools.is_empty() {
            return out;
        }
        let head = self.pull_head(manifest, number).await;
        let kept: Vec<store::KeptReviewRun> = self.store().lock().await.review_runs(manifest, number).unwrap_or_default();
        let capped = match head.as_deref() {
            Some(head) => self.check_capped(job, manifest, number, head).await,
            None => None,
        };
        let mut started = Vec::new();
        let mut held = Vec::new();
        for tool in tools {
            let answered = head.as_deref().is_some_and(|head| {
                kept.iter().any(|row| row.kind == "tool" && row.name == *tool && row.head == head && row.state == "done")
            });
            // Past the cap a run waits for the owner; a result kept for the head costs nothing and still answers.
            if let Some(why) = capped.as_deref().filter(|_| !answered) {
                out.refused.push(format!("{tool}: {why}"));
                held.push(tool.clone());
                continue;
            }
            let start = StartReviewRun { number, kind: ReviewRunKind::Tool, name: tool.clone(), again: !answered, place: None, finding: None, since: None, harness: None, model: None };
            match Arc::clone(self).review_run_started(ManifestId::carried(manifest.to_string()), start).await {
                Ok(run) => started.push(run),
                Err(why) => out.refused.push(format!("{tool}: {}", why.error().message)),
            }
        }
        // Runs read the head the forge says as each starts, so a push between two starts leaves one off the set.
        let head = match (started.first(), head) {
            (Some(run), _) => run.head.clone(),
            (None, Some(head)) if !held.is_empty() => head,
            _ => return out,
        };
        out.tools = started.iter().filter(|run| run.head == head).map(|run| run.name.clone()).collect();
        let keeping: Vec<String> = out.tools.iter().chain(held.iter()).cloned().collect();
        let at = self.now().as_str().to_string();
        let set = {
            let mut store = self.store().lock().await;
            let before: Vec<String> = store
                .check_sets_of(job)
                .unwrap_or_default()
                .into_iter()
                .find(|one| one.manifest_id == manifest && one.number == number && one.head == head)
                .map(|one| one.tools)
                .unwrap_or_default();
            let Ok(mut set) = store.keep_check_set(job, manifest, number, &head, &keeping, &at) else { return out };
            let _ = store.hold_check_tools(set.id, &held);
            if rerun {
                let _ = store.mark_check_set_rerun(set.id);
                set.rerun = true;
            } else if set.told_at.is_some() && keeping.iter().any(|tool| !before.contains(tool)) {
                let _ = store.untell_check_set(set.id);
                let _ = store.reopen_check_round(set.id);
                set.told_at = None;
            }
            set
        };
        // A run kept for this head answers at once and moves nothing, so the set is read now and not only when one moves.
        self.check_set_settled(set.id).await;
        if !held.is_empty() {
            self.check_card_kept(job, manifest, number).await;
        }
        out.set = Some(set);
        out
    }

    /// The pull reading found `head` on pull request `number`. Where it is not the head last read, it is a push:
    /// each live Job holding the pull request runs the tools its rule sets `on` `push` whose scope the push
    /// touched. **The first head read is only kept**: the pull request opening is its own moment.
    pub async fn check_head_seen(self: &Arc<Self>, manifest: &str, number: u64, head: &str) {
        let (holders, before) = {
            let mut store = self.store().lock().await;
            let holders = live_holders(&store, manifest, number);
            if holders.is_empty() {
                return;
            }
            let before = match store.check_pull_head(manifest, number).ok().flatten() {
                Some(before) => Some(before),
                // A pull request a set ran on before heads were kept reads from the newest set's head.
                None => store.check_sets_of_pull(manifest, number).unwrap_or_default().last().map(|set| set.head.clone()),
            };
            if !store.keep_check_pull_head(manifest, number, head).unwrap_or(false) {
                return;
            }
            (holders, before)
        };
        let Some(before) = before.filter(|before| before != head) else { return };
        let changed = self.paths_pushed(manifest, &before, head).await;
        for job in holders {
            // A push during the Job's fix round is the round's: its end re-runs the tools set on `push` too.
            if self.check_round_advanced(&job, manifest, number).await {
                continue;
            }
            self.check_push_heard(&job, manifest, number, changed.as_deref()).await;
        }
    }

    /// One Job's tools for a push that changed `changed`: each set `on` `push` that its narrowing admits, with
    /// the push's paths as the paths it reads.
    pub(crate) async fn check_push_heard(self: &Arc<Self>, job: &str, manifest: &str, number: u64, changed: Option<&[String]>) {
        let (rule, workflow) = {
            let store = self.store().lock().await;
            let rule = self.review_rule_of(&store, job);
            let workflow = store.hosting(job).ok().flatten().and_then(|one| one.workflow);
            (rule, workflow)
        };
        let Some(rule) = rule else { return };
        let picks: Vec<&ReviewToolPick> = rule.at(ReviewTrigger::Push).collect();
        if picks.is_empty() {
            return;
        }
        let features = match (changed, picks.iter().any(|pick| !pick.only.features.is_empty())) {
            (Some(paths), true) => self.feature_library().feature_slugs_of_paths(job, manifest, paths, &self.projects_held()).await,
            _ => Vec::new(),
        };
        let slugs: Vec<&str> = features.iter().map(String::as_str).collect();
        let on_workflow = |pick: &ReviewToolPick| Narrowing { workflows: pick.only.workflows.clone(), ..Narrowing::default() }.admits(workflow.as_deref(), &[], &[]);
        let tools: Vec<String> = picks
            .into_iter()
            .filter(|pick| on_workflow(pick) && scope_touched(pick, changed) && admits_features(pick, &slugs))
            .map(|pick| pick.id.as_str().to_string())
            .collect();
        let tools = self.check_asks_split(job, manifest, number, tools).await;
        self.check_tools_started(job, manifest, number, &tools, false).await;
    }
}

/// A tool narrowed to features applies where the push touched one of them.
fn admits_features(pick: &ReviewToolPick, slugs: &[&str]) -> bool {
    pick.only.features.is_empty() || slugs.iter().any(|slug| pick.only.features.iter().any(|one| one.as_str() == *slug))
}
