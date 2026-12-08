//! A hosted session's process, asserted on the rendering. **Nothing here starts
//! anything**, for `harness`'s reason.

use adapter_traits::{Environment, McpConfig};
use ipc::SessionMode;

use super::harness::value_after;
use crate::harness::HeadlessAgent;
use crate::hosted_session::{reads_only, HostedLaunch, HostedRefused, SESSION_RULES};
use crate::OperatorPrompt;
use crate::{init_commands, inside_a_subagent, sent_message, viewed_image, written_document, written_job_page};

const ID: &str = "7b1f3c52-9a40-4d27-8c1e-3f0d5a6b9e11";

fn environment() -> Environment {
    Environment::nothing()
        .and("PATH", "/usr/bin:/bin")
        .expect("a legal name")
        .and("HOME", "/Users/user")
        .expect("a legal name")
}

fn launching(resuming: bool, mode: SessionMode) -> HostedLaunch {
    HostedLaunch::at(
        "/repos/armada",
        ID,
        resuming,
        "s-7b1f3c52",
        Some("a-model"),
        Some("high"),
        mode,
        McpConfig::only_these("/var/armada/session-mcp.json").expect("an absolute path"),
        environment(),
        "http://127.0.0.1:4100/sessions/gate",
        vec![String::from("/var/armada/attachments/sessions/one")],
    )
    .expect("renders")
}

fn rendered(launch: &HostedLaunch) -> Vec<String> {
    HeadlessAgent::at("/usr/local/bin/agent")
        .render_hosted_session(launch)
        .expect("renders")
        .args()
        .to_vec()
}

#[test]
fn a_session_holds_what_the_person_holds_and_is_told_its_id_and_its_name() {
    let args = rendered(&launching(false, SessionMode::Auto));
    for withheld in [
        "--strict-mcp-config",
        "--setting-sources",
        "--tools",
        "--allowedTools",
        "--disallowedTools",
        "--restricted",
    ] {
        assert!(!args.iter().any(|arg| arg == withheld), "{withheld}");
    }
    assert_eq!(value_after(&args, "--session-id").as_deref(), Some(ID));
    assert!(!args.iter().any(|arg| arg == "--resume"));
    assert_eq!(value_after(&args, "--name").as_deref(), Some("s-7b1f3c52"));
    assert_eq!(value_after(&args, "--effort").as_deref(), Some("high"));
    assert_eq!(
        value_after(&args, "--add-dir").as_deref(),
        Some("/var/armada/attachments/sessions/one")
    );
    assert_eq!(
        value_after(&args, "--permission-prompt-tool").as_deref(),
        Some("mcp__armada-fleet__ask_the_person")
    );
}

#[test]
fn a_session_has_the_task_tools_so_its_build_ring_has_pieces() {
    let launch = HeadlessAgent::at("/usr/local/bin/agent")
        .render_hosted_session(&launching(false, SessionMode::Auto))
        .expect("renders");
    assert_eq!(
        launch.environment(),
        &crate::browser_shell::environment(
            environment()
                .and(crate::conversing::TASK_TOOLS, "1")
                .and_then(|env| env.and("CLAUDE_CODE_MCP_STARTUP_WAIT_MS", "0"))
                .and_then(|env| env.and("MCP_TIMEOUT", "120000"))
                .and_then(|env| env.and("CLAUDE_CODE_SUBAGENT_MODEL", "sonnet"))
                .expect("a legal name"),
            crate::browser_shell::found().as_deref(),
        )
        .expect("a legal name")
    );
}

/// Spike 34: the first turn waits only for the door, and a person's slow server still connects
/// behind it. The CLI's spelling is pinned here rather than read from the constants.
#[test]
fn a_session_starts_its_first_turn_without_waiting_on_a_slow_server() {
    let launch = HeadlessAgent::at("/usr/local/bin/agent")
        .render_hosted_session(&launching(false, SessionMode::Auto))
        .expect("renders");
    let vars = launch.environment().vars();
    for (name, value) in [("CLAUDE_CODE_MCP_STARTUP_WAIT_MS", "0"), ("MCP_TIMEOUT", "120000")] {
        assert!(vars.iter().any(|(n, v)| n == name && v == value), "{name}={value} in {vars:?}");
    }
}

/// A Job gets the mod whether or not the person installed it into their CLI: the process is pointed at
/// Fleet's copy, once, on a fresh launch and a resumed one alike.
#[test]
fn a_launch_that_loads_the_mod_passes_its_folder_to_the_cli_once() {
    for resuming in [false, true] {
        let launch = launching(resuming, SessionMode::Auto).loading_mod("/var/armada/mod/armada").expect("absolute");
        let args = rendered(&launch);
        assert_eq!(args.iter().filter(|arg| *arg == "--plugin-dir").count(), 1, "resuming: {resuming}: {args:?}");
        assert_eq!(value_after(&args, "--plugin-dir").as_deref(), Some("/var/armada/mod/armada"));
    }
}

#[test]
fn a_launch_that_was_not_given_the_mod_passes_no_plugin_folder() {
    let args = rendered(&launching(false, SessionMode::Auto));
    assert!(!args.iter().any(|arg| arg == "--plugin-dir"), "{args:?}");
}

#[test]
fn a_relative_mod_folder_is_refused_before_it_starts() {
    let refused = launching(false, SessionMode::Auto).loading_mod("mod/armada").err();
    assert_eq!(refused, Some(HostedRefused::PluginNotAbsolute { given: String::from("mod/armada") }));
}

#[test]
fn the_next_process_resumes_by_the_same_id() {
    let args = rendered(&launching(true, SessionMode::Auto));
    assert_eq!(value_after(&args, "--resume").as_deref(), Some(ID));
    assert!(!args.iter().any(|arg| arg == "--session-id"));
}

const OLD: &str = "2c9e41d8-5b73-4f06-a1d2-8e7c0b3f9a64";
const NOTE: &str = "This session is a fork of an older one.";

#[test]
fn a_fork_starts_from_the_old_conversation_under_its_own_id() {
    let args = rendered(&launching(false, SessionMode::Auto).forking(OLD, NOTE).expect("portable"));
    assert_eq!(value_after(&args, "--resume").as_deref(), Some(OLD));
    assert!(args.iter().any(|arg| arg == "--fork-session"));
    assert_eq!(value_after(&args, "--session-id").as_deref(), Some(ID));
}

#[test]
fn a_fork_that_has_run_resumes_itself_and_not_the_one_it_came_from() {
    let args = rendered(&launching(true, SessionMode::Auto).forking(OLD, NOTE).expect("portable"));
    assert_eq!(value_after(&args, "--resume").as_deref(), Some(ID));
    assert!(!args.iter().any(|arg| arg == "--fork-session"));
    assert!(!args.iter().any(|arg| arg == "--session-id"));
}

#[test]
fn every_process_of_a_fork_is_told_it_is_one() {
    for resuming in [false, true] {
        let args = rendered(&launching(resuming, SessionMode::Auto).forking(OLD, NOTE).expect("portable"));
        assert_eq!(appended(&args), format!("{}\n\n{}\n\n{NOTE}", rules(), naming()), "resuming: {resuming}");
    }
}

/// The rules as they are appended: trimmed, so a note follows after one blank line.
fn rules() -> &'static str {
    SESSION_RULES.trim()
}

/// The one appended system prompt, asserting there is exactly one.
fn appended(args: &[String]) -> String {
    assert_eq!(args.iter().filter(|arg| *arg == "--append-system-prompt").count(), 1);
    value_after(args, "--append-system-prompt").expect("appended")
}

/// What a Job is told of its own id: Fleet's words, so a Claude Code that passes the mod's prompt
/// hooks over (an organization's) still has it.
fn naming() -> String {
    format!("Your Armada job id is {ID}. `armada job` passes it itself, and where an act takes a `session_id`, this is it.")
}

/// Armada's rules ride every launch, plain, noted, forked or resuming, and with the Job's id are
/// the whole of a plain one.
#[test]
fn every_launch_carries_the_session_rules_once() {
    for resuming in [false, true] {
        let plain = rendered(&launching(resuming, SessionMode::Auto));
        assert_eq!(appended(&plain), format!("{}\n\n{}", rules(), naming()), "resuming: {resuming}");
        let noted = rendered(&launching(resuming, SessionMode::Auto).noting("You inherit a hand-over."));
        assert_eq!(appended(&noted).matches(rules()).count(), 1, "resuming: {resuming}");
        let forked = rendered(&launching(resuming, SessionMode::Auto).forking(OLD, NOTE).expect("portable"));
        assert_eq!(appended(&forked).matches(rules()).count(), 1, "resuming: {resuming}");
    }
}

/// The id is Fleet's own start argument, so it is told once to every kind of launch and comes
/// before a note, which adds to it.
#[test]
fn every_launch_tells_the_job_its_id_once_after_the_rules() {
    for resuming in [false, true] {
        let noted = appended(&rendered(&launching(resuming, SessionMode::Auto).noting("You inherit a hand-over.")));
        assert_eq!(noted.matches(&naming()).count(), 1, "resuming: {resuming}");
        let rules_end = noted.find(rules()).expect("the rules") + rules().len();
        assert!(noted[rules_end..].starts_with(&format!("\n\n{}\n\nYou inherit a hand-over.", naming())), "resuming: {resuming}");
        let forked = appended(&rendered(&launching(resuming, SessionMode::Auto).forking(OLD, NOTE).expect("portable")));
        assert_eq!(forked.matches(&naming()).count(), 1, "resuming: {resuming}");
    }
}

/// **The Operator is not a Job**: it is told its own rules and no Job's id, and it runs with the
/// mod's Operator style, so the person's style, the `Armada` one among them, never reaches it.
#[test]
fn the_operator_is_told_no_job_id_and_runs_with_its_own_style() {
    let operator = rendered(&launching(false, SessionMode::Auto).as_operator(OperatorPrompt::default()));
    let told = appended(&operator);
    assert!(told.contains("You are the first mate of one project"), "{told}");
    assert!(!told.contains("job id"), "{told}");
    assert!(!told.contains(rules()), "{told}");
    let settings = value_after(&operator, "--settings").expect("settings");
    assert!(settings.contains("\"outputStyle\":\"armada:Operator\""), "{settings}");
    let job = value_after(&rendered(&launching(false, SessionMode::Auto)), "--settings").expect("settings");
    assert!(!job.contains("outputStyle"), "a Job keeps the person's own style: {job}");
}

/// The Operator is told every story kind from `story_kinds.toml`, as the sheet offers them, so it can name one on a
/// start; its rules keep no copy, and no placeholder is left in what it is told.
#[test]
fn the_operator_is_told_every_story_kind_from_the_file() {
    let told = appended(&rendered(&launching(false, SessionMode::Auto).as_operator(OperatorPrompt::default())));
    assert!(!told.contains("{story_kinds}"), "{told}");
    assert!(told.contains("`kind` on `start_another_job`"), "{told}");
    for kind in ipc::story_kinds::story_kinds() {
        assert!(told.contains(&format!("- `{}`, {}, \"{} …\": {}", kind.id, kind.name, kind.opening, kind.starts)), "{} is told: {told}", kind.id);
    }
    assert!(!crate::hosted_session::OPERATOR_RULES.contains("design_plan"), "the rules name no kind's workflow themselves");
}

/// The first mate's rules name the acts Fleet's door offers it, hold its two hard lines, and give it no merge.
#[test]
fn the_first_mates_rules_name_its_acts_and_its_hard_lines() {
    let told = crate::hosted_session::operator_rules();
    for act in ["list_jobs", "tell_session", "wait_on_job", "clear_wait", "pause_session", "resume_session", "stop_session", "prioritise_session", "set_hold", "list_holds", "lift_hold", "list_first_mate_acts", "set_reminder", "list_reminders", "drop_reminder", "start_another_job", "settle_start", "list_held_starts", "get_vitals", "file_ask", "settle_note", "list_notes", "write_brings_example", "set_errand", "list_errands", "end_errand", "propose_draft", "join_talk", "read_item", "start_lead"] {
        assert!(told.contains(&format!("`{act}`")), "`{act}` is named: {told}");
    }
    assert!(told.contains("you act only on your own project's Jobs, and you cannot change your own contract"), "{told}");
    assert!(told.contains("you never merge"), "{told}");
    assert!(told.contains("Never poll, loop or sleep"), "it wakes only on events: {told}");
    for gone in ["raise_card", "merge_pull_request", "enable_auto_merge", "Operator"] {
        assert!(!told.contains(gone), "{gone}: {told}");
    }
}

/// **Every body the first mate's rules show is one Fleet reads**, decoded into the act's own type, so a rename on the wire
/// fails here and not in its calls. It got these wrong nine times: `item` for `item_id`, an outcome as a word, `after` as a
/// string and a start with no repository.
#[test]
fn every_body_the_first_mates_rules_show_is_one_fleet_reads() {
    let told = crate::hosted_session::operator_rules();
    let shapes = told.split("\n\n").find(|block| block.starts_with("Call shapes.")).expect("a call shapes paragraph");
    let mut read = Vec::new();
    for span in shapes.split('`').skip(1).step_by(2) {
        let bytes = span.as_bytes();
        let decoded = match span {
            _ if span.starts_with(r#"{"commands""#) => ipc::decode::<ipc::StartedCommands>("commands", bytes).map(drop),
            _ if span.starts_with(r#"{"outcome""#) => ipc::decode::<ipc::SettleStart>("a settle", bytes).map(drop),
            _ if span.starts_with(r#"{"kind""#) => ipc::decode::<ipc::StartOutcome>("an outcome", bytes).map(drop),
            _ if span.starts_with(r#"{"manifest_id""#) => ipc::decode::<ipc::StartAnotherSessions>("a start", bytes).map(drop),
            _ if span.starts_with(r#"{"session_id""#) => ipc::decode::<ipc::ReadItem>("a reading", bytes).map(drop),
            _ if span.starts_with(r#"{"items""#) => ipc::decode::<ipc::SetWaitingFor>("a waiting list", bytes).map(drop),
            _ if span.starts_with(r#""after": "#) => ipc::decode::<ipc::StartAfter>("a wait", span["\"after\": ".len()..].as_bytes()).map(drop),
            _ => continue,
        };
        decoded.unwrap_or_else(|why| panic!("{span} does not read: {why:?}"));
        read.push(span);
    }
    assert!(read.len() >= 9, "{read:?}");
    for act in ["`command_started_jobs`", "\"act\": \"pass_up\", \"item_id\"", "`settle_start`", "`start_another_job`", "`read_item`", "`waiting_for`", "`report_bug`"] {
        assert!(shapes.contains(act), "{act}: {shapes}");
    }
}

/// A first mate's brief carries his words, the goal, findings with a path and line, what is ruled out, how the Job proves
/// it works and the Jobs checked for overlap.
#[test]
fn the_first_mates_rules_say_what_a_brief_carries() {
    let told = crate::hosted_session::operator_rules();
    let briefing = told.split("\n\n").find(|block| block.starts_with("Briefing a Job.")).expect("a briefing paragraph");
    for named in ["Quote his words", "goal", "path and line", "ruled out", "proves it works", "overlap", "`list_jobs`", "`orchestrate-milestone`"] {
        assert!(briefing.contains(named), "{named}: {briefing}");
    }
}

/// The first mate's rules say to pass its project's id as `:project`, never the project's name: a name is refused as another project.
#[test]
fn the_first_mates_rules_say_to_pass_its_projects_id_and_not_its_name() {
    let told = crate::hosted_session::operator_rules();
    assert!(told.contains("`/projects/project/:project/first_mate/errands`"), "a path with `:project` is named: {told}");
    assert!(told.contains("Pass your project's id from your start note as `:project`, never its name"), "{told}");
}

/// The first mate asks with a `waiting_for` item and ends its turn, so his box reaches it: AskUserQuestion parks the turn.
#[test]
fn the_first_mates_rules_say_to_ask_with_a_waiting_item_and_to_answer_his_box_under_the_item() {
    let told = crate::hosted_session::operator_rules();
    let asking = told.split("\n\n").find(|block| block.starts_with("Asking him.")).expect("an asking paragraph");
    for named in ["`waiting_for` item with options", "your pick first", "one question each", "end your turn", "Never use AskUserQuestion", "`join_talk`", "raise the item again"] {
        assert!(asking.contains(named), "{named} in the asking paragraph: {asking}");
    }
}

/// The Operator's style is the mod's file of that name, so a rename of either fails here.
#[test]
fn the_operator_style_is_the_mods() {
    let style = include_str!("../../../../plugins/armada/output-styles/operator.md");
    let (plugin, name) = crate::hosted_session::OPERATOR_STYLE.split_once(':').expect("a plugin's style");
    assert_eq!(plugin, "armada");
    assert!(style.contains(&format!("\nname: {name}\n")), "{style}");
    for job_only in ["all_done", "waiting_for", "Needs you"] {
        assert!(!style.contains(job_only), "{job_only} is a Job's");
    }
}

/// The rules name the tools Fleet's door offers, so a rename there fails here.
#[test]
fn the_rules_name_the_tools_that_surface_a_need() {
    for named in ["waiting_for", "all_done", "TaskCreate", "TaskUpdate", "AskUserQuestion", "record_plan"] {
        assert!(rules().contains(named), "{named}");
    }
    assert!(!rules().contains("finish_up"), "one act finishes a Job, so no step calls finish_up first");
}

/// Each request re-sends the whole context, so the rules ask for fewer, wider turns.
#[test]
fn the_rules_ask_for_parallel_calls_and_no_turn_for_a_fleet_act_alone() {
    let progress = rules().split("\n\n").find(|block| block.starts_with("Progress.")).expect("a progress paragraph");
    for named in ["independent reads and searches as parallel calls in one turn", "in a turn with other work, never alone"] {
        assert!(progress.contains(named), "{named} in the progress paragraph");
    }
}

/// Fleet runs judges itself, so a plan's group is never given the `judge` subagent: the rules say so, in the planning paragraph.
#[test]
fn the_rules_say_no_group_names_a_judge() {
    let planning = rules().split("\n\n").find(|block| block.starts_with("Planning.")).expect("a planning paragraph");
    assert!(planning.contains("A group's subagent is the type that does its work, and Fleet runs judges itself, so no group names one."));
}

/// A plan reaches the person plain: a headline in his words, a line of what he will see change, a line
/// per group of what it gives him, and a plan he said he is not ready for is not recorded.
#[test]
fn the_rules_ask_for_a_plain_headline_and_a_gives_line_and_no_plan_until_he_asks() {
    let planning = rules().split("\n\n").find(|block| block.starts_with("Planning.")).expect("a planning paragraph");
    assert!(planning.contains("a `headline`, one sentence of at most 90 characters in the person's own words saying what he gets, with no file names or types"));
    assert!(planning.contains("a `you_see`, one line of at most 120 characters saying what he will see change"));
    assert!(planning.contains("a `gives` line"));
    assert!(planning.contains("If he says he is not ready for a plan, keep talking and record no plan until he asks for one."));
}

/// Fleet asks some questions itself, how the work is delivered among them, so a session that put
/// every decision on `waiting_for` would show the person the same question twice.
#[test]
fn the_rules_say_a_question_fleet_asks_is_not_asked_again() {
    let needs = rules().split("\n\n").find(|block| block.starts_with("Needs.")).expect("a needs paragraph");
    assert!(needs.contains("A question Fleet puts to the person itself, such as how the work is delivered, is already in Bridge: never ask it again."));
}

/// A follow-up the session keeps for itself is deferred through the call, not as a sentence closing
/// its reply, and settled with the call Fleet already holds `all_done` on.
#[test]
fn the_rules_say_a_followup_is_deferred_through_the_call() {
    let progress = rules().split("\n\n").find(|block| block.starts_with("Progress.")).expect("a progress paragraph");
    for named in ["`defer_later`", "`settle_later`"] {
        assert!(progress.contains(named), "{named}");
    }
}

/// A session in any repository is told where its subagents come from, in order, and which model
/// each kind of work runs on, so a lookup never runs on the session's own model.
#[test]
fn the_rules_say_which_subagent_and_which_model() {
    let subagents = rules().split("\n\n").find(|block| block.starts_with("Subagents.")).expect("a subagents paragraph");
    for named in ["`.claude/agents/`", "`armada:`", "built-in", "`model`", "`haiku`", "`sonnet`", "`opus`", "Fleet's default"] {
        assert!(subagents.contains(named), "{named}");
    }
}

/// A watch is what a session starts to follow a deploy, and is a wait it holds without a `waiting_for`
/// item, so the rules name the call and the ending that a live one forbids.
#[test]
fn the_rules_say_to_start_a_watch_and_that_a_live_one_is_a_wait() {
    let watching = rules().split("\n\n").find(|block| block.starts_with("Watching.")).expect("a watching paragraph");
    for named in ["`start_watch`", "`weigh_watch`", "pull request's own checks", "set aside"] {
        assert!(watching.contains(named), "{named}");
    }
    let finishing = rules().split("\n\n").find(|block| block.starts_with("Finishing.")).expect("a finishing paragraph");
    assert!(finishing.contains("A live watch is a wait as an open pull request is: do not call `all_done` while one runs, add no `waiting_for` item for it"));
}

/// Fleet takes a merge wait off Needs you, so the rules must not tell an agent to state one: the
/// two contradicted, and an agent that followed the rules put the pull request on his list.
#[test]
fn the_rules_never_put_an_open_pull_requests_wait_in_waiting_for() {
    let finishing = rules().split("\n\n").find(|block| block.starts_with("Finishing.")).expect("a finishing paragraph");
    assert!(finishing.contains("never put a wait on it in `waiting_for`: Fleet refuses such an item"));
    assert!(!rules().contains("name the wait in `waiting_for`"));
}

/// Fleet refuses an item asking him to try the Job's own change, which the Ready to try card asks: the
/// rules say so, since a sentence asking agents to remember it went unread and the card was asked twice.
#[test]
fn the_rules_say_fleet_refuses_an_item_asking_him_to_try_the_jobs_own_change() {
    let needs = rules().split("\n\n").find(|block| block.starts_with("Needs.")).expect("a needs paragraph");
    assert!(needs.contains("Fleet refuses an item that asks him to try, look at or approve your own pull request or offered branch: call `offer_preview`"));
    assert!(!rules().contains("raise no item of your own to ask what that card asks"));
}

/// A hosted session is told to dispute a Fleet notice it finds wrong through the call, not only in
/// its reply, since the call is what starts the review, and to report a bug too when the notice is wrong for any job.
#[test]
fn the_rules_say_a_wrong_fleet_notice_is_disputed_through_the_call() {
    let fleet = rules().split("\n\n").find(|block| block.starts_with(HOSTED_ONLY)).expect("a Fleet paragraph");
    for named in ["`dispute_fleet`", "`why`", "`notice_words`", "`report_bug`", "any job in that state"] {
        assert!(fleet.contains(named), "{named}");
    }
}

/// A job is told when Armada's own fault is for `report_bug`, what to send with it, that a wrong
/// Fleet notice and a fault in the repository are not, and that it then files it in beads for the Cleanup
/// Job rather than asking the person who fixes it (4 Dec: Jobs asked him about the same faults again and again).
#[test]
fn the_rules_say_when_to_call_report_bug_and_with_what() {
    let bugs = rules().split("\n\n").find(|block| block.starts_with("Bugs in Armada.")).expect("a paragraph on bugs in Armada");
    for named in ["`report_bug`", "`title`", "`what`", "`steps`", "`errors`", "`logs`", "`dispute_fleet`", "posted nowhere", "never ask the person who fixes it", "`bd search`", "turn on a Cleanup Job"] {
        assert!(bugs.contains(named), "{named}");
    }
}

/// A job is told when to call `raise_conflict` and `ask_held`, with what, and that his answer comes in the thread.
#[test]
fn the_rules_say_when_to_call_raise_conflict_and_ask_held() {
    let asking = rules().split("\n\n").find(|block| block.starts_with("Asking about another Job.")).expect("a paragraph on asking about another Job");
    for named in ["`raise_conflict`", "`with`", "`files`", "`wire`", "`mine`", "`theirs`", "`breaks`", "`ask_held`", "`withdraw_held`", "`pull`", "`branch`", "stand on your Needs you", "his answer comes in your thread"] {
        assert!(asking.contains(named), "{named}");
    }
}

/// The paragraph only a hosted session is given: a dispute is tied to a row of the thread, and a
/// terminal job's thread is not Fleet's, so `dispute_fleet` refuses one.
const HOSTED_ONLY: &str = "Fleet's notices.";

/// The mod's `Armada` output style repeats the rules by hand, so a drift between the two fails
/// here. The rules' opening paragraph addresses a hosted session and the style has its own, and
/// the paragraph on Fleet's notices is a hosted session's alone. The one on bugs in Armada is the style's too,
/// since a terminal job may call `report_bug`.
#[test]
fn the_output_style_carries_the_rules_verbatim() {
    let style = include_str!("../../../../plugins/armada/output-styles/armada.md");
    let blocks: Vec<&str> = rules().split("\n\n").skip(1).filter(|block| !block.starts_with(HOSTED_ONLY)).collect();
    assert_eq!(blocks.len(), 12, "tools, needs, drafts, progress, planning, subagents, showing, watching, finishing, bugs, the feature library, asking about another Job");
    for block in blocks {
        assert!(style.contains(block), "the style has drifted from: {block}");
    }
}

/// A hosted session's start note names only its id, and an account whose Claude Code skips the
/// mod's hooks gets no note at all, so how to show the person a page, a sketch or a file, and
/// what a reviewer's comment and `finish_up` bring, ride on the rules.
#[test]
fn the_rules_carry_what_the_start_note_told_a_hosted_session() {
    let showing = rules().split("\n\n").find(|block| block.starts_with("Showing.")).expect("a showing paragraph");
    for named in ["`show_window`", "`brief`", "`variations`", "`steps`", "`origins`", "`sign_in`", "never run `open`", "`withdraw_window`", "`withdraw_sketch`", "`ask_in_window`", "`show_sketch`", "never ASCII art", "`show_file`", "fenced block tagged `bash`"] {
        assert!(showing.contains(named), "{named} in the showing paragraph");
    }
    let finishing = rules().split("\n\n").find(|block| block.starts_with("Finishing.")).expect("a finishing paragraph");
    for named in ["every comment", "never reply on the forge", "call `all_done` with a `summary`"] {
        assert!(finishing.contains(named), "{named} in the finishing paragraph");
    }
}

/// The rules teach `armada job` first: every act is one shell command, the list and the help are
/// the CLI's own, `dispatch` is named, and the MCP tools are the stated alternative. The harness's
/// task tools are not acts, so they keep the one `ToolSearch` line that loads them.
#[test]
fn the_rules_teach_armada_job_and_keep_the_one_line_that_loads_the_task_tools() {
    let tools = rules().split("\n\n").find(|block| block.starts_with("Tools.")).expect("a tools paragraph");
    for named in ["`armada job <act>`", "`armada job`", "`armada job <act> --help`", "`armada job status`", "armada job dispatch repo=", "-` with the body on stdin"] {
        assert!(tools.contains(named), "{named} in the tools paragraph");
    }
    let prefix = format!("mcp__{}__", ipc::door::SERVER);
    assert!(tools.contains(&format!("`{prefix}<act>`")), "the MCP tools are named as the alternative");
    let line = tools.split('`').find(|quoted| quoted.starts_with("select:")).expect("a select: line in backticks");
    assert_eq!(line, "select:TaskCreate,TaskUpdate", "only the harness's own tools are loaded by search");
}

/// A note is appended to every process of its Session after the rules, and a blank one is
/// none at all.
#[test]
fn a_note_is_appended_to_every_process_of_its_session() {
    let note = "You inherit the logbook of repository armada.";
    for resuming in [false, true] {
        let args = rendered(&launching(resuming, SessionMode::Auto).noting(note));
        assert_eq!(appended(&args), format!("{}\n\n{}\n\n{note}", rules(), naming()), "resuming: {resuming}");
    }
    let blank = rendered(&launching(false, SessionMode::Auto).noting("  \n "));
    assert_eq!(appended(&blank), format!("{}\n\n{}", rules(), naming()));
}

/// A fork of a Session that has a note is told both, in one argument and not two, which the CLI
/// would read as the last of them.
#[test]
fn a_note_and_a_forks_note_are_one_appended_prompt() {
    let launch = launching(false, SessionMode::Auto)
        .forking(OLD, NOTE)
        .expect("portable")
        .noting("You inherit a hand-over.");
    let args = rendered(&launch);
    assert_eq!(appended(&args), format!("{}\n\n{}\n\nYou inherit a hand-over.\n\n{NOTE}", rules(), naming()));
}

#[test]
fn a_fork_with_no_note_is_refused_before_it_starts() {
    for note in ["", "  \n"] {
        assert_eq!(launching(false, SessionMode::Auto).forking(OLD, note), Err(HostedRefused::ForkNotTold));
    }
}

const LINE: &str = "7d0a52c4-91be-4f3a-8c26-0b5e1f47a9d3";

#[test]
fn a_fork_at_a_message_ends_the_copy_at_that_line() {
    let launch = launching(false, SessionMode::Auto).forking(OLD, NOTE).expect("portable").cut_at(LINE).expect("portable");
    let args = rendered(&launch);
    assert_eq!(value_after(&args, "--resume-session-at").as_deref(), Some(LINE));
    assert_eq!(value_after(&args, "--resume").as_deref(), Some(OLD));
    assert!(args.iter().any(|arg| arg == "--fork-session"));
}

#[test]
fn a_fork_that_has_run_is_not_cut_again() {
    let launch = launching(true, SessionMode::Auto).forking(OLD, NOTE).expect("portable").cut_at(LINE).expect("portable");
    assert!(!rendered(&launch).iter().any(|arg| arg == "--resume-session-at"));
}

#[test]
fn a_cut_that_would_be_read_as_a_flag_is_refused() {
    assert!(launching(false, SessionMode::Auto).forking(OLD, NOTE).expect("portable").cut_at("--dangerous").is_err());
}

#[test]
fn a_fork_of_something_that_would_be_read_as_a_flag_is_refused() {
    assert!(launching(false, SessionMode::Auto).forking("--dangerous", NOTE).is_err());
}

/// A model switched off stays off because the CLI is told: a process and its subagents are held
/// to the list, and a launch with none names no limit rather than an empty one.
#[test]
fn a_process_limited_to_the_models_on_says_so_in_its_settings() {
    let models = [String::from("a-model"), String::from("another-model")];
    let args = rendered(&launching(false, SessionMode::Auto).limited_to(&models));
    let settings = value_after(&args, "--settings").expect("settings");
    assert!(settings.contains(r#""availableModels":["a-model","another-model"]"#), "{settings}");
    assert!(settings.contains(r#""enforceAvailableModels":true"#), "{settings}");

    let args = rendered(&launching(false, SessionMode::Auto));
    let settings = value_after(&args, "--settings").expect("settings");
    assert!(!settings.contains("availableModels"), "{settings}");
}

#[test]
fn another_sessions_message_is_accepted_and_the_first_write_is_held_by_a_hook() {
    let args = rendered(&launching(false, SessionMode::Auto));
    let settings = value_after(&args, "--settings").expect("settings");
    assert!(
        settings.contains(r#""crossSessionInbound":"accept""#),
        "{settings}"
    );
    assert!(
        settings.contains(r#""matcher":"*""#),
        "{settings}"
    );
    assert!(
        settings.contains("http://127.0.0.1:4100/sessions/gate"),
        "{settings}"
    );
}

#[test]
fn auto_and_ask_are_the_default_mode_because_auto_is_not_reachable_for_a_spawned_session() {
    for (mode, spelled) in [
        (SessionMode::Auto, "default"),
        (SessionMode::Ask, "default"),
        (SessionMode::AcceptEdits, "acceptEdits"),
        (SessionMode::Plan, "plan"),
    ] {
        let args = rendered(&launching(false, mode));
        assert_eq!(
            value_after(&args, "--permission-mode").as_deref(),
            Some(spelled)
        );
    }
}

#[test]
fn what_would_be_read_as_a_flag_or_a_relative_path_is_refused() {
    let with = |directory: &str, session: &str, effort: &str| {
        HostedLaunch::at(
            directory,
            session,
            false,
            "s-1",
            None,
            Some(effort),
            SessionMode::Auto,
            McpConfig::only_these("/var/armada/session-mcp.json").expect("an absolute path"),
            environment(),
            "http://127.0.0.1:4100/sessions/gate",
            Vec::new(),
        )
    };
    assert!(matches!(
        with("repos", ID, "high"),
        Err(HostedRefused::DirectoryNotAbsolute { .. })
    ));
    assert!(matches!(
        with("/repos", "--resume", "high"),
        Err(HostedRefused::SessionNotPortable { .. })
    ));
    assert!(matches!(
        with("/repos", ID, "-x"),
        Err(HostedRefused::EffortNotPortable { .. })
    ));
}

#[test]
fn a_shell_line_is_a_read_only_where_every_part_of_it_is_and_nothing_redirects() {
    for read in [
        "git status",
        "git log --oneline | head -5",
        "ls -la && pwd",
        "grep -rn foo crates",
        "git branch --show-current",
        "gh pr view 12",
        "armada worktree --status",
    ] {
        assert!(reads_only(read), "{read}");
    }
    for write in [
        "cargo build",
        "echo hi > file",
        "git checkout main",
        "git branch topic",
        "rm -rf target",
        "ls; touch x",
        "cat $(touch x)",
        "find . -delete",
        "npm install",
        "armada worktree release /repo/.armada/slots/slot-5",
        "armada worktree --status && armada worktree release",
    ] {
        assert!(!reads_only(write), "{write}");
    }
}

#[test]
fn another_sessions_slot_is_read_like_any_directory() {
    for read in [
        "git -C /repo/.armada/slots/slot-9 status",
        "git -C /repo/.armada/slots/slot-9 log --oneline -5",
        "ls /repo/.armada/slots/slot-9/crates",
        "cd /repo/.armada/slots/slot-9 && git status",
    ] {
        assert!(reads_only(read), "{read}");
    }
    assert!(!reads_only("git -C /repo/.armada/slots/slot-9 checkout main"));
}

#[test]
fn a_redirect_to_nowhere_and_quoted_shell_marks_do_not_make_a_line_a_write() {
    for read in [
        r#"armada worktree --status 2>&1 | grep -E "slot-1 |07541e89""#,
        "git log 2>&1 | head",
        "gh pr view 2250 --json state 2>/dev/null",
        r#"grep -E "a|b" file"#,
        r#"echo "x; y""#,
        "armada worktree --status 2>&1",
        "cd /tmp && git -C /x log >/dev/null 2>&1",
        "git status &>/dev/null",
        "git log 1>&2",
        "git log >&2 | head",
        r#"echo 'a & b' \; pwd"#,
        r#"echo "2>&1""#,
        r#"grep -n "a -> b" file"#,
        "grep -rn 'Vec<String> =>' crates",
        r#"cd /repo && grep -rn "Ran: \|\`Ran" apps --include='*.ts' | grep -v mock | head"#,
        "rg '`[a-z]+`' docs",
        "grep -n '$(' scripts/preview",
    ] {
        assert!(reads_only(read), "{read}");
    }
    for write in [
        "echo hi > file",
        "echo hi >> file",
        "git log > out.txt",
        "cat a 2>&1 > out",
        "git log >/dev/null2",
        "git log 2>/dev/nullx",
        r#"echo "$(rm -rf x)""#,
        r#"grep "`rm x`" file"#,
        "echo a>b",
        "cat `touch x`",
        "grep \"a\" f | tee out",
        "grep \"a f",
        "echo 'a f",
        "armada worktree release /x",
        "git commit -m \"x\"",
        "gh pr create",
        "sed -i s/a/b/ f",
        "git log 2>&1 | rm x",
        "git log \"a|b\" ; rm x",
    ] {
        assert!(!reads_only(write), "{write}");
    }
}

/// The three lines a Side Job's agent ran to answer a question on 13 Nov 2026, each leasing a
/// slot and moving the Job in the middle of its answer.
#[test]
fn a_loop_a_substitution_that_reads_and_a_sed_of_several_ranges_are_reads() {
    for read in [
        r#"cd /repo && ls .github/workflows && for f in .github/workflows/*.yml; do echo "== $f"; grep -nE '^(name:|on:)' "$f" | head -120; done"#,
        "cd /repo && git show HEAD:docs/practices/ci.md | sed -n '168,180p;228,240p;269,275p'",
        "cd /repo && f=$(git grep -l 'pub fn reads_only' -- crates/adapters) && echo $f && grep -n 'pub fn reads_only' -A60 $f | head -90",
        r#"echo "$(git rev-parse HEAD)""#,
        "echo `git rev-parse HEAD`",
        "n=$(git log --oneline | wc -l)",
        "echo $(echo $(pwd))",
        "if git diff --quiet; then echo clean; else echo dirty; fi",
        "while true; do git status; done",
    ] {
        assert!(reads_only(read), "{read}");
    }
    for write in [
        "for f in *.txt; do rm $f; done",
        "x=$(git commit -m y)",
        "echo $(echo $(touch x))",
        r#"echo "$(git log)" > out"#,
        "if true; then touch x; fi",
        "while true; do git push; done",
        "sed -n '1p;w out' f",
        "sed -n '1,5p;s/a/b/' f",
        "echo $(git log",
        "cat `git log",
    ] {
        assert!(!reads_only(write), "{write}");
    }
}

#[test]
fn a_line_that_only_looks_elsewhere_or_asks_the_forge_is_still_a_read() {
    for read in [
        "cd /repo/.armada/slots/slot-3 && git log --oneline | head",
        "git -C /repo/.armada/slots/slot-3 status",
        "git --no-pager -C /repo log -5",
        "git merge-base origin/main HEAD",
        "git remote -v",
        "git worktree list",
        "git -C /repo worktree list --porcelain | head -20",
        "git stash list",
        "git tag --list 'v*'",
        "git config --get remote.origin.url",
        "git for-each-ref --format=x refs/heads",
        "git ls-tree -r HEAD",
        "git rev-parse --abbrev-ref HEAD",
        "gh issue view 2239",
        "gh issue list --state open",
        "gh pr checks 2234",
        "gh run list --limit 3",
        "gh api repos/Mele-Labs/armada/pulls/2234",
        "gh api -X GET repos/Mele-Labs/armada/pulls --jq '.[].number'",
        "gh api --paginate repos/Mele-Labs/armada/issues",
        "sed -n 250,420p crates/fleet/src/session_host/hearing.rs",
        "sed -n '10,40p' file | head",
        "sed -n '$p' file",
        "ls",
        "git log",
    ] {
        assert!(reads_only(read), "{read}");
    }
    for write in [
        "git commit -m x",
        "git push origin topic",
        "git -C /repo commit -m x",
        "git -C /repo push",
        "git -C",
        "git remote add origin x",
        "git worktree add ../x topic",
        "git worktree remove /repo/.armada/slots/slot-3",
        "git stash pop",
        "git tag v1",
        "git config user.name x",
        "git merge topic",
        "cd /repo && git commit -m x",
        "cd /repo && sed -i s/a/b/ file",
        "sed -i s/a/b/ file",
        "sed s/a/b/ file",
        "sed -n -i 1p file",
        "sed -n 'w out' file",
        "sed -n '1,3p;w out' file",
        "sed -n 1e file",
        "sed -n p file",
        "cd /repo && echo x > file",
        "gh pr create --fill",
        "gh pr merge 12",
        "gh api -X POST repos/o/r/issues",
        "gh api --method=DELETE repos/o/r/issues/1",
        "gh api repos/o/r/issues -f title=x",
        "gh api graphql --input query.json",
    ] {
        assert!(!reads_only(write), "{write}");
    }
}

#[test]
fn who_a_message_went_to_and_what_it_said_is_read_off_the_detail_beside_the_line_that_wrote_it() {
    assert_eq!(
        sent_message("SendMessage", "to s-7b1f3c52: please review"),
        Some(("s-7b1f3c52", "please review"))
    );
    assert_eq!(sent_message("Bash", "to s-1: hi"), None);
    assert_eq!(sent_message("SendMessage", "no recipient"), None);
}

#[test]
fn the_init_line_names_the_commands_the_agent_has_and_no_other_line_does() {
    let init = r#"{"type":"system","subtype":"init","slash_commands":["compact","review"],"skills":["review","commit"]}"#;
    assert_eq!(
        init_commands(init),
        Some(vec!["compact".into(), "review".into(), "commit".into()])
    );
    let other = r#"{"type":"system","subtype":"hook_started","slash_commands":["x"]}"#;
    assert_eq!(init_commands(other), None);
    assert_eq!(init_commands(r#"{"type":"result","num_turns":1}"#), None);
    assert_eq!(init_commands("not json, slash_commands"), None);
}

/// Measured: a haiku run that started a background subagent. The subagent's
/// lines carried the id of the `Agent` call; the agent's own carried `null`.
#[test]
fn a_subagents_own_message_is_told_from_the_agents_by_the_call_that_started_it() {
    let inside = r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Clean. Run the walk."}]},"parent_tool_use_id":"toolu_011Ke1eATFaYcZ1Fyz5jBx8S","session_id":"s"}"#;
    let own = r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"done"}]},"parent_tool_use_id":null,"session_id":"s"}"#;
    let inside_result = r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":"ok"}]},"parent_tool_use_id":"toolu_011Ke1eATFaYcZ1Fyz5jBx8S"}"#;
    assert!(inside_a_subagent(inside));
    assert!(inside_a_subagent(inside_result));
    assert!(!inside_a_subagent(own));
    // No key at all, a Bash call's heartbeat, and a line that is not JSON.
    assert!(!inside_a_subagent(r#"{"type":"assistant","message":{"content":[]}}"#));
    assert!(!inside_a_subagent(
        r#"{"type":"tool_progress","tool_name":"Bash","parent_tool_use_id":"toolu_1"}"#
    ));
    assert!(!inside_a_subagent("not json, parent_tool_use_id"));
    // `read` still hears the subagent's line: a Drone's evidence needs it.
    assert!(matches!(
        crate::transcript::read(inside).as_slice(),
        [adapter_traits::DroneEvent::Said { text, .. }] if text == "Clean. Run the walk."
    ));
}

#[test]
fn a_written_document_is_read_off_the_write_detail_and_code_and_scratch_are_not() {
    let write = |detail| written_document("Write", detail, "/Users/user");
    assert_eq!(
        write("~/repo/docs/spike.md +40"),
        Some("/Users/user/repo/docs/spike.md".into())
    );
    assert_eq!(
        write("/repo/shots/ledger.PNG +1"),
        Some("/repo/shots/ledger.PNG".into())
    );
    assert_eq!(write("/repo/src/clock.rs +9"), None);
    assert_eq!(write("/repo/package.json +3"), None);
    assert_eq!(write("/tmp/notes.md +3"), None);
    assert_eq!(write("/repo/node_modules/x/README.md +3"), None);
    assert_eq!(write("/repo/docs/spike.md +4 -2"), None);
    assert_eq!(
        written_document("Edit", "/repo/docs/spike.md +4", "/Users/user"),
        None
    );
}

#[test]
fn a_page_in_a_jobs_documents_folder_is_read_off_a_write_an_edit_and_a_multi_edit_and_nothing_else_is() {
    let page = |tool, detail| written_job_page(tool, detail, "/Users/user");
    let mine = Some("/Users/user/repo/.armada/documents/lease.html".to_string());
    assert_eq!(page("Write", "~/repo/.armada/documents/lease.html +120"), mine);
    assert_eq!(page("Edit", "~/repo/.armada/documents/lease.html +4 -2"), mine);
    assert_eq!(page("MultiEdit", "~/repo/.armada/documents/lease.html"), mine);
    assert_eq!(
        page("Write", "/repo/.armada/slots/slot-5/.armada/documents/notes/lease.HTML +9"),
        Some("/repo/.armada/slots/slot-5/.armada/documents/notes/lease.HTML".to_string())
    );
    // A page anywhere else, a document of another kind, and a call that is not a write.
    assert_eq!(page("Write", "/repo/docs/lease.html +9"), None);
    assert_eq!(page("Write", "/repo/.armada/documents/lease.md +9"), None);
    assert_eq!(page("Write", "/repo/.armada/other/lease.html +9"), None);
    assert_eq!(page("Read", "/repo/.armada/documents/lease.html"), None);
    assert_eq!(page("Bash", "/repo/.armada/documents/lease.html"), None);
    // The page is not a document the ledger lists as a file.
    assert_eq!(written_document("Write", "/repo/.armada/documents/lease.html +9", "/Users/user"), None);
}

#[test]
fn a_picture_read_is_looked_at_and_code_and_a_written_picture_are_not() {
    let read = |detail| viewed_image("Read", detail, "/Users/user");
    assert_eq!(read("/tmp/shot.png"), Some("/tmp/shot.png".into()));
    assert_eq!(
        read("~/repo/shots/ledger.JPEG"),
        Some("/Users/user/repo/shots/ledger.JPEG".into())
    );
    assert_eq!(read("/repo/a.webp"), Some("/repo/a.webp".into()));
    assert_eq!(read("/repo/src/clock.rs"), None);
    assert_eq!(read("/repo/docs/spike.md"), None);
    assert_eq!(viewed_image("Write", "/repo/shot.png +1", "/Users/user"), None);
    assert_eq!(
        written_document("Write", "/repo/shot.png +1", "/Users/user"),
        Some("/repo/shot.png".into())
    );
}

/// Both refused a read on 16 Oct 2026: a line that sets a name first, and a subshell.
#[test]
fn an_assignment_and_a_subshell_read_as_what_they_run() {
    for read in [
        "L=/x/audit.jsonl; grep -n foo \"$L\" | tail -30",
        "F=~/a.jsonl; wc -l $F",
        "(cd /repo && git status)",
        "{ ls; pwd; }",
    ] {
        assert!(reads_only(read), "{read}");
    }
    for write in ["(cd /repo && rm x)", "X=1; touch y", "{ ls; npm install; }"] {
        assert!(!reads_only(write), "{write}");
    }
}

/// The Watching rule names each watch tool and the scratch folder, and every tool its ToolSearch
/// fallback selects is one Fleet's door offers.
#[test]
fn the_watching_rule_names_the_watch_tools_and_selects_only_real_ones() {
    for named in ["start_watch", "try_watch", "list_watch_recipes", "save_watch_recipe", "weigh_watch", "$ARMADA_SCRATCH"] {
        assert!(rules().contains(named), "{named}");
    }
    // The Tools paragraph has a select line of its own, which also loads the harness's task tools.
    let watching = rules().split("\n\n").find(|block| block.starts_with("Watching.")).expect("a watching paragraph");
    let selected = watching.split("`select:").nth(1).and_then(|rest| rest.split('`').next()).expect("a select line");
    for tool in selected.split(',') {
        let operation = tool.trim_start_matches(&format!("mcp__{}__", ipc::door::SERVER));
        assert!(ipc::door::REACHABLE.iter().any(|row| row.operation == operation), "{tool}");
    }
}

/// A repository that says `connectors: false` starts its hosted Jobs without the person's claude.ai
/// connectors, and one that says nothing starts them as before. The CLI's spelling is pinned here.
#[test]
fn a_launch_without_connectors_tells_the_cli_not_to_fetch_them() {
    let agent = HeadlessAgent::at("/usr/local/bin/agent");
    let off = agent
        .render_hosted_session(&launching(false, SessionMode::Auto).without_connectors())
        .expect("renders");
    let vars = off.environment().vars();
    assert!(
        vars.iter().any(|(n, v)| n == "ENABLE_CLAUDEAI_MCP_SERVERS" && v == "false"),
        "{vars:?}"
    );
    let on = agent.render_hosted_session(&launching(false, SessionMode::Auto)).expect("renders");
    assert!(
        !on.environment().vars().iter().any(|(n, _)| n == "ENABLE_CLAUDEAI_MCP_SERVERS"),
        "{:?}",
        on.environment().vars()
    );
}

/// An Operator's prompt is his words, then the Operator's rules, then his own addition, and its output style is the one
/// it was given.
#[test]
fn the_operator_prompt_is_his_words_then_the_rules_then_his_addition() {
    let prompt = OperatorPrompt { words: "WORDS: watch the billing repository.".into(), extra: "EXTRA: never mention weather.".into(), style: "terse".into() };
    let rendered = rendered(&launching(false, SessionMode::Auto).as_operator(prompt));
    let told = appended(&rendered);
    let at = |needle: &str| told.find(needle).unwrap_or_else(|| panic!("{needle} is told: {told}"));
    let (words, rules, extra) = (at("WORDS:"), at("You are the first mate of one project"), at("EXTRA:"));
    assert!(words < rules && rules < extra, "order {words} {rules} {extra}");
    let settings = value_after(&rendered, "--settings").expect("settings");
    assert!(settings.contains("\"outputStyle\":\"terse\""), "{settings}");
}

/// rust-analyzer compiles the workspace on every save the agent makes; a Job's process swaps the
/// official plugin for one that does not.
#[test]
fn a_launch_that_quiets_rust_analyzer_turns_the_official_plugin_off_and_loads_the_quiet_one() {
    for resuming in [false, true] {
        let launch = launching(resuming, SessionMode::Auto)
            .loading_mod("/var/armada/mod/armada")
            .and_then(|launch| launch.quieting_rust_analyzer("/var/armada/rust-analyzer-quiet"))
            .expect("absolute");
        let args = rendered(&launch);
        let folders: Vec<&String> = args.iter().zip(args.iter().skip(1)).filter(|(flag, _)| *flag == "--plugin-dir").map(|(_, folder)| folder).collect();
        assert_eq!(folders, ["/var/armada/mod/armada", "/var/armada/rust-analyzer-quiet"], "{args:?}");
        let settings = value_after(&args, "--settings").expect("settings");
        assert!(settings.contains(r#""enabledPlugins":{"rust-analyzer-lsp@claude-plugins-official":false}"#), "{settings}");
    }
}

#[test]
fn a_launch_that_does_not_quiet_rust_analyzer_leaves_the_plugins_alone() {
    let args = rendered(&launching(false, SessionMode::Auto));
    assert!(!args.iter().any(|arg| arg.contains("rust-analyzer")), "{args:?}");
}

#[test]
fn a_relative_quiet_folder_is_refused_before_it_starts() {
    let refused = launching(false, SessionMode::Auto).quieting_rust_analyzer("rust-analyzer-quiet").err();
    assert_eq!(refused, Some(HostedRefused::PluginNotAbsolute { given: String::from("rust-analyzer-quiet") }));
}

#[test]
fn the_quiet_plugin_is_written_with_check_on_save_off() {
    let support = std::env::temp_dir().join(format!("quiet-analyzer-{}", std::process::id()));
    let folder = crate::quiet_analyzer::written_in(&support).expect("written");
    let text = std::fs::read_to_string(folder.join(".claude-plugin/plugin.json")).expect("a manifest");
    #[derive(serde::Deserialize)]
    struct Options {
        #[serde(rename = "checkOnSave")]
        check_on_save: bool,
    }
    #[derive(serde::Deserialize)]
    struct Server {
        command: String,
        #[serde(rename = "initializationOptions")]
        options: Options,
    }
    #[derive(serde::Deserialize)]
    struct Manifest {
        name: String,
        #[serde(rename = "lspServers")]
        servers: std::collections::BTreeMap<String, Server>,
    }
    let manifest: Manifest = ipc::decode("the quiet plugin", text.as_bytes()).expect("a manifest");
    let server = &manifest.servers["rust-analyzer"];
    assert!(!server.options.check_on_save);
    assert_eq!(server.command, "rust-analyzer");
    assert_eq!(manifest.name, "rust-analyzer-quiet");
    assert_eq!(crate::quiet_analyzer::written_in(&support).expect("again"), folder);
    std::fs::remove_dir_all(&support).ok();
}

#[test]
fn the_official_plugin_counts_as_enabled_only_where_the_person_turned_it_on() {
    use crate::quiet_analyzer::official_enabled_in;
    let on = br#"{"enabledPlugins":{"rust-analyzer-lsp@claude-plugins-official":true}}"#;
    let off = br#"{"enabledPlugins":{"rust-analyzer-lsp@claude-plugins-official":false}}"#;
    let other = br#"{"enabledPlugins":{"armada@armada":true,"x@y":["1"]}}"#;
    assert!(official_enabled_in(on));
    assert!(!official_enabled_in(off));
    assert!(!official_enabled_in(other));
    assert!(!official_enabled_in(b"{}"));
    assert!(!official_enabled_in(b"{not json"));
    assert!(!crate::quiet_analyzer::official_enabled("/nonexistent/home"));
}

/// The first call of a Job that read a design page with Python leased a slot before it had
/// written anything.
#[test]
fn a_python_script_that_only_reads_is_a_read() {
    for read in [
        "python3 -I -c 'import json,re; print(len(open(\"/repo/page.html\").read()))'",
        "ls docs && wc -l docs/a.html && python3 -c \"import re\nprint(re.findall('a', open('x').read()))\"",
    ] {
        assert!(reads_only(read), "{read}");
    }
    for write in [
        "python3 -c 'open(\"x\", \"w\").write(\"y\")'",
        "python3 -c 'import os; os.remove(\"x\")'",
        "python3 -c 'import subprocess; subprocess.run([\"rm\", \"x\"])'",
        "python3 -c 'from pathlib import Path; Path(\"x\").unlink()'",
        "python3 script.py",
        "python3 - <<EOF\nprint(1)\nEOF",
    ] {
        assert!(!reads_only(write), "{write}");
    }
}

/// A subagent dispatched with no model runs on sonnet, not on the Job's own model: Opus subagents were
/// the largest part of a week's usage (5 Dec 2026). The CLI's spelling is pinned here.
#[test]
fn a_session_runs_its_subagents_on_sonnet_unless_a_dispatch_names_another() {
    let launch = HeadlessAgent::at("/usr/local/bin/agent")
        .render_hosted_session(&launching(false, SessionMode::Auto))
        .expect("renders");
    let vars = launch.environment().vars();
    assert!(vars.iter().any(|(n, v)| n == "CLAUDE_CODE_SUBAGENT_MODEL" && v == "sonnet"), "{vars:?}");
}
