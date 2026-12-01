//! The share filter, one test for each row of what crosses to his other Macs: a Job of an unshared project, or
//! of none, sends nothing and is answered as a Job that does not exist; the same Job sends once its project is
//! shared, and stops the moment it is turned off.

use api::{HostedSessions, Projects, Refusal, Sessions};
use ipc::{EditProject, Event, JobThreadChanged, NewProject, ProjectMember, ReportBug, SessionId, StartSession};

use crate::session_host::{rig_placing, Rig};

/// A project of the rig's repository, unshared as every new one is.
pub async fn project(rig: &Rig, name: &str) -> String {
    let members = Some(vec![ProjectMember { manifest_id: rig.manifest.clone(), folder: None }]);
    let new = NewProject { name: name.to_string(), members, place: None, values: None };
    let projects = rig.fleet.add_project(new).await.expect("added").projects;
    projects.into_iter().find(|one| one.name == name).expect("the project").id
}

pub async fn shared(rig: &Rig, project: &str, on: bool) {
    let edit = EditProject { shared_with_macs: Some(on), ..Default::default() };
    rig.fleet.edit_project(project.to_string(), edit).await.expect("edited");
}

pub async fn job_in(rig: &Rig, project: Option<&str>) -> SessionId {
    let start = StartSession {
        project: project.map(str::to_string),
        manifest_id: rig.manifest.clone(),
        title: Some("Build the pane".to_string()),
        model: None,
        effort: None,
        mode: None,
        root: None,
        fork: None,
        request: None,
        after: None,
        held: false,
        project_rows: Vec::new(),
        on_your_words: None,
        workflow: None,
    };
    rig.fleet.start_session(start).await.expect("started").id
}

pub fn thread_moved(job: &SessionId) -> Event {
    Event::JobThreadChanged(JobThreadChanged { session_id: job.clone(), from: "r1".to_string() })
}

/// What a refusal says, with the id it names taken out, so two refusals can be compared whole.
pub fn said(refused: &Refusal, named: &str) -> (u16, String, String) {
    (refused.status(), refused.error().code.clone(), refused.error().message.replace(named, "<id>"))
}
