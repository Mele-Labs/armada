//! The values a Project and Kit set, and what the layers make of them: each key at each layer, the
//! nearest winning, and the layer named.

use std::path::Path;

use core_model::rule::{ActKind, Autonomy, AutonomyDefaults};
use core_model::{AgentStarts, AutoMerge, Layer, Look, PrMode, ReviewMode, ReviewsNamed, TrackerNamed, Values, WalkReview, DeliverySetting, Reviews};

use crate::{
    kit_values_text, parse_kit_values, parse_project, project_text, resolve, shipped_values, AutonomyLayers, Layers, ResolvedValues,
};

fn project_with(block: &str) -> String {
    format!("version: 2\nproject_id: shop\nname: Shop\nmembers: []\n{block}")
}

fn values_of(block: &str) -> Values {
    parse_project(Path::new("shop.yml"), &project_with(block)).expect("a Project that loads").values().clone()
}

fn refused(block: &str) -> String {
    parse_project(Path::new("shop.yml"), &project_with(block)).expect_err("a file that does not load").to_string()
}

#[test]
fn a_project_with_no_values_block_sets_nothing() {
    assert!(values_of("").is_empty());
    assert!(values_of("values: {}\n").is_empty());
}

#[test]
fn a_values_block_holds_only_the_keys_it_sets() {
    let read = values_of("values:\n  pr_mode: draft\n  look:\n    density: roomy\n");
    assert_eq!(
        read,
        Values { pr_mode: Some(PrMode::Draft), look: Look { density: Some("roomy".into()), ..Look::default() }, ..Values::default() }
    );
}

#[test]
fn every_key_reads_and_writes_back() {
    let all = Values {
        pr_mode: Some(PrMode::Ready),
        auto_merge: Some(AutoMerge::ChecksPass),
        review_model: Some("big-model".into()),
        look: Look { layout: Some("compact-deck".into()), theme: Some("paper".into()), density: Some("compact".into()), board: None, places: None, metrics: Vec::new() },
        tracker: Some(TrackerNamed { provider: Some("tickets".into()), keys: [("site".to_string(), "acme".to_string())].into() }),
        reviews: ReviewsNamed { plans: Some(ReviewMode::ReviewAndApprove), pull_requests: Some(ReviewMode::Review), walks: Some(WalkReview::Review) },
        agent_starts: Some(AgentStarts::AskMe),
        jobs_at_once: Some(3),
        preview: Some(true),
        versions: Some(4),
        delivery: Some(DeliverySetting::KeepLocal),
        workflows_off: vec!["bug".into(), "chore".into()],
        review_on_new_pr: vec!["security".into(), "style".into()],
        review_harness: Some("another-agent".into()),
    };
    let project = parse_project(Path::new("shop.yml"), &project_with("")).expect("a Project").with_values(all.clone());
    let written = project_text(&project).expect("text");
    let again = parse_project(Path::new("shop.yml"), &written).expect("what was written reads");
    assert_eq!(again.values(), &all);
}

#[test]
fn a_project_that_sets_nothing_writes_no_block() {
    let project = parse_project(Path::new("shop.yml"), &project_with("")).expect("a Project");
    assert!(!project_text(&project).expect("text").contains("values"));
}

#[test]
fn a_values_block_is_refused_for_every_key_that_is_wrong_and_names_each() {
    let said = refused("values:\n  pr_mode: soon\n  auto_merge: sometimes\n  review_model: ''\n  tracker: x\n  look:\n    density: huge\n    font: big\n");
    for fault in ["values.pr_mode", "values.auto_merge", "values.review_model", "values.tracker", "values.look.density", "values.look.font"] {
        assert!(said.contains(fault), "{fault} is named in: {said}");
    }
}

#[test]
fn a_project_values_block_with_a_tracker_keeps_its_provider_and_every_carried_key() {
    let read = values_of("values:\n  tracker:\n    provider: tickets\n    site: acme\n    board: ABC\n");
    let tracker = read.tracker.expect("a tracker");
    assert_eq!(tracker.provider.as_deref(), Some("tickets"));
    assert_eq!(tracker.keys.get("site").map(String::as_str), Some("acme"));
    assert_eq!(tracker.keys.get("board").map(String::as_str), Some("ABC"));
    assert!(values_of("values:\n  pr_mode: draft\n").tracker.is_none(), "a block that names none sets none");
}

#[test]
fn a_tracker_that_is_not_a_map_or_has_a_key_that_is_not_text_is_refused_at_its_path() {
    assert!(refused("values:\n  tracker: tickets\n").contains("values.tracker"));
    assert!(refused("values:\n  tracker:\n    provider: tickets\n    site: [a, b]\n").contains("values.tracker.site"));
}

#[test]
fn kits_values_have_no_tracker_and_refuse_the_key() {
    let said = parse_kit_values(Path::new("values.yml"), "version: 1\nvalues:\n  tracker:\n    provider: tickets\n").expect_err("refused").to_string();
    assert!(said.contains("values.tracker"), "named in: {said}");
}

#[test]
fn a_projects_workflows_off_reads_and_an_empty_list_is_none_off_and_kit_refuses_the_key() {
    assert_eq!(values_of("values:\n  workflows_off: [bug, ' chore ']\n").workflows_off, ["bug", "chore"]);
    assert!(values_of("values:\n  workflows_off: []\n").workflows_off.is_empty(), "the last one turned back on");
    assert!(refused("values:\n  workflows_off: bug\n").contains("values.workflows_off"), "a list, not a word");
    let said = parse_kit_values(Path::new("values.yml"), "version: 1\nvalues:\n  workflows_off: [bug]\n").expect_err("refused").to_string();
    assert!(said.contains("values.workflows_off"), "the machine's list is in settings.json: {said}");
}

#[test]
fn a_project_nearer_than_its_repository_names_the_tracker_and_says_so() {
    let repository = only(|v| v.tracker = Some(TrackerNamed { provider: Some("repo-board".into()), ..TrackerNamed::default() }));
    let project = only(|v| v.tracker = Some(TrackerNamed { provider: Some("shared-board".into()), ..TrackerNamed::default() }));
    let resolved = resolve(&layers(&[(Layer::Repository, repository.clone())]));
    assert_eq!((resolved.tracker.value.and_then(|one| one.provider), resolved.tracker.from), (Some("repo-board".into()), Layer::Repository));
    let resolved = resolve(&layers(&[(Layer::Repository, repository), (Layer::Project, project)]));
    assert_eq!((resolved.tracker.value.and_then(|one| one.provider), resolved.tracker.from), (Some("shared-board".into()), Layer::Project));
    assert_eq!(resolve(&layers(&[])).tracker.from, Layer::Default, "none named is the forge's own");
}

#[test]
fn a_values_block_that_is_not_a_map_is_refused() {
    assert!(refused("values: draft\n").contains("values"));
}

#[test]
fn kit_values_read_the_same_shape_and_an_absent_key_is_not_set() {
    let read = parse_kit_values(Path::new("values.yml"), "version: 1\nvalues:\n  auto_merge: always\n  look:\n    theme: paper\n").expect("Kit's values");
    assert_eq!(read.auto_merge, Some(AutoMerge::Always));
    assert_eq!(read.look.theme.as_deref(), Some("paper"));
    assert_eq!((read.pr_mode, read.review_model.clone()), (None, None));
    assert_eq!(parse_kit_values(Path::new("values.yml"), &kit_values_text(&read).expect("text")).expect("rereads"), read);
}

#[test]
fn kit_values_are_refused_with_their_keys() {
    let said = parse_kit_values(Path::new("values.yml"), "version: 3\nvalues:\n  pr_mode: soon\nmore: 1\n").expect_err("refused").to_string();
    for fault in ["version", "values.pr_mode", "more"] {
        assert!(said.contains(fault), "{fault} is named in: {said}");
    }
    assert!(parse_kit_values(Path::new("values.yml"), "values: {}\n").is_err(), "a file with no version is refused");
}

fn only(set: impl FnOnce(&mut Values)) -> Values {
    let mut values = Values::default();
    set(&mut values);
    values
}

/// A layer setting every key to a word of its own.
fn saying(mode: PrMode, merge: AutoMerge, word: &str) -> Values {
    Values {
        pr_mode: Some(mode),
        auto_merge: Some(merge),
        review_model: Some(format!("model-{word}")),
        look: Look { layout: Some(format!("layout-{word}")), theme: Some(format!("theme-{word}")), density: Some("compact".into()), board: None, places: None, metrics: Vec::new() },
        tracker: None,
        reviews: ReviewsNamed::default(),
        agent_starts: None,
        jobs_at_once: None,
        preview: None,
        versions: None,
        delivery: None,
        workflows_off: Vec::new(),
        review_on_new_pr: Vec::new(),
        review_harness: None,
    }
}

fn layers(of: &[(Layer, Values)]) -> Layers {
    let mut all = Layers { default: shipped_values(), ..Layers::default() };
    for (layer, values) in of {
        match layer {
            Layer::Default => all.default = values.clone(),
            Layer::Machine => all.machine = values.clone(),
            Layer::Kit => all.kit = values.clone(),
            Layer::Repository => all.repository = values.clone(),
            Layer::Project => all.project = values.clone(),
            Layer::Job => all.job = values.clone(),
        }
    }
    all
}

fn from_of(resolved: &ResolvedValues) -> [Layer; 6] {
    [
        resolved.pr_mode.from,
        resolved.auto_merge.from,
        resolved.review_model.from,
        resolved.layout.from,
        resolved.theme.from,
        resolved.density.from,
    ]
}

#[test]
fn with_nothing_set_every_key_is_the_default_and_names_it() {
    let resolved = resolve(&layers(&[]));
    assert_eq!(resolved.pr_mode.value, Some(PrMode::Ready));
    assert_eq!(resolved.auto_merge.value, Some(AutoMerge::Never));
    assert_eq!((resolved.review_model.value.clone(), resolved.layout.value.clone()), (None, None));
    assert_eq!(resolved.theme.value.as_deref(), Some("dark"));
    assert_eq!(resolved.density.value.as_deref(), Some("default"));
    assert_eq!(from_of(&resolved), [Layer::Default; 6]);
}

#[test]
fn every_key_is_read_from_every_layer() {
    for layer in [Layer::Machine, Layer::Kit, Layer::Repository, Layer::Project, Layer::Job] {
        let resolved = resolve(&layers(&[(layer, saying(PrMode::Draft, AutoMerge::Always, "x"))]));
        assert_eq!(resolved.pr_mode.value, Some(PrMode::Draft), "{layer:?}");
        assert_eq!(resolved.auto_merge.value, Some(AutoMerge::Always), "{layer:?}");
        assert_eq!(resolved.review_model.value.as_deref(), Some("model-x"), "{layer:?}");
        assert_eq!(resolved.layout.value.as_deref(), Some("layout-x"), "{layer:?}");
        assert_eq!(resolved.theme.value.as_deref(), Some("theme-x"), "{layer:?}");
        assert_eq!(resolved.density.value.as_deref(), Some("compact"), "{layer:?}");
        assert_eq!(from_of(&resolved), [layer; 6], "{layer:?} is named for every key");
    }
}

#[test]
fn the_nearest_layer_wins_in_the_order_default_machine_kit_repository_project_job() {
    let order = [Layer::Machine, Layer::Kit, Layer::Repository, Layer::Project, Layer::Job];
    for (at, nearer) in order.iter().enumerate() {
        // `nearer` and every layer before it set the key; the nearest of them is the answer.
        let sets: Vec<(Layer, Values)> =
            order[..=at].iter().map(|layer| (*layer, only(|v| v.review_model = Some(format!("{layer:?}"))))).collect();
        let resolved = resolve(&layers(&sets));
        assert_eq!(resolved.review_model.value, Some(format!("{nearer:?}")));
        assert_eq!(resolved.review_model.from, *nearer);
    }
}

#[test]
fn a_key_is_answered_by_the_layer_that_sets_it_and_not_by_one_that_sets_another() {
    let resolved = resolve(&layers(&[
        (Layer::Kit, only(|v| v.pr_mode = Some(PrMode::Draft))),
        (Layer::Project, only(|v| v.auto_merge = Some(AutoMerge::ChecksPass))),
        (Layer::Machine, only(|v| v.look.theme = Some("paper".into()))),
    ]));
    assert_eq!((resolved.pr_mode.value, resolved.pr_mode.from), (Some(PrMode::Draft), Layer::Kit));
    assert_eq!((resolved.auto_merge.value, resolved.auto_merge.from), (Some(AutoMerge::ChecksPass), Layer::Project));
    assert_eq!((resolved.theme.value.as_deref(), resolved.theme.from), (Some("paper"), Layer::Machine));
    assert_eq!(resolved.density.from, Layer::Default);
}

#[test]
fn a_repository_sits_under_the_project_and_over_kit() {
    let repository = only(|v| v.pr_mode = Some(PrMode::Draft));
    let kit = only(|v| v.pr_mode = Some(PrMode::Ready));
    let resolved = resolve(&layers(&[(Layer::Kit, kit.clone()), (Layer::Repository, repository.clone())]));
    assert_eq!((resolved.pr_mode.value, resolved.pr_mode.from), (Some(PrMode::Draft), Layer::Repository));
    let project = only(|v| v.pr_mode = Some(PrMode::Ready));
    let resolved = resolve(&layers(&[(Layer::Kit, kit), (Layer::Repository, repository), (Layer::Project, project)]));
    assert_eq!((resolved.pr_mode.value, resolved.pr_mode.from), (Some(PrMode::Ready), Layer::Project));
}

#[test]
fn a_projects_auto_merge_replaces_the_repositorys_and_is_not_folded_with_it() {
    let restrictive = only(|v| v.auto_merge = Some(AutoMerge::Never));
    let project = only(|v| v.auto_merge = Some(AutoMerge::Always));
    let resolved = resolve(&layers(&[(Layer::Repository, restrictive), (Layer::Project, project)]));
    assert_eq!((resolved.auto_merge.value, resolved.auto_merge.from), (Some(AutoMerge::Always), Layer::Project));
}

#[test]
fn a_repository_that_says_never_beats_kit_and_one_that_says_nothing_does_not() {
    let kit = only(|v| v.auto_merge = Some(AutoMerge::Always));
    let said = resolve(&layers(&[(Layer::Kit, kit.clone()), (Layer::Repository, only(|v| v.auto_merge = Some(AutoMerge::Never)))]));
    assert_eq!((said.auto_merge.value, said.auto_merge.from), (Some(AutoMerge::Never), Layer::Repository));
    let silent = resolve(&layers(&[(Layer::Kit, kit), (Layer::Repository, Values::default())]));
    assert_eq!((silent.auto_merge.value, silent.auto_merge.from), (Some(AutoMerge::Always), Layer::Kit));
}

#[test]
fn autonomy_is_read_for_each_kind_from_the_layers_it_already_has() {
    let kit = AutonomyDefaults::new().setting(ActKind::TrackerWrite, Autonomy::Acts).setting(ActKind::ForgeWrite, Autonomy::Acts);
    let project = AutonomyDefaults::new().setting(ActKind::ForgeWrite, Autonomy::Asks).setting(ActKind::Draft, Autonomy::Off);
    let repository = AutonomyDefaults::new().setting(ActKind::Draft, Autonomy::Asks);
    let mut all = layers(&[]);
    all.autonomy = AutonomyLayers { kit, project, repository };
    let resolved = resolve(&all);
    assert_eq!(resolved.autonomy.len(), ActKind::ALL.len(), "every kind of act is answered");
    let of = |kind: ActKind| resolved.autonomy.iter().find(|one| one.kind == kind).map(|one| (one.value, one.from)).expect("answered");
    assert_eq!(of(ActKind::TrackerWrite), (Autonomy::Acts, Layer::Kit));
    assert_eq!(of(ActKind::ForgeWrite), (Autonomy::Asks, Layer::Project));
    assert_eq!(of(ActKind::Draft), (Autonomy::Asks, Layer::Repository), "a repository's piece is over its Project's, as pieces always were");
    assert_eq!(of(ActKind::StartJob), (ActKind::StartJob.default_autonomy(), Layer::Default));
}

#[test]
fn reviews_read_a_kind_at_a_time_and_a_kind_left_out_is_not_set() {
    let read = values_of("values:\n  reviews:\n    plans: review_and_approve\n    walks: review\n").reviews;
    assert_eq!(read, ReviewsNamed { plans: Some(ReviewMode::ReviewAndApprove), pull_requests: None, walks: Some(WalkReview::Review) });
    assert_eq!(values_of("values:\n  pr_mode: draft\n").reviews, ReviewsNamed::default(), "nothing said is nothing set");
}

#[test]
fn reviews_round_trip_a_kind_at_a_time_and_a_block_naming_none_is_not_written() {
    let one = ReviewsNamed { plans: None, pull_requests: Some(ReviewMode::Review), walks: None };
    let text = project_text(&parse_project(Path::new("shop.yml"), &project_with("")).expect("a Project").with_values(Values { reviews: one, ..Values::default() })).expect("text");
    assert!(text.contains("pull_requests: review") && !text.contains("plans:") && !text.contains("walks:"), "only the kind set is written: {text}");
    assert_eq!(parse_project(Path::new("shop.yml"), &text).expect("reads back").values().reviews, one);
    let none = project_text(&parse_project(Path::new("shop.yml"), &project_with("")).expect("a Project").with_values(Values::default())).expect("text");
    assert!(!none.contains("reviews"), "no kind named, no block: {none}");
}

#[test]
fn a_walk_is_refused_review_and_approve_and_a_word_that_is_not_one_is_refused_for_every_kind() {
    let said = refused("values:\n  reviews:\n    walks: review_and_approve\n    plans: sometimes\n");
    for fault in ["values.reviews.walks", "values.reviews.plans"] {
        assert!(said.contains(fault), "{fault} is named in: {said}");
    }
}

#[test]
fn reviews_are_read_from_kit_and_each_kind_falls_through_on_its_own() {
    let kit = parse_kit_values(Path::new("values.yml"), "version: 1\nvalues:\n  reviews:\n    pull_requests: review\n    walks: review\n").expect("Kit's values");
    assert_eq!(kit.reviews.pull_requests, Some(ReviewMode::Review));
    let project = only(|v| v.reviews.plans = Some(ReviewMode::Review));
    let resolved = resolve(&layers(&[(Layer::Kit, kit), (Layer::Project, project)])).reviews;
    assert_eq!((resolved.plans.value, resolved.plans.from), (Some(ReviewMode::Review), Layer::Project));
    assert_eq!((resolved.pull_requests.value, resolved.pull_requests.from), (Some(ReviewMode::Review), Layer::Kit));
    assert_eq!((resolved.walks.value, resolved.walks.from), (Some(WalkReview::Review), Layer::Kit));
    assert_eq!(resolved.nearest_layer(), Layer::Project);
    let bare = resolve(&layers(&[])).reviews;
    assert_eq!(bare.all(), core_model::Reviews::default(), "no layer is Off");
    assert_eq!((bare.plans.value, bare.plans.from, bare.nearest_layer()), (None, Layer::Default, Layer::Default));
}

#[test]
fn agent_starts_reads_a_word_refuses_any_other_and_ships_at_once() {
    assert_eq!(values_of("values:\n  agent_starts: ask_me\n").agent_starts, Some(AgentStarts::AskMe));
    assert_eq!(values_of("values:\n  agent_starts: at_once\n").agent_starts, Some(AgentStarts::AtOnce));
    assert_eq!(values_of("values:\n  pr_mode: draft\n").agent_starts, None, "a block that does not name it sets none");
    assert!(refused("values:\n  agent_starts: later\n").contains("values.agent_starts"));
    let kit = parse_kit_values(Path::new("values.yml"), "version: 1\nvalues:\n  agent_starts: ask_me\n").expect("Kit reads it");
    assert_eq!(kit.agent_starts, Some(AgentStarts::AskMe));
    let resolved = resolve(&layers(&[]));
    assert_eq!((resolved.agent_starts.value, resolved.agent_starts.from), (Some(AgentStarts::AtOnce), Layer::Default));
    let nearer = resolve(&layers(&[(Layer::Kit, only(|values| values.agent_starts = Some(AgentStarts::AskMe)))]));
    assert_eq!((nearer.agent_starts.value, nearer.agent_starts.from), (Some(AgentStarts::AskMe), Layer::Kit));
}

#[test]
fn delivery_reads_four_words_refuses_any_other_and_ships_none() {
    for (word, setting) in [
        ("auto_land", DeliverySetting::AutoLand),
        ("open_pr", DeliverySetting::OpenPr),
        ("keep_local", DeliverySetting::KeepLocal),
        ("ask", DeliverySetting::Ask),
    ] {
        assert_eq!(values_of(&format!("values:\n  delivery: {word}\n")).delivery, Some(setting), "{word}");
    }
    assert_eq!(values_of("values:\n  pr_mode: draft\n").delivery, None, "a block that does not name it sets none");
    assert!(refused("values:\n  delivery: whenever\n").contains("values.delivery"));
    let kit = parse_kit_values(Path::new("values.yml"), "version: 1\nvalues:\n  delivery: open_pr\n").expect("Kit reads it");
    assert_eq!(kit.delivery, Some(DeliverySetting::OpenPr));
    let shipped = resolve(&layers(&[]));
    assert_eq!((shipped.delivery.value, shipped.delivery.from), (None, Layer::Default), "unset at every layer is the question");
}

#[test]
fn a_projects_delivery_beats_kits_and_the_answer_names_the_layer() {
    let kit = only(|values| values.delivery = Some(DeliverySetting::KeepLocal));
    let project = only(|values| values.delivery = Some(DeliverySetting::AutoLand));
    let both = resolve(&layers(&[(Layer::Kit, kit.clone()), (Layer::Project, project)]));
    assert_eq!((both.delivery.value, both.delivery.from), (Some(DeliverySetting::AutoLand), Layer::Project));
    let kit_only = resolve(&layers(&[(Layer::Kit, kit)]));
    assert_eq!((kit_only.delivery.value, kit_only.delivery.from), (Some(DeliverySetting::KeepLocal), Layer::Kit));
}

#[test]
fn a_projects_review_on_new_pr_reads_and_kit_refuses_the_key() {
    assert_eq!(values_of("values:\n  review_on_new_pr: [security, ' style ']\n").review_on_new_pr, ["security", "style"]);
    assert!(values_of("values:\n  review_on_new_pr: []\n").review_on_new_pr.is_empty());
    assert!(refused("values:\n  review_on_new_pr: security\n").contains("values.review_on_new_pr"), "a list, not a word");
    let said = parse_kit_values(Path::new("values.yml"), "version: 1\nvalues:\n  review_on_new_pr: [security]\n").expect_err("refused").to_string();
    assert!(said.contains("values.review_on_new_pr"), "{said}");
}

#[test]
fn jobs_at_once_reads_from_a_project_and_from_kit_and_the_nearest_wins_over_the_shipped_two() {
    assert_eq!(values_of("values:\n  jobs_at_once: 4\n").jobs_at_once, Some(4));
    assert_eq!(values_of("values:\n  pr_mode: draft\n").jobs_at_once, None, "a block that does not name it sets nothing");
    let kit = parse_kit_values(Path::new("values.yml"), "version: 1\nvalues:\n  jobs_at_once: 3\n").expect("Kit sets it too");
    assert_eq!(kit.jobs_at_once, Some(3));

    let shipped = resolve(&layers(&[]));
    assert_eq!((shipped.jobs_at_once.value, shipped.jobs_at_once.from), (Some(2), Layer::Default));
    let project = Values { jobs_at_once: Some(5), ..Values::default() };
    let both = resolve(&layers(&[(Layer::Kit, kit.clone()), (Layer::Project, project)]));
    assert_eq!((both.jobs_at_once.value, both.jobs_at_once.from), (Some(5), Layer::Project));
    let kit_only = resolve(&layers(&[(Layer::Kit, kit)]));
    assert_eq!((kit_only.jobs_at_once.value, kit_only.jobs_at_once.from), (Some(3), Layer::Kit));
}

#[test]
fn jobs_at_once_outside_one_to_eight_or_not_a_number_is_refused_with_its_key() {
    for bad in ["0", "9", "-1", "many", "[2]"] {
        let said = refused(&format!("values:\n  jobs_at_once: {bad}\n"));
        assert!(said.contains("values.jobs_at_once"), "{bad}: {said}");
    }
}

#[test]
fn preview_and_versions_read_write_back_and_resolve_project_over_kit_over_the_shipped_word() {
    let project = values_of("values:\n  preview: true\n  versions: 3\n");
    assert_eq!((project.preview, project.versions), (Some(true), Some(3)));
    let none = values_of("values:\n  pr_mode: draft\n");
    assert_eq!((none.preview, none.versions), (None, None), "a block that does not name them sets nothing");
    let kit = parse_kit_values(Path::new("values.yml"), "version: 1\nvalues:\n  preview: false\n  versions: 2\n").expect("Kit sets them too");
    assert_eq!((kit.preview, kit.versions), (Some(false), Some(2)));

    let written = project_text(&parse_project(Path::new("shop.yml"), &project_with("")).expect("a Project").with_values(project.clone())).expect("text");
    assert_eq!(parse_project(Path::new("shop.yml"), &written).expect("what was written reads").values(), &project);
    let kit_text = kit_values_text(&kit).expect("Kit's text");
    assert_eq!(parse_kit_values(Path::new("values.yml"), &kit_text).expect("reads back"), kit);

    let shipped = resolve(&layers(&[]));
    assert_eq!((shipped.preview.value, shipped.preview.from), (Some(false), Layer::Default));
    assert_eq!((shipped.versions.value, shipped.versions.from), (Some(1), Layer::Default));
    let both = resolve(&layers(&[(Layer::Kit, kit.clone()), (Layer::Project, project)]));
    assert_eq!((both.preview.value, both.preview.from), (Some(true), Layer::Project));
    assert_eq!((both.versions.value, both.versions.from), (Some(3), Layer::Project));
    let kit_only = resolve(&layers(&[(Layer::Kit, kit)]));
    assert_eq!((kit_only.preview.value, kit_only.preview.from), (Some(false), Layer::Kit));
    assert_eq!((kit_only.versions.value, kit_only.versions.from), (Some(2), Layer::Kit));
}

#[test]
fn versions_outside_one_to_six_and_a_preview_that_is_not_true_or_false_are_refused_with_their_key() {
    for bad in ["0", "7", "9", "-1", "many", "[2]"] {
        let said = refused(&format!("values:\n  versions: {bad}\n"));
        assert!(said.contains("values.versions"), "{bad}: {said}");
    }
    for bad in ["sometimes", "1", "[true]"] {
        let said = refused(&format!("values:\n  preview: {bad}\n"));
        assert!(said.contains("values.preview"), "{bad}: {said}");
    }
}

#[test]
fn a_projects_places_are_written_and_read_back_with_an_id_the_build_does_not_know_and_an_empty_order_is_kept() {
    use core_model::Places;
    let round = |places: Places| {
        let values = Values { look: Look { places: Some(places), ..Look::default() }, ..Values::default() };
        let project = parse_project(Path::new("shop.yml"), &project_with("")).expect("a Project").with_values(values);
        let written = project_text(&project).expect("text");
        parse_project(Path::new("shop.yml"), &written).expect("what was written reads").values().look.places.clone()
    };
    let places = Places { order: vec!["needs".into(), "jobs".into(), "later-place".into(), "walks".into()], first: Some("needs".into()) };
    assert_eq!(round(places.clone()), Some(places), "every id as written, in order, and the first page");
    let unfirst = Places { order: vec!["jobs".into()], first: None };
    assert_eq!(round(unfirst.clone()), Some(unfirst), "no first page is none");
    assert_eq!(round(Places::default()), Some(Places::default()), "a window with no place is kept, not none");

    let read = values_of("values:\n  look:\n    places: { order: [needs, jobs, walks], first: needs }\n").look.places;
    assert_eq!(read, Some(Places { order: vec!["needs".into(), "jobs".into(), "walks".into()], first: Some("needs".into()) }));
    assert_eq!(values_of("values:\n  look:\n    places: { order: [] }\n").look.places, Some(Places::default()), "an empty list is not a refusal");
    assert_eq!(values_of("values:\n  look:\n    density: roomy\n").look.places, None, "one that wrote none has none");
}

#[test]
fn a_place_with_an_empty_id_or_a_key_the_window_has_no_word_for_is_refused_with_its_key() {
    let said = refused("values:\n  look:\n    places: { order: [needs, ''], first: '' }\n");
    assert!(said.contains("values.look.places.order[1]") && said.contains("values.look.places.first"), "{said}");
    let said = refused("values:\n  look:\n    places: { order: [needs], hidden: [jobs] }\n");
    assert!(said.contains("values.look.places.hidden"), "{said}");
}

#[test]
fn a_boards_blocks_are_written_and_read_back_with_a_kind_the_build_does_not_know_and_an_empty_board_is_kept() {
    use core_model::{Board, BoardBlock};
    let block = |kind: &str, x: u8, view: &str| BoardBlock { kind: kind.into(), x, y: 1, w: 3, h: 2, view: view.into() };
    let round = |board: Board| {
        let values = Values { look: Look { board: Some(board), ..Look::default() }, ..Values::default() };
        let project = parse_project(Path::new("shop.yml"), &project_with("")).expect("a Project").with_values(values);
        let written = project_text(&project).expect("text");
        parse_project(Path::new("shop.yml"), &written).expect("what was written reads").values().look.board.clone()
    };
    let board = Board { blocks: vec![block("needs", 0, "list"), block("errors", 3, "kanban")] };
    assert_eq!(round(board.clone()), Some(board), "every block, its kind and view as written, in order");
    assert_eq!(round(Board::default()), Some(Board::default()), "no block drawn is a board, not none");
    assert_eq!(values_of("values:\n  look:\n    density: roomy\n").look.board, None, "one that wrote none has none");
}

fn recipes() -> Vec<core_model::MetricRecipe> {
    use core_model::{MetricCall, MetricCredential, MetricRecipe};
    let credential = || MetricCredential { name: "sentry".into(), how: "A Sentry auth token with read access".into(), url: Some("https://sentry.io/settings/auth-tokens/".into()) };
    vec![
        MetricRecipe {
            id: "errors".into(),
            title: "Errors".into(),
            call: MetricCall::Http {
                method: "GET".into(),
                url: "https://sentry.io/api/0/projects/acme/shop/issues/".into(),
                headers: vec![("Authorization".into(), "Bearer {credential}".into()), ("Accept".into(), "application/json".into())],
                body: None,
            },
            map: "{rows: [{label: \"open\", value: length}]}".into(),
            every_secs: Some(120),
            credential: Some(credential()),
        },
        MetricRecipe {
            id: "queue".into(),
            title: "Queue".into(),
            call: MetricCall::Mcp {
                server: vec!["npx".into(), "-y".into(), "@example/mcp".into()],
                env: vec![("TOKEN".into(), "{credential}".into())],
                tool: "depth".into(),
                arguments: "{\"queue\": \"main\"}".into(),
            },
            map: ".".into(),
            every_secs: None,
            credential: Some(credential()),
        },
        MetricRecipe {
            id: "uptime".into(),
            title: "Uptime".into(),
            call: MetricCall::Cli { argv: vec!["/bin/echo".into(), "{\"rows\":[]}".into()], env: vec![("TOK".into(), "{credential}".into())] },
            map: ".".into(),
            every_secs: None,
            credential: Some(credential()),
        },
    ]
}

#[test]
fn a_projects_metric_recipes_are_written_and_read_back_in_order_beside_the_board() {
    use core_model::{Board, BoardBlock};
    let board = Board { blocks: vec![BoardBlock { kind: "metric:errors".into(), x: 0, y: 0, w: 3, h: 2, view: "list".into() }] };
    let values = Values { look: Look { board: Some(board.clone()), metrics: recipes(), ..Look::default() }, ..Values::default() };
    let project = parse_project(Path::new("shop.yml"), &project_with("")).expect("a Project").with_values(values);
    let written = project_text(&project).expect("text");
    assert!(written.contains("metrics:"), "{written}");
    let read = parse_project(Path::new("shop.yml"), &written).expect("what was written reads").values().look.clone();
    assert_eq!(read.metrics, recipes(), "every recipe, each call's keys and the order written");
    assert_eq!(read.board, Some(board), "the board is kept beside them");
    assert!(values_of("values:\n  look:\n    density: roomy\n").look.metrics.is_empty(), "a file that wrote none has none");
    assert!(values_of("values:\n  look:\n    metrics: []\n").look.metrics.is_empty(), "an empty list is none");
}

#[test]
fn a_metric_recipe_that_does_not_read_is_refused_with_its_key() {
    let bad = |recipe: &str| refused(&format!("values:\n  look:\n    metrics:\n{recipe}"));
    let said = bad("      - id: errors\n        title: Errors\n        map: .\n        call: {transport: grpc}\n");
    assert!(said.contains("values.look.metrics[0].call.transport"), "{said}");
    let said = bad("      - id: errors\n        title: Errors\n        call: {transport: cli, argv: [a]}\n");
    assert!(said.contains("values.look.metrics[0].map"), "{said}");
    let twice = "      - {id: a, title: A, map: ., call: {transport: cli, argv: [a]}}\n";
    assert!(bad(&format!("{twice}{twice}")).contains("values.look.metrics[1].id"), "an id is the project's own");
}
