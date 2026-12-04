//! Each project's first mate contract, kept in Fleet's store. **Only the person's route writes one** (`save_first_mate`,
//! which `api::callers::THE_PERSONS_OWN` refuses to anything inside a Job or the first mate), so the first mate cannot
//! change its own switches, settings or permissions. Whether it is on decides which projects' sessions run (`session`).
//! `.armada/documents/first-mate.html`, *Its contract and how it learns*.

use api::Refusal;
use ipc::{FirstMateContract, FirstMateNights, WireError};
use store::KeptFirstMate;

use crate::daemon::Fleet;

/// The refusal for a contract that would not keep.
pub const FIRST_MATE_REFUSED: &str = "fleet.first_mate_refused";

/// What it is called where he named it nothing.
pub const DEFAULT_NAME: &str = "First mate";

/// Whether `at` is a time of day as `HH:MM`, 24 hours.
fn clock_time(at: &str) -> bool {
    let digits = |part: &str, below: u8| part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_digit()) && part.parse::<u8>().is_ok_and(|number| number < below);
    at.split_once(':').is_some_and(|(hours, minutes)| digits(hours, 24) && digits(minutes, 60))
}

/// Why `contract` would not keep, where it would not.
fn unkeepable(contract: &FirstMateContract) -> Option<&'static str> {
    if contract.rules.iter().any(|rule| rule.trim().is_empty()) {
        return Some("a rule is blank");
    }
    if contract.brings.iter().any(|line| line.trim().is_empty()) {
        return Some("a line of what it brings you is blank");
    }
    if contract.daily_tokens == Some(0) {
        return Some("a daily cap of 0 tokens would stop it before it starts; leave the cap out for none");
    }
    if matches!(&contract.nights, FirstMateNights::PauseAt { at } if !clock_time(at)) {
        return Some("the time to pause his Jobs at night is not HH:MM, such as 22:30");
    }
    if contract.building_cap == Some(0) {
        return Some("a building cap of 0 would let none of its Jobs build; leave the cap out for none");
    }
    None
}

/// Whether `contract` would keep, and why not where it would not: the check the home Mac makes, made on the copy first
/// so a refusal does not wait on a Mac that sleeps.
pub fn contract_checked(contract: &FirstMateContract) -> Result<(), &'static str> {
    unkeepable(contract).map_or(Ok(()), Err)
}

/// The contract as the first mate is told it, under its rules: a heading, then each part he filled, as lines.
pub(super) fn told(contract: &FirstMateContract) -> String {
    let mut out = vec!["Your contract for this project, as he wrote it. Only he changes it.".to_string()];
    let lines = |head: &str, rows: &[String]| match rows.is_empty() {
        true => None,
        false => Some(format!("{head}\n{}", rows.iter().map(|row| format!("- {}", row.trim())).collect::<Vec<_>>().join("\n"))),
    };
    if !contract.words.trim().is_empty() {
        out.push(contract.words.trim().to_string());
    }
    out.extend(lines("Bring him:", &contract.brings));
    out.extend(lines("Flag to him any Job that touches:", &contract.pinned_paths));
    let switches: Vec<String> = contract.switches.iter().map(|one| format!("{}: {}", switch_said(one.name), mode_said(one.mode))).collect();
    out.extend(lines("Switches:", &switches));
    out.extend(lines("His rules:", &contract.rules));
    if let Some(cap) = contract.daily_tokens {
        out.push(format!("Daily cap: {cap} tokens. Past it, stop acting and tell him once."));
    }
    out.push(match &contract.nights {
        FirstMateNights::KeepRunning => "Nights: keep his Jobs running.".to_string(),
        FirstMateNights::PauseAt { at } => format!("Nights: pause his Jobs at {at}, and resume them in the morning when he is back."),
    });
    if let Some(cap) = contract.building_cap {
        out.push(format!("Building cap: {cap} of this project's Jobs build at once. Start more later, when Vitals and the Jobs building allow."));
    }
    out.join("\n\n")
}

fn switch_said(name: ipc::FirstMateSwitchName) -> &'static str {
    match name {
        ipc::FirstMateSwitchName::AnswerSimpleAsks => "answer simple asks",
        ipc::FirstMateSwitchName::NudgeStuckJobs => "nudge stuck Jobs",
        ipc::FirstMateSwitchName::FoldDuplicateWork => "fold duplicate work",
    }
}

fn mode_said(mode: ipc::FirstMateSwitchMode) -> &'static str {
    match mode {
        ipc::FirstMateSwitchMode::Off => "off",
        ipc::FirstMateSwitchMode::Trial => "in trial, so say what you would do and do nothing",
        ipc::FirstMateSwitchMode::Acting => "acting",
    }
}

impl Fleet {
    /// `project`'s contract as kept, or the default, off, where none was saved. A kept contract that no longer reads
    /// answers the default, and is warned of.
    pub async fn first_mate_of(&self, project: &str) -> Result<FirstMateContract, Refusal> {
        let kept = self.store().lock().await.first_mate(project).map_err(|why| self.ledger_fault(why))?;
        let Some(kept) = kept else {
            return Ok(FirstMateContract { project: project.to_string(), ..FirstMateContract::default() });
        };
        match ipc::decode_body::<FirstMateContract>("a first mate's contract", kept.contract.as_bytes()) {
            Ok(contract) => Ok(FirstMateContract { project: project.to_string(), on: kept.on, saved_at: Some(kept.saved_at), ..contract }),
            Err(why) => {
                self.warned("a first mate's contract did not read, so it is off", format!("{project}: {why}"));
                Ok(FirstMateContract { project: project.to_string(), ..FirstMateContract::default() })
            }
        }
    }

    /// `get_first_mate`, with since when it is past today's cap where it is.
    /// **A copy of a project his other Mac holds is read from the copy**, which carries that Mac's contract: its first mate
    /// runs there, and this Mac shows the same row.
    pub async fn first_mate_read(&self, project: String) -> Result<FirstMateContract, Refusal> {
        if !self.project_own(&project) {
            if let Some(copy) = self.project_copies().await?.into_iter().find(|one| one.id == project) {
                return Ok(copy.first_mate.map_or_else(|| FirstMateContract { project: project.clone(), ..FirstMateContract::default() }, |contract| *contract));
            }
        }
        let project = self.operator_project_known(&project).await?;
        let contract = self.first_mate_of(&project).await?;
        // A cap he took off since the last tick is no cap now.
        let past_cap_since = self.first_mate_past_cap_since(&project).filter(|_| contract.daily_tokens.is_some());
        Ok(FirstMateContract { past_cap_since, ..contract })
    }

    /// A contract refused as one that would not keep, for `why`.
    pub fn first_mate_refused(&self, why: &str) -> Refusal {
        Refusal::Unacceptable(WireError::raised(FIRST_MATE_REFUSED, format!("nothing was kept: {why}"), self.run_id()))
    }

    /// `save_first_mate`: the contract kept whole. The tick starts or ends the session. **On a copy of a project his other
    /// Mac holds, it goes to that Mac**, as an edit of the copy does, since its first mate runs there; the answer is the
    /// contract as the copy shows it.
    pub async fn first_mate_saved(&self, project: String, contract: FirstMateContract) -> Result<FirstMateContract, Refusal> {
        if !self.project_own(&project) {
            if let Some(mac) = self.copy_of_project(Some(&project)).await? {
                self.act_on_copy(&mac, ipc::ProjectAct::SaveFirstMate { project: project.clone(), contract: Box::new(contract) }).await?;
                return self.first_mate_read(project).await;
            }
        }
        let project = self.operator_project_known(&project).await?;
        if let Some(why) = unkeepable(&contract) {
            return Err(self.first_mate_refused(why));
        }
        let saved_at = self.now().as_str().to_string();
        let contract = FirstMateContract { project: project.clone(), saved_at: None, past_cap_since: None, ..contract };
        let text = ipc::encode(&contract).map_err(|why| Refusal::Fault(WireError::raised(FIRST_MATE_REFUSED, why.to_string(), self.run_id())))?;
        let kept = KeptFirstMate { project: project.clone(), on: contract.on, contract: text, saved_at: saved_at.clone() };
        self.store().lock().await.keep_first_mate(&kept).map_err(|why| self.ledger_fault(why))?;
        // The copy on his other Mac carries the contract, so it hears of the change.
        if self.project_shared(&project) {
            self.projects_published().await;
        }
        Ok(FirstMateContract { saved_at: Some(saved_at), ..contract })
    }

    /// A contract saved on his other Mac's copy of `project`, kept here where `at`, when he saved it there, is not older
    /// than the contract kept here. **An older one leaves the kept contract as it is**, as an older edit leaves a task's
    /// field.
    pub async fn first_mate_saved_from_mac(&self, project: String, contract: FirstMateContract, at: Option<i64>) -> Result<ipc::Projects, Refusal> {
        let kept_at = self.store().lock().await.first_mate(&project).map_err(|why| self.ledger_fault(why))?.and_then(|kept| crate::build_noting::utc_millis(&kept.saved_at));
        let stale = matches!((at, kept_at), (Some(at), Some(kept_at)) if at < kept_at);
        if !stale {
            self.first_mate_saved(project, contract).await?;
        }
        api::Projects::list_projects(self).await
    }

    /// The projects whose first mate is on and that he still has.
    pub(super) async fn first_mates_on(&self) -> Vec<String> {
        let on = self.store().lock().await.first_mates_on().unwrap_or_default();
        let mut known = Vec::new();
        for project in on {
            if self.operator_project_known(&project).await.is_ok() {
                known.push(project);
            }
        }
        known
    }

    /// The name drawn for `project`'s session: his, or [`DEFAULT_NAME`].
    pub(super) async fn first_mate_name(&self, project: &str) -> String {
        let named = self.first_mate_of(project).await.map(|contract| contract.name).unwrap_or_default();
        match named.trim() {
            "" => DEFAULT_NAME.to_string(),
            name => name.to_string(),
        }
    }
}
