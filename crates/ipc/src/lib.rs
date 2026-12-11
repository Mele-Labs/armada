//! The wire vocabulary, as DTOs rather than domain types.
//! `From<core_model::Job> for ipc::JobSummary` at the Fleet boundary is where
//! redaction becomes an explicit, visible step. **A domain type on the wire is
//! a redaction decision nobody made.**
//!
//! `ProtocolId` is a hash `build.rs` takes of these types, the operation
//! inventory and the route table, and `scripts/protocol-id` takes the same hash
//! from a tree that has not been built.
//! Pocket's TypeScript for the types it reads is generated from this crate by
//! `cargo xtask verify-wire` and checked in under `apps/pocket/src/wire/`, so a
//! change here that leaves it stale fails the gate.
//! This is one of two crates permitted to deserialize.
//!
//! **The conversion lives here rather than in Fleet.** The *decision* is
//! Fleet's, since Fleet is the only caller, but the `impl` cannot be: neither
//! `core_model::Job` nor `ipc::JobSummary` belongs to `fleet`, so the orphan
//! rule puts every `From` at this boundary here. What Fleet keeps is which
//! conversion to call and what to pass it.
//!
//! **Nothing here restates a spelling.** `core-model` carries an
//! `as_wire`/`from_wire` pair beside every enum and the wire value **is** the
//! registry key, so every closed set below spells the domain value through it.
//! There is no variant-to-string `match` here — the defect just removed from
//! `store`, and the one a second vocabulary always becomes.
//!
//! **Not the full protocol surface.** `crates/ipc/operations/` inventories
//! every operation; the types here serve what M1 needs, and a command adds a
//! type only where a Job is not what it answers with.

/// The account a machine is signed in to, its profiles, and the sign-in in flight.
mod accounts;
/// A note Bridge's annotation layer wrote, marked done by the session it was sent to.
pub mod annotations;
/// A form's edits to `armada.yml`, as edits — the half of Journey 9's *Editing*
/// that changes only the lines it touches.
mod amending;
/// The build Fleet runs on, where it stands against `main`, and the request that
/// moves it. **Fleet-wide, and not a Job's field.**
mod building;
/// The branches Jobs offer for the owner's preview, and the Refresh row built from them.
mod preview;
/// A scout's run, as its Finding records it, and the acts that start and stop one.
/// `#1292`.
mod capturing;
mod checks;
/// An agent's word that a Fleet notice was wrong, and the review that settles it.
mod disputes;
/// An agent's report that Armada itself got something wrong, kept on this Mac.
mod bug_reports;
/// `raise_conflict`, `ask_held` and `withdraw_held`, the things a Job may send the Operator and take back.
mod job_asks;
/// A project's feature library: areas, features, their sections and links.
mod features;
/// A note on a screen sent to its features' live Jobs, and the Job that claims it.
mod note_claims;
/// Areas made, renamed, split and merged, his rejects, and the rules his reasons became.
mod catalog_rules;
mod librarian;
mod librarian_asking;
mod doc_checks;
mod feature_pictures;
/// A feature's test cases, and a sub project goal's.
mod test_cases;
/// A UAT round, its session Jobs, their evidence and his sign-off.
mod uat_rounds;
mod library_start;
/// Groups of Jobs the owner named in the Jobs list.
mod sub_projects;
mod done_claims;
/// Workspaces, lifecycles and rules, and where a Job's tickets, pull requests and deploys stand. Reads only.
mod lifecycles;
/// Saving and deleting one lifecycle, rule or autonomy default in Kit.
mod piece_saving;
mod piece_drafts;
mod workflow_drafts;
mod workflow_versions;
mod workflow_migrating;
mod codec;
/// A body's whole shape, read off its type, for a refusal to name.
pub mod shape;
/// A command a Drone was not given, and what a person answers about it. **Two
/// paths to one answer** — while the Drone waits, or after the Job stopped.
mod commanding;
/// A copy of a person's own piece committed on a Job's branch.
mod committing;
/// One Manifest as Fleet resolved it, past the summary a picker reads.
mod configured;
/// One entry written into a JSON document Armada does not own. Here for
/// `codec`'s reason: bytes nobody in this process typed.
pub mod document;
/// The agent's door: the MCP half of the HTTP surface, and the tool set
/// `build.rs` emits from `operations/`'s own `agent_access` column.
pub mod door;
/// `armada job`'s half of the door: the list it asks for, the call it makes and the answer it reads.
pub mod job_cli;
/// Whether the repository still has what `armada.yml` names. **A read of the
/// repository**, where `reading` is a read of the file — a `run` line naming a
/// deleted script parses perfectly and says nothing.
mod drift;
/// What the Workflows page reads beside a definition's text, and its acts on a copy.
mod workflow_page;
mod workflow_strip;
/// A Job's own copy of its workflow, lifecycles and rules, and what was changed in it.
mod job_copy;
/// A change to a workflow an agent drafts for the owner to approve.
mod workflow_changes;
/// The Manifest file itself, read and written — the half of Journey 9's
/// *Editing* a person acts with, where `reading` is the half that reports.
mod editing;
mod enums;
mod error;
mod event;
/// The text of Copy debug report, and the reading of Fleet's log it holds names from.
pub mod debug_report;
pub mod log_trouble;
/// What `search_files` found under the checkout, for the `@` mention popup.
mod files;
/// A file in any copy, read and saved for the native file viewer.
mod file_copies;
mod session_branch;
/// What Fleet can say about its own health, and what it cannot. **Not
/// Doctor**, whose grid is ten modules and is not built.
mod health;
/// A call a Job made that its person's settings do not cover.
mod call;
/// The Operator's first shortlist of Jobs for words a person typed, and the words sent on.
mod thought;
/// What happened across the Fleet and when, for the Cockpit's timeline.
mod timeline;
/// Who held a slot and what was checked out in it, for the side panel's Bay.
mod bay_history;
/// A Job's processes, their load, its worktrees and logs, and ending one process.
mod session_system;
/// What Fleet is holding disk for, and the test each one did not pass.
/// **A piloted worktree is not on this wire at all** — `#367`.
mod holding;
/// A session Bridge hosts: its commands, its thread and the gate its first
/// write goes through. `docs/concepts/session.md`.
mod hosted_sessions;
mod ids;
/// A Job's thread as a screen draws it, folded by Fleet: `get_job_thread` and `job_thread.tail`.
mod job_thread;
/// The state a Jobs-list row draws, on `SessionRecord::mark`.
mod job_mark;
/// Whether a Job offers Compact, on `SessionRecord::compact`.
mod job_compact;
/// A Job's lanes as a screen draws them, on `SessionRecord::lanes`.
mod job_lanes;
/// How full a limit is, as a ring draws it: `RingBand`.
mod ring_band;
/// When the person was last in a Job: `view_session`, and `SessionRecord::viewed_at`.
mod job_viewing;
/// The merge line as a screen draws it, read by Fleet: `get_merge_line_view` and `merge_line_view.changed`.
mod merge_line_view;
/// What calls the person and which of it he has not opened, read by Fleet: `get_calls`, `calls.changed` and `open_call`.
mod standing_calls;
/// The Cockpit's flight controls a person arranged in Kit, and a shell action run from one.
mod flight_controls;
/// Pieces made into a package, read, and added to the person's own Kit.
mod sharing;
/// A repository's open issues, as Fleet read them. #91.
mod issues;
/// What names an issue a Session works on, the forge's number or a tracker's key, and `claim_issue`.
mod issue_reference;
mod issue_queries;
/// Projects: per repository, tasks a person wrote and issues he linked, in order.
mod project_store;
mod metrics;
mod project_board;
/// A project's system map: its parts, how they reach each other, and what Fleet knows of each.
mod system_map;
mod projects;
/// An idea is a project's task row grown: its stage, who moved it, what it links to.
mod project_ideas;
/// A project's pages: ideas', notes and sub projects', each a block document.
mod project_pages;
/// The values a person sets for how work behaves, and each with the layer it came from.
mod values;
mod values_merging;
/// Kit's MCP servers and each Manifest's word over one (`#1275`), and the
/// setup a person already works with, read to be shown (`#1491`).
mod kit;
/// A Kit piece's file read, saved and opened elsewhere. `docs/concepts/kit.md`.
mod kit_files;
/// Fleet's three changeable limits. **A value out of range does not decode.**
mod limits;
/// The merge line of each served repository, as Fleet serves it.
/// A possible `armada.yml` per workspace, and the edits and Write that finish it.
mod manifest_proposal;
mod merge_hub;
mod merge_line;
/// `layout.json`: what a layout mod or the owner's own choice may say. `docs/concepts/layout-mods.md`.
pub mod layout;

/// The owner's key bindings: which keys an act answers in place of the registry's. `docs/concepts/key-bindings.md`.
pub mod key_bindings;
/// Armada's own tools a person asks the agent for from the message box. `crates/core-model/domain/ask_tools.toml`.
pub mod ask_tools;
/// The kinds of Job a person's words are, and the workflow each starts on. `crates/core-model/domain/story_kinds.toml`.
pub mod story_kinds;
/// How the owner has Bridge draw a time: three switches. `docs/concepts/machine.md`.
pub mod time_format;
/// A graph a Job puts in its thread, as a subset of Vega-Lite, and the one reader of it.
pub mod graph;
/// A document written as blocks, which Bridge draws natively: `write_document`.
pub mod blocks;
/// A Job's live graphs: the acts that show, feed and withdraw one, and `list_graphs` and `graphs.changed`.
mod graphs;
/// How fast Bridge moves: the seconds one turn of the busy ring takes. `crates/ipc/src/motion.rs`.
pub mod motion;
/// The Cockpit home's layout, a grid of blocks kept per user. `docs/practices/protocol/projects.md`, *The Cockpit home's layout*.
pub mod home_layout;
/// The folders every session may reach past its slots, and the ones it may not. `docs/concepts/session.md`.
pub mod reach_folders;
/// The workflows switched off, for the machine and for one repository. `crates/config/settings.toml`, *Workflows switched off*.
pub mod workflows_off;
/// Mods: a directory on this machine that changes how Bridge looks.
mod mods;
/// Where two agents' changes in one repository conflict. `docs/concepts/fleet.md`, *Write clashes*.
mod clashes;
/// What each served repository holds and where each agent is changing it, for the deck's map.
/// `docs/concepts/fleet.md`, *The territory*.
mod territory;
/// A person's Bridge preferences, kept the way `limits` are kept. **A value
/// out of the closed set does not save**, `limits`' reason one field over.
mod preferences;
/// settings.json: every setting as Fleet resolved it, the save, and a refusal.
mod settings;
/// Kit against the shared home: each row's state, the acts that settle one, and what syncs.
mod shared_home;
mod kit_link;
/// Which wire a build speaks: a hash `build.rs` takes of the wire surface.
mod protocol_id;
/// A pull request, by repository and number, and the acts a Session takes on one.
/// Since 23.48.
mod pull_requests;
/// The pull requests waiting on a person as five lists, and the acts of a review on one.
mod pull_reviews;
/// What Fleet remembers of a pull request for the person between visits, and his Reviews layouts.
mod pull_review_memory;
/// Fleet's last read of `armada.yml`, held rather than announced. **The one shape here about the
/// fleet and not about a Job**, beside `capacity`. What a scout answers a read-in with. `#1293`.
mod read_in;
mod reading;
/// A person's run of one Manifest entry, in a Job's worktree or in the main checkout. **A
/// rehearsal, never a verdict** — nothing in it is a Check row or Evidence.
mod rehearsal;
/// The repositories one Fleet serves, and adding one by folder.
mod repositories;
/// A file of a Job read by Fleet for a client that cannot read the agent's disk: `get_repository_file`.
mod repository_file;
/// Who asked for a Check run, as a typed value. Since 23.40.
mod requester;
/// Requests: an HTTP request the owner or an agent sends, its collections and environments.
mod requests;
/// `send_requests`: one template sent for each body file and each value, answered a line each.
mod requests_batch;
/// A saved request's runs, kept after the Job that sent them ends.
mod request_runs;
/// A Judge on demand: a read-only call on one artifact of a Job, answered with notes.
mod judge;
/// A side question put to a Job, answered on a thrown-away copy of its conversation.
mod asides;
/// What the owner said in a Job, sorted by kind, the asks that came of it, and the Job's story.
mod story;
/// What an agent says about one pull request, and the review tools it is asked with.
mod review_runs;
/// The review tools a rule runs on a Job's pull request, and the Job's marks on their findings.
mod pr_checks;
/// A pull request's change sets, its overview, and its sets held to the repository's practices.
mod review_change_sets;
/// Natural Search, and where a change runs for the Walk tool.
mod review_walks;
/// The owner's notes on a pull request's lines, and a Job resolving one.
mod pull_request_notes;
/// A Session's retro and the record it was read from, and the Lessons listing.
/// Since 23.12.
mod retro;
/// A guided review of the open retro items, and a question about one. Since
/// 23.74.
mod retro_review;
mod retro_session;
/// The retro's *What it worked with* part, and handing its updates to the Job.
mod retro_worked;
/// What Scan found in a repository nobody set up for Armada. **Evidence,
/// never a proposal** — every finding carries the file it came from.
mod scan;
mod scouting;
mod seeding;
/// A repository's app started from Bridge: several servers held as one run.
mod app_runs;
/// A Command that stays running, held by Fleet. **Lifecycle on `/events`,
/// output on a socket of its own.**
mod servers;
/// The session ledger: what a harness reports of a session, and what Fleet
/// answers. `docs/concepts/session.md`.
mod session_checks;
/// A note pinned on a page, sent to a Session whole. `send_session_note`, `send_session_notes`.
mod job_dispatch;
mod session_notes;
/// A hosted job's MCP servers, read and acted on. `get_session_mcp`, `act_on_session_mcp`.
mod session_mcp;
/// The replies a Job's quick bar offers that no setting holds. `get_session_quick`.
mod session_quick;
mod slot_asking;
mod slot_choice;
mod session_retro_row;
mod session_starts;
mod started_jobs;
/// The map of the Jobs a Job started, and the event that says to read it again.
mod job_map;
mod session_waits;
/// A live Job that pauses until another Job's condition holds.
mod live_waits;
mod session_summary;
mod run_memory;
mod logbook;
mod teaching;
mod standing_rules;
mod taught_mods;
mod notices;
mod session_import;
mod draft_document;
mod quiz;
/// A project's first mate and the contract he writes for it.
mod first_mate;
mod pre_pr;
mod sessions;
/// A Job's shell, shared by the person and its agent.
mod terminals;
/// The Job browser: a page in Bridge the agent and the owner drive together.
mod job_browser;
mod signing_in;
mod setup;
mod phone;
mod macs;
mod mac_acts;
mod show_file;
mod package_manifest;
/// A Job's sketches, drafts and pages as one record. `get_job_artifacts`.
mod artifact;
/// An artifact's parts. `add_part`, `answer_part`.
mod artifact_parts;
/// One artifact read across a project's Jobs. `get_artifact`, `get_project_artifacts`.
mod artifact_read;
/// His answer to one ask, as its thread card shows it.
mod ask_answers;
mod sketch;
/// A sketch's scene read whole, as a client draws it.
mod sketch_scene;
/// A screen node's layout tree read whole, as a client draws it.
mod sketch_screen;
/// A scene a Job wrote, shown as a live prototype. `show_prototype`.
mod prototype;
/// A prototype part drawn as a picture a state, for the phone. `get_prototype_pictures`.
mod prototype_pictures;
mod style_sources;
/// What a Job draws a `mock` with, read once. `get_design_catalogue`.
mod design_catalogue;
/// The Design place's library and the components a Job proposes to it. `get_design_library`.
mod design_library;
/// A Job's document put to the person, and his answer.
mod document_answer;
/// His comments in a page's margin, and the agent's answers and suggested edits.
mod margin;
/// His verdict, or none, on several waiting items at once. `answer_items`, `dismiss_items`.
mod answer_items;
/// What a Job waits on the person for, grouped once. `get_needs_you`.
mod needs_you;
/// Everything waiting on the person across a project's Jobs, in one list. `list_to_review`.
mod to_review;
/// Which tests reach a set of paths, and which paths nothing reaches. `get_tests_reaching`.
mod test_map;
/// A background act that failed after its reply.
mod act_failed;
/// Autopilot: a repository working its own backlog. #2092.
mod autopilot;
/// What a running Autopilot answered for the person, to review.
mod autopilot_decisions;
/// How much of the plan's windows is used.
mod plan_usage;
/// One Job's For you tab: what waits on him, what it builds, what lands.
mod for_you;
/// What a Job needs first: the order of its asks, and why.
mod needs_first;
/// The default model stepping down while the weekly window runs out.
mod model_downshift;
/// The agents' account signed out, for the whole Fleet.
mod agent_sign_in;
/// A harness Fleet installs and signs in on Bridge's press.
mod harness_setup;
/// What fills a session's context window.
mod context_breakdown;
/// What a session's agent knows, was told, and used each turn, and where each came from.
mod loadout;
/// What a session's turns cost.
mod turn_usage;
/// The token rules Fleet tells a Job about, and the Jobs it told.
mod usage_rules;
/// What a window of turns cost, summed.
mod usage_summary;
/// What the burn was spent on, and who spent it.
mod usage_spent;
mod usage_waste;
/// The settings that change the burn, what each would save, and what each change did.
mod usage_adjust;
mod usage_job_timeline;
/// Where Jobs' time went: one Job's, a window's, and the hours and builds the Usage page draws.
mod time_summary;
/// The picture a Job last showed, which the native done card leads with.
mod lead_picture;
/// What a hosted Session is doing now, as Fleet saw it.
mod session_activity;
/// What a Session has built: its phase, pieces and road, read off what Fleet observed.
mod session_build;
mod session_plan;
/// How a Job's work is to be delivered, and the one thing that is asked about it.
mod session_delivery;
/// What crossed the stream since a cursor, counted rather than carried.
/// **An agent's substitute for the socket it cannot hold.**
mod since;
mod slot_found;
/// A Studio, its nodes and edges, and the acts a client asks of one. `#1285`.
mod studio;
/// What `add_studio_node` carries: any content, a Picture staged rather than kept.
mod studio_added;
mod studio_sketch;
/// The lines a running log carries over its socket, and why one stopped arriving.
mod underway;
mod walk_steps;
/// A command Fleet runs on a cadence for one Job, the agent's weighing of it, and its line.
mod watches;
/// A watch tried before it starts, the recipes there are, and one kept on this machine.
mod watch_tools;

#[cfg(test)]
mod tests;

pub use annotations::{
    AnnotationMarked, MarkAnnotationDone,
};
pub use note_claims::{ClaimNote, NoteClaimed, NotesRouted, SendNotesToFeatures};
pub use disputes::{DisputeFleet, DisputeSpotted, FleetDisputed};
pub use bug_reports::{BugFixed, BugReport, BugReportDropped, BugReported, BugReports, ReportBug};
pub use features::{
    AnswerRetire, AreaSeed, CatalogArea, CatalogFeature, ChangeFeature, DocGist, FeatureAreaRow, FeatureBrief, FeatureCatalog, FeatureChanged, FeatureDecision, FeatureFile, FeatureJob, FeatureLibrary, FeatureLink, FeatureLinkKind, FeatureOfPath, FeatureOwed, FeatureRead,
    FeaturePage, FeatureRow, FeatureSection, FeaturesByMeaning, FeatureSectionKind, FeatureSectionText, FeatureSectionsWritten, FeatureSeed, FeatureState, FeatureView,
    FeaturesOfPath, FeaturesSeeded, FeaturesUpserted, FirstEditSearches, PathHow, RetireAnswered, RetireProposal, RetireWhy, SearchWeek, SeedFeatures, UpsertFeatures, WriteFeatureSections,
};
pub use librarian_asking::{AskLibrarian, AskedBlockKind, AskedBoard, LibrarianAct, LibrarianAnswered, LibrarianAskUndone, RankWithLibrarian, RefileLibrarianAsk, UndoLibrarianAsk};
pub use catalog_rules::{AreaChange, AreaChanged, CatalogReject, CatalogRule, CatalogRuleAct, CatalogRuleKept, CatalogRules, ChangeArea, DropCatalogRule, RejectInCatalog};
pub use doc_checks::{CheckDocs, CheckedDoc, DocCheck, DocDisagreement, DocFlag, DocJobStarted, DocsChecked};
pub use feature_pictures::{AddFeaturePicture, FeaturePicture, FeaturePictureAdded, FeaturePictureRemoved, PictureBy, RemoveFeaturePicture};
pub use test_cases::{CaseSource, CheckedBy, ConfirmTestCase, DraftTestCases, ImportTestCases, ListTestCases, TestCase, TestCaseHistory, TestCaseVersion, TestCaseWords, TestCases, TestCasesKept, TestStep, WriteTestCase};
pub use uat_rounds::{
    Artefact, CaseResult, CaseRun, EnvironmentChange, GetUatRound, ListUatRounds, RecordCaseResult, RecordEnvironmentChange, RoundCase, RoundSession, RunAllowedCommand, SessionKind, SetUpCheck,
    SetUpOutcome, SetUpPart, SetUpUatRound, SignInStanding, SignOffUatRound, StartUatRound, StartUatSession, StepEvidence, TrimRoundCase, UatAsked, UatRound, UatRounds, UatSessionStarted, UatSetUp,
    WaiveRoundCase, Waiver,
};
pub use library_start::{DraftModules, LibraryStart, ModulesDrafted, StartModule};
pub use done_claims::{ClaimRetro, DoneClaim, OpenFact, OpenFactKind};
pub use sub_projects::{GoalMet, LandedPull, SetSubProjectRelease, StartLead, StartSubProject, SubProject, SubProjects, TurnIntoOrchestrator, UngroupSubProject};
pub use librarian::{LibrarianPart, LibrarianRan, LibrarianRunning, LibrarianState, LibrarianStep, LibrarianStepMoved, LibrarianStepNow, LibrarianStepState, LibrarianStopping, RunLibrarian, StopLibrarian};
pub use features::{FloorDoor, FloorFile, FloorPlan, FloorRoom};
pub use features::{CheckCommitFeature, CommitFeatureChecked, feature_in_detail, FeatureNames, FeaturesHandedOver, HandOverFeatures, ARTIFACT_FEATURE};
pub use job_asks::{AskHeld, ConflictRaised, HeldAsked, HeldChecks, OperatorAskJob, OperatorConflict, OperatorHeld, RaiseConflict};
pub use workflow_drafts::{DraftBy, DraftChange, PublishWorkflowDraft, PutWorkflowDraft, WorkflowDraft, WorkflowDraftDiscarded, WorkflowPublished};
pub use workflow_versions::{BasedOn, RevertWorkflow, VersionOrigin, WorkflowVersion, WorkflowVersions};
pub use blocks::{DocumentWritten, WriteDocument};
pub use workflow_migrating::{AffectedJob, AffectedJobs, MigrateJobs, MigrateResult, MigratedJobs};
pub use job_asks::{ClashFirst, ClashStanding, HeldWithdrawn, JobClash, SettleClash, WithdrawHeld};
pub use piece_drafts::{PieceDraft, PieceDraftDiscarded, PiecePublished, PublishPieceDraft, PutPieceDraft};
pub use piece_saving::{
    AutonomyToSave, DeleteLifecyclePiece, LifecyclePiece, LifecyclePieceDeleted, LifecyclePieceKind,
    LifecyclePieceSaved, SaveLifecyclePiece, TeachTicketWord, TicketWordTaught,
};
pub use lifecycles::{
    ActKindDefault, AppliedLifecycle, AutonomyLayer, RepositoryAutonomy, AppliedRule, HeldInstance, InFlight, InstanceLink, InstanceMove, InstanceStanding, JobLifecycles,
    LifecycleDefinition, LifecycleRule, LifecycleStateDefinition, LifecycleTransition, PieceKept, PieceLeftOut,
    PieceRank, PieceScope, RepositoryLifecycleRules, RepositoryLifecycles, RuleAct, RuleAmong,
    ReviewTrigger, RuleActReading, RuleCondition, RuleDoing, RuleNarrowing, RuleOnFailure, RuleReviewTool, RuleTarget, RuleWhen, StateReadFrom,
};
pub use amending::{
    CheckDraft, CommandDraft, EditManifest, EvidenceDraft, LinkDraft, ManifestDeclared,
    ManifestEdit, ManifestEdited, NamedCheck, NamedCommand, NamedPort, NarrowingDraft,
    PolicyWords, PortDraft,
};
pub use building::{
    BuildPosition, BuildSource, BuildStage, BuildSwitcher, RestartAct, ChangeFleetBuild, CheckoutBlocked, ClearBlocked, FleetBuildChanging, FleetBuildKept,
    FleetBuildReport, FleetBuildReverting, FleetBuildSnapshotting, FleetBuildSwapping, KeptBuildPrevious, PreviewApp,
    HeldBranch, KeptBuildRunning, KeptSnapshot, LeftOutBranch, OriginBranch, PickFleetBuildJob, PickedJob, RefreshClaim, RefreshClaimSent, SnapshotState, UpdateMac,
};
pub use preview::{
    BuildNote, BuildNoteFeedbackSent, BuildNotes, MarkBuildNoteLookedAt, NoteVerdict, SendBuildNoteFeedback, PreviewStep,
    OfferPreview, PreviewKept, PreviewOfferRow, PreviewOffered, PreviewOffers, PreviewRefresh, PreviewRefreshSkipped, PreviewState,
    PreviewWithdrawn, SkipPreviewRefresh, WithdrawPreview, OfferApproved, PICTURES_AT_MOST, ThreadReadyToTry, ReadyApproved,
    ReadyState, TryStep, TryStepState, AnswerReadyToTry, ReadyAnswer, TryReadyToTry, ReadyTryStarted, OtherMacPreviewOffers, PreviewLeftOut,
    TrainLane, LaneState, SwitchOffCar, CarSwitchedOff,
};
pub use capturing::{
    CaptureBounds, CaptureElement, CaptureFrame, CaptureServed, CaptureStudioNote,
    CaptureWindow, StagedFrame, StudioCapture,
};
pub use checks::{
    CheckOutput, CheckRun, DeclaredCheck, DeclaredJudge,
};
pub use codec::{
    decode, decode_body, encode, same_json, Undecodable, Unencodable,
};
pub use commanding::{
    AllowedCommandRow, RemoveRepositoryAllowedCommand, RepositoryAllowedCommands,
};
pub use configured::ManifestConfig;
pub use job_copy::{
    ChangeJobCopy, ChangeSessionSteps, ChangedBy, CopyPieceKind, JobCopy, JobCopyChange, JobCopyPiece, JobCopyStep, JobPieceProposed,
    KeepDraft, KeepDrafts, KeepDraftsChanged, KeepJobPiece, KeepJobWorkflow, ProposeWorkflowChange, StepChange,
};
pub use workflow_changes::{
    AskWorkflowChange, ArmadaProposed, ChangeOrigin, ChangeState, ChangeStep, ProposeNewWorkflow, ProposeToArmada,
    SendBackWorkflowChange, WorkflowChange, WorkflowChangeApproved, WorkflowChangeRef, WorkflowChanges,
    WorkflowSupportBuilding,
};
pub use workflow_page::{
    StepReading, WorkflowCopy, WorkflowCopyDeleted, WorkflowSteps,
};
pub use workflow_strip::{StepStalled, WorkflowStrip};
pub use drift::{
    Declaration, Drift, ManifestDrift, PackageScripts, Unfollowed,
};
pub use editing::{
    ManifestFile, ManifestSaved, SaveManifestFile,
};
pub use enums::{
    Actor, AdvanceGate, CheckOutcome, EdgeGrain, EdgeSource, EvidenceType, LandsIn, LessonReader, LessonState,
    ManifestReach, PrMode, ReachesDrones, ScoutSourceKind, StudioAuthor, StudioEdgeKind,
    StudioEdgeStanding, StudioNodeKind, StudioNodeState, StudioRelation, Via, Whose,
};
pub use error::{
    RunId, WireError, WireValue,
};
pub use event::{
    Cursor, Delivered, Event, EventReach, Missed, Resync, SessionRemoved, StreamMessage,
};
pub use files::FilesFound;
pub use file_copies::{FileRead, FileSaved, JobWithEdit, SaveFile, StartJobWithEdit};
pub use session_branch::SessionBranchPatch;
pub use debug_report::DebugReport;
pub use health::{
    FleetHealth, FleetBuild, ActionAuthority, DiskCleanup, DiskHealth, Probe, ReclaimPass, Unprobed,
};
pub use thought::{
    WordsSent, TellSession, ThoughtKind,
    ThoughtTarget,
};
pub use session_system::{
    ProcessStopped, SessionSystem, StopProcess, SystemLog, SystemProcess, SystemProcessState, SystemWorktree,
};
pub use bay_history::{
    BayHistory, BayHistoryAsk, BayHistoryEntry, BayHolder, BayHolderKind, MOST_BAY_HISTORY,
};
pub use timeline::{
    FleetTimeline, ServiceCall, TimelineAppended, TimelineAsk, TimelineEvent, TimelineKind,
    TimelineSubject, TimelineTone, DEFAULT_TIMELINE_LIMIT, MOST_TIMELINE_ITEMS, MOST_TIMELINE_LIMIT,
};
pub use call::{
    AskedChoice, AskedQuestion, AskingToRun, CallKind, CallAnswer, CallInFlight, QuestionAnswer,
    ReachesTo, RunOrNot, handoff_figure, handoff_remind_ladder, ASKS_A_QUESTION, HANDOFF_QUIET, HANDOFF_REMIND,
    HANDOFF_STAY, HANDOFF_YES,
};
pub use holding::{
    ReclaimedSaved, ChangeSlotPool, CommitHome, RescueAct, RescueSlot, SlotAct, SlotCommit,
    SlotFinding, SlotFindingState, SlotHolderKind, SlotHolding, SlotLastHolder, SlotPoolChanged,
    SlotReleased, SlotRescued, SlotStranded, SlotVerdict, WorktreeSlot, WorktreesHeld,
};
pub use job_dispatch::{DispatchJob, DispatchKind, DispatchMessage, DispatchThen, JobDispatched, ParkedIdea, ParkedIdeas, RemoveParkedIdea};
pub use hosted_sessions::{
    AnswerExtras, AnswerSessionAsk, BeginSession, ChosenHold, CloseSession, DraftHow, DraftSettled, EditSessionMessage, HandoffPick, ForkFrom, GateAnswer, GateHold, HeldCommand,
    HoldKept, HoldMoved, HostedFacts, LinkedEvent, MessagesHeld, MoveSession,
    ReleaseSessionHolds, RunSessionCommand, SendSessionMessage, SendSessionMessageBody, SentFile, SentSketch, SessionAskState,
    SessionGate, SessionHoldsReleased, SessionMode, SessionRow, SessionRowChanged, SessionSubagentChanged, SessionTag,
    SetSessionWorkflow, SkipSessionStep, JumpSessionStep, SessionSubagent, SessionThread, SessionWindow, SessionTurn, SessionUpload, ToolMessage, MessagePeer, ToolSubagent, ToolSubagentState,
    SessionVoice, SessionVoiceNamed, StartSession, StopSession, RetryHandoff, PauseSession, PrioritiseSession, JoinTalk, TALK_ITEM_UNKNOWN, ResumeSession, SnoozeSession, SessionPaused, StartAgain, MendSessionTools, StartFailed, SetSessionAutoLand, SetSessionProject, TagKind, TakeHeld, TerminalAsk,
    TerminalAsked, TuneSession, JobMessaged, MessageJob, MessageReach, MessageTo, QuietJob, QuietJobs, QuietJobsOf, QuietWhy, WalkBuild, WalkBuildState, WalkNoted, WalkShot, TakeShots,
};
pub use session_mcp::{
    ActOnSessionMcp, McpServerAct, McpServerState, McpSignIn, SessionMcp, SessionMcpActed,
    SessionMcpServer,
};
pub use session_quick::SessionQuick;
pub use hosted_sessions::SendNow;
pub use merge_line_view::{MainRedJob, MainView, MergeLineView, MergeLineViews, PullTone, PullView};
pub use job_mark::{acts_now, asks_him, owed_kind, JobGroup, JobLamp, JobMark, JobState, OwedKind};
pub use job_compact::{CompactHow, CompactOff, CompactOffer};
pub use job_lanes::{
    JobLanesHeld, JobLanesView, LaneAutonomy, LaneCarriedTicket, LaneChange, LaneCopy, LaneEdge, LaneFired, LaneFiredAct,
    LaneInstance, LaneKept, LaneKind, LaneLifecycle, LaneLifecycleKind, LaneLifecycleState, LaneMoment, LaneNode,
    LaneNodeKind, LaneNodeRole, LaneOutcome, LanePending, LaneRef, LaneRule, LaneStep, LaneView,
};
pub use repository_file::RepositoryFile;
pub use ring_band::{RingBand, DANGER_FROM, WARNING_FROM};
pub use job_viewing::ViewSession;
pub use standing_calls::{CallArrival, CallArrivalKind, CallTone, CallsChanged, OpenStandingCall, ReviewAsked, StandingCall, StandingCallKind, StandingCalls};
pub use job_thread::{
    against_of_detail, file_call_of, graph_call_of, kept_from, revision_paths_of_detail, revisions_of_detail, scene_of_detail, sketch_call_of,
    SketchCall, CardSettled, ChangedValue, FleetAct, FleetActKind, FleetActState, JobThread, JobThreadChanged, JobThreadRead,
    JobThreadTail, Lapsed, OpenCall, PlanCardState, ThreadAsk, ThreadDocument, ThreadGraph, ThreadHead, ThreadItem, ThreadPlan, ThreadSketch,
    ThreadTrail, TrailBay, TrailOpened,
    THREAD_ITEMS_MOST, THREAD_ITEMS_SERVED, THREAD_TAIL_MOST,
};
pub use session_notes::{
    Candidate, NoteCrop, NoteElement, NotePlace, NoteSent, NoteState, NoteTake, NoteWalk,
    NotesSent, SendSessionNote, SendSessionNotes, SessionNote,
};
pub use ids::{
    Instant, ManifestId, StepId, StudioEdgeId, StudioId, StudioNodeId, WorkflowId,
};
pub use committing::{CommitToRepository, CommittedToRepository, PieceToCommit};
pub use flight_controls::{
    ApproveRepositoryTile, RepositoryTile, TileAsk, FlightControl, FlightControlKind, FlightControls, FlightControlsRead,
    RepositoryFlightControls, RunSessionShell, SaveRepositoryFlightControls, SessionShellRan,
    FLIGHT_CONTROLS_VERSION,
};
pub use sharing::{
    AddPackage, BindUnboundPiece, Landed, PackageAdded, PackagePiece, PackageRead, PackageText,
    PieceAdded, PieceKind, PieceToShare, SharePieces, SharedPackage, TileList,
    UnboundPiece, UnboundPieces, PACKAGE_VERSION,
};
pub use sharing::{KitManifestSaved, SaveKitManifest};
pub use shared_home::{
    ChooseHomeSide, HomeItem, HomeKind, HomeKindSwitch, HomeKinds, HomeLeft, HomeNamed, HomePlanned, HomeProfile, HomeRow, HomeRowAt,
    HomeRowState, HomeSide, HomeSynced, HomeUnreadable, SetHomeItem, SetHomeKind, SetHomeRepository, SharedHomeRead,
};
pub use kit_link::{
    KitAgainst, KitChanged, KitKeep, KitLink, KitLinkRow, KitLinkedMac, KitMark, KitOffer, KitPiece, KitSettled, KitSide, OtherMacKit,
    SetKitLinkItem, SetKitLinkKind, SettleKitClash,
};
pub use issue_reference::{ClaimIssue, IssueClaimed, IssueReference};
pub use issue_queries::{
    InstallTool, InstalledTool, IssueQueries, IssueQueryGuide, SaveIssueQuery, SavedIssueQuery, SearchIssues, WriteIssueQuery,
    WrittenIssueQuery,
};
pub use values_merging::VALUE_KEYS;
pub use metrics::{
    MetricAnswer, MetricCall, MetricCredential, MetricHeader, MetricPoint, MetricReading, MetricReadings, MetricRecipe, MetricRow, MetricSaved,
    MetricState, MetricValue, SaveMetricToken, TryMetric, METRIC_EVERY_SECS,
};
pub use graphs::{
    delta_of, feed_name_ok, recipe_rows, time_field, Better, FormAsked, GraphChecked, GraphDelta, GraphFedBy, GraphFeed, GraphForm, GraphHeadline,
    GraphList, GraphPoints, GraphPointsTaken, GraphReading, GraphRecipe, GraphShown, GraphSince, GraphSource, GraphStat, GraphTone, GraphsChanged,
    HeadlineAsked, ShowGraph, StatAsked, WithdrawGraph, GRAPHS_A_JOB, GRAPH_EVERY_SECS_LEAST, GRAPH_EVERY_SECS_MOST, GRAPH_FEED_KEPT,
    GRAPH_POINTS_AT_MOST, GRAPH_TIME_FIELD,
};
pub use projects::MergeProjects;
pub use system_map::{
    AdditionAnswer, AnswerSystemAddition, LitFeature, PartIssue, PartOrigin, PartOwner, PartPull, PartWatch, PathStop, SystemFeature, SystemFolder, SystemLink, SystemMap, SystemPart, SystemPartAnswers, SystemPartKind,
};
pub use home_layout::{HomeLayout, HomeLayoutChanged, OtherMacHomeLayout, SaveHomeLayout};
pub use project_board::{
    BoardBlock, BoardLayout, MatchedBy, MatchedFeature, ProjectBoard, RankedIssue, RankedIssues, RankedPull, SaveProjectBoard,
};
pub use values::{KitValuesSaved, LookSet, PlacesSet, ResolvedAutonomy, ResolvedReviews, ResolvedTracker, ResolvedValue, ResolvedValues, ResolvedWorkflow, ReviewsSet, SaveKitValues, SetProjectWorkflow, TrackerBuiltIn, ValueLayer, ValuesSet};
pub use project_store::{ClaimsHolder, ClaimsWait, DeployProjectStore, HeldClaim, HeldClaimKind, JoinStore, ProjectClaims, ProjectStoreState, SetProjectStore, StoreDeploy, StoreDeployed, StoreJoin};
pub use projects::{
    EditProject, EditedTaskFields, LinkProjectIssue, LinkTaskJob, LinkTaskPull, MoveProjectRow, MoveProjectTaskRepository, NewProject, NewProjectIssue,
    NewProjectTask, Project, ProjectAct, ProjectActFromMac, ProjectHolder, ProjectLeftOut, ProjectMember, ProjectPlace, ProjectRow, ProjectRowRef, ProjectStore, ProjectTask, ProjectTaskState, Projects, TaskIssue, TaskPull, TaskPullState,
    TickProjectTask,
};
pub use project_ideas::{
    AddIdea, CaseOwner, IdeaLink, IdeaMove, IdeaMoves, IdeaProposal, IdeaStage, IdeaTest, LinkIdea, MoveBy, MoveIdea, ProposeIdeaStage, StageFact, UndoIdeaMove,
};
pub use project_pages::{NewProjectNote, ProjectPage, ProjectPageKind, ProjectPageRef, WriteProjectPage};
pub use issues::{
    IssueComment, IssueField, IssueList, IssueRead, IssueState, LinkedPullRequest, LinkedPullRequestState,
    ProjectIssueList, TrackedIssue,
};
pub use kit::{
    AddKitServer, ForgetKitServer, InstallKitPiece, KitAllowedCommand, KitAllowedCommands,
    KitAllowedSource, KitInventory, KitPieceInstalled, KitPieceKind, KitPieceRemoved,
    KitServerRow, KitServerScope, KitServers, KitSourceChoice, KitSourceFound, LookAtKitSource, OutputStyleFacts,
    RemoveKitAllowedCommand, RemoveKitPiece, RestoreKitPiece, ServerAddress, ServerFacts, SetKitServerReach,
    SetManifestServerReach, SetupItem, SetupKindRow, SetupUnreadable, WhatWasRead,
};
pub use kit_files::{
    GetKitFile, KitFile, KitFileKind, KitOpenKind, KitPieceOpened, KitPlace, OpenKitPiece, SaveKitFile,
};
pub use limits::{
    ChecksAtOnce, DiskFloorGib, DronesAtOnce, FleetLimits, LimitValues, MemorySparePercent,
    SaveLimits, Within,
};
pub use manifest_proposal::{
    Band, EditManifestProposal, ManifestProposal, ManifestProposals, PolicyKey, ProposalEdit,
    ProposedCheck, ProposedCommand, ProposedId, ProposedPolicy, ProposedPort, ProposedRunner,
    ProposedSetup, Provenance, WriteManifestProposal,
};
pub use merge_hub::{
    CatchUpCheckout, CheckoutCaughtUp, CheckoutDiff, CheckoutDiffAsk, CheckoutPullRequest,
    CheckoutSentAsPullRequest, CheckoutToPullRequest, ClaimHolder, FixingElsewhere,
    HeldCheckout, HubMergeable, HubMerged, HubPullCi, HubPullRequest, HubQueue, HubSession,
    HubQueueState, HubReview, MainChecking, MainCiState, MainFailedJob, MainMerge, MainRun,
    MainRunState, MainStanding, MergeLineHub, PullRequestOwner, QueueStuck, QueueStuckCause, QuietReason,
};
pub use merge_line::{
    Settled, LandCheckState, LandOutputMessage, LandOutputOpened, LandState, MergeLine,
    MergeLineCheck, MergeLineEntry, MergeLinePullRequest, MergeLines,
};
pub use mods::{
    InstrumentModule, ModAim, ModChecked, ModKind, ModList, ModOrigin, ModPromoted, ModPullRequest, ModScaffolded, ModSessionStarted, ModSummary, TabModule,
    PromoteMod, ScaffoldMod, SetModEnabled, StartModSession, TrackerTry, TryTrackerMod,
};
pub use clashes::{
    AllWriteClashes, ClashFile, ClashHolder, ClashSide, RepositoryClashes, WriteClash, WriteClashes,
};
pub use logbook::{ForSubagent, Recalled, RecalledEntry, SubagentAsk};
pub use territory::{
    AreaKid, AreasOfRepository, HolderTouches, RepositoryArea, RepositoryAreas, SessionFileChange,
    SlotTouches, TouchesInRepository,
};
pub use preferences::{
    AnswerWith, LookQuestions, LookResults, Preferences, ReadResults, SavePreference, TakeIn, DEFAULT_THEME,
};
pub use settings::{
    SaveSettings, Setting, SettingApplies, SettingKind, SettingValue, SettingsList,
    SettingsRefused,
};
pub use pull_requests::{
    FailureWeight, ForgeChecks, PullRequestCheckRow, PullRequestCheckState, PullRequestCommit,
    PullRequestDraft, PullRequestEntry, PullRequestFile, PullRequestFileOf, PullRequestFilePatch,
    PullRequestFilePatches, PullRequestFileContentOf, PullRequestSide,
    PullRequestFileStatus, PullRequestMergeState, PullRequestMergeable, PullRequestPage, PullRequestReviewState, PullRequestReviewer,
    PullRequestReviewerKind,
    PullRequestStanding, PullRequestState, PullRequestVerdict, PullRequestWriteKind,
    WritePullRequest,
};
pub use pull_reviews::{
    DiffSide, PullReviewChecks, PullReviewComment, PullReviewList, PullReviewLists, PullReviewRateLimited,
    PullReviewRow, PullReviewThread, PullReviewThreadComment, PullThreadResolved,
    ResolvePullThread, ReviewListsChanged, ReviewListsFailed, MOST_PER_LIST, REVIEW_LISTS_RATE_LIMITED,
};
pub use pull_review_memory::{
    IgnorePull, MarkFileViewed, MarkPullSeen, MyReviewSaid, NamedReviewLayout, PullIgnored, PullInbox, PullMyReview,
    PullRequestCompare, PullRequestCompareOf, PullSeen, PullSinceMyReview, PullViewedFile, ReviewLayout, ReviewLayouts,
    SaveReviewLayout, UnmarkFileViewed, DEFAULT_REVIEW_LAYOUT,
};
pub use read_in::{
    what_a_scout_read_in, ReadIn, ReadInCluster, ReadInContradiction, ReadInNote,
    ReadInRelation, MOST_CHARACTERS, MOST_CLUSTERS, MOST_CONTRADICTIONS, MOST_NOTES,
    MOST_RELATIONS,
};
pub use reading::{
    ManifestFault, ManifestMoved, ManifestReading, ManifestRefused,
};
pub use rehearsal::{
    ChangeKind, ChangedFile, CheckoutRunDiff, CheckoutRunList, CheckoutRunMessage,
    CheckoutRunOpened, CheckoutRunRecord, CheckoutRunSheet, CheckoutRunUnderway, DiffAgainst,
    NamedRun, RunDiffReading, RunEntry, RunOutput, StartCheckoutRun, UnreadableRun,
    WorkspaceCommands,
};
pub use rehearsal::{
    CheckoutVerify, StartCheckoutVerify, VerifyGroup, VerifyStep, VerifyStepState,
};
pub use request_runs::{
    RequestRun, RequestRunAnswer, RequestRunJob, RequestRunSent, RequestRunStatus, RequestRunSummary, RequestRuns,
};
pub use requests_batch::{RequestLine, RequestTemplate, RequestVary, RequestsSent, SendRequests};
pub use requests::{
    DeleteRequestEnvironment, Placed, RequestBy, RequestCollection, RequestEnvironment, RequestEnvironmentRead,
    RequestBodySaved, RequestEnvironmentWrite, RequestHeader, RequestPlace, RequestSaved, RequestSent,
    RequestToSave, RequestToSend, RequestVariable, Requests, RequestsFile, RequestsNotRead,
    SaveRequestCollection, SaveRequestEnvironment, SaveRequestToCollection, SavedRequest,
    SavedRequestNamed, SendRequest, VariableRead, pick as pick_json, AllowedCommand, EnvironmentSite,
    LogSource, SecretCommand, SignInMethod, TestAccount, VersionCheck,
    VariableWrite, REQUESTS_VERSION, SERVER_BASE_VARIABLE, SERVER_ENVIRONMENT_PREFIX,
};
pub use repositories::{
    AddRepository, CloneRepository, CreateProject, ForgeRepositories, ForgeRepository, LinkRepository, RepositoryList,
    RepositorySummary, RequestRepository,
};
pub use requester::Requester;
pub use logbook::{
    EditLogbookEntry, Logbook, LogbookEarlier, LogbookEntry, LogbookEvidence, ForgottenLogbookEntry, LogbookKind, LogbookReplacedBy,
    LogbookSection, LogbookState, LogbookTidy, LogbookTidyLast, LogbookTopic, LockLogbookEntry, AppliedOrganizeLogbook,
    ApplyOrganizeLogbook, OrganizeAction, OrganizeLogbook, OrganizedLogbook, OrganizingLogbook, DismissedOrganizeLogbook, LogbookOrganize, OrganizeProposal, TeachLogbookEntry, TeachSource, TidiedLogbook, TidyLogbook,
};
pub use teaching::{
    ProposedAddress, ProposedFleet, ProposedRule, ReadTeaching, SaveTeaching, SavedTeaching, TeachingLayout, TeachingNote, TeachingProposal, TeachingReach,
    TeachingSource, TeachingSourceKind, TeachingWords, TweakChange, WordRule, WordRules,
};
pub use taught_mods::{AddressFound, CommandsFile, Condition, Does, FleetFile, FleetRule, Instead, PaletteCommand, RuleScope, WordsAddress, WordsFile};
pub use standing_rules::{AddStandingRule, RetireStandingRule, StandingRuleView, StandingRules};
pub use notices::{Notice, NoticeScope, SetNoticeMute};
pub use run_memory::{
    DropRunFact, RememberedRun, RunCloud, RunFactState, RunMemory, RunMemoryPlace, RunPlace, RunWorkspace, SetRunMemoryPlace,
};
pub use session_import::{
    ImportFolder, ImportFolders, ImportGit, ImportRuns, InstallAgentMod, ModInstallStep, ModInstalled, RunFact,
    RunFactKind,
};
pub use asides::{Aside, AsideList, AsideState, AskAside, TellAside};
pub use story::{
    Ask, AskKind, AskState, AskWords, ChangeAsk, FeatureAsks, FileAsk, JobAsks, JobFeature, JobStory, MessageKind, MessageSorting, MessageSortings, SetMessageKind, SortedBy, StoryAsk,
    StoryBuilt, StoryChanged, StoryHanded, StoryReply, StoryShown,
};
pub use story::{JobAnswer, JobQuestion, JobQuestions, MarkAnswerRead};
pub use judge::{
    AskJudge, DeleteJudgeType, DismissJudgeNote, JudgeArtifact, JudgeKind, JudgeNote, JudgeNoteHow, JudgeNoteSettled, JudgeReading,
    JudgeState, JudgeType, JudgeTypes, MarkJudgeRead, SaveJudgeType, SendJudgeNote,
};
pub use review_runs::{
    PullReviewHolder, ReviewChange, ReviewFinding, ReviewImpact, ReviewLink, ReviewPlace,
    ReviewResult, ReviewRun, ReviewRunKind, ReviewRunState, ReviewRuns, ReviewSeverity,
    ReviewStep, ReviewStepSource, ReviewTheme, ReviewTool, ReviewToolKind, ReviewToolLeftOut, ReviewTourStop,
    ReviewToolScope, ReviewToolSource, ReviewTools, SaveReviewTool, StartReviewRun, StopReviewRun,
    COMMENT_AT_MOST, COMMENT_SENTENCES_AT_MOST,
};
pub use review_change_sets::{
    ChangeSet, ChangeSetKind, HunkRef, OverviewFinding, OverviewSeverity, PracticeCheck, PracticeItem, PracticeSource,
    PracticeVerdict,
};
pub use pr_checks::{
    AskedCheck, CheckAsk, CheckAskAnswered, CheckFindingMarked, CheckLeftover, CheckLeftovers, ChecksStarted, DismissCheckFinding, FindingMark,
    MarkCheckFinding, PrCheckFinding, PrCheckTool, PrCheckToolState, PrChecksState, ReadyForChecks, ReleaseCheckCap, RuleOnDispute,
    RunAskedChecks, SendBackCheckFinding, SkipAskedChecks, WaiveCheckFinding,
};
pub use pull_request_notes::{
    NoteSide, NoteStatus, PullRequestNote, PullRequestNotes, ResolvePullRequestNote, SavePullRequestNote,
    SendPullRequestNotes,
};
pub use review_walks::{
    ForgetReviewSearch, OpenReviewWalk, RememberedPlace, RememberedPlaces, ReviewMatch, ReviewRequest, ReviewRequestMethod,
    ReviewWalk, ReviewWalkState, SaveWalkPlace, StartReviewSearch, WalkHow, WalkPlace, WalkPlaceFound,
    WalkSource, WalkTried, SEARCH_RUN_SCOPE,
};
pub use retro::{
    Lesson, Lessons, RecordAct, RecordAsked, RecordLanded, RecordLater, RecordRefusal, RecordSaid, RecordSplit,
    RecordTime, ReopenedLesson, Retro, RetroAnswered, RetroChange, RetroChangeAnswered, RetroItem, RetroRecord,
    RetroSession, RetroState, RetroWritten,
};
pub use retro_session::{FiledHow, LessonFiled, LessonSessionStarted, LessonsSessionStarted, StartLessonsSession};
pub use retro_worked::{
    HandWorked, WorkedAnswered, WorkedChange, WorkedEntry, WorkedKind, WorkedLands, WorkedLine, WorkedMark, WorkedOffer,
    WorkedSuggestion, WorkedTouched, WorkedWith,
};
pub use retro_review::{
    AskLessonAnswer, AskRole, AskTurn, LessonAsk, LessonReview, ReviewEntry, ReviewLessons,
    SetAside,
};
pub use scan::{
    CiCommand, ComposeService, DeclaredPort, EvidenceStrength, MissingName, NotRead,
    PackageWorkspaces, RepositoryScan, Runnable, ScannedWorkspace, ToolFile, ToolSection,
    WorkspaceGlob, WorkspaceGlobs,
};
pub use scouting::{
    AskScout, ReadInLink, ScoutCheckout, ScoutEnded, ScoutOutcome, ScoutSource, StartScout,
    StopScout,
};
pub use seeding::{
    DeclaredSeed, SeedWarmth,
};
pub use app_runs::{
    AppRun, AppRunCheckout, AppRunDraft, AppRunDraftProcess, AppRunLink, AppRunList, AppRunOpensIn,
    AppRunProcess, AppRunState, NamedAppRun, PinAppRunPort, SaveAppRun, SavedAppRun, UnpinAppRunPort,
};
pub use servers::{
    NamedServer, ServerCheckout, ServerEntry, ServerLink, ServerList, ServerMessage,
    ServerOpened, ServerPhase, ServerPort, ServerState, StartServer, StartedBy,
};
pub use slot_choice::{FreeSlot, LinePlace, MoveInLine, SlotHolder, SlotHolderJob, SlotKeeps, SlotWait};
pub use slot_asking::{
    AskForSlot, AskForSlotAct, SlotAsked, SlotAskStanding,
};
pub use session_checks::{
    CheckBlame, SessionCheckAct, SessionCheckAnswer, SessionCheckCall, SessionCheckOutputMessage,
    SessionCheckOutputOpened, SessionCheckState, SessionCheckStop,
};
pub use session_retro_row::{
    PartialRetroItem, RetroStage,
};
pub use phone::{
    CloudflareSignIn, CloudflareState, GatewaySetup, Mac, MacColour, MacLink, PairedPhone, PhoneGateway, Served, SetPhoneGateway,
    TailscaleState,
};
pub use mac_acts::{ArrivingJob, CarriedConversation, DispatchOn, JobAct, JobMessage, MacAct, MoveJobToMac, MoveSettled, NoteBack, NoteFromMac, NoteTaken, Queued, QueuedList, StartOn, TakeBack};
pub use macs::{
    ArtifactPageShared, ClaimMacLink, MacClaimWaiting, MacClaimsWaiting, MacNamed, MacPairLink, OpenOtherMacPage, OtherMacBugReports, OtherMacEvent, OtherMacPageOpened,
    OtherMacProjects, OtherMacSessions,
};
pub use show_file::{ShowFile, ShownText, ShownVideo};
pub use test_map::{ReachingCheck, ReachingTest, RecordedLap, RecordedLaps, TestsReaching};
pub use answer_items::{AnswerItems, DismissItems, ItemAnswer, ItemHow, ItemNote, ItemOutcome, ItemRef, ItemSettled, ItemsSettled, NoteOn};
pub use margin::{
    ActOnMargin, AnswerThread, CommentMargin, GetMarginThreads, MarginAct, MarginAnchor, MarginMessage, MarginOn, MarginRoundKind, MarginState, PlanField, PlanSpot, PLAN_DOCUMENT,
    MarginSuggestion, MarginThread, MarginThreads, MarginVoice, SendHeldMargin, SuggestEdit, SuggestionDecided, SuggestionHow, ThreadMargin,
    ThreadMarginNote,
};
pub use document_answer::{
    AnswerDocument, DocumentHow, DOCUMENT_ASKED, DOCUMENT_ITEM_PREFIX, DOCUMENT_KEPT_AT, DOCUMENT_REVISION, DOCUMENT_SETTLED,
    DOCUMENT_SETTLED_AT, DOCUMENT_WORDS, READ_ITEM_PREFIX,
};
pub use artifact::{
    ArtifactArchived, ArtifactBy, ArtifactFor, ArtifactForm, ArtifactLink, ArtifactLinkKind, ArtifactRef, ArtifactRevision, ArtifactSeen, ArtifactState, CastPageVote, ForLink, HostToPage, JobArtifact, MarkArtifactSeen, PageAct, PageMessage, PageMessages, PagePress, PageToHost, PressDid, PressPageAction, SaveArtifactEdit, VoteCast, VoteForm, VoteMark, VoteResult,
    ARTIFACT_FOR, ARTIFACT_WITHDRAWN_BY, MOST_FOR_CHARS, MOST_FOR_LINKS,
};
pub use artifact_read::{
    ArtifactRead, GetArtifact, OrganiseProjectArtifact, PageText, PlaceProjectArtifact, ProjectArtifact, ProjectArtifactAction,
    ProjectArtifactBlock, ProjectArtifactData, ProjectArtifactFile, ProjectArtifactHit, ProjectArtifactLink, ProjectArtifactPlacement, ProjectArtifactTree,
    inline_project_image, ProjectAssetPath, RemoveProjectArtifactPlacement, SearchProjectArtifacts, ShareProjectFileSet, PROJECT_ASSET_PREFIX,
};
pub use ask_answers::{AnswerHow, AnsweredAsk};
pub use artifact_parts::{
    AddPart, AnswerPart, ArtifactPart, CheckedPart, NewPart, NewTake, PartAction, PartAnswer, PartContent, PartHow, PartKind, PartState, PartTake,
    question_checked, ARTIFACT_IN, ARTIFACT_PARTS, MOST_BUTTONS, MOST_PARTS, MOST_PART_BYTES, MOST_PART_ID_CHARS, MOST_QUESTION_CHARS, MOST_TAKES,
    MOST_TABLE_COLUMNS, MOST_TABLE_ROWS,
};
pub use artifact_parts::{PrototypePart, SceneFixture};
pub use prototype_pictures::{PrototypeDrawing, PrototypePictures, PrototypeStateFile, PrototypeStatePicture};
pub use prototype::{file_name_checked, CheckedPrototype, ShowPrototype, MOST_PROTOTYPE_BYTES, MOST_SCENE_BYTES, MOST_STATE_CHARS, SCENES_DIR};
pub use sketch::{
    page_mocks, page_scene_problems, AnswerSketch, MockNode, RawScene, ShowSketch, Sketch, SketchHow, MOCK_GLYPHS, SKETCH_ASKED, SKETCH_DRAWN,
    SKETCH_IN_PLAN, SKETCH_SETTLED, SKETCH_SETTLED_AT, SKETCH_WITHDRAWN, SKETCH_WORDS,
};
pub use sketch_scene::{Scene, SceneColor, SceneEdge, SceneHead, SceneKind, SceneLine, SceneNode, ScenePath, ScenePoint, SceneShape, SceneStroke, WirePart, SCENE_ICONS};
pub use sketch_scene::{scene_with_html, SceneNodeState};
pub use sketch::SCENE_STATES;
pub use sketch_screen::{
    ScreenAct, ScreenAlign, ScreenChrome, ScreenElement, ScreenField, ScreenFrom, ScreenGap, ScreenLayout, ScreenMessage, ScreenPart, ScreenRow, ScreenSize, ScreenSizeWord, ScreenText, ScreenVariant,
};
pub use package_manifest::{read_package_manifest, PackageManifest};
pub use design_catalogue::{
    CatalogueArea, CatalogueAsked, CatalogueComponent, CatalogueContents, CataloguePattern, CatalogueToken, DesignCatalogue, TokenFamily, TokenGroup, TokenRole,
};
pub use design_library::{
    AnswerComponent, ComponentChange, ComponentEntry, ComponentFile, ComponentKind, ComponentStanding, ComponentState, ComponentVerdict, DesignComponent, DesignLibrary,
    ProposeComponent, COMPONENTS_FILE,
};
pub use style_sources::{KeptFont, KeptSheet, KeptStyles, StyleKind, StyleSource, StyleSources, StyleToken};
pub use session_starts::{
    ForkThisSession, HandToSession, SessionHeld, SessionLink, StartToFirstMate, HeldOrRefused, SessionsHeld, StartAnotherSession,
    StartAnotherSessions, AGENT_START_UNPLACED,
};
pub use job_map::{
    ChangePlaces, PlacesChanged, JobMap, JobMapActivity, JobMapAsk, JobMapBand, JobMapChanged, JobMapEdge, JobMapNode, JobMapPull, JobMapPullState, JobMapState, JobMapTrack,
};
pub use started_jobs::{
    StartedAct, StartedAnswer, StartedAnswers, StartedCommand, StartedCommands, StartedJob, StartedResult, StartedSessions, StartedStep,
    STARTED_UNPLACED,
};
pub use live_waits::{ClearWait, LiveWait, LiveWaitStanding, WaitOnJob};
pub use session_waits::{
    ChangeWaiting, ReadSessionWait, SessionWait, StartAfter, StartBase, StartCondition,
    StartWaitingNow, WaitBy, WaitPull, WaitReading, WaiterEvent, WaiterSide,
};
pub use session_summary::{
    HeldPullRequest, SessionSummaries, SessionSummary, SessionView, TurnState,
};
pub use sessions::{
    AnswerWaiting, HeldOpenBy, PullRequestWait, Attachment, AttachmentHistory, AttachmentNamed, AttachmentReport, AttachmentState,
    AttachmentVersion, ClosedWaiting, ClosedWaitingList, ConfirmWaiting, DismissWaiting, DoneWaiting, ReopenWaiting, ClaimPullRequest, Holder, HolderKind, MainRedTaken, Owners, Ownership,
    PullRequestClaimed, NameSession, RenameSession, TakeMainRed, CallTestFlaky, TestCalledFlaky, SessionFact, SessionId, SessionList,
    SessionOrigin, ProposedField, SessionProposal, SessionFeature, SessionRecord, SessionStarted, ClaimWait, ClaimWaitEnds, StepVisit, SessionReport,
    ConfirmLater, DeferLater, LaterDeferred, LaterHow, LaterSettled, SessionLater, SettleLater,
    SessionStanding, SessionState, SessionStopped, SessionRepairing, FleetAway, StopReason, StopRepair, StopRestart, ToolMissing, ToolsMissing, RunningKind, RunningStopped, RunningWork, StopRunning, SessionRunMessage, SessionRunUnderway, StartSessionRun,
    StopSessionRun, WriteSessionRun, ResizeSessionRun, SessionUsage, SetWaitingFor, AllDone,
    FinishUp, FinishedUp, ShowWindow, SignIn, TakeWindowSignIn, origins_as_detail, WindowSignIn,
    WindowTake, AskInWindow, ProposeDraft, WindowPlace, TerminalCommand, TerminalFacts, WaitingAct,
    WaitingActKind, WaitingInput, WaitingItem, FirstMateReading, WaitingMode, WaitingOption, WaitingSource, OptionPicture, PartPicked, PicturePart, AnswerWaitingParts,
    WalkTold, OpenNativeWalk, NativeWalkOpened, WindowClosed, WindowFailed, WithdrawDocument, WithdrawDraft, WithdrawQuiz, HandoffBrief, WithdrawSketch, WithdrawWindow,
};
pub use needs_you::{
    NeedsYou, NeedsYouAct, NeedsYouDismiss, NeedsYouGlyph, NeedsYouGlyphKind, NeedsYouRow, NeedsYouSection, NeedsYouSectionKind, StartedAsk,
    StartedFrom,
};
pub use to_review::{AnswerFleetAsk, FleetAsk, FleetAskAnswered, FleetAskKind, ItemForm, ToReview, ToReviewAnswer, ToReviewCard, ToReviewGroup, ToReviewHead, ToReviewItem, ToReviewJob, ToReviewKind, ToReviewSubProject};
pub use draft_document::{ConvertDraftToDocument, DraftDocument};
pub use first_mate::{FirstMateNote, FirstMateNotes, NoteKind, NoteOutcome, NoteSettled, SettleNote, HeldStart, HeldStartState, HeldStarts, SettleStart, StartOutcome, FirstMateAct, FirstMateActOutcome, FirstMateActs, FirstMateUndoFromMac, UndoChoice, UndoFirstMateAct, FirstMateReminder, FirstMateReminders, SetReminder, FirstMateContract, FirstMateSwitch, FirstMateSwitchMode, FirstMateSwitchName, HoldSetBy, ProjectHold, ProjectHolds, SetHold, EndErrand, Errand, ErrandState, Errands, ItemRead, ReadItem, SetErrand, BringsExample, BringsExamples, FirstMateNights, WriteBringsExample};
pub use quiz::{
    AnswerQuizRound, DiscussQuizQuestion, QuizAnswer, QuizEnd, QuizOption, QuizQuestion, QuizQuestionView, QuizRoundSent, QuizSaid, QuizSpeaker, QuizView, SendQuizRound,
};
pub use pre_pr::{CheckBeforePr, PrePrCheckRan, PrePrChecked};
pub use terminals::{StartSideJob, SideJobStarted};
pub use terminals::{
    JobTerminal, JobTerminals, ListTerminals, ListedTerminal, OpenTerminal, ReadTerminal, RenameTerminal, ShowTerminal, StartTerminalRun, TerminalFromMac,
    TerminalOfJob, TerminalScreen,
    TerminalTyped, TypeInTerminal,
};
pub use job_browser::{
    AnswerBrowserRequest, BrowserAct, BrowserAnswer, BrowserAskAnswered, BrowserAskNoted, BrowserClick, BrowserError,
    BrowserEvaluate, BrowserLook, BrowserOpen, BrowserRequest, BrowserRequestAnswered, BrowserType, BrowserWaitFor,
    EndBrowserAsk, RaiseBrowserAsk,
};
pub use signing_in::{
    AccountSecret, BrowserSecret, GetAccountSignIns, AccountSignIn, AccountSignInAnswer, AccountSignInBy, AccountSignInLogged, AccountSignInOutcome, AccountSignInStanding,
    AccountSignIns, TakeBrowserSecret,
};
pub use act_failed::{ActFailed, BackgroundAct};
pub use autopilot::{
    Autopilot, AutopilotCap, AutopilotDecision, AutopilotList, AutopilotPick, AutopilotPickState,
    AutopilotProposal, AutopilotQuoted, AutopilotSettings, AutopilotState, AutopilotWork, ProposeAutopilot,
};
pub use autopilot_decisions::{
    AutopilotDecided, AutopilotDecisions, OverrideAutopilotDecision, ReviewAutopilotDecision,
};
pub use context_breakdown::{
    ContextBreakdown, ContextCategory, ContextKind, ContextMcpTool, ContextMemoryFile,
};
pub use turn_usage::{BashUse, SessionTurnUsage, TurnUsage};
pub use usage_rules::{UsageRule, UsageRuleLimit, UsageRuleTrip, UsageRules};
pub use usage_spent::{SpentBy, SpentJob, SpentOn, SpentSplit, SpentWindow, UsageSpent};
pub use usage_adjust::{AdjustChange, AdjustChoice, AdjustSetting, UsageAdjustments};
pub use usage_waste::{UsageWaste, WasteCause, WasteJob, WasteKind, WasteWindow};
pub use usage_job_timeline::{JobTimeline, TimelineBucket, TimelineContext, TimelinePause};
pub use usage_summary::{
    DayUnits, NamedUnits, PriorUsage, RestUsage, SessionUsageSummary, TokenUnits, UsageBreakdown, UsageSummary,
};
pub use lead_picture::LeadPicture;
pub use time_summary::{
    BuildFigures, HourFigures, JobSplit, JobTime, SlowJob, UsageHours, UsageTime, UsualTime,
};
pub use loadout::{
    LoadoutItem, LoadoutItemAsked, LoadoutItemBody, LoadoutItemFormat, LoadoutItems, LoadoutKind, LoadoutSource,
    LoadoutState, LoadoutSummary, LoadoutTurn, LoadoutUse, LoadoutUseKind, SessionLoadout, LOADOUT_ITEM_CAP,
};
pub use session_activity::{
    SessionAccount, SessionActivity, SessionLive, SessionTodo, SessionTodoState, SubagentActivity, TaskTail,
};
pub use session_delivery::{DeliveryChoice, DeliveryPicked, DeliveryPickedFrom, StartHeld};
pub use session_plan::{
    ApprovePlan, CheckedPlan, FileTouch, GateChecks, GateClose, GateHeld, PlanChangeLine, PlanChanges, PlanGate, PlanGroupInput, PlanMark,
    PlanHold, PlanHoldWhy, PlanLandsIn, PlanLandsInPr, PlanLandsInState, PlanMoved, PlanOverlap, PlanRemoved, PlanRenamed, PlanSketch, PlanSketchInput, PlanTaskInput,
    PlanTaskState, RecordPlan, SendPlanChanges, SessionPlan, SessionPlanGroup, SessionPlanTask,
    TaskStale, TouchAct, TouchBy, FIRST_PULL_REQUEST, MOST_LANDS_IN_CHARS, MOST_MARKS, TASK_LIST_IS_THE_PLAN,
};
pub use session_build::{
    BuildPhase, BuildPiece, BuildPieceKind, BuildStop, BuildStopId, ReportedTask,
    ReportedTaskStatus, SessionBuild,
};
pub use model_downshift::{
    ModelDownshift, ModelDownshiftState,
};
pub use agent_sign_in::AgentSignIn;
pub use harness_setup::{HarnessProxy, HarnessSetup, HarnessSetups, HarnessSignedIn, InstallHarness, SignInHarness};
pub use plan_usage::{
    HarnessMark, HarnessUsage, PaceHeld, PlanPace, PlanSpend, PlanUsage, PlanWindow,
};
pub use for_you::{
    AddForYou, ForYou, ForYouAdded, ForYouBuild, ForYouBy, ForYouChanged, ForYouItem, ForYouKind, ForYouLanding, ForYouOpens, LineForYou,
    OrderForYou, WithdrawForYou, FOR_YOU_BLANK, FOR_YOU_UNKNOWN,
};
pub use needs_first::{LaterWaiting, OrderWaiting, WaitingPlace, WAITING_LATER_HIS, WAITING_ORDER_BLANK, WAITING_ORDER_UNKNOWN};
pub use accounts::{
    AccountFlow, Accounts, BoundHow, BoundRepository, Profile, ProfileHome, SetRepositoryProfile, SetUpState,
    SetUpSteps, SignInAppRegistration, SignInEnded, SignInOutcome, SignOut, SignedOut, UnmatchedRepository,
};
pub use setup::{
    LeftOutWorkflow, ManifestFromKit, ManifestKitName, ManifestSummary, HarnessChoice, ModelChoices, ModelsRead, OfferedModel,
    Lands, OverriddenWorkflow, SaveWorkflow, StepPhase,
    WorkflowDefinition, WorkflowSaved, WorkflowScope, WorkflowStep, WorkflowSummary,
};
pub use since::{
    EventTally, EventsSince,
};
pub use slot_found::{
    what_a_scout_found_in_a_slot, SlotFound, MOST_ITEMS, MOST_ITEM_CHARACTERS,
};
pub use studio::{
    AddStudioNode, ContradictionSettled, CreateStudio, DecideStudioEdge, DeferOnStudio,
    EditStudioDraft, EditStudioLink, EpicRead, EpicTake, ForgeState, GroupStudioNodes,
    StudioJobAct, MoveStudioNode, ProposeStudioEdge, RemoveStudioNodes, RenameStudio,
    SettleContradiction, StartStudioRun, StartStudioServer, Studio, StudioDeleted, StudioEdge,
    StudioJobActed, StudioList, StudioNode, StudioNodeContent, StudioPosition, StudioRunHeld,
    StudioRunKept, StudioRunStarted, StudioServerStarted, StudioSummary, WriteUpStudioNode,
};
pub use studio_added::{
    AddedContent, StudioNodeAdded,
};
pub use studio_sketch::{
    EditStudioSketch, SketchBox, SketchDrawing, SketchDrawn, SketchJoin, SketchPicture,
    SketchPictureDrawn, SketchPoint, SketchStroke,
};
pub use watches::{
    collapsed, read_watch_line, watch_line, DeleteWatch, DismissWait, LoginShell, StartWatch, StopWatch, WatchList, WatchPart,
    WatchReading, WatchReadingState, WatchSetAside, WatchStarts, WatchState, WatchSummary,
    ReadWatchLog, WatchEvidence, WatchLog, WatchVerdict, WatchVerdictGiven, WatchVerdictWord, WeighWatch,
};
pub use watch_tools::{
    SaveWatchRecipe, TryWatch, WatchRecipeList, WatchRecipeListed, WatchRecipeSaved,
    WatchRecipeSource, WatchTried, WatchTries,
};
pub use underway::{
    OutputClosed, OutputEnded, OutputLines,
};
pub use protocol_id::ProtocolId;
// The Macs setup that leads him: its one press, the Macs on his account, and pairing one without a link.
pub use phone::{MacSetup, MacSetupStep};
pub use macs::{AskMacPair, FoundMac, FoundMacs, PairVouchedMac, VouchedMac, VouchedMacs};
pub use walk_steps::{
    WalkPoint, WalkStep, WalkTarget,
};
mod glossary;
pub use glossary::{Glossary, GlossaryEntry, GlossaryTermWrite};

/// A feature's health mark and the reasons behind it.
mod feature_health;
pub use feature_health::{FeatureHealth, HealthMark, HealthReason, HealthReasonKind};
/// The project overview and Since you looked pages of the Features screen.
mod feature_pages;
pub use feature_pages::{BusyFeature, GlossaryTerm, LookedFeature, LookedTag, MapRoom, ProjectOverview, ReadmeSentence, SinceYouLooked};
pub use feature_pages::{WhoCell, WhoFeature, WhoPerson, WhoPull, WhosOnWhat};
/// A native walk played against the pictures of the look he approved.
mod look_checks;
pub use look_checks::{LookReport, LookStep};
/// The Vitals page: the machine read on a timer, the limits that hold it, and every change made to one.
mod vitals;
pub use vitals::{ChangeLimit, LimitChangedBy, CompileCores, LimitChange, LimitChanged, Vitals, VitalsChanged, VitalsDoing, VitalsGate, VitalsReading, VitalsShare, VitalsShort, VitalsSpan, VitalsWho};
