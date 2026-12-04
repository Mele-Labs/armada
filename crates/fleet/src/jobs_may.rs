//! What a project lets its Jobs change on its board, a kind at a time: `ask` holds the change for his Approve, `add`
//! writes it at once, `off` refuses it. `docs/practices/protocol/projects.md`, *What a Job proposes*.

use api::Refusal;
use core_model::{BoardAct, JobsMay, JobsMayChange};
use ipc::{JobsMayChangeSet, ResolvedJobsMayChange};

use crate::daemon::Fleet;

/// A Job's change of a kind its project does not allow. A 409.
pub const BOARD_CHANGE_OFF: &str = "fleet.board_change_off";

fn may_wire(may: JobsMay) -> ipc::JobsMay {
    match may {
        JobsMay::Ask => ipc::JobsMay::Ask,
        JobsMay::Add => ipc::JobsMay::Add,
        JobsMay::Off => ipc::JobsMay::Off,
    }
}

fn may_read(may: ipc::JobsMay) -> JobsMay {
    match may {
        ipc::JobsMay::Ask => JobsMay::Ask,
        ipc::JobsMay::Add => JobsMay::Add,
        ipc::JobsMay::Off => JobsMay::Off,
    }
}

/// What a project names, as the wire carries it. `None` where it names no kind.
pub fn jobs_may_set(named: &JobsMayChange) -> Option<JobsMayChangeSet> {
    let of = |act| named.named(act).map(may_wire);
    let set = JobsMayChangeSet {
        layout: of(BoardAct::Layout),
        metrics: of(BoardAct::Metrics),
        pinned: of(BoardAct::Pinned),
        noting: of(BoardAct::Noting),
        settling: of(BoardAct::Settling),
    };
    (set != JobsMayChangeSet::default()).then_some(set)
}

/// What a project names, from the wire.
pub fn jobs_may_read(set: Option<&JobsMayChangeSet>) -> JobsMayChange {
    let Some(set) = set else { return JobsMayChange::default() };
    JobsMayChange {
        layout: set.layout.map(may_read),
        metrics: set.metrics.map(may_read),
        pinned: set.pinned.map(may_read),
        noting: set.noting.map(may_read),
        settling: set.settling.map(may_read),
    }
}

/// Every kind resolved, what ships where the project names none.
pub fn jobs_may_resolved(named: &JobsMayChange) -> ResolvedJobsMayChange {
    let of = |act| may_wire(named.of(act));
    ResolvedJobsMayChange {
        layout: of(BoardAct::Layout),
        metrics: of(BoardAct::Metrics),
        pinned: of(BoardAct::Pinned),
        noting: of(BoardAct::Noting),
        settling: of(BoardAct::Settling),
    }
}

/// The setting's name on the Project tab's Settings, as Bridge draws it.
fn label(act: BoardAct) -> &'static str {
    match act {
        BoardAct::Layout => "Panels and layout",
        BoardAct::Metrics => "Live panels that run a command",
        BoardAct::Pinned => "Pinned commands",
        BoardAct::Noting => "Noting an open decision",
        BoardAct::Settling => "Settling an open decision",
    }
}

impl Fleet {
    /// What `project` lets a Job do with a change of kind `act`, as its file says now. **`off` is refused here**, with
    /// the setting named and where he changes it.
    pub(crate) async fn board_act_allowed(&self, project: &str, act: BoardAct) -> Result<JobsMay, Refusal> {
        let held = self.project_held(project).await?;
        let may = held.values().jobs_may_change.of(act);
        if may == JobsMay::Off {
            let name = held.name().as_str().to_string();
            let said = format!(
                "Project {name} does not allow this change from a Job: its setting {} is Not allowed. The owner changes it under What Jobs may change on the Project tab, in the Project tab's Settings.",
                label(act)
            );
            return Err(Refusal::IllegalMove(self.board_refusal(BOARD_CHANGE_OFF, said)));
        }
        Ok(may)
    }
}
