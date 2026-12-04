//! A rule's `run_judges`: one reading for each picked judge type on the Job's pull request, started
//! through the door a press uses ([`Fleet::judge_started`]), so each lands on the Job as a press's does and
//! keeps its own place beside the other judges'. `docs/concepts/judge.md`.
//!
//! **Only on the pull request opening, and only once.** Settings › Pull requests › Judges saves its rule
//! on `pull_request_opened`, which is heard once for a Job, so a push that later adds a file the rule's
//! `changes` lines pick runs nothing. A judge whose reading of the pull request is still going is not
//! started a second time.

use std::sync::Arc;

use core_model::rule::Words;
use ipc::{AskJudge, JudgeArtifact, JudgeKind, SessionId};
use store::KeptRuleAct;

use super::pulling::{number_of, pulls_held};
use crate::daemon::Fleet;
use crate::judge_serving::Judged;

impl Fleet {
    /// Start a reading of the pull request for each of `judges`. `Ok` says what was started, `Err` why
    /// nothing was. **A judge the Job's repository does not define is named in either**, and the others
    /// still start.
    pub async fn rule_judges_run(self: &Arc<Self>, row: &KeptRuleAct, judges: &[Words]) -> Result<String, String> {
        let job = row.session_id.as_str();
        let held = pulls_held(&*self.store().lock().await, job).map_err(|why| why.to_string())?;
        let number = number_of(row, &held).ok_or("the Job has no pull request for the judges to read")?;
        // The pull request's own title where the ledger holds it, as a press from its page names it.
        let title = held
            .iter()
            .rev()
            .find(|one| one.target == number.to_string())
            .and_then(|one| one.detail.get("title"))
            .map(|title| title.trim())
            .filter(|title| !title.is_empty())
            .map_or_else(|| format!("Pull request #{number}"), str::to_string);
        let (mut started, mut going, mut refused) = (Vec::new(), Vec::new(), Vec::new());
        let mut asked: Vec<&str> = Vec::new();
        for judge in judges.iter().map(Words::as_str) {
            if asked.contains(&judge) {
                continue;
            }
            asked.push(judge);
            let ask = AskJudge {
                session_id: SessionId::carried(job),
                artifact: JudgeArtifact { kind: JudgeKind::PullRequest, id: number.to_string(), title: title.clone() },
                prompt: String::new(),
                judge: Some(judge.to_string()),
            };
            let named = |reading: ipc::JudgeReading| reading.judge_name.unwrap_or_else(|| judge.to_string());
            match Arc::clone(self).judge_started(ask).await {
                Ok(Judged::Started(reading)) => started.push(named(reading)),
                Ok(Judged::Going(reading)) => going.push(named(reading)),
                Err(why) => refused.push(why.error().message.clone()),
            }
        }
        if started.is_empty() && going.is_empty() {
            return Err(match refused.is_empty() {
                true => String::from("the rule names no judge"),
                false => refused.join(". "),
            });
        }
        let mut said = Vec::new();
        if !started.is_empty() {
            said.push(format!("Started {} on #{number}", started.join(", ")));
        }
        if !going.is_empty() {
            said.push(format!("Already reading #{number}: {}", going.join(", ")));
        }
        if !refused.is_empty() {
            said.push(format!("Not started: {}", refused.join(". ")));
        }
        Ok(said.join(". "))
    }
}
