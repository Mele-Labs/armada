//! SQLite in WAL mode, migrations, retention — and **the only crate that
//! deserializes**. A Cargo-graph fact rather than a review item: the SQLite
//! dependency is scoped here alone, so nothing else *can* read a row. `ipc` is
//! the other place bytes enter the process, from the wire.
//!
//! **Query functions never return pre-filtered results**, but the parse
//! failures alongside them. v1 wrote `.filter_map(Result::ok)` after a store
//! call and dropped twenty-one real rows with no error anywhere — the bug was
//! at the call site, and a signature handing back a bare `Vec` invites it.
//!
//! **A corrupt store is refused and an empty one created**, on six checks in
//! `open.rs` that are each fatal: silently starting empty over a database that
//! exists means somebody loses work and is shown a clean slate.
//!
//! **Nothing here reads a clock.** Schema versioning is a migration list and a
//! version row, applied on open.
//!
//! **The Job tables are left, unread.** Sessions replaced Jobs; no migration
//! drops what a Job wrote, and nothing here reads or writes it. `retired`
//! holds the SQL that made them, which the frozen list still runs.

/// What Fleet told a session about the build it now runs, so it is told once.
mod build_notice;
mod devices;
mod macs;
mod error;
mod fleet_outages;
/// What a session Fleet hosts keeps beside its ledger row, and its thread.
mod hosted_sessions;
mod session_checks;
mod session_gates;
mod stop_nudges;
mod job_repairs;
mod job_values;
mod session_build;
mod session_plan;
mod session_focus;
mod session_viewed;
mod session_rail;
mod session_limit;
mod held_notices;
mod session_priority;
mod kept_looks;
mod session_snooze;
mod live_waits;
mod session_open_turn;
mod session_loadout;
mod fleet_builds;
mod job_times;
mod process_stops;
mod session_slot_waits;
mod time_summary;
mod session_turn_usage;
/// How many code searches each Job ran before its first edit, by week.
mod first_edit_searches;
mod usage_summary;
mod usage_spent;
mod usage_adjust;
mod usage_waste;
mod usage_job_timeline;
mod usage_rule_trips;
mod waiting_compactions;
/// A job's word that a Fleet notice was wrong, and the notices its replies are read against.
mod fleet_disputes;
mod bug_reports;
/// What a Job asked the Operator with `raise_conflict` and `ask_held`.
mod job_asks;
/// A project's feature library: areas, features, what Jobs wrote about them and what Fleet saw.
mod feature_changes;
/// The owner's reasons for how a project's catalog is shaped.
mod catalog_rules;
mod feature_decisions;
mod features;
/// A project's catalog moved to another project, or the part that is another repository's taken out.
mod catalog_moves;
/// When a project's librarian ran, what it read through and which parts ran.
mod librarian_asks;
mod librarian_runs;
/// The parts of a project's system map its librarian added, and what he answered.
mod system_additions;
/// What the owner asked a Job on the side, kept beside its record and never in its thread.
mod job_asides;
/// What the owner asked of a Job, sorted from his messages: asks, how each message was sorted, merges and hands.
mod story_asks;
mod session_tells;
mod session_later;
mod watches;
/// The sentences read from a reply that he marked Not a question.
mod reply_misreads;
/// The sentences read from a reply that he confirmed with thumbs up.
mod reply_confirmed;
/// The follow-ups read from a reply that he marked Not deferred.
mod later_misreads;
/// The follow-ups read from a reply that he confirmed as deferred.
mod later_confirmed;
/// The sentences of a reply a disputed walk or done reminder misread.
mod claim_misreads;
/// The changes to a workflow an agent drafted for the owner to approve.
mod workflow_changes;
mod workflow_drafts;
/// The versions a workflow has had in one place, and what a copy of one of Armada's began from.
mod workflow_versions;
/// What this Mac syncs with the shared home.
mod home_kinds;
mod home_repositories;
/// What crosses to his other Macs' Kits, and what each last agreed.
mod kit_link;
/// How the person chose to land work, per repository and kind of work.
mod delivery_picks;
mod word_asks;
/// The Jobs a person renamed, which the proposer names later Jobs from.
mod job_renames;
/// A Job's artifacts archived as stale, kept apart from their attachments.
mod artifact_archives;
mod project_artifacts;
/// The revisions of a Job's artifacts the person wrote, kept apart from their attachments.
mod artifact_owner_revisions;
/// The presses of the actions a Job's pages declare, kept apart from their attachments.
mod page_presses;
/// The casts of the votes a Job's pages declare, kept apart from their attachments.
mod page_votes;
/// The newest revision he opened of each artifact a Job made, kept apart from their attachments.
mod artifact_seen;
/// His margin threads on a Job's pages, and the rounds of margin talk sent to the Job.
mod margin_threads;
/// A Job's page moved to its own id, with everything kept by the old one.
mod page_moves;
/// The rounds of the quizzes a Job runs through Fleet.
mod quizzes;
/// Each project's first mate contract.
mod first_mate_contracts;
/// The pauses a first mate asked for on its Jobs.
mod first_mate_pauses;
mod first_mate_reminders;
/// The starts a Job asked for that wait on its project's first mate.
mod first_mate_starts;
mod first_mate_days;
mod project_holds;
/// The errands he handed a project's first mate.
mod first_mate_errands;
/// The examples a first mate wrote under the lines of what it brings him.
mod first_mate_brings_examples;
/// Every act a project's first mate made through Fleet's door.
mod first_mate_acts;
/// The notes and bug reports about Armada held for Armada's first mate, and what it did with each.
mod first_mate_notes;
/// What was said on top of a Job's For you: order, lines, withdrawals and added rows.
mod for_you;
/// The order a Job set on its open asks, and why each stands there.
mod waiting_order;
/// The sub projects the owner started from the Jobs list.
mod sub_projects;
/// A note on a screen sent to every live Job on its features, and the Job that took it.
mod note_claims;
/// A Job's live graphs and the rows of its feeds. `docs/practices/protocol/a-job-shows-a-live-graph.md`.
mod job_graphs;
/// The runs of a saved request, by the owner or a Job's agent, kept after the Job ends.
mod request_runs;
mod retention;
/// What a Job holds standing in the states of its lifecycles, and the moves between them.
mod lifecycle_instances;
/// The lifecycles and rules a Job started with, and the acts those rules planned for it.
mod job_copies;
mod job_copy_edits;
mod rule_acts;
mod secret_command_allows;
mod sign_ins;
mod plan_beads;
/// A Job's Judge readings, one an artifact, with their notes.
mod judge_readings;
mod fleet_calls;
/// The refreshes of the preview Fleet offered a Job, one a moved tip for the build.
mod preview_offers;
/// The branches Jobs offer for the owner's preview, and the Refresh row he skipped.
mod preview_offered;
/// What each offered branch told the owner to look at, kept for the build he runs.
mod build_notes;
mod notice_mutes;
/// The issue queries a person saved, per repository.
mod issue_queries;
/// The projects a person keeps, across repositories: tasks he wrote and linked issues, in order.
mod projects;
/// What a task is as an idea: its stage, the record of its moves, what a Job proposed and what it links to.
mod project_idea_facts;
mod project_ideas;
/// The pages a project keeps: an idea's, a note and a sub project's.
mod project_pages;
/// What Fleet learned for a project, which the person did not set.
mod project_learned;
/// Where each project's file is kept, and the committed Workspace files imported as projects.
mod project_places;
mod session_init;
mod session_waiting;
/// A done claim's retro, and the Job ending when its pull request merges.
mod session_done_claims;
/// A repository's Autopilot and what it picked. #2092.
mod autopilot;
mod autopilot_decisions;
mod parked_ideas;
/// What his other Macs share with this one, kept whole.
mod other_macs;
/// Acts across his Macs: what waits for one that cannot be reached, and what this Mac ran for one.
mod mac_acts;
/// The line for a slot, kept across a restart. `armada-ehhu`.
mod slot_line;
/// The cars the Check bay owes, kept across a restart.
mod check_bay_cars;
/// Kit's MCP servers, and each Manifest's word over one. `#1275`.
mod kit;
/// The 113 migrations the numbered list held, frozen.
mod legacy_migrations;
/// The SQL of migrations whose tables belong to Jobs, which are gone. Unread.
mod retired;
/// The Fleet limits a person saved, one row or none.
mod limits;
/// Main's CI on the forge, per repository, and the failed jobs of a red.
mod main_ci;
/// Which Session took each red main, and which one fixed it.
mod main_fix;
/// Commands a person always-allowed for a whole Manifest, kept here instead
/// of a commit on some Session's branch.
mod manifest_allowed;
/// Reads the `migrations/` directory; the build script includes it too.
#[cfg(test)]
mod migration_files;
/// A test's fresh store, copied from one migrated once.
mod migrated_copy;
/// What a migration is, and the table recording which names a file has had.
mod migrations;
/// The default model's step down while the plan's window is spent.
mod model_downshift;
mod open;
/// The plan's last reading, kept so a restarted Fleet can serve it.
mod plan_reading;
/// The span of ports a checkout's server run holds, and Fleet's own listener.
mod ports;
/// A person's preferences, one row per name, kept beside `limits`.
mod preferences;
/// `settings.json`, the Machine's settings file: parsed and written here, read
/// against `config`'s registry everywhere else.
pub mod settings_file;
/// What Fleet told a Session about one it follows, so it is told once.
mod linked_told;
/// Each write-clash notice Fleet sent a Job, so a restart does not send it again.
mod clash_told;
mod review_offered;
/// Each claim Fleet told a Job another holds, so a restart does not tell it again.
mod claims_told;
/// Rules kept for every Job, and which Job was told which.
mod standing_rules;
/// Two Jobs that write the same files, and the order they settled.
mod job_clashes;
/// A Job's terminals: their numbers, names, and the shell its agent last saw in each.
mod job_shells;
/// A Session dispatched to wait on another, until its condition is met.
mod run_memory;
mod session_waits;
/// How many Jobs run at once below a Job that started Jobs, where it set its own number.
mod started_places;
mod started_queue;
/// What Fleet learnt from every Session of a repository.
mod logbook;
/// What Fleet told the owner of a pull request, so it is told once.
mod pull_notice;
/// Which comments on a pull request a Job was told of, and at what edit.
mod pull_comment;
mod repositories;
/// The shape of one retro item.
mod retro;
/// What an agent said about one pull request, kept for the commit it read.
mod review_runs;
mod check_asks;
pub use check_asks::KeptCheckAsk;
mod component_proposals;
pub use component_proposals::KeptComponentProposal;
mod check_sets;
pub use check_sets::{KeptCheckCard, KeptCheckMark, KeptCheckSet};
pub mod review_lists_kept;
mod practice_catalogue;
mod walk_places;
/// The owner's notes on a pull request's lines, and which Job each was sent to.
mod pull_request_notes;
/// The head a person last left a pull request at, the files he marked viewed, and his Reviews layouts.
mod pull_review_memory;
mod row;
mod schema;
/// Every agent session a person runs and what each holds. `docs/concepts/session.md`.
mod session_ledger;
mod blank_sessions;
mod attachment_versions;
mod session_retro;
/// The retro's *What it worked with* part.
mod session_retro_worked;
/// The Finding a rescue Scout brought back from a stranded slot. Since V106;
/// its verdict and items since V107.
mod slot_rescues;
/// What Fleet did about a stranded slot on its own: told its holder, started a Scout.
mod slot_strandings;
/// Every Studio a repository keeps, with its nodes and edges. `#1285`.
mod studio;
/// Which tests reach each file in a repository. `docs/concepts/test-map.md`.
mod test_map;
/// How long each of a repository's Checks has taken.
mod timings;
/// What Fleet saw happen, for the Cockpit's timeline.
mod timeline;
/// The open pull requests' authors and files, for Who's on what. `docs/concepts/feature-catalog.md`.
mod open_pull_files;

#[cfg(test)]
mod tests;

pub use devices::{Device, PushSubscription, ThisMac};
pub use macs::{MacSaid, MacState, PairedMac};
pub use error::{DatabaseFault, OpenError, ReadError, RowError, WriteError};
pub use hosted_sessions::{KeptHosting, KeptTerminalAsk};
pub use run_memory::{KeptPlace, KeptRun};
pub use logbook::{
    logbook_words, LogEntry, LogEvidence, LogHistory, LogHow, LogKind, LogRewrite, LogSection, LogState, LogTopic,
};
pub use stop_nudges::KeptStop;
pub use session_waits::KeptWait;
pub use live_waits::KeptLiveWait;
pub use held_notices::KeptHeldNotice;
pub use standing_rules::StandingRule;
pub use session_open_turn::KeptOpenTurn;
pub use session_build::{KeptBuild, KeptTask, LandedPull, RoadAsk, RoadTimes, WorkTimes};
pub use fleet_builds::{KeptFleetBuild, KeptBuildSplit, KeptPullRequestWait, NewBuild};
pub use job_times::{KeptCheckSpan, KeptJobTime, KeptTurnTimed};
pub use session_slot_waits::KeptSlotWait;
pub use time_summary::{BuildFigures, HourFigures, HoursRead, Medians, SlowJob, SplitMs, TimeRead, Usual, DEFAULT_HOURS, DEFAULT_SLOWEST, OWNER_ASKING_TOOLS};
pub use session_turn_usage::{KeptBackground, KeptCallCarrier, KeptCallResult, KeptOpenCall, KeptToolCall, KeptReading, KeptToolResult, KeptTurnSearches, KeptTurnSpent, KeptTurnTimes, KeptTurnUsage};
pub use first_edit_searches::KeptFirstEdit;
pub use usage_spent::{SpentSplit, SpentWindowRead, UsageSpentRead, SPENT_BY, SPENT_ON, SPENT_WINDOWS};
pub use usage_adjust::{CacheEstimate, ChangeRead, CompactionEstimate};
pub use usage_waste::{UsageWasteRead, BIG_RESULT_BYTES, WasteJobRead, WasteKind, WasteKindRead};
pub use usage_job_timeline::{BucketRead, JobTimelineRead, PauseRead, WaitedOn, MOST_CONTEXT_POINTS, PAUSE_AFTER_SECONDS};
pub use usage_summary::{turn_units, DayUsage, Named, PriorUsage, UsageSplit, UsageSummaryRead, TOP_SESSIONS, UNIT_SCALE};
pub use usage_rule_trips::KeptTrip;
pub use waiting_compactions::{KeptCompaction, NextRequest};
pub use fleet_disputes::{KeptDispute, KeptNotice};
pub use bug_reports::{KeptBugFix, KeptBugReport};
pub use feature_decisions::KeptFeatureDecision;
pub use catalog_rules::{rule_act as catalog_rule_act, KeptCatalogRule};
pub use features::{
    feature_state, gist_by as feature_gist_by, link_kind as feature_link_kind, section as feature_section, KeptArea, KeptFeature, KeptFeatureFile, KeptFeatureLink,
    KeptFeatureMerge, KeptJobFeature, KeptSection,
};
pub use librarian_runs::{run_by as librarian_run_by, KeptLibrarianRun};
pub use system_additions::{addition_state, KeptAddition};
pub use job_asks::{kind as job_ask_kind, standing as job_ask_standing, JobAskPut, KeptJobAsk};
pub use job_clashes::{standing as job_clash_standing, KeptClash};
pub use job_asides::{aside_state, KeptAside};
pub use story_asks::{ask_state, message_kind, sorted_by, KeptAsk, KeptCorrection, KeptHandoff, KeptMerge, KeptMessage};
pub use story_asks::KeptQuestion;
pub use session_focus::KeptFocus;
pub use session_plan::{KeptPlan, KeptPlanChange, KeptPlanGroup, KeptPlanTask, KeptTouch};
pub use session_rail::{KeptRail, KeptStarted};
pub use session_tells::KeptTell;
pub use workflow_changes::{
    KeptWorkflowChange, NewWorkflowChange, APPROVED as CHANGE_APPROVED, CANNOT as CHANGE_CANNOT, DISMISSED as CHANGE_DISMISSED, DRAFTING as CHANGE_DRAFTING,
    FAILED as CHANGE_FAILED, READY as CHANGE_READY,
};
pub use workflow_drafts::{DraftKey, KeptDraft, KeptDraftChange, NewDraftChange, BY_AGENT as DRAFT_BY_AGENT, BY_YOU as DRAFT_BY_YOU};
pub use workflow_versions::{KeptBase, KeptVersion, NewVersion, WorkflowPlace, ORIGIN_FOUND as VERSION_FOUND, ORIGIN_PUBLISHED as VERSION_PUBLISHED};
pub use session_later::{KeptHanded, KeptLater, KeptLaterSaid};
pub use job_shells::KeptJobTerminal;
pub use watches::{KeptWatch, KeptWatchPart, KeptWatchReading, KeptWatchSetAside, KeptWatchTaken, KeptWatchVerdict, KeptWatchWhole, READINGS_KEPT};
pub use notice_mutes::LiveMutes;
pub use word_asks::KeptWordAsk;
pub use job_renames::KeptRename;
pub use artifact_archives::KeptArchive;
pub use project_artifacts::{KeptProjectArtifact, ProjectArtifactEntry, ProjectArtifactSource};
pub use artifact_owner_revisions::KeptOwnerRevision;
pub use page_presses::KeptPress;
pub use page_votes::KeptVote;
pub use artifact_seen::KeptArtifactSeen;
pub use quizzes::KeptQuizRound;
pub use first_mate_contracts::KeptFirstMate;
pub use first_mate_pauses::KeptFirstMatePause;
pub use first_mate_acts::KeptFirstMateAct;
pub use first_mate_notes::KeptFirstMateNote;
pub use first_mate_reminders::KeptFirstMateReminder;
pub use first_mate_starts::KeptFirstMateStart;
pub use project_holds::KeptProjectHold;
pub use first_mate_errands::KeptErrand;
pub use first_mate_brings_examples::KeptBringsExample;
pub use margin_threads::{KeptMarginMessage, KeptMarginNote, KeptMarginPlanSpot, KeptMarginRound, KeptMarginSuggestion, KeptMarginThread};
pub use for_you::{KeptForYouAdded, KeptForYouMark, NewForYouAdded};
pub use waiting_order::KeptWaitingPlace;
pub use sub_projects::KeptSubProject;
pub use note_claims::KeptNoteClaim;
pub use job_graphs::{KeptGraph, KeptGraphFeed, KeptGraphRowsAdded};
pub use job_repairs::KeptRepair;
pub use job_values::KeptValue;
pub use request_runs::{KeptRequestRun, NewRun, RunsAsked, StatusWanted, RUNS_KEPT};
pub use home_kinds::KeptHomeItem;
pub use kit_link::KeptKitOffer;
pub use home_repositories::KeptHomeRepository;
pub use lifecycle_instances::{KeptInstance, KeptMove, KeptRead};
pub use job_copies::{KeptCopy, KeptPiece, PieceKind};
pub use job_copy_edits::{KeptCopyMark, KeptWorkflowCopy};
pub use rule_acts::{standing as rule_act_standing, KeptRuleAct, KeptSeen, NewRuleAct};
pub use secret_command_allows::{allow_standing as secret_command_standing, KeptSecretCommands};
pub use sign_ins::KeptSignIn;
pub use plan_beads::KeptBead;
pub use judge_readings::{KeptJudgeNote, KeptJudgeReading};
pub use fleet_calls::KeptCall;
pub use preview_offers::KeptPreviewOffer;
pub use preview_offered::{KeptPreviewOffered, KeptStep};
pub use build_notes::{KeptApproved, KeptBuildNote, KeptCard, KeptLane};
pub use issue_queries::KeptIssueQuery;
pub use project_idea_facts::KeptLanded;
pub use project_ideas::{
    normalised_title, KeptIdeaLink, KeptIdeaMove, KeptIdeaProposal, KeptMoveBy, KeptMoveKind, KeptStage, KeptTaskIdea, MoveUndone,
};
pub use project_pages::{KeptPage, KeptPageKind, KeptPageRef, KeptPageWrite};
pub use projects::{
    Edited, KeptAsked, KeptHolder, KeptProject, KeptProjectRow, KeptProjects, KeptRowItem, KeptTaskIssue, KeptTaskPull, KeptTaskState, LOOSE as LOOSE_PROJECT,
};
pub use session_init::KeptInit;
pub use session_waiting::{KeptApproval, KeptClosed, KeptFirstMateReading, KeptWaiting};
pub use session_done_claims::KeptDoneClaim;
pub use session_checks::KeptSessionCheck;
pub use kept_looks::KeptLook;
pub use session_gates::{KeptGate, KeptGateChecks, KeptGateHold, CHECKS_GREEN, PLAN_APPROVED, WALK_APPROVED};
pub use test_map::{StaleTest, TestsReaching};
pub use model_downshift::KeptDownshift;
pub use autopilot::{KeptAutopilot, KeptPick};
pub use autopilot_decisions::KeptDecision;
pub use parked_ideas::KeptIdea;
pub use mac_acts::{KeptActRun, KeptQueuedAct};
pub use other_macs::{FromMac, KeptFromMac, KeptProjectAct};
pub use slot_line::KeptInLine;
pub use check_bay_cars::KeptBayCar;
pub use limits::SavedLimits;
pub use main_ci::{MainCi, MainFailedJob, MainMerge, MainState};
pub use main_fix::{MainFix, TakenBy, TakenHow};
pub use migrations::KNOWN_SCHEMA_VERSION;
pub use open::Store;
pub use ports::{PortClaim, PortClaimant};
pub use preferences::{Preferences, SavedPreferences, SHIPPED_THEME};
pub use retro::RetroLine;
pub use review_runs::{KeptReviewRun, RunPull};
pub use practice_catalogue::KeptPractices;
pub use walk_places::{HeldReviewWalk, KeptWalkPlace};
pub use pull_request_notes::KeptPullRequestNote;
pub use pull_review_memory::{KeptIgnore, KeptPullOpened, KeptReviewLayout, KeptReviewRequest, KeptSeenHead, KeptViewedFile, KeptWrittenReview};
pub use session_retro::{KeptReopened, KeptRestart, KeptSessionLesson, KeptSessionRetro};
pub use session_retro_worked::KeptWorked;
pub use attachment_versions::KeptAttachmentVersion;
pub use session_ledger::{
    AttachmentState, Holder, HolderKind, KeptAttachment, KeptSession, SessionFigures,
    SessionSearch, SessionState,
};
pub use slot_rescues::{KeptRescue, RescueState, RescueVerdict};
pub use slot_strandings::KeptStranding;
pub use studio::{StudioError, Unreadable, UnreadableContent};
pub use retention::Retention;
pub use timeline::{KeptTimeline, TimelineEntry, TimelineWindow};
mod glossary;
pub use glossary::{KeptTerm, SEED_JOB as GLOSSARY_SEED_JOB};
mod doc_drift;
pub use doc_drift::KeptDocDrift;
mod feature_upkeep;
pub use feature_upkeep::{upkeep_kind, KeptUpkeep, UpkeepFound};
mod feature_doc_checks;
pub use feature_doc_checks::KeptDocCheck;
mod feature_pictures;
pub use feature_pictures::{picture_by, KeptPicture};
mod test_cases;
pub use test_cases::{case_source, KeptCaseStep, KeptCaseVersion, KeptTestCase};
mod uat_rounds;
pub use uat_rounds::{KeptCaseRun, KeptEnvironmentChange, KeptRound, KeptRoundCase, KeptRoundSession, KeptSetUp};
mod uat_asks;
pub use uat_asks::{uat_ask_standing, KeptUatAsk, NewUatAsk};
/// What Fleet asks the person itself, in no Job's list.
mod fleet_asks;
pub use fleet_asks::{KeptFleetAsk, NewFleetAsk};
/// The Vitals page's readings, kept a day, and the log of changes to limits.
mod vitals;
pub use vitals::{KeptChanger, KeptLimitChange, KeptShare, KeptVitals, KeptWho, READINGS_KEPT_MS};
pub use open_pull_files::KeptOpenPull;

/// What a Job read before it changed a feature's files.
mod feature_reads;
pub use feature_reads::KeptJobRead;

/// The features a Job's commits named, as the commit gate saw them.
mod feature_job_named;
