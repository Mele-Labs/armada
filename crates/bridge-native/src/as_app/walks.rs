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

/// A Job whose only wait is its plan: the band has no fold and opens no empty panel, and a press on it
/// opens the plan to review.
#[test]
fn needs_you_with_only_a_plan_opens_the_plan() {
    plays("needs-plan");
}

/// Two questions in Needs you, each one line that opens the review sheet on it, where a press or a number chooses and
/// Next holds an answer and Submit sends them.
#[test]
fn a_question_in_needs_you_is_one_line_and_the_sheet_answers_it() {
    plays("native-ways-buttons");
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

/// A sealed page's live graphs draw, and draw again as their feeds take rows.
#[test]
fn a_pages_live_graphs_draw_on_its_own_address() {
    plays("live-graphs");
}

/// The page-scripts walk, played, and what the mock wrote down for each error the kit posted from the page.
fn page_script_errors() -> Vec<String> {
    let out = super::app().args(["--walk", "native-page-scripts", "--check"]).output().expect("the app runs");
    let notes = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "the walk did not play: {}", notes.lines().last().unwrap_or_default());
    notes.lines().filter(|line| line.contains("a page's own script threw")).map(str::to_string).collect()
}

/// The same page's second inline script throws, and rejects a promise nothing catches, before the kit has loaded: the kit
/// posts both, and the mock, standing in for Fleet, writes down what it would tell the Job. The thrown error keeps its text
/// and its line, since the page has an origin of its own.
#[test]
fn a_pages_own_script_that_throws_is_posted_to_fleet() {
    let told = page_script_errors();
    let page = include_str!("../../fixtures/page-scripts.html");
    let line = page.lines().position(|line| line.starts_with(r#"document.getElementById("chart")"#)).expect("the fixture throws") + 1;
    let thrown = told.iter().find(|one| one.contains("TypeError") && one.contains("chart"));
    assert!(thrown.is_some_and(|one| one.contains(&format!(r#""line":{line},"#))), "the thrown error was not posted with line {line}: {told:?}");
    assert!(told.iter().any(|one| one.contains("Unhandled rejection: The feed was not read")), "no rejection was posted: {told:?}");
}

/// The seal reports the page's probe made, one a load: what it reached, what it found stored, and what it stored.
fn seals(told: &[String]) -> Vec<&str> {
    told.iter().filter_map(|one| one.split("Unhandled rejection: Seal: ").nth(1)).map(|rest| rest.split('"').next().unwrap_or_default()).collect()
}

/// The page's address of its own loosens nothing it reaches: from its own world its scheme, the web and a `data:` address are
/// refused, and a cookie is dropped, as on an opaque origin. Its store is in memory (`Native::load_sealed` asserts it).
#[test]
fn a_sealed_page_reaches_nothing_and_keeps_nothing() {
    let told = page_script_errors();
    let seals = seals(&told);
    assert!(!seals.is_empty(), "no seal report: {told:?}");
    for seal in seals {
        assert!(seal.starts_with("armada-page://"), "the page is not at an address of its own: {seal}");
        assert!(seal.contains(" own scheme refused, web refused, data refused, cookie dropped;"), "the page reached out: {seal}");
    }
}

/// The page opened again is a new load at a new address, and finds nothing the first load stored in any of the three.
#[test]
fn a_second_load_of_a_sealed_page_finds_nothing_the_first_stored() {
    let told = page_script_errors();
    let seals = seals(&told);
    assert!(seals.len() >= 2, "the page did not load twice: {told:?}");
    let hosts: std::collections::BTreeSet<&str> = seals.iter().filter_map(|seal| seal.split(' ').next()).collect();
    assert_eq!(hosts.len(), seals.len(), "a load shared an address with another: {seals:?}");
    for seal in seals {
        assert!(seal.ends_with("found localStorage empty, sessionStorage empty, indexedDB empty; wrote localStorage kept, sessionStorage kept, indexedDB opens"), "{seal}");
    }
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

