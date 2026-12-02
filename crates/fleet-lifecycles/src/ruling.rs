//! What the rules of a Job plan, read from the store and kept in it: the facts of the Job as the last
//! look left them, the plan an occurrence makes, and what a closed gate makes happen. Hearing and
//! doing are Fleet's, in `crate::lifecycles::ruling`.

use core_model::rule::{ActKind, Condition, Course, Engine, Gate, JobCondition, JobFacts, Occurrence, RanOnce, Rule, RuleId, Words};
use core_model::{Lifecycle, StepId};
use store::{rule_act_standing as standing, KeptGate, KeptPlanGroup, KeptSeen, NewRuleAct, Store, WriteError};

use super::copying::copy_of;
use super::saying::said;
use super::writing::Writes;

/// What the Job shows of itself, from the look at it, the workflow it follows and the files its pull request
/// changes, where they were read ([`asks_changed_files`]).
pub fn facts_from(look: &KeptSeen, workflow: Option<&str>, changed_files: Option<Vec<String>>) -> JobFacts {
    JobFacts {
        workflow: workflow.and_then(|slug| Words::new(slug).ok()),
        step: look.step.as_deref().map(StepId::new),
        pull_request_opened: look.pull_request_opened,
        changed_files,
    }
}

/// The facts of the Job as the last look left them, with the files its pull request changes where read.
pub fn facts_of(store: &Store, session: &str, changed_files: Option<Vec<String>>) -> Result<JobFacts, WriteError> {
    let look = store.job_seen(session)?.unwrap_or_default();
    let workflow = store.hosting(session)?.and_then(|hosting| hosting.workflow);
    Ok(facts_from(&look, workflow.as_deref(), changed_files))
}

/// Whether a rule heard at one of `seen` asks what files the pull request changes. **The forge is read
/// only then**, so a Job whose rules never ask costs no call, and one whose rule asks costs one at that
/// rule's moment and no other.
pub fn asks_changed_files(rules: &[Rule], seen: &[Occurrence]) -> bool {
    rules.iter().any(|rule| {
        seen.iter().any(|one| one.is(rule.when()))
            && rule.conditions().iter().any(|condition| matches!(condition, Condition::Job(JobCondition::ChangesFiles(_))))
    })
}

fn course_wire(course: Course) -> &'static str {
    match course {
        Course::Acts => "acts",
        Course::Asks => "asks",
    }
}

/// Hand `seen` to the Job's rules, and keep what they plan. The ids of the acts kept. **Nothing for
/// a Job that has no rules**, and nothing for a rule that has seen this occurrence already.
///
/// **An act the Job's repository cannot make is kept as not carried, with the reason**, and raises
/// nothing, so the owner is never asked to press what pressing cannot do. `writes` says which.
pub fn plan_and_keep(
    store: &mut Store,
    session: &str,
    seen: &Occurrence,
    facts: &JobFacts,
    at: &str,
    writes: &Writes,
    built_in: Vec<Lifecycle>,
) -> Result<Vec<i64>, WriteError> {
    let Some(copy) = copy_of(store, session, built_in).filter(|copy| !copy.rules.is_empty()) else { return Ok(Vec::new()) };
    let held = super::holding::rebuilt(&copy.lifecycles, &store.lifecycle_instances_of(session)?);
    let key = seen.key();
    let written = key.to_string();
    let before: RanOnce = store
        .rules_that_ran(session, &written)?
        .iter()
        .filter_map(|rule| RuleId::new(rule).ok())
        .map(|rule| (rule, key.clone()))
        .collect();
    let mut ran = before.clone();
    let planned = Engine::new(&copy.rules, &copy.defaults).plan(seen, &held, facts, &mut ran);
    let newly: Vec<&str> = ran.iter().filter(|(rule, _)| !before.has(rule, &key)).map(|(rule, _)| rule.as_str()).collect();
    if newly.is_empty() {
        return Ok(Vec::new());
    }

    let entered = seen.entered_instance().map(|one| (one.lifecycle().as_str(), one.key()));
    let lines: Vec<String> = planned.iter().map(|one| said(one.act(), one.on(), &copy.lifecycles)).collect();
    let carried: Vec<Result<(), String>> = planned
        .iter()
        .map(|one| writes.carries(one.act(), one.on().map(|on| (on.lifecycle().as_str(), on.key())), &copy.lifecycles))
        .collect();
    let acts: Vec<NewRuleAct<'_>> = planned
        .iter()
        .zip(&lines)
        .zip(&carried)
        .map(|((one, line), carried)| NewRuleAct {
            rule_id: one.rule().as_str(),
            position: one.position() as u32,
            on: one.on().map(|on| (on.lifecycle().as_str(), on.key())),
            entered,
            course: course_wire(one.course()),
            state: match (carried, one.course()) {
                (Err(_), _) => standing::NOT_CARRIED,
                // A draft waits for his press whatever the rule says, so proposing it is the ask.
                (Ok(()), _) if matches!(one.act().kind(), ActKind::Draft) => standing::PLANNED,
                (Ok(()), Course::Acts) => standing::PLANNED,
                (Ok(()), Course::Asks) => standing::ASKED,
            },
            text: line,
            // Why it is not carried, the one sentence the act keeps.
            said: carried.as_ref().err().map_or("", String::as_str),
        })
        .collect();
    // A not carried act is among them: it settled as it was kept, and the Job is drawn again for it.
    store.keep_rule_plan(session, &written, &newly, &acts, at)
}

/// Whether the group names a gate, as the plan keeps it: absent and `none` are the same.
fn gated(group: &KeptPlanGroup) -> bool {
    group.gate.as_deref().is_some_and(|word| word != "none")
}

/// The groups from the one after `after` (the first, where there is none) up to and including the
/// next group with a gate, or to the end of the plan where no more is gated.
pub fn stretch_after(groups: &[KeptPlanGroup], after: Option<usize>) -> impl Iterator<Item = &KeptPlanGroup> {
    let from = after.map_or(0, |at| at + 1);
    let to = groups.iter().skip(from).position(gated).map_or(groups.len(), |at| from + at + 1);
    groups.get(from..to).unwrap_or_default().iter()
}

/// What one closed gate makes happen to the Job, in order: its stretch's steps end, the gate's kind
/// closes, the next stretch's steps start. **Nothing for a group the plan no longer has.** **A walk gate
/// closed again** (a new walk reopened it and he approved that) says only that the gate closed: its
/// steps ended and the next stretch started at the first close, and are not ended or started twice.
pub fn gate_moments(groups: &[KeptPlanGroup], row: &KeptGate) -> Vec<Occurrence> {
    let Some(at) = groups.iter().position(|group| group.id == row.group_id) else { return Vec::new() };
    let again = row.gate == store::WALK_APPROVED && row.version > 0;
    let previous = groups[..at].iter().rposition(gated);
    let stamp = |kind: &str, group: &str| format!("gate:{}:{}:{}:{kind}:{group}", row.group_id, row.gate, row.version);
    let mut moments: Vec<Occurrence> = stretch_after(&groups[..=at], previous)
        .filter(|_| !again)
        .map(|group| Occurrence::step_ended(StepId::new(&group.id), &stamp("ends", &group.id)))
        .collect();
    if let Some(gate) = Gate::from_wire(&row.gate) {
        moments.push(Occurrence::gate_closed(gate, &stamp("closes", &row.group_id)));
    }
    moments.extend(
        stretch_after(groups, Some(at))
            .filter(|_| !again)
            .map(|group| Occurrence::step_started(StepId::new(&group.id), &stamp("starts", &group.id))),
    );
    moments
}
