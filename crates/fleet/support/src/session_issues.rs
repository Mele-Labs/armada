//! The issues a Session works on, kept as `issue` rows on the ledger: the ones the person names,
//! and the ones its pull requests close, as the forge names them on the `pr` row's `closes`. A
//! scripted forge and tracker stand in for `gh`.

use std::sync::Arc;

use adapter_traits::{FromOutside, PullRequestStanding, ReadIssue};
use api::{HostedSessions, PullRequests, Sessions};
use testkit::{FakeTracker, FakeTrackers, FakeWorkProduct};
use ipc::{
    AttachmentReport, AttachmentState, SendSessionMessage, SessionFact, SessionId, SessionReport, SessionTag, TagKind,
};

use fleet::daemon::Fleet;
use crate::daemon::fittings;
use crate::pull_requesting::{
    a_fleet, a_session_holding_pull_request_12, facts, forge_ran, manifest, passed, the_row,
};
use crate::session_host::{rig_fitted, Rig};
use fleet::test_support::tmp::TempDir;

/// The served repository made a checkout whose origin is `o/r` on a forge no test reaches.
pub fn with_origin(root: &str) {
    for args in [&["init", "-q"][..], &["remote", "add", "origin", "https://forge.invalid/o/r.git"]] {
        let ran = std::process::Command::new("git").args(args).current_dir(root).output().expect("git");
        assert!(ran.status.success(), "{args:?}");
    }
}

pub fn a_rig() -> Rig {
    let rig = rig_fitted(|_| {});
    with_origin(&rig.root);
    rig
}

/// What the mod tells of an issue the agent filed: the address `gh issue create` printed.
pub async fn filed(fleet: &impl Sessions, id: &str, address: &str) {
    let number = address.rsplit('/').next().expect("a number");
    fleet
        .report_session(SessionReport {
            harness: "a_harness".into(),
            session_id: SessionId::carried(id),
            fact: SessionFact::Attached {
                attachment: AttachmentReport {
                    kind: "issue".into(),
                    target: number.into(),
                    detail: [("address".to_string(), address.to_string())].into(),
                },
            },
        })
        .await
        .expect("attached");
}

/// Every `issue` row the Session holds, by target, ascending.
pub async fn issues<D: Sessions>(fleet: &D, id: &str) -> Vec<ipc::Attachment> {
    let listed = fleet.list_sessions(None, Some(id.into()), None).await.expect("listed");
    let session = listed.sessions.into_iter().find(|one| one.id.as_str() == id).expect("the session");
    let mut rows: Vec<ipc::Attachment> = session.attachments.into_iter().filter(|one| one.kind == "issue").collect();
    rows.sort_by_key(|one| one.target.parse::<u64>().unwrap_or(0));
    rows
}

pub fn targets(rows: &[ipc::Attachment]) -> Vec<&str> {
    rows.iter().map(|one| one.target.as_str()).collect()
}

pub async fn said(rig: &Rig, id: &SessionId, text: &str, mentions: Vec<SessionTag>) {
    Arc::clone(&rig.fleet)
        .send_session_message(SendSessionMessage {
            session_id: id.clone(),
            text: text.into(),
            attachments: Vec::new(),
            mentions,
            sketches: Vec::new(),
        })
        .await
        .expect("taken");
}

/// A rig whose Manifest chose Jira, read by the shipped providers rather than a scripted tracker.
pub fn a_jira_rig() -> Rig {
    let rig = rig_fitted(|fit| {
        fit.trackers = Arc::new(adapters::TrackersByProvider);
        let text = "version: 1\nid: 01FIXTUREMANIFEST\ntracker:\n  provider: jira\n  site: acme\n  project: ABC\n";
        fit.starting_in.as_mut().expect("a served repository").manifest =
            config::Manifest::parse(std::path::Path::new("armada.yml"), text).expect("loads");
    });
    with_origin(&rig.root);
    rig
}

/// A Fleet whose Manifest chose Jira, read by the shipped providers, holding pull request 12 on `s1`.
pub async fn a_jira_fleet_holding_pull_request_12(home: &TempDir) -> crate::pull_requesting::Fixture {
    let mut fitted = fittings(home, FakeWorkProduct::changed(&[]));
    fitted.trackers = Arc::new(adapters::TrackersByProvider);
    let text = "version: 1\nid: 01FIXTUREMANIFEST\nbase: main\ntracker:\n  provider: jira\n  site: acme\n  project: ABC\n";
    fitted.starting().manifest = config::Manifest::parse(std::path::Path::new("armada.yml"), text).expect("loads");
    let fleet = Fleet::assembled(fitted);
    a_session_holding_pull_request_12(&fleet, "s1").await;
    forge_ran(&fleet, passed());
    fleet.fake_vcs().now_pull_request(Some(adapter_traits::PullRequestFacts {
        title: "[ABC-12] Wire it".into(),
        ..facts(PullRequestStanding::Open)
    }));
    fleet
}

pub fn plan_naming(id: &SessionId, issues: &[Option<&str>]) -> ipc::RecordPlan {
    ipc::RecordPlan {
        headline: None,
        you_see: None,
        sketches: Vec::new(),
        summary: "You get a plan.".into(),
        groups: issues
            .iter()
            .enumerate()
            .map(|(at, issue)| ipc::PlanGroupInput {
                sketches: Vec::new(),
                id: None,
                title: format!("Group {at}"),
                agent: "rust-engineer".into(),
                paths: Vec::new(),
                issue: issue.map(str::to_string),
                gives: None,
                look: None,
                preview: false,
                lands_in: None,
                own_job: false,
                gate: Default::default(),
                tasks: vec![ipc::PlanTaskInput { id: None, title: "Do it".into() }],
            })
            .collect(),
        sketch: None,
        walk: None,
        ask_again: false,
        session_id: Some(id.clone()),
    }
}

pub async fn claims(rig: &Rig, id: &SessionId, issue: &str, pulls: &[u64]) -> Result<ipc::IssueClaimed, api::Refusal> {
    rig.fleet
        .claim_issue(
            None,
            ipc::ClaimIssue { issue: issue.into(), session_id: Some(id.clone()), pull_requests: pulls.to_vec() },
        )
        .await
}
