//! A WorkflowDef: the file as a whole, and the fixtures its parts are read
//! from.
//!
//! **What is asked here needs more than one step** — the worked example's
//! shape, two steps sharing an id, a structure the wiring contradicts, a
//! `steps: []`. [`step`] holds what one step's keys mean, [`mechanical`] the
//! deterministic tier, and [`resolving`] the cross-file check that is the point
//! of this milestone step: a definition met with a Manifest.

mod editing;
mod ends;
mod gate;
mod gated;
mod mechanical;
mod panel;
mod places;
mod plan;
mod resolving;
mod runs_at;
mod tabs;
mod step;
mod width;

use core_model::{AdvanceGate, EvidenceType};

use crate::error::{Fault, LoadError};
use crate::manifest::Manifest;
use crate::tests::{fault_at, named, refusals, refused, roster};
use crate::workflow::{MechanicalCheck, Step, WorkflowDef};

/// The `bug` workflow as the milestone step writes it, verbatim.
const BUG: &str = r#"
version: 1
workflow_id: bug
name: bug
steps:
  - id: plan
    label: Plan the change
    evidence: {submitted: {type: facts_note}}
    delivers: false
    advance_gate: auto
  - id: implement
    label: Implement
    evidence: {submitted: {type: diff}}
    mechanical_checks:
      - { type: manifest_check, check: build, expect_exit_code: 0 }
      - { type: manifest_check, check: test, expect_exit_code: 0 }
      - { type: diff_nonempty }
    delivers: false
    advance_gate: auto
  - id: handoff
    label: Summarise
    evidence: {submitted: {type: facts_note}}
    delivers: true
    advance_gate: auto
"#;

const MANIFEST: &str = r#"
version: 1
id: armada
checks:
  build:
    run: cargo build --workspace
  test:
    run: cargo nextest run --workspace
commands:
  fmt:
    run: cargo fmt --all
"#;

fn parse(text: &str) -> Result<WorkflowDef, LoadError> {
    WorkflowDef::parse(&named("workflows/bug.yml"), text, &roster())
}

fn manifest() -> Manifest {
    Manifest::parse(&named("armada.yml"), MANIFEST).expect("the fixture manifest")
}

/// `BUG` with one step's body replaced, so a test changes one thing.
fn bug_with(extra: &str) -> Result<WorkflowDef, LoadError> {
    parse(&format!("{BUG}{extra}"))
}

#[test]
fn the_worked_example_loads() {
    let def = parse(BUG).expect("the worked example");
    assert_eq!(def.name(), "bug");
    assert_eq!(def.version(), 1);
    assert_eq!(def.steps().len(), 3);

    let plan = &def.steps()[0];
    assert_eq!(plan.id().as_str(), "plan");
    assert_eq!(plan.label(), "Plan the change");
    assert_eq!(plan.evidence_type(), Some(EvidenceType::FactsNote));
    assert_eq!(plan.advance_gate(), AdvanceGate::Auto);
}

/// **A workflow says which of its steps sends the work out, and every step
/// answers.** The last step of Bug is the one that does, and the two before it
/// say so rather than staying silent — an absent key has two readings and the
/// step reader refuses it for that reason.
#[test]
fn one_step_sends_the_work_out_and_the_others_say_they_do_not() {
    let def = parse(BUG).expect("the worked example");
    let sends: Vec<bool> = def.steps().iter().map(Step::delivers).collect();
    assert_eq!(sends, [false, false, true]);
}

/// **A workflow delivers once, or not at all.** Two steps sending the same
/// branch out would open two pull requests over one change, with nothing saying
/// which one the person at the gate is answering about. Reported on the second
/// and naming the first, because the fix is to look at both.
#[test]
fn a_second_step_that_sends_the_work_out_is_refused() {
    let refused = refusals(bug_with(
        "  - id: publish
    label: Publish
    delivers: true
    advance_gate: auto
",
    ));
    assert_eq!(
        fault_at(&refused, "steps[3].delivers"),
        &Fault::TwoDeliveringSteps { first_at: 2 }
    );
}

/// **`draft_pr` is the delivering step's to carry.** A step that sends nothing
/// out has no pull request for it to be about, so it is refused where written.
#[test]
fn draft_pr_is_carried_by_the_delivering_step_and_refused_on_any_other() {
    let drafted = BUG.replace(
        "    evidence: {submitted: {type: facts_note}}\n    delivers: true\n",
        "    evidence: {submitted: {type: facts_note}}\n    delivers: true\n    draft_pr: true\n",
    );
    let def = parse(&drafted).expect("the delivering step may say it");
    let says: Vec<Option<core_model::PrMode>> = def.steps().iter().map(Step::draft_pr).collect();
    assert_eq!(says, [None, None, Some(core_model::PrMode::Draft)]);

    let elsewhere = BUG.replacen(
        "    delivers: false\n",
        "    delivers: false\n    draft_pr: false\n",
        1,
    );
    let refused = refusals(parse(&elsewhere));
    assert_eq!(
        fault_at(&refused, "steps[0].draft_pr"),
        &Fault::DraftsNothing
    );

    let not_a_flag = BUG.replace(
        "    evidence: {submitted: {type: facts_note}}\n    delivers: true\n",
        "    evidence: {submitted: {type: facts_note}}\n    delivers: true\n    draft_pr: sometimes\n",
    );
    assert!(parse(&not_a_flag).is_err());
}

/// And a workflow where no step declares it is legal, which is the whole point
/// of the key: four of the nine shipped definitions produce something that is
/// read rather than merged, and until this they had no way to say so.
#[test]
fn a_workflow_where_no_step_sends_the_work_out_loads() {
    let def = parse(&BUG.replace("delivers: true", "delivers: false"))
        .expect("a workflow that delivers nothing is a workflow");
    assert!(def.steps().iter().all(|step| !step.delivers()));
}

#[test]
fn order_is_the_semantics_and_there_is_no_field_for_it() {
    let def = parse(BUG).expect("the worked example");
    let ids: Vec<&str> = def.steps().iter().map(|s| s.id().as_str()).collect();
    assert_eq!(ids, ["plan", "implement", "handoff"]);
}

#[test]
fn a_step_with_no_mechanical_checks_is_the_common_case() {
    // Two of three steps carry none. The field is optional and its absence is
    // an empty list, never a refusal.
    let def = parse(BUG).expect("the worked example");
    let gated: Vec<usize> = def
        .steps()
        .iter()
        .map(|s| s.mechanical_checks().len())
        .collect();
    assert_eq!(gated, [0, 3, 0]);
}

#[test]
fn implement_carries_the_test_check_too_because_a_separate_verify_step_said_nothing_more() {
    // Fleet runs a Check after the Drone reports its diff, never the Drone
    // itself, so a step blocked until build and test both pass needs no
    // second step to say so again.
    let def = parse(BUG).expect("the worked example");
    assert_eq!(
        def.steps()[1].mechanical_checks(),
        [
            MechanicalCheck::ManifestCheck {
                check: "build".to_string(),
                expect_exit_code: Some(0),
            },
            MechanicalCheck::ManifestCheck {
                check: "test".to_string(),
                expect_exit_code: Some(0),
            },
            MechanicalCheck::DiffNonempty,
        ]
    );
}

#[test]
fn two_steps_with_one_id_are_refused_and_the_first_is_named() {
    let refused = refusals(bug_with(
        "  - id: plan\n    label: Plan again\n    delivers: false\n    advance_gate: auto\n",
    ));
    assert_eq!(
        fault_at(&refused, "steps[3].id"),
        &Fault::DuplicateStepId { first_at: 0 }
    );
}

/// `structure` is not a key any more: a back edge is `verdict_routing` and
/// nothing else, so a file still writing it is refused like any unknown key.
#[test]
fn a_structure_key_is_refused_as_one_the_schema_does_not_have() {
    let refused = refusals(parse(
        "version: 1\nworkflow_id: fixture\nname: fixture\nstructure: linear\nsteps:\n  - id: draft\n    label: Draft\n    delivers: false\n    advance_gate: auto\n",
    ));
    assert!(
        refused.iter().any(|one| one.key == "structure"),
        "{refused:?}"
    );
}

#[test]
fn verdict_routing_on_any_step_is_the_back_edge_and_needs_no_label() {
    let def = bug_with(
        "  - id: review\n    label: Review\n    delivers: false\n    advance_gate: auto\n    verdict_routing:\n      request_changes: implement\n",
    )
    .expect("a routing edge to an earlier step");
    assert_eq!(def.steps()[3].verdict_routing().len(), 1);
}

#[test]
fn an_empty_steps_list_is_refused() {
    let refused = refusals(parse(
        "version: 1\nworkflow_id: fixture\nname: bug\nsteps: []\n",
    ));
    assert_eq!(fault_at(&refused, "steps"), &Fault::Empty);
    assert!(!refused_names_a_step(&refused));
}

fn refused_names_a_step(refusals: &[crate::error::Refusal]) -> bool {
    refused(refusals, "steps[0]")
}

/// **A definition that says nothing about what it is for loads as it did.**
/// Eight of the nine shipped definitions declare none, and every one written
/// before the key existed is that.
#[test]
fn a_definition_that_says_nothing_about_what_it_is_for_loads() {
    let def = parse(BUG).expect("the worked example declares none");
    assert_eq!(def.for_requests(), None);
}

/// And one that does is read back in the words it was written in.
#[test]
fn a_definition_may_say_what_requests_it_is_for() {
    let def = parse(&BUG.replace(
        "name: bug\n",
        "name: bug\nfor_requests: Something that used to work and has stopped\n",
    ))
    .expect("the key is optional and legal");
    assert_eq!(
        def.for_requests(),
        Some("Something that used to work and has stopped")
    );
}

/// Present and blank is a key started and not finished, and is refused rather
/// than read as a definition declaring nothing.
#[test]
fn a_blank_account_of_what_it_is_for_is_refused() {
    let refused = refusals(parse(
        &BUG.replace("name: bug\n", "name: bug\nfor_requests: \"  \"\n"),
    ));
    assert_eq!(fault_at(&refused, "for_requests"), &Fault::Empty);
}

/// Carried through resolution, because the proposer reads the resolved copy.
#[test]
fn what_it_is_for_survives_resolution() {
    let def = parse(&BUG.replace("name: bug\n", "name: bug\nfor_requests: A regression\n"))
        .expect("the key is legal");
    let resolved = crate::ResolvedWorkflow::resolve(&def, &manifest()).expect("it resolves");
    assert_eq!(resolved.for_requests(), Some("A regression"));
}

/// **A workflow declaring no `lands` reads it off `delivers`**: a delivering
/// step lands a pull request, and none lands a document.
#[test]
fn a_workflow_that_declares_no_landing_reads_it_off_delivers() {
    let def = parse(BUG).expect("the worked example declares none");
    assert_eq!(def.lands(), core_model::Lands::PullRequest);
    let silent = parse(&BUG.replace("delivers: true", "delivers: false"))
        .expect("a workflow may deliver nothing");
    assert_eq!(silent.lands(), core_model::Lands::Document);
}

/// A declared landing wins over the fallback, and survives resolution, which
/// is the copy Fleet serves.
#[test]
fn a_declared_landing_is_read_and_survives_resolution() {
    let def = parse(&BUG.replace("name: bug\n", "name: bug\nlands: spike\n"))
        .expect("spike is a landing");
    assert_eq!(def.lands(), core_model::Lands::Spike);
    let resolved = crate::ResolvedWorkflow::resolve(&def, &manifest()).expect("it resolves");
    assert_eq!(resolved.lands(), core_model::Lands::Spike);
}

/// **A workflow that says nothing of orchestrating does not**, and one that
/// declares `orchestrates: true` keeps it through resolution, the copy Fleet
/// serves.
#[test]
fn orchestrates_is_absent_false_and_survives_resolution() {
    assert!(!parse(BUG).expect("the worked example declares none").orchestrates());
    let def = parse(&BUG.replace("name: bug\n", "name: bug\norchestrates: true\n")).expect("the key is legal");
    assert!(def.orchestrates());
    let resolved = crate::ResolvedWorkflow::resolve(&def, &manifest()).expect("it resolves");
    assert!(resolved.orchestrates());
}

/// A word outside the four is refused at its key, never drawn as the
/// fallback would draw it.
#[test]
fn a_landing_outside_the_four_is_refused() {
    let refused = refusals(parse(&BUG.replace("name: bug\n", "name: bug\nlands: mod\n")));
    assert!(
        matches!(
            fault_at(&refused, "lands"),
            Fault::NotInTheSchema { value, .. } if value == "mod"
        ),
        "{refused:?}"
    );
}

/// **A suggestion may rewrite one step's words and nothing else**, and this is how Fleet holds a
/// draft to that: every other field of every step, and the definition's own, must read the same.
#[test]
fn a_definition_differs_only_in_the_words_of_a_step_when_nothing_else_moved() {
    let before = parse(BUG).expect("the fixture");
    let reworded = parse(&BUG.replace("label: Implement", "label: Implement\n    instructions: \"Say what you changed.\"")).unwrap();
    assert!(before.differs_only_in_words_of(&reworded, "implement"));
    assert!(before.differs_only_in_words_of(&before, "implement"), "no change at all is within it");
    assert!(!before.differs_only_in_words_of(&reworded, "plan"), "the words moved in another step");
    assert!(!before.differs_only_in_words_of(&reworded, "no-such-step"));

    let relabelled = parse(&BUG.replace("label: Implement", "label: Build it")).unwrap();
    assert!(!before.differs_only_in_words_of(&relabelled, "implement"), "a label is not the words");
    let regated = parse(&BUG.replace("delivers: true", "delivers: false")).unwrap();
    assert!(!before.differs_only_in_words_of(&regated, "implement"), "a flag is not the words");
    let renamed = parse(&BUG.replace("name: bug", "name: other")).unwrap();
    assert!(!before.differs_only_in_words_of(&renamed, "implement"), "nor is the definition's own name");
}
