//! An item's form and the table part, written before the code: **a To review item and an Operator's card carry one part
//! of an artifact as their body, the Job's own `ArtifactPart`, and a table is a part that informs, one cell per column.**
//! `crates/ipc/operations/list_to_review.toml`, `add_part.toml`.

use crate::{decode, encode, AddPart, ArtifactPart, Instant, ItemForm, NewPart, OperatorCard, OperatorCardKind, PartContent, PartKind, PartState};

fn table(columns: &[&str], rows: &[&[&str]]) -> NewPart {
    NewPart::Table {
        id: Some("costs".into()),
        columns: columns.iter().map(|one| one.to_string()).collect(),
        rows: rows.iter().map(|row| row.iter().map(|cell| cell.to_string()).collect()).collect(),
    }
}

fn add(part: NewPart, asks: Option<bool>) -> AddPart {
    AddPart { title: "Which store?".into(), part, asks, session_id: None, for_line: None, links: Vec::new(), feature: None, question: None }
}

#[test]
fn an_item_form_and_its_table_part_read_back_whole_with_the_cells_beside_the_kind() {
    let part = ArtifactPart {
        id: "costs".into(),
        content: PartContent::Table { columns: vec!["Store".into(), "Cost".into()], rows: vec![vec!["Sqlite".into(), "None".into()], vec!["Postgres".into(), "A server".into()]] },
        asks: false,
        state: PartState::Open,
        revision: 1,
        drawn: "d-1".into(),
        added: Instant::carried("2026-11-28T09:00:00Z"),
        answer: None,
        question: None,
    };
    let form = ItemForm { artifact: "sketch:Which store?".into(), part };
    let written = encode(&form).expect("encodes");
    assert!(written.contains(r#""kind":"table""#) && written.contains(r#""columns":["Store","Cost"]"#), "the table sits beside its kind: {written}");
    assert!(written.contains(r#""artifact":"sketch:Which store?""#), "{written}");
    assert_eq!(decode::<ItemForm>("a form", written.as_bytes()).expect("reads back"), form);
    assert_eq!((form.part.content.kind(), PartKind::Table.word()), (PartKind::Table, "table"));

    let card = OperatorCard { kind: OperatorCardKind::Raise, talk_of: None, sessions: Vec::new(), picked: None, steps: Vec::new(), returned: None, form: Some(form.clone()) };
    let written = encode(&card).expect("encodes");
    assert_eq!(decode::<OperatorCard>("a card", written.as_bytes()).expect("reads back").form, Some(form));
    let bare = encode(&OperatorCard { form: None, ..card }).expect("encodes");
    assert!(!bare.contains("form"), "no form is left out, never null: {bare}");
}

#[test]
fn add_part_takes_a_table_that_never_asks_and_refuses_an_empty_or_ragged_one() {
    let kept = add(table(&["Store", " Cost "], &[&["Sqlite", "None"], &["Postgres", "A server"]]), None).checked().expect("a table is a part");
    assert_eq!((kept.id.as_str(), kept.asks, kept.question.as_deref()), ("costs", false, None), "a table informs");
    assert_eq!(kept.content, PartContent::Table { columns: vec!["Store".into(), "Cost".into()], rows: vec![vec!["Sqlite".into(), "None".into()], vec!["Postgres".into(), "A server".into()]] });

    let ragged = add(table(&["Store", "Cost"], &[&["Sqlite", "None"], &["Postgres"]]), None).checked().expect_err("a row short of a cell");
    assert!(ragged.contains("rows[1] has 1 cells and the table has 2 columns"), "{ragged}");
    let empty = add(table(&[], &[]), None).checked().expect_err("nothing in it");
    assert!(empty.contains("needs one or more `columns`") && empty.contains("needs one or more `rows`"), "every reason at once: {empty}");
    let asks = add(table(&["Store"], &[&["Sqlite"]]), Some(true)).checked().expect_err("a table never asks");
    assert!(asks.contains("a table is read"), "{asks}");

    let sent = r#"{"title":"Which store?","part":{"kind":"table","columns":["Store"],"rows":[["Sqlite"]]}}"#;
    let read: AddPart = decode("an add_part", sent.as_bytes()).expect("the tool's shape reads");
    assert_eq!(read.checked().expect("kept").id, "table", "its kind names it where no id is given");
}
