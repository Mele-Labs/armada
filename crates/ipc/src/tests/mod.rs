//! What the wire must keep true: the DTOs a Bridge reads.
//!
//! The DTOs round-trip, a spelling the domain does not have is refused rather
//! than defaulted, and **an unknown field does not break a parse** — the last
//! is the one a review cannot check by reading, is the whole basis of the
//! minor-skew row, and would break silently the day somebody added
//! `deny_unknown_fields` for tidiness. Each module below holds one subject's
//! share of that.

/// An empty optional field leaves no key rather than a `null`.
mod absent;
mod page_messages;
mod margin_wire;
mod prototype_part;
mod item_forms;
mod bug_reports;
mod debug_report;
mod features;
mod handoffs;
mod harness_choice;
mod lifecycles;
mod piece_saving;
mod accounts;
mod notice_mutes;
mod started_jobs;
mod annotations;
mod building;
/// Fleet's health answer: the disk is an addition an older Fleet does not send.
mod health;
mod title_bar_views;
/// The allowlist rows and the Kit changes.
mod commanding;
/// One Job, whole: the step rows, the gates' answers and the fields a Board
/// row leaves behind.
/// One entry added to a document this crate did not write.
mod document;
/// A draft put to the person: the call, the row open and settled, and the item it waits as.
mod drafts;
mod for_links;
/// The agent's door: a tool call becomes a request on the HTTP surface, and an
/// answer too large to carry says so.
mod door;
/// A text answer over the door's cap, read in parts through the same tool.
mod door_parts;
mod job_cli;
/// What the stream carries, under the names `operations/` declares.
mod events;
mod session_wire;
/// A run item names the Mac its command is for.
mod waiting_mac;
/// An item carries the first mate's reading of it.
mod first_mate_reading;
mod message_edits;
mod issue_reading;
/// A refused body names its whole shape.
mod shape;
mod show_file;
/// A Job's Now: a Drone's activity, issues, waiting, answer modes, Check acts.
mod thought;
/// A Job's timeline, in the three shapes a row can be.
mod limits;
mod judge;
mod asides;
mod pull_review_lists;
mod pull_review_memory;
mod review_runs;
mod pr_checks;
mod layout;
mod key_bindings;
mod kit_pieces;
mod time_format;
mod motion;
mod home_layout;
/// Where Jobs' time went: a figure nobody produced is an absent key.
mod time_summary;
mod mods;
/// A files answer carries folders only where folders were asked for.
mod files_found;
mod session_branch_patch;
mod preferences;
mod option_pictures;
mod projects;
mod settings;
/// The one DTO on this seam a peer *writes*, and what it refuses.
mod protocol_id;
/// A thing said on a pull request: its id, and an edit and a bot only where there is one.
mod pull_request_entries;
/// The forge's verdict on a merge, and `unknown` from a Fleet that never sent it.
mod pull_request_merge_state;
/// A given-back worktree, and the absent halves Bridge reads as absent.
/// A person's run: the two kinds it streams under, and the record it leaves.
mod rehearsal;
/// A repository to clone, as Bridge spells it.
mod repositories;
mod requester;
/// Requests' file and wire: a secret's value is in no answer and no file.
mod requests;
mod app_runs;
mod servers;
mod shared_home;
/// The laps a run of a Check recorded, as the file that carries them from the forge.
mod test_map;
mod session_activity;
mod session_build;
mod loadout;
/// A pinned note: flat alone, and in order in a batch.
mod session_notes;
mod session_plan;
mod session_run_message;
mod session_system;
mod job_dispatch;
mod session_starts;
mod session_summaries;
/// A Studio's graph, and the relation no proposal may name.
mod studio;
mod studio_sketch;
mod studio_zones;
/// A system map with a feature lit, and one from before `lit`.
mod system_map;
/// The Board row, and the redaction it exists for.
mod timeline;
mod bay_history;
/// Walk notes: absent where empty, so a 23.17 peer sees nothing new.
mod window_asks;
mod part_questions;
mod blocks;
/// A plugin's card, read and put in its place by what the plugin answered.
mod plugin_blocks;
/// A draft's blocks and their Markdown, each read back as the other.
mod block_markdown;
mod item_notes;
mod sketch;
mod sketch_answers;
mod document_answers;
mod step_reading;
mod taught_mods;
mod watch_wire;
mod graph_wire;
/// A Job's terminals: the IDs on the bodies, answers and events, the list and the rename.
mod terminal_wire;
mod workflow_changes;
/// A draft of a workflow or a piece, its changes and Publish.
mod workflow_drafts;
/// The versions of a workflow in a place, a revert, and what a copy was based on.
mod workflow_versions;
/// Moving running Jobs to a new version of a workflow: who a publish pinned, who is affected, and the move.
mod workflow_migrating;
/// Where a workflow is kept: the words, and a project's object.
mod workflow_scope;
mod values_merging;
mod workflows_off;
mod autopilot_boxes;
mod review_calls;
mod vitals;
mod done_claims;
