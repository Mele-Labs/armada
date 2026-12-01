//! How the helper's answer is read: by field name, and by the ways it was offered. None needs a
//! Fleet or a model to run.

#[test]
fn an_answer_is_read_by_field_name_and_by_the_ways_it_was_offered() {
    use fleet_autopilot::deciding::{read_decision, NotDecided, Reading};
    let read = |text: &str| read_decision(text, 2);
    assert_eq!(read("choice: 2\nsure: yes\nbecause: cheaper"), Ok(Reading::Answer { way: 1, because: "cheaper".into() }));
    assert_eq!(read("choice: none\nsure: yes\nbecause: unclear"), Ok(Reading::Leave { because: "unclear".into() }));
    assert_eq!(read("choice: 1\nsure: no\nbecause: unclear"), Ok(Reading::Leave { because: "unclear".into() }));
    assert_eq!(read("choice: 1\nsure: yes"), Ok(Reading::Answer { way: 0, because: "it gave no reason".into() }));
    for bad in ["sure: yes", "choice: 0\nsure: yes", "choice: 3\nsure: yes", "choice: one\nsure: yes", "choice: 1"] {
        assert!(matches!(read(bad), Err(NotDecided::Unreadable { .. })), "{bad}");
    }
}
