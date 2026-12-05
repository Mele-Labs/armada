//! The projects his other Macs share, as this Fleet holds them: kept with their Mac and listed beside its own, sent to
//! Bridge by relay, never sent back out; the edits made on a copy, sent to the Mac that holds it, queued while it
//! cannot be reached and sent when it speaks; and, on the Mac that holds one, the gate and the latest edit winning.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use api::{OtherMacs, Projects, Refusal, Subscription};
use ipc::{
    Event, NewProjectTask, OtherMacProjects, PhoneGateway, Project, ProjectAct,
    ProjectActFromMac, ProjectRow, ProjectTask, ProjectTaskState,
};

use crate::session_host::Rig;
use crate::share::project;
use fleet::phone::{OtherMacRead, PhoneSwitch};

pub const WORK: &str = "mac-work";

pub fn task_row(id: &str, title: &str, manifest: &ipc::ManifestId) -> ProjectRow {
    ProjectRow::Task {
        id: id.to_string(),
        manifest_id: manifest.clone(),
        title: title.to_string(),
        notes: String::new(),
        state: ProjectTaskState::Open,
        held_by: None,
        parent: None,
        issues: Vec::new(),
        pulls: Vec::new(),
        stage: Default::default(),
        proposed: None,
        last_move: None,
        links: Vec::new(),
        test: None,
        folded_into: Vec::new(),
        page: false,
        added_by: None,
    }
}

/// A project Work shares, as Work says it.
pub fn theirs(id: &str, name: &str, rows: Vec<ProjectRow>) -> Project {
    Project { id: id.to_string(), name: name.to_string(), rows, shared_with_macs: true, ..Default::default() }
}

pub async fn hold(rig: &Rig, projects: Vec<Project>) {
    Arc::clone(&rig.fleet).hold_other_mac_projects(OtherMacProjects { mac: WORK.into(), projects }).await.expect("held");
}

pub async fn listed(rig: &Rig) -> ipc::Projects {
    rig.fleet.list_projects().await.expect("listed")
}

pub fn titles_of(projects: &ipc::Projects, project: &str) -> Vec<String> {
    let one = projects.projects.iter().find(|one| one.id == project).expect("the project");
    one.rows
        .iter()
        .filter_map(|row| match row {
            ProjectRow::Task { title, .. } => Some(title.clone()),
            ProjectRow::Issue { .. } => None,
        })
        .collect()
}

pub fn state_in(projects: &ipc::Projects, row: &str) -> ProjectTaskState {
    projects
        .projects
        .iter()
        .flat_map(|one| &one.rows)
        .find_map(|one| match one {
            ProjectRow::Task { id, state, .. } if id == row => Some(*state),
            _ => None,
        })
        .expect("the task")
}

/// Every event already sent. **Read after the call that sent them returns**, so nothing races the read.
pub async fn sent(watching: &mut Subscription) -> Vec<Event> {
    let mut events = Vec::new();
    while let Ok(Some(next)) = tokio::time::timeout(Duration::from_millis(100), watching.next()).await {
        if let api::Next::Send(delivered) = next {
            events.push(delivered.event);
        }
    }
    events
}

pub fn last_projects(events: &[Event]) -> Option<&ipc::Projects> {
    events.iter().rev().find_map(|one| match one {
        Event::ProjectsChanged(projects) => Some(projects),
        _ => None,
    })
}

/// What a refusal says, with the id it names taken out, so two refusals can be compared whole.
pub fn said(refused: &Refusal, named: &str) -> (u16, String, String) {
    (refused.status(), refused.error().code.clone(), refused.error().message.replace(named, "<id>"))
}

/// The Gateway as a stand-in: what Fleet sent which Mac, and what the Mac answers. `None` is a Mac that sleeps.
pub struct Link {
    pub sent: Mutex<Vec<(String, String, ProjectActFromMac)>>,
    pub reply: Mutex<Option<(u16, Vec<u8>)>>,
}

impl Link {
    pub fn new() -> Arc<Link> {
        Arc::new(Link { sent: Mutex::new(Vec::new()), reply: Mutex::new(None) })
    }

    pub fn answers(&self, status: u16, body: &impl serde::Serialize) {
        *self.reply.lock().expect("not poisoned") = Some((status, ipc::encode(body).expect("encodes").into_bytes()));
    }

    pub fn sleeps(&self) {
        *self.reply.lock().expect("not poisoned") = None;
    }

    pub fn calls(&self) -> Vec<ProjectActFromMac> {
        self.sent.lock().expect("not poisoned").iter().map(|(_, _, one)| one.clone()).collect()
    }
}

impl PhoneSwitch for Link {
    fn state(&self) -> PhoneGateway {
        PhoneGateway { on: true, port: 8443, listening: true, why: None }
    }

    fn set(&self, _on: bool) -> PhoneGateway {
        self.state()
    }

    fn send_other_mac(&self, mac: &str, path: &str, body: Vec<u8>) -> OtherMacRead {
        let sent: ProjectActFromMac = ipc::decode("a sent act", &body).expect("a project act");
        self.sent.lock().expect("not poisoned").push((mac.to_string(), path.to_string(), sent));
        let reply = self.reply.lock().expect("not poisoned").clone();
        Box::pin(async move { reply.ok_or_else(|| String::from("Work could not be reached")) })
    }
}

pub fn holder_says(rows: Vec<ProjectRow>) -> ipc::Projects {
    ipc::Projects { projects: vec![theirs("p-notes", "Notes", rows)], loose: Vec::new(), left_out: Vec::new(), left_behind: Vec::new() }
}

pub fn edit_of(title: &str) -> ProjectTask {
    ProjectTask { title: title.to_string(), notes: String::new() }
}

/// An unshared project of this Mac's with one task, "Mine": the project's id and the task's.
pub async fn shop_with_a_task(rig: &Rig) -> (String, String) {
    let shop = project(rig, "Shop").await;
    let projects = rig
        .fleet
        .add_project_task(NewProjectTask { manifest_id: rig.manifest.clone(), project: Some(shop.clone()), title: "Mine".into(), notes: String::new() })
        .await
        .expect("added");
    let row = match &projects.projects.iter().find(|one| one.id == shop).expect("shop").rows[0] {
        ProjectRow::Task { id, .. } => id.clone(),
        other => panic!("{other:?}"),
    };
    (shop, row)
}

pub fn act(act: ProjectAct, at: Option<i64>) -> ProjectActFromMac {
    ProjectActFromMac { act, at }
}
