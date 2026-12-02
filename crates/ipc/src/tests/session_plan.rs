//! `record_plan`: a plan Fleet keeps is one an agent can act on, and one it refuses is refused with every
//! reason in a message that says what to call again. `docs/concepts/session.md`, *The plan*.

use crate::session_plan::MOST_GROUPS;
use crate::{IssueReference, PlanGate, PlanGroupInput, PlanMark, PlanQuestionInput, PlanTaskInput, RecordPlan};

fn group(id: Option<&str>, agent: &str, paths: &[&str], tasks: &[&str]) -> PlanGroupInput {
    PlanGroupInput {
        sketches: Vec::new(),
        id: id.map(String::from),
        title: "Store".to_string(),
        agent: agent.to_string(),
        paths: paths.iter().map(|one| one.to_string()).collect(),
        issue: None,
        gives: None,
        look: None,
        preview: false,
        lands_in: None,
        own_job: false,
        gate: Default::default(),
        tasks: tasks.iter().map(|one| PlanTaskInput { id: None, title: one.to_string() }).collect(),
        questions: Vec::new(),
        decisions: Vec::new(),
    }
}

fn plan(groups: Vec<PlanGroupInput>) -> RecordPlan {
    RecordPlan {
        headline: None,
        you_see: None,
        sketches: Vec::new(),
        summary: "You get a plan page.".to_string(),
        groups,
        sketch: None,
        walk: None,
        ask_again: false,
        session_id: None,
    }
}

#[test]
fn a_plan_is_trimmed_and_its_paths_are_made_plain() {
    let mut one = group(None, " rust-engineer ", &["./crates/store/", "crates/store", "docs"], &["  Add the tables  "]);
    one.title = "  Store  ".to_string();
    let checked = plan(vec![one]).checked().expect("a plan");
    let got = &checked.groups[0];
    assert_eq!((got.title.as_str(), got.agent.as_str()), ("Store", "rust-engineer"));
    assert_eq!(got.paths, ["crates/store", "docs"], "a repeat is one");
    assert_eq!(got.tasks[0].title, "Add the tables");
    assert!(checked.sketch.is_none());
}

#[test]
fn every_reason_is_in_one_refusal_that_names_the_tool_to_call_again() {
    let bad = plan(vec![
        group(Some("a b"), "rust engineer", &["/etc", "../x", "a\\b"], &[]),
        group(Some("g1"), "", &[], &["One"]),
        group(Some("g1"), "x", &[], &["Two"]),
    ]);
    let why = bad.checked().expect_err("refused");
    for part in ["groups[0] has the id `a b`", "`agent` is `rust engineer`", "path `/etc`", "path `../x`", "has no tasks", "groups[1] `agent` is ``", "repeats the id `g1`"] {
        assert!(why.contains(part), "{part}: {why}");
    }
    assert!(why.starts_with("the plan was not recorded: ") && why.ends_with("call record_plan again"), "{why}");
}

#[test]
fn an_empty_plan_and_one_past_the_limits_are_refused() {
    assert!(plan(Vec::new()).checked().unwrap_err().contains("`groups` is empty"));
    let many = (0..=MOST_GROUPS).map(|_| group(None, "x", &[], &["One"])).collect();
    assert!(plan(many).checked().unwrap_err().contains(&format!("at most {MOST_GROUPS}")));
}

#[test]
fn a_mark_is_tagged_by_its_kind_in_snake_case_and_leaves_out_what_it_has_not() {
    let rename = PlanMark::Rename { group: "g1".into(), task: None, from: "A".into(), to: "B".into() };
    let wire = crate::encode(&rename).unwrap();
    assert_eq!(wire, r#"{"kind":"rename","group":"g1","from":"A","to":"B"}"#);
    let back: PlanMark = crate::decode("a mark", br#"{"kind":"move_task","task":"t1","from":"g1","to":"g2"}"#).unwrap();
    assert_eq!(back, PlanMark::MoveTask { task: "t1".into(), from: "g1".into(), to: "g2".into() });
}

#[test]
fn a_group_names_its_issue_by_number_or_by_key_and_leaves_it_out_when_it_names_none() {
    let named: PlanGroupInput = crate::decode(
        "a group",
        br#"{"title":"Store","agent":"rust-engineer","issue":2214,"tasks":[{"title":"Add the tables"}]}"#,
    )
    .unwrap();
    assert_eq!(named.issue.as_deref(), Some("2214"), "a number, as callers before keys send it");
    assert!(crate::encode(&named).unwrap().contains(r#""issue":"2214""#));

    let keyed: PlanGroupInput = crate::decode(
        "a group",
        br##"{"title":"Store","agent":"rust-engineer","issue":"ABC-12","tasks":[{"title":"Add the tables"}]}"##,
    )
    .unwrap();
    let mut hashed = keyed.clone();
    hashed.issue = Some(" #7 ".into());
    let checked = plan(vec![named, keyed, hashed]).checked().unwrap();
    let issues: Vec<Option<&str>> = checked.groups.iter().map(|one| one.issue.as_deref()).collect();
    assert_eq!(issues, [Some("2214"), Some("ABC-12"), Some("7")], "checking keeps each, as the ledger holds it");

    let bare = group(None, "rust-engineer", &[], &["Add the tables"]);
    assert!(!crate::encode(&bare).unwrap().contains("issue"));
}

#[test]
fn a_group_naming_neither_a_number_nor_a_key_is_refused_by_its_place() {
    let mut bad = group(None, "x", &[], &["One"]);
    bad.issue = Some("abc-1".into());
    let why = plan(vec![group(None, "x", &[], &["One"]), bad]).checked().expect_err("refused");
    assert!(why.contains("groups[1] `issue` is `abc-1`"), "{why}");
}

#[test]
fn an_issue_is_digits_or_a_trackers_key_and_nothing_else() {
    for (written, held) in [
        ("7", "7"),
        ("#7", "7"),
        (" 0031 ", "31"),
        ("ABC-12", "ABC-12"),
        ("A_1B-3", "A_1B-3"),
        ("armada-3fz", "armada-3fz"),
        ("armada-3fz.1", "armada-3fz.1"),
        ("armada-1792806783819-955-760bc69c", "armada-1792806783819-955-760bc69c"),
    ] {
        assert_eq!(IssueReference::read(written).map(|one| one.as_str().to_string()), Some(held.to_string()), "{written}");
    }
    for written in [
        "", "#", "hello", "abc-1", "ABC-", "-12", "1ABC-2", "ABC-12-3", "ABC 12", "#ABC-12", "+7", "armada-", "armada-3fz.",
        "armada-3FZ", "1armada-3fz", "armada--3fz",
    ] {
        assert_eq!(IssueReference::read(written), None, "{written:?}");
    }
    assert_eq!(IssueReference::number(7).to_string(), "#7");
    assert_eq!(IssueReference::read("ABC-12").unwrap().to_string(), "ABC-12");
}

#[test]
fn a_plan_with_neither_headline_nor_summary_is_refused_naming_the_field_and_a_summary_is_kept_trimmed() {
    let one = || group(None, "rust-engineer", &[], &["Add the tables"]);
    for blank in ["", "  \n "] {
        let why = RecordPlan { summary: blank.to_string(), ..plan(vec![one()]) }.checked().expect_err("refused");
        assert!(why.contains("`headline` is blank. Write one sentence saying what the person gets"), "{why}");
    }
    let long = RecordPlan { summary: "x".repeat(601), ..plan(vec![one()]) }.checked().expect_err("refused");
    assert!(long.contains("`summary` is longer than 600 characters"), "{long}");

    let kept = RecordPlan { summary: "  You get a page.\nIt shows what is next.  ".to_string(), ..plan(vec![one()]) }
        .checked()
        .expect("a plan");
    assert_eq!(kept.summary, "You get a page.\nIt shows what is next.");
}

#[test]
fn a_group_gives_one_short_line_or_nothing() {
    let with = |gives: Option<&str>| {
        let mut one = group(None, "rust-engineer", &[], &["Add the tables"]);
        one.gives = gives.map(String::from);
        plan(vec![one]).checked()
    };
    assert_eq!(with(Some("  A page that shows what is next.  ")).unwrap().groups[0].gives.as_deref(), Some("A page that shows what is next."));
    assert_eq!(with(Some("   ")).unwrap().groups[0].gives, None, "a blank line is none");
    assert_eq!(with(None).unwrap().groups[0].gives, None);
    let why = with(Some(&"x".repeat(161))).expect_err("refused");
    assert!(why.contains("groups[0] `gives` is longer than 160 characters"), "{why}");
}

#[test]
fn a_group_lands_in_a_short_label_or_none() {
    let with = |lands_in: Option<&str>| {
        let mut one = group(None, "rust-engineer", &[], &["Add the tables"]);
        one.lands_in = lands_in.map(String::from);
        plan(vec![one]).checked()
    };
    assert_eq!(with(Some("  PR 2  ")).unwrap().groups[0].lands_in.as_deref(), Some("PR 2"));
    assert_eq!(with(Some("   ")).unwrap().groups[0].lands_in, None, "a blank label is none");
    assert_eq!(with(None).unwrap().groups[0].lands_in, None);
    let why = with(Some(&"x".repeat(25))).expect_err("refused");
    assert!(why.contains("groups[0] `lands_in` is longer than 24 characters"), "{why}");
}

#[test]
fn a_group_goes_to_a_job_of_its_own_when_it_says_so_and_the_wire_leaves_it_out_otherwise() {
    let own: PlanGroupInput = crate::decode(
        "a group",
        br#"{"title":"Store","agent":"rust-engineer","own_job":true,"tasks":[{"title":"Add the tables"}]}"#,
    )
    .unwrap();
    let absent: PlanGroupInput =
        crate::decode("a group", br#"{"title":"Fleet","agent":"rust-engineer","tasks":[{"title":"Serve it"}]}"#).unwrap();
    assert!(own.own_job);
    assert!(!absent.own_job, "absent reads false");
    assert!(crate::encode(&own).unwrap().contains(r#""own_job":true"#));
    assert!(!crate::encode(&absent).unwrap().contains("own_job"), "false is not sent");

    let checked = plan(vec![own, absent]).checked().unwrap();
    assert_eq!(checked.groups.iter().map(|one| one.own_job).collect::<Vec<_>>(), [true, false], "checking keeps it");
}

#[test]
fn a_plan_group_on_the_wire_carries_own_job_only_when_it_is_true() {
    let bare = br#"{"id":"g1","agent":"rust-engineer","title":"Store","paths":[],"tasks":[]}"#;
    let mut group: crate::SessionPlanGroup = crate::decode("a plan group", bare).unwrap();
    assert!(!group.own_job, "a group from before the mark reads false");
    assert!(!crate::encode(&group).unwrap().contains("own_job"));
    group.own_job = true;
    let wire = crate::encode(&group).unwrap();
    assert!(wire.contains(r#""own_job":true"#), "{wire}");
    let back: crate::SessionPlanGroup = crate::decode("a plan group", wire.as_bytes()).unwrap();
    assert!(back.own_job);
}

#[test]
fn a_group_names_the_gate_that_ends_it_and_a_word_no_gate_has_is_refused_rather_than_dropped() {
    let read = |gate: &str| {
        crate::decode::<RecordPlan>(
            "a plan to record",
            format!(r#"{{"summary":"You get it.","groups":[{{"title":"Fix","agent":"rust-engineer","gate":"{gate}","tasks":[{{"title":"Fix it"}}]}}]}}"#)
                .as_bytes(),
        )
    };
    for gate in PlanGate::ALL {
        let plan = read(gate.word()).unwrap_or_else(|why| panic!("{} reads: {why}", gate.word()));
        assert_eq!(plan.checked().unwrap().groups[0].gate, gate, "checking keeps it");
    }
    let why = read("checks").expect_err("a word no gate has").to_string();
    assert!(why.contains("checks_green") && why.contains("document_approved") && why.contains("you_approved"), "the refusal names the gates there are: {why}");

    let absent: PlanGroupInput =
        crate::decode("a group", br#"{"title":"Fleet","agent":"rust-engineer","tasks":[{"title":"Serve it"}]}"#).unwrap();
    assert_eq!(absent.gate, PlanGate::None, "absent is none");
    assert!(!crate::encode(&absent).unwrap().contains("gate"), "none is not sent");
}

#[test]
fn a_plan_group_on_the_wire_carries_its_gate_and_one_from_before_gates_reads_none() {
    let bare = br#"{"id":"g1","agent":"rust-engineer","title":"Store","paths":[],"tasks":[]}"#;
    let mut group: crate::SessionPlanGroup = crate::decode("a plan group", bare).unwrap();
    assert_eq!(group.gate, PlanGate::None);
    group.gate = PlanGate::ChecksGreen;
    let wire = crate::encode(&group).unwrap();
    assert!(wire.contains(r#""gate":"checks_green""#), "{wire}");
    let back: crate::SessionPlanGroup = crate::decode("a plan group", wire.as_bytes()).unwrap();
    assert_eq!(back.gate, PlanGate::ChecksGreen);
    for gate in PlanGate::ALL {
        assert_eq!(PlanGate::from_word(gate.word()), gate, "the store's word reads back");
    }
}

#[test]
fn a_headline_alone_is_a_plan_and_one_over_ninety_characters_is_refused_naming_the_limit() {
    let one = || group(None, "rust-engineer", &[], &["Add the tables"]);
    let alone = RecordPlan { headline: Some("  You get a plan page.  ".into()), summary: String::new(), ..plan(vec![one()]) };
    let kept = alone.checked().expect("a headline stands for the summary");
    assert_eq!(kept.headline.as_deref(), Some("You get a plan page."));
    assert_eq!(kept.summary, "");

    let blank = RecordPlan { headline: Some("  ".into()), summary: String::new(), ..plan(vec![one()]) };
    let why = blank.checked().expect_err("neither is written");
    assert!(why.contains("`headline` is blank. Write one sentence saying what the person gets"), "{why}");

    let long = RecordPlan { headline: Some("x".repeat(91)), ..plan(vec![one()]) }.checked().expect_err("refused");
    assert!(long.contains("`headline` is longer than 90 characters"), "{long}");
    assert!(RecordPlan { headline: Some("x".repeat(90)), ..plan(vec![one()]) }.checked().is_ok());

    let two = RecordPlan { headline: Some("One.\nTwo.".into()), ..plan(vec![one()]) }.checked().expect_err("refused");
    assert!(two.contains("`headline` is on more than one line"), "{two}");
}

#[test]
fn you_see_is_one_line_of_at_most_a_hundred_and_twenty_characters_and_blank_reads_as_none() {
    let one = || group(None, "rust-engineer", &[], &["Add the tables"]);
    let with = |you_see: &str| RecordPlan { you_see: Some(you_see.to_string()), ..plan(vec![one()]) }.checked();
    assert_eq!(with("  A plan card with a track.  ").unwrap().you_see.as_deref(), Some("A plan card with a track."));
    assert_eq!(with("   ").unwrap().you_see, None);
    let two = with("A card.\nWith a track.").expect_err("refused");
    assert!(two.contains("`you_see` is on more than one line"), "{two}");
    let long = with(&"x".repeat(121)).expect_err("refused");
    assert!(long.contains("`you_see` is longer than 120 characters"), "{long}");
}

#[test]
fn a_group_looks_at_one_short_line_and_marks_preview_only_on_a_you_approved_gate() {
    let with = |look: Option<&str>, preview: bool, gate: PlanGate| {
        let mut one = group(None, "rust-engineer", &[], &["Add the tables"]);
        one.look = look.map(String::from);
        one.preview = preview;
        one.gate = gate;
        plan(vec![one]).checked()
    };
    let kept = with(Some("  The track under the headline.  "), true, PlanGate::YouApproved).unwrap();
    assert_eq!(kept.groups[0].look.as_deref(), Some("The track under the headline."));
    assert!(kept.groups[0].preview);
    assert_eq!(with(Some("  "), false, PlanGate::None).unwrap().groups[0].look, None, "a blank line is none");
    let long = with(Some(&"x".repeat(161)), false, PlanGate::None).expect_err("refused");
    assert!(long.contains("groups[0] `look` is longer than 160 characters"), "{long}");
    let two = with(Some("One.\nTwo."), false, PlanGate::None).expect_err("refused");
    assert!(two.contains("groups[0] `look` is on more than one line"), "{two}");
    let merged = with(None, true, PlanGate::Merged).expect_err("refused");
    assert!(merged.contains("groups[0] `preview` marks a group gated on you_approved; this one is gated on merged"), "{merged}");
    let none = with(None, true, PlanGate::None).expect_err("refused");
    assert!(none.contains("this one is gated on none"), "{none}");
}

#[test]
fn a_plan_on_the_wire_carries_the_headline_look_preview_and_rounds_only_when_they_are_set() {
    let bare = br#"{"id":"g1","agent":"rust-engineer","title":"Store","paths":[],"tasks":[]}"#;
    let mut group: crate::SessionPlanGroup = crate::decode("a plan group", bare).unwrap();
    assert!((group.look.is_none(), group.preview, group.rounds) == (true, false, 0), "a group from before reads none");
    let wire = crate::encode(&group).unwrap();
    assert!(!wire.contains("look") && !wire.contains("preview") && !wire.contains("rounds"), "{wire}");
    group.look = Some("The track".into());
    group.preview = true;
    group.rounds = 2;
    let wire = crate::encode(&group).unwrap();
    for part in [r#""look":"The track""#, r#""preview":true"#, r#""rounds":2"#] {
        assert!(wire.contains(part), "{part}: {wire}");
    }
    let back: crate::SessionPlanGroup = crate::decode("a plan group", wire.as_bytes()).unwrap();
    assert_eq!((back.look.as_deref(), back.preview, back.rounds), (Some("The track"), true, 2));
}

#[test]
fn a_question_with_a_blank_proved_when_is_refused_and_a_good_one_is_kept_trimmed() {
    let ask = |id: Option<&str>, text: &str, proved_when: &str| PlanQuestionInput {
        id: id.map(String::from),
        text: text.to_string(),
        proved_when: proved_when.to_string(),
    };
    let mut one = group(None, "rust-engineer", &[], &["Keep answers"]);
    one.questions = vec![ask(Some("q1"), "  Does an answer survive a rewording?  ", " The id is kept ")];
    one.decisions = vec!["  Ids are Fleet's  ".to_string()];
    let checked = plan(vec![one.clone()]).checked().expect("a plan");
    assert_eq!(checked.groups[0].questions, [ask(Some("q1"), "Does an answer survive a rewording?", "The id is kept")]);
    assert_eq!(checked.groups[0].decisions, ["Ids are Fleet's"]);

    one.questions = vec![ask(None, "Does it?", "   ")];
    one.decisions = vec![String::new()];
    let why = plan(vec![one]).checked().expect_err("refused");
    for part in ["`groups[0].questions[0].proved_when` is blank", "`groups[0].decisions[0]` is blank"] {
        assert!(why.contains(part), "{part}: {why}");
    }
}
