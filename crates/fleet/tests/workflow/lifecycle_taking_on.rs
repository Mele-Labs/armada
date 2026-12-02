//! What a Job's rows say it holds: the tickets, the pull requests each is for, and the Job that
//! started it. None needs a Fleet, a forge or a tracker to run.

use std::collections::BTreeMap;

use ipc::{Attachment, AttachmentState, Instant};

use fleet::lifecycles::taking_on::{holds, landed, started_by, PullRequestHeld};

fn row(kind: &str, target: &str, state: AttachmentState, detail: &[(&str, &str)]) -> Attachment {
    Attachment {
        kind: kind.into(),
        manifest_id: None,
        target: target.into(),
        state,
        detail: detail.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect::<BTreeMap<_, _>>(),
        since: Instant::carried("t"),
        changed_at: Instant::carried("t"),
    }
}

#[test]
fn a_jobs_rows_name_its_tickets_and_the_pull_requests_each_is_for_and_a_row_given_back_is_not_taken() {
    let rows = [
        row("issue", "ARM-41", AttachmentState::Standing, &[("pull_requests", "812")]),
        row("issue", "ARM-42", AttachmentState::Standing, &[("pull_requests", "812,900")]),
        row("issue", "ARM-43", AttachmentState::GivenBack, &[("pull_requests", "812")]),
        row("pr", "812", AttachmentState::Standing, &[("state", "open")]),
        row("pr", "700", AttachmentState::GivenBack, &[]),
        row("branch", "armada/x", AttachmentState::Standing, &[]),
    ];
    let held = holds(&rows);
    assert_eq!(held.tickets, ["ARM-41", "ARM-42"]);
    assert_eq!(
        held.pull_requests,
        [PullRequestHeld { number: "812".into(), tickets: vec!["ARM-41".into(), "ARM-42".into()] }]
    );
    assert!(!landed(&rows));
    assert!(landed(&[row("pr", "812", AttachmentState::Spent, &[("state", "merged")])]));
    assert_eq!(started_by(&[row("started_by", "parent-1", AttachmentState::Spent, &[])]), Some("parent-1"));
    assert_eq!(started_by(&rows), None);
}
