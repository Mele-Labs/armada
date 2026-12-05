//! The Vitals page's claim over a real Fleet and a real store: a reading carries every figure and a day is kept, the
//! cores kept from the compiler resize its pool on a save, and any caller changes a limit, logged with who, from and
//! to, with Undo. `docs/concepts/vitals.md`.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use adapters::machine_vitals::{Memory, Processes, Root};
use api::Settings;
use checks_runner::Standing;
use ipc::{ChangeLimit, LimitChangedBy, SaveSettings, SettingValue, VitalsDoing, VitalsShort, VitalsWho};
use testkit::FakeWorkProduct;

use fleet_support::agent_starts::{caller, rig};
use fleet_support::feature_reads::a_job;
use fleet::daemon::Fleet;
use fleet::test_support::tmp::TempDir;
use fleet::vitals::{counted, now_ms, roots_of, shares_of, ByJobPass, LiveJob, Taken};

const GB: u64 = 1_000_000_000;

/// Fleet is pid 500, and one `armada check` compiles under an agent's keeper.
fn table(fleet_cpu: &str, rustc_cpu: &str) -> Processes {
    Processes::read(&format!(
        "  500     1 {fleet_cpu}  85.0  1024 armada   armada serve\n\
           600   500   0:01.00   0.0  1024 armada   armada session-keep --session s1\n\
           603   600   0:00.50   0.5  1024 armada   armada check test --changed\n\
           605   603 {rustc_cpu} 300.0  1024 rustc    rustc --crate-name ipc\n"
    ))
}

fn taken(at_ms: i64, at: Instant, processes: Processes) -> Taken {
    Taken {
        at_ms,
        at,
        gate: checks_runner::Reading { load: Some([17.9, 20.9, 24.0]), pressure: Some(2) },
        memory: Memory { total: Some(36 * GB), used: Some(34 * GB), compressed: Some(23 * GB), swap_total: Some(8 * GB), swap_used: Some(7 * GB) },
        processes: Some(processes),
        disk_free: Some(76 * 1024 * 1024 * 1024),
        slots: Some(Standing { in_use: 7, of: 9, waiting: 2, longest: Some(Duration::from_secs(1_200)) }),
        places_waiting: (1, Some(Duration::from_secs(60))),
        pool: Some((14, Some(10))),
        drones: 3,
        fleet_pid: 500,
        by_job: ByJobPass::default(),
    }
}

fn fleet(home: &TempDir) -> Fleet {
    Fleet::assembled(fleet_support::daemon::fittings(home, FakeWorkProduct::changed(&[])))
}

#[tokio::test]
async fn a_reading_carries_every_figure_and_the_store_keeps_a_day_of_them() {
    let home = TempDir::new();
    let fleet = fleet(&home);
    let at = Instant::now();
    let now = now_ms();
    fleet.vitals_kept(taken(now - 25 * 60 * 60 * 1000, at, table("10:00.00", "1:30.00"))).await;
    let read = fleet.vitals_kept(taken(now, at + Duration::from_secs(5), table("10:05.00", "1:40.00"))).await;

    let answer = fleet.get_vitals(Some("24h".into())).await.expect("read");
    assert_eq!(answer.readings, vec![read.clone()], "the reading a day older is gone");
    let kept = fleet.store().lock().await.vitals_readings(0).expect("read");
    assert_eq!(kept.len(), 1, "dropped from the store, not only from the answer");

    assert_eq!((read.load1, read.load5, read.load15), (Some(17.9), Some(20.9), Some(24.0)));
    assert_eq!(read.pressure, Some(2));
    assert!(read.busy_cores.is_some_and(|busy| (busy - 3.855).abs() < 1e-9), "{:?}", read.busy_cores);
    assert_eq!((read.memory_used_gb, read.compressed_gb, read.swap_used_gb, read.swap_total_gb), (Some(34.), Some(23.), Some(7.), Some(8.)));
    assert_eq!(read.disk_free_gib, Some(76.));
    assert_eq!(read.fleet_cpu_percent, Some(100.), "five CPU seconds in five seconds");
    assert_eq!((read.check_slots_in_use, read.check_slots, read.checks_waiting, read.longest_wait_seconds), (7, 9, 3, Some(1_200)));
    assert_eq!((read.compiler_tokens_in_use, read.compiler_pool, read.drones_working), (Some(10), Some(14), 3));
    let cores = read.compile_cores.expect("a reading before it");
    assert_eq!((cores.armada_check, cores.fleet_build, cores.rust_analyzer, cores.bare_cargo), (2., 0., 0., 0.));

    assert_eq!(answer.gate.short, Some(VitalsShort::Memory { level: 2, at: 2 }), "the kernel's warn level holds Checks as shipped");
    let keys: Vec<&str> = answer.limits.iter().map(|one| one.key.as_str()).collect();
    assert_eq!(keys, fleet::vitals::KEYS, "every limit the page draws, with what ships");
    assert!(fleet.get_vitals(Some("2d".into())).await.is_err());
}

#[tokio::test]
async fn cores_kept_from_the_compiler_resize_its_pool_when_saved() {
    let home = TempDir::new();
    let fleet = fleet(&home);
    let fifo = home.path().join("build-slots.fifo");
    let slots = checks_runner::BuildSlots::open(&fifo, 18, 0).expect("the pool");
    fleet.pooling_compilers_with(slots.sizing());
    let pool = fleet.vitals().pool().expect("handed").clone();
    assert_eq!(pool.size(), 14, "sized to what ships the moment it is handed in");
    let save = SaveSettings { changes: BTreeMap::from([("limits.compilerCoresKeptBack".to_string(), Some(SettingValue::Integer(6)))]) };
    fleet.save_settings(save).await.expect("saved");
    assert_eq!((pool.size(), slots.size()), (12, 12));
    let change = ChangeLimit { key: Some("limits.compilerCoresKeptBack".into()), value: Some(SettingValue::Integer(2)), undo: None };
    fleet.change_limit(None, change).await.expect("changed");
    assert_eq!(pool.size(), 16);
}

#[tokio::test]
async fn a_change_is_written_and_logged_with_who_from_and_to_and_undo_puts_it_back() {
    let home = TempDir::new();
    let fleet = fleet(&home);
    let value = |list: &ipc::SettingsList, key: &str| list.settings.iter().find(|one| one.key == key).map(|one| one.value.clone());
    let set = ChangeLimit { key: Some("limits.loadLimit".into()), value: Some(SettingValue::Integer(24)), undo: None };
    let changed = fleet.change_limit(None, set).await.expect("changed").change;
    assert_eq!((changed.key.as_str(), &changed.from, &changed.to, &changed.by), ("limits.loadLimit", &SettingValue::Integer(0), &SettingValue::Integer(24), &LimitChangedBy::Owner));
    assert_eq!(value(&fleet.get_settings().await.expect("read"), "limits.loadLimit"), Some(SettingValue::Integer(24)));
    let saved = fleet.get_settings().await.expect("read").settings.into_iter().find(|one| one.key == "limits.loadLimit").and_then(|one| one.saved);
    assert_eq!(saved, Some(SettingValue::Integer(24)), "written into settings.json");

    let undone = fleet.change_limit(None, ChangeLimit { undo: Some(changed.id), ..ChangeLimit::default() }).await.expect("undone").change;
    assert_eq!((&undone.from, &undone.to, undone.undoes), (&SettingValue::Integer(24), &SettingValue::Integer(0), Some(changed.id)));
    assert_eq!(value(&fleet.get_settings().await.expect("read"), "limits.loadLimit"), Some(SettingValue::Integer(0)));
    let log = fleet.get_vitals(None).await.expect("read").changes;
    assert_eq!(log.iter().map(|one| (one.id, one.undone_by)).collect::<Vec<_>>(), vec![(undone.id, None), (changed.id, Some(undone.id))]);

    assert!(fleet.change_limit(None, ChangeLimit { undo: Some(changed.id), ..ChangeLimit::default() }).await.is_err(), "undone once");
    let out_of_range = ChangeLimit { key: Some("limits.loadLimit".into()), value: Some(SettingValue::Integer(999)), undo: None };
    assert!(fleet.change_limit(None, out_of_range).await.is_err());
    let not_a_limit = ChangeLimit { key: Some("models.default".into()), value: Some(SettingValue::Integer(1)), undo: None };
    assert!(fleet.change_limit(None, not_a_limit).await.is_err());
    assert_eq!(fleet.get_vitals(None).await.expect("read").changes.len(), 2, "a refused change is not logged");
}

#[tokio::test]
async fn an_undo_of_a_change_over_what_ships_drops_the_key_and_one_over_a_saved_value_writes_it_back() {
    let home = TempDir::new();
    let fleet = fleet(&home);
    let saved = |list: ipc::SettingsList, key: &str| list.settings.into_iter().find(|one| one.key == key).and_then(|one| one.saved);
    let set = |key: &str, to| ChangeLimit { key: Some(key.into()), value: Some(SettingValue::Integer(to)), undo: None };

    let over_shipped = fleet.change_limit(None, set("limits.loadLimit", 24)).await.expect("changed").change;
    fleet.change_limit(None, ChangeLimit { undo: Some(over_shipped.id), ..ChangeLimit::default() }).await.expect("undone");
    assert_eq!(saved(fleet.get_settings().await.expect("read"), "limits.loadLimit"), None, "the shipped value is in force again, and follows it");

    let save = SaveSettings { changes: BTreeMap::from([("limits.checksWhileShort".to_string(), Some(SettingValue::Integer(3)))]) };
    fleet.save_settings(save).await.expect("saved");
    let over_saved = fleet.change_limit(None, set("limits.checksWhileShort", 5)).await.expect("changed").change;
    fleet.change_limit(None, ChangeLimit { undo: Some(over_saved.id), ..ChangeLimit::default() }).await.expect("undone");
    assert_eq!(saved(fleet.get_settings().await.expect("read"), "limits.checksWhileShort"), Some(SettingValue::Integer(3)));
}

#[tokio::test]
async fn an_agents_change_is_put_to_the_job_whose_process_called() {
    let rig = rig(None);
    let (_, id) = a_job(&rig).await;
    let set = ChangeLimit { key: Some("limits.checksWhileShort".into()), value: Some(SettingValue::Integer(2)), undo: None };
    let changed = rig.fleet.change_limit(caller(), set).await.expect("changed").change;
    assert_eq!(changed.by, LimitChangedBy::Job { session_id: id.as_str().to_string(), title: "Add rank votes".into() });
}

/// Two live Jobs: one whose agent builds under its keeper, one whose Check bay car Fleet runs while its agent waits on
/// its turn, and a terminal of the first. Fleet is 500, and runs a server for nobody.
const TWO_JOBS: &str = "\
  500     1   9:00.00  50.0  900000 armada   /Applications/Armada.app/Contents/MacOS/armada serve
  600     1   0:01.00   0.0    2048 armada   /Applications/Armada.app/Contents/MacOS/armada session-keep /tmp/k/job-a.sock /tmp/k/job-a.spool 600 -- claude
  601   600   3:00.00  40.0  500000 claude   claude
  602   601   0:00.10   0.0    8192 cargo    cargo build -p fleet
  603   602   1:30.00 300.0 1000000 rustc    rustc --crate-name fleet
  700   500   0:00.10   0.0    8192 cargo    cargo check --workspace
  701   700   0:40.00 200.0  700000 rustc    rustc --crate-name ipc
  710     1   0:01.00   0.0    2048 armada   /Applications/Armada.app/Contents/MacOS/armada session-keep /tmp/k/job-b.sock /tmp/k/job-b.spool 600 -- claude
  711   710   1:00.00  20.0  400000 claude   claude
  720   500   0:00.10   1.0   20000 node     node server.js
  950     1   0:01.00  25.0 2000000 Safari   /Applications/Safari.app/Contents/MacOS/Safari
";

fn live(id: &str, title: &str, working: bool) -> LiveJob {
    LiveJob { id: id.into(), title: title.into(), working }
}

#[tokio::test]
async fn a_reading_puts_every_process_to_its_job_fleet_or_other_apps_busiest_job_first() {
    let table = Processes::read(TWO_JOBS);
    let jobs = vec![live("job-a", "Train board", false), live("job-b", "Block documents", true)];
    // The car carries the Job it checks; Fleet's server carries nothing.
    let environment = |pid: u32| match pid {
        700 | 701 => vec![format!("{}=job-b", fleet::check_bay::JOB_ENV)],
        _ => Vec::new(),
    };
    let mut rooted = HashMap::new();
    let roots = roots_of(&table, 500, &jobs, &[], environment, &mut rooted);
    assert_eq!(roots.get(&700), Some(&Root { job: "job-b".into(), walk_build: false }), "the car, by its environment");
    assert_eq!(roots.get(&600).map(|root| root.job.as_str()), Some("job-a"), "the keeper, by its socket");
    assert!(!rooted.contains_key(&601), "an agent's process under its keeper is never read for its environment");

    let home = TempDir::new();
    let fleet = fleet(&home);
    let by_job = counted(shares_of(&table, 500, &jobs, &roots), Duration::ZERO);
    let read = fleet.vitals_kept(Taken { by_job, ..taken(now_ms(), Instant::now(), table) }).await;
    let shares: Vec<(String, f64, Option<VitalsDoing>)> = read
        .by_job
        .iter()
        .map(|share| {
            let who = match &share.who {
                VitalsWho::Job { title, .. } => title.clone(),
                VitalsWho::Fleet => "Fleet".into(),
                VitalsWho::OtherApps => "Other apps".into(),
            };
            (who, (share.cores * 100.).round() / 100., share.doing)
        })
        .collect();
    assert_eq!(
        shares,
        vec![
            ("Train board".into(), 3.4, Some(VitalsDoing::CargoBuild)),
            ("Block documents".into(), 2.2, Some(VitalsDoing::CargoCheck)),
            ("Fleet".into(), 0.51, None),
            ("Other apps".into(), 0.25, None),
        ],
        "busiest Job first, its work by the cargo above its compiler, then Fleet and every other app"
    );
    assert!(read.by_job_ms.is_some() && !read.by_job_skipped, "a pass in its budget is timed and kept");
    let total: f64 = read.by_job.iter().map(|share| share.cores).sum();
    assert!(read.busy_cores.is_some_and(|busy| (busy - total).abs() < 0.005), "they add up to the machine, each to three places");
    assert_eq!(read.by_job[0].memory_gb, 1.546, "its resident memory, in GB to three places");

    let answer = fleet.get_vitals(Some("15m".into())).await.expect("read");
    assert_eq!(answer.readings.last().map(|one| one.by_job.clone()), Some(read.by_job.clone()), "kept in the store, so the graph has history");
}

#[tokio::test]
async fn a_job_with_nothing_building_reads_agent_while_its_turn_runs_and_nothing_while_it_waits() {
    let idle = TWO_JOBS.lines().filter(|line| !line.contains(" 602 ") && !line.contains(" 603 ") && !line.contains(" 700 ") && !line.contains(" 701 ")).collect::<Vec<_>>().join("\n");
    let table = Processes::read(&idle);
    let jobs = vec![live("job-a", "Train board", false), live("job-b", "Block documents", true)];
    let roots = roots_of(&table, 500, &jobs, &[], |_| Vec::new(), &mut HashMap::new());
    let home = TempDir::new();
    let fleet = fleet(&home);
    let by_job = counted(shares_of(&table, 500, &jobs, &roots), Duration::ZERO);
    let read = fleet.vitals_kept(Taken { by_job, ..taken(now_ms(), Instant::now(), table) }).await;
    let doing = |id: &str| read.by_job.iter().find(|share| matches!(&share.who, VitalsWho::Job { session_id, .. } if session_id == id)).map(|share| share.doing);
    assert_eq!(doing("job-b"), Some(Some(VitalsDoing::Agent)));
    assert_eq!(doing("job-a"), Some(None), "blank while it waits");
}

#[tokio::test]
async fn a_pass_over_its_budget_leaves_by_job_empty_and_marks_it_skipped_and_the_next_reading_counts_again() {
    let table = Processes::read(TWO_JOBS);
    let jobs = vec![live("job-a", "Train board", false), live("job-b", "Block documents", true)];
    let roots = roots_of(&table, 500, &jobs, &[], |_| Vec::new(), &mut HashMap::new());
    let home = TempDir::new();
    let fleet = fleet(&home);
    let now = now_ms();
    let over = Duration::from_millis(fleet::vitals::BY_JOB_BUDGET_MS + 30);
    let by_job = counted(shares_of(&table, 500, &jobs, &roots), over);
    assert!(by_job.shares.is_empty() && by_job.skipped, "the pass counted every share and its result was dropped");
    let slow = fleet.vitals_kept(Taken { by_job, ..taken(now - 5_000, Instant::now(), Processes::read(TWO_JOBS)) }).await;
    assert!(slow.by_job.is_empty() && slow.by_job_skipped, "the shares are dropped, not cut short");
    assert!(slow.by_job_ms.is_some_and(|ms| ms >= over.as_millis() as u32), "the time it took is kept: {:?}", slow.by_job_ms);
    assert!(slow.busy_cores.is_some(), "the rest of the reading stands");

    let quick_pass = counted(shares_of(&table, 500, &jobs, &roots), Duration::ZERO);
    let quick = fleet.vitals_kept(Taken { by_job: quick_pass, ..taken(now, Instant::now(), table) }).await;
    assert!(!quick.by_job.is_empty() && !quick.by_job_skipped, "the next reading tries again");

    let answer = fleet.get_vitals(Some("15m".into())).await.expect("read");
    let kept: Vec<(bool, Option<u32>)> = answer.readings.iter().map(|one| (one.by_job_skipped, one.by_job_ms)).collect();
    assert_eq!(kept, vec![(true, slow.by_job_ms), (false, quick.by_job_ms)], "both are kept with the time each took");
}
