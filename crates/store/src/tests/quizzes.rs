//! A quiz's rounds: kept whole, numbered per quiz, read back after the store is reopened, and answered once.

use crate::tests::{open, TempDir};
use crate::KeptQuizRound;

fn round(id: &str, quiz: &str, at: &str) -> KeptQuizRound {
    KeptQuizRound {
        id: id.to_string(),
        quiz: quiz.to_string(),
        number: 0,
        questions: String::from(r#"[{"id":"q1","question":"Ask first?","options":[{"label":"Ask","cost":"A press"},{"label":"Never","cost":"A risk"}]}]"#),
        left: String::from(r#"["Which Jobs"]"#),
        wrap_pick: true,
        summary: Some(String::from("So far, ask.")),
        asked_at: at.to_string(),
        answered_at: None,
        answers: None,
        ending: None,
    }
}

#[test]
fn a_round_is_kept_numbered_per_quiz_and_read_back_after_the_store_reopens() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let one = store.keep_quiz_round("s1", &round("r1", "First mate", "2026-12-01T10:00:00.000Z")).expect("kept");
    let two = store.keep_quiz_round("s1", &round("r2", "First mate", "2026-12-01T10:01:00.000Z")).expect("kept");
    let other = store.keep_quiz_round("s1", &round("r3", "Landing", "2026-12-01T10:02:00.000Z")).expect("kept");
    assert_eq!((one.number, two.number, other.number), (1, 2, 1), "a number counts up for one title only");
    drop(store);

    let mut store = open(&dir);
    let read = store.quiz_round("s1", "r2").expect("reads").expect("kept");
    assert_eq!(read, two);
    assert_eq!((read.answered_at, read.answers, read.ending), (None, None, None));
    assert_eq!(store.quiz_rounds("s1", Some("First mate"), false).expect("reads").len(), 2);
    assert_eq!(store.quiz_rounds("s1", None, true).expect("reads").len(), 3);
    assert!(store.quiz_rounds("s2", None, false).expect("reads").is_empty(), "another Job's are its own");
    assert_eq!(store.quiz_round("s2", "r1").expect("reads"), None);
}

#[test]
fn an_answer_is_written_once_and_the_round_stops_being_open() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_quiz_round("s1", &round("r1", "First mate", "2026-12-01T10:00:00.000Z")).expect("kept");
    store.keep_quiz_round("s1", &round("r2", "First mate", "2026-12-01T10:01:00.000Z")).expect("kept");

    assert!(store.answer_quiz_round("s1", "r1", "2026-12-01T10:05:00.000Z", r#"[{"question":"q1"}]"#, r#"{"kind":"wrap_up"}"#).expect("answers"));
    assert!(!store.answer_quiz_round("s1", "r1", "2026-12-01T10:06:00.000Z", "[]", r#"{"kind":"keep_going"}"#).expect("answers"), "a second answer changes nothing");
    drop(store);

    let mut store = open(&dir);
    let read = store.quiz_round("s1", "r1").expect("reads").expect("kept");
    assert_eq!(read.answered_at.as_deref(), Some("2026-12-01T10:05:00.000Z"));
    assert_eq!(read.answers.as_deref(), Some(r#"[{"question":"q1"}]"#));
    assert_eq!(read.ending.as_deref(), Some(r#"{"kind":"wrap_up"}"#));
    let open_ones: Vec<String> = store.quiz_rounds("s1", None, true).expect("reads").into_iter().map(|one| one.id).collect();
    assert_eq!(open_ones, ["r2"]);
}
