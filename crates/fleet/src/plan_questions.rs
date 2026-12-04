//! What a plan group must find out, carried across versions and onto the wire. `plan_record` calls it.
//! `docs/concepts/session.md`, *The plan*.
//!
//! **Pure**, as `plan_record` is. A question is matched to one of the version before by the id the agent
//! sent back, else by its text, across the whole plan so one moved to another group keeps its answer.

use ipc::{Instant, PlanAnswer, PlanGroupInput, PlanQuestion, PlanVerdict, SessionId};
use store::{KeptPlanAnswer, KeptPlanGroup, KeptPlanQuestion};

use crate::plan_record::norm;

/// Each group's questions as the new version keeps them, in the agent's order. A matched question keeps
/// its id and answer and takes the agent's words; a new one takes the next `q<n>`.
pub fn carried(old_groups: &[KeptPlanGroup], groups: &[PlanGroupInput], next_question: &mut u32) -> Vec<Vec<KeptPlanQuestion>> {
    let old: Vec<&KeptPlanQuestion> = old_groups.iter().flat_map(|group| &group.questions).collect();
    let mut claimed = vec![false; old.len()];
    let asked: Vec<&ipc::PlanQuestionInput> = groups.iter().flat_map(|group| &group.questions).collect();
    let mut found: Vec<Option<usize>> = vec![None; asked.len()];
    for by_id in [true, false] {
        for (at, question) in asked.iter().enumerate() {
            if found[at].is_some() {
                continue;
            }
            let held = (0..old.len()).find(|&held| {
                !claimed[held]
                    && if by_id { question.id.as_deref() == Some(old[held].id.as_str()) } else { norm(&question.text) == norm(&old[held].text) }
            });
            if let Some(held) = held {
                claimed[held] = true;
                found[at] = Some(held);
            }
        }
    }
    let mut found = found.into_iter();
    groups
        .iter()
        .map(|group| {
            group
                .questions
                .iter()
                .map(|question| {
                    let before = found.next().flatten().map(|held| old[held]);
                    let id = before.map_or_else(
                        || {
                            let id = format!("q{next_question}");
                            *next_question += 1;
                            id
                        },
                        |one| one.id.clone(),
                    );
                    KeptPlanQuestion {
                        id,
                        text: question.text.clone(),
                        proved_when: question.proved_when.clone(),
                        answer: before.and_then(|one| one.answer.clone()),
                    }
                })
                .collect()
        })
        .collect()
}

/// A group's questions as the record carries them. An answer whose verdict is neither `yes` nor `no`
/// reads as open.
pub fn wire(questions: &[KeptPlanQuestion]) -> Vec<PlanQuestion> {
    questions
        .iter()
        .map(|question| PlanQuestion {
            id: question.id.clone(),
            text: question.text.clone(),
            proved_when: question.proved_when.clone(),
            answer: question.answer.as_ref().and_then(answer),
        })
        .collect()
}

fn answer(kept: &KeptPlanAnswer) -> Option<PlanAnswer> {
    let verdict = match kept.verdict.as_str() {
        "yes" => PlanVerdict::Yes,
        "no" => PlanVerdict::No,
        _ => return None,
    };
    Some(PlanAnswer {
        verdict,
        evidence: kept.evidence.clone(),
        by: kept.by.as_deref().map(SessionId::carried),
        at: Instant::carried(&kept.at),
    })
}
