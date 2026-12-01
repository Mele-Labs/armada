//! A pull request by repository and number, through a real Fleet and a scripted
//! forge: what is read, what each act refuses before it writes, what it asks
//! the forge for, and what the session ledger holds afterwards. Since 23.48.
//!
//! **No forge is called.** `FakeVcs` stands in for `gh`, and a test that says a
//! merge was refused says so by counting what the fake was asked to write.

use std::sync::Arc;
use std::time::Duration;

use adapter_traits::{
    NotMerged, PullRequestFacts, PullRequestStanding, UnderReview, WhatTheForgeRan,
};
use api::{Next, PullRequests, Refusal, Sessions, Subscription};
use ipc::{
    AttachmentReport, AttachmentState, ForgeChecks, ManifestId, PullRequestStanding as Wire, SessionFact, SessionId, SessionRecord, SessionReport,
};
use testkit::{FakeWorkProduct, Merging};

use fleet::daemon::Fleet;
use crate::daemon::{fittings, one, workflow_named};
use crate::session_issues::with_origin;
use fleet::test_support::tmp::TempDir;

pub type Fixture = Fleet;

pub const ADDRESS: &str = "https://forge.invalid/armada/pull/12";

pub fn a_fleet(home: &TempDir) -> Fixture {
    let mut fittings = fittings(home, FakeWorkProduct::changed(&[]));
    fittings.starting().workflows = one(workflow_named("code_review"));
    // A base, since the merge queue is the base branch's.
    fittings.starting().manifest = config::Manifest::parse(
        std::path::Path::new("armada.yml"),
        "version: 1\nid: 01FIXTUREMANIFEST\nbase: main\n",
    )
    .expect("parses");
    Fleet::assembled(fittings)
}

pub fn facts(standing: PullRequestStanding) -> PullRequestFacts {
    PullRequestFacts {
        merge_state: adapter_traits::MergeState::Unknown,
        standing,
        branch: "fleet/pr-acts".into(),
        base: "main".into(),
        auto_merge: false,
        title: "Take a draft out".into(),
        url: ADDRESS.into(),
        body: None,
        closes: Vec::new(),
    }
}

pub fn forge_ran(fleet: &Fixture, ran: WhatTheForgeRan) {
    fleet.fake_vcs().now_under_review(UnderReview {
        checks: ran,
        ..UnderReview::unreadable()
    });
}

pub fn passed() -> WhatTheForgeRan {
    WhatTheForgeRan::AllPassed { checks: 2 }
}

pub fn running() -> WhatTheForgeRan {
    WhatTheForgeRan::StillWaiting {
        finished: 1,
        checks: 2,
    }
}

pub fn manifest(fleet: &Fixture) -> (ManifestId, String) {
    let one = fleet.repositories().first().expect("a served repository");
    (
        ManifestId::carried(one.manifest().id().as_str()),
        one.root().to_string(),
    )
}

pub fn code(refusal: &Refusal) -> &str {
    &refusal.error().code
}

pub async fn a_session_holding_pull_request_12(fleet: &Fixture, id: &str) -> SessionRecord {
    let (_, root) = manifest(fleet);
    let report = |fact| SessionReport {
        harness: "a_harness".into(),
        session_id: SessionId::carried(id),
        fact,
    };
    fleet
        .report_session(report(SessionFact::Started {
            cwd: root,
            title: Some("fix the ledger".into()),
            origin: ipc::SessionOrigin::Terminal,
            mod_version: None,
        }))
        .await
        .expect("started");
    fleet
        .report_session(report(SessionFact::Attached {
            attachment: AttachmentReport {
                kind: "pr".into(),
                target: "12".into(),
                detail: Default::default(),
            },
        }))
        .await
        .expect("attached")
}

/// Wait for the `session.changed` the ledger publishes when it follows an act's pull request, which
/// is after the act's reply.
pub async fn ledger_followed(watching: &mut Subscription, id: &str) {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match watching.next().await {
                Some(Next::Send(delivered)) => {
                    if let ipc::Event::SessionChanged(record) = delivered.event {
                        if record.id.as_str() == id {
                            return;
                        }
                    }
                }
                other => panic!("the stream ended: {other:?}"),
            }
        }
    })
    .await
    .expect("the ledger followed the act");
}

pub async fn the_row(fleet: &Fixture, id: &str, kind: &str) -> ipc::Attachment {
    let listed = fleet
        .list_sessions(None, Some(id.into()), None)
        .await
        .expect("listed");
    let session = listed
        .sessions
        .into_iter()
        .find(|one| one.id.as_str() == id)
        .expect("the session");
    session
        .attachments
        .into_iter()
        .find(|one| one.kind == kind)
        .expect("the row")
}

// ---------------------------------------------------- one a session opened

/// The address of pull request 12 in the repository `with_origin` makes the served one.
pub const OWN_ADDRESS: &str = "https://forge.invalid/o/r/pull/12";

/// What the mod tells of a pull request the agent opened, standing in `cwd`: the address `gh pr create` printed.
pub async fn opened(fleet: &Fixture, id: &str, cwd: &str, address: &str) {
    let report = |fact| SessionReport {
        harness: "a_harness".into(),
        session_id: SessionId::carried(id),
        fact,
    };
    fleet
        .report_session(report(SessionFact::Started {
            cwd: cwd.into(),
            title: None,
            origin: ipc::SessionOrigin::Terminal,
            mod_version: None,
        }))
        .await
        .expect("started");
    fleet
        .report_session(report(SessionFact::Attached {
            attachment: AttachmentReport {
                kind: "pr".into(),
                target: "12".into(),
                detail: [
                    ("url".to_string(), address.to_string()),
                    ("address".to_string(), address.to_string()),
                    ("created".to_string(), "true".to_string()),
                ]
                .into(),
            },
        }))
        .await
        .expect("attached");
}
