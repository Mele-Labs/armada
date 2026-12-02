//! The claim: Fleet fills the per-turn usage table from the transcripts on disk, with nothing sent
//! to it. A fixture transcript, a main file and a subagent's, becomes usage rows exactly once
//! however often it is read, each row says whether a subagent answered, names the tools of the turn
//! and labels a turn whose first call was a shell command. A restart reads only what was appended,
//! and a file nobody touched for a week is left alone.
//!
//! **Here and not in `crates/acceptance`**, whose tests write no file: this claim is about files.
//! `docs/practices/acceptance-tests.md`.

use std::io::Write as _;
use std::time::{Duration, SystemTime};

use adapters::turn_lines;
use api::Sessions;
use ipc::{SessionFact, SessionId, SessionReport};
use store::KeptTurnUsage;
use testkit::FakeWorkProduct;

use fleet_support::daemon::a_fleet;
use fleet::test_support::tmp::TempDir;

/// One line of a transcript: an assistant message, or a part of one.
fn assistant(id: &str, second: u32, output: u64, blocks: &str) -> String {
    format!(
        r#"{{"type":"assistant","timestamp":"2026-10-17T09:00:{second:02}.000Z","message":{{"id":"{id}","model":"model-a","usage":{{"input_tokens":3,"cache_creation_input_tokens":100,"cache_read_input_tokens":1000,"output_tokens":{output}}},"content":[{blocks}]}}}}"#
    )
}

fn call(name: &str, command: Option<&str>) -> String {
    match command {
        Some(command) => format!(r#"{{"type":"tool_use","name":"{name}","input":{{"command":"{command}"}}}}"#),
        None => format!(r#"{{"type":"tool_use","name":"{name}","input":{{"file_path":"/x"}}}}"#),
    }
}

const THINKING: &str = r#"{"type":"thinking","thinking":""}"#;
const SAID: &str = r#"{"type":"text","text":"done"}"#;

fn write(path: &std::path::Path, lines: &[String]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, lines.join("\n") + "\n").unwrap();
}

fn rows(store: &store::Store, session: &str) -> Vec<KeptTurnUsage> {
    store.turn_usage(session, None, None).unwrap()
}

#[tokio::test]
async fn transcripts_become_usage_rows_once_and_a_restart_reads_only_what_was_appended() {
    let home = TempDir::new();
    let projects = home.path().join(adapters::SESSIONS);
    let main = projects.join("-work-a/s1.jsonl");
    write(
        &main,
        &[
            r#"{"type":"user","message":{"content":"go"}}"#.to_string(),
            // m1 streams as two lines of one message: its thinking, then its one call.
            assistant("m1", 1, 20, THINKING),
            assistant("m1", 2, 20, &call("Bash", Some("cd /x && grep -r foo ."))),
            // m2 begins with a read, so a later shell call does not label it.
            assistant("m2", 3, 40, &call("Read", None)),
            assistant("m2", 4, 40, &call("Bash", Some("ls"))),
            assistant("m3", 5, 9, SAID),
            assistant("m4", 6, 12, &call("Bash", Some("python3 run.py"))),
        ],
    );
    // The same session under another project folder, smaller: counted once.
    write(&projects.join("-work-b/s1.jsonl"), &[assistant("m1", 1, 20, THINKING)]);
    let subagent = projects.join("-work-a/s1/subagents/agent-x.jsonl");
    write(&subagent, &[assistant("m5", 7, 30, &call("Bash", Some("cargo build")))]);
    // A transcript nobody has touched for a month is not read.
    let old = projects.join("-work-a/old.jsonl");
    write(&old, &[assistant("m9", 8, 5, SAID)]);
    std::fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(30 * 86_400))
        .unwrap();

    let fleet = a_fleet(&home, FakeWorkProduct::changed(&[]));
    let changed = fleet.turns_backfilled(false).await;
    assert_eq!(changed, 5);
    let once = rows(&*fleet.store().lock().await, "s1");
    let ids: Vec<&str> = once.iter().map(|one| one.message_id.as_str()).collect();
    assert_eq!(ids, ["m1", "m2", "m3", "m4", "m5"]);
    let by = |id: &str| once.iter().find(|one| one.message_id == id).unwrap();
    assert_eq!((by("m1").tools.as_slice(), by("m1").bash_use.as_deref()), (&["Bash".to_string()][..], Some("read_search")));
    assert_eq!((by("m2").tools.as_slice(), by("m2").bash_use.as_deref()), (&["Read".to_string(), "Bash".to_string()][..], None));
    assert_eq!((by("m3").tools.len(), by("m3").bash_use.as_deref()), (0, None));
    assert_eq!(by("m4").bash_use.as_deref(), Some("scripts"));
    assert_eq!((by("m5").subagent, by("m5").bash_use.as_deref()), (true, Some("build_test")));
    assert!(!by("m4").subagent);
    assert_eq!((by("m1").input_tokens, by("m1").cache_creation_tokens), (3, 100));
    assert_eq!((by("m1").cache_read_tokens, by("m1").output_tokens), (1000, 20));
    assert!(rows(&*fleet.store().lock().await, "old").is_empty());

    // Reading it again changes nothing, and so does reading it with every offset forgotten.
    assert_eq!(fleet.turns_backfilled(false).await, 0);
    assert_eq!(fleet.turns_backfilled(true).await, 0, "with every offset ignored");
    assert_eq!(rows(&*fleet.store().lock().await, "s1"), once);

    // A live session's file gains a turn: only that is read.
    let started = SessionFact::Started { cwd: "/work/a".into(), title: None, origin: ipc::SessionOrigin::Terminal, mod_version: None };
    let report = SessionReport { harness: "a_harness".into(), session_id: SessionId::carried("s1"), fact: started };
    fleet.report_session(report).await.unwrap();
    let mut file = std::fs::OpenOptions::new().append(true).open(&main).unwrap();
    writeln!(file, "{}", assistant("m6", 9, 15, SAID)).unwrap();
    assert_eq!(fleet.turns_followed().await, 1);
    assert_eq!(fleet.turns_followed().await, 0);
    assert_eq!(rows(&*fleet.store().lock().await, "s1").len(), 6);
    let offset = fleet.store().lock().await.transcript_offset(main.to_str().unwrap()).unwrap();
    assert_eq!(offset, Some(std::fs::metadata(&main).unwrap().len()));
}

#[tokio::test]
async fn the_usage_summary_is_served_and_refuses_a_bound_that_is_no_time() {
    let home = TempDir::new();
    let fleet = a_fleet(&home, FakeWorkProduct::changed(&[]));
    let now = fleet.now().as_str().to_string();
    let turn = KeptTurnUsage {
        message_id: "m1".into(),
        at: now,
        model: "model-a".into(),
        input_tokens: 0,
        cache_creation_tokens: 0,
        cache_creation_1h_tokens: 0,
        cache_read_tokens: 0,
        output_tokens: 200_000,
        tools: vec!["Bash".into()],
        subagent: false,
        bash_use: Some("git".into()),
    };
    fleet.store().lock().await.keep_turn_usage("s1", &turn).unwrap();
    let summary = fleet
        .get_usage_summary(Some("2000-01-01T00:00:00Z".into()), Some("2999-01-01T00:00:00Z".into()), 0)
        .await
        .unwrap();
    assert!((summary.total.units - 1.0).abs() < 1e-9);
    assert_eq!(summary.sessions.len(), 1);
    assert_eq!(summary.total.by_bash_use[0].name, "git");
    assert!(fleet.get_usage_summary(Some("lately".into()), None, 0).await.is_err());
}

/// What a transcript's turns were spent on is read with them, a compaction's own request among
/// them, and served whole: each split of each window adds up to the summary's units for its span,
/// and what the read carried is kept with its offset.
#[tokio::test]
async fn what_the_turns_were_spent_on_is_read_with_them_and_served_adding_up_to_the_summary() {
    let home = TempDir::new();
    let main = home.path().join(adapters::SESSIONS).join("-work-a/s1.jsonl");
    let usage = |id: &str, second: u32, write: u64, read: u64, blocks: &str| {
        format!(
            r#"{{"type":"assistant","timestamp":"2026-10-17T09:00:{second:02}.000Z","message":{{"id":"{id}","model":"opus-5","usage":{{"input_tokens":0,"cache_creation_input_tokens":{write},"cache_read_input_tokens":{read},"output_tokens":10,"cache_creation":{{"ephemeral_1h_input_tokens":{write}}}}},"content":[{blocks}]}}}}"#
        )
    };
    write(
        &main,
        &[
            r#"{"type":"user","timestamp":"2026-10-17T09:00:00.000Z","message":{"content":"go"}}"#.to_string(),
            usage("m1", 1, 1_000, 0, r#"{"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"/x"}}"#),
            format!(
                r#"{{"type":"user","timestamp":"2026-10-17T09:00:02.000Z","message":{{"content":[{{"type":"tool_result","tool_use_id":"t1","content":"{}"}}]}}}}"#,
                "z".repeat(400)
            ),
            usage("m2", 3, 100, 1_000, SAID),
            r#"{"type":"system","subtype":"compact_boundary","uuid":"c1","timestamp":"2026-10-17T09:00:04.000Z","compactMetadata":{"preTokens":2000}}"#.to_string(),
            r#"{"type":"user","timestamp":"2026-10-17T09:00:05.000Z","isCompactSummary":true,"message":{"content":"so far"}}"#.to_string(),
        ],
    );
    let fleet = a_fleet(&home, FakeWorkProduct::changed(&[]));
    assert_eq!(fleet.turns_backfilled(false).await, 2);
    assert!(fleet.store().lock().await.transcript_carried(main.to_str().unwrap()).unwrap().is_some());

    let spent = fleet.get_usage_spent(Some("2026-10-18T00:00:00Z".into())).await.unwrap();
    let week = &spent.windows[1];
    assert_eq!((week.id.as_str(), week.jobs.len()), ("week", 1));
    let on = &week.total.on;
    // m2's writes are the read's result: 2 units of each 1,000 held an hour, Opus at 5.
    assert!(on.reads > 0.0 && on.start_up > 0.0 && on.background > 0.0, "{on:?}");
    let parts = on.start_up + on.reads + on.own_words + on.output + on.cold_cache + on.announced + on.other_results + on.messages + on.background;
    let by = &week.total.by;
    let summary = fleet.get_usage_summary(Some(week.since.clone()), Some(week.until.clone()), 0).await.unwrap();
    for whole in [parts, by.main + by.subagents + by.background] {
        assert!((whole - summary.total.units).abs() < 1e-9, "{whole} is not {}", summary.total.units);
    }
    assert!((summary.total.by_token.cache_creation_1h - 5.0 * 2.0 * 1_100.0 / 1e6).abs() < 1e-9);
    assert!(fleet.get_usage_spent(Some("lately".into())).await.is_err());
}

#[tokio::test]
async fn an_offset_that_carries_nothing_is_read_from_the_top_and_one_that_carries_resumes() {
    let home = TempDir::new();
    let projects = home.path().join(adapters::SESSIONS);
    let lines = [assistant("m1", 1, 20, SAID), assistant("m2", 2, 20, SAID)];
    let (old, new) = (projects.join("-work-a/old.jsonl"), projects.join("-work-a/new.jsonl"));
    write(&old, &lines);
    write(&new, &lines);
    let fleet = a_fleet(&home, FakeWorkProduct::changed(&[]));
    let carried = turn_lines::Carry::default().kept();
    {
        let mut store = fleet.store().lock().await;
        // `old`'s offset was kept before turns had their shares: at its end, with nothing carried.
        let (end_old, end_new) = (std::fs::metadata(&old).unwrap().len(), std::fs::metadata(&new).unwrap().len());
        store.keep_turns_read("old", &[], &Default::default(), old.to_str().unwrap(), end_old).unwrap();
        let resumed = store::KeptReading { carried, ..Default::default() };
        store.keep_turns_read("new", &[], &resumed, new.to_str().unwrap(), end_new).unwrap();
    }
    assert_eq!(fleet.turns_backfilled(false).await, 2, "only the file with nothing carried is read again");
    assert_eq!(rows(&*fleet.store().lock().await, "old").len(), 2);
    assert!(rows(&*fleet.store().lock().await, "new").is_empty());
    assert!(fleet.store().lock().await.transcript_carried(old.to_str().unwrap()).unwrap().is_some(), "so it is read again once");
}
