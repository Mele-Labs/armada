//! The retro's *What it worked with* part. `docs/concepts/retro.md`, *What it worked with*.
//!
//! **The entries are Fleet's record and the suggestions are the retro call's.** [`listed`] reads the features and
//! design entries off the store and the thread, the call is handed them beside the record and answers one update
//! for each at most, and [`kept`] holds that answer to the list. [`served`] reads it back for the wire, drawn in its
//! section as the page reads then.

use std::collections::{BTreeMap, BTreeSet};

use ipc::{
    SessionRow, SessionVoice, TagKind, WorkedChange, WorkedEntry, WorkedKind, WorkedLands, WorkedLine, WorkedMark, WorkedOffer, WorkedSuggestion, WorkedTouched,
};
use serde::Serialize;
use store::{feature_link_kind, feature_section, KeptWorked, Store, WriteError};

use crate::writing::{answer_of, dashed};

/// `feature_handoffs.via` for a page handed because the brief named the feature: `fleet_feature_library::handoff`'s.
const VIA_BRIEF: &str = "brief";
/// `feature_links.via` for a doc or ticket read before a write to the feature: `fleet_feature_library::consulting`'s.
const VIA_READ: &str = "read";

/// The sections of a feature page a suggestion may write, as the wire spells them.
const SECTIONS: [&str; 5] = ["Test", "Runs", "Observe", "Debt", "Glossary"];

/// What the retro call is asked of the entries, after the prompt. **Not a placeholder of its own**: a prompt a person
/// saved names none.
pub const WORKED_ASK: &str = "\n\n\
         What it worked with. `worked_with` in the record holds each feature and design entry the job read or changed, \
         and how Armada knows. For each, suggest at most one update to it that this job's work shows is owed, in `worked` \
         beside `items`:\n\
         - `entry` is the entry's own `entry`.\n\
         - `kind` is `section` for a section of a feature's page, with `section` one of `test`, `runs`, `observe`, \
         `debt` or `glossary`. A feature only.\n\
         - `kind` is `pattern` for the repository's house patterns, or `doc` for a document, with `place` the file's path.\n\
         - `words` is the update itself, one to three sentences, as the page or file would say it.\n\
         - `page` holds a feature page's sections as they read now. Where the update makes a line of a section wrong \
         or pays it off, such as a debt paid or a test line no longer true, put that line in `removes`, word for word \
         as `page` has it, and `words` is what takes its place. To only take lines out, leave `words` empty. Leave \
         `removes` out where the update only adds.\n\
         - Write only what the record shows. Where it shows nothing owed, leave the entry out. Where it shows something \
         owed but not what, say what is unclear.\n\
         The answer is then in this shape:\n\
         {\"items\":[],\"worked\":[{\"entry\":\"feature:snooze\",\"kind\":\"section\",\"section\":\"test\",\"words\":\"...\",\"removes\":[\"...\"]}]}";

/// One entry of what a Job worked with, as Fleet read it and as the retro call is handed it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Listed {
    pub entry: String,
    pub kind: WorkedKind,
    pub name: String,
    pub touched: WorkedTouched,
    pub how: String,
    /// A feature's slug, where a section of its page lands.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    /// The feature's id, which its page is read by. Not handed to the call.
    #[serde(skip)]
    pub feature_id: Option<String>,
    /// A feature page's written sections as they read now, by name, so a line an update takes out is quoted word for word.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub page: BTreeMap<String, String>,
}

/// The features and design entries `job` worked with: what its commits named first, then what it was handed or read,
/// then the design entries the person tagged. Each once, at the first fact that names it.
pub fn listed(store: &Store, job: &str, thread: &[SessionRow]) -> Result<Vec<Listed>, WriteError> {
    let mut facts: Vec<(String, WorkedTouched, String)> = Vec::new();
    let changed = "Its commits name it on their Feature line";
    for id in store.feature_ids_named_by_job(job)? {
        facts.push((id, WorkedTouched::Changed, changed.to_string()));
    }
    for link in store.feature_links_of_job(job, feature_link_kind::COMMIT)? {
        facts.push((link.feature_id, WorkedTouched::Changed, changed.to_string()));
    }
    for (id, via) in store.feature_handoffs_of_session(job)? {
        let how = if via == VIA_BRIEF {
            "Its page was handed when the brief named it"
        } else {
            "Its page was handed when the Job read one of its files"
        };
        facts.push((id, WorkedTouched::Read, how.to_string()));
    }
    for kind in [feature_link_kind::DOC, feature_link_kind::TICKET] {
        for link in store.feature_links_of_job(job, kind)?.into_iter().filter(|link| link.via == VIA_READ) {
            let what = if link.title.trim().is_empty() { &link.target } else { &link.title };
            facts.push((link.feature_id, WorkedTouched::Read, format!("It read {what}, filed under it")));
        }
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (id, touched, how) in facts {
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(feature) = store.feature_by_id(&id)? else { continue };
        let page = store.feature_sections(&feature.id)?.into_iter().filter(|one| !one.text.trim().is_empty()).map(|one| (one.section, one.text)).collect();
        out.push(Listed {
            entry: format!("feature:{}", feature.slug),
            kind: WorkedKind::Feature,
            name: feature.title,
            touched,
            how,
            slug: Some(feature.slug),
            feature_id: Some(feature.id),
            page,
        });
    }
    out.extend(designs(thread));
    Ok(out)
}

/// The design entries the person tagged in his messages. **Fleet keeps no other record of the design catalogue in a
/// Job**: `get_design_catalogue` is a cache read by nobody's name, so a tag is the only fact there is.
fn designs(thread: &[SessionRow]) -> Vec<Listed> {
    let mut seen = BTreeSet::new();
    thread
        .iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, tags, .. } => Some(tags),
            _ => None,
        })
        .flatten()
        .filter(|tag| tag.kind == TagKind::Design && tag.id.split_once('/').is_some_and(|(_, name)| !name.is_empty()))
        .filter(|tag| seen.insert(tag.id.clone()))
        .map(|tag| Listed {
            entry: format!("design:{}", tag.id),
            kind: WorkedKind::Design,
            name: tag.title.clone(),
            touched: WorkedTouched::Read,
            how: "Tagged in his message".to_string(),
            slug: None,
            feature_id: None,
            page: BTreeMap::new(),
        })
        .collect()
}

/// The entries of `listed` the answer suggested an update for, held to the list: one at most for each, an entry it
/// was not handed dropped, and so is a suggestion with neither words nor lines to take out, a dash, a section that is
/// not one or not on a feature, and a pattern or doc that names no file. **Lines to take out are a section's only**: a
/// pattern or doc keeps its words alone. **An answer that will not read keeps none**, and the retro's
/// items are `writing::read`'s to refuse.
pub fn kept(said: &str, listed: &[Listed]) -> Vec<KeptWorked> {
    let Ok(written) = answer_of(said) else { return Vec::new() };
    let by_entry: BTreeMap<&str, &Listed> = listed.iter().map(|one| (one.entry.as_str(), one)).collect();
    let mut taken = BTreeSet::new();
    let mut out: Vec<(usize, KeptWorked)> = Vec::new();
    for answered in written.worked {
        let Some(entry) = by_entry.get(answered.entry.trim()).copied() else { continue };
        let words = answered.words.trim().to_string();
        let mut removes: Vec<String> = answered.removes.iter().map(|line| line.trim().to_string()).filter(|line| !line.is_empty()).collect();
        if dashed(&words) || taken.contains(&entry.entry) {
            continue;
        }
        let place = answered.place.as_deref().map(str::trim).unwrap_or_default().to_string();
        let (section, place, lands, feature_id) = match answered.kind {
            WorkedOffer::Section => {
                let section = answered.section.as_deref().and_then(|named| SECTIONS.iter().find(|one| one.eq_ignore_ascii_case(named.trim())));
                let (Some(section), Some(slug)) = (section, entry.slug.as_ref()) else { continue };
                (Some(section.to_string()), slug.clone(), WorkedLands::Armada, entry.feature_id.clone().unwrap_or_default())
            }
            WorkedOffer::Pattern | WorkedOffer::Doc if !place.is_empty() => {
                removes.clear();
                (None, place, WorkedLands::Repository, String::new())
            }
            WorkedOffer::Pattern | WorkedOffer::Doc => continue,
        };
        if words.is_empty() && removes.is_empty() {
            continue;
        }
        taken.insert(entry.entry.clone());
        let order = listed.iter().position(|one| one.entry == entry.entry).unwrap_or(usize::MAX);
        out.push((
            order,
            KeptWorked {
                entry_id: entry.entry.clone(),
                kind: word(&entry.kind),
                name: entry.name.clone(),
                touched: word(&entry.touched),
                how: entry.how.clone(),
                offer: word(&answered.kind),
                section,
                words,
                place,
                lands: word(&lands),
                handed_at: None,
                removes,
                feature_id,
            },
        ));
    }
    out.sort_by_key(|(order, _)| *order);
    out.into_iter().map(|(_, kept)| kept).collect()
}

/// The names of the entries of `listed` that `kept` holds no suggestion for, in the list's order.
pub fn nothing_to_add(listed: &[Listed], kept: &[KeptWorked]) -> Vec<String> {
    listed.iter().filter(|one| !kept.iter().any(|kept| kept.entry_id == one.entry)).map(|one| one.name.clone()).collect()
}

/// A suggestion's id on the wire: its retro's number and its entry, so a hand names one in one retro.
pub fn suggestion_id(retro_id: i64, entry_id: &str) -> String {
    format!("r{retro_id}:{entry_id}")
}

/// The entry a suggestion id names in retro `retro_id`; `None` for an id of another retro or none.
pub fn entry_of(retro_id: i64, suggestion_id: &str) -> Option<&str> {
    suggestion_id.strip_prefix(&format!("r{retro_id}:"))
}

/// A retro's kept entries as the wire has them, a section's drawn in its page as `store` holds it now. **A row this
/// build cannot read is left out**, as a newer build's spelling is.
pub fn served(store: &Store, retro_id: i64, kept: Vec<KeptWorked>) -> Vec<WorkedEntry> {
    served_by(retro_id, kept, |feature_id, section| page_section(store, feature_id, section))
}

/// [`served`], a section's text as `page` reads it by feature id and section name.
fn served_by(retro_id: i64, kept: Vec<KeptWorked>, page: impl Fn(&str, &str) -> Option<String>) -> Vec<WorkedEntry> {
    kept.into_iter()
        .filter_map(|one| {
            let kind = read(&one.offer)?;
            let change = match (one.removes.is_empty(), one.words.is_empty()) {
                (true, _) => WorkedChange::Add,
                (false, true) => WorkedChange::Remove,
                (false, false) => WorkedChange::Replace,
            };
            let lines = match (kind, one.section.as_deref()) {
                (WorkedOffer::Section, Some(section)) => page(&one.feature_id, section).map(|text| drawn(&text, &one.removes, &one.words)).unwrap_or_default(),
                _ => Vec::new(),
            };
            Some(WorkedEntry {
                suggestion: WorkedSuggestion {
                    id: suggestion_id(retro_id, &one.entry_id),
                    kind,
                    section: one.section,
                    words: one.words,
                    place: one.place,
                    lands: read(&one.lands)?,
                    handed: one.handed_at.is_some(),
                    change,
                    lines,
                },
                id: one.entry_id,
                kind: read(&one.kind)?,
                name: one.name,
                touched: read(&one.touched)?,
                how: one.how,
            })
        })
        .collect()
}

/// The text of `section` of a feature's page as it reads now, empty where none is written. `None` where the library
/// keeps no such section, as for the glossary, the row names no feature, or the store will not say.
fn page_section(store: &Store, feature_id: &str, section: &str) -> Option<String> {
    let name = feature_section::ALL.iter().find(|one| one.eq_ignore_ascii_case(section))?;
    if feature_id.is_empty() {
        return None;
    }
    let sections = store.feature_sections(feature_id).ok()?;
    Some(sections.into_iter().find(|one| one.section == *name).map(|one| one.text).unwrap_or_default())
}

/// `text`'s lines with `removes` marked removed and the lines of `words` added after the last of them, or at the end
/// where none is removed. **None at all where a line to take out is not on the page**, which has moved since.
fn drawn(text: &str, removes: &[String], words: &str) -> Vec<WorkedLine> {
    let mut lines: Vec<WorkedLine> = text.trim_end().lines().map(|line| WorkedLine { text: line.to_string(), mark: WorkedMark::Kept }).collect();
    let mut last: Option<usize> = None;
    for gone in removes {
        let Some(at) = lines.iter().position(|line| line.mark == WorkedMark::Kept && line.text.trim() == gone.trim()) else { return Vec::new() };
        lines[at].mark = WorkedMark::Removed;
        last = Some(last.map_or(at, |was| was.max(at)));
    }
    let at = last.map_or(lines.len(), |at| at + 1);
    lines.splice(at..at, words.lines().map(|line| WorkedLine { text: line.to_string(), mark: WorkedMark::Added }));
    lines
}

/// A wire enum's own spelling, as the store keeps it.
fn word<T: Serialize>(value: &T) -> String {
    ipc::encode(value).map(|text| text.trim_matches('"').to_string()).unwrap_or_default()
}

/// A wire enum read back from its spelling.
fn read<T: serde::de::DeserializeOwned>(spelt: &str) -> Option<T> {
    ipc::decode("a worked-with word", format!("\"{spelt}\"").as_bytes()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feature(slug: &str) -> Listed {
        Listed {
            entry: format!("feature:{slug}"),
            kind: WorkedKind::Feature,
            name: slug.to_string(),
            touched: WorkedTouched::Changed,
            how: "Its commits name it on their Feature line".to_string(),
            slug: Some(slug.to_string()),
            feature_id: Some(format!("id-{slug}")),
            page: BTreeMap::new(),
        }
    }

    fn design(id: &str) -> Listed {
        Listed {
            entry: format!("design:{id}"),
            kind: WorkedKind::Design,
            name: id.to_string(),
            touched: WorkedTouched::Read,
            how: "Tagged in his message".to_string(),
            slug: None,
            feature_id: None,
            page: BTreeMap::new(),
        }
    }

    #[test]
    fn a_suggestion_is_held_to_the_entries_it_was_handed() {
        let listed = [feature("snooze"), feature("merge-queue"), design("pattern/quiet-row")];
        let said = r#"Here: {"items":[],"worked":[
            {"entry":"feature:merge-queue","kind":"section","section":"observe","words":"A snooze ends on pr.merged."},
            {"entry":"feature:snooze","kind":"section","section":"test","words":"Held by snooze_until_merge."},
            {"entry":"feature:snooze","kind":"doc","place":"docs/a.md","words":"A second one for the same entry."},
            {"entry":"feature:nobody","kind":"doc","place":"docs/a.md","words":"Not handed."},
            {"entry":"design:pattern/quiet-row","kind":"section","section":"test","words":"A section on a design entry."},
            {"entry":"design:pattern/quiet-row","kind":"pattern","words":"No file named."}
        ]}"#;
        let kept = kept(said, &listed);
        assert_eq!(kept.iter().map(|one| one.entry_id.as_str()).collect::<Vec<_>>(), ["feature:snooze", "feature:merge-queue"], "in the list's order");
        assert_eq!(kept[0].section.as_deref(), Some("Test"));
        assert_eq!(kept[0].place, "snooze", "a section lands on the feature's page");
        assert_eq!(kept[0].lands, "armada");
        assert_eq!(kept[0].offer, "section");
    }

    #[test]
    fn words_with_a_dash_or_none_are_dropped_and_a_doc_lands_in_the_repository() {
        let listed = [feature("snooze"), design("component/chip")];
        let said = r#"{"items":[],"worked":[
            {"entry":"feature:snooze","kind":"section","section":"debt","words":"It held — mostly."},
            {"entry":"design:component/chip","kind":"doc","place":" docs/contracts/design-system.md ","words":"A chip names its pull request."}
        ]}"#;
        let kept = kept(said, &listed);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].place, "docs/contracts/design-system.md");
        assert_eq!(kept[0].lands, "repository");
        assert_eq!(kept[0].kind, "design");
    }

    #[test]
    fn an_answer_with_no_worked_keeps_nothing() {
        assert!(kept(r#"{"items":[]}"#, &[feature("snooze")]).is_empty());
        assert!(kept("no JSON", &[feature("snooze")]).is_empty());
    }

    #[test]
    fn a_kept_row_is_served_with_its_retros_id_and_handed_where_it_was() {
        let mut row = kept(r#"{"items":[],"worked":[{"entry":"feature:snooze","kind":"section","section":"runs","words":"W."}]}"#, &[feature("snooze")]);
        row[0].handed_at = Some("2026-12-05T10:00:00Z".to_string());
        let served = served_by(7, row, |_, _| None);
        assert_eq!(served[0].suggestion.id, "r7:feature:snooze");
        assert!(served[0].suggestion.handed);
        assert_eq!(served[0].touched, WorkedTouched::Changed);
        assert_eq!(entry_of(7, "r7:feature:snooze"), Some("feature:snooze"));
        assert_eq!(entry_of(8, "r7:feature:snooze"), None, "an id of another retro");
        assert!(served[0].suggestion.lines.is_empty(), "a page that will not read draws no lines");
    }

    #[test]
    fn lines_to_take_out_are_a_sections_only_and_an_update_needs_words_or_lines() {
        let listed = [feature("snooze"), design("pattern/quiet-row")];
        let said = r#"{"items":[],"worked":[
            {"entry":"feature:snooze","kind":"section","section":"debt","words":"","removes":[" Old debt. ",""]},
            {"entry":"design:pattern/quiet-row","kind":"doc","place":"docs/a.md","words":"","removes":["A line."]}
        ]}"#;
        let kept = kept(said, &listed);
        assert_eq!(kept.len(), 1, "a doc with no words is dropped: {kept:?}");
        assert_eq!(kept[0].removes, ["Old debt."]);
        assert_eq!(kept[0].feature_id, "id-snooze");
        assert_eq!(nothing_to_add(&listed, &kept), ["pattern/quiet-row"]);
        let served = served_by(1, kept, |_, _| Some("Old debt.\nStill owed.".to_string()));
        assert_eq!(served[0].suggestion.change, WorkedChange::Remove);
    }

    fn marks(lines: &[WorkedLine]) -> Vec<(&str, WorkedMark)> {
        lines.iter().map(|line| (line.text.as_str(), line.mark)).collect()
    }

    #[test]
    fn a_change_is_drawn_after_the_last_line_it_takes_out_or_at_the_end() {
        use WorkedMark::{Added, Kept, Removed};
        let page = "One.\nTwo.\nThree.\n\n";
        assert_eq!(marks(&drawn(page, &["Two.".to_string()], "New.")), [("One.", Kept), ("Two.", Removed), ("New.", Added), ("Three.", Kept)]);
        assert_eq!(marks(&drawn(page, &[], "New.\nAnd more.")), [("One.", Kept), ("Two.", Kept), ("Three.", Kept), ("New.", Added), ("And more.", Added)]);
        assert_eq!(marks(&drawn(page, &["Three.".to_string(), "One.".to_string()], "")), [("One.", Removed), ("Two.", Kept), ("Three.", Removed)]);
        assert!(drawn(page, &["Gone since.".to_string()], "New.").is_empty(), "a line no longer on the page");
    }

    #[test]
    fn the_design_entries_are_the_ones_he_tagged() {
        let tag = |kind, id: &str| ipc::SessionTag { kind, id: id.to_string(), title: "Chip".to_string(), url: None };
        let message = |from, tags| SessionRow::Message {
            id: "m".into(),
            at: ipc::Instant::carried("2026-12-05T10:00:00Z"),
            from,
            text: "look".into(),
            files: Vec::new(),
            tags,
            sketches: Vec::new(),
            notice: None,
            queued: false,
            edited_at: None,
            aside: None,
            talk: None,
        };
        let thread = [
            message(SessionVoice::You, vec![tag(TagKind::Design, "component/chip"), tag(TagKind::Design, "component/chip"), tag(TagKind::Feature, "snooze")]),
            message(SessionVoice::Agent, vec![tag(TagKind::Design, "pattern/quiet-row")]),
        ];
        let found = designs(&thread);
        assert_eq!(found.iter().map(|one| one.entry.as_str()).collect::<Vec<_>>(), ["design:component/chip"]);
    }
}
