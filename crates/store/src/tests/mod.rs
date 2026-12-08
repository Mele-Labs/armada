//! What this crate proves about itself: `corrupt` shows a damaged file is
//! refused rather than opened empty, `migrate` and `named_migrations` show what
//! a migration does to a file an earlier one wrote, and the rest each hold one
//! table's reads and writes across a reopen.

mod corrupt;
mod claims_told;
mod standing_rules;
mod job_clashes;
mod check_sets;
mod uat_rounds;
mod rows_from_newer;
mod devices;
mod job_shells;
mod features;
mod librarian_asks;
mod librarian_runs;
mod system_additions;
mod feature_doc_checks;
mod job_asides;
mod story_asks;
mod job_times;
mod delivery_picks;
mod live_waits;
mod first_mate_contracts;
mod first_mate_pauses;
mod first_mate_acts;
mod first_mate_notes;
mod first_mate_reminders;
mod first_mate_starts;
mod project_holds;
mod project_ideas;
mod project_idea_facts;
mod first_mate_errands;
mod first_mate_brings_examples;
mod held_notices;
mod job_values;
mod home_kinds;
mod home_repositories;
mod kit;
mod lessons;
mod limits;
mod main_ci;
mod main_fix;
mod manifest_allowed;
mod run_memory;
mod logbook;
mod migrate;
mod named_migrations;
mod on_your_words;
mod side_job_renamed;
mod slot_strandings;
mod plan_reading;
mod session_priority;
mod kept_looks;
mod ports;
mod preferences;
mod rebuilding;
mod session_build;
mod session_waiting_approves;
mod session_waiting_pictures;
mod repositories;
mod review_runs;
mod review_lists_kept;
mod practice_catalogue;
mod walk_places;
mod pull_request_notes;
mod pull_review_memory;
mod session_checks;
mod stop_nudges;
mod job_repairs;
mod session_ledger;
mod session_loadout;
mod session_turn_usage;
mod usage_rule_trips;
mod waiting_compactions;
mod fleet_disputes;
mod bug_reports;
mod review_offered;
mod other_macs;
mod usage_summary;
mod usage_spent;
mod usage_adjust;
mod usage_waste;
mod usage_job_timeline;
mod session_plan;
mod session_focus;
mod session_gates;
mod session_rail;
mod session_tells;
mod session_later;
mod session_done;
mod session_init;
mod session_so_far;
mod later_marks;
mod claim_misreads;
mod workflow_changes;
mod workflow_versions;
mod workflow_drafts;
mod notice_mutes;
mod word_asks;
mod job_renames;
mod margin_threads;
mod quizzes;
mod request_runs;
mod lifecycle_instances;
mod job_copy_edits;
mod job_rules;
mod plan_beads;
mod judge_readings;
mod fleet_calls;
mod preview_offers;
mod preview_offered;
mod session_open_turn;
mod issue_queries;
mod projects;
mod project_learned;
mod settings_file;
mod studio;
mod studio_authors;
mod studio_files;
mod studio_forge;
mod studio_runs;
mod studio_sketches;
mod studio_unfrozen;
mod studio_zones;
mod test_map;
mod time_summary;
mod timeline;
mod timings;
mod watches;
mod job_graphs;
mod tmp;

use core_model::{Timestamp, Ulid};

use crate::Store;
pub use tmp::TempDir;

pub fn ulid(value: &str) -> Ulid {
    Ulid::carried(value)
}

pub fn at(value: &str) -> Timestamp {
    Timestamp::from_rfc3339(value)
}

pub fn open(dir: &TempDir) -> Store {
    Store::open_migrated_copy(&dir.db()).expect("a fresh store opens")
}
mod autopilot_boxes;
mod autopilot_decisions;
mod slot_line;
mod check_bay_cars;
mod sleep_folded;
mod vitals;
