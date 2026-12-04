//! A lifecycle rule piece file: what it reads to, and what it is refused for.

use std::path::Path;

use core_model::rule::{
    Act, Among, Autonomy, Condition, ForgeWrite, Gate, JobCondition, JobEvent, Narrowing, OnFailure, Quantity, Retries, ReviewToolPick,
    ReviewTrigger,
    Rule, Target, Then, TrackerWrite, When, Words,
};
use core_model::{LifecycleId, LifecycleScope, ScopeId, StateId, StepId};

use crate::{parse_rule, RuleError};

fn parsed(text: &str) -> Rule {
    parse_rule(Path::new("rule.yml"), text).expect("a rule that loads")
}

fn said(text: &str) -> String {
    parse_rule(Path::new("rule.yml"), text).expect_err("a rule that does not load").to_string()
}

fn lc(written: &str) -> LifecycleId {
    LifecycleId::new(written).expect("a lifecycle id")
}

fn state(written: &str) -> StateId {
    StateId::new(written).expect("a state id")
}

fn words(written: &str) -> Words {
    Words::new(written).expect("words")
}

const MOVES_TICKETS: &str = "version: 1
rule_id: plan_moves_tickets
name: Move the tickets when planning starts
scope: my-store
when: { step_starts: plan }
if:
  - any: { held: ticket, in: todo }
do:
  - tracker_write: { move: in_progress, on: { held: ticket, in: todo } }
autonomy: acts
on_failure: { retries: 3, then: tell_agent }
";

#[test]
fn a_file_reads_to_the_rule_it_says() {
    let rule = parsed(MOVES_TICKETS);
    assert_eq!(rule.id().as_str(), "plan_moves_tickets");
    assert_eq!(rule.scope(), &LifecycleScope::Within(ScopeId::new("my-store").expect("a scope")));
    assert_eq!(rule.when(), &When::StepStarts(StepId::new("plan")));
    assert_eq!(
        rule.conditions(),
        [Condition::Instances {
            among: Among::Held(lc("ticket")),
            quantity: Quantity::Any,
            in_state: state("todo"),
        }]
    );
    assert_eq!(
        rule.does(),
        [Act::Tracker {
            write: TrackerWrite::Move { to: state("in_progress") },
            target: Target::held(lc("ticket")).standing_in(state("todo")),
        }]
    );
    assert_eq!(rule.autonomy(), Some(Autonomy::Acts));
    assert_eq!(rule.on_failure(), OnFailure { retries: Retries::new(3).expect("under the cap"), then: Then::TellAgent });
}

#[test]
fn only_what_a_rule_needs_has_to_be_written() {
    let rule = parsed("version: 1\nrule_id: nudge\nname: Nudge\nwhen: { job: landed }\ndo:\n  - tell_agent: { wake: true }\n");
    assert_eq!(rule.scope(), &LifecycleScope::Everywhere);
    assert_eq!(rule.when(), &When::Job(JobEvent::Landed));
    assert!(rule.conditions().is_empty());
    assert_eq!((rule.autonomy(), rule.on_failure()), (None, OnFailure::default()));
}

#[test]
fn every_moment_condition_and_kind_of_act_is_a_key_a_file_can_write() {
    let rule = parsed(
        "version: 1
rule_id: everything
name: Everything
when: { enters: { lifecycle: pr, state: approved } }
if:
  - every: { linked_from: ticket, in: in_review }
  - no: { linking_to: job, in: running }
  - any: { entered: true, in: approved }
  - job: { workflow: feature }
  - job: { step: build }
  - job: { pull_request_opened: true }
do:
  - tracker_write: { assign: alice, on: { entered: true } }
  - tracker_write: { close: true, on: { linked_from: ticket } }
  - forge_write: { request_reviewers: [alice, bob], on: { entered: true } }
  - forge_write: { auto_merge: true, on: { entered: true } }
  - draft: { template: 'Ready for {pr}', on: { entered: true } }
  - start_job: { prompt: Look at the deploy, workflow: bug }
  - start_watch: { recipe: deploy-health, values: { sha: abc } }
  - tell_agent: { message: Approved }
  - run_command: { command: lint }
  - run_agent: { skill: review }
  - run_agent: { drone: Summarise the review }
",
    );
    assert_eq!(rule.when(), &When::Enters { lifecycle: lc("pr"), state: state("approved") });
    assert_eq!(rule.conditions().len(), 6);
    assert_eq!(rule.conditions()[3], Condition::Job(JobCondition::Workflow(words("feature"))));
    assert_eq!(rule.conditions()[5], Condition::Job(JobCondition::PullRequestOpened));
    let kinds: Vec<&str> = rule.does().iter().map(|act| act.kind().as_wire()).collect();
    assert_eq!(
        kinds,
        [
            "tracker_write",
            "tracker_write",
            "forge_write",
            "forge_write",
            "draft",
            "start_job",
            "start_watch",
            "tell_agent",
            "run_command",
            "run_agent",
            "run_agent"
        ]
    );
    assert_eq!(
        rule.does()[2],
        Act::Forge {
            write: ForgeWrite::RequestReviewers { from: vec![words("alice"), words("bob")] },
            target: Target::entered(),
        }
    );
}

#[test]
fn a_gate_closing_is_a_moment_a_file_can_name_and_a_word_that_is_no_gate_is_refused() {
    let file = |gate: &str| format!("version: 1\nrule_id: on_gate\nname: On gate\nwhen: {{ gate_closes: {gate} }}\ndo:\n  - tell_agent: {{ wake: true }}\n");
    for gate in Gate::ALL {
        assert_eq!(parsed(&file(gate.as_wire())).when(), &When::GateCloses(*gate));
    }
    let said = said(&file("none"));
    assert!(said.contains("`when.gate_closes`"), "{said}");
    for gate in Gate::ALL {
        assert!(said.contains(gate.as_wire()), "the list names {}: {said}", gate.as_wire());
    }
}

#[test]
fn a_condition_fleet_cannot_test_is_refused_and_the_file_names_the_ones_it_can() {
    let said = said(
        "version: 1
rule_id: stale
name: Stale
when: { step_starts: plan }
if:
  - ticket_age_over: 3d
  - every: { held: ticket, in: todo, assignee: me }
  - job: { agent_said_so: true }
do:
  - tracker_write: { close: true, on: { held: ticket } }
",
    );
    for expected in [
        "`if[0].ticket_age_over` is not a key Armada reads",
        "`if[0]` wanted one of `every`, `any`, `no` or `job` and holds none of them",
        "`if[1].every.assignee` is not a key Armada reads",
        "`if[2].job.agent_said_so` is not a key Armada reads",
    ] {
        assert!(said.contains(expected), "{expected:?} is not in:\n{said}");
    }
}

#[test]
fn a_file_is_refused_for_every_key_that_is_wrong_and_names_each() {
    let said = said(
        "version: 2
rule_id: 'move ticket'
name: Move
when: { step_starts: plan, job: landed }
do:
  - tracker_write: { move: in_progress }
  - tracker_write: { close: true, move: in_progress, on: { held: ticket } }
  - forge_write: { merge: false, on: { held: pr } }
  - tweet: { text: hi }
  - run_agent: { skill: review, drone: summarise }
autonomy: sometimes
on_failure: { retries: 9, then: shrug }
",
    );
    for expected in [
        "`version` is `2`",
        "`rule_id` wanted an id",
        "`when` wanted one of `step_starts`, `step_ends`, `gate_closes`, `job` or `enters` and holds more than one",
        "`do[0].tracker_write.on` is required",
        "`do[1].tracker_write` wanted one of `assign`, `move` or `close` and holds more than one",
        "`do[2].forge_write.merge` wanted true, or leave the key out and holds false",
        "`do[3].tweet` is not a key Armada reads",
        "`do[4].run_agent` wanted one of `skill` or `drone` and holds more than one",
        "`autonomy` is `sometimes`",
        "`on_failure.retries` wanted a number of retries, five or fewer",
        "`on_failure.then` is `shrug`",
    ] {
        assert!(said.contains(expected), "{expected:?} is not in:\n{said}");
    }
}

#[test]
fn a_file_missing_its_keys_says_which() {
    let said = said("version: 1\nname: Thing\n");
    for expected in ["`rule_id` is required", "`when` is required", "`do` is required"] {
        assert!(said.contains(expected), "{expected:?} is not in:\n{said}");
    }
    assert!(self::said("states: [").contains("is not YAML"));
    assert!(self::said("version: 1\nrule_id: a\nname: A\nwhen: { job: ended }\ndo: []\n").contains("`do` is empty"));
}

#[test]
fn keys_that_are_right_but_make_a_rule_that_is_not_come_back_as_the_rules_own_refusal() {
    // The instance that entered is only there for a rule about an instance entering a state.
    let said = said(
        "version: 1\nrule_id: odd\nname: Odd\nwhen: { step_ends: build }\ndo:\n  - tracker_write: { close: true, on: { entered: true } }\n",
    );
    assert!(matches!(
        parse_rule(
            Path::new("rule.yml"),
            "version: 1\nrule_id: odd\nname: Odd\nwhen: { step_ends: build }\ndo:\n  - tracker_write: { close: true, on: { entered: true } }\n"
        ),
        Err(RuleError::Malformed { .. })
    ));
    assert!(said.starts_with("rule.yml speaks of the instance that entered a state"), "{said}");
}

const REVIEW_RULE: &str = "version: 1
rule_id: review
name: Review
when: { job: pull_request_opened }
do:
  - run_review_tools:
      tools:
        - risks
        - { id: adversarial, only: { workflow: [feature], files: ['src/billing/**'], feature: [billing] } }
        - { id: simplify, only: { files: ['**/*.rs'] } }
";

#[test]
fn a_rule_runs_review_tools_each_bare_or_narrowed() {
    let rule = parsed(REVIEW_RULE);
    let pick = |id: &str, only: Narrowing| ReviewToolPick::new(words(id), only);
    assert_eq!(
        rule.does(),
        [Act::RunReviewTools {
            tools: vec![
                pick("risks", Narrowing::default()),
                pick(
                    "adversarial",
                    Narrowing { workflows: vec![words("feature")], paths: vec![words("src/billing/**")], features: vec![words("billing")] }
                ),
                pick("simplify", Narrowing { paths: vec![words("**/*.rs")], ..Narrowing::default() }),
            ],
            cap_cents: None,
        }]
    );
    assert_eq!(rule.does()[0].kind().as_wire(), "run_review_tools");
}

#[test]
fn a_review_tool_says_when_it_runs_whether_it_blocks_and_the_act_its_cap() {
    let rule = parsed(
        "version: 1
rule_id: review
name: Review
when: { job: pull_request_opened }
do:
  - run_review_tools:
      cap_cents: 400
      tools:
        - risks
        - { id: adversarial, on: [opened, push, push], blocking: true, only: { files: ['src/billing/**'] } }
        - { id: by-hand, on: [] }
        - { id: at-ready, on: [ready], blocking: false }
        - { id: offered, on: [opened, others] }
",
    );
    let Act::RunReviewTools { tools, cap_cents } = &rule.does()[0] else { panic!("not run_review_tools: {:?}", rule.does()) };
    assert_eq!(*cap_cents, Some(400));
    let read: Vec<(&str, Vec<ReviewTrigger>, bool)> = tools.iter().map(|one| (one.id.as_str(), one.on.clone(), one.blocking)).collect();
    let wanted: Vec<(&str, Vec<ReviewTrigger>, bool)> = vec![
        ("risks", vec![ReviewTrigger::Opened], false),
        ("adversarial", vec![ReviewTrigger::Opened, ReviewTrigger::Push], true),
        ("by-hand", Vec::new(), false),
        ("at-ready", vec![ReviewTrigger::Ready], false),
        ("offered", vec![ReviewTrigger::Opened, ReviewTrigger::Others], false),
    ];
    assert_eq!(read, wanted);
    assert_eq!(tools[1].only.paths, vec![words("src/billing/**")]);
}

#[test]
fn a_review_rule_saved_before_triggers_reads_at_opened_advisory_and_uncapped() {
    let rule = parsed(REVIEW_RULE);
    let Act::RunReviewTools { tools, cap_cents } = &rule.does()[0] else { panic!("not run_review_tools") };
    assert_eq!(*cap_cents, None);
    assert!(tools.iter().all(|one| one.on == [ReviewTrigger::Opened] && !one.blocking && !one.off), "{tools:?}");
}

#[test]
fn a_review_tool_switched_off_keeps_its_settings() {
    let rule = parsed(
        "version: 1
rule_id: review
name: Review
when: { job: pull_request_opened }
do:
  - run_review_tools:
      tools:
        - risks
        - { id: sql, on: [push], blocking: true, off: true, only: { files: ['src/db/**'] } }
        - { id: api, off: false }
",
    );
    let Act::RunReviewTools { tools, .. } = &rule.does()[0] else { panic!("not run_review_tools") };
    let read: Vec<(&str, bool)> = tools.iter().map(|one| (one.id.as_str(), one.off)).collect();
    assert_eq!(read, vec![("risks", false), ("sql", true), ("api", false)]);
    assert_eq!((tools[1].on.clone(), tools[1].blocking, tools[1].only.paths.clone()), (vec![ReviewTrigger::Push], true, vec![words("src/db/**")]));
}

#[test]
fn a_review_tool_set_to_ask_me_reads_ask_and_one_that_says_nothing_runs_on_its_own() {
    let rule = parsed(
        "version: 1
rule_id: review
name: Review
when: { job: pull_request_opened }
do:
  - run_review_tools:
      tools:
        - risks
        - { id: sql, on: [opened, push], blocking: true, ask: true }
        - { id: api, ask: false }
",
    );
    let Act::RunReviewTools { tools, .. } = &rule.does()[0] else { panic!("not run_review_tools") };
    let read: Vec<(&str, bool)> = tools.iter().map(|one| (one.id.as_str(), one.ask)).collect();
    assert_eq!(read, vec![("risks", false), ("sql", true), ("api", false)]);
    assert!(tools[1].blocking);
}

#[test]
fn review_tools_with_none_named_or_a_key_that_is_not_read_are_refused() {
    let file = |does: &str| format!("version: 1\nrule_id: r\nname: R\nwhen: {{ job: ended }}\ndo:\n  - run_review_tools:{does}\n");
    for (does, expected) in [
        (" {}", "`do[0].run_review_tools.tools` is required"),
        (" { tools: [] }", "`do[0].run_review_tools.tools` is empty"),
        (" { tools: [risks], when: always }", "`do[0].run_review_tools.when` is not a key Armada reads"),
        (" { tools: [{ only: {} }] }", "`do[0].run_review_tools.tools[0].id` is required"),
        (" { tools: [{ id: risks, extra: 1 }] }", "`do[0].run_review_tools.tools[0].extra` is not a key Armada reads"),
        (" { tools: [{ id: risks, only: { paths: [a] } }] }", "`do[0].run_review_tools.tools[0].only.paths` is not a key Armada reads"),
        (" { tools: [{ id: risks, only: { files: [] } }] }", "`do[0].run_review_tools.tools[0].only.files` is empty"),
        (" { tools: [{ id: risks, on: [merged] }] }", "`do[0].run_review_tools.tools[0].on[0]`"),
        (" { tools: [{ id: risks, on: opened }] }", "`do[0].run_review_tools.tools[0].on`"),
        (" { tools: [{ id: risks, blocking: yes please }] }", "`do[0].run_review_tools.tools[0].blocking`"),
        (" { tools: [{ id: risks, off: maybe }] }", "`do[0].run_review_tools.tools[0].off`"),
        (" { tools: [{ id: risks, ask: sometimes }] }", "`do[0].run_review_tools.tools[0].ask`"),
        (" { tools: [risks], cap_cents: 0 }", "`do[0].run_review_tools.cap_cents`"),
        (" { tools: [risks], cap_cents: lots }", "`do[0].run_review_tools.cap_cents`"),
    ] {
        let said = said(&file(does));
        assert!(said.contains(expected), "{expected:?} is not in:\n{said}");
    }
}

#[test]
fn a_rule_runs_judges_by_their_ids() {
    let rule = parsed(
        "version: 1\nrule_id: judged\nname: Judged\nwhen: { job: pull_request_opened }\ndo:\n  - run_judges: { judges: [system-design, adversarial] }\n",
    );
    assert_eq!(rule.does(), [Act::RunJudges { judges: vec![words("system-design"), words("adversarial")] }]);
    assert_eq!(rule.does()[0].kind().as_wire(), "run_judges");
}

#[test]
fn judges_with_none_named_or_a_key_that_is_not_read_are_refused() {
    let file = |does: &str| format!("version: 1\nrule_id: r\nname: R\nwhen: {{ job: ended }}\ndo:\n  - run_judges:{does}\n");
    for (does, expected) in [
        (" {}", "`do[0].run_judges.judges` is required"),
        (" { judges: [] }", "`do[0].run_judges.judges` is empty"),
        (" { judges: [adversarial], when: always }", "`do[0].run_judges.when` is not a key Armada reads"),
    ] {
        let said = said(&file(does));
        assert!(said.contains(expected), "{expected:?} is not in:\n{said}");
    }
}

#[test]
fn a_rule_asks_whether_the_pull_request_changes_files() {
    let rule = parsed(
        "version: 1\nrule_id: migrations\nname: Migrations\nwhen: { job: pull_request_opened }\nif:\n  - job: { changes: ['db/migrations/', '!db/migrations/README.md'] }\ndo:\n  - run_judges: { judges: [adversarial] }\n",
    );
    assert_eq!(
        rule.conditions(),
        [Condition::Job(JobCondition::ChangesFiles(vec![words("db/migrations/"), words("!db/migrations/README.md")]))]
    );
    let none = "version: 1\nrule_id: r\nname: R\nwhen: { job: ended }\nif:\n  - job: { changes: [] }\ndo:\n  - run_judges: { judges: [adversarial] }\n";
    assert!(said(none).contains("`if[0].job.changes` is empty"), "{}", said(none));
}
