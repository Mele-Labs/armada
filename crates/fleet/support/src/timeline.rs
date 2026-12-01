//! What Fleet enters on the timeline, as it enters it: through the tap on the real stream, from the
//! merge lines' difference, and from the acts that leave no event.

use std::sync::Arc;

use ipc::{
    FleetTimeline, HubPullCi, HubQueue, HubQueueState, HubPullRequest, MainCiState, MainStanding,
    MergeLine, MergeLineHub, MergeLines, RunId, TimelineAsk, TimelineEvent, TimelineKind,
};
use testkit::FakeWorkProduct;

use crate::daemon::a_fleet;
use fleet::test_support::tmp::TempDir;
use fleet::timeline::{keep_timeline, Between};

pub type Fixture = fleet::Fleet;

/// A Fleet whose timeline is being kept, and the router that serves it.
pub fn kept(home: &TempDir) -> (Arc<Fixture>, axum::Router) {
    let fleet = Arc::new(a_fleet(home, FakeWorkProduct::changed(&["src/log.rs"])));
    assert!(keep_timeline(Arc::clone(&fleet)).is_some(), "started once");
    assert!(keep_timeline(Arc::clone(&fleet)).is_none(), "and not twice");
    let events = fleet.events();
    let app = api::router(api::Served::sharing(Arc::clone(&fleet), RunId::carried("01RUN"), events));
    (fleet, app)
}

pub async fn read(fleet: &Fixture) -> Vec<TimelineEvent> {
    fleet.timeline().settled().await;
    fleet.fleet_timeline(TimelineAsk::default()).await.expect("a timeline").events
}

pub fn kinds(events: &[TimelineEvent]) -> Vec<String> {
    events.iter().map(|one| one.kind.as_wire()).collect()
}

pub fn publish(fleet: &Fixture, json: &str) {
    let event: ipc::Event = ipc::decode("an event", json.as_bytes()).expect("an event");
    fleet.events().publish(event);
}

pub fn session(state: &str, waiting: &str, ended: &str) -> String {
    format!(
        r#"{{"kind":"session.changed","id":"s9","harness":"a-harness","origin":"bridge","manifest_id":"armada",
        "cwd":"/work","title":"Flaky store test","state":"{state}","started_at":"2026-10-12T09:00:00.000Z",
        "last_seen_at":"2026-10-12T09:40:00.000Z","usage":{{}},"attachments":[],{ended}
        "waiting_for":[{waiting}]}}"#
    )
}

pub fn ask(id: &str, source: &str) -> String {
    format!(
        r#"{{"id":"{id}","text":"Run git push?","since":"2026-10-12T09:20:00.000Z","source":"{source}"}}"#
    )
}

pub fn pull(number: u64, ci: Option<HubPullCi>, queue: Option<HubQueue>) -> HubPullRequest {
    HubPullRequest {
        number,
        title: "Gate policy on every run".to_string(),
        branch: "fleet/gate".to_string(),
        url: format!("https://forge.invalid/pull/{number}"),
        author: None,
        ci,
        queue,
        opened_at: None,
        updated_at: None,
        draft: false,
        mergeable: None,
        review: None,
        additions: None,
        deletions: None,
        owner: None,
        merge_by_hand: false,
        mine: true,
    }
}

pub fn main_is(state: MainCiState, read_at: &str) -> MainStanding {
    MainStanding {
        state,
        commit: "a".repeat(40),
        read_at: ipc::Instant::carried(read_at),
        red_since: None,
        failed: if state == MainCiState::Red {
            vec![ipc::MainFailedJob { name: "components_test".into(), check: None, log_url: None, tests: Vec::new() }]
        } else {
            Vec::new()
        },
        merge: None,
        red_commit: None,
        checking: Vec::new(),
    }
}

pub fn lines(main: Option<MainStanding>, open: Vec<HubPullRequest>, merged: Vec<ipc::HubMerged>) -> MergeLines {
    MergeLines {
        lines: vec![MergeLine {
            root: "/repo".to_string(),
            line: Vec::new(),
            off: Vec::new(),
            landed: Vec::new(),
            sent_back: Vec::new(),
            hub: Some(MergeLineHub { main, pull_requests: open, merged, fixing_session: None, fixing_elsewhere: None, checkout: None, forge_read_at: None, quiet_since: None, quiet_reason: None, queue_stuck: None }),
        }],
    }
}

pub fn merged(number: u64, at: &str) -> ipc::HubMerged {
    ipc::HubMerged {
        number,
        title: "Gate policy on every run".to_string(),
        branch: "fleet/gate".to_string(),
        url: format!("https://forge.invalid/pull/{number}"),
        author: None,
        merged_at: ipc::Instant::carried(at),
        commit: None,
        main_run: None,
    }
}

pub fn named(_: &str) -> Option<String> {
    Some("armada".to_string())
}

pub fn kinds_of(facts: &[fleet::timeline::Fact]) -> Vec<String> {
    facts.iter().map(fleet::timeline::Fact::kind_name).collect()
}
