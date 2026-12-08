//! What a Job may have missed, beside its record: its brief, what it landed, what its agent said it would
//! do, and its Later items. `docs/concepts/retro.md`, *What the Job missed*. Nothing here reads a file or a clock.

use core_model::{LandsIn, LessonReader, Whose};
use ipc::{Instant, RecordLanded, RecordLater, RecordSaid, RetroRecord, SessionRow, SessionVoice};
use store::{KeptLaterSaid, RetroLine};

use super::record::{cite, cut};
use super::session_record::within;

/// The most of a brief a record carries.
const BRIEF: usize = 6000;
/// The most of one sentence a record carries.
const SAID: usize = 500;
/// The most promises a record carries, the newest.
const MOST_PROMISES: usize = 40;
/// The most of a Later sentence its item's headline carries.
const HEADLINE: usize = 80;
/// The phrases that read a sentence of an agent's as a promise or as work left. A miss is added here.
const PROMISING: &[&str] = &["i will ", "i'll ", "not touched", "for later", "follow-up", "follow up"];

pub struct Missed<'a> {
    pub since: Option<&'a str>,
    pub until: &'a str,
    /// The whole thread: the brief is its first message, whatever stretch the retro covers.
    pub thread: &'a [SessionRow],
    pub landed: Vec<RecordLanded>,
    pub laters: &'a [KeptLaterSaid],
}

/// Add to `record` what the Job may have missed.
pub fn add(record: &mut RetroRecord, from: Missed<'_>) {
    record.brief = from.thread.iter().find_map(|row| match row {
        SessionRow::Message { at, from: SessionVoice::You, text, .. } => Some((at, text)),
        SessionRow::Message { at, from: SessionVoice::Session { id, .. }, text, .. } if id != "fleet" => Some((at, text)),
        _ => None,
    }).map(|(at, text)| RecordSaid { cite: cite("brief", 0), at: Some(at.clone()), said: cut(text, BRIEF) });
    record.promises = promises(&from);
    record.laters = from
        .laters
        .iter()
        .filter(|later| within(&later.said_at, None, from.until))
        .map(|later| RecordLater {
            cite: later_cite(later.n),
            at: Instant::carried(later.said_at.clone()),
            said: cut(&later.sentence, SAID),
            how: later.how.clone(),
        })
        .collect();
    record.landed = from.landed;
}

/// Numbered before the Later items are left out, so one kept afterwards moves no other cite.
fn promises(from: &Missed<'_>) -> Vec<RecordSaid> {
    let mut said: Vec<RecordSaid> = from
        .thread
        .iter()
        .filter_map(|row| match row {
            SessionRow::Message { at, from: SessionVoice::Agent, text, .. } if within(at.as_str(), from.since, from.until) => Some((at, text)),
            _ => None,
        })
        .flat_map(|(at, text)| sentences(text).filter(|one| promising(one)).map(move |one| (at, one)))
        .enumerate()
        .map(|(n, (at, one))| RecordSaid { cite: cite("promise", n), at: Some(at.clone()), said: cut(one, SAID) })
        .collect();
    said.drain(..said.len().saturating_sub(MOST_PROMISES));
    said.retain(|row| !from.laters.iter().any(|later| cut(later.sentence.trim(), SAID) == row.said));
    said
}

fn sentences(text: &str) -> impl Iterator<Item = &str> {
    text.lines().flat_map(|line| line.split_inclusive(". ")).map(str::trim).filter(|one| !one.is_empty())
}

fn promising(sentence: &str) -> bool {
    let sentence = sentence.to_lowercase().replace('\u{2019}', "'");
    PROMISING.iter().any(|phrase| sentence.contains(phrase))
}

fn later_cite(n: i64) -> String {
    format!("later:{n}")
}

/// The Later item an item of the retro is, as `settle_later` names it: the item cites it and nothing else.
pub fn later_named(evidence: &[String]) -> Option<String> {
    match evidence {
        [only] => only.strip_prefix("later:").map(|n| format!("later-{n}")),
        _ => None,
    }
}

/// One item per Later sentence still open, **written by Fleet and not by the model**, so none is left out.
pub fn later_lines(record: &RetroRecord) -> Vec<RetroLine> {
    let what = "The job kept this for later and it is still open.";
    record
        .laters
        .iter()
        .filter(|later| later.how.is_none())
        .map(|later| RetroLine {
            whose: Whose::Agent,
            title: Some(cut(&later.said, HEADLINE)),
            what: Some(what.to_string()),
            fix: Some(later.said.clone()),
            said: what.to_string(),
            evidence: vec![later.cite.clone()],
            lands_in: Some(LandsIn::Manifest),
            change: None,
            reader: Some(LessonReader::Owner),
            repeats: None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::record::cites;
    use super::*;

    const UNTIL: &str = "2026-12-01T11:00:00.000Z";

    fn message(n: u32, from: SessionVoice, text: &str) -> SessionRow {
        SessionRow::Message {
            id: format!("m{n}"),
            at: Instant::carried(format!("2026-12-01T10:00:{n:02}.000Z")),
            from,
            text: text.to_string(),
            files: Vec::new(),
            tags: Vec::new(),
            sketches: Vec::new(),
            notice: None,
            queued: false,
            edited_at: None,
            aside: None,
            talk: None,
        }
    }

    fn voice(id: &str) -> SessionVoice {
        SessionVoice::Session { id: id.to_string(), title: String::new(), mac: None }
    }

    fn later(n: i64, sentence: &str, how: Option<&str>) -> KeptLaterSaid {
        KeptLaterSaid { n, sentence: sentence.to_string(), said_at: "2026-12-01T10:00:20.000Z".to_string(), how: how.map(str::to_string) }
    }

    fn read(since: Option<&str>, thread: &[SessionRow], laters: &[KeptLaterSaid]) -> RetroRecord {
        let mut record = RetroRecord::default();
        let landed = vec![RecordLanded { cite: "pr:812".into(), what: "Read the base first".into(), state: Some("merged".into()) }];
        add(&mut record, Missed { since, until: UNTIL, thread, landed, laters });
        record
    }

    #[test]
    fn the_brief_is_the_first_message_of_a_person_or_another_job_whatever_the_stretch() {
        let thread = [
            message(1, voice("fleet"), "You hold a slot."),
            message(2, voice("01PARENT"), "Fix the base. Update the page."),
            message(3, SessionVoice::You, "Also the header."),
        ];
        let record = read(Some("2026-12-01T10:30:00.000Z"), &thread, &[]);
        let brief = record.brief.as_ref().expect("a brief");
        assert_eq!((brief.cite.as_str(), brief.said.as_str()), ("brief:1", "Fix the base. Update the page."));
        assert!(read(None, &[message(1, SessionVoice::You, "Tidy it.")], &[]).brief.is_some());
        assert_eq!(read(None, &[], &[]).brief, None);
        assert!(cites(&record).is_superset(&["brief:1".to_string(), "pr:812".to_string()].into()));
    }

    #[test]
    fn a_promise_with_no_later_item_is_a_row_and_one_with_an_item_is_not() {
        let thread = [
            message(1, SessionVoice::You, "I will wait."),
            message(2, SessionVoice::Agent, "The test passes. I\u{2019}ll update the page after. Found one more, not touched."),
            message(3, SessionVoice::Agent, "I will file the slow load."),
        ];
        let record = read(None, &thread, &[later(1, "I will file the slow load.", Some("filed"))]);
        let said: Vec<(&str, &str)> = record.promises.iter().map(|row| (row.cite.as_str(), row.said.as_str())).collect();
        assert_eq!(said, [("promise:1", "I\u{2019}ll update the page after."), ("promise:2", "Found one more, not touched.")]);
        assert!(cites(&record).contains("promise:2"));
        assert!(read(Some("2026-12-01T10:00:02.500Z"), &thread[..2], &[]).promises.is_empty(), "nothing before the last retro");
    }

    #[test]
    fn every_open_later_item_is_an_item_of_the_retro_and_a_settled_one_is_not() {
        let record = read(None, &[], &[later(1, "Tidy the docs.", None), later(2, "File the slow load.", Some("filed"))]);
        assert_eq!(record.laters.len(), 2, "both are rows");
        let lines = later_lines(&record);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].title.as_deref(), Some("Tidy the docs."));
        assert_eq!(lines[0].reader, Some(LessonReader::Owner));
        assert_eq!(lines[0].evidence, ["later:1"]);
        assert!(cites(&record).contains("later:1"));
        assert_eq!(later_named(&lines[0].evidence).as_deref(), Some("later-1"));
        assert_eq!(later_named(&["later:1".to_string(), "ask:1".to_string()]), None, "an item of the model's settles none");
    }
}
