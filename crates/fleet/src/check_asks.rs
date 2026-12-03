//! Review checks set to Ask me: where a moment of one matches on a pull request it does not run, and waits on the one
//! ask that pull request raises in Needs you until the owner runs or skips it. `docs/concepts/pull-review.md`, *Ask me*.
//!
//! **One ask a pull request**: another moment that matches adds its checks to the open ask, each once. A blocking
//! check waiting holds the merge and the Job's `all_done` through [`Fleet::checks_holding`], until it is run, when the
//! usual blocking rules take over, or skipped. A run he lets go starts as the cap's release does, through
//! [`Fleet::check_tools_started`], so it counts toward the cap as any run does.

use std::sync::Arc;

use api::Refusal;
use ipc::{AskedCheck, CheckAsk, CheckAskAnswered, RunAskedChecks, SkipAskedChecks, WaitingAct, WaitingActKind, WaitingItem, WaitingSource};
use store::KeptCheckAsk;

use crate::check_triggers::ReviewRule;
use crate::daemon::Fleet;

/// The id of an ask's item, `check_ask:<repository>#<number>`.
pub const ASK_PREFIX: &str = "check_ask:";

fn ask_of(kept: &KeptCheckAsk) -> Option<CheckAsk> {
    ipc::decode("an ask of review checks", kept.ask.as_bytes()).ok()
}

/// The Needs you item of each ask a Job holds. **Answered on the ask**: by `run_asked_checks` or `skip_asked_checks`.
pub fn check_ask_items(asks: &[KeptCheckAsk], job: &str) -> Vec<WaitingItem> {
    asks.iter()
        .filter_map(|kept| {
            let ask = ask_of(kept)?;
            let names: Vec<&str> = ask.checks.iter().map(|one| one.name.as_str()).collect();
            Some(WaitingItem {
                order: 0,
                why: String::new(),
                approves: false,
                id: format!("{ASK_PREFIX}{}#{}", ask.repository, ask.number),
                text: format!("Run {} on #{} {}?", names.join(", "), ask.number, ask.title),
                since: ipc::Instant::carried(&kept.raised_at),
                source: WaitingSource::CheckAsk,
                act: Some(WaitingAct { kind: WaitingActKind::Message, target: job.to_string(), on: None }),
                options: Vec::new(),
                steps: Vec::new(),
                place: None,
                confirmed: false,
                holders: Vec::new(),
                creating_since: None,
                create_refused: None,
                artifact: None,
                goal_met: None,
                done: None,
                quiz: None,
                check_leftovers: None,
                check_ask: Some(ask),
                read: None,
                about_jobs: Vec::new(),
                area: None,
                first_mate: None,
            })
        })
        .collect()
}

fn scope_of(only: &core_model::rule::Narrowing) -> ipc::RuleNarrowing {
    let strings = |list: &[core_model::rule::Words]| list.iter().map(|one| one.as_str().to_string()).collect();
    ipc::RuleNarrowing { workflows: strings(&only.workflows), paths: strings(&only.paths), features: strings(&only.features) }
}

impl Fleet {
    /// The tools a rule's moment would start on pull request `number`, less those set to Ask me, which are added to
    /// the pull request's ask instead.
    pub async fn check_asks_split(&self, job: &str, manifest: &str, number: u64, tools: Vec<String>) -> Vec<String> {
        let rule = {
            let store = self.store().lock().await;
            self.review_rule_of(&store, job)
        };
        let Some(rule) = rule else { return tools };
        let (asked, auto): (Vec<String>, Vec<String>) = tools.into_iter().partition(|tool| rule.pick(tool).is_some_and(|pick| pick.ask));
        if !asked.is_empty() {
            self.check_ask_added(job, manifest, number, &rule, &asked).await;
        }
        auto
    }

    /// Add `tools` to the Job's ask on the pull request, raising it where none is open. A check already asked stays as it is.
    async fn check_ask_added(&self, job: &str, manifest: &str, number: u64, rule: &ReviewRule, tools: &[String]) {
        let kept = self.store().lock().await.check_asks_of(job).unwrap_or_default();
        let open = kept.iter().find(|one| one.manifest_id == manifest && one.number == number).and_then(ask_of);
        let mut ask = match open {
            Some(ask) => ask,
            None => CheckAsk {
                repository: self.check_repository_named(manifest).await,
                number,
                title: self.pull_title(manifest, number).await.unwrap_or_default(),
                checks: Vec::new(),
                merge_held: false,
            },
        };
        let resolved = self.repositories().serving(manifest).map(|served| self.review_tools_resolved(served.root()));
        for tool in tools {
            if ask.checks.iter().any(|one| one.id == *tool) {
                continue;
            }
            let def = resolved.as_ref().and_then(|resolved| resolved.get(tool));
            let pick = rule.pick(tool);
            ask.checks.push(AskedCheck {
                id: tool.clone(),
                name: def.map_or_else(|| tool.clone(), |def| def.name.clone()),
                model: def.and_then(|def| def.model.clone()).unwrap_or_else(|| self.review_model()),
                scope: pick.map(|pick| scope_of(&pick.only)).unwrap_or_default(),
                blocking: pick.is_some_and(|pick| pick.blocking),
            });
        }
        self.check_ask_kept(job, manifest, number, ask).await;
    }

    /// Keep `ask`, or take it down where no check is left in it, and publish the Job.
    async fn check_ask_kept(&self, job: &str, manifest: &str, number: u64, mut ask: CheckAsk) {
        ask.merge_held = ask.checks.iter().any(|one| one.blocking);
        {
            let mut store = self.store().lock().await;
            if ask.checks.is_empty() {
                let _ = store.drop_check_ask(job, manifest, number);
            } else if let Ok(body) = ipc::encode(&ask) {
                let at = self.now().as_str().to_string();
                let _ = store.keep_check_ask(job, manifest, number, &body, &at);
            }
        }
        let _ = self.published_hosted(job).await;
    }

    /// Every Job's open ask on a pull request. Refused where none is, so an act on a stale card says so.
    async fn asks_on(&self, manifest: &str, number: u64) -> Result<Vec<(KeptCheckAsk, CheckAsk)>, Refusal> {
        let kept = self.store().lock().await.check_asks_of_pull(manifest, number).map_err(|why| self.ledger_fault(why))?;
        let asks: Vec<(KeptCheckAsk, CheckAsk)> = kept.into_iter().filter_map(|one| ask_of(&one).map(|ask| (one, ask))).collect();
        if asks.is_empty() {
            return Err(self.act_refused(format!("no review checks wait for your OK on #{number}")));
        }
        Ok(asks)
    }

    /// `run_asked_checks`: the checks named start now, and every other check of the ask is skipped.
    pub async fn check_asks_run(self: &Arc<Self>, run: RunAskedChecks) -> Result<CheckAskAnswered, Refusal> {
        let manifest = self.check_repository_of(&run.repository).await?;
        let number = run.number;
        let asks = self.asks_on(&manifest, number).await?;
        let mut out = CheckAskAnswered { number, head: None, started: Vec::new(), skipped: Vec::new(), refused: Vec::new() };
        for wanted in run.tools.iter().filter(|tool| !asks.iter().any(|(_, ask)| ask.checks.iter().any(|one| one.id == **tool))) {
            out.refused.push(format!("{wanted}: not waiting for your OK on #{number}"));
        }
        for (kept, ask) in asks {
            let (to_run, to_skip): (Vec<AskedCheck>, Vec<AskedCheck>) = ask.checks.into_iter().partition(|one| run.tools.contains(&one.id));
            out.skipped.extend(to_skip.into_iter().map(|one| one.id));
            // Down before the runs start, so the hold is theirs from here and not the ask's.
            let _ = self.store().lock().await.drop_check_ask(&kept.session_id, &manifest, number);
            let tools: Vec<String> = to_run.into_iter().map(|one| one.id).collect();
            let started = self.check_tools_started(&kept.session_id, &manifest, number, &tools, false).await;
            out.head = started.set.map(|set| set.head).or(out.head);
            out.started.extend(started.tools);
            out.refused.extend(started.refused);
            let _ = self.published_hosted(&kept.session_id).await;
        }
        Ok(out)
    }

    /// `skip_asked_checks`: the checks named, or every one, are skipped, and the ask shrinks or goes.
    pub async fn check_asks_skipped(&self, skip: SkipAskedChecks) -> Result<CheckAskAnswered, Refusal> {
        let manifest = self.check_repository_of(&skip.repository).await?;
        let number = skip.number;
        let asks = self.asks_on(&manifest, number).await?;
        let mut out = CheckAskAnswered { number, head: None, started: Vec::new(), skipped: Vec::new(), refused: Vec::new() };
        let named = |id: &str| skip.tools.as_ref().is_none_or(|tools| tools.iter().any(|one| one == id));
        for wanted in skip.tools.iter().flatten().filter(|tool| !asks.iter().any(|(_, ask)| ask.checks.iter().any(|one| one.id == **tool))) {
            out.refused.push(format!("{wanted}: not waiting for your OK on #{number}"));
        }
        for (kept, mut ask) in asks {
            let (skipped, left): (Vec<AskedCheck>, Vec<AskedCheck>) = ask.checks.into_iter().partition(|one| named(&one.id));
            out.skipped.extend(skipped.into_iter().map(|one| one.id));
            ask.checks = left;
            self.check_ask_kept(&kept.session_id, &manifest, number, ask).await;
        }
        Ok(out)
    }

    /// Whether a blocking Ask me check waits on a pull request, in a sentence that names it.
    pub async fn asks_holding(&self, manifest: &str, number: u64) -> Option<String> {
        let kept = self.store().lock().await.check_asks_of_pull(manifest, number).unwrap_or_default();
        kept.iter().filter_map(ask_of).flat_map(|ask| ask.checks).find(|one| one.blocking).map(|one| format!("#{number} is held: {} waits for your OK", one.name))
    }

    /// Whether a blocking Ask me check waits on any of `job`'s asks.
    pub async fn job_asks_holding(&self, job: &str) -> Option<String> {
        let kept = self.store().lock().await.check_asks_of(job).unwrap_or_default();
        kept.iter().find_map(|one| ask_of(one)?.checks.into_iter().find(|check| check.blocking).map(|check| format!("#{} is held: {} waits for your OK", one.number, check.name)))
    }
}
