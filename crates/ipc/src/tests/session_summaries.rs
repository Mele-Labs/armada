//! A Session as an agent lists it. `docs/practices/protocol.md`, *An agent lists
//! Sessions in a line each*.

use std::collections::BTreeMap;

use crate::{
    decode, encode, Attachment, AttachmentState, HostedFacts, Instant, ManifestId, SessionId,
    SessionList, SessionMode, SessionOrigin, SessionRecord, SessionState, SessionSummaries,
    SessionTurn, SessionUsage, SessionView, ToolMissing, ToolsMissing, TurnState,
};

fn at() -> Instant {
    Instant::carried("2026-10-13T09:00:00.000Z")
}

fn held(kind: &str, target: &str, state: AttachmentState, detail: &[(&str, &str)]) -> Attachment {
    Attachment {
        kind: kind.to_string(),
        manifest_id: Some(ManifestId::carried("armada")),
        target: target.to_string(),
        state,
        detail: detail
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect::<BTreeMap<_, _>>(),
        since: at(),
        changed_at: at(),
    }
}

fn session(attachments: Vec<Attachment>) -> SessionRecord {
    SessionRecord {
        id: SessionId::carried("s1"),
        mac: None,
        harness: "a-harness".to_string(),
        origin: SessionOrigin::Terminal,
        manifest_id: Some(ManifestId::carried("armada")),
        cwd: "/work/armada".to_string(),
        title: Some("Main is red".to_string()),
        state: SessionState::Live,
        started_at: at(),
        last_seen_at: at(),
        last_turn_at: Some(at()),
        ended_at: None,
        end_reason: None,
        usage: SessionUsage::default(),
        attachments,
        hosted: None,
        terminal: None,
        mod_out_of_date: false,
        mod_version: None,
        tools_missing: None,
        running: Vec::new(),
        waiting_for: Vec::new(),
        with_parent: Vec::new(),
        with_first_mate: Vec::new(),
        done_since: None,
        done_summary: None,
        done_sign_off: None,
        so_far: None,
        standing: None,
        held_until: None,
        pace_held: None,
        snoozed_until: None,
        prioritised: false,
        context_breakdown: None,
        loadout_summary: None,
        on_your_words: false,
        r#mod: false,
        from_job: None,
        from_tab: None,
        mod_of_bay: false,
        operator: false,
        side_job: false,
        auto_land: false,
        activity: None,
        build: None,
        workflow: None,
        proposal: None,
        plan: None,
        touches: Vec::new(),
        workflow_step: None,
        judge_readings: Vec::new(),
        closed: Vec::new(),
        answers: Vec::new(),
        waits: None,
        also_waits: Vec::new(),
        queued_for_place: false,
        live_wait: None,
        later: Vec::new(),
        held_open_by: Vec::new(),
        slot_wait: None,
        stopped: None,
        repairing: None,
        stop_told_by: None,
        turn_since: None,
        last_heard_at: None,
        started: None,
        workflow_visits: Vec::new(),
        skipped_steps: Vec::new(),
        workflow_waiting_on: Vec::new(),
        workflow_strip: None,
        workflow_copy: None,
        in_flight: Vec::new(),
        mark: None,
        viewed_at: None,
        compact: None,
        lanes: None,
        pull_request_drafts: Vec::new(),
        claim_waits: Vec::new(),
        clashes: Vec::new(),
        claims_unsent: false,
        answer_unread: false,
        features: Vec::new(),
    }
}

/// **The line says what is held now.** A merged pull request and a slot given back are the
/// ledger's history, which `get_session` reads.
#[test]
fn a_summary_holds_what_is_standing_and_none_of_the_history() {
    let record = session(vec![
        held("slot", "3", AttachmentState::Standing, &[]),
        held("slot", "2", AttachmentState::GivenBack, &[]),
        held("branch", "topic/sees-sessions", AttachmentState::Standing, &[]),
        held("pr", "2201", AttachmentState::Spent, &[("title", "Old"), ("state", "merged")]),
        held(
            "pr",
            "2230",
            AttachmentState::Standing,
            &[("title", "Say main is red"), ("state", "open"), ("body", "x".repeat(5_000).as_str())],
        ),
        held("subagent", "a1", AttachmentState::Standing, &[]),
    ]);
    let line = &SessionSummaries::of(&SessionList { sessions: vec![record] }).sessions[0];
    assert_eq!(line.slot.as_deref(), Some("3"));
    assert_eq!(line.branch.as_deref(), Some("topic/sees-sessions"));
    assert_eq!(line.pull_requests.len(), 1);
    assert_eq!(line.pull_requests[0].number, 2230);
    assert_eq!(line.pull_requests[0].title, "Say main is red");
    assert_eq!(line.pull_requests[0].state.as_deref(), Some("open"));
    assert_eq!(line.turn, None, "a terminal Session reports no turn start");
    let wire = encode(line).expect("a summary encodes");
    assert!(!wire.contains("xxxx"), "a pull request's body reached the line: {wire}");
}

#[test]
fn a_hosted_sessions_turn_is_working_or_idle() {
    let hosted = |turn| HostedFacts {
        harness: None,
        project: None,
        values: None,
        turn,
        asked: None,
        model: None,
        resolved_model: None,
        effort: None,
        mode: SessionMode::Auto,
        running: true,
        commands: Vec::new(),
        paused: None,
        moving_to_mac: None,
        start: None,
        start_failed: None,
        talk: None,
    };
    let mut record = session(Vec::new());
    record.origin = SessionOrigin::Bridge;
    record.hosted = Some(hosted(SessionTurn::Working { woken_by: None }));
    assert_eq!(SessionSummaries::of(&SessionList { sessions: vec![record.clone()] }).sessions[0].turn, Some(TurnState::Working));
    record.hosted = Some(hosted(SessionTurn::Idle));
    assert_eq!(SessionSummaries::of(&SessionList { sessions: vec![record] }).sessions[0].turn, Some(TurnState::Idle));
}

#[test]
fn a_title_the_length_of_a_prompt_is_cut_and_a_short_one_is_not() {
    let mut record = session(Vec::new());
    record.title = Some("é".repeat(500));
    let cut = SessionSummaries::of(&SessionList { sessions: vec![record] });
    let title = cut.sessions[0].title.as_deref().expect("a title");
    assert_eq!(title.chars().count(), 161);
    assert!(title.ends_with('…'));
    let short = SessionSummaries::of(&SessionList { sessions: vec![session(Vec::new())] });
    assert_eq!(short.sessions[0].title.as_deref(), Some("Main is red"));
}

#[test]
fn a_summary_round_trips_and_leaves_an_empty_field_out() {
    let list = SessionSummaries::of(&SessionList {
        sessions: vec![session(vec![held("slot", "3", AttachmentState::Standing, &[])])],
    });
    let wire = encode(&list).expect("a list encodes");
    assert!(!wire.contains("pull_requests") && !wire.contains("\"jobs\"") && !wire.contains("null"), "{wire}");
    let back: SessionSummaries = decode("a summary list", wire.as_bytes()).expect("a list decodes");
    assert_eq!(back, list);
}

/// The route's default is the wide row: Bridge and Pocket send no `view`.
#[test]
fn a_view_that_is_not_named_is_the_whole_record() {
    assert_eq!(SessionView::default(), SessionView::Full);
    let named: SessionView = decode("a view", br#""summary""#).expect("a view decodes");
    assert_eq!(named, SessionView::Summary);
}

#[test]
fn a_line_says_which_mod_reported_and_what_the_agent_came_up_without() {
    let mut record = session(Vec::new());
    let bare = SessionSummaries::of(&SessionList { sessions: vec![record.clone()] });
    assert_eq!(bare.sessions[0].mod_version, None, "no mod reported is not a version");
    assert!(bare.sessions[0].tools_missing.is_empty());

    record.mod_version = Some("1.4.0".to_string());
    record.tools_missing = Some(ToolsMissing {
        harness: "a-harness".to_string(),
        update: "update it".to_string(),
        harness_version: "1".to_string(),
        missing: vec![ToolMissing::Mod, ToolMissing::Door],
    });
    let line = &SessionSummaries::of(&SessionList { sessions: vec![record] }).sessions[0];
    assert_eq!(line.mod_version.as_deref(), Some("1.4.0"));
    assert_eq!(line.tools_missing, vec![ToolMissing::Mod, ToolMissing::Door]);
}

#[test]
fn a_line_carries_what_is_running_past_the_turn_and_leaves_it_out_when_nothing_is() {
    let mut record = session(Vec::new());
    let bare = SessionSummaries::of(&SessionList { sessions: vec![record.clone()] });
    assert!(bare.sessions[0].running.is_empty());
    assert!(!encode(&bare).expect("a list encodes").contains("running"));

    record.running = vec![crate::RunningWork {
        kind: crate::RunningKind::BackgroundTask,
        id: "b1".to_string(),
        pid: Some(4242),
        what: "dev server".to_string(),
        since: crate::Instant::carried("2026-11-05T10:00:00.000Z"),
    }];
    let list = SessionSummaries::of(&SessionList { sessions: vec![record] });
    let wire = encode(&list).expect("a list encodes");
    assert!(wire.contains(r#""running":[{"kind":"background_task","id":"b1","pid":4242,"what":"dev server","since":"2026-11-05T10:00:00.000Z"}]"#), "{wire}");
    let back: SessionSummaries = decode("a summary list", wire.as_bytes()).expect("a list decodes");
    assert_eq!(back, list);
}

#[test]
fn a_line_held_from_another_mac_carries_its_mac_and_this_macs_own_carries_none() {
    let mut record = session(Vec::new());
    let own = SessionSummaries::of(&SessionList { sessions: vec![record.clone()] });
    assert_eq!(own.sessions[0].mac, None);
    assert!(!encode(&own).expect("a list encodes").contains("\"mac\""));

    record.mac = Some("mac-work".to_string());
    let theirs = SessionSummaries::of(&SessionList { sessions: vec![record] });
    assert_eq!(theirs.sessions[0].mac.as_deref(), Some("mac-work"));
    let wire = encode(&theirs).expect("a list encodes");
    assert!(wire.contains(r#""mac":"mac-work""#), "{wire}");
    let back: SessionSummaries = decode("a summary list", wire.as_bytes()).expect("a list decodes");
    assert_eq!(back, theirs);
}
