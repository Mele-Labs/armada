//! Where he left off, as the file beside the list's own keeps it between runs: the Job open, and for each Job the tab in
//! front of its top pane and its thread's, and where the thread was scrolled up. The Job view reads and writes it; the
//! Jobs list reads which Job to open again.

use std::collections::BTreeMap;
use std::path::PathBuf;

use gpui::App;

use crate::log::Note;

/// The file's name, beside `native-deck`.
const FILE: &str = "native-place";

/// Where one Job was left.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Spot {
    /// The tab in front of the top pane, by the zone's id.
    pub top: Option<String>,
    /// The tab in front of the thread's pane where it is not the thread: its kind and key.
    pub row: Option<(String, String)>,
    /// The thread's top item by id and how far into it, where it was scrolled up.
    pub scroll: Option<(String, i32)>,
}

/// What is kept: the Job open, and each Job's spot.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Kept {
    pub open: Option<String>,
    pub jobs: BTreeMap<String, Spot>,
}

/// A word that fits on a line of the file.
fn plain(word: &str) -> bool {
    !word.is_empty() && !word.contains(['\t', '\n', '\r'])
}

impl Kept {
    pub(crate) fn text(&self) -> String {
        let mut lines = Vec::new();
        if let Some(open) = self.open.as_ref().filter(|open| plain(open)) {
            lines.push(format!("open\t{open}"));
        }
        for (job, spot) in self.jobs.iter().filter(|(job, _)| plain(job)) {
            if let Some(top) = spot.top.as_ref().filter(|top| plain(top)) {
                lines.push(format!("top\t{job}\t{top}"));
            }
            if let Some((kind, key)) = spot.row.as_ref().filter(|(kind, key)| plain(kind) && plain(key)) {
                lines.push(format!("row\t{job}\t{kind}\t{key}"));
            }
            if let Some((item, offset)) = spot.scroll.as_ref().filter(|(item, _)| plain(item)) {
                lines.push(format!("scroll\t{job}\t{item}\t{offset}"));
            }
        }
        lines.join("\n")
    }

    /// What `text` holds; a line it cannot read is passed over.
    pub(crate) fn from_text(text: &str) -> Kept {
        let mut kept = Kept::default();
        for line in text.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            match parts.as_slice() {
                ["open", job] if plain(job) => kept.open = Some(job.to_string()),
                ["top", job, zone] if plain(job) && plain(zone) => kept.jobs.entry(job.to_string()).or_default().top = Some(zone.to_string()),
                ["row", job, kind, key] if plain(job) && plain(kind) && plain(key) => kept.jobs.entry(job.to_string()).or_default().row = Some((kind.to_string(), key.to_string())),
                ["scroll", job, item, offset] if plain(job) && plain(item) => {
                    if let Ok(offset) = offset.parse::<i32>() {
                        kept.jobs.entry(job.to_string()).or_default().scroll = Some((item.to_string(), offset));
                    }
                }
                _ => {}
            }
        }
        kept
    }

    /// What the file holds; nothing where it holds none or cannot be read.
    pub(crate) fn read() -> Kept {
        file().and_then(|path| std::fs::read_to_string(path).ok()).map(|text| Kept::from_text(&text)).unwrap_or_default()
    }
}

fn file() -> Option<PathBuf> {
    crate::jobs::deck_file().map(|deck| deck.with_file_name(FILE))
}

pub(crate) fn write(text: &str) {
    let Some(path) = file() else { return };
    if let Err(why) = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&path, text)) {
        Note::warn("where he left off was not kept").field("why", why.to_string()).emit();
    }
}

/// The place a walk's reopen hands to the screen it builds, as the file hands it to a restart.
#[derive(Clone)]
pub(crate) struct Reopened(pub Kept);

impl gpui::Global for Reopened {}

/// The place a walk holds for the screen it builds next, left in place for the Jobs list to read.
pub(crate) fn reopened(cx: &App) -> Option<Kept> {
    cx.try_global::<Reopened>().map(|held| held.0.clone())
}

/// The Job kept open at the last run, for the list to open once Fleet lists it.
pub(crate) fn kept_open() -> Option<String> {
    Kept::read().open
}

/// The Job a walk's reopen left open, for the screen it builds to open again.
pub(crate) fn reopened_job(cx: &App) -> Option<String> {
    reopened(cx).and_then(|kept| kept.open)
}
