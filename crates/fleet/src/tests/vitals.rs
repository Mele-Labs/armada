//! The Vitals page's claim over a real Fleet and a real store: a reading carries every figure and a day is kept, the
//! cores kept from the compiler resize its pool on a save, and any caller changes a limit, logged with who, from and
//! to, with Undo. `docs/concepts/vitals.md`.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use adapters::machine_vitals::{Memory, Processes};
use api::Settings;
use checks_runner::Standing;
use ipc::{ChangeLimit, LimitChangedBy, SaveSettings, SettingValue, VitalsShort};
use testkit::FakeWorkProduct;

use super::agent_starts::{caller, rig};
use super::feature_reads::a_job;
use crate::daemon::Fleet;
use crate::tests::tmp::TempDir;
use crate::vitals::{now_ms, Taken};

const GB: u64 = 1_000_000_000;

/// Fleet is pid 500, and one `armada check` compiles under an agent's keeper.
fn table(fleet_cpu: &str, rustc_cpu: &str) -> Processes {
    Processes::read(&format!(
        "  500     1 {fleet_cpu}  85.0 armada   armada serve\n\
           600   500   0:01.00   0.0 armada   armada session-keep --session s1\n\
           603   600   0:00.50   0.5 armada   armada check test --changed\n\
           605   603 {rustc_cpu} 300.0 rustc    rustc --crate-name ipc\n"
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
    }
}

fn fleet(home: &TempDir) -> Fleet<testkit::FakeHarness, testkit::FakeVcs, FakeWorkProduct> {
    Fleet::assembled(crate::tests::daemon::fittings(home, FakeWorkProduct::changed(&[])))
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
    assert_eq!(keys, crate::vitals::KEYS, "every limit the page draws, with what ships");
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
