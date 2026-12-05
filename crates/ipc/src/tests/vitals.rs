//! The Vitals wire: a figure the machine would not give is left out rather than sent as `null`, and a change is a key
//! and a value or an undo. `docs/practices/protocol.md`, *The Vitals page*.

use crate::{decode, encode, ChangeLimit, VitalsChanged, VitalsDoing, VitalsGate, VitalsReading, VitalsShare, VitalsSpan, VitalsWho};

#[test]
fn a_reading_with_nothing_read_leaves_its_figures_out_and_reads_back_whole() {
    let reading = VitalsReading { at_ms: 1, check_slots: 9, ..VitalsReading::default() };
    let changed = VitalsChanged { reading: Some(reading), gate: VitalsGate { short: None, while_short: 1 }, changes: Vec::new() };
    let json = encode(&changed).expect("encodes");
    assert!(!json.contains("null"), "{json}");
    assert_eq!(decode::<VitalsChanged>("VitalsChanged", json.as_bytes()).expect("decodes"), changed);
    let after_a_change = encode(&VitalsChanged { reading: None, ..changed }).expect("encodes");
    assert!(!after_a_change.contains("reading"), "{after_a_change}");
}

#[test]
fn a_change_is_a_key_and_a_value_or_an_undo_and_a_span_is_one_of_four_words() {
    let undo: ChangeLimit = decode("ChangeLimit", br#"{"undo":3}"#).expect("decodes");
    assert_eq!(undo, ChangeLimit { undo: Some(3), ..ChangeLimit::default() });
    let set: ChangeLimit = decode("ChangeLimit", br#"{"key":"limits.loadLimit","value":24}"#).expect("decodes");
    assert_eq!(set.key.as_deref(), Some("limits.loadLimit"));
    assert_eq!(encode(&VitalsSpan::Day).expect("encodes"), r#""24h""#);
    assert_eq!(VitalsSpan::named("15m"), Some(VitalsSpan::Quarter));
    assert_eq!(VitalsSpan::named("2d"), None);
}

#[test]
fn a_share_names_its_job_flat_beside_its_figures_and_fleet_and_other_apps_carry_no_id() {
    let job = VitalsShare { who: VitalsWho::Job { session_id: "s-1".into(), title: "Train board".into() }, cores: 6.8, memory_gb: 6.1, doing: Some(VitalsDoing::CargoCheck) };
    let other = VitalsShare { who: VitalsWho::OtherApps, cores: 1.6, memory_gb: 7.4, doing: None };
    let json = encode(&job).expect("encodes");
    assert_eq!(json, r#"{"who":"job","session_id":"s-1","title":"Train board","cores":6.8,"memory_gb":6.1,"doing":"cargo_check"}"#);
    assert_eq!(encode(&other).expect("encodes"), r#"{"who":"other_apps","cores":1.6,"memory_gb":7.4}"#);
    let reading = VitalsReading { at_ms: 1, by_job: vec![job, other], ..VitalsReading::default() };
    let back: VitalsReading = decode("VitalsReading", encode(&reading).expect("encodes").as_bytes()).expect("decodes");
    assert_eq!(back, reading);
    let unread = encode(&VitalsReading { at_ms: 1, ..VitalsReading::default() }).expect("encodes");
    assert!(!unread.contains("by_job"), "{unread}");
}

#[test]
fn the_time_a_count_took_and_its_skip_are_left_out_until_there_is_one_to_say() {
    let unread = encode(&VitalsReading { at_ms: 1, ..VitalsReading::default() }).expect("encodes");
    assert!(!unread.contains("by_job_ms") && !unread.contains("by_job_skipped"), "{unread}");
    let skipped = VitalsReading { at_ms: 1, by_job_ms: Some(74), by_job_skipped: true, ..VitalsReading::default() };
    let json = encode(&skipped).expect("encodes");
    assert!(json.contains(r#""by_job_ms":74"#) && json.contains(r#""by_job_skipped":true"#), "{json}");
    assert_eq!(decode::<VitalsReading>("VitalsReading", json.as_bytes()).expect("decodes"), skipped);
}
