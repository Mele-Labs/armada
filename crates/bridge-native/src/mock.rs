//! Mock data: Fleet's own answers, written as JSON beside the crate and decoded through `ipc` as a
//! live answer is, so a fixture that no longer matches the wire fails to decode instead of drawing.
//! A screen on mock data is the same screen; only where its data comes from differs.

use std::collections::{BTreeMap, HashMap};

use std::sync::Mutex;

use ipc::{
    IssueList, JobThread, ModelChoices, NeedsYou, NeedsYouAct, NeedsYouDismiss, NeedsYouGlyph, NeedsYouGlyphKind, NeedsYouRow, NeedsYouSection,
    NeedsYouSectionKind, SessionList, SessionQuick, SessionRecord, SettingValue, WaitingActKind, WaitingItem, WaitingSource, WorkflowChange,
    WorkflowChanges, DOCUMENT_ITEM_PREFIX,
};
use serde::Deserialize;

pub mod files;

/// The scenario the last [`jobs`] call named, which the message box reads its catalogue by.
static SCENARIO: Mutex<String> = Mutex::new(String::new());

/// The branches offered for the preview, as `GET /fleet/build/offers` answers: one ready, one being checked and one
/// failed, with the Refresh row naming the ready one. Skipped, Fleet's answer is the same offers with no row.
pub fn preview_offers(skipped: bool) -> ipc::PreviewOffers {
    let mut offers = ipc::decode::<ipc::PreviewOffers>("PreviewOffers", include_bytes!("../fixtures/preview-offers.json"))
        .unwrap_or_else(|why| panic!("the preview offers fixture does not decode: {why}"));
    if skipped {
        offers.refresh = None;
    }
    offers
}

/// The sends Fleet keeps for Air while it sleeps, as `GET /queued` answers on the pairing walks: a message to the Job
/// that needs him at 09:14, and an answer Air refused at 09:20. Every other scenario keeps none.
pub fn queued() -> ipc::QueuedList {
    if !scenario_is("jobs-pairing") {
        return ipc::QueuedList::default();
    }
    let mut list = ipc::decode::<ipc::QueuedList>("QueuedList", include_bytes!("../fixtures/queued-pairing.json"))
        .unwrap_or_else(|why| panic!("the queued fixture does not decode: {why}"));
    let today = |hour: u32, minute: u32| {
        chrono::Local::now().date_naive().and_hms_opt(hour, minute, 0).and_then(|at| at.and_local_timezone(chrono::Local).single()).map_or(0, |at| at.timestamp_millis())
    };
    for (one, at) in list.queued.iter_mut().zip([today(9, 14), today(9, 20)]) {
        one.since = at;
    }
    list
}

/// The Jobs the pairing walk runs on Air: Fix the merge line freshness chip, which needs him, Audit the docs
/// index, and Quiet the write-clash notices, which `session.removed` takes away.
pub const AIR_JOBS: [&str; 3] = ["mock-01", "mock-04", "mock-06"];

/// The Job the pairing walk's `session.removed` names.
pub const AIR_REMOVED: &str = "mock-06";

/// The For you the walk's scenario holds, taken when the Job view is made: on `job-for-you` the first Job holds two things
/// waiting on him, two Jobs it started and two pull requests of its own. Every other Job and scenario holds none.
pub fn for_you() -> Option<ipc::ForYou> {
    scenario_is("job-for-you").then(|| ipc::decode::<ipc::ForYou>("ForYou", include_bytes!("../fixtures/for-you.json")).unwrap_or_else(|why| panic!("the For you fixture does not decode: {why}")))
}

/// His questions to the first Job on `job-questions`: one the agent's reply answers, not read yet, and one asked last that
/// nothing answers. Every other Job and scenario holds none.
pub fn questions() -> Option<ipc::JobQuestions> {
    scenario_is("job-questions").then(|| ipc::decode::<ipc::JobQuestions>("JobQuestions", include_bytes!("../fixtures/job-questions.json")).unwrap_or_else(|why| panic!("the questions fixture does not decode: {why}")))
}

/// The Jobs Job `job` started whose asks join its own, each with the place Fleet gives them in its order, as Fleet will send
/// them on each needs row's `from` (`{session_id, title}`) and `order`. Fixture only: on `one-ask` Quiz tool for Jobs started
/// Quiz page in Pocket, whose question stands fifth, after the Job's own asks and the build to try among them.
pub fn asks_from_started(job: &str) -> &'static [(&'static str, u32)] {
    if scenario_is("one-ask") && job == "mock-01" {
        &[("mock-02", 5)]
    } else {
        &[]
    }
}

/// What the mock's Job answers to Explain, by the words of the ask it was pressed on: one answer for each ask the
/// `explain-button` walk presses it on, and a plain one for any other.
pub const EXPLAINED_VERBS: &str = "Each verb is something the first mate may do on its own, with no question to you first. Tick the ones you trust it with. Anything left unticked still comes to you.";
pub const EXPLAINED_ENDPOINT: &str = "Nothing in Armada calls /v1/sessions any more. Removing it deletes code no one runs. Keeping it costs nothing today, but it stays in the tests and the docs.";
pub const EXPLAINED_LAYOUT: &str = "Each take draws the same quiz round another way. Pick the one you would rather answer on your own screen. The Job builds that one and drops the others.";
pub const EXPLAINED_WALK: &str = "The walk plays the new marks on the merge strip, one step at a time, on mock data. Approve if they read right to you. Ask for changes if one looks wrong.";
pub const EXPLAINED_WIDTH: &str = "Pocket draws a quiz round on your phone. This asks the narrowest screen a round must fit without scrolling sideways. A narrower width fits more phones and gives each option less room.";
const EXPLAINED_ANY: &str = "The Job waits on your answer here before it goes on. Nothing changes until you answer.";
pub const EXPLAINED_AGAIN: &str = "Nothing is sent until you press an answer on the card. Ask again here if anything is still unclear.";

pub fn explanation(about: &str) -> String {
    let answer = [
        ("Which verbs should the first mate have?", EXPLAINED_VERBS),
        ("/v1/sessions", EXPLAINED_ENDPOINT),
        ("Which round layout reads better?", EXPLAINED_LAYOUT),
        ("Strip marks", EXPLAINED_WALK),
        ("Which phone width do the rounds fit?", EXPLAINED_WIDTH),
    ]
    .into_iter()
    .find_map(|(asked, answer)| about.contains(asked).then_some(answer));
    answer.unwrap_or(EXPLAINED_ANY).to_string()
}

/// What the mock's Job answers to a follow-up typed in an Explain talk.
pub fn explanation_again() -> String {
    EXPLAINED_AGAIN.to_string()
}

/// The Jobs Job `job` started whose Needs you rows join its own marked `from` that Job, as Fleet sends them since 1 Dec 2026.
/// Fixture only: on `needs-you-flat` Documents written as blocks started Block schema and the first six blocks.
pub fn rows_from_started(job: &str) -> &'static [&'static str] {
    if scenario_is("needs-you-flat") && job == "mock-01" {
        &["mock-02"]
    } else {
        &[]
    }
}

/// Job `started`'s rows joined to `view`, each in the section Fleet gives it and marked as that Job's, titled `title`.
pub fn join_started(view: &mut NeedsYou, started: &str, title: &str, items: &[WaitingItem], away: &dyn Fn(&str) -> bool) {
    let from = ipc::StartedFrom { session_id: ipc::SessionId::carried(started), title: title.to_string() };
    for mut section in needs_you(started, items, away).sections {
        for row in &mut section.rows {
            row.from = Some(from.clone());
        }
        match view.sections.iter_mut().find(|one| one.kind == section.kind) {
            Some(one) => one.rows.append(&mut section.rows),
            None => view.sections.push(section),
        }
    }
}

/// Whether the scenario last named is this one.
pub fn scenario_is(name: &str) -> bool {
    SCENARIO.lock().is_ok_and(|named| named.as_str() == name)
}

/// What Fleet asks him itself, as `GET /sessions/to_review` answers it in `fleet`: a red main, a short disk and a new pull
/// request, oldest first. Only the scenario that walks them holds any.
pub fn fleet_asks() -> Vec<ipc::FleetAsk> {
    if !scenario_is("fleet-asks") {
        return Vec::new();
    }
    ipc::decode::<ipc::ToReview>("ToReview", include_bytes!("../fixtures/fleet-asks.json")).unwrap_or_else(|why| panic!("the fleet asks fixture does not decode: {why}")).fleet
}

/// The Jobs that wait on Jobs, as Fleet sends them: the first still at work and due to pause when its turn ends, the second
/// paused by its wait, the fifth paused by him with a wait that stays.
fn waiting_jobs(sessions: &mut [SessionRecord]) -> Result<(), String> {
    let wait = |on: &str, title: &str, condition: &str, standing: &str, said: &str| -> Result<ipc::LiveWait, String> {
        let raw = format!(r#"{{"on":{{"id":"{on}","title":"{title}"}},"condition":{condition},"by":"you","standing":"{standing}","said":"{said}"}}"#);
        ipc::decode("LiveWait", raw.as_bytes()).map_err(|why| why.to_string())
    };
    let paused = ipc::SessionPaused { at: ipc::Instant::carried("2026-11-08T20:00:00Z"), resuming: false };
    for one in sessions.iter_mut() {
        match one.id.as_str() {
            "mock-01" => one.live_wait = Some(wait("mock-04", "Audit the docs index", r#"{"kind":"pr_lands"}"#, "due", "Pauses when this turn ends, until Audit the docs index merges")?),
            "mock-02" => {
                one.live_wait = Some(wait("mock-01", "Fix the merge line freshness chip", r#"{"kind":"group_done","group":"g1"}"#, "paused", "Paused until Fix the merge line freshness chip finishes Chip reads the stale state")?);
                if let Some(hosted) = one.hosted.as_mut() {
                    hosted.paused = Some(paused.clone());
                }
                if let Some(mark) = one.mark.as_mut() {
                    *mark = ipc::JobMark { state: ipc::JobState::Paused, lamp: ipc::JobLamp::Idle, group: ipc::JobGroup::Held };
                }
            }
            "mock-05" => {
                one.live_wait = Some(wait("mock-04", "Audit the docs index", r#"{"kind":"ends"}"#, "paused_by_you", "Paused by you. Waits until Audit the docs index ends")?);
                if let Some(hosted) = one.hosted.as_mut() {
                    hosted.paused = Some(paused.clone());
                }
            }
            // Two more Jobs Fleet hosts, with no wait, for the walk's ⌘-click selection that waits together.
            "mock-03" | "mock-06" if one.hosted.is_none() => {
                let raw = r#"{"turn":{"state":"idle"},"mode":"auto","running":false}"#;
                one.hosted = Some(ipc::decode::<ipc::HostedFacts>("HostedFacts", raw.as_bytes()).map_err(|why| why.to_string())?);
            }
            _ => {}
        }
    }
    Ok(())
}

/// The Jobs of a named scenario, as `GET /sessions` would answer them.
pub fn jobs(scenario: &str) -> Result<Vec<SessionRecord>, String> {
    if let Ok(mut held) = SCENARIO.lock() {
        // The switching walk is the tour's Jobs, so what reads the name (the message box's catalogue) reads the tour's.
        *held = if scenario == "jobs-switching" { "jobs-screens" } else { scenario }.to_string();
    }
    // The preferences a scenario is read with: Fleet answers none on mock data, and the rest read as defaults.
    crate::ways::set(if scenario == "ways-buttons" { ipc::AnswerWith::Buttons } else { ipc::AnswerWith::Type }, true);
    crate::ways::set_look(if scenario == "ways-look" { ipc::TakeIn::Look } else { ipc::TakeIn::Read }, ipc::LookQuestions::PicturesMix, ipc::LookResults::PictureEvery);
    jobs_of(scenario)
}

/// The Jobs of a named scenario, read for their names alone: the scenario a walk named stays named.
pub fn jobs_of(scenario: &str) -> Result<Vec<SessionRecord>, String> {
    let bytes: &[u8] = match scenario {
        // `jobs-snoozed` is the same Jobs with the first snoozed, on a clock of its own (`fixed_now`).
        "jobs-many" | "queue-stuck" | "jobs-snoozed" | "usage-pacing" | "job-view" | "trust-this-job" | "quiet-restart" | "kit-mcp-loadout" | "job-for-you" | "job-questions" | "job-reasoning" | "run-commands" | "workflow-card" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs, with what Fleet asks him itself in the Cockpit's Needs you (`fleet_asks`).
        "fleet-asks" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs, the first Job's two questions answered from the review sheet (`asks_answered`).
        "asks-answered" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs with the agents' account signed out, so the toast's Sign in stands over them (`toasts::view`).
        "agent-signed-out" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs, with the Judge's readings on them (`judge_readings`), and on `jobs-two-judges` a second judge's (`second_judge`).
        "judge-cards" | "judge-types" | "jobs-two-judges" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs, the first one's plan grown to four groups and read by two judges (`plan_two_judges`).
        "plan-two-judges" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs, with the Usage page on mock waste: a week with six kinds, the reading not answered yet, and a window with no burn.
        "usage-week" | "usage-loading" | "usage-empty" | "usage-failed" | "usage-apply-failed" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs, with the Vitals page on tonight's stall, and on a reading that has not come.
        "vitals-stall" | "vitals-loading" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs, with the Design place on its fixture components (`design/mock.rs`).
        "design-place" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs, with Kit over the Mac link: rows in every mark and a clash, every row the same, and no Mac linked.
        "kit-sync" | "kit-in-step" | "kit-unlinked" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs, for the thread find walk.
        "thread-find" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs behind the Features gallery, which draws its own mock features.
        "feature-gallery" | "ideas-tab" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs, the second in Armada, with Fleet's line about how its work lands in its thread.
        "delivery-line" => include_bytes!("../fixtures/jobs-delivery-line.json"),
        // The same Jobs, the second with the review tools a rule ran on its pull request, drawn in its thread.
        "pr-checks" => include_bytes!("../fixtures/jobs-delivery-line.json"),
        // The same Jobs, the second holding the card of what its pull request's review tools left (`leftovers_job`).
        "check-leftovers" => include_bytes!("../fixtures/jobs-delivery-line.json"),
        // The same Jobs, the second waiting on the Ask me checks of its pull request (`check_ask_job`).
        "check-ask" => include_bytes!("../fixtures/jobs-delivery-line.json"),
        // The same Jobs, with a Side Job just started: Fleet's title for it, nothing in its thread.
        "side-job" => include_bytes!("../fixtures/side-jobs.json"),
        // The same Jobs, with a question whose options carry stills waiting on the first.
        "option-pictures" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs, with one handing off and one that took an earlier Job's place, that one ended behind it.
        "jobs-handoff" => include_bytes!("../fixtures/jobs-handoff.json"),
        // The same Jobs, with a question of four long options waiting on the first.
        "needs-long" | "needs-quiz" | "needs-quiz-and-takes" | "score-takes" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs, with Try amber forked from the first at its message naming the tone rule.
        "history" => include_bytes!("../fixtures/jobs-history.json"),
        // The same Jobs, with Checkout page loads twice moved from sample-web to sample-api.
        "thread-moved" => include_bytes!("../fixtures/jobs-moved.json"),
        "job-bands" => include_bytes!("../fixtures/jobs-bands.json"),
        // Three Jobs that said they are done, their retros pending, written and failed, and the Job an earlier fix was given.
        "done-card" | "retro-worked-empty" => include_bytes!("../fixtures/done-card.json"),
        // The same Jobs, armada's started for his Armada project and sample-web's for Storefront, sample-api's
        // for none, and Quiet the write-clash notices not titled yet.
        "jobs-projects" => include_bytes!("../fixtures/jobs-many.json"),
        // The same Jobs, with the first holding a plan, a sketch, a document and two drafts to read.
        "review-palette" => include_bytes!("../fixtures/review-palette.json"),
        // Three Jobs asking: a plan and a sketch, a sketch and a document, and a draft.
        "review-grouped" => include_bytes!("../fixtures/review-grouped.json"),
        // Build the Features screen asking four things of four kinds, and Write the feature pages a draft and a question.
        "review-asks" => include_bytes!("../fixtures/review-asks.json"),
        // Quiz tool for Jobs asking a plan, takes and a draft, and Quiz page in Pocket, a Job it started, a question.
        "one-ask" => include_bytes!("../fixtures/one-ask.json"),
        "needs-you-flat" => include_bytes!("../fixtures/needs-you-flat.json"),
        // The same Jobs: the first owing a draft and two native walks, Audit the docs index a draft whose
        // row has gone, and Quiet the write-clash notices a page alone.
        // The web walk's scenario: these Jobs, the first owing one walk, of a local page.
        "job-tabs" | "job-web-walk" | "page-actions" | "page-scripts" => include_bytes!("../fixtures/jobs-tabs.json"),
        // The panes' first Job with its plan approved and two groups finished, three pull requests
        // merged, its issue closed, a Job it started finished, and what Fleet did for it.
        "job-done" => include_bytes!("../fixtures/jobs-done.json"),
        // The same Jobs: Quiet the write-clash notices a mod Job that made two mods, Audit the docs index on a
        // workflow that lands in a report, and Checkout page loads twice holding a stack of four pull requests.
        "job-made" => include_bytes!("../fixtures/jobs-made.json"),
        // The panes' Jobs as Now draws each: the first working its plan with subagents, a walk and Fleet
        // at work; one stuck, one stopped, one at work with no plan, one failing and one drafting.
        "job-now" => include_bytes!("../fixtures/jobs-now.json"),
        // The same, the first with two more groups to come, one going to a Job not started yet, an issue
        // and a pull request no group holds, and the plan being drafted carrying a sketch.
        "job-open" => include_bytes!("../fixtures/jobs-open.json"),
        // The same, the first holding four watches: one live, one ended not ours that Needs you asks
        // about, one passed and one broken.
        "job-watching" => include_bytes!("../fixtures/jobs-open.json"),
        // The same, the first with how it was started and two of his project's tasks held: Audit the
        // docs index has a brief and kept nothing, Flaky login test has no brief.
        "job-spine" => include_bytes!("../fixtures/jobs-open.json"),
        // The same Jobs on workflows: the first at Build of five steps with Review skipped, its workflow
        // picked by the proposer; one at a step he skipped; one at its last step; two plans on gates, one
        // held on him and one whose Checks failed; and one on a workflow with no step set.
        "job-workflow" => include_bytes!("../fixtures/jobs-workflow.json"),
        // The same Jobs, Checkout page loads twice at Build with its lanes as Fleet works them out: Build lit and waiting, Walk skipped and
        // Land changed, holding a Linear ticket, a draft pull request, two watches and a Job it started.
        "job-lanes" => include_bytes!("../fixtures/jobs-workflow.json"),
        // The same, with a workflow editor's marks on its lanes: Plan set otherwise in Mobile, #88's Open a
        // tie between Workspaces, Smoke tests' lifecycle waiting on a removal, and a proposed rule from #88's Merged.
        "job-lanes-marks" => include_bytes!("../fixtures/jobs-workflow.json"),
        "job-view-composer" | "owner-fixes" | "thread-presses" | "sent-messages" | "send-now" => include_bytes!("../fixtures/jobs-composer.json"),
        // The same Jobs: Audit the docs index waiting on a Job on another Mac, Native Bridge foundation on a person
        // in beads, and Fix the merge line freshness chip with its claims not sent (`claim-waits.json`).
        "claim-waits" | "side-chat" => include_bytes!("../fixtures/jobs-composer.json"),
        // The same Jobs, Audit the docs index waiting for a worktree slot, second in line (`slot_wait`).
        "slot-wait" => include_bytes!("../fixtures/jobs-composer.json"),
        // The whole Jobs tour: the review palette's Jobs, with the Judge's reading on the first and
        // the second held Job holding its three waits.
        "jobs-screens" | "jobs-pairing" | "jobs-other-mac" => include_bytes!("../fixtures/jobs-screens.json"),
        // Jobs started by Jobs: one starter with two, a chain two deep beside a third, and a lone Job; the
        // starter and the deepest Job need him.
        "jobs-tree" => include_bytes!("../fixtures/jobs-tree.json"),
        // The Side Job's Jobs, without the Side Job: the New project sheet's walk ends on the Job it starts in the project it made,
        // which the list keeps to the project the bar moved to (`started_side_job`).
        "new-project" => include_bytes!("../fixtures/side-jobs.json"),
        // The same Jobs under his projects as `jobs-projects` has them, with the Side Job not started yet: ⌘T starts it, in the
        // project the title bar names (`started_side_job`).
        "project-filter" => include_bytes!("../fixtures/side-jobs.json"),
        // The same Jobs, for the file viewer: the checkout page's Job holds its own copy of the cart.
        "file-viewer" => include_bytes!("../fixtures/side-jobs.json"),
        // The same Jobs on Armada, with Armada's first mate holding two things for him (`first_mate_session`).
        "first-mate" | "leads" => include_bytes!("../fixtures/side-jobs.json"),
        // One Job with only its plan waiting on him, as Fleet served it.
        "needs-plan" => include_bytes!("../fixtures/needs-plan.json"),
        // A plan with a sketch for the whole plan and one for a group, waiting on him beside a question; and the same plan once approved.
        "plan-sketches" => include_bytes!("../fixtures/plan-sketches.json"),
        // The plan track: one plan waiting, the same plan live, tests running, landed, and a second version marked against the first.
        "plan-track" => include_bytes!("../fixtures/plan-track.json"),
        "plan-tab" => include_bytes!("../fixtures/plan-tab.json"),
        // The plan track's Jobs on their workflows, with a To do on one under way, a long plan, and the Plan tab's Job with no plan.
        "plan-small" => include_bytes!("../fixtures/plan-track.json"),
        // One Job asking two questions, answered in buttons: the first has three options, one the Job's pick.
        "ways-buttons" => include_bytes!("../fixtures/ways-buttons.json"),
        // One Job with four things waiting on him, taken in as pictures: a question asked in three pictures, a sketch, a walk of
        // four stops and a command of three steps; and one that said it is done, whose last picture is a sketch.
        "ways-look" => include_bytes!("../fixtures/ways-look.json"),
        // Two Jobs for Listen: one that ends, one that asks.
        "ways-listen" => include_bytes!("../fixtures/listen-jobs.json"),
        // Five Jobs each running one kind of call after a finished one, and one whose run is over.
        "tool-rows" | "artifact-parts" | "artifact-parts-answered" | "artifact-asides" | "artifact-folds" | "prototype" | "prototype-trouble" | "call-rows" | "sketch-card" | "sketch-approve" | "sketches-several" | "sketch-band" | "thread-jump" | "sketch-reader" | "sketch-share" | "sketch-changes" | "sketch-lines" | "subagent" | "ready-to-try" | "ready-second" | "ready-to-try-work-repo" | "train-car-card" | "walk-builds" | "sketch-shapes" => include_bytes!("../fixtures/jobs-tools.json"),
        // The tool-rows Jobs; two of them have a thread with the agent disputing a Fleet notice.
        "disputed-row" => include_bytes!("../fixtures/jobs-tools.json"),
        // One Job watching checkout-api after a deploy, its thread holding the live graphs.
        "live-graphs" => include_bytes!("../fixtures/live-graphs-jobs.json"),
        // One Job at work holding a subagent it sent more work after it finished, and one that finished.
        "thread-subagents" => include_bytes!("../fixtures/jobs-thread-subagents.json"),
        // One Job with an open draft and a workflow draft, near the thread's end.
        "drafts" | "reader" | "reader-sketches" | "page-ticks" => include_bytes!("../fixtures/jobs-drafts.json"),
        // One Job with two drafts put to him: a pull request description it wrote as blocks, and a release note that replaces one.
        "blocks-draft" => include_bytes!("../fixtures/jobs-blocks-draft.json"),
        // One Job holding findings written as blocks, and the three Jobs its cards name.
        "blocks-document" => include_bytes!("../fixtures/jobs-blocks.json"),
        // One Job whose quiz is in its second round: the round waits on him, and its page is written as blocks.
        "quiz-blocks" => include_bytes!("../fixtures/jobs-quiz-blocks.json"),
        // One Job planning quiet hours with him on a page: talked in the page's margin, or beside its thread.
        "planning-margin" | "planning-today" => include_bytes!("../fixtures/jobs-planning.json"),
        // Two Jobs past their context limit: one asking whether it carries on in a new Job with a long brief,
        // one that was answered with a figure to be asked again at.
        "handoff-card" => include_bytes!("../fixtures/jobs-handoff-card.json"),
        // The box's Jobs, with the first holding a plan, two pull requests and a Job it started with one of its own.
        "job-panes" | "job-waits" => include_bytes!("../fixtures/jobs-panes.json"),
        // The same Jobs, the first holding something of every kind the Ledger groups.
        "job-panes-more" => include_bytes!("../fixtures/jobs-panes-more.json"),
        // The box's Jobs, the first holding five pull requests: Armada Classic's panel pages, one a judge read.
        "job-pulls" => include_bytes!("../fixtures/jobs-pulls.json"),
        // The same Jobs, the first working five issues, one a tracker's ticket and one a #7 that sample-web has too,
        // started by one Job, starting two, one in sample-web, and forked from another.
        "job-issues" => include_bytes!("../fixtures/jobs-issues.json"),
        // The box's Jobs, the first holding pull requests of every group, issues of its own and claimed, and its artifacts:
        // the side pane's lists in their shared layout.
        "side-lists" => include_bytes!("../fixtures/jobs-side-lists.json"),
        // The box's Jobs, the first holding four bays, two stranded, and clashing with the second and main.
        "job-system" => include_bytes!("../fixtures/jobs-panes.json"),
        // The tour's Jobs, for the walk that switches among them.
        "jobs-switching" => include_bytes!("../fixtures/jobs-screens.json"),
        other => return Err(format!("no mock scenario named {other}")),
    };
    let mut sessions = ipc::decode::<SessionList>("SessionList", bytes).map(|list| list.sessions).map_err(|why| why.to_string())?;
    if scenario == "kit-mcp-loadout" {
        for (id, hosted) in [
            ("mock-01", r#"{"turn":{"state":"idle"},"mode":"auto","running":true}"#),
            ("mock-04", r#"{"turn":{"state":"idle"},"mode":"auto","running":true,"harness":"codex"}"#),
        ] {
            if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == id) {
                one.hosted = Some(ipc::decode("HostedFacts", hosted.as_bytes()).map_err(|why| why.to_string())?);
            }
        }
    }
    // The tour's Jobs with three on another Mac: the one that needs him, a quiet one and one a walk has removed.
    if matches!(scenario, "jobs-pairing" | "jobs-other-mac") {
        for one in sessions.iter_mut().filter(|one| AIR_JOBS.contains(&one.id.as_str())) {
            one.mac = Some("air".into());
        }
    }
    // The Job on Air that needs him showed a walk of a web page and serves its dev server.
    if scenario == "jobs-other-mac" {
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-01") {
            other_mac_pages(one)?;
        }
    }
    // An answer to a question of his waits on the first Job, so its row wears the dot.
    if scenario == "job-questions" {
        for one in sessions.iter_mut().filter(|one| one.id.as_str() == "mock-01") {
            one.answer_unread = true;
        }
    }
    // The box's Jobs with Native Bridge foundation at work, so its working line says what it is doing.
    if scenario == "owner-fixes" {
        for one in sessions.iter_mut().filter(|one| one.id.as_str() == "mock-02") {
            if let Some(mark) = one.mark.as_mut() {
                mark.state = ipc::JobState::Working;
                mark.lamp = ipc::JobLamp::Running;
            }
            if let Some(hosted) = one.hosted.as_mut() {
                hosted.turn = ipc::SessionTurn::Working { woken_by: None };
            }
        }
    }
    // Brief a reviewer left ten things running past its turn, subagents and commands mixed, so the open section scrolls its rows.
    if scenario == "subagent" {
        let raw = br#"[
            {"kind":"subagent","id":"agent-contrast","what":"Check the stale chip's contrast","since":"2026-11-10T22:04:00Z"},
            {"kind":"background_task","id":"task-dev","what":"npm run dev","since":"2026-11-10T21:41:10Z"},
            {"kind":"subagent","id":"agent-uses","what":"Find every use of the stale token","since":"2026-11-10T21:52:30Z"},
            {"kind":"background_task","id":"task-storybook","what":"pnpm storybook","since":"2026-11-10T21:44:00Z"},
            {"kind":"subagent","id":"agent-classic","what":"Compare the chip with Classic","since":"2026-11-10T21:58:20Z"},
            {"kind":"background_task","id":"task-build","what":"cargo build","since":"2026-11-10T21:46:40Z"},
            {"kind":"subagent","id":"agent-tooltips","what":"List the tooltips that name a state","since":"2026-11-10T22:00:10Z"},
            {"kind":"background_task","id":"task-watch","what":"make watch","since":"2026-11-10T21:49:05Z"},
            {"kind":"subagent","id":"agent-rules","what":"Read the contrast rules in the design system","since":"2026-11-10T22:01:45Z"},
            {"kind":"background_task","id":"task-api","what":"go run ./cmd/api","since":"2026-11-10T21:55:00Z"}
        ]"#;
        let running = ipc::decode::<Vec<ipc::RunningWork>>("RunningWork", raw).map_err(|why| why.to_string())?;
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "tool-agent") {
            one.running = running;
        }
    }
    // Now's figures count from now, so the scenario's clock is moved to the run's.
    if matches!(scenario, "job-now" | "job-open" | "job-watching" | "job-spine" | "job-workflow" | "job-lanes" | "job-lanes-marks") {
        for one in &mut sessions {
            one.last_heard_at = one.last_heard_at.as_ref().map(|at| shifted(NOW_ANCHOR, at));
            for visit in &mut one.workflow_visits {
                visit.since = shifted(NOW_ANCHOR, &visit.since);
            }
            if let Some(held) = one.plan.as_mut().and_then(|plan| plan.held.as_mut()) {
                held.since = shifted(NOW_ANCHOR, &held.since);
            }
        }
    }
    // Every other walk was drawn before a workflow's steps were zones: their Jobs follow none, but for
    // the made walk's Job on a workflow that lands in a report.
    if !matches!(scenario, "job-workflow" | "job-lanes" | "job-lanes-marks" | "plan-tab" | "plan-small") {
        for one in sessions.iter_mut().filter(|one| !(scenario == "job-made" && one.id.as_str() == "mock-04")) {
            one.workflow = None;
            one.workflow_step = None;
            one.workflow_copy = None;
        }
    }
    if scenario == "job-waits" {
        waiting_jobs(&mut sessions)?;
    }
    if scenario == "check-leftovers" {
        leftovers_job(&mut sessions);
    }
    if scenario == "check-ask" {
        check_ask_job(&mut sessions);
    }
    if matches!(scenario, "new-project" | "project-filter" | "file-viewer" | "first-mate" | "leads") {
        sessions.retain(|one| one.id.as_str() != SIDE_JOB);
    }
    if matches!(scenario, "first-mate" | "leads") {
        sessions.push(first_mate_session()?);
    }
    if scenario == "leads" {
        sessions.push(lead_session()?);
    }
    if matches!(scenario, "jobs-projects" | "project-filter" | "file-viewer" | "first-mate" | "leads") {
        let facts = |project: &str| {
            let raw = format!(r#"{{"turn":{{"state":"idle"}},"mode":"auto","running":false,"project":"{project}"}}"#);
            ipc::decode::<ipc::HostedFacts>("HostedFacts", raw.as_bytes()).map_err(|why| why.to_string())
        };
        for one in &mut sessions {
            let project = match one.manifest_id.as_ref().map(|id| id.as_str()) {
                Some("armada") => "armada",
                Some("sample-web") => "storefront",
                _ => continue,
            };
            match one.hosted.as_mut() {
                Some(hosted) => hosted.project = Some(project.to_string()),
                None => one.hosted = Some(facts(project)?),
            }
        }
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-06").filter(|_| scenario == "jobs-projects") {
            one.title = None;
        }
    }
    // The composer walk's Jobs of Armada are in its project, so `@` offers the project's features.
    if scenario == "job-view-composer" {
        for one in sessions.iter_mut().filter(|one| one.manifest_id.as_ref().is_some_and(|id| id.as_str() == "armada")) {
            if let Some(hosted) = one.hosted.as_mut() {
                hosted.project = Some("armada".to_string());
            }
        }
    }
    // The first stuck pull request's Job holds the row Fleet raises for a stuck merge queue, on the repository the stuck scene draws.
    if scenario == "queue-stuck" {
        let root = crate::merge_strip::stuck_view().root;
        let item = format!(r#"{{"id":"queue-stuck:{root}","text":"The merge queue is stuck: native got no runner.","since":"2026-11-09T14:20:00Z","source":"fleet_call","act":{{"kind":"queue_stuck","target":"{root}"}}}}"#);
        let item = ipc::decode::<WaitingItem>("stuck queue item", item.as_bytes()).map_err(|why| why.to_string())?;
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-02") {
            one.waiting_for.push(item);
        }
    }
    if scenario == "needs-long" {
        let asked = ipc::decode::<WaitingItem>("long item", NEEDS_LONG_ASK.as_bytes()).map_err(|why| why.to_string())?;
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-01") {
            one.waiting_for.insert(0, asked);
        }
    }
    // A round of a quiz waits on the second Job as one item, as Fleet derives it: three questions, one several-pick and one with a talk.
    if scenario == "needs-quiz" {
        let round = ipc::decode::<WaitingItem>("quiz item", NEEDS_QUIZ_ROUND.as_bytes()).map_err(|why| why.to_string())?;
        // The second Job has nothing else waiting, so the round's card is what the panel opens on.
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-02") {
            one.waiting_for.insert(0, round);
        }
    }
    // A four-question round and a vote among three takes wait on the second Job together, the round first.
    if scenario == "needs-quiz-and-takes" {
        let round = ipc::decode::<WaitingItem>("quiz item", CHAT_ROWS_ROUND.as_bytes()).map_err(|why| why.to_string())?;
        let takes = format!(r#"{{"id":"agent-chat-mark","text":"Which mark reads best on a chat row?","since":"2026-11-30T09:14:00Z","source":"agent","artifact":"{}"}}"#, crate::mock_parts::CHAT_MARK_ID);
        let takes = ipc::decode::<WaitingItem>("takes item", takes.as_bytes()).map_err(|why| why.to_string())?;
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == crate::mock_parts::CHAT_MARK_JOB) {
            one.waiting_for.insert(0, round);
            one.waiting_for.insert(1, takes);
        }
    }
    // A score vote among three sample documents waits on the second Job alone.
    if scenario == "score-takes" {
        let takes = format!(r#"{{"id":"agent-samples","text":"Which parts of each document stay?","since":"2026-12-03T09:10:00Z","source":"agent","artifact":"{}"}}"#, crate::mock_parts::SCORE_ID);
        let takes = ipc::decode::<WaitingItem>("score item", takes.as_bytes()).map_err(|why| why.to_string())?;
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == crate::mock_parts::CHAT_MARK_JOB) {
            one.waiting_for.insert(0, takes);
        }
    }
    if scenario == "option-pictures" {
        let asked = ipc::decode::<WaitingItem>("picture item", OPTION_PICTURES_ASK.as_bytes()).map_err(|why| why.to_string())?;
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-01") {
            one.waiting_for.insert(0, asked);
        }
    }
    if scenario == "job-spine" {
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-01") {
            one.started = Some(spine_starts().started);
        }
    }
    if matches!(scenario, "job-lanes" | "job-lanes-marks") {
        let mut lanes = ipc::decode::<ipc::JobLanesView>("JobLanesView", include_bytes!("../fixtures/job-lanes.json")).map_err(|why| why.to_string())?;
        if scenario == "job-lanes-marks" {
            lanes_marks(&mut lanes);
        } else if let Some(rule) = lanes.rules.iter_mut().find(|rule| rule.id == "open-draft:pr-88") {
            // Moved to the run's clock, so the lanes hold a rule from today beside the earlier day's.
            rule.fired_at = rule.fired_at.as_ref().map(|at| shifted(NOW_ANCHOR, at));
        }
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-07") {
            one.workflow_step = Some(1);
            one.workflow_visits.truncate(2);
            one.lanes = Some(lanes);
        }
        // The Job it started has a Workflow of its own, which its lane opens.
        let child = ipc::decode::<ipc::JobLanesView>("JobLanesView", include_bytes!("../fixtures/job-lanes-child.json")).map_err(|why| why.to_string())?;
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-10") {
            one.lanes = Some(child);
        }
    }
    // The gated plan's live stretch is held on his walk, which Fleet asks him about.
    if scenario == "job-workflow" {
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-04") {
            let item = ipc::decode::<ipc::WaitingItem>("walk item", br#"{"id":"walk:armada://walk/docsIndex","text":"Walk the new index","since":"2026-11-09T14:20:00Z","source":"walk","act":{"kind":"walk","target":"armada://walk/docsIndex"}}"#).map_err(|why| why.to_string())?;
            one.waiting_for.push(item);
        }
    }
    // The page planned in its margin asks him to approve it, as Fleet lists a page put to him: `document:<page>`.
    if scenario == "planning-margin" {
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "plan-job") {
            let item = br#"{"id":"document:quiet","text":"Approve Quiet hours for notices","since":"2026-11-20T05:30:00Z","source":"document"}"#;
            one.waiting_for.push(ipc::decode::<ipc::WaitingItem>("page item", item).map_err(|why| why.to_string())?);
            // A page put to him holds the Job on him, ahead of its turn: Fleet marks it Waiting, and it needs him.
            one.mark = Some(ipc::JobMark { state: ipc::JobState::Waiting, lamp: ipc::JobLamp::Needs, group: ipc::JobGroup::Needs });
        }
    }
    // A Job holding builds to try waits on him with one item, as Fleet raises it: `Ready to try`, named by the Job's id.
    if matches!(scenario, "ready-to-try" | "ready-second" | "walk-builds") {
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "tool-edit") {
            let card = "try:tool-edit";
            let item = format!(r#"{{"id":"{card}","text":"Ready to try","since":"2026-11-15T14:02:00Z","source":"ready_to_try","artifact":"{card}","act":{{"kind":"message","target":"tool-edit"}}}}"#);
            one.waiting_for.push(ipc::decode::<ipc::WaitingItem>("ready item", item.as_bytes()).map_err(|why| why.to_string())?);
            one.mark = Some(ipc::JobMark { state: ipc::JobState::Working, lamp: ipc::JobLamp::Needs, group: ipc::JobGroup::Needs });
        }
    }
    // The question that stands before the builds on its list: its card is the first the thread draws.
    if scenario == "ready-second" {
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "tool-edit") {
            let wire = r#"{"id":"pick","text":"Which colour does the stale chip take?","since":"2026-11-15T13:00:00Z","source":"agent","act":{"kind":"answer","target":"pick"},"options":[{"label":"Amber"},{"label":"Grey"}]}"#;
            one.waiting_for.push(ipc::decode::<ipc::WaitingItem>("question item", wire.as_bytes()).map_err(|why| why.to_string())?);
        }
    }
    // Two Jobs of a work repository and one of Armada, each holding a build to try.
    if scenario == "ready-to-try-work-repo" {
        work_repo_jobs(&mut sessions)?;
    }
    // Six Jobs each holding a build to try: five cars on the train, their tests at each stage, and one with the train off.
    if scenario == "train-car-card" {
        train_jobs(&mut sessions)?;
    }
    // The Job's native walks that Fleet is building or has built are owed him as they are shown, each with the artifact that
    // names it; the one whose build failed is not, as Fleet raises no item for it. Three more Jobs hold a walk he sent notes on.
    if scenario == "walk-builds" {
        for (job, walks) in [
            ("tool-edit", &[("Walk bar buttons", "walkBarButtons", "Walk the bar buttons"), ("Strip marks", "stripMarks", "Walk the strip marks")][..]),
            ("tool-search", &[("Queue search", "queueSearch", "Walk the queue search")][..]),
            ("tool-run", &[("Docs check", "docsCheck", "Walk the docs check")][..]),
            ("tool-read", &[("Router map", "routerMap", "Walk the router map")][..]),
        ] {
            let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == job) else { continue };
            for (title, name, text) in walks {
                let url = format!("armada://walk/{name}");
                let artifact = format!(r#"{{"kind":"artifact","target":"{url}","state":"standing","detail":{{"form":"window","title":"{title}","brief":"{WALK_BRIEF}"}},"since":"2026-11-15T14:25:00Z","changed_at":"2026-11-15T14:25:00Z"}}"#);
                one.attachments.push(ipc::decode::<ipc::Attachment>("walk artifact", artifact.as_bytes()).map_err(|why| why.to_string())?);
                let item = format!(r#"{{"id":"walk:{url}","text":"{text}","since":"2026-11-15T14:25:00Z","source":"walk","act":{{"kind":"walk","target":"{url}"}}}}"#);
                one.waiting_for.push(ipc::decode::<ipc::WaitingItem>("walk item", item.as_bytes()).map_err(|why| why.to_string())?);
            }
        }
    }
    // The first Job owes him one walk, of a page on this machine, with the steps its Job passed to `show_window`.
    if scenario == "job-web-walk" {
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-01") {
            let url = format!("file://{}/fixtures/web-walk-page.html", env!("CARGO_MANIFEST_DIR"));
            let steps = orders_steps();
            one.waiting_for.retain(|item| item.source != ipc::WaitingSource::Walk);
            one.attachments.retain(|attachment| !attachment.target.starts_with("armada://walk/"));
            let wire = format!(r#"{{"kind":"artifact","target":"{url}","state":"standing","detail":{{"form":"window","title":"Orders page","brief":"The orders list has a search box and Add order. Export moved under the list.","steps":{}}},"since":"2026-11-09T14:05:00Z","changed_at":"2026-11-09T14:05:00Z"}}"#, ipc::encode(&steps).map_err(|why| format!("{why:?}"))?);
            one.attachments.push(ipc::decode::<ipc::Attachment>("web walk", wire.as_bytes()).map_err(|why| why.to_string())?);
            let item = format!(r#"{{"id":"walk:{url}","text":"Walk the orders page","since":"2026-11-09T14:05:00Z","source":"walk","act":{{"kind":"walk","target":"{url}"}}}}"#);
            one.waiting_for.push(ipc::decode::<ipc::WaitingItem>("web walk item", item.as_bytes()).map_err(|why| why.to_string())?);
        }
    }
    // Each open sketch waits on him as its own item, newest drawn first, as Fleet lists them.
    if scenario == "sketches-several" {
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "tool-edit") {
            for (title, since) in [("Freshness chip", "2026-11-10T22:00:41Z"), ("Merge line flow", "2026-11-10T21:58:12Z")] {
                let wire = format!(r#"{{"id":"sketch:{title}","text":"{title}","since":"{since}","source":"sketch","act":{{"kind":"message","target":"tool-edit"}}}}"#);
                one.waiting_for.push(ipc::decode::<WaitingItem>("sketch item", wire.as_bytes()).map_err(|why| why.to_string())?);
            }
        }
    }
    // The Job's one artifact of parts is what the question asks about, named by its id; the second item names one it no longer holds.
    if scenario == "artifact-asides" {
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == crate::mock_parts::JOB) {
            let wire = format!(r#"[{{"id":"agent-asides","text":"Where should an aside open?","since":"2026-11-14T10:05:00Z","source":"agent","artifact":"{}"}}]"#, crate::mock_parts::ASIDES_ID);
            one.waiting_for.extend(ipc::decode::<Vec<WaitingItem>>("artifact items", wire.as_bytes()).map_err(|why| why.to_string())?);
        }
    }
    if scenario == "artifact-parts" {
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == crate::mock_parts::JOB) {
            let wire = format!(
                r#"[{{"id":"agent-parts","text":"Which step bar do you want?","since":"2026-11-14T10:05:00Z","source":"agent","options":[{{"label":"Bar under the title"}},{{"label":"Rail beside it"}}],"artifact":"{}"}},{{"id":"agent-retired","text":"Check the old step bar sketch","since":"2026-11-14T10:02:00Z","source":"agent","artifact":"sketch:Retired step bar"}}]"#,
                crate::mock_parts::ID
            );
            one.waiting_for.extend(ipc::decode::<Vec<WaitingItem>>("artifact items", wire.as_bytes()).map_err(|why| why.to_string())?);
        }
    }
    // The Job that holds the folds' artifacts is running a call, and says what it is doing in the words its row uses.
    if scenario == "artifact-folds" {
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == crate::mock_parts::JOB) {
            one.activity = Some(ipc::SessionActivity { now: Some("Reading page_votes.rs".into()), ..Default::default() });
        }
    }
    if scenario == "usage-pacing" {
        pace_held(&mut sessions);
    }
    // The first Job needs him and is snoozed until the afternoon: Fleet pauses it, and it keeps its items and raises nothing.
    if scenario == "jobs-snoozed" {
        if let (Some(one), Some(now)) = (sessions.iter_mut().find(|one| one.id.as_str() == "mock-01"), fixed_now()) {
            one.snoozed_until = Some(crate::snooze::instant_of((now + chrono::Duration::minutes(148)).with_timezone(&chrono::Utc)));
            if let Some(hosted) = one.hosted.as_mut() {
                hosted.paused = Some(ipc::SessionPaused { at: crate::snooze::instant_of(now.with_timezone(&chrono::Utc)), resuming: false });
            }
        }
    }
    if scenario == "review-asks" {
        review_asks_ages(&mut sessions, &REVIEW_ASK_AGES);
    }
    if scenario == "one-ask" {
        review_asks_ages(&mut sessions, &ONE_ASK_AGES);
    }
    if scenario == "needs-you-flat" {
        review_asks_ages(&mut sessions, &FLAT_AGES);
    }
    if scenario == "claim-waits" {
        claim_waits(&mut sessions)?;
    }
    if scenario == "judge-cards" || scenario == "judge-types" || scenario == "jobs-two-judges" {
        judge_readings(&mut sessions)?;
    }
    if scenario == "jobs-two-judges" {
        second_judge(&mut sessions)?;
    }
    if scenario == "slot-wait" {
        slot_wait(&mut sessions);
    }
    // Needs you asks about the watch that ended not ours, as Fleet derives the item.
    if scenario == "job-watching" {
        for ask in watch_reads().asks {
            if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == ask.session_id) {
                one.waiting_for.push(ask.item);
            }
        }
    }
    if scenario == "plan-small" {
        plan_small(&mut sessions)?;
    }
    // The reach card the thread's head holds is on the list as Fleet lists one (`ask_cards.rs`), so the card stands open over the box.
    if scenario == "trust-this-job" {
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-04") {
            let item = br#"{"id":"perm:call-2","text":"Bash cp docs/INDEX.md ~/Desktop/index-audit.md","since":"2026-12-10T14:03:00Z","source":"permission","act":{"kind":"answer","target":"call-2"},"options":[{"label":"Allow once"},{"label":"Refuse"},{"label":"Trust this job"},{"label":"Always allow"},{"label":"Always allow for this job"},{"label":"Allow calls like this for this job"},{"label":"Always block"}]}"#;
            one.waiting_for.push(ipc::decode::<WaitingItem>("trust ask item", item).map_err(|why| why.to_string())?);
        }
    }
    card_items(scenario, &mut sessions);
    fleet_places(&mut sessions);
    if scenario == "asks-answered" {
        asks_answered(&mut sessions)?;
    }
    if scenario == "plan-two-judges" {
        plan_two_judges(&mut sessions)?;
    }
    Ok(sessions)
}

/// The Job under way again with a To do waiting, and again with its plan grown to seven steps; and the Plan tab's Job on
/// a workflow with no plan, which keeps its bars.
fn plan_small(sessions: &mut Vec<SessionRecord>) -> Result<(), String> {
    let under_way = sessions.iter().find(|one| one.id.as_str() == "plan-tr-2").cloned().ok_or("the plan track holds its Job under way")?;
    let mut todo = under_way.clone();
    todo.id = ipc::SessionId::carried("plan-sm-todo");
    todo.title = Some("Pause a Job, with a To do".into());
    let item = r#"{"id":"restart","text":"Restart Fleet","since":"2026-11-30T10:00:00Z","source":"agent","steps":["Quit Bridge","Run `scripts/restart`"]}"#;
    todo.waiting_for = vec![ipc::decode::<ipc::WaitingItem>("item", item.as_bytes()).map_err(|why| why.to_string())?];
    let mut long = under_way;
    long.id = ipc::SessionId::carried("plan-sm-long");
    long.title = Some("Pause a Job, long plan".into());
    if let Some(plan) = long.plan.as_mut() {
        let (done, now, open) = (plan.groups[0].clone(), plan.groups[1].clone(), plan.groups[2].clone());
        let named = |mut group: ipc::SessionPlanGroup, id: &str, title: &str| {
            group.id = id.to_string();
            group.title = title.to_string();
            group.sketches.clear();
            group
        };
        plan.groups = vec![
            named(done.clone(), "long-1", "Record the headline"),
            named(done.clone(), "long-2", "Draw the card"),
            named(done, "long-3", "Fold the card"),
            named(now, "long-4", "Draw the Plan tab"),
            named(open.clone(), "long-5", "Line over the box"),
            named(open.clone(), "long-6", "Mini track on the row"),
            named(open, "long-7", "Land the forms"),
        ];
    }
    let plan_tab = ipc::decode::<SessionList>("SessionList", include_bytes!("../fixtures/plan-tab.json")).map_err(|why| why.to_string())?;
    let no_plan = plan_tab.sessions.into_iter().find(|one| one.id.as_str() == "plan-tab-2").ok_or("the Plan tab holds its Job with no plan")?;
    sessions.extend([todo, long, no_plan]);
    Ok(())
}

/// The first Job's open card answered from the sheet: its two items gone, and his answers kept as Fleet keeps them.
fn asks_answered(sessions: &mut [SessionRecord]) -> Result<(), String> {
    let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-01") else { return Ok(()) };
    one.waiting_for.retain(|item| !item.id.starts_with("ask:call-1"));
    one.answers = ipc::decode::<Vec<ipc::AnsweredAsk>>("answers", include_bytes!("../fixtures/asks-answered.json")).map_err(|why| why.to_string())?;
    Ok(())
}

/// Each question of a card a thread holds open is an item of its own, as Fleet lists it (`ask_cards.rs`): `ask:<call>`
/// for the first and `ask:<call>#<n>` after it, titled with its question and carrying its choices.
fn card_items(scenario: &str, sessions: &mut [SessionRecord]) {
    let Ok(threads) = fixture_threads(scenario) else { return };
    for one in sessions.iter_mut() {
        let Some(asked) = threads.get(one.id.as_str()).and_then(|thread| thread.head.asked.as_ref()) else { continue };
        let call = &asked.call;
        for (at, question) in call.questions.iter().enumerate() {
            let id = if at == 0 { format!("ask:{}", call.call) } else { format!("ask:{}#{at}", call.call) };
            let choices: Vec<ipc::WaitingOption> = question
                .options
                .iter()
                .map(|choice| ipc::WaitingOption { label: choice.label.clone(), description: Some(choice.description.clone()).filter(|said| !said.trim().is_empty()), picture: None })
                .collect();
            // A fixture written before Fleet carried a card's choices on its item gets them, as Fleet sends it now.
            if let Some(kept) = one.waiting_for.iter_mut().find(|item| item.id == id) {
                if kept.options.is_empty() {
                    kept.options = choices;
                }
                continue;
            }
            one.waiting_for.push(WaitingItem {
                order: 0,
                why: String::new(),
                approves: false,
                id,
                text: question.question.clone(),
                since: call.asked_at.clone(),
                source: WaitingSource::AskCard,
                act: Some(ipc::WaitingAct { kind: WaitingActKind::Answer, target: call.call.clone(), on: None }),
                options: choices,
                steps: Vec::new(),
                place: None,
                confirmed: false,
                holders: Vec::new(),
                creating_since: None,
                create_refused: None,
                artifact: None,
                goal_met: None,
                done: None,
                quiz: None,
                read: None,
                about_jobs: Vec::new(),
                area: None,
                check_leftovers: None,
                check_ask: None,
                first_mate: None,
            });
        }
    }
}

/// Native Bridge foundation's pull request with three Ask me checks waiting for his OK, one blocking, so the merge waits.
fn check_ask_job(sessions: &mut [SessionRecord]) {
    let check = |id: &str, name: &str, model: &str, paths: &[&str], blocking: bool| ipc::AskedCheck {
        id: id.into(),
        name: name.into(),
        model: model.into(),
        scope: ipc::RuleNarrowing { paths: paths.iter().map(|one| one.to_string()).collect(), ..ipc::RuleNarrowing::default() },
        blocking,
    };
    let card = ipc::CheckAsk {
        repository: "armada".into(),
        number: 212,
        title: "Add invoice export".into(),
        checks: vec![
            check("sql-safety", "SQL safety", "sonnet", &["src/db/**"], true),
            check("api-breaking-changes", "API breaking changes", "opus", &["api/**"], false),
            check("risks", "Risks", "opus", &[], false),
        ],
        merge_held: true,
    };
    let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-02") else { return };
    one.waiting_for.push(WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id: "check_ask:armada#212".into(),
        text: "Run SQL safety, API breaking changes and Risks on #212 Add invoice export?".into(),
        since: ipc::Instant::carried("2026-11-09T14:30:00Z"),
        source: WaitingSource::CheckAsk,
        act: None,
        options: Vec::new(),
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: None,
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: None,
        check_ask: Some(card),
        first_mate: None,
    });
}

/// Native Bridge foundation's pull request after its fix round, as the design drew it: the Job fixed three, one blocking
/// finding it disputes holds the merge, an advisory one it left, and runs past the cap wait.
fn leftovers_job(sessions: &mut [SessionRecord]) {
    let place = |path: &str, start: u64, end: u64| Some(ipc::ReviewPlace { path: path.into(), side: ipc::DiffSide::Right, start, end });
    let card = ipc::CheckLeftovers {
        repository: "armada".into(),
        number: 212,
        title: "Add invoice export".into(),
        findings: vec![
            ipc::CheckLeftover {
                id: "sql-safety-1".into(),
                tool: "SQL safety".into(),
                blocking: true,
                place: place("src/db/export.rs", 48, 52),
                title: "Date filter built by string concatenation".into(),
                detail: "The export query builds its date filter by string concatenation.".into(),
                mark: ipc::FindingMark::Disputed,
                why: Some("the dates come from a typed NaiveDate, never from user text.".into()),
                lines: Some(
                    "let mut query = String::from(\"SELECT * FROM invoices WHERE 1 = 1\");\nif let Some(from) = filter.from {\n    query.push_str(&format!(\" AND issued_on >= '{from}'\"));\n}\nlet rows = conn.query(&query, &[])?;"
                        .into(),
                ),
            },
            ipc::CheckLeftover {
                id: "bugs-2".into(),
                tool: "Possible bugs".into(),
                blocking: false,
                place: place("src/export/csv.rs", 110, 110),
                title: "Empty invoice list writes a header alone".into(),
                detail: "An empty invoice list writes a header with no rows, which the importer reads as an error.".into(),
                mark: ipc::FindingMark::Unmarked,
                why: None,
                lines: Some("    writer.write_record(HEADER)?;".into()),
            },
        ],
        fixed: 3,
        merge_held: true,
        held_at_cap: true,
        cap_cents: Some(400),
    };
    let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-02") else { return };
    // A question first, so the card steps to the leftovers with ‹ and ›.
    let option = |label: &str, description: &str| ipc::WaitingOption { label: label.into(), description: Some(description.into()), picture: None };
    one.waiting_for.push(WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id: "agent-export-dates".into(),
        text: "Which date format does the export write?".into(),
        since: ipc::Instant::carried("2026-11-09T14:10:00Z"),
        source: WaitingSource::Agent,
        act: Some(ipc::WaitingAct { kind: WaitingActKind::Message, target: "mock-02".into(), on: None }),
        options: vec![option("ISO 8601 (Recommended)", "What the importer reads already."), option("Day, month, year", "What the invoices print. The importer needs a change.")],
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: None,
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: None,
        check_ask: None,
        first_mate: None,
    });
    one.waiting_for.push(WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id: "check_leftovers:armada#212".into(),
        text: "PR #212 \u{b7} Add invoice export".into(),
        since: ipc::Instant::carried("2026-11-09T14:30:00Z"),
        source: WaitingSource::CheckLeftovers,
        act: None,
        options: Vec::new(),
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: None,
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: Some(card),
        check_ask: None,
        first_mate: None,
    });
}

/// Where the first Job named its own order (`order_waiting`): its two questions first, each with its why.
const JOB_PLACES: [(&str, &str); 2] = [("ask:call-1", "The chip's colour waits on your pick"), ("ask:call-1#1", "The tooltip's words wait on where the count shows")];

/// Each ask's place and why, as Fleet sends them (`needs_first.rs`): the first Job's own order first, then the rest
/// by band (blocks the work, a page, a build to try, done) and the list's own order within one, with Fleet's sentence.
fn fleet_places(sessions: &mut [SessionRecord]) {
    for one in sessions.iter_mut() {
        let named = |item: &WaitingItem| if one.id.as_str() == "mock-01" { JOB_PLACES.iter().position(|(id, _)| *id == item.id) } else { None };
        let band = |item: &WaitingItem| match item.source {
            WaitingSource::Document => (2, "A page to read"),
            WaitingSource::ReadyToTry => (3, "The work is ready to try"),
            WaitingSource::Done => (4, "The work is done"),
            _ => (1, "The work waits on your answer"),
        };
        let mut keyed: Vec<((usize, usize), WaitingItem)> = std::mem::take(&mut one.waiting_for)
            .into_iter()
            .map(|item| {
                let key = match named(&item) {
                    Some(at) => (0, at),
                    None => (band(&item).0, 0),
                };
                (key, item)
            })
            .collect();
        keyed.sort_by_key(|(key, _)| *key);
        for (at, (_, mut item)) in keyed.into_iter().enumerate() {
            if item.order == 0 {
                item.why = match named(&item) {
                    Some(place) => JOB_PLACES[place].1.to_string(),
                    None => band(&item).1.to_string(),
                };
            }
            item.order = u32::try_from(at + 1).unwrap_or(u32::MAX);
            one.waiting_for.push(item);
        }
    }
}

/// How long each ask of `review-asks` has waited, in minutes before the run, so its row reads as it was written.
const REVIEW_ASK_AGES: [(&str, i64); 7] =
    [("agent-place", 4), ("plan:1", 12), ("agent-stale", 30), ("try:mock-01", 60), ("draft:dra-401", 18), ("agent-tests", 41), ("document:feature-guide", 9)];

/// How long ago each `one-ask` ask was put, in minutes.
const ONE_ASK_AGES: [(&str, i64); 5] = [("plan:1", 42), ("agent-rounds", 30), ("draft:dra-101", 22), ("agent-width", 12), ("try:mock-01", 3)];
/// How long ago each ask of `needs-you-flat` was raised, in minutes: the started Job's question a minute ago.
const FLAT_AGES: [(&str, i64); 3] = [("agent-margin", 1), ("agent-return", 6), ("handoff:ho-7", 14)];

fn review_asks_ages(sessions: &mut [SessionRecord], ages: &[(&str, i64)]) {
    for one in sessions.iter_mut() {
        for item in &mut one.waiting_for {
            if let Some((_, minutes)) = ages.iter().find(|(id, _)| *id == item.id) {
                item.since = crate::snooze::instant_of(chrono::Utc::now() - chrono::Duration::minutes(*minutes));
            }
        }
    }
}

/// Audit the docs index is held while the week is ahead of its pace, and resumes at four o'clock on the same clock.
fn pace_held(sessions: &mut [SessionRecord]) {
    use chrono::TimeZone;
    let resumes = chrono::Local.with_ymd_and_hms(2026, 11, 13, 16, 0, 0).single().map(|at| crate::snooze::instant_of(at.with_timezone(&chrono::Utc)));
    if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-04") {
        one.pace_held = Some(ipc::PaceHeld { resumes_at: resumes, at_reset: false });
    }
}

/// The claims walk's waits by Job, each moved to the run's clock so it reads as long as it was written.
/// Audit the docs index waits for a slot, second in line for twelve minutes. Native Bridge foundation holds slot 9 and
/// has been quiet forty minutes, so Free offers it; Pocket sign-in holds slot 4 and is working, so Free leaves it.
fn slot_wait(sessions: &mut [SessionRecord]) {
    let ago = |minutes: i64| crate::snooze::instant_of(chrono::Utc::now() - chrono::Duration::minutes(minutes));
    let holder = |slot: u32, id: &str, title: &str, quiet: i64, keeps: Option<ipc::SlotKeeps>| ipc::SlotHolder {
        slot,
        job: ipc::SlotHolderJob { id: id.to_string(), title: title.to_string() },
        quiet_since: ago(quiet),
        keeps,
    };
    if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-04") {
        one.slot_wait = Some(ipc::SlotWait {
            since: ago(12),
            ahead: 1,
            holders: vec![holder(9, "mock-02", "Native Bridge foundation", 40, None), holder(4, "mock-05", "Pocket sign-in on the phone", 2, Some(ipc::SlotKeeps::Running))],
            creating_since: None,
            create_refused: None,
        });
    }
}

fn claim_waits(sessions: &mut [SessionRecord]) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Held {
        session_id: String,
        #[serde(default)]
        claim_waits: Vec<ipc::ClaimWait>,
        #[serde(default)]
        claims_unsent: bool,
    }
    let read: Vec<Held> = serde_json::from_slice(include_bytes!("../fixtures/claim-waits.json")).map_err(|why| why.to_string())?;
    for held in read {
        if let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == held.session_id) {
            one.claim_waits = held.claim_waits.into_iter().map(|wait| ipc::ClaimWait { since: shifted(NOW_ANCHOR, &wait.since), ..wait }).collect();
            one.claims_unsent = held.claims_unsent;
        }
    }
    Ok(())
}

/// The moment `jobs-snoozed` and `usage-pacing` count from, so the times they name read the same on every run and in every
/// zone: 14:02 on 13 Nov 2026, local. `None` for any other scenario, which reads the real clock.
pub fn fixed_now() -> Option<chrono::DateTime<chrono::Local>> {
    use chrono::TimeZone;
    let held = SCENARIO.lock().ok()?;
    if !matches!(held.as_str(), "jobs-snoozed" | "usage-pacing") {
        return None;
    }
    chrono::Local.with_ymd_and_hms(2026, 11, 13, 14, 2, 0).single()
}

/// The instant `job-now` was written at, which a run moves to its own now.
const NOW_ANCHOR: &str = "2026-11-09T14:45:00Z";

/// The repositories Fleet would serve (`GET /repositories`) in the walks: the four the title bar's
/// switcher is drawn from, the last with no Manifest.
/// The Side Job the walks' mock shells start.
pub const SIDE_JOB: &str = "s-7c41e2a9";

/// Armada's first mate in the `first-mate` walk: its own session, never a Job in the list, holding a clash between two Jobs
/// and a switch to move from Try to On for him. What the wire does not carry yet is `jobs::first_mate::begin_mock`'s.
pub const FIRST_MATE: &str = "s-f1a7e000";

fn first_mate_session() -> Result<SessionRecord, String> {
    let raw = format!(
        r#"{{"id":"{FIRST_MATE}","harness":"harness","origin":"bridge","cwd":"/sessions/armada","state":"live",
        "started_at":"2026-11-12T08:00:00Z","last_seen_at":"2026-11-12T09:40:00Z","usage":{{}},"attachments":[],"standing":"idle",
        "operator":true,"hosted":{{"turn":{{"state":"idle"}},"mode":"auto","running":false,"project":"armada"}},
        "waiting_for":[
          {{"id":"mate-clash","text":"Two Jobs change the merge line. Which lands first?","since":"2026-11-12T09:30:00Z","source":"agent",
            "act":{{"kind":"answer","target":"mate-clash"}},"order":1,"area":"Bridge","about_jobs":["mock-01","mock-03"],
            "read":"The chip is ready and the thread rows are not. The chip lands today; the thread rows lose half a day to rebase.",
            "options":[{{"label":"Freshness chip first, thread rows rebase"}},{{"label":"Combine into one branch"}},{{"label":"Thread rows first"}}]}},
          {{"id":"mate-switch","text":"Move Answer simple asks from Try to On?","since":"2026-11-12T09:35:00Z","source":"agent",
            "act":{{"kind":"answer","target":"mate-switch"}},"order":2,
            "options":[{{"label":"Move it to On"}},{{"label":"Keep it on Try"}}]}}
        ]}}"#
    );
    ipc::decode::<SessionRecord>("first mate", raw.as_bytes()).map_err(|why| why.to_string())
}

/// The lead in the `leads` walk: a Job of Armada's like any, whose phases and talk are `jobs::lead::begin_mock`'s until Fleet
/// serves leads.
pub const LEAD: &str = "s-1ead0001";

fn lead_session() -> Result<SessionRecord, String> {
    let raw = format!(
        r#"{{"id":"{LEAD}","harness":"harness","origin":"bridge","cwd":"/repos/armada","state":"live","title":"Pocket sync",
        "manifest_id":"armada","started_at":"2026-11-12T07:00:00Z","last_seen_at":"2026-11-12T09:40:00Z","usage":{{}},"attachments":[],
        "standing":"working","waiting_for":[]}}"#
    );
    ipc::decode::<SessionRecord>("lead", raw.as_bytes()).map_err(|why| why.to_string())
}

/// The Side Job as Fleet lists it once started in repository `repository`, for `project` where it was started for one.
pub fn started_side_job(repository: &str, project: Option<&str>) -> Result<SessionRecord, String> {
    let mut one = ipc::decode::<SessionList>("SessionList", include_bytes!("../fixtures/side-jobs.json"))
        .map_err(|why| why.to_string())?
        .sessions
        .into_iter()
        .find(|one| one.id.as_str() == SIDE_JOB)
        .ok_or("the side job fixture holds no Side Job")?;
    one.manifest_id = Some(ipc::ManifestId::carried(repository.to_string()));
    one.cwd = format!("/repos/{repository}");
    if let Some(project) = project {
        let raw = format!(r#"{{"turn":{{"state":"idle"}},"mode":"auto","running":false,"project":"{project}"}}"#);
        one.hosted = Some(ipc::decode::<ipc::HostedFacts>("HostedFacts", raw.as_bytes()).map_err(|why| why.to_string())?);
    }
    Ok(one)
}

pub fn repositories() -> Vec<ipc::RepositorySummary> {
    ipc::decode::<ipc::RepositoryList>("RepositoryList", include_bytes!("../fixtures/repositories.json"))
        .unwrap_or_else(|why| panic!("the repositories fixture does not decode: {why}"))
        .repositories
}

/// The design catalogue of the walks' repositories, as `GET /sessions/design_catalogue` answers its components and its patterns.
pub fn design_catalogue() -> (Vec<ipc::CatalogueComponent>, Vec<ipc::CataloguePattern>) {
    let component = |name: &str, file: &str| ipc::CatalogueComponent { name: name.into(), file: file.into(), ..ipc::CatalogueComponent::default() };
    let pattern = |name: &str| ipc::CataloguePattern { name: name.into(), note: None, html: String::new() };
    (
        vec![
            component("JobCard", "packages/components/src/JobCard/JobCard.tsx"),
            component("PullRequestCard", "packages/components/src/PullRequestCard/PullRequestCard.tsx"),
            component("Kbd", "packages/components/src/Kbd/Kbd.tsx"),
            component("Toast", "packages/components/src/Toast/Toast.tsx"),
            component("StatusGlyph", "packages/components/src/StatusGlyph/StatusGlyph.tsx"),
            component("Tooltip", "packages/components/src/Tooltip/Tooltip.tsx"),
        ],
        vec![pattern("Empty state"), pattern("Skeleton rows"), pattern("Toolbar with search")],
    )
}

/// The live artifacts of a project's Jobs, newest first, as `GET /sessions/project_artifacts` answers them: Armada's two
/// Jobs hold a sketch, a draft and a page each; any other project holds none.
pub fn project_artifacts(project: &str) -> Vec<ipc::ProjectArtifact> {
    if project != "armada" {
        return Vec::new();
    }
    let one = |job: &str, job_title: &str, id: &str, form: ipc::ArtifactForm, title: &str, at: &str| ipc::ProjectArtifact {
        job: ipc::SessionId::carried(job),
        job_title: job_title.into(),
        id: id.into(),
        form,
        title: title.into(),
        at: ipc::Instant::carried(at),
    };
    let (merge, rows) = ("Fix the merge line freshness chip", "Move Bridge's thread rows into Fleet");
    vec![
        one("mock-01", merge, "sketch:Freshness chip states", ipc::ArtifactForm::Sketch, "Freshness chip states", "2026-11-15T14:20:00Z"),
        one("mock-03", rows, "sketch:Thread row layout", ipc::ArtifactForm::Sketch, "Thread row layout", "2026-11-15T14:10:00Z"),
        one("mock-01", merge, "draft:Description for #3391", ipc::ArtifactForm::Draft, "Description for #3391", "2026-11-15T13:55:00Z"),
        one("mock-03", rows, ".armada/documents/thread-rows.html", ipc::ArtifactForm::Page, "Thread rows in Fleet", "2026-11-15T13:40:00Z"),
        one("mock-01", merge, ".armada/documents/merge-line.html", ipc::ArtifactForm::Page, "Merge line design", "2026-11-15T13:20:00Z"),
    ]
}

/// The folders of the walks' repositories, as `GET /repository_areas` would answer them: the New project
/// sheet opens a repository on these.
pub fn repository_areas() -> ipc::RepositoryAreas {
    ipc::decode::<ipc::RepositoryAreas>("RepositoryAreas", include_bytes!("../fixtures/new-project-areas.json"))
        .unwrap_or_else(|why| panic!("the repository areas fixture does not decode: {why}"))
}

/// His projects as `GET /projects` would answer them in the walks: two that read, over the repositories
/// above, and one whose file did not, which the switcher leaves out.
pub fn projects() -> ipc::Projects {
    let mut projects = ipc::decode::<ipc::Projects>("Projects", include_bytes!("../fixtures/projects.json"))
        .unwrap_or_else(|why| panic!("the projects fixture does not decode: {why}"));
    // On the Spine's walk, Armada holds two tasks the first Job took on.
    if SCENARIO.lock().is_ok_and(|named| named.as_str() == "job-spine") {
        projects.projects[0].rows = spine_starts().tasks;
    }
    projects
}

/// The workflows Fleet would serve (`GET /workflows`) in the walks: three of Armada's.
/// The mods on this machine: those a Job made in the scenario that walks them, Classic's `mods-themes`
/// Dusk in the one Settings walks, and none elsewhere.
pub fn mods() -> Vec<ipc::ModSummary> {
    let bytes: &[u8] = match SCENARIO.lock().as_deref().map(String::as_str) {
        Ok("job-made") => include_bytes!("../fixtures/mods-made.json"),
        Ok("jobs-many") => include_bytes!("../fixtures/mods-settings.json"),
        _ => return Vec::new(),
    };
    ipc::decode::<ipc::ModList>("mods", bytes).unwrap_or_else(|why| panic!("the mods fixture does not decode: {why}")).mods
}

/// A mock mod's sheet, as the mod folder holds it: Dusk's `theme.css` as the example mod ships it.
pub fn mod_sheet(name: &str) -> Option<&'static str> {
    (name == "dusk").then_some(include_str!("../../../packages/tokens/themes/example-mod/dusk/theme.css"))
}

pub fn workflows() -> Vec<ipc::WorkflowSummary> {
    ipc::decode::<Vec<ipc::WorkflowSummary>>("workflows", include_bytes!("../fixtures/workflows.json")).unwrap_or_else(|why| panic!("the workflows fixture does not decode: {why}"))
}

/// How the Spine's first Job was started, and the tasks of his it holds.
#[derive(Deserialize)]
struct SpineStarts {
    started: ipc::SessionStarted,
    tasks: Vec<ipc::ProjectRow>,
}

fn spine_starts() -> SpineStarts {
    ipc::decode::<SpineStarts>("spine starts", include_bytes!("../fixtures/spine-starts.json")).unwrap_or_else(|why| panic!("the spine starts fixture does not decode: {why}"))
}

/// The threads Fleet would serve for a scenario's Jobs, by Job id, as `GET /sessions/thread` answers
/// them. A scenario that serves threads serves one for every Job it lists, empty where its fixture
/// holds none, as Fleet answers for a Job with nothing in it yet; one that serves none leaves its Jobs
/// on their skeletons, and a thread Fleet refuses stays unread.
pub fn threads(scenario: &str) -> Result<HashMap<String, JobThread>, String> {
    let mut all = fixture_threads(scenario)?;
    if all.is_empty() {
        return Ok(all);
    }
    // On `plan-two-judges` the first Job asks only for its plan, so the plan is the card it opens on.
    if scenario == "plan-two-judges" {
        if let Some(thread) = all.get_mut("mock-01") {
            thread.head.asked = None;
            thread.head.sketch = None;
        }
    }
    // The first Job's card of questions was answered, so it no longer stands open over the thread.
    if scenario == "asks-answered" {
        if let Some(thread) = all.get_mut("mock-01") {
            thread.head.asked = None;
        }
    }
    // The first Job's thread ends on a question of his that nothing has answered yet.
    if scenario == "job-questions" {
        if let Some(thread) = all.get_mut("mock-01") {
            let asked = r#"{"kind":"row","row":{"kind":"message","id":"m-036","at":"2026-11-09T13:55:10Z","from":{"kind":"you"},"text":"Does a branch with no remote need a state of its own?"}}"#;
            thread.items.push(ipc::decode("question row", asked.as_bytes()).map_err(|why| why.to_string())?);
        }
    }
    if scenario == "judge-cards" || scenario == "judge-types" || scenario == "jobs-two-judges" {
        judged_cards(&mut all)?;
    }
    // The first mate's Talk is its thread: the one his Fleet held on 3 Dec 2026, his question and its reply.
    if scenario == "first-mate" {
        let thread = ipc::decode::<JobThread>("first mate thread", include_bytes!("../fixtures/first-mate-thread.json")).map_err(|why| why.to_string())?;
        all.insert(FIRST_MATE.to_string(), thread);
    }
    // The Job with a To do is the Job under way again, its thread and all.
    if scenario == "plan-small" {
        if let Some(mut thread) = all.get("plan-tr-2").cloned() {
            thread.session_id = ipc::SessionId::carried("plan-sm-todo");
            all.insert("plan-sm-todo".to_string(), thread);
        }
    }
    // The checkout page's Job names the line it changed, which opens the file there.
    if scenario == "file-viewer" {
        let said = r#"{"session_id":"mock-07","head":{"trail":{"started":"2026-11-09T12:40:00Z"}},"items":[{"kind":"row","row":{"kind":"message","id":"fv-001","at":"2026-11-09T12:41:00Z","from":{"kind":"you"},"text":"The checkout page loads twice. Can you find why?"}},{"kind":"row","row":{"kind":"message","id":"fv-002","at":"2026-11-09T12:48:00Z","from":{"kind":"agent"},"text":"`src/checkout/cart.rs:43` calls `load_cart`, and the next line calls it again, so the page reads the cart twice. I took the second call out on this Job's branch."}}]}"#;
        all.insert("mock-07".to_string(), ipc::decode::<JobThread>("file viewer thread", said.as_bytes()).map_err(|why| why.to_string())?);
    }
    for job in jobs(scenario)? {
        let id = job.id.as_str();
        if all.contains_key(id) || refused(scenario, id).is_some() {
            continue;
        }
        all.insert(id.to_string(), empty_thread(id, job.started_at.as_str())?);
    }
    // The Side Job a walk starts is not in its list yet, and has its empty thread ready.
    if matches!(scenario, "new-project" | "project-filter") {
        let started = started_side_job("armada", None)?;
        all.insert(SIDE_JOB.to_string(), empty_thread(SIDE_JOB, started.started_at.as_str())?);
    }
    Ok(all)
}

/// The thread Fleet answers for a Job with nothing in it yet: a head with its start, and no items.
pub fn empty_thread(id: &str, started: &str) -> Result<JobThread, String> {
    let empty = format!(r#"{{"session_id":"{id}","head":{{"trail":{{"started":"{started}"}}}},"items":[]}}"#);
    ipc::decode::<JobThread>("empty thread", empty.as_bytes()).map_err(|why| why.to_string())
}

/// The steps of the walk of the orders page, as a Job passes them to `show_window`.
fn orders_steps() -> String {
    let target = |role: &str, name: &str| format!(r#"{{"role":"{role}","name":"{name}"}}"#);
    format!(
        "[{},{},{},{},{},{}]",
        format!(r#"{{"say":"The page's heading names what changed","look":{}}}"#, target("heading", "Orders")),
        format!(r#"{{"say":"The search box carries its label","look":{}}}"#, target("searchbox", "Search orders")),
        format!(r#"{{"say":"Add order opens the form","press":{}}}"#, target("button", "Add order")),
        format!(r#"{{"say":"The form stands over the list","look":{}}}"#, target("dialog", "New order")),
        format!(r#"{{"say":"Cancel shuts the form","press":{}}}"#, target("button", "Cancel")),
        format!(r#"{{"say":"Export sits under the list","look":{}}}"#, target("button", "Export orders")),
    )
}

/// The walk Air's Job showed, as it names it: a page on Air's own loopback.
pub const AIR_WALK: &str = "http://localhost:5173/orders?walk=orders";

/// The page Air's Job serves from its dev server.
pub const AIR_LIVE: &str = "http://localhost:5173/";

/// What Fleet answers on a walk for a page of Air's Job: an address on this Mac, here the orders page on disk.
pub const AIR_PAGE: &str = concat!("file://", env!("CARGO_MANIFEST_DIR"), "/fixtures/web-walk-page.html");

/// Air's Job showed a walk of a page, which it owes him, and serves its dev server as the page it is building.
fn other_mac_pages(job: &mut SessionRecord) -> Result<(), String> {
    let why = |why: ipc::Undecodable| why.to_string();
    let since = job.started_at.clone();
    let steps = ipc::encode(&orders_steps()).map_err(|why| format!("{why:?}"))?;
    let window = format!(
        r#"{{"kind":"artifact","target":"{AIR_WALK}","state":"standing","detail":{{"form":"window","title":"Orders page","brief":"The orders list has a search box and Add order. Export moved under the list.","steps":{steps}}},"since":"{since}","changed_at":"{since}"}}"#,
        since = since.as_str()
    );
    job.attachments.retain(|attachment| !attachment.target.starts_with("armada://walk/"));
    job.waiting_for.retain(|item| item.source != ipc::WaitingSource::Walk);
    job.attachments.push(ipc::decode("window attachment", window.as_bytes()).map_err(why)?);
    let item = format!(r#"{{"id":"walk:{AIR_WALK}","text":"Walk the orders page","since":"{since}","source":"walk","act":{{"kind":"walk","target":"{AIR_WALK}"}}}}"#, since = since.as_str());
    job.waiting_for.push(ipc::decode("walk item", item.as_bytes()).map_err(why)?);
    let activity = job.activity.get_or_insert_with(Default::default);
    let live = format!(r#"{{"url":"{AIR_LIVE}","title":"Orders dev server"}}"#);
    activity.live = Some(ipc::decode("live page", live.as_bytes()).map_err(why)?);
    Ok(())
}

/// The threads a scenario's fixtures hold.
fn fixture_threads(scenario: &str) -> Result<HashMap<String, JobThread>, String> {
    #[derive(Deserialize)]
    struct Threads {
        threads: Vec<JobThread>,
    }
    let bytes: &[u8] = match scenario {
        "jobs-screens" | "jobs-pairing" | "jobs-other-mac" => return screens_threads(),
        "job-view" | "trust-this-job" | "quiet-restart" | "kit-mcp-loadout" | "job-for-you" | "job-questions" | "review-palette" | "side-job" | "new-project" | "project-filter" | "file-viewer" | "first-mate" | "leads" | "asks-answered" => include_bytes!("../fixtures/job-threads.json"),
        "review-grouped" => include_bytes!("../fixtures/review-grouped-threads.json"),
        "review-asks" => include_bytes!("../fixtures/review-asks-threads.json"),
        "one-ask" => include_bytes!("../fixtures/one-ask-threads.json"),
        "needs-you-flat" => include_bytes!("../fixtures/needs-you-flat-threads.json"),
        "option-pictures" => include_bytes!("../fixtures/job-threads.json"),
        // The same threads, and the first Job's agent showing three commands to run.
        "run-commands" => include_bytes!("../fixtures/run-threads.json"),
        "needs-long" | "needs-quiz" | "needs-quiz-and-takes" | "score-takes" => include_bytes!("../fixtures/job-threads.json"),
        // The same threads, and Quiet the write-clash notices holding the page it asks him to read.
        "job-tabs" | "job-web-walk" | "page-actions" | "page-scripts" => include_bytes!("../fixtures/tabs-threads.json"),
        // The panes' threads, with two walks ended, two commits and Fleet's acts on the first.
        "job-done" => include_bytes!("../fixtures/done-threads.json"),
        // The same threads, with the first Job's sketch asking again and its readings standing at the end (`judged_cards`).
        "judge-cards" | "judge-types" | "jobs-two-judges" | "plan-two-judges" => include_bytes!("../fixtures/job-threads.json"),
        // The same threads, and the mod Job's two Checks, the newest running.
        "job-made" => include_bytes!("../fixtures/made-threads.json"),
        "job-now" => include_bytes!("../fixtures/now-threads.json"),
        // The same, with Fleet's two acts to come on the first and the drafted plan's sketch.
        "job-open" | "job-watching" | "job-spine" | "job-workflow" | "job-lanes" | "job-lanes-marks" => include_bytes!("../fixtures/open-threads.json"),
        // The same threads, and the earlier Job's, ended where it handed on.
        "jobs-handoff" => include_bytes!("../fixtures/jobs-handoff-threads.json"),
        // The same threads, with the Job that took the router upgrade on and the forked one.
        "history" => include_bytes!("../fixtures/history-threads.json"),
        "thread-moved" => include_bytes!("../fixtures/moved-threads.json"),
        // The thread the box was walked against: no question or plan waiting, so the quick bar draws.
        "job-view-composer" | "owner-fixes" | "job-panes" | "job-waits" | "job-pulls" | "job-issues" | "side-lists" | "job-system" | "claim-waits" | "slot-wait" | "side-chat" | "send-now" => include_bytes!("../fixtures/composer-threads.json"),
        // The first Job's thread with a run of Bash calls, two of them commits, and the Audit Job's quiet one.
        "job-panes-more" => include_bytes!("../fixtures/panes-more-threads.json"),
        // The box's threads, with Audit the docs index ending on a message that names a Job, holds a block and an address.
        "thread-presses" => include_bytes!("../fixtures/thread-presses-threads.json"),
        // The box's threads, with Audit the docs index ending on his message that tags a Job in its words and a pull request beside them.
        "sent-messages" => include_bytes!("../fixtures/sent-messages-threads.json"),
        "job-bands" => include_bytes!("../fixtures/bands-threads.json"),
        "done-card" | "retro-worked-empty" => include_bytes!("../fixtures/done-card-threads.json"),
        "needs-plan" => include_bytes!("../fixtures/needs-plan-threads.json"),
        "plan-sketches" => include_bytes!("../fixtures/plan-sketches-threads.json"),
        "plan-track" | "plan-small" => include_bytes!("../fixtures/plan-track-threads.json"),
        "plan-tab" => include_bytes!("../fixtures/plan-tab-threads.json"),
        "ways-buttons" => include_bytes!("../fixtures/ways-buttons-threads.json"),
        "ways-look" => include_bytes!("../fixtures/ways-look-threads.json"),
        "ways-listen" => include_bytes!("../fixtures/listen-threads.json"),
        "tool-rows" | "artifact-parts" | "artifact-parts-answered" | "artifact-asides" | "artifact-folds" | "prototype" | "prototype-trouble" | "ready-to-try-work-repo" | "train-car-card" => include_bytes!("../fixtures/tools-threads.json"),
        // The tool-rows threads, with the finished Job's retro being written and Search for the queue asking with previews.
        "call-rows" => include_bytes!("../fixtures/call-rows-threads.json"),
        "live-graphs" => include_bytes!("../fixtures/live-graphs-threads.json"),
        // The tool-rows threads, with Edit the merge line putting a sketch to him: every kind of node, arrows with words, his ink and steps.
        // Edit the merge line putting two sketches to him: Freshness chip pinned, Merge line flow with its card in the thread.
        "sketch-card" | "sketch-approve" | "sketches-several" | "sketch-band" | "thread-jump" | "ready-to-try" | "ready-second" | "walk-builds" => include_bytes!("../fixtures/sketch-card-threads.json"),
        // The same two sketches, Freshness chip's mock drawn as a small form: a note may name the box, or an element inside the mock.
        "sketch-reader" => include_bytes!("../fixtures/sketch-reader-threads.json"),
        "sketch-share" => include_bytes!("../fixtures/sketch-share-threads.json"),
        // Edit the merge line putting two sketches to him: Crossing arrows, whose arrows cross, and Arrow kinds, pinned, with every line, head and path.
        "sketch-lines" => include_bytes!("../fixtures/sketch-lines-threads.json"),
        // Edit the merge line putting one sketch to him: Version checks, a start over a row of three over a row of two, with arrows fanning between the rows.
        "sketch-shapes" => include_bytes!("../fixtures/sketch-shapes-threads.json"),
        // The same, with Edit the merge line drawing the store clock twice: Pinned clock read against Store clock reads, which has two revisions.
        "sketch-changes" => include_bytes!("../fixtures/sketch-changes-threads.json"),
        // The tool-rows threads, with Brief a reviewer handing work to a reviewer that finished and an explorer still running.
        "subagent" => include_bytes!("../fixtures/subagent-threads.json"),
        // Its thread as Fleet folds it once the message ran the subagent again: its first Agent row running, far above a long run of calls.
        "thread-subagents" => include_bytes!("../fixtures/thread-subagents-threads.json"),
        // Finished calls, with a dispute that started a review job, and Ask for a review, with one that started none and one Fleet read.
        "disputed-row" => include_bytes!("../fixtures/disputed-row-threads.json"),
        "drafts" => include_bytes!("../fixtures/drafts-threads.json"),
        "blocks-draft" => include_bytes!("../fixtures/blocks-draft-threads.json"),
        // One Job holding a long draft that replaced an earlier one, and a page, both put to him: what the reader reads.
        "reader" => include_bytes!("../fixtures/reader-threads.json"),
        // The findings Job's thread: the document it wrote as blocks, at its fourth revision.
        "blocks-document" => include_bytes!("../fixtures/blocks-threads.json"),
        // The quiz Job's thread: its page after two rounds, the second open.
        "quiz-blocks" => include_bytes!("../fixtures/quiz-blocks-threads.json"),
        "planning-margin" => include_bytes!("../fixtures/planning-margin-threads.json"),
        "planning-today" => include_bytes!("../fixtures/planning-today-threads.json"),
        // One Job holding a page whose own drawing and whose vote's takes each hold a sketch.
        "reader-sketches" => include_bytes!("../fixtures/reader-sketches-threads.json"),
        // One Job holding a page of ticks: a table of stores, Redis kept and Memcached not.
        "page-ticks" => include_bytes!("../fixtures/page-ticks-threads.json"),
        "handoff-card" => include_bytes!("../fixtures/handoff-card-threads.json"),
        "job-reasoning" => include_bytes!("../fixtures/reasoning-threads.json"),
        // Native Bridge foundation's thread, long, with one word in his message, a folded tool run, an agent message, folded reasoning and the last message.
        "thread-find" => include_bytes!("../fixtures/find-threads.json"),
        "delivery-line" => include_bytes!("../fixtures/delivery-line-threads.json"),
        "pr-checks" | "check-leftovers" | "check-ask" => include_bytes!("../fixtures/pr-checks-threads.json"),
        "jobs-switching" => return switching_threads(),
        // The Audit Job's thread ending on a proposed workflow's draft.
        "workflow-card" => include_bytes!("../fixtures/workflow-card-threads.json"),
        _ => return Ok(HashMap::new()),
    };
    let read = ipc::decode::<Threads>("job threads", bytes).map_err(|why| why.to_string())?;
    let mut all: HashMap<String, JobThread> = read.threads.into_iter().map(|thread| (thread.session_id.as_str().to_string(), thread)).collect();
    // Risks is blocking on the rule, and the Job disputes its finding, as the leftovers card says.
    if scenario == "check-leftovers" {
        for item in all.get_mut("mock-02").map(|thread| thread.items.iter_mut()).into_iter().flatten() {
            if let ipc::ThreadItem::Row { row: ipc::SessionRow::PrChecks { tools, .. } } = item {
                for tool in tools.iter_mut().filter(|tool| tool.id == "risks") {
                    tool.blocking = true;
                    for finding in &mut tool.findings {
                        finding.blocking = true;
                        finding.mark = ipc::FindingMark::Disputed;
                        finding.why = Some("sync_orders stops after five tries, in the caller.".into());
                    }
                }
            }
        }
    }
    if scenario == "artifact-folds" {
        if let Some(thread) = all.get_mut(crate::mock_parts::JOB) {
            crate::mock_parts::extend_thread(thread);
        }
    }
    if matches!(scenario, "job-now" | "job-open" | "job-watching" | "job-spine" | "job-workflow" | "job-lanes" | "job-lanes-marks") {
        for thread in all.values_mut() {
            if let Some(call) = thread.head.open_call.as_mut() {
                call.since = shifted(NOW_ANCHOR, &call.since);
            }
            for act in &mut thread.head.fleet_acts {
                act.at = shifted(NOW_ANCHOR, &act.at);
            }
        }
    }
    // The walk the gated plan's live stretch is held on, as the Audit Job showed it.
    if scenario == "job-workflow" {
        if let Some(thread) = all.get_mut("mock-04") {
            let row = ipc::decode::<ipc::ThreadItem>("walk row", br#"{"kind":"row","row":{"kind":"window","id":"win-wf-1","at":"2026-11-09T14:20:00Z","title":"The new docs index","url":"armada://walk/docsIndex"}}"#).map_err(|why| why.to_string())?;
            thread.items.push(row);
        }
        // The Job on the Walk step: one walk he approved at 10:42 and one that waits on him, as the right column's Walks tab lists them.
        if let Some(mut thread) = all.get("mock-04").cloned() {
            thread.session_id = ipc::SessionId::carried("mock-16");
            thread.head.open_call = None;
            thread.head.fleet_acts.clear();
            thread.items = [
                br#"{"kind":"row","row":{"kind":"window","id":"win-wk-1","at":"2026-11-09T10:20:00Z","title":"Keys for each pane","url":"armada://walk/keysForEachPane","ended_at":"2026-11-09T10:42:00Z"}}"#.as_slice(),
                br#"{"kind":"row","row":{"kind":"message","id":"msg-wk-1","at":"2026-11-09T10:42:00Z","from":{"kind":"you"},"text":"Approved: armada://walk/keysForEachPane"}}"#.as_slice(),
                br#"{"kind":"row","row":{"kind":"window","id":"win-wk-2","at":"2026-11-09T10:50:00Z","title":"Settings overlay","url":"armada://walk/settingsOverlay"}}"#.as_slice(),
            ]
            .into_iter()
            .map(|json| ipc::decode::<ipc::ThreadItem>("walk row", json).map_err(|why| why.to_string()))
            .collect::<Result<_, _>>()?;
            all.insert("mock-16".to_string(), thread);
        }
    }
    // His message waits behind the turn Audit the docs index is running: Fleet marks it queued until the agent reads it.
    if scenario == "send-now" {
        if let Some(thread) = all.get_mut("mock-04") {
            let row = ipc::decode::<ipc::ThreadItem>("queued row", br#"{"kind":"row","row":{"kind":"message","id":"m-344","at":"2026-11-09T18:57:00Z","from":{"kind":"you"},"text":"Check the sidebar links too.","queued":true}}"#).map_err(|why| why.to_string())?;
            thread.items.push(row);
        }
    }
    // Audit the docs index, in auto, asks to write past its slots, and the card offers Trust this job beside Reject once.
    if scenario == "trust-this-job" {
        if let Some(thread) = all.get_mut("mock-04") {
            let asked = br#"{"command":"cp docs/INDEX.md ~/Desktop/index-audit.md","call":{"call":"call-2","manifest_id":"armada","asked_at":"2026-12-10T14:03:00Z","tool":"Bash","detail":"cp docs/INDEX.md ~/Desktop/index-audit.md","truncated":false,"rule":"ask","offers":["allow_once","refuse","trust_session","always_allow","allow_for_session","allow_like_this_for_session","always_block"],"holding_for_seconds":30,"reaches":"/Users/user/Desktop/index-audit.md","reaches_to":"write","kind":{"program":"cp"}}}"#;
            thread.head.asked = Some(ipc::decode::<ipc::ThreadAsk>("trust ask", asked).map_err(|why| why.to_string())?);
        }
    }
    // Audit the docs index's process ended in a turn four times inside five minutes: three restarts, then Fleet stopped.
    if scenario == "quiet-restart" {
        if let Some(thread) = all.get_mut("mock-04") {
            for json in [
                br#"{"kind":"row","row":{"kind":"restart","id":"restart-1","at":"2026-11-09T18:57:00Z"}}"#.as_slice(),
                br#"{"kind":"row","row":{"kind":"restart","id":"restart-2","at":"2026-11-09T18:58:00Z"}}"#.as_slice(),
                br#"{"kind":"row","row":{"kind":"restart","id":"restart-3","at":"2026-11-09T18:59:00Z"}}"#.as_slice(),
                br#"{"kind":"row","row":{"kind":"restart","id":"restart-4","at":"2026-11-09T19:00:00Z","stopped_after":3}}"#.as_slice(),
            ] {
                thread.items.push(ipc::decode::<ipc::ThreadItem>("restart row", json).map_err(|why| why.to_string())?);
            }
        }
    }
    // As Fleet folds two open sketches: the newest is the head's pin and its card no item, the other keeps its card asked.
    if scenario == "sketches-several" {
        if let Some(thread) = all.get_mut("tool-edit") {
            thread.items.retain(|item| !matches!(item, ipc::ThreadItem::Sketch(card) if card.sketch == "sketch:Freshness chip"));
            for item in &mut thread.items {
                if let ipc::ThreadItem::Sketch(card) = item {
                    card.asked = true;
                }
            }
        }
    }
    // One card of each state, in the thread and none pinned: asking with a For line, approved, sent back with its words, only read, withdrawn.
    if scenario == "sketch-band" {
        if let Some(thread) = all.get_mut("tool-edit") {
            band_sketches(thread);
        }
    }
    // One Job holding four builds to try, one answered and three open: with what he approved beside what was built, with the shot
    // alone and with no picture. Another holds the ones settled, one line each, beside one put off.
    if matches!(scenario, "ready-to-try" | "ready-second" | "walk-builds") {
        ready_cards(&mut all)?;
    }
    // The same Job, with a question it put to him before it asked him to try its builds, and the newest of them outside the running
    // preview: the question is its first card, so the thread draws nothing for the builds and Needs you holds them.
    if scenario == "ready-second" {
        if let Some(thread) = all.get_mut("tool-edit") {
            for item in &mut thread.items {
                if let ipc::ThreadItem::ReadyToTry(card) = item {
                    card.in_build &= card.branch != "native/reviewer-brief";
                }
            }
        }
    }
    if scenario == "ready-to-try-work-repo" {
        work_repo_cards(&mut all)?;
    }
    if scenario == "train-car-card" {
        train_cards(&mut all)?;
    }
    // The Job that showed three native walks built from its branch: one Fleet is still building, one built and waiting on him,
    // and one whose build failed, so the Job was told and he was not. Three more hold a walk he sent notes on: one the Job is
    // still changing, one built again with his changes, one being built again.
    if scenario == "walk-builds" {
        let shots = walk_shots();
        let noted = |on: &str, changing: bool| {
            let at = (chrono::Local::now().date_naive().and_hms_opt(14, 2, 0).and_then(|at| at.and_local_timezone(chrono::Local).single())).map_or_else(|| "2026-11-15T14:02:00Z".to_string(), |at| at.with_timezone(&chrono::Utc).to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
            format!(r#","noted":{{"at":"{at}","on":"{on}","changing":{changing}}}"#)
        };
        let walks: [(&str, &str, &str, &str, &str, String, &str); 6] = [
            ("tool-edit", "win-wb-1", "Walk bar buttons", "walkBarButtons", "building", String::new(), ""),
            ("tool-edit", "win-wb-2", "Strip marks", "stripMarks", "ready", String::new(), shots.as_str()),
            ("tool-edit", "win-wb-3", "Toast pile", "toastPile", "failed", String::new(), ""),
            ("tool-search", "win-wq-1", "Queue search", "queueSearch", "ready", noted("3f9c2ab", true), shots.as_str()),
            ("tool-run", "win-dc-1", "Docs check", "docsCheck", "ready", noted("1a2b3c4", false), shots.as_str()),
            ("tool-read", "win-rm-1", "Router map", "routerMap", "building", noted("1a2b3c4", false), ""),
        ];
        for (job, id, title, name, state, noted, shots) in walks {
            let Some(thread) = all.get_mut(job) else { continue };
            let shots = if shots.is_empty() { String::new() } else { format!(r#","shots":{shots}"#) };
            let wire = format!(
                r#"{{"kind":"row","row":{{"kind":"window","id":"{id}","at":"2026-11-15T14:25:00Z","title":"{title}","url":"armada://walk/{name}","brief":"{WALK_BRIEF}","build":{{"state":"{state}","commit":"3f9c2ab","at":"2026-11-15T14:26:00Z"{noted}{shots}}}}}}}"#
            );
            thread.items.push(ipc::decode::<ipc::ThreadItem>("walk row", wire.as_bytes()).map_err(|why| why.to_string())?);
        }
    }
    // The build to try was offered as long ago as its ask has waited.
    if scenario == "review-asks" {
        if let Some(thread) = all.get_mut("mock-01") {
            for item in &mut thread.items {
                if let ipc::ThreadItem::ReadyToTry(card) = item {
                    card.offered_at = crate::snooze::instant_of(chrono::Utc::now() - chrono::Duration::minutes(60));
                }
            }
        }
    }
    if scenario == "thread-jump" {
        if let Some(thread) = all.get_mut("tool-edit") {
            thread_jump(thread)?;
        }
    }
    // The Job whose system Fleet cannot read has a thread with nothing in it yet, as Fleet answers for one.
    if scenario == "job-system" {
        let empty = ipc::decode::<JobThread>("empty thread", br#"{"session_id":"mock-03","head":{"trail":{"started":"2026-11-11T11:40:00Z"}},"items":[]}"#).map_err(|why| why.to_string())?;
        all.insert("mock-03".to_string(), empty);
    }
    Ok(all)
}

/// The `ready-to-try-work-repo` scenario's Jobs: two of one work repository, the second held by Work Mac, and one of Armada.
fn work_repo_jobs(sessions: &mut [SessionRecord]) -> Result<(), String> {
    for (id, title, repo, mac) in [
        ("tool-edit", "Retry declined cards at checkout", "shop-web", None),
        ("tool-search", "Show why a card was declined", "shop-web", Some("work-mac")),
        ("tool-agent", "Brief a reviewer", "armada", None),
    ] {
        let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == id) else { continue };
        one.title = Some(title.to_string());
        one.manifest_id = Some(ipc::ManifestId::carried(repo.to_string()));
        one.cwd = format!("/repos/{repo}");
        one.mac = mac.map(str::to_string);
        let card = format!("try:{id}");
        let item = format!(r#"{{"id":"{card}","text":"Ready to try","since":"2026-11-30T14:02:00Z","source":"ready_to_try","artifact":"{card}","act":{{"kind":"message","target":"{id}"}}}}"#);
        one.waiting_for.push(ipc::decode::<ipc::WaitingItem>("ready item", item.as_bytes()).map_err(|why| why.to_string())?);
        one.mark = Some(ipc::JobMark { state: ipc::JobState::Working, lamp: ipc::JobLamp::Needs, group: ipc::JobGroup::Needs });
    }
    Ok(())
}

/// The builds to try of the `ready-to-try-work-repo` scenario: a work repository's, which run in the Job's slot with no preview,
/// and one of Armada's, which wait on Refresh preview.
fn work_repo_cards(all: &mut HashMap<String, JobThread>) -> Result<(), String> {
    let card = |id: &str, about: &str, rest: &str| -> Result<ipc::ThreadItem, String> {
        let tip = ready_tip(id);
        let wire = format!(
            r#"{{"kind":"ready_to_try","id":"try:armada/{id}@{tip}","at":"2026-11-30T14:02:00Z","offered_at":"2026-11-30T14:00:00Z","branch":"armada/{id}","tip":"{tip}","about":"{about}","state":"open",{rest}}}"#
        );
        ipc::decode::<ipc::ThreadItem>("ready card", wire.as_bytes()).map_err(|why| why.to_string())
    };
    let steps = r#""steps":[{"say":"Start the web server","server":"web"},{"say":"Seed a declined card","run":"pnpm seed:declined"},{"say":"Open the checkout page","open":"localhost:5173/checkout"},{"say":"Pay with the declined card","request":"Payments / declined"}]"#;
    let mut put = |job: &str, item: ipc::ThreadItem| {
        if let Some(thread) = all.get_mut(job) {
            thread.items.push(item);
        }
    };
    put(
        "tool-edit",
        card("retry-declined", "A declined card retries once before the error shows", &format!(r#""in_build":false,"in_slot":true,"look":"Pay with the declined test card: the page tries again once, then says why it was declined.",{steps}"#))?,
    );
    put(
        "tool-search",
        card(
            "decline-reason",
            "The checkout error names why the bank declined",
            r#""in_build":false,"in_slot":true,"look":"The decline message names the reason the bank gave.","steps":[{"say":"Seed a declined card","run":"pnpm seed:declined"},{"say":"Open the checkout page","open":"localhost:5173/checkout"}]"#,
        )?,
    );
    put("tool-agent", card("reviewer-brief", "The reviewer's brief names its files", r#""in_build":false,"look":"Open a reviewer's brief and read its files.","steps":[{"say":"Open the command palette","act":"command_palette"},{"say":"Look at the brief"}]"#)?);
    Ok(())
}

/// The `train-car-card` scenario's Jobs, each with the title of its build and one build to try waiting on him.
const TRAIN_JOBS: [(&str, &str); 6] = [
    ("tool-edit", "Filter Jobs by repository"),
    ("tool-search", "Match branch names in search"),
    ("tool-run", "Name the stale page in the docs check"),
    ("tool-read", "Draw every route on the router map"),
    ("tool-done", "Name the files on review asks"),
    ("tool-agent", "Brief a reviewer"),
];

/// The `train-car-card` scenario's Jobs: each asks him to try one build.
fn train_jobs(sessions: &mut [SessionRecord]) -> Result<(), String> {
    for (id, title) in TRAIN_JOBS {
        let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == id) else { continue };
        one.title = Some(title.to_string());
        let card = format!("try:{id}");
        let item = format!(r#"{{"id":"{card}","text":"Ready to try","since":"2026-12-04T14:02:00Z","source":"ready_to_try","artifact":"{card}","act":{{"kind":"message","target":"{id}"}}}}"#);
        one.waiting_for.push(ipc::decode::<ipc::WaitingItem>("ready item", item.as_bytes()).map_err(|why| why.to_string())?);
        one.mark = Some(ipc::JobMark { state: ipc::JobState::Working, lamp: ipc::JobLamp::Needs, group: ipc::JobGroup::Needs });
    }
    Ok(())
}

/// The builds of the `train-car-card` scenario: cars whose tests wait, run, passed and failed in the build he runs, one on the
/// train that his build does not hold yet, and one with no lane, as a card reads while the train is off.
fn train_cards(all: &mut HashMap<String, JobThread>) -> Result<(), String> {
    let cards: [(&str, &str, &str, bool, &str); 6] = [
        ("tool-edit", "jobs-by-repo", "The Jobs list filters by repository", true, r#","lane":{"state":"waiting"}"#),
        ("tool-search", "search-branches", "Search matches a branch name as well as a title", true, r#","lane":{"state":"running"}"#),
        ("tool-run", "docs-stale-page", "The docs check names the stale page", true, r#","lane":{"state":"passed"}"#),
        (
            "tool-read",
            "router-every-route",
            "The router map draws every route",
            true,
            r#","lane":{"state":"failed","failed":["router_map::draws_nested_routes","router_map::keeps_route_order","router_map::names_each_handler","router_map::marks_dead_routes","job_view::router_tab_scrolls"]}"#,
        ),
        ("tool-done", "review-ask-files", "Review asks name their files", false, r#","lane":{"state":"waiting"}"#),
        ("tool-agent", "reviewer-brief", "The reviewer's brief names its files", true, ""),
    ];
    for (job, id, about, in_build, lane) in cards {
        let tip = ready_tip(id);
        let wire = format!(
            r#"{{"kind":"ready_to_try","id":"try:armada/{id}@{tip}","at":"2026-12-04T14:02:00Z","offered_at":"2026-12-04T14:00:00Z","branch":"armada/{id}","tip":"{tip}","about":"{about}","state":"open","in_build":{in_build},"look":"Open the Job and look at what changed.","steps":[{{"say":"Open the command palette","act":"command_palette"}}]{lane}}}"#
        );
        let item = ipc::decode::<ipc::ThreadItem>("train card", wire.as_bytes()).map_err(|why| why.to_string())?;
        if let Some(thread) = all.get_mut(job) {
            thread.items.push(item);
        }
    }
    Ok(())
}

/// What the Job says of every walk of the `walk-builds` scenario.
const WALK_BRIEF: &str = "The bar's buttons stand in one row. Look at the spacing between them and at the focus ring.";

/// A picture of each step of a walk, as Fleet's headless play of it leaves them, with the words the walk's bar had: a JSON list,
/// the paths absolute on this Mac. **The pictures are in the app and written out where it runs**: a walk's build outlives the
/// tree it was built in, so a path into the source would be gone by the time he walks it (30 Nov 2026, blank pictures).
fn walk_shots() -> String {
    const PICTURES: [&[u8]; 6] = [
        include_bytes!("../fixtures/walk-shots/step-01.png"),
        include_bytes!("../fixtures/walk-shots/step-02.png"),
        include_bytes!("../fixtures/walk-shots/step-03.png"),
        include_bytes!("../fixtures/walk-shots/step-04.png"),
        include_bytes!("../fixtures/walk-shots/step-05.png"),
        include_bytes!("../fixtures/walk-shots/step-06.png"),
    ];
    let says = ["Open the Jobs list", "Press a Job that is building", "Its walk waits behind the thread", "Open the walk card", "Step through the pictures", "Ship it from the card"];
    let dir = std::env::temp_dir().join("armada-mock-walk-shots");
    let _ = std::fs::create_dir_all(&dir);
    let listed: Vec<String> = says
        .iter()
        .zip(PICTURES)
        .enumerate()
        .map(|(n, (say, bytes))| {
            let path = dir.join(format!("step-{:02}.png", n + 1));
            let _ = std::fs::write(&path, bytes);
            format!(r#"{{"say":"{say}","picture":"{}"}}"#, path.display())
        })
        .collect();
    format!("[{}]", listed.join(","))
}

/// The tip a card of the `ready-to-try` scenario is offered at: forty hexadecimal digits, one per branch.
fn ready_tip(id: &str) -> String {
    format!("{:0<40}", format!("{}c1e9a2", id.len()))
}

/// What the Job said after it offered its builds, so the builds stand far up its thread: the card of them is at its end all the same.
fn after_the_builds() -> Result<Vec<ipc::ThreadItem>, String> {
    let said = [
        "The three builds are offered above. While you look, I am reading the reviewer's brief again.",
        "The brief names its files, but not in the order the reviewer opens them. I will put the files first.",
        "The Jobs list search now matches a branch as well as a title. I checked it against forty branches, and none was missed.",
        "The sketch boxes take their strip from the box's own kind. A box with no kind keeps the plain header.",
        "I will leave the preview as it is and wait for what you find. Nothing else is open on this branch.",
        "One more thing I noticed while reading: the strip says START on a box that has no step number. I left it.",
        "The chip colour you answered earlier is in the preview already, and the rest of the branch builds clean.",
        "If a build needs rework, say what should change in the box on its card and I will pick it up from there.",
        "I am idle until you answer. Needs you lists each build still to try.",
    ];
    said.iter()
        .enumerate()
        .map(|(n, text)| {
            let wire = format!(r#"{{"kind":"row","row":{{"kind":"message","id":"m-after-{n}","at":"2026-11-15T14:{:02}:00Z","from":{{"kind":"agent"}},"text":"{text}"}}}}"#, 30 + n);
            ipc::decode::<ipc::ThreadItem>("after the builds", wire.as_bytes()).map_err(|why| why.to_string())
        })
        .collect()
}

/// The cards of the `ready-to-try` scenario, put at the foot of two Jobs' threads.
fn ready_cards(all: &mut HashMap<String, JobThread>) -> Result<(), String> {
    let card = |id: &str, at: &str, about: &str, rest: &str| -> Result<ipc::ThreadItem, String> {
        let wire = format!(
            r#"{{"kind":"ready_to_try","id":"try:native/{id}@{tip}","at":"{at}","offered_at":"{at}","branch":"native/{id}","tip":"{tip}","about":"{about}","in_build":true,{rest}}}"#,
            tip = ready_tip(id)
        );
        ipc::decode::<ipc::ThreadItem>("ready card", wire.as_bytes()).map_err(|why| why.to_string())
    };
    // A build the running preview does not hold yet.
    let outside = |mut item: ipc::ThreadItem| {
        if let ipc::ThreadItem::ReadyToTry(card) = &mut item {
            card.in_build = false;
        }
        item
    };
    let steps = r#""steps":[{"say":"Open the command palette","act":"command_palette"},{"say":"Open any sketch in a Job"},{"say":"Look at the strip on each box"}]"#;
    // Its sketches are read, so no pin stands under the card at the thread's foot.
    if let Some(thread) = all.get_mut("tool-edit") {
        thread.head.sketch = None;
    }
    let mut put = |job: &str, items: Vec<ipc::ThreadItem>| {
        if let Some(thread) = all.get_mut(job) {
            thread.items.extend(items);
        }
    };
    put(
        "tool-edit",
        vec![
            card("chip-colour", "2026-11-15T09:00:00Z", "Chip takes the stale colour", r#""state":"answered","verdict":"good""#)?,
            card(
            "sketch-cards",
            "2026-11-15T14:02:00Z",
            "Sketch boxes drawn as cards",
            &format!(
                r#""state":"open","approved":{{"artifact":"sketch:Merge line flow","title":"Merge line flow","form":"sketch","revision":1,"approved_at":"2026-11-13T10:00:00Z"}},"pictures":["/work/shots/sketch-cards.png"],"words":"Make the native sketches richer, more hi-fi.","look":"Each box is a raised card with a coloured strip on top that says START, STEP or END.",{steps}"#
            ),
        )?,
            outside(card(
                "queue-search",
                "2026-11-15T14:10:00Z",
                "Search finds a Job by its branch",
                r#""state":"open","pictures":["/work/shots/queue-search.png"],"look":"Type a branch name in the search box of the Jobs list.","steps":[{"say":"Press the search box"}]"#,
            )?),
            card("reviewer-brief", "2026-11-15T14:20:00Z", "The reviewer's brief names its files", r#""state":"open""#)?,
        ]
        .into_iter()
        .chain(after_the_builds()?)
        .collect(),
    );
    put(
        "tool-done",
        vec![
            card("clock-under", "2026-11-15T09:30:00Z", "Clock sits under the chip", r#""state":"answered","verdict":"needs_work""#)?,
            card("old-arrows", "2026-11-15T10:00:00Z", "Arrows with words", r#""state":"withdrawn""#)?,
            card("wide-rail", "2026-11-15T10:30:00Z", "Rail layout for the Jobs list", r#""state":"replaced""#)?,
            card("later-toast", "2026-11-15T11:00:00Z", "Toast pile drawn as a stack", r#""state":"later","later_until":"2026-11-16T09:00:00Z""#)?,
        ],
    );
    Ok(())
}

/// The `sketch-band` thread: the Freshness chip and Merge line flow drawings dealt into five cards, one per state the band words.
fn band_sketches(thread: &mut JobThread) {
    let Some(chip) = thread.head.sketch.take() else { return };
    let flow = thread.items.iter().find_map(|item| match item {
        ipc::ThreadItem::Sketch(card) if card.sketch == "sketch:Merge line flow" => Some(card.clone()),
        _ => None,
    });
    let Some(flow) = flow else { return };
    thread.items.retain(|item| !matches!(item, ipc::ThreadItem::Sketch(_)));
    let card = |from: &ipc::ThreadSketch, id: &str, title: &str, at: &str| {
        let mut card = from.clone();
        card.id = id.to_string();
        card.sketch = format!("sketch:{title}");
        card.title = title.to_string();
        card.at = ipc::Instant::carried(at.to_string());
        card.asked = false;
        card.withdrawn = false;
        card.settled = None;
        card.revisions = Vec::new();
        card.for_line = None;
        card.against = None;
        card.against_drawing = None;
        card
    };
    let mut asking = card(&chip, "sk-band-asking", "Freshness chip", "2026-11-10T22:00:41Z");
    asking.asked = true;
    asking.revisions = vec![flow.drawing.clone(), chip.drawing.clone(), chip.drawing.clone()];
    asking.for_line = Some(ipc::ArtifactFor {
        text: Some("Which colour the chip takes once main is stale".to_string()),
        links: vec![
            ipc::ArtifactLink { kind: ipc::ArtifactLinkKind::PullRequest, label: "#3611".to_string(), target: "#3611".to_string() },
            ipc::ArtifactLink { kind: ipc::ArtifactLinkKind::PlanStep, label: "Plan".to_string(), target: "plan".to_string() },
        ],
    });
    let mut approved = card(&flow, "sk-band-approved", "Merge line flow", "2026-11-10T22:01:10Z");
    approved.asked = true;
    approved.settled = Some(ipc::CardSettled { how: ipc::SketchHow::Approved, at: ipc::Instant::carried("2026-11-10T22:02:00Z".to_string()), words: None });
    let mut sent = card(&flow, "sk-band-sent", "Store clock reads", "2026-11-10T22:01:20Z");
    sent.asked = true;
    sent.settled = Some(ipc::CardSettled {
        how: ipc::SketchHow::SentBack,
        at: ipc::Instant::carried("2026-11-10T22:02:10Z".to_string()),
        words: Some("Show the clock under the chip, not beside it.".to_string()),
    });
    let reading = card(&flow, "sk-band-reading", "Pinned clock", "2026-11-10T22:01:30Z");
    let mut withdrawn = card(&flow, "sk-band-withdrawn", "Crossing arrows", "2026-11-10T22:01:40Z");
    withdrawn.asked = true;
    withdrawn.withdrawn = true;
    for one in [asking, approved, sent, reading, withdrawn] {
        thread.items.push(ipc::ThreadItem::Sketch(one));
    }
}

/// The workflow changes Fleet would list for the scenario last named by [`jobs`], by change id, as
/// `GET /workflows/changes` answers them. Empty for a scenario that proposes no workflow.
pub fn workflow_changes() -> Result<BTreeMap<i64, WorkflowChange>, String> {
    let named = SCENARIO.lock().map(|held| held.clone()).unwrap_or_default();
    let bytes: &[u8] = match named.as_str() {
        "workflow-card" => include_bytes!("../fixtures/workflow-card-changes.json"),
        _ => return Ok(BTreeMap::new()),
    };
    let read = ipc::decode::<WorkflowChanges>("WorkflowChanges", bytes).map_err(|why| why.to_string())?;
    Ok(read.changes.into_iter().map(|change| (change.id, change)).collect())
}

/// The tour's threads, each from the fixture it was walked against: the first Job's question, plan and
/// cards and the long thread of the second from `job-threads`, the Audit Job's quiet thread from
/// `composer-threads` so its quick bar draws, and the held Job's from `screens-threads`.
fn screens_threads() -> Result<HashMap<String, JobThread>, String> {
    #[derive(Deserialize)]
    struct Threads {
        threads: Vec<JobThread>,
    }
    let read = |name: &'static str, bytes: &[u8]| ipc::decode::<Threads>(name, bytes).map(|read| read.threads).map_err(|why| why.to_string());
    let mut all = HashMap::new();
    for (id, thread) in read("job threads", include_bytes!("../fixtures/job-threads.json"))?.into_iter().map(|thread| (thread.session_id.as_str().to_string(), thread)) {
        if id != "mock-04" {
            all.insert(id, thread);
        }
    }
    for thread in read("composer threads", include_bytes!("../fixtures/composer-threads.json"))? {
        if thread.session_id.as_str() == "mock-04" {
            all.insert("mock-04".to_string(), thread);
        }
    }
    for thread in read("screens threads", include_bytes!("../fixtures/screens-threads.json"))? {
        all.insert(thread.session_id.as_str().to_string(), thread);
    }
    Ok(all)
}

/// The tour's threads with the second Job's grown to 600 items, for the walk that times a switch to a long thread.
fn switching_threads() -> Result<HashMap<String, JobThread>, String> {
    #[derive(Deserialize)]
    struct Threads {
        threads: Vec<JobThread>,
    }
    let mut all = screens_threads()?;
    let long = ipc::decode::<Threads>("switching threads", include_bytes!("../fixtures/switching-threads.json")).map_err(|why| why.to_string())?;
    for thread in long.threads {
        all.insert(thread.session_id.as_str().to_string(), thread);
    }
    Ok(all)
}

/// The thread Fleet refuses to read in the scenario last named, with its words: Quiet the write-clash
/// notices in `job-system`, so a walk can show the refusal's toast and the thread drawing nothing.
pub fn thread_refused(id: &str) -> Option<String> {
    let named = SCENARIO.lock().ok()?;
    refused(named.as_str(), id)
}

fn refused(scenario: &str, id: &str) -> Option<String> {
    (scenario == "job-system" && id == "mock-06").then(|| "Fleet could not read this Job's ledger: it ends mid-row at line 2214".to_string())
}

/// What Fleet answers Open on a native walk with, in the scenario last named: Chip colours in
/// `job-tabs` has no build to walk yet, so a walk can show Fleet's words under Open.
pub fn walk_refused(url: &str) -> Option<String> {
    let named = SCENARIO.lock().ok()?;
    (named.as_str() == "job-tabs" && url == "armada://walk/chipColours").then(|| "Build the walk first: cargo build in crates/bridge-native in slot-4".to_string())
}

/// The page the mock Fleet serves sealed, as it serves the native Bridge (`host_kit`): `Stale branch design`, revision 2,
/// sealed by Fleet's own code from `fixtures/page-actions-source.html` (`page_sealed`'s
/// `the_native_mock_page_is_sealed_as_fleet_seals_it` writes it, and the two below).
const SEALED_PAGE: &str = include_str!("../fixtures/page-actions.html");
/// The same page in `page-scripts`: one action, and a script of its own that tries to press it.
const SCRIPTED_PAGE: &str = include_str!("../fixtures/page-scripts.html");
/// The record Fleet sealed it with, which the mock swaps for what was pressed and voted on it.
const SEALED_RECORD: &str = r#"{"artifact":"design","revision":2,"presses":[],"votes":[]}"#;
/// A second page: `Stale marks`, whose own drawing and whose two takes each hold an `<armada-sketch>`, sealed from
/// `fixtures/page-sketches-source.html`.
const SKETCHED_PAGE: &str = include_str!("../fixtures/page-sketches.html");
const SKETCHED_RECORD: &str = r#"{"artifact":"marks","revision":1,"presses":[],"votes":[]}"#;
/// A page of ticks, `Stores to keep`, sealed from `fixtures/page-ticks-source.html`: Redis ticked and Memcached not.
const TICKS_PAGE: &str = include_str!("../fixtures/page-ticks.html");
/// When the mock Fleet says a press or a vote was kept.
const PAGE_AT: &str = "2026-11-14T09:00:00Z";

/// `get_artifact_page` on the mock: the design page as Fleet serves it, its record holding the presses and the newest cast
/// of each vote made on it, or Fleet's refusal of a revision it never kept.
pub fn sealed_page(page: &str, revision: u32, presses: &[ipc::PagePress], votes: &[ipc::VoteCast]) -> Result<String, String> {
    // The quiet hours page a planning Job talks over with him in its margin.
    if page == "quiet" && revision == 2 {
        return Ok(include_str!("../fixtures/planning-quiet.html").to_string());
    }
    if page == "marks" && revision == 1 {
        let list = |value: Result<String, ipc::Unencodable>| value.unwrap_or_else(|_| "[]".into());
        let record = format!(r#"{{"artifact":"marks","revision":1,"presses":{},"votes":{}}}"#, list(ipc::encode(&presses)), list(ipc::encode(&votes))).replace('<', "\\u003c");
        return Ok(SKETCHED_PAGE.replacen(SKETCHED_RECORD, &record, 1));
    }
    if page == "keep" && revision == 1 {
        return Ok(TICKS_PAGE.to_string());
    }
    // The review-asks walk's long page: a guide with a table of decisions and a drawing.
    if page == "feature-guide" && revision == 1 {
        return Ok(include_str!("../fixtures/feature-guide.html").to_string());
    }
    // The live-graphs walk's page: a live graph of the Job's, one with its rows inline, and one that does not read.
    if page == "checkout-graphs" && revision == 1 {
        return Ok(include_str!("../fixtures/live-graphs-page.html").to_string());
    }
    if page != "design" || !(1..=2).contains(&revision) {
        return Err(format!("revision {revision} of `{page}` is not kept"));
    }
    let list = |value: Result<String, ipc::Unencodable>| value.unwrap_or_else(|_| "[]".into());
    let record = format!(r#"{{"artifact":"design","revision":{revision},"presses":{},"votes":{}}}"#, list(ipc::encode(&presses)), list(ipc::encode(&votes))).replace('<', "\\u003c");
    let sealed = if scenario_is("page-scripts") { SCRIPTED_PAGE } else { SEALED_PAGE }.replacen(SEALED_RECORD, &record, 1);
    // The first revision counted three branches where the second counts four.
    Ok(if revision == 1 { sealed.replacen("Four branches are stale now.", "Three branches are stale now.", 1) } else { sealed })
}

/// The newest revision the Job wrote of a page the mock serves.
fn page_newest(page: &str) -> u32 {
    if page == "design" || page == "quiet" {
        2
    } else {
        1
    }
}

/// `get_artifact_page_source` on the mock: a revision as the Job wrote it, before Fleet sealed it, or one he wrote with Edit
/// (`his`, his revisions after the Job's newest, in order).
pub fn page_source(page: &str, revision: u32, his: &[String]) -> Result<String, String> {
    if let Some(his) = revision.checked_sub(page_newest(page) + 1).and_then(|at| his.get(at as usize)) {
        return Ok(his.clone());
    }
    match (page, revision) {
        ("design", 1) => Ok(include_str!("../fixtures/page-actions-source.html").replacen("Four branches are stale now.", "Three branches are stale now.", 1)),
        ("design", 2) => Ok(include_str!("../fixtures/page-actions-source.html").to_string()),
        ("marks", 1) => Ok(include_str!("../fixtures/page-sketches-source.html").to_string()),
        ("keep", 1) => Ok(include_str!("../fixtures/page-ticks-source.html").to_string()),
        // The findings written as blocks: every revision the mock keeps reads as the fourth.
        ("check-bay.json", 1..=4) => Ok(include_str!("../fixtures/blocks-check-bay.json").to_string()),
        // A quiz's page Fleet wrote as blocks: every revision the mock keeps reads as the third, its second round open.
        ("quiz-first-mate.json", 1..=3) => Ok(include_str!("../fixtures/blocks-quiz-first-mate.json").to_string()),
        // The design page written as blocks.
        ("better-way-of-working.json", 1..=20) => Ok(include_str!("../fixtures/blocks-better-way-of-working.json").to_string()),
        // A block document only to read, named by its absolute path as Fleet names one.
        (crate::mock_parts::PAGE_ALONE, 1) => Ok(include_str!("../fixtures/blocks-block-documents.json").to_string()),
        _ => Err(format!("revision {revision} of `{page}` is not kept")),
    }
}

/// The source a tick is saved on, on the mock: the page of ticks as the Job wrote it, or as his last save left it.
pub fn tick_source(page: &str, his: &[String]) -> Result<String, String> {
    match his.last() {
        Some(last) => Ok(last.clone()),
        None => page_source(page, page_newest(page), &[]),
    }
}

/// `get_artifact_page` on the mock, a revision he wrote with Edit included: the Job's newest sealed, with his words and his
/// ticks in it. A page of ticks stands at one revision on the Job's card, which never moves on the mock, so a read of it is his
/// last save.
pub fn sealed_revision(page: &str, revision: u32, his: &[String], presses: &[ipc::PagePress], votes: &[ipc::VoteCast]) -> Result<String, String> {
    let newest = page_newest(page);
    let revision = if page == "keep" && revision >= newest { newest + his.len() as u32 } else { revision };
    let Some(his) = revision.checked_sub(newest + 1).and_then(|at| his.get(at as usize)) else { return sealed_page(page, revision, presses, votes) };
    let sealed = sealed_page(page, newest, presses, votes)?.replacen(&format!("\"revision\":{newest}"), &format!("\"revision\":{revision}"), 1);
    let texts = crate::web::editing::Texts { was: crate::web::editing::words_of(&sealed), now: crate::web::editing::words_of(his) };
    let mut sealed = crate::web::editing::spliced(&sealed, &texts)?;
    for (tick, checked) in crate::web::editing::ticks_of(his) {
        sealed = crate::web::editing::ticked(&sealed, &tick, checked)?;
    }
    Ok(sealed)
}

/// `get_session_mcp` on the mock: every Job's process has Notion connected, Confluence turned off, and Fleet's own door,
/// so Share offers Export to Notion and nothing for the others.
pub fn session_mcp() -> ipc::SessionMcp {
    let server = |name: &str, state: ipc::McpServerState, tools: u32| ipc::SessionMcpServer { name: name.into(), state, error: None, scope: Some("user".into()), tools };
    ipc::SessionMcp {
        servers: vec![
            server("armada-fleet", ipc::McpServerState::Connected, 64),
            server("notion", ipc::McpServerState::Connected, 14),
            server("confluence", ipc::McpServerState::Off, 0),
        ],
    }
}

/// The mock Fleet's answer to a press or a vote on the design page, as `press_page_action` and `cast_page_vote` answer:
/// Discuss is sent, Rebase it starts Retry webhooks on a 503, Keep it answers its ask, and Drop it is refused, its ask
/// no longer open. Its votes are kept as cast.
pub fn page_answer(posted: &ipc::PageToHost) -> Result<Vec<u8>, (String, Option<String>)> {
    let refused = |code: &str, why: String| Err((why, Some(code.to_string())));
    match posted {
        ipc::PageToHost::Press { revision, action, .. } => {
            let (item, act, did) = match action.as_str() {
                "discuss-dark-mode" => ("web/dark-mode", "message", r#"{"kind":"sent"}"#.to_string()),
                "rebase-rate-limits" => ("api/rate-limits", "start", r#"{"kind":"started","job":"mock-12"}"#.to_string()),
                "keep-docs-index" => ("docs/index", "answer", r#"{"kind":"answered","item":"ask-docs-index"}"#.to_string()),
                "drop-checkout" => return refused("fleet.page_ask_not_open", "the Job no longer waits on `ask-checkout`".into()),
                other => {
                    let holds = "discuss-dark-mode, rebase-rate-limits, keep-docs-index, drop-checkout";
                    return refused("fleet.page_action_unknown", format!("revision {revision} of `Stale branch design` holds no action `{other}`. Actions it holds: {holds}"));
                }
            };
            Ok(format!(r#"{{"revision":{revision},"action":"{action}","item":"{item}","act":"{act}","at":"{PAGE_AT}","did":{did}}}"#).into_bytes())
        }
        // A tick is saved as his Edit, which the Job view makes (`page_ticks.rs`), so the mock answers it nothing.
        ipc::PageToHost::Tick { tick, .. } => refused("fleet.page_tick_unanswered", format!("`{tick}` is saved as an Edit of the page, not answered as a press")),
        ipc::PageToHost::Vote { revision, vote, result, .. } => {
            let form = match vote.as_str() {
                "mark" => ipc::VoteForm::Pick,
                "row-parts" => ipc::VoteForm::Score,
                other => return refused("fleet.page_vote_unknown", format!("revision {revision} of `Stale branch design` holds no vote `{other}`. Votes it holds: mark, row-parts")),
            };
            if result.form() != form {
                return refused("fleet.page_vote_form", format!("vote `{vote}` is a {}, and this result is a {}", form.word(), result.form().word()));
            }
            let cast = ipc::VoteCast { revision: *revision, vote: vote.clone(), form, result: result.clone(), at: ipc::Instant::carried(PAGE_AT) };
            ipc::encode(&cast).map(String::into_bytes).map_err(|why| (format!("{why:?}"), None))
        }
    }
}

/// Whether a Job's thread is read again for a moment when it comes on screen, as Fleet's read takes
/// time: in `thread-moved`, so a walk can show the row that says new messages are loading.
pub fn reads_slowly() -> bool {
    SCENARIO.lock().is_ok_and(|named| named.as_str() == "thread-moved")
}

/// Fleet's refusal of an act on this route, in the scenario last named: `sketch-approve` refuses a
/// sketch's answer as Fleet does a drawing read before it was drawn again.
pub fn act_refused(route: &str) -> Option<String> {
    let named = SCENARIO.lock().ok()?;
    (named.as_str() == "sketch-approve" && route == "/sessions/sketch/answer")
        .then(|| "the sketch `Freshness chip` is not the drawing that was read: the job has drawn it again since".into())
}

/// The sketch Fleet refuses an approval of in `review-grouped`: drawn again since he read it.
pub const REVIEW_REDRAWN: (&str, &str) = ("mock-04", "sketch:Docs index layout");

/// What `answer_items` and `dismiss_items` answer on mock data: every item settles, but in `review-grouped` the
/// Docs index sketch's approval is refused as Fleet refuses a drawing read before it was drawn again.
pub fn items_settled(route: &str, body: &str) -> Result<ipc::ItemsSettled, String> {
    let asked: Vec<(ipc::SessionId, String, bool)> = match route {
        "/sessions/items/answer" => ipc::decode::<ipc::AnswerItems>("AnswerItems", body.as_bytes())
            .map_err(|why| why.to_string())?
            .items
            .into_iter()
            .map(|one| (one.session_id, one.item, one.how == ipc::ItemHow::Approve))
            .collect(),
        "/sessions/items/dismiss" => {
            ipc::decode::<ipc::DismissItems>("DismissItems", body.as_bytes()).map_err(|why| why.to_string())?.items.into_iter().map(|one| (one.session_id, one.item, false)).collect()
        }
        other => return Err(format!("{other} is not an items route")),
    };
    let grouped = scenario_is("review-grouped");
    let outcomes = asked
        .into_iter()
        .map(|(session_id, item, approves)| {
            let outcome = if grouped && approves && (session_id.as_str(), item.as_str()) == REVIEW_REDRAWN {
                ipc::ItemSettled::Refused {
                    code: "fleet.sketch_redrawn".into(),
                    message: "the sketch `Docs index layout` is not the drawing that was read: the job has drawn it again since".into(),
                }
            } else {
                ipc::ItemSettled::Settled
            };
            ipc::ItemOutcome { session_id, item, outcome }
        })
        .collect();
    Ok(ipc::ItemsSettled { outcomes })
}

/// What `GET /sessions/lead_picture` answers for a Job in the scenario last named: the last thing the Job showed before
/// `all_done`. `ways-look` serves its ended Job's sketch and `done-card` a file; every other Job and scenario answers as
/// Fleet does for a Job that showed none, which is a 404 and reads as nothing.
pub fn lead_picture(job: &str) -> Option<Vec<u8>> {
    let named = SCENARIO.lock().ok()?;
    match (named.as_str(), job) {
        ("ways-look", "mock-02") => Some(br#"{"kind":"sketch","title":"Docs index flow"}"#.to_vec()),
        ("done-card" | "retro-worked-empty", "mock-41" | "mock-42") => Some(br#"{"kind":"image","path":"/files/ways-look-stacked.png"}"#.to_vec()),
        _ => None,
    }
}

/// The Job an item's Resolve alone starts in `done-card`.
pub const LESSON_JOB: &str = "mock-44";

/// The one Job the retro's Start one Job starts in `done-card`.
pub const LESSONS_JOB: &str = "mock-45";

/// What the retro's File for cleanup puts each ticked item in, in `done-card`: the walk's last item is added to an
/// open issue that says it already, and every other is filed as a new one.
pub fn lessons_filed(ids: &[String]) -> Vec<ipc::LessonFiled> {
    let landed = |id: &String, issue: String, how| ipc::LessonFiled { lesson_id: id.clone(), how, issue: Some(issue), why: None };
    ids.iter()
        .enumerate()
        .map(|(at, id)| match id.as_str() {
            "mock-42:1:6" => landed(id, "armada-c7q2".into(), ipc::FiledHow::Added),
            _ => landed(id, format!("armada-x1k{}", at + 3), ipc::FiledHow::Filed),
        })
        .collect()
}

/// How long the mock's cleanup queue takes over each item, as `bd` takes seconds.
pub const FILING_EACH: std::time::Duration = std::time::Duration::from_millis(2000);

/// What `GET /sessions/{id}/retro` answers in the scenario last named: the written one of `done-card`.
pub fn retro(job: &str) -> Option<Vec<u8>> {
    let named = SCENARIO.lock().ok()?;
    (matches!(named.as_str(), "done-card" | "retro-worked-empty") && job == "mock-42").then(|| include_bytes!("../fixtures/done-card-retro.json").to_vec())
}

/// The bytes of a still the scenarios' questions carry, by the address their options name.
pub fn still(image: &str) -> Option<&'static [u8]> {
    // The address Fleet gives a shown file carries its path percent-encoded, so the name is found inside it.
    [
        ("ways-look-stacked.png", &include_bytes!("../fixtures/ways-look-stacked.png")[..]),
        ("ways-look-sidebar.png", &include_bytes!("../fixtures/ways-look-sidebar.png")[..]),
        ("ways-look-split.png", &include_bytes!("../fixtures/ways-look-split.png")[..]),
    ]
    .into_iter()
    .find(|(name, _)| image.contains(name))
    .map(|(_, bytes)| bytes)
}

/// What `done-card`'s written retro says its Job worked with, and in `retro-worked-empty` the same Job having touched
/// nothing catalogued. The fixture reads as `ipc::WorkedWith`, the shape Fleet serves at
/// `/sessions/{id}/retro/worked_with`.
pub fn worked_with(job: &str) -> Option<Vec<u8>> {
    let named = SCENARIO.lock().ok()?;
    match (named.as_str(), job) {
        ("done-card", "mock-42") => Some(include_bytes!("../fixtures/retro-worked-with.json").to_vec()),
        ("retro-worked-empty", "mock-42") => Some(br#"{"entries":[]}"#.to_vec()),
        _ => None,
    }
}

/// How many sends the scenario last named refuses before it takes them: one in `sent-messages`, so a
/// walk can show a message Fleet did not take and its Retry.
pub fn refusals() -> usize {
    SCENARIO.lock().map_or(0, |named| usize::from(named.as_str() == "sent-messages"))
}

/// A subagent's thread as `GET /sessions/subagent` would answer it, in the scenario last named.
pub fn subagent<T: serde::de::DeserializeOwned>(job: &str, id: &str) -> Option<T> {
    #[derive(Deserialize)]
    struct One<T> {
        session_id: String,
        subagent_id: String,
        read: T,
    }
    #[derive(Deserialize)]
    struct Reads<T> {
        subagents: Vec<One<T>>,
    }
    let named = SCENARIO.lock().ok()?.clone();
    let bytes: &[u8] = match named.as_str() {
        "subagent" => include_bytes!("../fixtures/subagent-reads.json"),
        "job-now" => include_bytes!("../fixtures/now-subagent-reads.json"),
        "job-panes-more" => include_bytes!("../fixtures/panes-more-subagents.json"),
        _ => return None,
    };
    let reads = ipc::decode::<Reads<T>>("subagent reads", bytes).unwrap_or_else(|why| panic!("the subagent reads fixture does not decode: {why}"));
    reads.subagents.into_iter().find(|one| one.session_id == job && one.subagent_id == id).map(|one| one.read)
}

/// The call-rows walk opens a call's file and its Check run from the panes' fixtures.
fn call_rows_named() -> bool {
    SCENARIO.lock().is_ok_and(|named| named.as_str() == "call-rows")
}

/// The scenario last named is the panes' own: their reads answer only there.
fn panes_named() -> bool {
    SCENARIO.lock().is_ok_and(|named| matches!(named.as_str(), "job-panes" | "job-panes-more" | "job-pulls" | "job-issues" | "side-lists" | "job-system" | "job-open" | "job-spine" | "job-workflow" | "job-lanes" | "job-lanes-marks"))
}

/// The leftovers card's scenario, whose PR #212 has a page and files of its own for its file press.
fn leftovers_named() -> bool {
    SCENARIO.lock().is_ok_and(|named| named.as_str() == "check-leftovers")
}

/// A pull request's files as `GET /pull_request_patches/:repository/:number` answers them, by
/// `manifest#number`.
pub fn patches(key: &str) -> Option<ipc::PullRequestFilePatches> {
    #[derive(Deserialize)]
    struct One {
        key: String,
        #[serde(flatten)]
        patches: ipc::PullRequestFilePatches,
    }
    #[derive(Deserialize)]
    struct Pulls {
        pulls: Vec<One>,
    }
    if !panes_named() && !leftovers_named() {
        return None;
    }
    let pulls = ipc::decode::<Pulls>("pull request patches", include_bytes!("../fixtures/panes-patches.json"))
        .unwrap_or_else(|why| panic!("the patches fixture does not decode: {why}"));
    pulls.pulls.into_iter().find(|one| one.key == key).map(|one| one.patches).or_else(|| crate::mock_pull_files::patches(key))
}

/// A file of a pull request whole at one side, as `GET /pull_request_file_contents/:repository/:number` answers it, by
/// `manifest#number`: `None` where the mock holds nothing for that pull request.
pub fn pull_file_content(key: &str, path: &str, side: ipc::PullRequestSide) -> Option<Result<ipc::RepositoryFile, String>> {
    if !panes_named() {
        return None;
    }
    crate::mock_pull_files::content(key, path, side)
}

/// A Job's branch as `GET /sessions/branch_patch?session_id=` answers it, by the Job's id.
pub fn branch_patch(job: &str) -> Option<ipc::SessionBranchPatch> {
    #[derive(Deserialize)]
    struct One {
        job: String,
        #[serde(flatten)]
        patch: ipc::SessionBranchPatch,
    }
    #[derive(Deserialize)]
    struct Branches {
        branches: Vec<One>,
    }
    if !panes_named() {
        return None;
    }
    let branches = ipc::decode::<Branches>("branch patches", include_bytes!("../fixtures/panes-patches.json"))
        .unwrap_or_else(|why| panic!("the branch patches fixture does not decode: {why}"));
    branches.branches.into_iter().find(|one| one.job == job).map(|one| one.patch)
}

/// One commit's files as `GET /pull_request_commit_patches/:repository/:number/:commit` answers them, by
/// `manifest#number@commit`.
pub fn commit_patches(key: &str) -> Option<ipc::PullRequestFilePatches> {
    #[derive(Deserialize)]
    struct One {
        key: String,
        #[serde(flatten)]
        patches: ipc::PullRequestFilePatches,
    }
    #[derive(Deserialize)]
    struct Commits {
        commits: Vec<One>,
    }
    if !panes_named() {
        return None;
    }
    let commits = ipc::decode::<Commits>("commit patches", include_bytes!("../fixtures/pulls-commit-patches.json")).unwrap_or_else(|why| panic!("the commit patches fixture does not decode: {why}"));
    commits.commits.into_iter().find(|one| one.key == key).map(|one| one.patches)
}

/// A pull request's page as `GET /pull_request_details/:repository/:number` answers it, by
/// `manifest#number`: Armada Classic's mock pages, narrowed to three.
pub fn pull_page(key: &str) -> Option<ipc::PullRequestPage> {
    #[derive(Deserialize)]
    struct One {
        key: String,
        #[serde(flatten)]
        page: ipc::PullRequestPage,
    }
    #[derive(Deserialize)]
    struct Pages {
        pulls: Vec<One>,
    }
    if !panes_named() && !leftovers_named() {
        return None;
    }
    let pages = ipc::decode::<Pages>("pull request pages", include_bytes!("../fixtures/pulls-pages.json")).unwrap_or_else(|why| panic!("the pull request pages fixture does not decode: {why}"));
    pages.pulls.into_iter().find(|one| one.key == key).map(|one| crate::mock_pull_files::grown(key, one.page))
}

/// The range since a person last looked, as `GET /pull_request_compares/:repository/:number` answers it, by
/// `manifest#number`.
pub fn pull_compare(key: &str) -> Option<ipc::PullRequestCompare> {
    #[derive(Deserialize)]
    struct One {
        key: String,
        #[serde(flatten)]
        compare: ipc::PullRequestCompare,
    }
    #[derive(Deserialize)]
    struct Compares {
        #[serde(default)]
        compares: Vec<One>,
    }
    if !panes_named() {
        return None;
    }
    let compares = ipc::decode::<Compares>("pull request compares", include_bytes!("../fixtures/pulls-pages.json")).unwrap_or_else(|why| panic!("the pull request pages fixture does not decode: {why}"));
    compares.compares.into_iter().find(|one| one.key == key).map(|one| one.compare)
}

/// The merge lines a pull request's panel finds its place in, as Fleet's merge line view holds them.
pub fn merge_lines() -> Option<Vec<ipc::MergeLineView>> {
    #[derive(Deserialize)]
    struct Lines {
        #[serde(default)]
        merge_lines: Vec<ipc::MergeLineView>,
    }
    if !panes_named() {
        return None;
    }
    let lines = ipc::decode::<Lines>("merge lines", include_bytes!("../fixtures/pulls-pages.json")).unwrap_or_else(|why| panic!("the pull request pages fixture does not decode: {why}"));
    Some(lines.merge_lines)
}

/// His notes on a pull request's lines as Fleet keeps them, by `manifest#number`.
pub fn pull_notes(key: &str) -> Option<Vec<ipc::PullRequestNote>> {
    #[derive(Deserialize)]
    struct Notes {
        #[serde(default)]
        notes: std::collections::HashMap<String, Vec<ipc::PullRequestNote>>,
    }
    if !panes_named() {
        return None;
    }
    let mut read = ipc::decode::<Notes>("pull request notes", include_bytes!("../fixtures/pulls-pages.json")).unwrap_or_else(|why| panic!("the pull request pages fixture does not decode: {why}"));
    read.notes.remove(key)
}

/// What `GET /test_map/reaching` answers for a pull request's changed files, by `manifest#number`.
pub fn tests_reaching(key: &str) -> Option<ipc::TestsReaching> {
    #[derive(Deserialize)]
    struct One {
        key: String,
        #[serde(flatten)]
        answer: ipc::TestsReaching,
    }
    #[derive(Deserialize)]
    struct Reaching {
        #[serde(default)]
        reaching: Vec<One>,
    }
    if !panes_named() {
        return None;
    }
    let read = ipc::decode::<Reaching>("tests reaching", include_bytes!("../fixtures/pulls-pages.json")).unwrap_or_else(|why| panic!("the pull request pages fixture does not decode: {why}"));
    read.reaching.into_iter().find(|one| one.key == key).map(|one| one.answer)
}

#[derive(Deserialize)]
struct IssueReads {
    issues: Vec<KeyedIssue>,
    lifecycles: Vec<ipc::RepositoryLifecycles>,
}

#[derive(Deserialize)]
struct KeyedIssue {
    key: String,
    #[serde(flatten)]
    read: ipc::IssueRead,
}

fn issue_reads() -> Option<IssueReads> {
    panes_named().then(|| ipc::decode::<IssueReads>("issue reads", include_bytes!("../fixtures/issue-reads.json")).unwrap_or_else(|why| panic!("the issue reads fixture does not decode: {why}")))
}

/// An issue as `GET /issues/:repository/:reference` answers it, by `manifest#reference`.
pub fn issue(key: &str) -> Option<ipc::IssueRead> {
    issue_reads()?.issues.into_iter().find(|one| one.key == key).map(|one| one.read)
}

/// A repository's lifecycles as `GET /lifecycles?manifest_id=` answers them.
pub fn lifecycles(manifest: &str) -> Option<ipc::RepositoryLifecycles> {
    issue_reads()?.lifecycles.into_iter().find(|one| one.manifest_id.as_str() == manifest)
}

/// The option-pictures walk's question: two options drawn as stills with named parts, and one in words.
const OPTION_PICTURES_ASK: &str = r#"{"id":"agent-looks","text":"Which look do the row's actions take?","since":"2026-11-09T14:03:00Z","source":"agent","options":[
{"label":"Actions in the row","description":"Every act sits on the row; the sent state reads under it.","picture":{"image":"/sessions/shown?session_id=mock-01&path=pick-actions-a.png","width":760,"height":380,"parts":[{"name":"actions","label":"Actions","x":473,"y":134,"w":258,"h":24},{"name":"sent-state","label":"Sent state","x":29,"y":278,"w":702,"h":18}]}},
{"label":"One act and a menu","description":"The main act stays; the rest go in a menu with a note under the row.","picture":{"image":"/sessions/shown?session_id=mock-01&path=pick-actions-b.png","width":760,"height":540,"parts":[{"name":"act-primary","label":"Main act","x":623,"y":134,"w":80,"h":24},{"name":"more-menu","label":"More menu","x":707,"y":134,"w":24,"h":24},{"name":"row-note","label":"Row note","x":29,"y":229,"w":702,"h":100},{"name":"menu","label":"Menu","x":599,"y":461,"w":132,"h":66}]}},
{"label":"Every act on a long list","description":"Each row keeps its lead act down a long list, the rest behind its menu.","picture":{"image":"/sessions/shown?session_id=mock-01&path=pick-actions-c.png","width":760,"height":2000,"parts":[{"name":"lead-acts","label":"Lead acts","x":589,"y":124,"w":110,"h":1728},{"name":"menus","label":"Menus","x":704,"y":124,"w":32,"h":1728}]}},
{"label":"Keep today's row","description":"Nothing changes."}]}"#;

/// A text file a mock Job showed, as `GET /sessions/shown` serves it.
pub fn shown_text(path: &str) -> Option<String> {
    path.ends_with("/mac-mark.md").then(|| "# Mac mark\n\nA Jobs row on another Mac carries a muted laptop glyph. The Mac's name is in the row's hover card.\n".to_string())
}

/// A still the option-pictures walk's question shows, as `GET /sessions/shown` serves it.
pub fn shown_still(image: &str) -> Option<&'static [u8]> {
    match image.rsplit('=').next()? {
        "pick-actions-a.png" => Some(include_bytes!("../fixtures/pictures/pick-actions-a.png")),
        "pick-actions-b.png" => Some(include_bytes!("../fixtures/pictures/pick-actions-b.png")),
        "pick-actions-c.png" => Some(include_bytes!("../fixtures/pictures/pick-actions-c.png")),
        _ => None,
    }
}

/// A file of the Job's repository as `GET /sessions/repository_file` will answer it: its text, or
/// Fleet's refusal word (`not_addressable`, `too_big`, `binary`, `unreadable`).
pub fn repository_file(path: &str) -> Option<Result<String, String>> {
    #[derive(Deserialize)]
    struct One {
        path: String,
        text: Option<String>,
        refused: Option<String>,
    }
    #[derive(Deserialize)]
    struct Files {
        files: Vec<One>,
    }
    if !panes_named() && !call_rows_named() {
        return None;
    }
    if let Some(text) = log(path) {
        return Some(Ok(text));
    }
    let files = ipc::decode::<Files>("repository files", include_bytes!("../fixtures/panes-files.json"))
        .unwrap_or_else(|why| panic!("the repository files fixture does not decode: {why}"));
    let one = files.files.into_iter().find(|one| one.path == path)?;
    Some(one.text.ok_or_else(|| one.refused.unwrap_or_else(|| "unreadable".into())))
}

/// A Check run's output as `GET /sessions/checks/:run/output` answers it.
pub fn check_output(run: u64) -> Option<ipc::CheckOutput> {
    #[derive(Deserialize)]
    struct One {
        run: u64,
        #[serde(flatten)]
        output: ipc::CheckOutput,
    }
    #[derive(Deserialize)]
    struct Outputs {
        outputs: Vec<One>,
    }
    if !panes_named() && !call_rows_named() {
        return None;
    }
    let outputs = ipc::decode::<Outputs>("check outputs", include_bytes!("../fixtures/panes-checks.json"))
        .unwrap_or_else(|why| panic!("the check outputs fixture does not decode: {why}"));
    outputs.outputs.into_iter().find(|one| one.run == run).map(|one| one.output)
}

/// The models Fleet offers (`GET /models`), for every scenario: a live Fleet always answers it, so
/// no walk draws the box without its model. `None` off the mock, where no scenario was named.
pub fn models() -> Option<ModelChoices> {
    if SCENARIO.lock().ok()?.is_empty() {
        return None;
    }
    let models = ipc::decode("ModelChoices", include_bytes!("../fixtures/composer-models.json"));
    Some(models.unwrap_or_else(|why| panic!("the models fixture does not decode: {why}")))
}

/// What the message box reads from Fleet beside the Job, past its models: the quick bar's look and
/// answers, the repository's files and its issues.
pub struct Catalogue {
    pub look: SettingValue,
    pub quick: SessionQuick,
    pub files: Vec<String>,
    pub issues: IssueList,
    /// What a mock helper says to Talk in each Job, by Job id.
    pub talk: HashMap<String, crate::voice::Script>,
}

/// The catalogue of the scenario last named, where it has one.
pub fn catalogue() -> Option<Catalogue> {
    #[derive(Deserialize)]
    struct Files {
        paths: Vec<String>,
    }
    #[derive(Deserialize)]
    struct Talk {
        job: String,
        #[serde(flatten)]
        script: crate::voice::Script,
    }
    #[derive(Deserialize)]
    struct Talks {
        scripts: Vec<Talk>,
    }
    let named = SCENARIO.lock().ok()?.clone();
    if !matches!(named.as_str(), "job-view-composer" | "owner-fixes" | "jobs-screens" | "jobs-pairing" | "jobs-other-mac" | "thread-presses" | "sent-messages" | "send-now" | "history" | "job-panes" | "job-panes-more") {
        return None;
    }
    let read = || -> Result<Catalogue, String> {
        let why = |why: ipc::Undecodable| why.to_string();
        Ok(Catalogue {
            look: ipc::decode("thread.look", include_bytes!("../fixtures/composer-look.json")).map_err(why)?,
            quick: ipc::decode("SessionQuick", include_bytes!("../fixtures/composer-quick.json")).map_err(why)?,
            files: ipc::decode::<Files>("files", include_bytes!("../fixtures/composer-files.json")).map_err(why)?.paths,
            issues: ipc::decode("IssueList", include_bytes!("../fixtures/composer-issues.json")).map_err(why)?,
            talk: ipc::decode::<Talks>("talk", include_bytes!("../fixtures/composer-talk.json")).map_err(why)?.scripts.into_iter().map(|one| (one.job, one.script)).collect(),
        })
    };
    read().ok()
}

/// What `GET /sessions/needs_you` would answer for a mock Job: its `waiting_for` less the items put away here,
/// grouped as Fleet groups them. **This is the mock's own grouping, written once for every scenario**, so a
/// fixture's `waiting_for` is all a scenario carries and a walk's dismissal comes out as Fleet's view would.
/// It is `crates/fleet/src/session_host/needs_you.rs` read for the sources the fixtures hold: a source
/// added there is placed here when a fixture holds one.
pub fn needs_you(job: &str, items: &[WaitingItem], away: &dyn Fn(&str) -> bool) -> NeedsYou {
    use NeedsYouSectionKind as Section;
    let rows: Vec<(Section, NeedsYouRow)> = items
        .iter()
        .filter(|item| !away(&item.id))
        .map(|item| {
            let act = mock_act(item, job);
            let (section, dismiss) = mock_place(item, &act);
            let row = NeedsYouRow { id: item.id.clone(), source: item.source, text: item.text.clone(), since: item.since.clone(), glyph: mock_glyph(item, &act), act, dismiss, on: item.act.as_ref().and_then(|act| act.on.clone()), from: None };
            (section, row)
        })
        .collect();
    let listed = |section: Section| matches!(section, Section::Questions | Section::ToDo | Section::Walks | Section::Commands | Section::PullRequests);
    let owed = rows.iter().filter(|(section, _)| *section != Section::Done).count();
    let reviewing = rows.iter().filter(|(section, _)| *section == Section::ToReview).count();
    let alone_is_a_document = owed == 1 && rows.iter().any(|(_, row)| row.source == WaitingSource::Document);
    // A branch to try has no other place he would find it, so its card is always in the band.
    let to_try = rows.iter().any(|(_, row)| row.source == WaitingSource::ReadyToTry);
    let review_in_band = reviewing > 1 || alone_is_a_document || to_try;
    let mut glyphs: Vec<NeedsYouGlyph> = rows.iter().filter(|(section, _)| listed(*section)).map(|(_, row)| NeedsYouGlyph { kind: row.glyph.kind, said: row.text.clone() }).collect();
    if review_in_band {
        let mut pages: Vec<&NeedsYouRow> = rows.iter().filter(|(section, _)| *section == Section::ToReview).map(|(_, row)| row).collect();
        pages.sort_by(|a, b| a.since.as_str().cmp(b.since.as_str()));
        glyphs.extend(pages.into_iter().map(|row| row.glyph.clone()));
    }
    let order = [
        (Section::Questions, "Questions"),
        (Section::ToDo, "To do"),
        (Section::ToReview, "To review"),
        (Section::Walks, "Walks"),
        (Section::Commands, "Commands"),
        (Section::PullRequests, "PRs"),
        (Section::Restart, "Restart"),
        (Section::Done, "Done"),
    ];
    let sections = order
        .iter()
        .filter_map(|(kind, label)| {
            let mut mine: Vec<NeedsYouRow> = rows.iter().filter(|(section, _)| section == kind).map(|(_, row)| row.clone()).collect();
            if *kind == Section::ToReview {
                mine.sort_by(|a, b| a.since.as_str().cmp(b.since.as_str()));
            }
            (!mine.is_empty()).then(|| NeedsYouSection { kind: *kind, label: (*label).into(), rows: mine })
        })
        .collect();
    NeedsYou { session_id: ipc::SessionId::carried(job), sections, fold: to_try || rows.iter().any(|(section, _)| listed(*section)), review_in_band, glyphs, started: Vec::new() }
}

/// When an item of the thread was written, where it says.
fn written(item: &ipc::ThreadItem) -> Option<&str> {
    match item {
        ipc::ThreadItem::Row { row } => Some(row.at().as_str()),
        ipc::ThreadItem::Calls { rows, .. } => rows.first().map(|row| row.at().as_str()),
        ipc::ThreadItem::Subagent { at, .. } => Some(at.as_str()),
        ipc::ThreadItem::Sketch(card) => Some(card.at.as_str()),
        _ => None,
    }
}

/// What Fleet's thread does once a sketch is answered: the card settles, and where it was the pin, the
/// pin is read again, so it is the newest sketch still open (its card leaves the items) and the answered
/// card goes back among them. Returns the first item that changed.
pub fn sketch_answered(head: &mut ipc::ThreadHead, items: &mut Vec<ipc::ThreadItem>, sketch: &str, how: ipc::SketchHow, at: &str, words: Option<String>) -> Option<usize> {
    let settled = ipc::CardSettled { how, at: ipc::Instant::carried(at.to_string()), words };
    let open = |card: &ipc::ThreadSketch| card.asked && !card.withdrawn && !card.replaced && card.settled.is_none();
    if head.sketch.as_ref().is_some_and(|pin| pin.sketch == sketch) {
        let mut answered = head.sketch.take()?;
        answered.settled = Some(settled);
        let newest = items
            .iter()
            .enumerate()
            .filter_map(|(at, item)| match item {
                ipc::ThreadItem::Sketch(card) if open(card) => Some((at, card.at.as_str().to_string())),
                _ => None,
            })
            .max_by(|a, b| a.1.cmp(&b.1))
            .map(|(at, _)| at);
        let mut changed = newest;
        if let Some(at) = newest {
            if let ipc::ThreadItem::Sketch(card) = items.remove(at) {
                head.sketch = Some(card);
            }
        }
        let back = items.iter().position(|item| written(item).is_some_and(|then| then > answered.at.as_str())).unwrap_or(items.len());
        items.insert(back, ipc::ThreadItem::Sketch(answered));
        changed = Some(changed.map_or(back, |at| at.min(back)));
        return changed;
    }
    let at = items.iter().rposition(|item| matches!(item, ipc::ThreadItem::Sketch(card) if card.sketch == sketch && open(card)))?;
    if let ipc::ThreadItem::Sketch(card) = &mut items[at] {
        card.settled = Some(settled);
    }
    Some(at)
}

fn mock_act(item: &WaitingItem, job: &str) -> NeedsYouAct {
    let named = |prefix: &str| item.id.strip_prefix(prefix).unwrap_or(&item.id).to_string();
    let command = item.act.as_ref().filter(|act| act.kind == WaitingActKind::Run).map(|act| act.target.clone());
    let named_mac = item.act.as_ref().is_some_and(|act| act.on.is_some());
    let pressed = match item.source {
        WaitingSource::Plan => NeedsYouAct::OpenPlan,
        WaitingSource::Sketch => NeedsYouAct::OpenSketch { title: named("sketch:") },
        WaitingSource::Document => NeedsYouAct::OpenDocument { path: item.id.strip_prefix("read:").map_or_else(|| named(DOCUMENT_ITEM_PREFIX), str::to_string) },
        WaitingSource::Draft => NeedsYouAct::OpenDraft { row: named("draft:") },
        // Fleet's handoff card takes no words.
        _ if !item.options.is_empty() => NeedsYouAct::Answer { options: item.options.clone(), other: item.source != WaitingSource::Handoff },
        // A restart is the band's key even where the agent gave steps, as Classic's `restartOf` reads it.
        _ if !item.steps.is_empty() && (named_mac || command.as_deref().and_then(mock_restart).is_none()) => NeedsYouAct::Steps { steps: item.steps.clone(), command: command.clone() },
        _ => {
            let words = matches!(item.source, WaitingSource::Agent | WaitingSource::Replied);
            match &item.act {
                None if words => NeedsYouAct::Reply,
                None => NeedsYouAct::None,
                Some(act) => match act.kind {
                    WaitingActKind::Walk => NeedsYouAct::Walk { url: act.target.clone() },
                    WaitingActKind::Answer if words => NeedsYouAct::Reply,
                    WaitingActKind::Answer => NeedsYouAct::Answer { options: Vec::new(), other: false },
                    WaitingActKind::ApprovePr => NeedsYouAct::ApprovePr { target: act.target.clone() },
                    WaitingActKind::Run => match mock_restart(&act.target).filter(|_| act.on.is_none()) {
                        Some((label, build, adopt)) => NeedsYouAct::Restart { label: label.into(), build, adopt, command: act.target.clone() },
                        None => NeedsYouAct::Run { command: act.target.clone() },
                    },
                    WaitingActKind::Message if act.target != job => NeedsYouAct::OpenJob { id: act.target.clone() },
                    WaitingActKind::Message => NeedsYouAct::Message,
                    WaitingActKind::QueueStuck => NeedsYouAct::QueueStuck { root: act.target.clone() },
                    WaitingActKind::Component => {
                        let (project, name) = act.target.split_once('/').unwrap_or(("", &act.target));
                        NeedsYouAct::OpenComponent { project: project.to_string(), name: name.to_string() }
                    }
                },
            }
        }
    };
    let answers = item.act.as_ref().is_some_and(|act| act.kind == WaitingActKind::Answer);
    let to_do = item.source == WaitingSource::Agent
        && item.options.is_empty()
        && !answers
        && !matches!(pressed, NeedsYouAct::Walk { .. } | NeedsYouAct::Run { .. } | NeedsYouAct::Restart { .. } | NeedsYouAct::ApprovePr { .. } | NeedsYouAct::Steps { command: Some(_), .. });
    if to_do {
        NeedsYouAct::Done { steps: item.steps.clone() }
    } else {
        pressed
    }
}

fn mock_restart(command: &str) -> Option<(&'static str, ipc::BuildSource, bool)> {
    let mut words = command.split_whitespace();
    let script = words.next().unwrap_or_default();
    let flags: Vec<&str> = words.collect();
    let (label, build, flag) = if script.ends_with("scripts/preview") {
        ("Refresh preview", ipc::BuildSource::Preview, "--restart")
    } else if script.ends_with("scripts/restart") {
        ("Update to main", ipc::BuildSource::Main, "--main")
    } else {
        return None;
    };
    (flags.contains(&flag) && flags.iter().all(|one| *one == flag || *one == "--adopt")).then_some((label, build, flags.contains(&"--adopt")))
}

/// Where a row goes and how it is put away, by its source.
fn mock_place(item: &WaitingItem, act: &NeedsYouAct) -> (NeedsYouSectionKind, NeedsYouDismiss) {
    use NeedsYouDismiss as Dismiss;
    use NeedsYouSectionKind as Section;
    let by_act = || match act {
        NeedsYouAct::Restart { .. } if item.source == WaitingSource::PreviewOffer => Section::Commands,
        NeedsYouAct::Restart { .. } => Section::Restart,
        NeedsYouAct::Walk { .. } => Section::Walks,
        NeedsYouAct::Done { .. } => Section::ToDo,
        NeedsYouAct::Run { .. } | NeedsYouAct::Steps { .. } => Section::Commands,
        NeedsYouAct::ApprovePr { .. } => Section::PullRequests,
        _ => Section::Questions,
    };
    match item.source {
        WaitingSource::Agent => (by_act(), Dismiss::Reason),
        WaitingSource::Replied => (by_act(), if matches!(act, NeedsYouAct::ApprovePr { .. }) { Dismiss::Plain } else { Dismiss::NotAQuestion }),
        WaitingSource::PreviewOffer => (by_act(), Dismiss::Skip),
        WaitingSource::Walk => (Section::Walks, Dismiss::Plain),
        WaitingSource::Draft => (Section::ToReview, Dismiss::Reason),
        WaitingSource::Sketch | WaitingSource::Document | WaitingSource::Plan | WaitingSource::Component => (Section::ToReview, Dismiss::Plain),
        // Dismissing a Job's item puts away every build open at that moment, and one offered later raises it again.
        WaitingSource::ReadyToTry => (Section::ToReview, Dismiss::Plain),
        WaitingSource::Done => (Section::Done, Dismiss::Plain),
        WaitingSource::WordsAddress | WaitingSource::FleetCall | WaitingSource::WatchNotOurs | WaitingSource::BrowserAsk => (Section::Questions, Dismiss::Plain),
        WaitingSource::RuleAct | WaitingSource::SecretCommands | WaitingSource::AccountSignIn | WaitingSource::UatCommand | WaitingSource::UatWrite => (Section::Questions, Dismiss::Skip),
        WaitingSource::Handoff | WaitingSource::JobHeld => (Section::Questions, Dismiss::Plain),
        _ => (Section::Questions, Dismiss::None),
    }
}

fn mock_glyph(item: &WaitingItem, act: &NeedsYouAct) -> NeedsYouGlyph {
    use NeedsYouGlyphKind as Kind;
    let glyph = |kind, said: &str| NeedsYouGlyph { kind, said: said.to_string() };
    match item.source {
        WaitingSource::Plan => return glyph(Kind::Plan, "Plan"),
        WaitingSource::Sketch => return glyph(Kind::Sketch, "Sketch"),
        WaitingSource::Component => return glyph(Kind::Sketch, "Component"),
        WaitingSource::Draft => return glyph(Kind::Draft, "Draft"),
        WaitingSource::Document => return glyph(Kind::Document, "Document"),
        WaitingSource::ReadyToTry => return glyph(Kind::Message, "Ready to try"),
        WaitingSource::Done => return glyph(Kind::Done, "Done"),
        _ => {}
    }
    let asks = matches!(act, NeedsYouAct::Answer { options, .. } if !options.is_empty());
    let replies = matches!(act, NeedsYouAct::Reply);
    match act {
        NeedsYouAct::Done { .. } => glyph(Kind::Todo, "To do"),
        NeedsYouAct::Restart { label, .. } => glyph(Kind::Restart, label),
        _ if item.source == WaitingSource::Replied && (asks || replies) => glyph(Kind::ReadFromReply, "Read from the reply"),
        _ if asks => glyph(Kind::Question, "Question"),
        _ if item.source == WaitingSource::HeldChild => glyph(Kind::LinkedJob, "Opens the linked Job"),
        NeedsYouAct::Reply => glyph(Kind::Reply, "Reply"),
        NeedsYouAct::Walk { .. } => glyph(Kind::Walk, "Opens the walk"),
        NeedsYouAct::Answer { .. } => glyph(Kind::Answer, "Goes to the question"),
        NeedsYouAct::ApprovePr { .. } => glyph(Kind::PullRequest, "Opens the pull request"),
        NeedsYouAct::Run { .. } => glyph(Kind::Run, "Copies the command"),
        NeedsYouAct::Message | NeedsYouAct::OpenJob { .. } => glyph(Kind::Message, "Goes to the message"),
        NeedsYouAct::Steps { .. } => glyph(Kind::Steps, "Steps"),
        NeedsYouAct::QueueStuck { .. } => glyph(Kind::Waiting, "Merge queue stuck"),
        _ => glyph(Kind::Waiting, "Waiting on you"),
    }
}

/// The asides the mock holds for a Job, as `GET /sessions/asides` answers them: the second Job of the side chat's
/// scenario holds one in each state, and every other Job none, so a walk starts with an empty side chat.
pub fn asides(job: &str) -> Vec<ipc::Aside> {
    if !scenario_is("side-chat") || job != "mock-02" {
        return Vec::new();
    }
    ipc::decode::<ipc::AsideList>("AsideList", include_bytes!("../fixtures/side-chat-asides.json")).map(|list| list.asides).unwrap_or_else(|why| panic!("the asides fixture does not decode: {why}"))
}

/// The aside a Fleet that took `ask` answers with, as the mock plays it: answered at once, by what the words name.
pub fn asked(ask: &ipc::AskAside, n: usize) -> ipc::Aside {
    let said = ask.question.to_lowercase();
    let (reads, answer): (Vec<&str>, &str) = if ask.quote.is_some() {
        (Vec::new(), "A write-clash probe checks that two Jobs are not writing the same file. The gate runs it before a merge.")
    } else if said.contains("migration") {
        (vec!["Read crates/store/migrations"], "The migration was already on main (20261114T0500Z). It only adds a column the Job never reads.")
    } else if said.contains("fork") {
        (vec!["Grep fork in crates/store"], "Yes. A fork reads the same table, so nothing changes for it.")
    } else {
        (Vec::new(), "Nothing in this Job's thread says.")
    };
    let at = ipc::Instant::carried(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
    ipc::Aside {
        aside_id: format!("mock-aside-new-{n}"),
        session_id: ask.session_id.clone(),
        question: ask.question.clone(),
        quote: ask.quote.clone(),
        answer: answer.to_string(),
        state: ipc::AsideState::Answered,
        failed: None,
        asked_at: at.clone(),
        answered_at: Some(at),
        told_at: None,
        reads: reads.into_iter().map(str::to_string).collect(),
    }
}

/// The aside as Fleet answers `tell_aside`: the same, with `told_at` set.
pub fn told(aside: &ipc::Aside) -> ipc::Aside {
    let mut told = aside.clone();
    told.told_at = Some(ipc::Instant::carried(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
    told
}

/// The message Fleet writes into the Job's thread for a told aside, as his own (`told_words` in Fleet's
/// `session_host/asides.rs`): a normal message of his, with no row kind of its own.
pub fn told_words(aside: &ipc::Aside) -> String {
    let quote = |text: &str| text.trim().lines().map(|line| format!("> {line}")).collect::<Vec<_>>().join("\n");
    let quoted = aside.quote.as_deref().map(|text| format!("On this text from the thread:\n\n{}\n\n", quote(text))).unwrap_or_default();
    format!("Aside, answered on a read-only copy of this Job:\n\n{quoted}{}\n\n{}", quote(&aside.question), aside.answer.trim())
}

/// What the Judge has read on `judge-cards`. The first Job holds a reading of words with two notes, one of a sketch with a note
/// inside its card, and a clean one of a document. Three Jobs of the list hold a reading of the Job: going, with notes unread, and clean.
fn judge_readings(sessions: &mut [SessionRecord]) -> Result<(), String> {
    const FIRST: &str = r#"[
        {"id":"reading-words","artifact":{"kind":"excerpt","id":"m-007/3f9a21c4","title":"The chip takes its colour from the state it reads."},"prompt":"","judge":"code","judge_name":"Code","state":"done","asked_at":"2026-11-09T13:51:00Z","finished_at":"2026-11-09T13:51:40Z","read":false,
         "notes":[{"id":"w1","claim":"The colour comes from the row's state, not from the stale flag","where":"apps/desktop/src/renderer/src/chip.tsx:41","expected":"The stale flag sets the colour","found":"The state sets it"},
                  {"id":"w2","claim":"A branch with no upstream has no state to read"}]},
        {"id":"reading-sketch","artifact":{"kind":"sketch","id":"Chip states","title":"Chip states"},"prompt":"","judge":"design","judge_name":"Design","state":"done","asked_at":"2026-11-09T13:52:00Z","finished_at":"2026-11-09T13:52:30Z","read":false,
         "notes":[{"id":"s1","claim":"The stale state has no word beside its colour","where":"Sketch, Chip states"}]},
        {"id":"reading-page","artifact":{"kind":"doc","id":"design","title":"Stale branch design"},"prompt":"","state":"done","asked_at":"2026-11-09T13:53:00Z","finished_at":"2026-11-09T13:53:20Z","read":true,"notes":[]}
    ]"#;
    let job = |reading: &str, state: &str, notes: &str, id: &str| {
        format!(r#"{{"id":"{reading}","artifact":{{"kind":"job","id":"{id}","title":"the Job"}},"prompt":"","state":"{state}","asked_at":"2026-11-09T13:55:00Z","read":false,"notes":[{notes}]}}"#)
    };
    let readings = [
        ("mock-01", FIRST.to_string()),
        ("mock-02", format!("[{}]", job("reading-job-2", "reading", "", "mock-02"))),
        ("mock-03", format!("[{}]", job("reading-job-3", "done", r#"{"id":"j1","claim":"The plan names no test for the new state"}"#, "mock-03"))),
        ("mock-04", format!("[{}]", job("reading-job-4", "done", "", "mock-04"))),
    ];
    for (id, wire) in readings {
        let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == id) else { continue };
        let held = ipc::decode::<Vec<ipc::JudgeReading>>("judge readings", wire.as_bytes()).map_err(|why| why.to_string())?;
        one.judge_readings.extend(held);
    }
    Ok(())
}

/// Code's readings of two Jobs on `jobs-two-judges`, beside Adversarial's: clean on the Job with Adversarial's note waiting, so
/// its row's mark is the dot, and clean on the Job Adversarial found clean, so its row's mark is the check.
fn second_judge(sessions: &mut [SessionRecord]) -> Result<(), String> {
    for (id, reading) in [("mock-03", "reading-job-3-code"), ("mock-04", "reading-job-4-code")] {
        let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == id) else { continue };
        let wire = format!(r#"{{"id":"{reading}","artifact":{{"kind":"job","id":"{id}","title":"the Job"}},"prompt":"","judge":"code","judge_name":"Code","state":"done","asked_at":"2026-11-09T13:56:00Z","read":false,"notes":[]}}"#);
        one.judge_readings.push(ipc::decode::<ipc::JudgeReading>("judge reading", wire.as_bytes()).map_err(|why| why.to_string())?);
    }
    Ok(())
}

/// The first Job on `plan-two-judges`: its plan alone waits, grown to four groups, and Adversarial and Code have both read it,
/// each with notes on the whole plan, on groups and on tasks, seven on some groups and one already dismissed.
fn plan_two_judges(sessions: &mut [SessionRecord]) -> Result<(), String> {
    const REFRESH: &str = r#"{"id":"g4","agent":"rust-engineer","title":"Refresh the chip when main moves","gives":"The chip recounts when main gets a new head","paths":["crates/fleet/src/branches.rs"],
        "tasks":[{"id":"t7","text":"Listen for main's new head","state":"open"},{"id":"t8","text":"Redraw only the rows that changed","state":"open"}]}"#;
    let Some(one) = sessions.iter_mut().find(|one| one.id.as_str() == "mock-01") else { return Ok(()) };
    one.waiting_for.retain(|item| item.source == WaitingSource::Plan);
    if let Some(plan) = one.plan.as_mut() {
        plan.changes = None;
        plan.groups.push(ipc::decode::<ipc::SessionPlanGroup>("plan group", REFRESH.as_bytes()).map_err(|why| why.to_string())?);
    }
    one.judge_readings = ipc::decode::<Vec<ipc::JudgeReading>>("judge readings", include_bytes!("../fixtures/plan-two-judges.json")).map_err(|why| why.to_string())?;
    Ok(())
}

/// The thread of the first Job on `judge-cards`: its sketch asks again, and each finished reading stands at the thread's end
/// as the Judged card it makes.
fn judged_cards(all: &mut HashMap<String, JobThread>) -> Result<(), String> {
    let Some(thread) = all.get_mut("mock-01") else { return Ok(()) };
    for item in &mut thread.items {
        if let ipc::ThreadItem::Sketch(card) = item {
            if card.id == "sk-1" {
                card.settled = None;
                card.asked = true;
            }
        }
    }
    let judged = [
        ("reading-words", "excerpt", "m-007/3f9a21c4", "The chip takes its colour from the state it reads.", "2026-11-09T13:51:40Z", false),
        ("reading-sketch", "sketch", "Chip states", "Chip states", "2026-11-09T13:52:30Z", false),
        ("reading-page", "doc", "design", "Stale branch design", "2026-11-09T13:53:20Z", true),
    ];
    for (reading, kind, id, title, at, clean) in judged {
        let wire = format!(r#"{{"kind":"judged","id":"judged:{reading}","at":"{at}","artifact":{{"kind":"{kind}","id":"{id}","title":"{title}"}},"clean":{clean}}}"#);
        thread.items.push(ipc::decode("judged item", wire.as_bytes()).map_err(|why| why.to_string())?);
    }
    Ok(())
}

/// What every judge type of the `judge-types` scenario is, wherever kept: Armada's five, Kit's Code for the project `armada` alone,
/// Kit's Secrets for all projects, and the repository's Migration safety.
pub fn judge_types_kept() -> Vec<ipc::JudgeType> {
    use ipc::ReviewToolSource::{Armada, Kit, Repository};
    let made = |id: &str, name: &str, prompt: &str, source, project: Option<&str>, replaces| ipc::JudgeType {
        id: id.to_string(),
        name: name.to_string(),
        prompt: prompt.to_string(),
        source,
        project: project.map(str::to_string),
        replaces,
        hides: None,
    };
    vec![
        made("adversarial", "Adversarial", "Assume the work is wrong and look for how. Check each claim against the code and the tests.", Armada, None, None),
        made("code", "Code", "Read the diff as a reviewer would. Look for bugs, missing tests and code that does not match its neighbours.", Armada, None, None),
        made("design", "Design", "Read the screens and the copy against the design system. Look for states left undrawn and keys left unbound.", Armada, None, None),
        made("system-design", "System design", "Read how the parts fit. Look for a seam crossed twice and a choice that closes off the next one.", Armada, None, None),
        made("api-review", "API review", "Read each route and wire type a caller sees. Look for a field that can drift and an error a caller cannot tell apart.", Armada, None, None),
        made("code", "Code", "Read the diff for Armada's own rules first. Look for a Fleet view drawn in Bridge and a literal where a token belongs.", Kit, Some("armada"), Some(Armada)),
        made("secrets", "Secrets", "Look for keys, tokens and addresses written into the change. Check logs and fixtures too.", Kit, None, None),
        made("migration-safety", "Migration safety", "Read each migration for a lock it takes and data it drops. Look for a step that cannot be undone.", Repository, None, None),
    ]
}

/// The judge types one project sees, as Fleet lists them: for each id the most specific place that defines it, Armada's first in
/// their order, then the others as added.
pub fn judge_types_seen(kept: &[ipc::JudgeType], project: Option<&str>) -> Vec<ipc::JudgeType> {
    use ipc::ReviewToolSource::{Armada, Kit, Repository};
    let rank = |one: &ipc::JudgeType| match (one.source, one.project.as_deref()) {
        (Kit, Some(only)) => (project == Some(only)).then_some(4),
        (Kit, None) => Some(3),
        (Repository, _) => Some(2),
        (Armada, _) => Some(1),
    };
    let mut seen: Vec<ipc::JudgeType> = Vec::new();
    for one in kept.iter().filter(|one| rank(one).is_some()) {
        match seen.iter().position(|held| held.id == one.id) {
            None => seen.push(one.clone()),
            Some(at) if rank(one) > rank(&seen[at]) => {
                let mut over = one.clone();
                over.replaces = Some(seen[at].source);
                seen[at] = over;
            }
            Some(_) => {}
        }
    }
    seen
}

/// `GET /judge_types/:repository` on mock data: the five of Armada's wherever kept, and on `judge-types` the rest.
pub fn judge_types(project: Option<&str>) -> Vec<ipc::JudgeType> {
    let kept = judge_types_kept();
    let kept = if scenario_is("judge-types") { kept } else { kept.into_iter().filter(|one| one.source == ipc::ReviewToolSource::Armada).collect() };
    judge_types_seen(&kept, project)
}

#[cfg(test)]
mod tests {
    /// The walk's page holds a calculator and a canvas chart, and the policy it runs under still reaches nothing.
    #[test]
    fn the_scripted_page_holds_controls_and_a_canvas_under_walls_that_reach_nothing() {
        let page = super::SCRIPTED_PAGE;
        for tag in ["<input id=\"calc-a\"", "<select id=\"calc-op\"", "<textarea id=\"chart-data\"", "<button id=\"chart-go\"", "<canvas id=\"chart\"", "src=\"data:image/png;base64,"] {
            assert!(page.contains(tag), "{tag} is on the page");
        }
        for wall in ["default-src 'none'", "img-src data:", "connect-src 'none'", "form-action 'none'", "base-uri 'none'"] {
            assert!(page.contains(wall), "{wall} stands");
        }
    }

    #[test]
    fn each_question_of_an_open_card_waits_as_fleet_names_it() {
        let jobs = super::jobs("job-view").expect("decodes");
        let waiting = &jobs.iter().find(|job| job.id.as_str() == "mock-01").expect("the first Job").waiting_for;
        let asks: Vec<(&str, &str)> = waiting.iter().filter(|one| one.source == ipc::WaitingSource::AskCard).map(|one| (one.id.as_str(), one.text.as_str())).collect();
        assert_eq!(asks, [("ask:call-1", "Which colour does the stale chip take?"), ("ask:call-1#1", "Where does the chip show how far behind it is?")]);
        assert!(waiting.iter().filter(|one| one.source == ipc::WaitingSource::AskCard).all(|one| !one.options.is_empty()), "each carries its choices");
    }

    #[test]
    fn a_mock_job_s_needs_you_is_grouped_in_fleet_s_order_and_a_put_away_row_is_left_out() {
        use ipc::{NeedsYouAct, NeedsYouDismiss, NeedsYouSectionKind as Section};
        let jobs = super::jobs("jobs-screens").expect("decodes");
        let waiting = &jobs.iter().find(|job| job.id.as_str() == "mock-01").expect("the first Job").waiting_for;
        let view = super::needs_you("mock-01", waiting, &|_| false);
        let kinds: Vec<Section> = view.sections.iter().map(|section| section.kind).collect();
        assert_eq!(kinds, [Section::Questions, Section::ToDo, Section::ToReview, Section::Walks, Section::Commands, Section::PullRequests]);
        assert!(view.fold && view.review_in_band);
        let todo = &view.sections[1].rows[0];
        assert!(matches!(&todo.act, NeedsYouAct::Done { steps } if steps.len() == 2));
        assert_eq!(todo.dismiss, NeedsYouDismiss::Reason);
        let walk = view.sections.iter().find(|section| section.kind == Section::Walks).expect("walks").rows[0].id.clone();
        let less = super::needs_you("mock-01", waiting, &|id| id == walk);
        assert!(less.sections.iter().all(|section| section.kind != Section::Walks));
        assert_eq!(less.glyphs.len(), view.glyphs.len() - 1);
    }

    #[test]
    fn a_job_s_builds_to_try_are_one_item_to_review_with_a_plain_dismiss() {
        use ipc::{NeedsYouDismiss, NeedsYouSectionKind as Section};
        let jobs = super::jobs("ready-to-try").expect("decodes");
        let job = jobs.iter().find(|job| job.id.as_str() == "tool-edit").expect("the Edit Job");
        let view = super::needs_you("tool-edit", &job.waiting_for, &|_| false);
        let ready: Vec<_> = view.sections.iter().flat_map(|section| section.rows.iter().map(move |row| (section.kind, row))).filter(|(_, row)| row.id.starts_with("try:")).collect();
        assert_eq!(ready.len(), 1, "the Job's open builds are one item");
        let (section, row) = ready[0];
        assert_eq!((section, row.dismiss), (Section::ToReview, NeedsYouDismiss::Plain));
        assert_eq!((row.id.as_str(), row.text.as_str()), ("try:tool-edit", "Ready to try"));
        assert!(view.fold && view.review_in_band, "an open card is in the band though nothing else is owed");
        assert!(view.glyphs.iter().any(|glyph| glyph.kind == ipc::NeedsYouGlyphKind::Message && glyph.said == "Ready to try"), "its mark is named Ready to try");
        assert!(view.sections.iter().filter(|section| section.kind != Section::ToReview).all(|section| section.rows.iter().all(|row| !row.id.starts_with("try:"))));
    }

    #[test]
    fn a_proposed_components_row_opens_it_in_the_design_place_of_its_project() {
        use ipc::{NeedsYouAct, NeedsYouSectionKind as Section, WaitingActKind, WaitingSource};
        let jobs = super::jobs("job-view").expect("decodes");
        let mut item = jobs.iter().find(|job| job.id.as_str() == "mock-01").expect("the first Job").waiting_for[0].clone();
        item.id = "component:armada/Chip".into();
        item.text = "Approve the Chip component?".into();
        item.source = WaitingSource::Component;
        item.options = Vec::new();
        item.act = Some(ipc::WaitingAct { kind: WaitingActKind::Component, target: "armada/Chip".into(), on: None });
        let view = super::needs_you("mock-01", &[item], &|_| false);
        let row = view.sections.iter().find(|section| section.kind == Section::ToReview).expect("to review").rows[0].clone();
        assert_eq!(row.act, NeedsYouAct::OpenComponent { project: "armada".into(), name: "Chip".into() });
    }

    #[test]
    fn the_several_sketches_scenario_lists_each_open_sketch_newest_first_and_pins_the_newest() {
        let jobs = super::jobs("sketches-several").expect("decodes");
        let job = jobs.iter().find(|job| job.id.as_str() == "tool-edit").expect("the Edit Job");
        assert_eq!(job.waiting_for.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), ["sketch:Freshness chip", "sketch:Merge line flow"]);
        let thread = super::threads("sketches-several").expect("decodes").remove("tool-edit").expect("its thread");
        assert_eq!(thread.head.sketch.as_ref().map(|card| card.sketch.as_str()), Some("sketch:Freshness chip"));
        let kept: Vec<(&str, bool)> = thread.items.iter().filter_map(|item| if let ipc::ThreadItem::Sketch(card) = item { Some((card.sketch.as_str(), card.asked)) } else { None }).collect();
        assert_eq!(kept, [("sketch:Merge line flow", true)]);
    }

    #[test]
    fn a_plan_alone_is_to_review_and_the_band_does_not_offer_the_sheet() {
        let jobs = super::jobs("needs-plan").expect("decodes");
        let view = super::needs_you("mock-01", &jobs[0].waiting_for, &|_| false);
        assert!(!view.fold && !view.review_in_band && view.glyphs.is_empty());
    }

    #[test]
    fn the_plan_sketches_scenario_asks_its_sketches_through_the_plan_alone() {
        use ipc::NeedsYouAct;
        let jobs = super::jobs("plan-sketches").expect("decodes");
        let pending = jobs.iter().find(|job| job.id.as_str() == "plan-sk-1").expect("the pending Job");
        let plan = pending.plan.as_ref().expect("its plan");
        assert!(!plan.approved && !plan.sketches.is_empty() && plan.groups.iter().any(|group| !group.sketches.is_empty()));
        let view = super::needs_you("plan-sk-1", &pending.waiting_for, &|_| false);
        let rows: Vec<&NeedsYouAct> = view.sections.iter().flat_map(|section| &section.rows).map(|row| &row.act).collect();
        assert!(rows.iter().any(|act| matches!(act, NeedsYouAct::OpenPlan)), "the plan waits");
        assert!(!rows.iter().any(|act| matches!(act, NeedsYouAct::OpenSketch { .. })), "no sketch waits on its own");
        let threads = super::threads("plan-sketches").expect("decodes");
        let asked: Vec<&str> = threads["plan-sk-1"].items.iter().filter_map(|item| match item {
            ipc::ThreadItem::Sketch(card) if card.asked => Some(card.sketch.as_str()),
            _ => None,
        }).collect();
        assert_eq!(asked, ["sketch:Project switcher", "sketch:Switcher rows"], "each card was put to him, so only the plan keeps it from asking");
        let approved = jobs.iter().find(|job| job.id.as_str() == "plan-sk-2").expect("the approved Job");
        assert!(approved.plan.as_ref().is_some_and(|plan| plan.approved) && approved.waiting_for.is_empty());
        assert!(threads["plan-sk-2"].items.iter().all(|item| !matches!(item, ipc::ThreadItem::Sketch(card) if card.settled.as_ref().is_none_or(|settled| settled.how != ipc::SketchHow::Approved))));
    }

    #[test]
    fn every_scenario_decodes_on_this_build_s_wire() {
        assert!(super::jobs("jobs-many").expect("decodes").len() > 10);
        let view = super::threads("job-view").expect("decodes");
        for id in ["mock-01", "mock-02", "mock-04"] {
            assert!(view.contains_key(id), "{id}");
        }
        assert!(super::jobs("job-view-composer").expect("decodes").len() > 10);
        assert!(super::models().is_some_and(|models| models.offered.len() == 3));
        assert!(super::jobs("jobs-screens").expect("decodes").len() > 10);
        let screens = super::threads("jobs-screens").expect("decodes");
        for id in ["mock-01", "mock-02", "mock-04", "mock-06"] {
            assert!(screens.contains_key(id), "{id}");
        }
        assert!(super::catalogue().is_some());
        assert_eq!(super::jobs("tool-rows").expect("decodes").len(), 7);
        assert_eq!(super::threads("tool-rows").expect("decodes").len(), 7);
        assert_eq!(super::threads("drafts").expect("decodes").len(), 1);
        // The draft written as blocks holds as its text the Markdown Fleet keeps of them.
        let drafted = super::threads("blocks-draft").expect("decodes");
        let kept = drafted["draft-job"].items.iter().find_map(|item| match item {
            ipc::ThreadItem::Row { row: ipc::SessionRow::Draft { text, blocks: Some(blocks), .. } } => Some((text.clone(), blocks.blocks())),
            _ => None,
        });
        let (text, blocks) = kept.expect("a draft written as blocks");
        assert_eq!((blocks.len(), ipc::blocks::markdown::markdown_of(&blocks)), (2, text));
        assert_eq!(super::jobs("handoff-card").expect("decodes").len(), 2);
        assert_eq!(super::threads("handoff-card").expect("decodes").len(), 2);
        assert!(super::jobs("job-tabs").expect("decodes").len() > 10);
        let tabs = super::threads("job-tabs").expect("decodes");
        for id in ["mock-01", "mock-02", "mock-04", "mock-06"] {
            assert!(tabs.contains_key(id), "{id}");
        }
        assert!(super::jobs("job-done").expect("decodes").len() > 10);
        assert!(!super::threads("job-done").expect("decodes").is_empty());
        assert!(super::jobs("job-now").expect("decodes").len() > 10);
        assert!(super::threads("job-now").expect("decodes").len() > 5);
        assert!(super::jobs("job-open").expect("decodes").len() > 10);
        assert!(super::threads("job-open").expect("decodes").len() > 5);
        assert!(super::jobs("job-watching").expect("decodes").iter().any(|one| one.waiting_for.iter().any(|item| item.source == ipc::WaitingSource::WatchNotOurs)));
        assert_eq!(super::watches("mock-01").map(|list| list.len()), Some(4));
        assert!(super::watch_log("w-release", "/Users/nick/.armada/watches/w-release/2026-11-09T13-41-00.log").is_some());
    }

    #[test]
    fn workflow_card_scenario_decodes_with_its_change() {
        assert!(super::jobs("workflow-card").expect("decodes").len() > 10);
        let threads = super::threads("workflow-card").expect("decodes");
        let changes = super::workflow_changes().expect("decodes");
        let change = changes.get(&31).expect("change 31");
        let shown = threads["mock-04"].items.iter().find_map(|item| match item {
            ipc::ThreadItem::Row { row: ipc::SessionRow::Draft { text, change: Some(31), .. } } => Some(text.clone()),
            _ => None,
        });
        // The card draws lanes only where the change drafts the text the row shows.
        assert_eq!(change.after.as_deref(), shown.as_deref());
        assert_eq!(change.after_steps.as_ref().map(Vec::len), Some(5));
    }
}

/// The System and Bays tabs' reads in `job-system`: each Job's system answer and its graphs' past,
/// its time, the pool, a bay's history, the clashes and a clash's file. Times are written against
/// `anchor` and read as that long before now.
#[derive(Deserialize)]
struct SystemReads {
    anchor: String,
    systems: Vec<SystemSeed>,
    times: Vec<ipc::JobTime>,
    pool: Vec<ipc::WorktreeSlot>,
    histories: Vec<ipc::BayHistory>,
    clashes: ipc::AllWriteClashes,
    clash_files: Vec<ClashFileRead>,
    logs: Vec<LogRead>,
}

/// One Job's system as the mock's Fleet answers it: after `first_read_ms`, its reading with the
/// graphs' past readings, or its refusal.
#[derive(Deserialize, Clone)]
pub struct SystemSeed {
    session_id: String,
    pub first_read_ms: u64,
    #[serde(default)]
    pub cpu: Vec<f64>,
    #[serde(default)]
    pub memory: Vec<f64>,
    #[serde(default)]
    pub system: Option<ipc::SessionSystem>,
    #[serde(default)]
    pub refused: Option<String>,
}

#[derive(Deserialize)]
struct ClashFileRead {
    other: String,
    path: String,
    #[serde(flatten)]
    file: ipc::ClashFile,
}

#[derive(Deserialize)]
struct LogRead {
    path: String,
    text: String,
}

fn system_reads() -> Option<SystemReads> {
    SCENARIO.lock().is_ok_and(|named| named.as_str() == "job-system").then(|| {
        ipc::decode::<SystemReads>("system reads", include_bytes!("../fixtures/system-reads.json")).unwrap_or_else(|why| panic!("the system reads fixture does not decode: {why}"))
    })
}

#[derive(Deserialize)]
struct WatchReads {
    asks: Vec<WatchAsk>,
    lists: Vec<ipc::WatchList>,
    logs: Vec<ipc::WatchLog>,
}

#[derive(Deserialize)]
struct WatchAsk {
    session_id: String,
    item: WaitingItem,
}

fn watch_reads() -> WatchReads {
    ipc::decode::<WatchReads>("watch reads", include_bytes!("../fixtures/watches.json")).unwrap_or_else(|why| panic!("the watches fixture does not decode: {why}"))
}

/// A Job's watches as `GET /watches?session_id=&ended=true` answers them, moved to the run's clock.
/// Only `job-watching` holds any.
pub fn watches(job: &str) -> Option<Vec<ipc::WatchSummary>> {
    if !SCENARIO.lock().is_ok_and(|named| named.as_str() == "job-watching") {
        return None;
    }
    let mut list = watch_reads().lists.into_iter().find(|one| one.session_id.as_str() == job)?.watches;
    let moved = |reading: &mut ipc::WatchReading| match reading {
        ipc::WatchReading::Read { at, last_at, .. } | ipc::WatchReading::Broken { at, last_at, .. } => {
            *at = shifted(NOW_ANCHOR, at);
            *last_at = last_at.as_ref().map(|at| shifted(NOW_ANCHOR, at));
        }
    };
    for watch in &mut list {
        watch.started_at = shifted(NOW_ANCHOR, &watch.started_at);
        watch.last.iter_mut().for_each(moved);
        watch.readings.iter_mut().for_each(moved);
        for verdict in &mut watch.verdicts {
            verdict.at = shifted(NOW_ANCHOR, &verdict.at);
        }
    }
    Some(list)
}

/// A reading's log as `GET /watches/log?watch=&log=` answers it.
pub fn watch_log(watch: &str, log: &str) -> Option<ipc::WatchLog> {
    watch_reads().logs.into_iter().find(|one| one.watch == watch && one.log == log)
}

/// A fixture's time moved so its anchor is now.
fn shifted(anchor: &str, at: &ipc::Instant) -> ipc::Instant {
    let (Ok(anchor), Ok(at)) = (chrono::DateTime::parse_from_rfc3339(anchor), chrono::DateTime::parse_from_rfc3339(at.as_str())) else { return at.clone() };
    let moved = chrono::Utc::now() - (anchor - at);
    ipc::Instant::carried(moved.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
}

/// A Job's system as `GET /sessions/system` answers it, with the graphs' past.
pub fn system(job: &str) -> Option<SystemSeed> {
    system_reads()?.systems.into_iter().find(|one| one.session_id == job)
}

/// A Job's time as `GET /sessions/time` answers it.
pub fn job_time(job: &str) -> Option<ipc::JobTime> {
    system_reads()?.times.into_iter().find(|one| one.session_id == job)
}

/// The pool as `GET /worktrees` answers it.
pub fn pool() -> Option<Vec<ipc::WorktreeSlot>> {
    let reads = system_reads()?;
    let anchor = reads.anchor;
    Some(
        reads
            .pool
            .into_iter()
            .map(|mut slot| {
                slot.since = slot.since.as_ref().map(|at| shifted(&anchor, at));
                if let Some(stranded) = slot.stranded.as_mut() {
                    stranded.told = stranded.told.as_ref().map(|at| shifted(&anchor, at));
                }
                slot
            })
            .collect(),
    )
}

/// The clashes `write_clashes.changed` carries in `job-system`.
pub fn bay_clashes() -> Option<ipc::AllWriteClashes> {
    Some(system_reads()?.clashes)
}

/// A bay's history as `GET /slot_history` answers it.
pub fn bay_history(manifest: &str, slot: u32) -> Option<ipc::BayHistory> {
    let reads = system_reads()?;
    let anchor = reads.anchor;
    let mut history = reads.histories.into_iter().find(|one| one.manifest_id.as_str() == manifest && one.slot == slot)?;
    for entry in history.entries.iter_mut() {
        let (ipc::BayHistoryEntry::Leased { at, .. } | ipc::BayHistoryEntry::Released { at, .. } | ipc::BayHistoryEntry::Checkout { at, .. }) = entry;
        *at = shifted(&anchor, at);
    }
    Some(history)
}

/// A clash's file as `GET /clashes/file` answers it, by the other holder and the path.
pub fn clash_file(other: &str, path: &str) -> Option<ipc::ClashFile> {
    system_reads()?.clash_files.into_iter().find(|one| one.other == other && one.path == path).map(|one| one.file)
}

/// A Job's log, which only the mock reads: Fleet serves none.
fn log(path: &str) -> Option<String> {
    system_reads()?.logs.into_iter().find(|one| one.path == path).map(|one| one.text)
}

/// A pool act on the mock's pool, as `POST /worktrees/slots` would change it.
pub fn pool_act(pool: &mut Vec<ipc::WorktreeSlot>, manifest: &str, slot: u32, act: ipc::SlotAct) -> Result<Option<ipc::SlotPoolChanged>, (String, Option<&'static str>)> {
    let at = pool.iter().position(|one| one.manifest_id.as_str() == manifest && one.slot == slot).ok_or_else(|| (format!("slot-{slot} is not in the pool"), None))?;
    let mut released = None;
    match act {
        ipc::SlotAct::Close => pool[at].closed = true,
        ipc::SlotAct::Open => pool[at].closed = false,
        ipc::SlotAct::Remove => {
            if pool[at].stranded.as_ref().is_some_and(|stranded| !stranded.uncommitted.is_empty()) {
                return Err((format!("slot-{slot} holds uncommitted changes"), None));
            }
            pool.remove(at);
        }
        ipc::SlotAct::Release => {
            // The mock's hosted Sessions are mid-turn, so Fleet refuses to let their slot go.
            if let ipc::SlotHolding::HostedSession { session_title, .. } = &pool[at].held {
                let name = session_title.as_deref().unwrap_or("The job");
                return Err((format!("{name} is working"), Some("fleet.slot_session_working")));
            }
            let one = &mut pool[at];
            released = Some(ipc::SlotReleased { branch: one.branch.clone().unwrap_or_default(), saved: None });
            one.held = ipc::SlotHolding::Free;
            one.branch = None;
            one.since = None;
        }
        ipc::SlotAct::Add => {}
    }
    Ok(Some(ipc::SlotPoolChanged { manifest_id: ipc::ManifestId::carried(manifest), slot, released }))
}

/// A rescue act on the mock's pool, as `POST /worktrees/slots/rescue` would change it. Stash is
/// refused, as a push origin rejects is.
pub fn rescue_act(pool: &mut [ipc::WorktreeSlot], manifest: &str, slot: u32, act: ipc::RescueAct) -> Result<Option<ipc::SlotRescued>, String> {
    let one = pool.iter_mut().find(|one| one.manifest_id.as_str() == manifest && one.slot == slot).ok_or_else(|| format!("slot-{slot} is not in the pool"))?;
    let branch = one.branch.clone();
    let rescued = |committed: Option<&str>| ipc::SlotRescued { manifest_id: ipc::ManifestId::carried(manifest), slot, branch: branch.clone(), branch_kept: true, committed: committed.map(str::to_string) };
    match act {
        ipc::RescueAct::Start => {
            one.rescue = Some(ipc::SlotFinding {
                state: ipc::SlotFindingState::Reading,
                commit: "0000000".into(),
                uncommitted: true,
                cut: 0,
                read: Vec::new(),
                searched: Vec::new(),
                verdict: None,
                items: Vec::new(),
                summary: None,
                why: None,
                cost_micros: None,
            });
            Ok(None)
        }
        ipc::RescueAct::Stop => {
            if let Some(rescue) = one.rescue.as_mut() {
                rescue.state = ipc::SlotFindingState::Stopped;
            }
            Ok(None)
        }
        ipc::RescueAct::Stash => Err(format!("git push was refused: origin rejected {}", branch.clone().unwrap_or_default())),
        ipc::RescueAct::Scrap | ipc::RescueAct::PickUp => {
            let committed = (act == ipc::RescueAct::PickUp).then_some("4be1c07d2a90");
            one.held = ipc::SlotHolding::Free;
            one.stranded = None;
            one.rescue = None;
            one.branch = None;
            Ok(Some(rescued(committed)))
        }
    }
}

/// A workflow editor's marks on the lanes fixture, which Fleet serves only to the editor, so the Job view's
/// canvas can be seen drawing them.
fn lanes_marks(lanes: &mut ipc::JobLanesView) {
    for lane in &mut lanes.lanes {
        if lane.id == "w-smoke" {
            lane.pending = Some(ipc::LanePending::Removal);
        }
        for node in &mut lane.nodes {
            match node.id.as_str() {
                "workflow/plan" => node.differs = vec!["Mobile".into(), "sample-web".into()],
                "pr-88/open" => node.clash = Some("Web and Mobile differ".into()),
                _ => {}
            }
        }
    }
    if let Some(mut proposed) = lanes.rules.iter().find(|rule| rule.id == "ready:pr-88").cloned() {
        proposed.id = "ticket-done:i-shop-142".into();
        proposed.rule = "ticket-done".into();
        proposed.from = "pr-88/merged".into();
        proposed.to = "i-shop-142/done".into();
        proposed.label = "Ticket to Done".into();
        proposed.waits = None;
        proposed.proposed = true;
        proposed.pending = Some(ipc::LanePending::Keep);
        lanes.rules.push(proposed);
    }
}

/// The needs-long walk's question: four options whose words run long, so the panel scrolls between its head and its acts.
const NEEDS_LONG_ASK: &str = r#"{"id":"agent-retry","text":"How should a refused push be retried?","since":"2026-11-13T09:12:00Z","source":"agent","options":[
{"label":"Retry at once, then back off","description":"The first retry goes straight away. Each one after waits twice as long as the last, up to five minutes, and the sixth refusal stops the Job and raises it in Needs you with the forge's own words."},
{"label":"Wait for main to move","description":"Nothing retries until main has a new commit. The branch is merged with it first, the Checks run again on the merge, and only a green run pushes. A refusal that names the branch protection stops at once."},
{"label":"Ask each time","description":"Every refusal comes here as its own question with the forge's words, the branch and how far behind main it is. Nothing is pushed until you answer, and an answer applies to that one push only."},
{"label":"Hand it to the merge queue","description":"The pull request is queued as it stands and the queue's own retries take over. The Job ends its part once the queue has it, and a queue failure opens a new Job for the fix with the failing Check named."}]}"#;

/// A question Fleet sends a walk's Job mid-walk, by the scene's name: the Job and the item (`Verb::Asked`).
pub fn asked_mid_walk(name: &str) -> Result<(&'static str, WaitingItem), String> {
    let (job, wire) = match name {
        // The needs-quiz Job asks while its round is open.
        "quiz-job-asks" => ("mock-02", NEEDS_QUIZ_ASK),
        other => return Err(format!("no mock ask named {other}")),
    };
    Ok((job, ipc::decode::<WaitingItem>("asked item", wire.as_bytes()).map_err(|why| why.to_string())?))
}

/// The question the needs-quiz Job asks mid-round.
const NEEDS_QUIZ_ASK: &str = r#"{"id":"agent-errand-log","text":"Where does an errand's log go?","since":"2026-11-30T09:20:00Z","source":"agent","options":[
{"label":"Under its row in the thread","description":"The log opens under the errand's row and folds when it ends."},
{"label":"In a tab of its own","description":"The log opens beside the thread and stays until it is shut."}]}"#;

/// The needs-quiz scenario's round: the second of a quiz about the first mate, with two topics left.
const NEEDS_QUIZ_ROUND: &str = r#"{"id":"quiz:first-mate-2","text":"Quiz: First mate, round 2","since":"2026-11-30T09:12:00Z","source":"quiz","quiz":{
"round":"first-mate-2","quiz":"First mate","number":2,"page":".armada/documents/quiz-first-mate.html","left":["Where errands run","What a switch asks"],"wrap_pick":false,
"questions":[
{"id":"verbs","question":"Which verbs should the first mate have?","header":"Verbs","multi":true,"talk":[],"options":[
{"label":"Start a Job","cost":"One press from the Operator, and it runs at once."},
{"label":"Message a Job","cost":"Any Job can be reached, so a wrong target costs a note."},
{"label":"Land a pull request","cost":"Never without his go, so it is a proposal."}]},
{"id":"wait","question":"How long does Fleet wait on an errand?","header":"Waiting","multi":false,"talk":[
{"by":"you","text":"Does a long errand block the others?"},
{"by":"agent","text":"No. Each errand waits on its own, and Fleet holds the queue."}],"options":[
{"label":"Until it ends","cost":"Nothing is cut short, and a stuck errand waits for ever."},
{"label":"Ten minutes, then ask","cost":"A slow errand comes back to him once."}]},
{"id":"switch","question":"Who flips a switch?","header":"Switches","multi":false,"talk":[],"options":[
{"label":"Only he does","cost":"Nothing changes behind his back."},
{"label":"The first mate, with a card","cost":"One more card for him each time."}]}]}}"#;

/// The needs-quiz-and-takes scenario's round: four questions about chat rows, the last a several-pick.
const CHAT_ROWS_ROUND: &str = r#"{"id":"quiz:chat-rows-1","text":"Quiz: Chat rows, round 1","since":"2026-11-30T09:12:00Z","source":"quiz","quiz":{
"round":"chat-rows-1","quiz":"Chat rows","number":1,"page":".armada/documents/quiz-chat-rows.html","left":[],"wrap_pick":false,
"questions":[
{"id":"avatar","question":"Whom does a chat row's avatar stand for?","header":"Avatar","multi":false,"talk":[],"options":[
{"label":"The Job","cost":"Two Jobs of one agent type look different."},
{"label":"The agent type","cost":"Every Job of one type looks the same."}]},
{"id":"place","question":"Where does the mark stand?","header":"Place","multi":false,"talk":[],"options":[
{"label":"Beside the avatar","cost":"Read first, before the name."},
{"label":"After the time","cost":"Out of the way, and easy to miss."}]},
{"id":"press","question":"What does a press on the avatar open?","header":"Press","multi":false,"talk":[],"options":[
{"label":"The Job's thread","cost":"One press from any row to its Job."},
{"label":"Nothing","cost":"No press lands by mistake."}]},
{"id":"rows","question":"Which rows carry a mark?","header":"Rows","multi":true,"talk":[],"options":[
{"label":"Agent messages","cost":"The rows he reads most."},
{"label":"Tool calls","cost":"A mark on every call adds noise."},
{"label":"Your own messages","cost":"Your rows already sit on the right."}]}]}}"#;

/// A kept style set as `GET /sessions/kept_styles` answers it. A mock scene's mock nodes name no hash, so the one set
/// answers every hash asked.
pub fn kept_styles(_hash: &str) -> ipc::KeptStyles {
    ipc::decode("kept styles", include_bytes!("../fixtures/kept-styles.json")).unwrap_or_else(|why| panic!("the kept styles fixture does not decode: {why}"))
}

fn thread_jump(thread: &mut JobThread) -> Result<(), String> {
    let plan = ipc::decode::<ipc::ThreadHead>("head", br#"{"trail":{"started":"2026-11-10T21:58:00Z"},"plan":{"id":"plan:v2","version":2,"state":"set_aside"}}"#).map_err(|why| why.to_string())?;
    thread.head.plan = plan.plan;
    for n in 0..14 {
        let wire = format!(r#"{{"kind":"row","row":{{"kind":"message","id":"jm{n}","at":"2026-11-10T21:59:{n:02}Z","from":{{"kind":"agent"}},"text":"Message {n}: the chip takes its colour from the branch's age, and the rule reads the last merge."}}}}"#);
        thread.items.insert(2, ipc::decode::<ipc::ThreadItem>("row", wire.as_bytes()).map_err(|why| why.to_string())?);
    }
    Ok(())
}
