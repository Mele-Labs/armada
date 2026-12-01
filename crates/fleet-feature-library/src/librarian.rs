//! The librarian: Fleet work that keeps a project's catalog current. `docs/concepts/feature-catalog.md`, *Librarian*.
//!
//! **On demand until the owner says otherwise.** `features.librarianRuns` ships as `on_press`, and under it nothing here
//! starts a run: [`Fleet::librarians_due`] returns before it looks at a project. A press of Catch up is `run_librarian`.
//! `after_merges` and `nightly` are read only where the owner has set them, and a word that is neither reads as `on_press`.
//!
//! **This is the frame.** A run keeps its record (`librarian_runs`) and does the enabled parts that are built: a later group
//! adds its part to [`BUILT`] with the work it does. **A part that writes with a model spends from the night's share**
//! (`features.librarianModelShare`, in model calls for one project, a night being the machine's local midnight to midnight),
//! and where the share is spent the part is left out and the run says so.

use config::settings::{self as keys, Resolved};
use ipc::{Instant, LibrarianPart, LibrarianState};

use super::librarian_gists;
use super::librarian_steps as steps;
use super::upkeep;
use store::{feature_link_kind, librarian_run_by, Store, WriteError};

use crate::Library;

/// When the librarian runs without a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runs {
    /// Only on a press. What ships, and what any word Fleet cannot read means.
    OnPress,
    /// After a merge it has not read through.
    AfterMerges,
    /// Once in twenty-four hours.
    Nightly,
}

impl Runs {
    pub fn from_word(word: &str) -> Runs {
        match word {
            "after_merges" => Runs::AfterMerges,
            "nightly" => Runs::Nightly,
            _ => Runs::OnPress,
        }
    }

    pub fn by(self) -> &'static str {
        match self {
            Runs::OnPress => librarian_run_by::PRESS,
            Runs::AfterMerges => librarian_run_by::AFTER_MERGES,
            Runs::Nightly => librarian_run_by::NIGHTLY,
        }
    }
}

/// What `features.librarian*` say, read at one instant with the other live dials.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Librarian {
    pub runs: Runs,
    /// The enabled parts, in the order they run.
    pub parts: Vec<LibrarianPart>,
    /// How many model calls a night may spend: `features.librarianModelShare`.
    pub model_share: u32,
    /// How many model calls his asks may spend in a night, apart: `features.librarianAskShare`.
    pub ask_share: u32,
}

impl Librarian {
    /// As it ships: on press, every part, twenty calls a night and forty for asks.
    pub fn shipped() -> Librarian {
        Librarian { runs: Runs::OnPress, parts: LibrarianPart::ALL.to_vec(), model_share: 20, ask_share: 40 }
    }

    pub fn overlaid_by(&self, settings: &Resolved) -> Librarian {
        Librarian {
            runs: settings.chosen(keys::LIBRARIAN_RUNS).map_or(self.runs, |word| Runs::from_word(&word)),
            parts: settings
                .chosen(keys::LIBRARIAN_PARTS)
                .map_or_else(|| self.parts.clone(), |names| LibrarianPart::ALL.into_iter().filter(|part| names.iter().any(|name| name == part.name())).collect()),
            model_share: settings.chosen(keys::LIBRARIAN_MODEL_SHARE).map_or(self.model_share, |n| u32::try_from(n).unwrap_or(0)),
            ask_share: settings.chosen(keys::LIBRARIAN_ASK_SHARE).map_or(self.ask_share, |n| u32::try_from(n).unwrap_or(0)),
        }
    }
}

/// The parts that have work behind them. Drift's is its free half: the model half runs only on a press of Check
/// (`check_docs`). Links and Retire share one free step, which reads features and linked docs against the code.
pub const BUILT: &[LibrarianPart] = &[LibrarianPart::Links, LibrarianPart::Drift, LibrarianPart::Retire, LibrarianPart::SinceYouLooked, LibrarianPart::Gists, LibrarianPart::Pictures];

pub const A_DAY_MILLIS: i64 = 24 * 60 * 60 * 1000;

/// A press while the project's librarian is running.
pub const RUNNING: &str = "fleet.librarian_running";

/// Where `project`'s librarian stands: its last run, and the merges Fleet kept for its features since.
pub fn state_of(store: &Store, project: &str) -> Result<LibrarianState, WriteError> {
    let last = store.librarian_last_run(project)?;
    let mut merges = store.project_links(project, feature_link_kind::MERGE)?;
    // Oldest first, a pull request once however many features it touched.
    merges.reverse();
    let mut seen = std::collections::BTreeSet::new();
    let merged: Vec<(u64, String)> =
        merges.into_iter().filter_map(|link| link.target.parse::<u64>().ok().map(|number| (number, link.at))).filter(|(number, _)| seen.insert(*number)).collect();
    Ok(match last {
        None => LibrarianState { last_run: None, read_through: None, merged_since: merged.into_iter().map(|(number, _)| number).collect(), steps: Vec::new(), running: None },
        Some(run) => LibrarianState {
            last_run: Some(Instant::carried(run.ran_at)),
            read_through: Some(run.through_pr).filter(|number| *number > 0),
            merged_since: merged.into_iter().filter(|(_, at)| at.as_str() > run.through_at.as_str()).map(|(number, _)| number).collect(),
            steps: Vec::new(),
            running: None,
        },
    })
}

/// What the steps of `project` read, from the store.
pub fn counts_of(store: &Store, project: &str, docs: usize) -> Result<steps::Counts, WriteError> {
    let gaps = librarian_gists::lacking(store, project)?.len().min(librarian_gists::MOST_DOCS);
    Ok(steps::Counts { docs, features: upkeep::checked_count(store, project)?, gaps })
}

impl Library {
    /// The night `at` falls in, as this machine's local date: `2026-11-18`. A night is local midnight to midnight.
    pub async fn night_of(&self, at: &str) -> String {
        let reading = fleet_context::clock::local_reading(core_model::Timestamp::from_rfc3339(at.to_string()).epoch_millis().unwrap_or(0)).await;
        format!("{:04}-{:02}-{:02}", reading.year, reading.month, reading.day)
    }
}

impl Library {
    /// The night it is now, which a night's share of model calls is counted by.
    pub async fn librarian_night(&self) -> String {
        self.night_of(self.ctx.now().as_str()).await
    }
}
