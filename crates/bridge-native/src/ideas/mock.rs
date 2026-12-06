//! The ideas the walk and the tests draw: one project, seven stages' worth of ideas, two sub projects and a proposal, read
//! through the same derivation a live Fleet's rows are. The clock stands still so "Last move" reads the same each time.

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use ipc::{IdeaLink, IdeaMove, IdeaProposal, IdeaStage, IdeaTest, Instant, ManifestId, MoveBy, Project, ProjectHolder, ProjectMember, ProjectPageKind, ProjectPageRef, ProjectRow, SessionId, StageFact, SubProject, TaskPull};

/// The project the mock holds.
pub const PROJECT: &str = "mock-armada";
/// Its repository.
const REPOSITORY: &str = "mock-repository";
/// What the clock says.
pub const NOW: &str = "2026-12-05T12:00:00Z";

pub const QUIET: &str = "mock-sub-quiet";
pub const BILLING: &str = "mock-sub-billing";
const QUIET_JOB: &str = "mock-job-quiet";
const BILLING_JOB: &str = "mock-job-billing";
pub const NOTES: &str = "mock-notes";

pub fn now() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(NOW).map_or_else(|_| Utc::now(), |at| at.with_timezone(&Utc))
}

fn minutes_ago(minutes: i64) -> Instant {
    Instant::carried((now() - Duration::minutes(minutes)).to_rfc3339_opts(SecondsFormat::Secs, true))
}

fn holder(session: &str, title: Option<&str>) -> ProjectHolder {
    ProjectHolder { session_id: session.to_string(), title: title.map(str::to_string) }
}

/// One idea as the fixture says it, before it is a row.
struct Seed {
    id: &'static str,
    title: &'static str,
    stage: IdeaStage,
    parent: Option<&'static str>,
    /// The Job that holds it, which puts it in that Job's sub project.
    job: Option<(&'static str, &'static str)>,
    pull: Option<u64>,
    /// A Job proposed this stage.
    proposed: Option<IdeaStage>,
    /// Who moved it, and how many minutes ago.
    by: Option<(MoveBy, i64)>,
    test: Option<IdeaTest>,
    added_by: Option<(&'static str, &'static str)>,
}

fn seed(id: &'static str, title: &'static str, stage: IdeaStage) -> Seed {
    Seed { id, title, stage, parent: None, job: None, pull: None, proposed: None, by: None, test: None, added_by: None }
}

fn row(seed: Seed) -> ProjectRow {
    let held_by = seed.job.map(|(session, title)| holder(session, Some(title)));
    ProjectRow::Task {
        id: seed.id.to_string(),
        manifest_id: ManifestId::carried(REPOSITORY),
        title: seed.title.to_string(),
        notes: String::new(),
        state: seed.stage.state(),
        links: seed.job.map(|(session, title)| IdeaLink::Job { session_id: SessionId::carried(session), title: Some(title.to_string()) }).into_iter().collect(),
        held_by,
        parent: seed.parent.map(str::to_string),
        issues: Vec::new(),
        pulls: seed.pull.map(|number| TaskPull { number, manifest_id: None, title: None, state: None }).into_iter().collect(),
        stage: seed.stage,
        proposed: seed.proposed.map(|stage| IdeaProposal { stage, by: holder(seed.job.map_or(QUIET_JOB, |(session, _)| session), seed.job.map(|(_, title)| title)), at: minutes_ago(9) }),
        last_move: seed.by.map(|(by, ago)| IdeaMove { id: format!("move-{}", seed.id), from: IdeaStage::Idea, to: seed.stage, by, at: minutes_ago(ago), undone: false }),
        test: seed.test,
        folded_into: Vec::new(),
        page: false,
        added_by: seed.added_by.map(|(session, title)| holder(session, Some(title))),
    }
}

fn fleet_fact(fact: StageFact) -> MoveBy {
    MoveBy::Fleet { fact }
}

/// The ideas, one or more in each stage, a sub idea, a proposal, and the three states a test chip is in.
fn rows() -> Vec<ProjectRow> {
    let quiet = Some((QUIET_JOB, "Quiet mode"));
    let billing = Some((BILLING_JOB, "Price tiers"));
    vec![
        row(Seed { by: Some((MoveBy::Person, 2880)), ..seed("idea-waiting", "Say what a Job is waiting on", IdeaStage::Idea) }),
        row(Seed { by: Some((MoveBy::Person, 300)), job: quiet, ..seed("idea-dark", "Dark mode for the Fleet panel", IdeaStage::Shaping) }),
        row(Seed { by: Some((fleet_fact(StageFact::PlanApproved { session_id: SessionId::carried(QUIET_JOB) }), 95)), job: quiet, ..seed("idea-hours", "Quiet hours for notifications", IdeaStage::Planned) }),
        row(Seed { parent: Some("idea-hours"), by: Some((MoveBy::Person, 95)), job: quiet, ..seed("idea-mute", "Mute a Job for an hour", IdeaStage::Idea) }),
        row(Seed { by: Some((MoveBy::Person, 40)), job: billing, pull: Some(4350), proposed: Some(IdeaStage::Landed), ..seed("idea-tiers", "Price tiers page", IdeaStage::Building) }),
        row(Seed { by: Some((fleet_fact(StageFact::Merged { number: 4341, manifest_id: ManifestId::carried(REPOSITORY) }), 180)), job: billing, pull: Some(4341), ..seed("idea-export", "Invoice export", IdeaStage::Landed) }),
        row(Seed {
            by: Some((fleet_fact(StageFact::InBuild { build: "preview".to_string() }), 25)),
            pull: Some(4338),
            test: Some(IdeaTest::Passing),
            added_by: Some((QUIET_JOB, "Quiet mode")),
            ..seed("idea-retry", "Retry a failed upload", IdeaStage::InYourBuild)
        }),
        row(Seed { by: Some((MoveBy::Person, 1500)), pull: Some(4329), ..seed("idea-sidebar", "Resize the sidebar", IdeaStage::InYourBuild) }),
        row(Seed { by: Some((MoveBy::Person, 10_000)), job: billing, pull: Some(4290), ..seed("idea-format", "Retire the old export format", IdeaStage::Done) }),
    ]
}

fn page(id: &str, kind: ProjectPageKind, title: &str, sub_project: Option<&str>, release: Option<&str>, edited: i64) -> ProjectPageRef {
    ProjectPageRef { id: id.to_string(), kind, title: title.to_string(), row: None, sub_project: sub_project.map(str::to_string), revision: 3, edited_at: minutes_ago(edited), release: release.map(str::to_string) }
}

/// The project, with its rows, its pages and the repository it holds.
pub fn project() -> Project {
    Project {
        id: PROJECT.to_string(),
        name: "Armada".to_string(),
        rows: rows(),
        pages: vec![
            page(NOTES, ProjectPageKind::Note, "Why stages move", None, None, 600),
            page(QUIET, ProjectPageKind::SubProject, "Quiet mode", Some(QUIET), Some("2026-12-18"), 95),
            page(BILLING, ProjectPageKind::SubProject, "Billing", Some(BILLING), None, 40),
        ],
        members: vec![ProjectMember { manifest_id: ManifestId::carried(REPOSITORY), folder: None }],
        ..Project::default()
    }
}

/// The open sub projects, oldest first.
pub fn sub_projects() -> Vec<SubProject> {
    let one = |id: &str, name: &str, job: &str, release: Option<&str>| SubProject {
        id: id.to_string(),
        project: PROJECT.to_string(),
        name: name.to_string(),
        goal: name.to_string(),
        jobs: vec![SessionId::carried(job)],
        features: Vec::new(),
        orchestrator: None,
        started_at: minutes_ago(20_000),
        ended_at: None,
        release: release.map(str::to_string),
    };
    vec![one(QUIET, "Quiet mode", QUIET_JOB, Some("2026-12-18")), one(BILLING, "Billing", BILLING_JOB, None)]
}

/// What a move by him does to the mock's rows, as Fleet does it: the stage is set, a proposal is gone and the move is his, now.
pub fn move_row(project: &mut Project, id: &str, stage: IdeaStage) {
    for row in &mut project.rows {
        if let ProjectRow::Task { id: row_id, stage: at, state, proposed, last_move, .. } = row {
            if row_id == id {
                let was = *at;
                *state = stage.state();
                *at = stage;
                *proposed = None;
                *last_move = Some(IdeaMove { id: format!("move-{id}-{}", super::model::slug(stage)), from: was, to: stage, by: MoveBy::Person, at: Instant::carried(NOW), undone: false });
            }
        }
    }
}

/// A new idea at the end of the mock's rows, at the first stage, added and moved by him now.
pub fn add_row(project: &mut Project, title: &str) {
    let id = format!("idea-new-{}", project.rows.len());
    let mut idea = row(seed("", "", IdeaStage::Idea));
    if let ProjectRow::Task { id: row_id, title: text, last_move, .. } = &mut idea {
        *row_id = id.clone();
        *text = title.to_string();
        *last_move = Some(IdeaMove { id: format!("move-{id}"), from: IdeaStage::Idea, to: IdeaStage::Idea, by: MoveBy::Person, at: Instant::carried(NOW), undone: false });
    }
    project.rows.push(idea);
}
