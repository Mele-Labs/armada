//! A draft's two forms: each of the seven Markdown types written as Markdown reads back as the block it was, Markdown a Job
//! sends as text reads into the same seven with nothing lost, and a draft's blocks refuse what has no Markdown form by id.

use serde_json::{json, Value};

use crate::blocks::markdown::{blocks_of, draft_blocks, markdown_of};
use crate::blocks::{read_document, Block, BlockBody, Cell, CellKind, Column, ColumnShape, RawJson};

fn block(body: BlockBody) -> Block {
    Block { id: None, span: None, row_span: None, surface: None, tone: None, body }
}

/// The blocks Markdown reads into, without the ids it gives them.
fn read(text: &str) -> Vec<BlockBody> {
    blocks_of(text).into_iter().map(|block| block.body).collect()
}

/// `body` written as Markdown and read back is `body`, and its Markdown is `said`.
fn round_trip(body: BlockBody, said: &str) {
    let written = markdown_of(&[block(body.clone())]);
    assert_eq!(written, said);
    assert_eq!(read(&written), vec![body]);
}

#[test]
fn prose_is_its_words_as_they_are() {
    round_trip(BlockBody::Prose { text: "Builds **every** branch, see [the run](https://example.com).".into(), size: Default::default() }, "Builds **every** branch, see [the run](https://example.com).");
    round_trip(BlockBody::Prose { text: "Two lines\nof one paragraph.".into(), size: Default::default() }, "Two lines\nof one paragraph.");
}

#[test]
fn a_heading_is_a_hash_for_each_level() {
    round_trip(BlockBody::Heading { text: "Summary".into(), level: 2 }, "## Summary");
    round_trip(BlockBody::Heading { text: "Why".into(), level: 1 }, "# Why");
    round_trip(BlockBody::Heading { text: "Notes".into(), level: 4 }, "#### Notes");
}

#[test]
fn a_list_is_dashes_or_numbers() {
    round_trip(BlockBody::List { items: vec!["Reads `before`".into(), "Keeps the diff".into()], ordered: false }, "- Reads `before`\n- Keeps the diff");
    round_trip(BlockBody::List { items: vec!["First".into(), "Second\nwith a second line".into()], ordered: true }, "1. First\n2. Second\n   with a second line");
}

#[test]
fn code_is_fenced_with_its_language_and_a_longer_fence_where_it_holds_one() {
    round_trip(BlockBody::Code { text: "cargo xtask verify-wire --write".into(), lang: Some("bash".into()), run: false }, "```bash\ncargo xtask verify-wire --write\n```");
    round_trip(BlockBody::Code { text: "```\ninside\n```".into(), lang: None, run: false }, "````\n```\ninside\n```\n````");
}

#[test]
fn a_table_is_a_pipe_table_with_number_columns_aligned_right() {
    let body = BlockBody::Table {
        columns: vec![Column::Label("Check".into()), Column::Shaped(ColumnShape { label: "Seconds".into(), kind: CellKind::Number, secondary: false })],
        rows: vec![vec![Cell::Text("ipc a|b".into()), Cell::Text("12".into())], vec![Cell::Text("fleet".into()), Cell::Text("90".into())]],
        row_ids: Vec::new(),
    };
    round_trip(body, "| Check | Seconds |\n| --- | ---: |\n| ipc a\\|b | 12 |\n| fleet | 90 |");
}

#[test]
fn a_callout_is_a_quote_led_by_its_title_in_strong_words() {
    round_trip(BlockBody::Callout { text: "Pocket reads the old field.".into(), title: Some("Skew".into()) }, "> **Skew** Pocket reads the old field.");
    round_trip(BlockBody::Callout { text: "One line\nand another.".into(), title: Some("Two lines".into()) }, "> **Two lines** One line\n> and another.");
}

#[test]
fn a_quote_is_its_lines_after_a_mark_and_whom_it_is_from_after_a_dash() {
    round_trip(BlockBody::Quote { text: "Use exactly the text the answer gives.".into(), cite: Some("the owner".into()) }, "> Use exactly the text the answer gives.\n>\n> \u{2014} the owner");
    round_trip(BlockBody::Quote { text: "No one said it.".into(), cite: None }, "> No one said it.");
}

#[test]
fn every_type_together_reads_back_as_it_was_written() {
    let blocks: Vec<Block> = vec![
        block(BlockBody::Heading { text: "Summary".into(), level: 2 }),
        block(BlockBody::Prose { text: "Drafts become block documents.".into(), size: Default::default() }),
        block(BlockBody::List { items: vec!["one".into(), "two".into()], ordered: false }),
        block(BlockBody::Code { text: "a\n\nb".into(), lang: Some("rust".into()), run: false }),
        block(BlockBody::Table { columns: vec![Column::Label("A".into())], rows: vec![vec![Cell::Text("x".into())]], row_ids: Vec::new() }),
        block(BlockBody::Callout { text: "Read it.".into(), title: Some("Note".into()) }),
        block(BlockBody::Quote { text: "Said.".into(), cite: None }),
    ];
    let back = read(&markdown_of(&blocks));
    assert_eq!(back, blocks.into_iter().map(|block| block.body).collect::<Vec<_>>());
}

#[test]
fn markdown_sent_as_text_reads_into_the_seven_types_and_keeps_every_word() {
    let text = "# Block drafts\n\nWhat changed, **in short**.\nOn two lines.\n\n* one\n* two\n  carried on\n\n3) three\n4) four\n\n~~~ts\nconst a = 1;\n~~~\n\n| A | B |\n|:-|-:|\n| 1 | 2 | 3 |\n\n> **Heads up** read this\n\n> Quoted\n\n---\n\n<div>html</div>";
    let bodies = read(text);
    assert_eq!(bodies[0], BlockBody::Heading { text: "Block drafts".into(), level: 1 });
    assert_eq!(bodies[1], BlockBody::Prose { text: "What changed, **in short**.\nOn two lines.".into(), size: Default::default() });
    assert_eq!(bodies[2], BlockBody::List { items: vec!["one".into(), "two\ncarried on".into()], ordered: false });
    assert_eq!(bodies[3], BlockBody::List { items: vec!["three".into(), "four".into()], ordered: true });
    assert_eq!(bodies[4], BlockBody::Code { text: "const a = 1;".into(), lang: Some("ts".into()), run: false });
    let BlockBody::Table { columns, rows, .. } = &bodies[5] else { panic!("a table: {:?}", bodies[5]) };
    assert_eq!(columns[1].kind(), CellKind::Number, "a column aligned right holds numbers");
    assert_eq!(rows[0], vec![Cell::Text("1".into()), Cell::Text("2 | 3".into())], "a long row keeps its words in the last cell");
    assert_eq!(bodies[6], BlockBody::Callout { text: "read this".into(), title: Some("Heads up".into()) });
    assert_eq!(bodies[7], BlockBody::Quote { text: "Quoted".into(), cite: None });
    assert_eq!(bodies[8], BlockBody::Prose { text: "---".into(), size: Default::default() }, "a rule is kept as prose");
    assert_eq!(bodies[9], BlockBody::Prose { text: "<div>html</div>".into(), size: Default::default() }, "HTML is kept as prose");
    assert_eq!(bodies.len(), 10);
    let ids: Vec<String> = blocks_of(text).into_iter().filter_map(|block| block.id).collect();
    assert_eq!(ids.first().map(String::as_str), Some("b1"));
    assert_eq!(ids.len(), 10);
}

#[test]
fn a_heading_or_a_fence_ends_a_paragraph_and_an_unclosed_fence_runs_to_the_end() {
    let bodies = read("Intro\n## Under\nbody\n```\nleft open");
    assert_eq!(
        bodies,
        vec![
            BlockBody::Prose { text: "Intro".into(), size: Default::default() },
            BlockBody::Heading { text: "Under".into(), level: 2 },
            BlockBody::Prose { text: "body".into(), size: Default::default() },
            BlockBody::Code { text: "left open".into(), lang: None, run: false },
        ]
    );
    assert!(read("").is_empty() && read("\n\n  \n").is_empty());
}

#[test]
fn a_list_block_is_read_by_its_rules_with_each_problem_at_its_place() {
    let document = |list: Value| json!({ "title": "T", "kind": "draft", "blocks": [list] });
    let read_list = read_document(document(json!({ "type": "list", "items": ["a", "b"], "ordered": true }))).expect("a list reads");
    assert_eq!(read_list.blocks[0].body, BlockBody::List { items: vec!["a".into(), "b".into()], ordered: true });
    let said = |list: Value| read_document(document(list)).expect_err("refused").0.join("; ");
    assert!(said(json!({ "type": "list", "items": [] })).contains("`blocks[0].items` is empty"));
    assert!(said(json!({ "type": "list", "items": ["a", 3] })).contains("`blocks[0].items[1]` is 3"));
    assert!(said(json!({ "type": "list", "items": ["a"], "ordered": "yes" })).contains("`blocks[0].ordered`"));
    assert!(said(json!({ "type": "list", "text": "a" })).contains("`text`"));
}

#[test]
fn a_drafts_blocks_refuse_one_with_no_markdown_form_by_its_id() {
    let sent = |blocks: Value| blocks.as_array().unwrap().iter().cloned().map(RawJson::from).collect::<Vec<_>>();
    let kept = draft_blocks(&sent(json!([{ "type": "heading", "text": "Summary" }, { "id": "steps", "type": "list", "items": ["a"] }]))).expect("kept");
    assert_eq!(kept.iter().map(|block| block.id.clone().unwrap_or_default()).collect::<Vec<_>>(), ["b1", "steps"]);
    let refused = draft_blocks(&sent(json!([{ "type": "prose", "text": "ok" }, { "id": "pick", "type": "takes", "question": "Which?", "takes": [{ "id": "a", "title": "A" }, { "id": "b", "title": "B" }] }, { "type": "pr", "ref": { "pr": 4 } }])))
        .expect_err("refused")
        .0;
    assert_eq!(refused.len(), 2, "{refused:?}");
    assert!(refused[0].starts_with("block `pick` (`blocks[1]`) is a takes block"), "{}", refused[0]);
    assert!(refused[1].starts_with("block `b2` (`blocks[2]`) is a pr block"), "{}", refused[1]);
    let wrong = draft_blocks(&sent(json!([{ "type": "table", "columns": ["A"], "rows": [["x", "y"]] }]))).expect_err("refused").0;
    assert!(wrong[0].contains("`blocks[0].rows[0]`"), "{wrong:?}");
    assert!(draft_blocks(&[]).is_err(), "a draft holds a block");
}
