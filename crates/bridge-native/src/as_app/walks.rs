//! Walks played as the app plays them, headless (`--walk <name> --check`), each as its own process.

fn plays(walk: &str) {
    let out = super::app().args(["--walk", walk, "--check"]).output().expect("the app runs");
    assert!(out.status.success(), "the {walk} walk did not play: {}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or_default());
}

/// The message box walk sends a numbered list of two long items and checks, at two widths, that the
/// bubble is drawn inside the thread rather than running past its left edge.
#[test]
fn a_long_list_in_a_message_wraps_inside_the_thread_at_two_widths() {
    plays("job-view-composer");
}

/// The tour checks the sketch and the plan in the thread stand inside the box's edges, on a pane
/// narrower than the column, where the rows' padding once let a card reach almost to the pane's edge.
#[test]
fn a_card_in_the_thread_keeps_the_box_column() {
    plays("jobs-screens");
}

/// The walk card's tour, from the row in Needs you through the strip, the full-size view, Ask for changes and the Walks tab,
/// as Fleet plays it when he approves a walk built from a Job's branch.
#[test]
fn a_walk_built_from_a_branch_plays_from_its_row_to_skip() {
    plays("native-walk-builds");
}

/// A question the Job asks while a quiz round is open leaves the round on the question he was at, with his picks, and waits
/// behind it as a dot in the band.
#[test]
fn a_question_mid_quiz_leaves_the_round_where_he_was() {
    plays("quiz-keeps-its-place");
}

/// ⌘-click and ⌘ with a number pick more than one option on a one-pick question, and Other types in its own row.
#[test]
fn command_picks_add_options_to_a_quiz_question() {
    plays("quiz-multi-pick");
}

/// A score vote on the Needs you card: Pick on one take, a part of another kept, and Send.
#[test]
fn a_score_vote_picks_a_take_keeps_a_part_of_another_and_sends() {
    plays("score-takes");
}

/// A Job whose only wait is its plan: the band has no fold and opens no empty panel, and a press on it
/// opens the plan to review.
#[test]
fn needs_you_with_only_a_plan_opens_the_plan() {
    plays("needs-plan");
}

/// His retro items ticked, the bar at the pane's foot, Start one Job and what it started, and Resolve alone.
#[test]
fn retro_items_ticked_go_to_one_job() {
    plays("retro-one-job");
}

/// A Job on Air offers Pause and Snooze from its row's menu, and Snooze for an hour moves it from All Jobs to Snoozed.
#[test]
fn a_job_on_another_mac_pauses_and_snoozes_from_its_row() {
    plays("other-mac-quiet");
}

/// A sketch he dismissed, drawn again by the Job under the same title, asks again with Approve and Ask for changes.
#[test]
fn a_sketch_drawn_again_after_his_dismiss_asks_again() {
    plays("sketch-review-actions");
}

/// Two questions in Needs you, each one line that opens the review sheet on it, where a press or a number chooses and
/// Next holds an answer and Submit sends them.
#[test]
fn a_question_in_needs_you_is_one_line_and_the_sheet_answers_it() {
    plays("native-ways-buttons");
}

/// What the retro says the Job worked with: a suggestion under each row, ticked, talked over and handed to the Job, and
/// the part empty for a Job that touched nothing catalogued.
#[test]
fn retro_suggestions_ticked_go_to_the_job_that_did_the_work() {
    plays("retro-worked-with");
}

/// A started Job's question, the Job's own and a handoff stand on the Needs you card in one look, each titled by its question
/// with no card inside the card, and a number answers the started Job's under that Job.
#[test]
fn every_question_on_the_needs_you_card_has_one_look() {
    plays("needs-you-flat");
}

/// Switching between Jobs, a thread of six hundred items among them, with its scroll and its box's words
/// kept; the notes the walk emits carry each switch's time.
#[test]
fn switching_jobs_keeps_each_place() {
    plays("jobs-switching");
}

/// A value Fleet learned shows a Learned chip that takes the keys to its setting, and Fleet's line in a Job's thread
/// about how its work lands has a link that opens Settings on that project's How work lands.
#[test]
fn a_learned_value_and_the_thread_line_about_it_link_to_the_setting() {
    plays("native-learned-links");
}

/// The Fleet panel on Fleet's build report: Running, Waiting, Refresh and its sentence, Update to main, Keep.
#[test]
fn the_fleet_panel_says_what_runs_and_what_refresh_builds() {
    plays("build-switcher-live");
}

/// Offers for the preview stand under Waiting by their Job's title, and Refresh and Skip act on them.
#[test]
fn the_fleet_panel_names_each_offer_by_its_job() {
    plays("native-preview-offers");
}

/// Add a branch opens the branches on origin; a plus puts one above the search, and Swap follows.
#[test]
fn add_a_branch_opens_the_branches_on_origin() {
    plays("native-build-origin");
}

/// The Disk row at the panel's foot opens the section with its meter and floors.
#[test]
fn the_disk_row_opens_its_section() {
    plays("native-fleet-disk");
}

/// Two Jobs selected with ⇧↓ move into Storefront from the row's menu, and the Job's own menu takes one out to no project.
#[test]
fn two_selected_jobs_move_into_a_project_and_one_moves_out() {
    plays("native-move-job-to-project");
}

/// A project switch in the title bar closes the open Job for the Cockpit's home, and the floor draws the new project's plan.
#[test]
fn a_project_switch_closes_the_job_and_the_floor_follows_the_bar() {
    plays("cockpit-project-switch");
}

/// For you lists what waits on the Job's owner, what it is building and what is landing; the keys move over the rows,
/// Option Down moves a waiting row, Enter opens one and Backspace withdraws it.
#[test]
fn for_you_lists_three_sections_and_its_keys_move_open_and_withdraw_a_row() {
    plays("native-for-you");
}

/// The side chat: Side chat in the box's bar and ⌘J open the split, a question is answered with what the copy read, Tell the
/// Job marks it Told, Ask on selected words quotes them, ⌘W shuts the split and ⌘J brings every question back.
#[test]
fn the_side_chat_opens_asks_tells_and_comes_back_after_its_split_is_shut() {
    plays("native-side-chat");
}

/// A Job's page runs its own inline script, which reaches no handler of the kit's, no peer connection, and no press: its
/// click() and ⌘↵ on the kit's Rebase it start no Job, and the walk's own press on it does.
#[test]
fn a_pages_own_script_runs_and_cannot_press_for_him() {
    plays("native-page-scripts");
}

/// Explain on a quiz question, the Needs you card, takes, a walk's card and a started Job's question: each press opens a talk
/// with his ask and Explaining, and the mock Job's answer comes into it.
#[test]
fn explain_opens_a_talk_and_the_answer_comes_into_it() {
    plays("explain-button");
}

/// `--check` draws a walk the same each time it is played, so a replay against the pictures he approved
/// drifts only when the screen did: the merge strip pulses and tells the time, and its second play,
/// set against its first, reports no step drifted.
#[test]
fn a_walk_played_twice_draws_the_same_pictures() {
    let dir = std::env::temp_dir().join(format!("walk-twice-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (first, second, out) = (dir.join("first"), dir.join("second"), dir.join("out"));
    let walk = |shots: &std::path::Path, against: Option<&std::path::Path>| {
        let mut app = super::app();
        app.args(["--walk", "merge-strip-live", "--check", "--hold", "0", "--shots"]).arg(shots);
        if let Some(against) = against {
            app.arg("--against").arg(against).arg("--out").arg(&out);
        }
        app.output().expect("the app runs")
    };
    assert!(walk(&first, None).status.success(), "the first play did not reach its end");
    let again = walk(&second, Some(&first));
    let report: ipc::LookReport = ipc::decode("LookReport", &std::fs::read(out.join("report.json")).expect("the report is written")).expect("the report reads back");
    assert!(again.status.success() && !report.drifted, "the second play drew differently: {:?}", report.steps.iter().filter(|step| step.drifted).collect::<Vec<_>>());
    assert!(!report.steps.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}


/// @ in a Job's box lists the design catalogue and the project's artifacts; a component and a sketch picked are chips.
#[test]
fn at_lists_the_design_catalogue_and_the_projects_artifacts() {
    plays("native-at-design-artifacts");
}

/// A Job's Artifacts, Pull requests and Issues tabs in one layout: groups by their states, a chip on, the sort menu, Find
/// with words in it, a folded Closed opened, and a heading folded from the keys.
#[test]
fn the_side_pane_lists_play_through_their_three_tabs() {
    plays("side-pane-lists");
}

/// The New project sheet's walk, to the new Job's row in the list: the list keeps to the project the bar moved to, so the Job
/// the walk's Fleet starts must stand in that project.
#[test]
fn the_new_project_walk_plays_to_its_end() {
    plays("new-project");
}
