//! A review tool's file rules, and which place answers for an id.

use std::path::PathBuf;

use crate::review_tools::{carried, file_of, fit, id_of, resolve, Def, ToolKind, ToolSource, Tuning, Written};

fn file(kind: &str, name: &str, prompt: &str) -> String {
    format!("---\nkind: {kind}\nname: {name}\n---\n{prompt}\n")
}

fn kit(name: &str, text: String) -> Written {
    Written::in_kit(PathBuf::from(format!("/kit/{name}.md")), text)
}

fn repository(name: &str, text: String) -> Written {
    Written::in_repository(PathBuf::from(format!("/repo/.armada/review-tools/{name}.md")), text)
}

fn found<'a>(defs: &'a [Def], id: &str) -> &'a Def {
    defs.iter().find(|one| one.id == id).unwrap_or_else(|| panic!("no definition of {id} in {defs:?}"))
}

#[test]
fn armada_carries_five_tools_and_five_explanations_that_all_fit() {
    let resolved = resolve(carried());
    assert!(resolved.left_out.is_empty(), "{:?}", resolved.left_out);
    let ids: Vec<&str> = resolved.defs.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(
        ids,
        ["risks", "possible-bugs", "api-breaking-changes", "how-it-works", "user-impact", "how-to-test", "why", "walk", "tour", "what-changed"]
    );
    assert_eq!(found(&resolved.defs, "walk").kind, ToolKind::Tool, "a tile in Bridge's tools");
    assert_eq!(found(&resolved.defs, "tour").kind, ToolKind::Tool, "a tile in Bridge's tools");
    assert_eq!(found(&resolved.defs, "possible-bugs").name, "Possible bugs");
    assert_eq!(found(&resolved.defs, "why").kind, ToolKind::Explanation);
    assert!(resolved.defs.iter().all(|one| one.source == ToolSource::Armada && one.replaces.is_none()));
}

#[test]
fn kit_answers_over_the_repository_and_the_repository_over_armada() {
    let mut all = carried();
    all.push(kit("risks", file("tool", "Risks", "Kit's risks.")));
    all.push(kit("mine", file("tool", "Mine", "Only Kit has it.")));
    all.push(repository("risks", file("tool", "Risks", "The repository's risks.")));
    all.push(repository("possible-bugs", file("tool", "Possible bugs", "The repository's bugs.")));
    let resolved = resolve(all);
    let risks = found(&resolved.defs, "risks");
    assert_eq!((risks.source, risks.replaces), (ToolSource::Kit, Some(ToolSource::Repository)));
    assert_eq!(risks.prompt, "Kit's risks.");
    assert_eq!(risks.hides, Some(ToolSource::Repository));
    let bugs = found(&resolved.defs, "possible-bugs");
    assert_eq!((bugs.source, bugs.replaces), (ToolSource::Repository, Some(ToolSource::Armada)));
    assert_eq!(bugs.hides, None);
    let mine = found(&resolved.defs, "mine");
    assert_eq!((mine.source, mine.replaces, mine.hides), (ToolSource::Kit, None, None));
    assert_eq!(resolved.defs[0].id, "risks", "a replacement keeps the position of the one it replaced");
    assert_eq!(resolved.defs.last().map(|one| one.id.as_str()), Some("mine"), "a name nobody had is added at the end");
    assert!(resolved.left_out.is_empty());
}

#[test]
fn kits_copy_of_a_repository_tool_hides_nothing_and_kit_over_armada_hides_nothing() {
    let mut all = carried();
    all.push(kit("risks", file("tool", "Risks", "The same words.")));
    all.push(repository("risks", file("tool", "Risks", "The same words.")));
    all.push(kit("why", file("explanation", "Why", "Kit's why.")));
    let resolved = resolve(all);
    let risks = found(&resolved.defs, "risks");
    assert_eq!((risks.source, risks.replaces, risks.hides), (ToolSource::Kit, Some(ToolSource::Repository), None));
    let why = found(&resolved.defs, "why");
    assert_eq!((why.source, why.replaces, why.hides), (ToolSource::Kit, Some(ToolSource::Armada), None));
}

#[test]
fn a_name_in_other_case_is_the_same_definition() {
    let mut all = carried();
    all.push(kit("api", file("tool", "api  BREAKING changes", "Kit's.")));
    let resolved = resolve(all);
    assert_eq!(found(&resolved.defs, "api-breaking-changes").source, ToolSource::Kit);
    assert_eq!(id_of("  How to Test! "), "how-to-test");
}

#[test]
fn a_file_that_does_not_fit_is_left_out_and_named_and_the_next_place_answers() {
    let mut all = carried();
    all.push(kit("risks", "no front matter at all".to_string()));
    all.push(repository("bugs", file("tool", "Possible bugs", "")));
    all.push(repository("odd", file("rule", "Odd", "x")));
    all.push(repository("loose", "---\nkind: tool\nname: Loose\nflavour: x\n---\nbody\n".to_string()));
    all.push(repository("unclosed", "---\nkind: tool\nname: Unclosed\nbody\n".to_string()));
    let resolved = resolve(all);
    assert_eq!(found(&resolved.defs, "risks").source, ToolSource::Armada);
    assert_eq!(found(&resolved.defs, "possible-bugs").source, ToolSource::Armada);
    let said: Vec<String> = resolved.left_out.iter().map(|one| one.said.clone()).collect();
    assert_eq!(said.len(), 5, "{said:?}");
    assert!(said.iter().any(|one| one.contains("/kit/risks.md") && one.contains("`---`")), "{said:?}");
    assert!(said.iter().any(|one| one.contains("/bugs.md") && one.contains("no prompt")), "{said:?}");
    assert!(said.iter().any(|one| one.contains("/odd.md") && one.contains("kind")), "{said:?}");
    assert!(said.iter().any(|one| one.contains("/loose.md") && one.contains("flavour")), "{said:?}");
    assert!(said.iter().any(|one| one.contains("/unclosed.md") && one.contains("closing")), "{said:?}");
    assert!(resolved.left_out.iter().all(|one| one.source != ToolSource::Armada));
}

#[test]
fn two_files_of_one_id_in_one_place_are_both_left_out() {
    let mut all = carried();
    all.push(kit("a", file("tool", "Twice", "one")));
    all.push(kit("b", file("tool", "twice", "two")));
    let resolved = resolve(all);
    assert!(resolved.get("twice").is_none());
    assert_eq!(resolved.left_out.len(), 2);
    assert!(resolved.left_out.iter().all(|one| one.said.contains("/kit/a.md") && one.said.contains("/kit/b.md")));
}

#[test]
fn a_save_is_checked_before_it_is_written() {
    assert_eq!(fit(ToolKind::Tool, "Money: leaks", Tuning::default(), "Look at refunds."), Ok("money-leaks".to_string()));
    assert!(fit(ToolKind::Tool, "!!!", Tuning::default(), "x").is_err());
    assert!(fit(ToolKind::Tool, "Name", Tuning::default(), "   ").is_err());
    assert!(fit(ToolKind::Tool, "Name", Tuning { effort: Some("hard"), ..Tuning::default() }, "x").is_err(), "an effort that is not one");
}

#[test]
fn a_name_with_a_colon_or_a_quote_survives_the_round_trip() {
    let text = file_of(ToolKind::Explanation, "Why: \"now\"", Tuning::default(), "Because.");
    let resolved = resolve([kit("w", text)]);
    let one = &resolved.defs[0];
    assert_eq!((one.name.as_str(), one.kind, one.prompt.as_str()), ("Why: \"now\"", ToolKind::Explanation, "Because."));
}

#[test]
fn a_file_may_name_the_model_it_runs_on() {
    let resolved = resolve([
        kit("scoped", "---\nkind: tool\nname: Scoped\nmodel: small-model\n---\nLook narrowly.\n".to_string()),
        kit("plain", file("tool", "Plain", "Look.")),
    ]);
    assert!(resolved.left_out.is_empty(), "{:?}", resolved.left_out);
    assert_eq!(found(&resolved.defs, "scoped").model.as_deref(), Some("small-model"));
    assert_eq!(found(&resolved.defs, "plain").model, None, "absent runs on the project's review model");
}

#[test]
fn a_model_that_is_not_text_is_left_out_and_named() {
    let mut all = carried();
    all.push(kit("risks", "---\nkind: tool\nname: Risks\nmodel: [a, b]\n---\nKit's risks.\n".to_string()));
    all.push(repository("blank", "---\nkind: tool\nname: Blank\nmodel: \"\"\n---\nbody\n".to_string()));
    let resolved = resolve(all);
    assert_eq!(found(&resolved.defs, "risks").source, ToolSource::Armada, "the next place answers");
    assert!(resolved.get("blank").is_none());
    let said: Vec<String> = resolved.left_out.iter().map(|one| one.said.clone()).collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said.iter().any(|one| one.contains("/kit/risks.md") && one.contains("model")), "{said:?}");
    assert!(said.iter().any(|one| one.contains("/blank.md") && one.contains("model")), "{said:?}");
}

#[test]
fn a_saved_model_survives_the_round_trip_and_a_blank_one_writes_none() {
    let text = file_of(ToolKind::Tool, "Scoped", Tuning { model: Some("small-model: fast"), ..Tuning::default() }, "Look.");
    let resolved = resolve([kit("s", text)]);
    assert_eq!(resolved.defs[0].model.as_deref(), Some("small-model: fast"));
    let blank = file_of(ToolKind::Tool, "Scoped", Tuning { model: Some("  "), ..Tuning::default() }, "Look.");
    assert!(!blank.contains("model"), "{blank}");
    assert_eq!(resolve([kit("s", blank)]).defs[0].model, None);
}

#[test]
fn kits_copy_that_names_another_model_hides_the_repositorys() {
    let all = vec![
        kit("risks", "---\nkind: tool\nname: Risks\nmodel: small-model\n---\nThe same words.\n".to_string()),
        repository("risks", file("tool", "Risks", "The same words.")),
    ];
    let risks = resolve(all).defs.into_iter().find(|one| one.id == "risks").expect("risks");
    assert_eq!(risks.hides, Some(ToolSource::Repository));
}

#[test]
fn a_saved_effort_and_harness_survive_the_round_trip() {
    let tuning = Tuning { model: Some("opus"), effort: Some("high"), harness: Some("the-cli") };
    let text = file_of(ToolKind::Tool, "Scoped", tuning, "Look.");
    let resolved = resolve([kit("s", text)]);
    assert!(resolved.left_out.is_empty(), "{:?}", resolved.left_out);
    let one = &resolved.defs[0];
    assert_eq!((one.model.as_deref(), one.effort.as_deref(), one.harness.as_deref()), (Some("opus"), Some("high"), Some("the-cli")));
    let plain = file_of(ToolKind::Tool, "Scoped", Tuning { effort: Some(" "), ..Tuning::default() }, "Look.");
    assert!(!plain.contains("effort") && !plain.contains("harness"), "{plain}");
    let plain = &resolve([kit("s", plain)]).defs[0];
    assert_eq!((plain.effort.as_deref(), plain.harness.as_deref()), (None, None), "absent is the review model's own");
}

#[test]
fn an_effort_or_a_harness_that_is_not_one_is_left_out_and_named() {
    let mut all = carried();
    all.push(kit("risks", "---\nkind: tool\nname: Risks\neffort: hard\n---\nKit's risks.\n".to_string()));
    all.push(repository("odd", "---\nkind: tool\nname: Odd\nharness: two words\n---\nbody\n".to_string()));
    let resolved = resolve(all);
    assert_eq!(found(&resolved.defs, "risks").source, ToolSource::Armada, "the next place answers");
    assert!(resolved.get("odd").is_none());
    let said: Vec<String> = resolved.left_out.iter().map(|one| one.said.clone()).collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said.iter().any(|one| one.contains("/kit/risks.md") && one.contains("effort") && one.contains("hard")), "{said:?}");
    assert!(said.iter().any(|one| one.contains("/odd.md") && one.contains("harness")), "{said:?}");
}
