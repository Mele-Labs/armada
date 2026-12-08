//! Which kind of decision a waiting item is, and that what is not a kind always waits. None needs a
//! Fleet to run.

use ipc::AutopilotDecision;

const OLD: &str = "2000-01-01T00:00:00.000Z";

#[test]
fn a_permission_is_a_read_or_a_write_and_only_where_fleet_can_read_all_of_it() {
    use fleet_autopilot::sorting::sorted;
    let card = |tool: &str, detail: &str| ipc::CallInFlight {
        call: "c1".into(),
        manifest_id: ipc::ManifestId::carried("m"),
        asked_at: ipc::Instant::carried(OLD),
        tool: tool.into(),
        detail: detail.into(),
        truncated: false,
        length: None,
        whole: None,
        rule: String::new(),
        offers: vec![ipc::CallAnswer::AllowOnce],
        holding_for_seconds: 60,
        questions: Vec::new(),
        reaches: None,
        reaches_to: None,
        kind: None,
    };
    let item = |card: &ipc::CallInFlight| ipc::WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id: "perm:c1".into(),
        text: format!("{} {}", card.tool, card.detail),
        since: ipc::Instant::carried(OLD),
        source: ipc::WaitingSource::Permission,
        act: None,
        options: Vec::new(),
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: None,
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: None,
        check_ask: None,
        first_mate: None,
    };
    let kind = |card: ipc::CallInFlight| sorted(&item(&card), Some(&card));
    assert_eq!(kind(card("Read", "src/lib.rs")), Some(AutopilotDecision::Reads));
    assert_eq!(kind(card("Edit", "src/lib.rs")), Some(AutopilotDecision::Writes));
    assert_eq!(kind(card("Bash", "cargo build")), Some(AutopilotDecision::Writes), "a run command is a write");
    assert_eq!(kind(card("Bash", "")), None, "a command Fleet cannot read waits");
    assert_eq!(kind(ipc::CallInFlight { truncated: true, ..card("Bash", "cargo build -p") }), None);
    assert_eq!(kind(card("Bash", "rm -rf target")), None, "destructive waits");
    assert_eq!(kind(card("mcp__elsewhere__post", "x")), None, "a tool nobody named waits");
    assert_eq!(kind(ipc::CallInFlight { reaches: Some("/etc".into()), ..card("Read", "/etc/hosts") }), None);
}

#[test]
fn everything_but_the_kinds_waits_whatever_is_checked() {
    use fleet_autopilot::sorting::sorted;
    for source in [
        ipc::WaitingSource::WindowAsk,
        ipc::WaitingSource::Replied,
        ipc::WaitingSource::Done,
        ipc::WaitingSource::FirstMessage,
        ipc::WaitingSource::Delivery,
        ipc::WaitingSource::Sketch,
        ipc::WaitingSource::RuleAct,
    ] {
        let one = ipc::WaitingItem {
            order: 0,
            why: String::new(),
            approves: false,
            id: "a".into(),
            text: "Which colour?".into(),
            since: ipc::Instant::carried(OLD),
            source,
            act: None,
            options: vec![ipc::WaitingOption { label: "Blue (Recommended)".into(), description: None, picture: None }],
            steps: Vec::new(),
            place: None,
            confirmed: false,
            holders: Vec::new(),
            creating_since: None,
            create_refused: None,
            artifact: None,
            goal_met: None,
            done: None,
            quiz: None,
            read: None,
            about_jobs: Vec::new(),
            area: None,
            check_leftovers: None,
            check_ask: None,
            first_mate: None,
        };
        assert_eq!(sorted(&one, None), None, "{source:?}");
    }
    let errand = ipc::WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id: "a".into(),
        text: "Merge once ci is green".into(),
        since: ipc::Instant::carried(OLD),
        source: ipc::WaitingSource::Agent,
        act: Some(ipc::WaitingAct { kind: ipc::WaitingActKind::Run, target: "gh pr merge 1".into(), on: None }),
        options: vec![ipc::WaitingOption { label: "Go (Recommended)".into(), description: None, picture: None }],
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: None,
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: None,
        check_ask: None,
        first_mate: None,
    };
    assert_eq!(sorted(&errand, None), None, "an errand always waits");
}
