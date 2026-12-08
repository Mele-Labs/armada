//! The review tools on a Job's pull request: a row or a mark written before blocking, disputes and the
//! cap reads as it did, and the marks, the owner's acts and the leftovers card round-trip.

use crate::{
    decode, encode, CheckLeftover, CheckLeftovers, DiffSide, FindingMark, MarkCheckFinding, PrCheckFinding, PrCheckTool,
    PrCheckToolState, PrChecksState, ReadyForChecks, ReleaseCheckCap, ReviewPlace, ReviewTool, ReviewToolKind,
    ReviewToolSource, RuleOnDispute, SendBackCheckFinding, WaiveCheckFinding,
};

fn round_trips<T>(value: &T)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let spelled = encode(value).expect("plain data");
    let back: T = decode("a value", spelled.as_bytes()).expect("reads");
    assert_eq!(&back, value, "{spelled}");
}

fn place() -> ReviewPlace {
    ReviewPlace { path: "src/db/export.rs".into(), side: DiffSide::Right, start: 48, end: 52 }
}

#[test]
fn a_tool_kept_before_blocking_reads_as_advisory() {
    let old = r#"{"id":"risks","name":"Risks","state":"done","findings":[{"id":"risks-1","text":"Wraps","mark":{"kind":"for_owner"},"why":"A design choice."}]}"#;
    let tool: PrCheckTool = decode("a tool", old.as_bytes()).expect("reads");
    assert!(!tool.blocking);
    assert!(!tool.findings[0].blocking);
    assert_eq!(tool.findings[0].mark, FindingMark::ForOwner);
    let spelled = encode(&tool).expect("plain data");
    assert!(!spelled.contains("blocking"), "advisory leaves no key: {spelled}");
}

#[test]
fn a_blocking_tool_and_each_new_mark_round_trip() {
    let finding = |n: u32, mark: FindingMark, why: Option<&str>| PrCheckFinding {
        id: format!("sql-{n}"),
        text: "Concatenated filter".into(),
        place: Some(place()),
        mark,
        why: why.map(str::to_string),
        blocking: true,
    };
    let tool = PrCheckTool {
        id: "sql".into(),
        name: "SQL safety".into(),
        state: PrCheckToolState::Done,
        blocking: true,
        failed: None,
        findings: vec![
            finding(1, FindingMark::Disputed, Some("The dates are typed, never user text.")),
            finding(2, FindingMark::Waived { reason: "Internal tool only.".into() }, None),
            finding(3, FindingMark::SentBack, None),
        ],
    };
    round_trips(&tool);
    let spelled = encode(&tool).expect("plain data");
    for word in [r#""blocking":true"#, r#"{"kind":"disputed"}"#, r#"{"kind":"waived","reason":"Internal tool only."}"#, r#"{"kind":"sent_back"}"#] {
        assert!(spelled.contains(word), "{word} in {spelled}");
    }
}

#[test]
fn held_at_cap_is_spelled_in_snake_case() {
    assert_eq!(encode(&PrChecksState::HeldAtCap).expect("plain data"), r#""held_at_cap""#);
    let read: PrChecksState = decode("a state", br#""finished""#).expect("reads");
    assert_eq!(read, PrChecksState::Finished);
}

#[test]
fn a_mark_sent_before_disputes_reads_as_not_disputed() {
    let old = r#"{"number":12,"finding":"risks-1","for_owner":true,"why":"A design choice."}"#;
    let mark: MarkCheckFinding = decode("a mark", old.as_bytes()).expect("reads");
    assert!(!mark.disputed);
    let dispute = MarkCheckFinding { for_owner: false, disputed: true, ..mark };
    round_trips(&dispute);
}

#[test]
fn a_review_tool_listed_before_models_has_none() {
    let old = r#"{"id":"risks","kind":"tool","name":"Risks","prompt":"Read it.","source":"armada"}"#;
    let tool: ReviewTool = decode("a tool", old.as_bytes()).expect("reads");
    assert_eq!(tool.model, None);
    let named = ReviewTool { model: Some("a-model".into()), kind: ReviewToolKind::Tool, source: ReviewToolSource::Repository, ..tool };
    round_trips(&named);
    assert!(encode(&named).expect("plain data").contains(r#""model":"a-model""#));
}

#[test]
fn the_owners_acts_and_the_jobs_ready_round_trip() {
    let repository = "owner/billing".to_string();
    round_trips(&WaiveCheckFinding { repository: repository.clone(), number: 212, finding: "possible-bugs-1".into(), reason: "Covered upstream.".into() });
    round_trips(&SendBackCheckFinding { repository: repository.clone(), number: 212, finding: "possible-bugs-1".into() });
    round_trips(&RuleOnDispute { repository: repository.clone(), number: 212, finding: "sql-1".into(), agree: false });
    round_trips(&ReleaseCheckCap { repository, number: 212 });
    round_trips(&ReadyForChecks { session_id: None });
    assert_eq!(encode(&ReadyForChecks { session_id: None }).expect("plain data"), "{}");
    let read: ReadyForChecks = decode("ready", b"{}").expect("reads");
    assert_eq!(read, ReadyForChecks { session_id: None });
}

#[test]
fn the_leftovers_card_round_trips_and_an_unheld_merge_leaves_no_key() {
    let card = CheckLeftovers {
        repository: "owner/billing".into(),
        number: 212,
        title: "Add invoice export".into(),
        findings: vec![
            CheckLeftover {
                id: "sql-1".into(),
                tool: "SQL safety".into(),
                blocking: true,
                place: Some(place()),
                title: "Concatenated filter".into(),
                detail: "The export query builds its date filter by string concatenation.".into(),
                mark: FindingMark::Disputed,
                why: Some("The dates come from a typed date, never from user text.".into()),
                lines: Some("let filter = format!(\"date >= '{from}'\");\nquery.push_str(&filter);".into()),
            },
            CheckLeftover {
                id: "possible-bugs-2".into(),
                tool: "Possible bugs".into(),
                blocking: false,
                place: None,
                title: "Empty export".into(),
                detail: "An empty list writes a header with no rows.".into(),
                mark: FindingMark::SentBack,
                why: None,
                lines: None,
            },
        ],
        fixed: 3,
        merge_held: true,
        held_at_cap: true,
        cap_cents: Some(400),
    };
    round_trips(&card);
    let free = CheckLeftovers { merge_held: false, held_at_cap: false, cap_cents: None, findings: Vec::new(), ..card };
    let spelled = encode(&free).expect("plain data");
    assert!(!spelled.contains("merge_held") && !spelled.contains("held_at_cap") && !spelled.contains("cap_cents") && !spelled.contains("null"), "{spelled}");
}

#[test]
fn a_leftovers_card_from_before_lines_and_the_cap_reads() {
    let old = br#"{"repository":"armada","number":212,"title":"Add invoice export","fixed":1,"held_at_cap":true,"findings":[{"id":"sql-1","tool":"SQL safety","title":"Concatenated filter","detail":"","mark":{"kind":"unmarked"},"place":{"path":"src/db/export.rs","side":"right","start":48,"end":52}}]}"#;
    let card: CheckLeftovers = decode("an old card", old).expect("reads");
    assert_eq!(card.cap_cents, None);
    assert_eq!(card.findings[0].lines, None);
    let spelled = encode(&card.findings[0]).expect("plain data");
    assert!(!spelled.contains("lines"), "{spelled}");
}
