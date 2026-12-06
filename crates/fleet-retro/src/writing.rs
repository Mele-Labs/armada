//! The shared half of writing a retro: the two prompt texts both calls are
//! given, and reading a model's answer back as items held to the record.
//! `session_writing` has the call itself.

use std::collections::BTreeSet;

use core_model::LessonReader;
use ipc::RetroWritten;
use store::RetroLine;

use crate::serving::parsed_session;

/// Where a fix lands, in the words both calls are given: what ships as
/// `prompts.retroWhereFixesLand`.
pub const LANDS_IN: &str = "\
         Say separately where the fix for each item lands, as `lands_in`. It is exactly one \
         of three, and it is a different question from whose way it got in:\n\
         - `armada`: Armada itself, the app that ran the job. For example the gate measured \
         the job's change against the wrong base, ruled a check failed without confirming \
         it, or showed an agent running after it had ended.\n\
         - `kit`: the tools the agent was given: its skills, MCP servers, sub-agents, agent \
         files, plugins, commands, the list of commands it is allowed to run, and the list \
         of models. For example a command the agent was refused, or had to ask a person to \
         allow.\n\
         - `manifest`: the repository the job worked on: its `armada.yml` (its checks, \
         commands, places and when each runs), its tests and its code. For example a test \
         that waits a fixed number of seconds, or a check that runs every test on a change \
         to documentation alone.\n\
         An item names one place. Where a fix would land in two, write two items.\n\n";

/// The three texts of an item, the Kit change and how to write them, in the words both calls are given:
/// what ships as `prompts.retroHowToWrite`.
pub const TEXTS: &str = "\
         Each item has three texts:\n\
         - `title`: a headline of about eight words, with no period.\n\
         - `what`: one or two short sentences saying what happened and to whom.\n\
         - `fix`: one sentence naming what to change and where.\n\n\
         A `kit` item may also carry a `change`, and only when its fix is to allow a command \
         the record shows the agent was refused. Name that refusal by its `cite`, and Armada \
         reads the command from the record: \
         {\"kind\":\"allow_command\",\"refusal\":\"refusal:2\"}. Never write the command \
         yourself. Add `\"command\"` only to allow a shorter start of what was refused, such \
         as `grep -a -c`, and it must be the first words of what the refusal tried. Leave \
         `change` out of every other item.\n\n\
         How to write the three texts. A person reads them, and has rejected text that \
         sounds machine written:\n\
         - Short sentences with concrete facts: names, files, counts, durations.\n\
         - Plain verbs: is, has, ran, wrote. Not \"serves as\" or \"stands as\".\n\
         - No dashes of any kind. Use a period or a comma. A hyphen inside a word is fine.\n\
         - No \"not X but Y\", \"not just X\" or \"this is not about X\". Say what is.\n\
         - No lists of three for rhythm. Name the items that exist.\n\
         - No stock words: crucial, key, pivotal, robust, delve, landscape, highlight, \
         underscore, ensure, additionally, valuable, testament.\n\
         - No trailing phrases such as \"highlighting\", \"ensuring\" or \"reflecting\".\n\
         - No vague \"associated with\", \"linked to\" or \"related to\". Name the relation.\n\
         - No one line closer, and no sentence that repeats the one before it.\n\
         - `what` must not restate `title`. Its first sentence adds a fact the title lacks.\n\
         - No advice in `what`. The change goes in `fix`.\n\
         - No hedges such as \"could potentially\" or \"may arguably\".\n\
         - Active voice. Say who acted.\n\
         - `fix` is one imperative sentence, such as \"Fetch main before the gate measures.\"\n\
         - No filler: no opening that announces the point and no sentence about significance.\n\n";

/// Whether a text holds a dash: an em dash, an en dash, a spaced hyphen or a
/// double hyphen. **The owner's rule for what a retro says**, and a hyphen
/// inside a word is not one.
pub(crate) fn dashed(text: &str) -> bool {
    text.contains('\u{2014}')
        || text.contains('\u{2013}')
        || text.contains(" - ")
        || text.contains("--")
}

/// The JSON object a retro call answered with, read. **Only the first whole
/// object**: a model that writes a second one, or prose holding a `}`, after it
/// lost the whole retro (armada-n4vn).
pub(crate) fn answer_of(said: &str) -> Result<RetroWritten, String> {
    let from = said.find('{').ok_or("there is no JSON object in it")?;
    let to = first_object_end(&said[from..]).ok_or("there is no JSON object in it")?;
    ipc::decode("retro", said[from..from + to].as_bytes()).map_err(|why| why.to_string())
}

/// The byte just past the `}` that closes the object `text` opens, braces
/// inside strings left out.
fn first_object_end(text: &str) -> Option<usize> {
    let (mut depth, mut in_string, mut escaped) = (0usize, false, false);
    for (at, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if in_string => escaped = true,
            '"' => in_string = !in_string,
            '{' if !in_string => depth += 1,
            '}' if !in_string => {
                depth -= 1;
                if depth == 0 {
                    return Some(at + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// The items an answer names, each held to the record: an item citing nothing
/// the record holds is dropped, and so is one that lacks a title, what or fix,
/// one with a dash in any of them, and one that names no place its fix lands.
/// **The place is never defaulted**: a guess would list it under a place the
/// model did not choose.
///
/// An item that repeats one of `resolved`, the ids the model was handed, names it and comes first.
pub fn read(
    said: &str,
    known: &BTreeSet<String>,
    resolved: &BTreeSet<String>,
) -> Result<Vec<RetroLine>, String> {
    let written = answer_of(said)?;
    let mut lines: Vec<RetroLine> = written
        .items
        .into_iter()
        .filter_map(|item| {
            let evidence: Vec<String> = item
                .evidence
                .into_iter()
                .filter(|cited| known.contains(cited))
                .collect();
            let lands_in = item.lands_in?;
            let title = item.title.trim().to_string();
            let what = item.what.trim().to_string();
            let fix = item.fix.trim().to_string();
            let written = [&title, &what, &fix]
                .iter()
                .all(|text| !text.is_empty() && !dashed(text));
            (!evidence.is_empty() && written).then(|| RetroLine {
                change: None,
                whose: item.who.domain(),
                title: Some(title),
                said: what.clone(),
                what: Some(what),
                fix: Some(fix),
                evidence,
                lands_in: Some(lands_in.domain()),
                reader: Some(item.reader.map_or(LessonReader::Owner, |reader| reader.domain())),
                repeats: item
                    .repeats
                    .filter(|id| resolved.contains(id))
                    .and_then(|id| parsed_session(&id))
                    .map(|(_, retro, ordinal)| (retro, ordinal)),
            })
        })
        .collect();
    lines.sort_by_key(|line| line.repeats.is_none());
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(title: &str, more: &str) -> String {
        format!(
            "{{\"who\":\"fleet\",\"lands_in\":\"armada\",{more}\"title\":\"{title}\",\"what\":\"It ran twice.\",\"fix\":\"Run it once.\",\"evidence\":[\"ask:1\"]}}"
        )
    }

    fn lines(items: &[String]) -> Vec<RetroLine> {
        let known = ["ask:1".to_string()].into();
        let resolved = ["01EARLIER-r7-2".to_string()].into();
        read(&format!("{{\"items\":[{}]}}", items.join(",")), &known, &resolved).expect("it reads")
    }

    #[test]
    fn an_item_names_its_reader_and_one_that_names_none_is_the_owners() {
        let read = lines(&[
            item("A gotcha", "\"reader\":\"future_jobs\","),
            item("A habit", "\"reader\":\"first_mate\","),
            item("A fault", ""),
            item("A guess", "\"reader\":\"everyone\","),
        ]);
        let readers: Vec<_> = read.iter().map(|line| line.reader).collect();
        assert_eq!(readers, [Some(LessonReader::FutureJobs), Some(LessonReader::FirstMate), Some(LessonReader::Owner)], "a reader that is none of the three is no item");
    }

    #[test]
    fn an_item_that_repeats_a_resolved_one_comes_first_and_an_id_off_no_list_is_left_off() {
        let read = lines(&[
            item("A new one", ""),
            item("A made up one", "\"repeats\":\"01OTHER-r1-0\","),
            item("A stale base", "\"repeats\":\"01EARLIER-r7-2\","),
        ]);
        let read: Vec<_> = read.iter().map(|line| (line.title.as_deref().unwrap_or(""), line.repeats)).collect();
        assert_eq!(read, [("A stale base", Some((7, 2))), ("A new one", None), ("A made up one", None)]);
    }

    #[test]
    fn an_answer_reads_its_first_object_and_leaves_what_follows() {
        let first = format!("{{\"items\":[{}]}}", item("A brace } in a title", ""));
        let said = format!("Here it is:\n{first}\n{{\"items\":[]}}\nAnd a note {{with braces}}.");
        let written = answer_of(&said).expect("the first object reads");
        assert_eq!(written.items.len(), 1, "the second object and the prose after it are left");
        assert_eq!(written.items[0].title, "A brace } in a title");
    }
}
