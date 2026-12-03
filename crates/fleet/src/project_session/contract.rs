//! Each project's first mate contract, kept in Fleet's store. **Only the person's route writes one** (`save_first_mate`,
//! which `api::callers::THE_PERSONS_OWN` refuses to anything inside a Job or the first mate), so the first mate cannot
//! change its own switches, settings or permissions. Whether it is on decides which projects' sessions run (`session`).
//! `.armada/documents/first-mate.html`, *Its contract and how it learns*.

use api::Refusal;
use ipc::{FirstMateContract, WireError};
use store::KeptFirstMate;

use crate::daemon::Fleet;

/// The refusal for a contract that would not keep.
pub const FIRST_MATE_REFUSED: &str = "fleet.first_mate_refused";

/// What it is called where he named it nothing.
pub const DEFAULT_NAME: &str = "First mate";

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
    None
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

    /// `get_first_mate`.
    pub async fn first_mate_read(&self, project: String) -> Result<FirstMateContract, Refusal> {
        let project = self.operator_project_known(&project).await?;
        self.first_mate_of(&project).await
    }

    /// `save_first_mate`: the contract kept whole. The tick starts or ends the session.
    pub async fn first_mate_saved(&self, project: String, contract: FirstMateContract) -> Result<FirstMateContract, Refusal> {
        let project = self.operator_project_known(&project).await?;
        if let Some(why) = unkeepable(&contract) {
            return Err(Refusal::Unacceptable(WireError::raised(FIRST_MATE_REFUSED, format!("nothing was kept: {why}"), self.run_id())));
        }
        let saved_at = self.now().as_str().to_string();
        let contract = FirstMateContract { project: project.clone(), saved_at: None, ..contract };
        let text = ipc::encode(&contract).map_err(|why| Refusal::Fault(WireError::raised(FIRST_MATE_REFUSED, why.to_string(), self.run_id())))?;
        let kept = KeptFirstMate { project: project.clone(), on: contract.on, contract: text, saved_at: saved_at.clone() };
        self.store().lock().await.keep_first_mate(&kept).map_err(|why| self.ledger_fault(why))?;
        Ok(FirstMateContract { saved_at: Some(saved_at), ..contract })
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
