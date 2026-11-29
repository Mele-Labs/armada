//! The Vitals wire: a figure the machine would not give is left out rather than sent as `null`, and a change is a key
//! and a value or an undo. `docs/practices/protocol.md`, *The Vitals page*.

use crate::{decode, encode, ChangeLimit, VitalsChanged, VitalsGate, VitalsReading, VitalsSpan};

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
