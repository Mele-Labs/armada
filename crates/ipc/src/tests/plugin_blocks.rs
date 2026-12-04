//! A plugin block: read by its rules, and served with what its plugin answered in its place, its snapshot as a card
//! where the plugin did not answer, or a line naming the plugin where there is no snapshot.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::blocks::{read_answer, read_document, Block, BlockBody, BlockDocument, Surface};

fn ticket_document() -> BlockDocument {
    read_document(json!({
        "title": "Triage",
        "kind": "findings",
        "blocks": [
            { "id": "lead", "type": "prose", "text": "One ticket." },
            { "id": "ticket", "type": "plugin", "plugin": "tickets", "kind": "ticket", "ref": { "id": "T-42" },
              "snapshot": { "title": "Fix the login", "state": "open" } },
            { "id": "row", "type": "grid", "blocks": [
                { "id": "bare", "type": "plugin", "plugin": "tickets", "kind": "ticket", "ref": { "id": "T-7" }, "span": 6 }
            ] }
        ]
    }))
    .expect("a document with plugin blocks reads")
}

fn answer(value: Value) -> Result<Vec<Block>, String> {
    read_answer(value.to_string().as_bytes())
}

#[test]
fn a_plugin_block_is_read_and_its_asks_name_the_plugin_kind_and_arguments() {
    let document = ticket_document();
    let asks = document.plugin_asks();
    assert_eq!(asks.len(), 2);
    assert_eq!((asks[0].id.as_str(), asks[0].plugin.as_str(), asks[0].kind.as_str()), ("ticket", "tickets", "ticket"));
    assert_eq!(serde_json::from_str::<Value>(&asks[0].arguments).expect("JSON"), json!({ "id": "T-42" }));
    assert_eq!(asks[1].id, "bare");
}

#[test]
fn a_plugin_block_that_breaks_a_rule_is_refused_naming_its_place() {
    let refused = read_document(json!({
        "title": "T", "kind": "k",
        "blocks": [{ "type": "plugin", "plugin": "Not A Slug", "kind": "ticket", "ref": "T-1", "extra": 1 }]
    }))
    .expect_err("refused")
    .0;
    assert!(refused.iter().any(|one| one.contains("`blocks[0].plugin`")), "{refused:?}");
    assert!(refused.iter().any(|one| one.contains("`blocks[0].ref` is `T-1`")), "{refused:?}");
    assert!(refused.iter().any(|one| one.contains("extra")), "{refused:?}");
}

#[test]
fn what_the_plugin_answered_stands_in_its_place_and_keeps_its_id_and_span() {
    let document = ticket_document();
    let one = answer(json!({ "blocks": [{ "id": "theirs", "type": "callout", "title": "T-42", "text": "Fix the login" }] })).expect("one block");
    let two = answer(json!({ "blocks": [{ "type": "heading", "text": "T-7" }, { "type": "prose", "text": "Closed" }] })).expect("two blocks");
    let answered = BTreeMap::from([(String::from("ticket"), Ok(one)), (String::from("bare"), Ok(two))]);
    let resolved = document.resolved(&answered);

    assert!(resolved.plugin_asks().is_empty(), "no plugin block is left");
    let ticket = &resolved.blocks[1];
    assert_eq!(ticket.id.as_deref(), Some("ticket"));
    assert!(matches!(&ticket.body, BlockBody::Callout { title: Some(title), .. } if title == "T-42"), "{ticket:?}");
    let BlockBody::Grid { blocks, .. } = &resolved.blocks[2].body else { panic!("the grid stays") };
    assert_eq!((blocks[0].id.as_deref(), blocks[0].span), (Some("bare"), Some(6)));
    let BlockBody::Stack { blocks: held, .. } = &blocks[0].body else { panic!("two blocks sit in a stack: {:?}", blocks[0]) };
    assert_eq!(held.len(), 2);
    assert!(held.iter().all(|one| one.id.as_deref().is_some_and(|id| id != "theirs")), "the document gives each its own id: {held:?}");
}

#[test]
fn a_plugin_that_did_not_answer_is_its_snapshot_as_a_card_else_a_line_naming_it() {
    let document = ticket_document();
    let answered = BTreeMap::from([
        (String::from("ticket"), Err(String::from("the server did not answer within 5s"))),
        (String::from("bare"), Err(String::from("no plugin is called `tickets`"))),
    ]);
    let resolved = document.resolved(&answered);
    let ticket = &resolved.blocks[1];
    assert_eq!(ticket.surface, Some(Surface::Card));
    assert!(matches!(&ticket.body, BlockBody::Prose { text, .. } if text == "**Fix the login** · open"), "{ticket:?}");
    let BlockBody::Grid { blocks, .. } = &resolved.blocks[2].body else { panic!("the grid stays") };
    assert!(
        matches!(&blocks[0].body, BlockBody::Prose { text, .. } if text.contains("`tickets` plugin did not answer") && text.contains("no plugin is called tickets")),
        "{:?}",
        blocks[0]
    );
}

#[test]
fn an_answer_that_is_not_blocks_or_holds_a_plugin_block_is_refused() {
    assert!(answer(json!([1, 2])).expect_err("not an object").contains("`blocks`"));
    assert!(answer(json!({ "blocks": [] })).expect_err("empty").contains("no blocks"));
    assert!(answer(json!({ "blocks": [{ "type": "nope" }] })).expect_err("unknown type").contains("breaks a rule"));
    let nested = json!({ "blocks": [{ "type": "plugin", "plugin": "tickets", "kind": "ticket", "ref": {} }] });
    assert!(answer(nested).expect_err("a plugin block").contains("plugin block"));
    assert!(read_answer(b"not json").expect_err("not JSON").contains("not JSON"));
}

#[test]
fn answers_that_together_break_the_document_fall_back_to_snapshots() {
    let document = ticket_document();
    let rows: Vec<Value> = (0..49).map(|at| json!({ "type": "prose", "text": format!("{at}") })).collect();
    let big = answer(json!({ "blocks": [{ "type": "stack", "blocks": rows }] })).expect("fifty blocks");
    let mut answered = BTreeMap::new();
    for id in ["ticket", "bare"] {
        answered.insert(String::from(id), Ok(big.clone()));
    }
    // Two answers of 50 fit; the document's own limit is 400, so this is read whole.
    assert!(document.resolved(&answered).plugin_asks().is_empty());
    // An answer nested past the document's depth cannot stand in a grid's stack.
    let deep = answer(json!({ "blocks": [{ "type": "stack", "blocks": [{ "type": "stack", "blocks": [{ "type": "stack", "blocks": [{ "type": "prose", "text": "deep" }] }] }] }] })).expect("deep, alone");
    let answered = BTreeMap::from([(String::from("bare"), Ok(deep))]);
    let resolved = document.resolved(&answered);
    assert!(matches!(&resolved.blocks[1].body, BlockBody::Prose { text, .. } if text.starts_with("**Fix the login**")), "{:?}", resolved.blocks[1]);
    let BlockBody::Grid { blocks, .. } = &resolved.blocks[2].body else { panic!("the grid stays") };
    assert!(matches!(&blocks[0].body, BlockBody::Prose { text, .. } if text.contains("did not fit the document")), "{:?}", blocks[0]);
}
