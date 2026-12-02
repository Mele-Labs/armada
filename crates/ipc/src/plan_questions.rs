//! `record_plan`'s rules for what a group must find out and what it has settled, apart from
//! `session_plan.rs` so that file stays under the line rule. `docs/concepts/session.md`, *The plan*.

use crate::session_plan::{PlanQuestionInput, MOST_DECISIONS_IN_A_GROUP, MOST_QUESTIONS_IN_A_GROUP, MOST_PLAN_QUESTION_CHARS};

/// The id rule `RecordPlan::checked` holds for groups, tasks and questions: one id once across the plan.
pub(crate) type Taken<'a> = dyn FnMut(String, &Option<String>, &mut Vec<String>) -> Option<String> + 'a;

/// `text` trimmed, with a problem where it is blank, over [`MOST_PLAN_QUESTION_CHARS`] or on more than one line.
fn line(at: &str, text: &str, problems: &mut Vec<String>) -> String {
    let text = text.trim();
    if text.is_empty() {
        problems.push(format!("`{at}` is blank"));
    } else if text.chars().count() > MOST_PLAN_QUESTION_CHARS {
        problems.push(format!("`{at}` is longer than {MOST_PLAN_QUESTION_CHARS} characters"));
    }
    if text.contains('\n') {
        problems.push(format!("`{at}` is on more than one line. Write it on one"));
    }
    text.to_string()
}

/// A group's questions, trimmed, each id held to the plan's id rule.
pub(crate) fn questions(place: &str, asked: &[PlanQuestionInput], taken: &mut Taken<'_>, problems: &mut Vec<String>) -> Vec<PlanQuestionInput> {
    if asked.len() > MOST_QUESTIONS_IN_A_GROUP {
        problems.push(format!("{place} has {} questions and a group holds at most {MOST_QUESTIONS_IN_A_GROUP}", asked.len()));
    }
    asked
        .iter()
        .enumerate()
        .map(|(nth, question)| {
            let at = format!("{place}.questions[{nth}]");
            PlanQuestionInput {
                text: line(&format!("{at}.text"), &question.text, problems),
                proved_when: line(&format!("{at}.proved_when"), &question.proved_when, problems),
                id: taken(at, &question.id, problems),
            }
        })
        .collect()
}

/// A group's decisions, trimmed.
pub(crate) fn decisions(place: &str, settled: &[String], problems: &mut Vec<String>) -> Vec<String> {
    if settled.len() > MOST_DECISIONS_IN_A_GROUP {
        problems.push(format!("{place} has {} decisions and a group holds at most {MOST_DECISIONS_IN_A_GROUP}", settled.len()));
    }
    settled.iter().enumerate().map(|(nth, one)| line(&format!("{place}.decisions[{nth}]"), one, problems)).collect()
}
