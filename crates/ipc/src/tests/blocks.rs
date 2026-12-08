//! `write_document`: a document is read by its rules with each problem at its exact place, every block is given an
//! id, and a patch by block id changes only what it names.

use serde_json::{json, Value};

use crate::blocks::{read_document, BlockBody, BlockDocument, MOST_BLOCKS, MOST_TABLE_ROWS};
use crate::WriteDocument;

fn findings() -> Value {
    json!({
        "title": "What one warm build saves",
        "kind": "findings",
        "blocks": [
            { "id": "lead", "type": "prose", "size": "lead", "text": "Building every branch **together** saves time." },
            { "type": "heading", "text": "Numbers" },
            { "id": "runs", "type": "table", "columns": ["Run", { "label": "Seconds", "kind": "number" }], "rows": [["cold", "90"], ["warm", { "text": "12", "tone": "success" }]] },
            { "id": "row", "type": "grid", "cols": 12, "blocks": [
                { "type": "callout", "tone": "caution", "span": 8, "text": "Not measured end to end." },
                { "id": "side", "type": "stack", "span": 4, "blocks": [{ "type": "pr", "ref": { "pr": 4245 }, "snapshot": { "title": "Train", "state": "merged" } }] }
            ] },
            { "id": "pick", "type": "takes", "question": "Which build runs first?", "takes": [{ "id": "a", "title": "Warm" }, { "id": "b", "title": "Cold" }] }
        ]
    })
}

fn problems(value: Value) -> Vec<String> {
    read_document(value).expect_err("refused").0
}

/// The one problem, which must name `place`.
fn one_at(value: Value, place: &str) -> String {
    let said = problems(value);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains(&format!("`{place}")), "{place}: {}", said[0]);
    said[0].clone()
}

fn with(mut value: Value, pointer: &str, put: Value) -> Value {
    *value.pointer_mut(pointer).expect("a place in the document") = put;
    value
}

#[test]
fn a_document_reads_and_each_block_without_an_id_is_given_the_next_free_one() {
    let mut sent = findings();
    sent["blocks"][2]["id"] = json!("b2");
    let read = read_document(sent).expect("reads");
    assert_eq!(read.ids(), ["lead", "b1", "b2", "row", "b3", "side", "b4", "pick"]);
    assert!(matches!(read.blocks[3].children()[0].body, BlockBody::Callout { .. }));
    assert_eq!(read.blocks[3].children()[0].span, Some(8));
    // What Fleet keeps reads back the same.
    let kept = crate::encode(&read).expect("encodes");
    assert_eq!(crate::blocks::read_kept(kept.as_bytes()).expect("reads back"), read);
}

#[test]
fn an_unknown_type_is_refused_with_the_types() {
    let said = one_at(with(findings(), "/blocks/0/type", json!("para")), "blocks[0].type");
    assert!(said.contains("prose, heading"), "{said}");
}

#[test]
fn a_field_a_block_does_not_take_is_named_never_dropped() {
    let mut sent = findings();
    sent["blocks"][3]["blocks"][0]["txt"] = json!("typo");
    let said = one_at(sent, "blocks[3].blocks[0]");
    assert!(said.contains("`txt`") && said.contains("Fields:"), "{said}");
}

#[test]
fn a_required_field_left_out_is_named() {
    let mut sent = findings();
    sent["blocks"][0].as_object_mut().unwrap().remove("text");
    one_at(sent, "blocks[0].text");
}

#[test]
fn a_word_off_its_list_is_refused_with_the_list() {
    let said = one_at(with(findings(), "/blocks/0/size", json!("huge")), "blocks[0].size");
    assert!(said.contains("lead, body, small"), "{said}");
    let mut glass = findings();
    glass["blocks"][0]["surface"] = json!("glass");
    one_at(glass, "blocks[0].surface");
}

#[test]
fn ids_are_shaped_unique_across_nesting_and_not_reserved() {
    one_at(with(findings(), "/blocks/0/id", json!("Lead")), "blocks[0].id");
    let said = one_at(with(findings(), "/blocks/3/blocks/1/id", json!("lead")), "blocks[3].blocks[1].id");
    assert!(said.contains("`blocks[0]`"), "{said}");
    one_at(with(findings(), "/blocks/0/id", json!("title")), "blocks[0].id");
}

#[test]
fn a_grid_holds_one_to_twelve_columns_and_a_child_spans_within_them() {
    one_at(with(findings(), "/blocks/3/cols", json!(13)), "blocks[3].cols");
    let said = one_at(with(findings(), "/blocks/3/blocks/0/span", json!(13)), "blocks[3].blocks[0].span");
    assert!(said.contains("12 columns"), "{said}");
    let mut narrow = with(findings(), "/blocks/3/cols", json!(6));
    narrow["blocks"][3]["blocks"][1]["span"] = json!(2);
    one_at(narrow, "blocks[3].blocks[0].span");
    let mut tall = findings();
    tall["blocks"][3]["blocks"][0]["row_span"] = json!(7);
    one_at(tall, "blocks[3].blocks[0].row_span");
}

#[test]
fn span_is_read_only_on_a_grids_own_blocks() {
    let mut sent = findings();
    sent["blocks"][0]["span"] = json!(6);
    one_at(sent, "blocks[0].span");
    let mut in_stack = findings();
    in_stack["blocks"][3]["blocks"][1]["blocks"][0]["span"] = json!(2);
    one_at(in_stack, "blocks[3].blocks[1].blocks[0].span");
}

#[test]
fn each_table_row_has_a_cell_a_column() {
    let said = one_at(with(findings(), "/blocks/2/rows/1", json!(["warm"])), "blocks[2].rows[1]");
    assert!(said.contains("1 cells") && said.contains("2 columns"), "{said}");
    let rows: Vec<Value> = (0..=MOST_TABLE_ROWS).map(|_| json!(["a", "b"])).collect();
    one_at(with(findings(), "/blocks/2/rows", Value::Array(rows)), "blocks[2].rows");
}

#[test]
fn takes_are_two_or_more_with_their_own_ids() {
    one_at(with(findings(), "/blocks/4/takes", json!([{ "id": "a", "title": "Warm" }])), "blocks[4].takes");
    one_at(with(findings(), "/blocks/4/takes/1/id", json!("a")), "blocks[4].takes[1].id");
}

#[test]
fn a_chart_has_one_of_spec_and_graph_and_a_spec_carries_its_rows() {
    let rows = json!({ "data": { "values": [{ "run": "cold", "s": 90 }] }, "mark": "bar", "$schema": "x",
        "encoding": { "x": { "field": "run", "type": "nominal" }, "y": { "field": "s", "type": "quantitative" } } });
    let chart = |body: Value| with(findings(), "/blocks/0", body);
    let read = read_document(chart(json!({ "type": "chart", "spec": rows }))).expect("a spec with its rows reads");
    assert!(matches!(&read.blocks[0].body, BlockBody::Chart { spec: Some(_), graph: None }));
    read_document(chart(json!({ "type": "chart", "graph": "p99" }))).expect("a graph by id reads");
    one_at(chart(json!({ "type": "chart" })), "blocks[0]");
    one_at(chart(json!({ "type": "chart", "graph": "p99", "spec": rows })), "blocks[0]");
    one_at(chart(json!({ "type": "chart", "spec": { "data": { "name": "feed" }, "mark": "bar" } })), "blocks[0].spec.data.values");
    let said = one_at(chart(json!({ "type": "chart", "spec": { "data": { "values": [] }, "mark": "boxplot" } })), "blocks[0].spec");
    assert!(said.contains("line, area, bar"), "{said}");
}

#[test]
fn a_theme_is_app_or_its_keys_and_the_accent_is_one_colour() {
    let themed = with(findings(), "/title", json!("T"));
    let mut sent = themed.clone();
    sent["theme"] = json!({ "accent": "#C96442", "display": "serif" });
    read_document(sent).expect("two keys changed");
    let mut red = themed.clone();
    red["theme"] = json!({ "accent": "red" });
    one_at(red, "theme.accent");
    let mut odd = themed;
    odd["theme"] = json!({ "font": "serif" });
    one_at(odd, "theme");
}

#[test]
fn blocks_nest_at_most_four_deep() {
    let deepest = json!({ "type": "prose", "text": "deep" });
    let nested = (0..4).fold(deepest, |inner, _| json!({ "type": "stack", "blocks": [inner] }));
    let said = one_at(with(findings(), "/blocks/0", nested), "blocks[0].blocks[0].blocks[0].blocks[0].blocks[0]");
    assert!(said.contains("5 deep"), "{said}");
}

#[test]
fn a_document_holds_at_most_its_blocks() {
    let many: Vec<Value> = (0..=MOST_BLOCKS).map(|_| json!({ "type": "prose", "text": "x" })).collect();
    let said = problems(with(findings(), "/blocks", Value::Array(many)));
    assert!(said[0].contains(&format!("{} blocks", MOST_BLOCKS + 1)), "{said:?}");
}

#[test]
fn a_refusal_says_twelve_problems_and_counts_the_rest() {
    let blocks: Vec<Value> = (0..15).map(|_| json!({ "type": "para" })).collect();
    let refused = read_document(with(findings(), "/blocks", Value::Array(blocks))).expect_err("refused");
    let said = refused.refusal();
    assert!(said.contains("`blocks[11].type`") && !said.contains("`blocks[12].type`"), "{said}");
    assert!(said.contains("and 3 more") && said.ends_with("call write_document again"), "{said}");
}

fn kept() -> BlockDocument {
    read_document(findings()).expect("reads")
}

fn patched(ops: Value) -> Result<BlockDocument, Vec<String>> {
    let write: WriteDocument = crate::decode("a document to write", json!({ "name": "warm", "patch": ops }).to_string().as_bytes()).unwrap();
    write.written(Some(&kept())).map_err(|problems| problems.0)
}

#[test]
fn a_patch_replaces_a_whole_block_or_a_place_inside_it_by_id() {
    let done = patched(json!([
        { "op": "replace", "path": "/lead", "value": { "type": "prose", "text": "New lead." } },
        { "op": "replace", "path": "/b2/text", "value": "Six lines" },
        { "op": "replace", "path": "/title", "value": "Warm builds" }
    ]))
    .expect("applies");
    assert_eq!(done.blocks[0].id.as_deref(), Some("lead"), "a block replaced keeps its id");
    assert!(matches!(&done.blocks[0].body, BlockBody::Prose { text, .. } if text == "New lead."));
    assert!(matches!(&done.blocks[3].children()[0].body, BlockBody::Callout { text, .. } if text == "Six lines"), "a nested block by its id");
    assert_eq!(done.title, "Warm builds");
}

#[test]
fn a_patch_adds_inside_a_block_and_beside_one() {
    let done = patched(json!([
        { "op": "add", "path": "/runs/rows/-", "value": ["hot", "4"] },
        { "op": "add", "path": "/side/blocks/-", "value": { "id": "note", "type": "quote", "text": "Fast." } },
        { "op": "add", "after": "lead", "value": [{ "id": "two", "type": "prose", "text": "Two." }, { "type": "prose", "text": "Three." }] },
        { "op": "add", "before": "lead", "value": { "id": "zero", "type": "heading", "text": "Zero" } },
        { "op": "add", "path": "/-", "value": { "id": "end", "type": "code", "text": "fn main() {}" } }
    ]))
    .expect("applies");
    let ids = done.ids();
    assert_eq!(&ids[..4], ["zero", "lead", "two", "b4"], "{ids:?}");
    assert_eq!(ids.last().map(String::as_str), Some("end"));
    assert!(ids.contains(&"note".to_string()));
    assert!(matches!(&done.blocks[5].body, BlockBody::Table { rows, .. } if rows.len() == 3));
}

#[test]
fn a_patch_removes_and_moves_blocks_wherever_they_are_nested() {
    let done = patched(json!([
        { "op": "remove", "path": "/b2" },
        { "op": "move", "path": "/pick", "before": "lead" },
        { "op": "remove", "path": "/runs/rows/0" }
    ]))
    .expect("applies");
    assert_eq!(done.ids(), ["pick", "lead", "b1", "runs", "row", "side", "b3"]);
    assert!(matches!(&done.blocks[3].body, BlockBody::Table { rows, .. } if rows.len() == 1));
}

#[test]
fn a_bad_op_is_named_by_its_place_in_the_patch() {
    let said = patched(json!([
        { "op": "replace", "path": "/lead/text", "value": "Fine." },
        { "op": "replace", "path": "/nope", "value": { "type": "prose", "text": "x" } },
        { "op": "add", "path": "/lead" , "value": {} },
        { "op": "copy", "path": "/lead" }
    ]))
    .expect_err("refused");
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[0].starts_with("`patch[1]`") && said[0].contains("`nope`"), "{said:?}");
    assert!(said[1].starts_with("`patch[2]`") && said[2].starts_with("`patch[3]`"), "{said:?}");
}

#[test]
fn a_patched_document_that_breaks_a_rule_is_named_by_its_place_in_the_document() {
    let said = patched(json!([{ "op": "add", "path": "/runs/rows/-", "value": ["one cell"] }])).expect_err("refused");
    assert!(said[0].contains("`blocks[2].rows[2]`"), "{said:?}");
}

#[test]
fn a_writes_changes_replace_the_last_revisions() {
    let write: WriteDocument = crate::decode(
        "a document to write",
        json!({ "name": "warm", "patch": [{ "op": "replace", "path": "/lead/text", "value": "x" }], "changes": ["Shorter lead", " "] }).to_string().as_bytes(),
    )
    .unwrap();
    let mut before = kept();
    before.changes = vec![String::from("First")];
    assert_eq!(write.written(Some(&before)).expect("applies").changes, ["Shorter lead"]);
    assert!(WriteDocument { changes: Vec::new(), ..write }.written(Some(&before)).expect("applies").changes.is_empty());
}

#[test]
fn a_suggested_edit_reads_in_the_block_the_thread_is_on() {
    let read = kept();
    assert_eq!(read.passage("Not measured"), Some(Some(String::from("Numbers"))));
    assert_eq!(read.passage("nowhere"), None);
    let edited = read.edited(Some("b2"), "Not measured", "end to end", "from push to screen").expect("edits");
    assert!(matches!(&edited.blocks[3].children()[0].body, BlockBody::Callout { text, .. } if text == "Not measured from push to screen."));
    assert!(read.edited(Some("lead"), "x", "end to end", "y").is_err(), "the lead does not hold the words");
}

/// The design page rewritten as blocks, the first real document: it must read as written.
#[test]
fn the_design_page_rewritten_as_blocks_reads() {
    let sent: Value = serde_json::from_str(include_str!("../../../bridge-native/fixtures/blocks-better-way-of-working.json"))
        .expect("the fixture is JSON");
    let read = read_document(sent).unwrap_or_else(|said| panic!("{:?}", said.0));
    assert_eq!(read.title, "A better way of working in Armada");
}

#[test]
fn a_code_block_may_offer_a_run_and_run_is_true_or_false() {
    let sent = json!({ "title": "T", "kind": "findings", "blocks": [{ "type": "code", "text": "ls", "lang": "sh", "run": true }] });
    let read = read_document(sent).expect("reads");
    assert!(matches!(read.blocks[0].body, BlockBody::Code { run: true, .. }));
    let said = one_at(json!({ "title": "T", "kind": "findings", "blocks": [{ "type": "code", "text": "ls", "run": "yes" }] }), "blocks[0].run");
    assert!(said.contains("true or false"), "{said}");
}

/// A table's rows may carry ids, one a row, so a note and a row's buttons name the row across revisions: each shaped as a
/// block's and unique with them.
#[test]
fn a_tables_rows_may_carry_ids_shaped_and_unique_as_a_blocks() {
    let rows_named = |ids: Value| {
        let mut sent = findings();
        sent["blocks"][2]["row_ids"] = ids;
        sent
    };
    let read = read_document(rows_named(json!(["q-cold", "q-warm"]))).unwrap_or_else(|said| panic!("{:?}", said.0));
    assert!(matches!(&read.blocks[2].body, BlockBody::Table { row_ids, .. } if row_ids == &["q-cold", "q-warm"]));
    assert!(!read.ids().contains(&String::from("q-cold")), "a row's id is not a block's");
    let said = one_at(rows_named(json!(["q-cold"])), "blocks[2].row_ids");
    assert!(said.contains("2 rows"), "{said}");
    one_at(rows_named(json!(["q-cold", "Warm"])), "blocks[2].row_ids[1]");
    let said = one_at(rows_named(json!(["lead", "q-warm"])), "blocks[2].row_ids[0]");
    assert!(said.contains("`blocks[0]`"), "{said}");
    one_at(rows_named(json!("q-cold")), "blocks[2].row_ids");
    // A suggested edit on a note on a row is made in its table.
    let edited = read.edited(Some("q-warm"), "warm", "warm", "hot").expect("edits in the table");
    assert!(matches!(&edited.blocks[2].body, BlockBody::Table { rows, .. } if rows[1][0].text() == "hot"));
}

/// A markdown block is its Markdown, so one with no words in it is refused at its place.
#[test]
fn the_check_refuses_a_markdown_block_with_no_text() {
    let markdown = |block: Value| json!({ "title": "T", "kind": "findings", "blocks": [block] });
    one_at(markdown(json!({ "type": "markdown" })), "blocks[0].text");
    one_at(markdown(json!({ "type": "markdown", "text": " \n" })), "blocks[0].text");
    read_document(markdown(json!({ "type": "markdown", "text": "| A |\n| - |\n| x |" }))).expect("a markdown block with its text reads");
}
