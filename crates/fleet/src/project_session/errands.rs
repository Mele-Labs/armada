//! The errands he hands a project's first mate, kept in Fleet's store so a restart or a hand on at the context limit loses
//! none: the first mate reads them back with `list_errands`. Fleet keeps the words and does nothing with them. `until` and
//! `every` are his words or a time, kept as text and never read. Setting and ending an errand are in the first mate's
//! record like any act through the door, and the gate holds both to its own project.

use api::Refusal;
use ipc::{EndErrand, Errand, ErrandState, Errands, SetErrand, WireError};
use store::KeptErrand;

use crate::daemon::Fleet;

/// The refusal for an errand or an end that would not keep.
pub const ERRAND_REFUSED: &str = "fleet.errand_refused";

/// The refusal for an errand the project does not keep.
pub const NO_SUCH_ERRAND: &str = "fleet.no_such_errand";

/// The refusal for an errand that already ended.
pub const ERRAND_ENDED: &str = "fleet.errand_ended";

const OPEN: &str = "open";

fn errand_of(kept: KeptErrand) -> Errand {
    let state = if kept.state == OPEN { ErrandState::Open } else { ErrandState::Ended };
    Errand {
        id: kept.id,
        project: kept.project,
        words: kept.words,
        until: kept.until,
        every: kept.every,
        state,
        set_at: kept.set_at,
        ended_at: kept.ended_at,
        ended_why: kept.ended_why,
    }
}

/// `text` trimmed, or none where it is blank.
fn said(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().to_string()).filter(|text| !text.is_empty())
}

impl Fleet {
    /// `list_errands`: the open errands first, then the ended ones, the newest first.
    pub async fn errands_listed(&self, project: String) -> Result<Errands, Refusal> {
        let project = self.operator_project_known(&project).await?;
        let kept = self.store().lock().await.errands(&project).map_err(|why| self.ledger_fault(why))?;
        Ok(Errands { errands: kept.into_iter().map(errand_of).collect() })
    }

    /// `set_errand`: the errand kept, open.
    pub async fn errand_set(&self, project: String, set: SetErrand) -> Result<Errand, Refusal> {
        let project = self.operator_project_known(&project).await?;
        let words = set.words.trim().to_string();
        if words.is_empty() {
            return Err(Refusal::Unacceptable(WireError::raised(ERRAND_REFUSED, "nothing was kept: an errand has blank words", self.run_id())));
        }
        let kept = KeptErrand {
            id: self.mint().ulid().as_str().to_lowercase(),
            project,
            words,
            until: said(set.until),
            every: said(set.every),
            state: OPEN.to_string(),
            set_at: self.now().as_str().to_string(),
            ended_at: None,
            ended_why: None,
        };
        self.store().lock().await.keep_errand(&kept).map_err(|why| self.ledger_fault(why))?;
        Ok(errand_of(kept))
    }

    /// `end_errand`: the open errand of this project ended, with why. One already ended, or of another project, is refused and left as it is.
    pub async fn errand_ended(&self, project: String, errand: String, end: EndErrand) -> Result<Errand, Refusal> {
        let project = self.operator_project_known(&project).await?;
        let why = end.why.trim().to_string();
        if why.is_empty() {
            return Err(Refusal::Unacceptable(WireError::raised(ERRAND_REFUSED, "nothing was changed: an errand ends with a reason", self.run_id())));
        }
        let ended_at = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        let Some(kept) = store.errand(&project, &errand).map_err(|why| self.ledger_fault(why))? else {
            return Err(Refusal::NotFound(WireError::raised(NO_SUCH_ERRAND, format!("project {project} keeps no errand {errand}"), self.run_id())));
        };
        if kept.state != OPEN {
            return Err(Refusal::IllegalMove(WireError::raised(ERRAND_ENDED, format!("errand {errand} already ended"), self.run_id())));
        }
        store.end_errand(&project, &errand, &ended_at, &why).map_err(|why| self.ledger_fault(why))?;
        let ended = store.errand(&project, &errand).map_err(|why| self.ledger_fault(why))?.unwrap_or(KeptErrand { state: "ended".into(), ended_at: Some(ended_at), ended_why: Some(why), ..kept });
        Ok(errand_of(ended))
    }
}
