//! The loop beside the Sessions that Autopilot's picks, plan limits and the clash
//! watch ride on.

use std::sync::Arc;
use std::time::Duration;

use tokio::task::JoinHandle;


use crate::adrift::Adrift;
use crate::daemon::Fleet;

/// Run the passes that wait on time every `tick`; their own intervals still gate them. Starts
/// Autopilot's passes beside it: the picks, and the decisions it answers.
pub fn keep_noticing(
    fleet: Arc<Fleet>,
    tick: Duration,
    adrift: impl Fn(Adrift) + Send + Sync + 'static,
) -> JoinHandle<()> {
    let adrift = Arc::new(adrift);
    crate::autopilot::keep_autopiloting(Arc::clone(&fleet), tick, Arc::clone(&adrift));
    crate::autopilot::keep_deciding(Arc::clone(&fleet), tick, Arc::clone(&adrift));
    // The moves into a slot live in memory, so a wait a restart cut off ended with it, but for the
    // moves owed again to a process reattached in the checkout. The line is kept, and read back
    // after, so its waits begin again.
    let waits = Arc::clone(&fleet);
    tokio::spawn(async move {
        waits.slot_waits_ended_at_boot().await;
        waits.gate_runs_lost_at_boot().await;
        waits.slot_lines_restored().await;
        waits.check_bay_restored().await;
    });
    // Away for longer than a few missed beats is an outage, which a stop says it was lost to.
    let started = Arc::clone(&fleet);
    tokio::spawn(async move {
        let at = started.now().as_str().to_string();
        let _ = started.store().lock().await.fleet_started(&at, crate::session_host::stopping::OUTAGE_SECONDS);
    });
    // The week's transcripts, read once and in the background, a while after Fleet is up.
    let backfill = Arc::clone(&fleet);
    tokio::spawn(async move {
        tokio::time::sleep(crate::turn_ingest::BACKFILL_AFTER).await;
        backfill.turns_backfilled(false).await;
    });
    // Where each ended Job's time went, kept as they end and, the first time, for those that ended before.
    let timing = Arc::clone(&fleet);
    tokio::spawn(async move {
        tokio::time::sleep(crate::job_timing::AFTER).await;
        loop {
            timing.jobs_timed().await;
            tokio::time::sleep(crate::job_timing::EVERY).await;
        }
    });
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(tick);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut slept = tokio::time::Instant::now();
        let mut followed = tokio::time::Instant::now();
        let mut measured = tokio::time::Instant::now();
        let mut disputes_read = tokio::time::Instant::now();
        let mut pages_read = tokio::time::Instant::now();
        let mut stops_swept: Option<tokio::time::Instant> = None;
        let mut steps_read: Option<tokio::time::Instant> = None;
        let mut catalog_repaired = false;
        let mut reminders_read: Option<tokio::time::Instant> = None;
        let mut alive = tokio::time::Instant::now();
        let mut turns_looked = tokio::time::Instant::now();
        let mut unheard_looked = tokio::time::Instant::now();
        loop {
            ticker.tick().await;
            if alive.elapsed() >= crate::session_host::stopping::BEAT {
                alive = tokio::time::Instant::now();
                let at = fleet.now().as_str().to_string();
                let _ = fleet.store().lock().await.keep_fleet_alive(&at);
            }
            // A subagent its parent sent more work, read as running again from its own transcript.
            if followed.elapsed() >= crate::subagents_resumed::EVERY {
                followed = tokio::time::Instant::now();
                fleet.subagents_followed().await;
            }
            // What the live sessions' transcripts gained, kept as usage a turn at a time.
            if measured.elapsed() >= crate::turn_ingest::EVERY {
                measured = tokio::time::Instant::now();
                fleet.turns_followed_and_read().await;
            }
            // A Fleet notice the job pushed back on in its replies, without calling dispute_fleet.
            if disputes_read.elapsed() >= crate::session_host::dispute_reading::EVERY {
                disputes_read = tokio::time::Instant::now();
                fleet.notices_read().await;
            }
            // A page put to him that he answered in the thread rather than on its card.
            if pages_read.elapsed() >= crate::session_host::page_replies::EVERY {
                pages_read = tokio::time::Instant::now();
                fleet.pages_read().await;
            }
            // A free bay, while a repository's Autopilot runs, re-measures what main's moves made stale.
            if slept.elapsed() >= crate::test_map_feed::EVERY {
                slept = tokio::time::Instant::now();
                fleet.test_map_slept_over();
            }
            // On a loaded machine one Job's builds run and the rest wait stopped, in turns.
            if turns_looked.elapsed() >= crate::build_turns::EVERY {
                turns_looked = tokio::time::Instant::now();
                fleet.builds_taken_in_turns().await;
            }
            // A terminal Job whose agent went without saying so: its row ends rather than reading live for ever.
            if unheard_looked.elapsed() >= crate::session_host::ending::UNHEARD_EVERY {
                unheard_looked = tokio::time::Instant::now();
                fleet.terminals_unheard_ended().await;
            }
            // A native walk's build from its Job's commit: the next one started, a failure told.
            Box::pin(fleet.walk_builds_driven()).await;
            // Sessions the plan's limit stopped, woken once it has reset.
            fleet.limits_lifted().await;
            // Each project's first mate: its session started where its contract is on, and ended where it is off.
            fleet.project_sessions_kept().await;
            // A reminder a first mate set that came due, its daily retro, and its daily token cap read.
            if reminders_read.is_none_or(|at| at.elapsed() >= crate::project_session::WAKES_EVERY) {
                reminders_read = Some(tokio::time::Instant::now());
                fleet.first_mate_reminders_due().await;
            }
            // What a first mate holds for a Job and dropped, past its hold: the Job's row drawn again with it his.
            fleet.first_mate_holds_lapsed().await;
            // Bug reports held for Armada's first mate: told to it once, and his once their hold passes unsettled.
            fleet.first_mate_notes_moved().await;
            // A start a Job asked for that its first mate left past the hold, or queued and stopped: started as before.
            fleet.first_mate_starts_lapsed().await;
            // Snoozed Jobs whose time has come, back in front of the person.
            fleet.snoozes_ended().await;
            // Jobs a terminal Job's answer signed back in, woken with `Continue`.
            fleet.sign_in_wakes_owed().await;
            // A turn that went quiet is stuck by time passing, which no event says: published when it does.
            fleet.standing_checked().await;
            // His new words, sorted by a small model off this loop, and the asks whose pull request merged.
            fleet.messages_sorting().await;
            // His questions whose Job's turn ended, read for whether its reply answers them.
            fleet.questions_reading().await;
            fleet.asks_built_checked().await;
            // A stop nothing excuses, told once a minute after it: every live Job read at start and now and then.
            if stops_swept.is_none_or(|at| at.elapsed() >= crate::session_host::stopping::SWEEP) {
                stops_swept = Some(tokio::time::Instant::now());
                fleet.stops_swept().await;
            }
            fleet.stops_told().await;
            // A step a Job has stood on past its usual time, drawn amber and told once.
            if steps_read.is_none_or(|at| at.elapsed() >= crate::step_stalls::EVERY) {
                steps_read = Some(tokio::time::Instant::now());
                fleet.steps_stalled_told().await;
            }
            // A Ready to try card whose reminder came, back in its Job's thread.
            fleet.ready_cards_come_back().await;
            // A Job's ask an earlier Fleet held back, raised on its Needs you, and each note left filed as an ask.
            fleet.sources_handed().await;
            // What each live Job holds, claimed in its project's store, renewed and waited on.
            fleet.claims_kept().await;
            // A standing rule not yet told to a live Job, told once.
            fleet.standing_rules_told().await;
            // Who wrote the same file as whom, once the wait after a write is over.
            fleet.clashes_checked().await;
            // A catalog under a gone project or another project's repository, put right once per store before any seed.
            if !catalog_repaired {
                catalog_repaired = fleet.catalog_repaired().await;
            }
            // Armada's own catalog, kept once for a project whose repositories are Armada's alone and that holds no feature.
            fleet.projects_seeded().await;
            // Armada's glossary beside it, kept once for the same projects.
            fleet.glossaries_seeded().await;
            // The librarian, run by itself only where the owner set it to after merges or nightly.
            fleet.librarians_due().await;
            // The files each Job wrote, filed under the features that own them.
            fleet.feature_writes_filed().await;
            // A note on a screen no Job claimed in time, given to the Job that last wrote the screen's files.
            fleet.notes_given_away().await;
            // The clashes of every repository, pushed when the set moved.
            fleet.clashes_published().await;
            // What main's moves made stale in the test map, read again where that costs nothing.
            fleet.test_map_moves_fed();
            // The minute's calls to GitHub, logged once it is over.
            fleet.forge_calls_logged();
            // A Session that ended or handed on, distilled into the Logbook one at a time.
            fleet.logbook_distils_run();
            // The open lessons that are repository facts, moved into the Logbook once per store.
            fleet.logbook_backlog_run();
            // Near-duplicate entries folded together, a repository at most once a week.
            fleet.logbook_tidy_run();
        }
    })
}
