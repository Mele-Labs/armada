//! What the Vitals page reads off the operating system, from canned listings.

use std::collections::HashMap;

use crate::machine_vitals::{compile_cores, swap_usage, vm_pages, Keeper, Owner, Processes, Root, Starter, Work};

/// Fleet's pid in the listing below.
const FLEET: u32 = 500;

/// A machine with one compile of each kind: an agent's `armada check`, a gate Check Fleet started, rust-analyzer's
/// check, and an agent's own `cargo build` under its keeper, which Fleet also started.
const LISTING: &str = "\
    1     0 142:26.76   0.6  10240 launchd          /sbin/launchd
  500     1  12:00.00  85.0  10240 armada           /Users/user/Library/Application Support/Armada/fleet/Armada Fleet.app/Contents/MacOS/armada serve
  600   500   0:01.00   0.0  10240 armada           /Users/user/.local/bin/armada session-keep --session s1
  601   600   3:00.00   9.0  10240 node             node agent
  602   601   0:00.10   0.0  10240 zsh              /bin/zsh -c armada check test --changed
  603   602   0:00.50   0.1  10240 armada           armada check test --changed
  604   603   0:00.20   0.1  10240 cargo            /Users/user/.cargo/bin/cargo nextest run
  605   604   1:30.00 300.0  10240 rustc            /Users/user/.rustup/toolchains/stable/bin/rustc --crate-name ipc
  700   500   0:00.30   0.0  10240 cargo            cargo test -p fleet
  701   700   0:40.00 200.0  10240 rustc            rustc --crate-name fleet
  800     1   5:00.00   1.0  10240 rust-analyzer    /Users/user/.cargo/bin/rust-analyzer
  801   800   0:00.10   0.0  10240 cargo            cargo check --workspace
  802   801   0:20.00 100.0  10240 rustc            rustc --crate-name store
  900   601   0:00.10   0.0  10240 cargo            cargo build
  901   900 1-00:00:10.00  50.0  10240 rustc        rustc --crate-name api
  950     1   0:01.00   5.0  10240 Google Chrome He /Applications/Google Chrome.app/Contents/MacOS/Google Chrome Helper rustc
  short line
";

#[test]
fn a_compile_is_put_to_whoever_started_it_nearest_first_up_its_ancestry() {
    let table = Processes::read(LISTING);
    let compiles = table.compiles(FLEET);
    let starter = |pid: u32| compiles.get(&pid).map(|(starter, _)| *starter);
    assert_eq!(starter(605), Some(Starter::ArmadaCheck), "an agent's armada check, though Fleet started the agent");
    assert_eq!(starter(604), Some(Starter::ArmadaCheck));
    assert_eq!(starter(701), Some(Starter::FleetBuild));
    assert_eq!(starter(802), Some(Starter::RustAnalyzer));
    assert_eq!(starter(901), Some(Starter::BareCargo), "an agent's own cargo stops at its keeper, short of Fleet");
    assert_eq!(starter(950), None, "a name with a space is never a compiler's");
    assert_eq!(compiles.len(), 8);
    assert_eq!(compiles.get(&901).map(|(_, cpu)| *cpu), Some(86_410.));
}

#[test]
fn a_compile_sccaches_server_runs_is_put_to_whoever_started_the_client_that_asked() {
    let listing = format!(
        "{LISTING}\
  300     1   9:00.00   2.0  10240 sccache          /opt/homebrew/bin/sccache
  610   604   0:00.01   0.0  10240 sccache          /opt/homebrew/bin/sccache /Users/user/.rustup/toolchains/stable/bin/rustc --crate-name api --edition=2021 -C metadata=aa11
  611   300   0:12.00 400.0  10240 rustc            /Users/user/.rustup/toolchains/stable/bin/rustc --crate-name api --edition=2021 -C metadata=aa11
  710   700   0:00.01   0.0  10240 sccache          /opt/homebrew/bin/sccache rustc --crate-name api -C metadata=bb22
  711   300   0:03.00 100.0  10240 rustc            rustc --crate-name api -C metadata=bb22
  712   300   0:01.00  50.0  10240 rustc            rustc --crate-name store -C metadata=cc33
"
    );
    let table = Processes::read(&listing);
    let compiles = table.compiles(FLEET);
    let starter = |pid: u32| compiles.get(&pid).map(|(starter, _)| *starter);
    assert_eq!(starter(611), Some(Starter::ArmadaCheck), "the client is under an agent's armada check");
    assert_eq!(starter(711), Some(Starter::FleetBuild), "one crate, another unit: the client under Fleet's own cargo test");
    assert_eq!(starter(712), Some(Starter::BareCargo), "no client asked for this unit");
    let uses = table.uses(FLEET, &HashMap::new());
    // 604, 605 and 701 as before, and now 611 under nextest and 711 under cargo test: the server's are no longer Other's.
    let tests = uses[&Owner::Fleet].work.get(&Work::Tests).copied().unwrap_or_default();
    assert!((tests - 10.001).abs() < 1e-9, "{tests}");
}

#[test]
fn cores_by_who_started_it_are_cpu_spent_between_two_readings_over_the_time_between() {
    let before = Processes::read(LISTING).compiles(FLEET);
    let later = LISTING.replace("   1:30.00 300.0  10240 rustc ", "   1:40.00 300.0  10240 rustc ").replace("   0:40.00 200.0  10240 rustc ", "   0:45.00 200.0  10240 rustc ");
    let mut now = Processes::read(&later).compiles(FLEET);
    // A compile that started since counts whole.
    now.insert(999, (Starter::RustAnalyzer, 2.5));
    let cores = compile_cores(&before, &now, 5.);
    assert_eq!(cores.get(&Starter::ArmadaCheck).copied(), Some(2.));
    assert_eq!(cores.get(&Starter::FleetBuild).copied(), Some(1.));
    assert_eq!(cores.get(&Starter::RustAnalyzer).copied(), Some(0.5));
    assert_eq!(cores.get(&Starter::BareCargo).copied(), Some(0.));
}

#[test]
fn busy_cores_and_fleets_own_cpu_come_off_the_same_listing() {
    let table = Processes::read(LISTING);
    assert!((table.busy_cores() - 7.508).abs() < 1e-9, "{}", table.busy_cores());
    assert_eq!(table.cpu_of(FLEET), Some(720.));
}

#[test]
fn swap_and_memory_are_read_off_sysctl_and_vm_stat() {
    let gib = 1024 * 1024 * 1024;
    assert_eq!(swap_usage("total = 8192.00M  used = 6912.00M  free = 1280.00M  (encrypted)"), Some((8 * gib, 27 * gib / 4)));
    let pages = vm_pages(
        "Mach Virtual Memory Statistics: (page size of 16384 bytes)\n\
         Pages free:                                     9162.\n\
         Pages wired down:                             65536.\n\
         Pages purgeable:                                  0.\n\
         Anonymous pages:                             131072.\n\
         Pages occupied by compressor:                 65536.\n",
    )
    .expect("reads");
    assert_eq!((pages.used, pages.compressed), (4 * gib, gib));
}

/// Fleet at 500 with two Jobs' keepers, an agent's terminal, a Check bay car and a walk build Fleet runs, and an app of
/// the person's own. Resident memory is in KiB, as `ps` says it.
const JOBS: &str = "\
    1     0   0:10.00   1.0    4096 launchd          /sbin/launchd
  500     1   9:00.00  50.0  900000 armada           /Applications/Armada.app/Contents/MacOS/armada serve
  600     1   0:01.00   0.0    2048 armada           /Applications/Armada.app/Contents/MacOS/armada session-keep /private/tmp/armada-keepers/job-a.sock /private/tmp/armada-keepers/job-a.spool 600 -- claude
  601   600   3:00.00  40.0  500000 claude           claude --session job-a
  602   601   0:00.10   0.0    8192 cargo            /Users/user/.cargo/bin/cargo +stable check --workspace
  603   602   1:30.00 300.0 1000000 rustc            rustc --crate-name ipc
  700     1   0:01.00   0.0    2048 armada           /Applications/Armada.app/Contents/MacOS/armada session-keep /private/tmp/armada-keepers/job-b.sock /private/tmp/armada-keepers/job-b.spool 600 -- claude
  701   700   1:00.00  20.0  400000 claude           claude --session job-b
  710     1   0:00.10   0.0    2048 armada           /Applications/Armada.app/Contents/MacOS/armada terminal-keep /private/tmp/armada-keepers/1a2b3c4d-t1.sock /private/tmp/x.spool 600 80 24 /tmp
  711   710   0:00.10   0.0    4096 zsh              -zsh
  712   711   0:00.10   0.0    8192 cargo            cargo nextest run -p fleet
  713   712   0:09.00  90.0  300000 fleet-1a2b3c4d5e /Users/user/slot-2/target/debug/deps/fleet-1a2b3c4d5e --exact a_test
  800   500   0:00.10   0.0    8192 cargo            cargo check --workspace
  801   800   0:40.00 200.0  700000 rustc            rustc --crate-name fleet
  810   500   0:00.10   0.0    8192 cargo            cargo build -p bridge-native
  811   810   0:40.00 100.0  600000 rustc            rustc --crate-name bridge_native
  820   500   0:00.10   1.0   20000 node             node server.js
  950     1   0:01.00  25.0 2000000 Google Chrome He /Applications/Google Chrome.app/Contents/MacOS/Google Chrome Helper rustc
";

#[test]
fn a_keeper_is_named_by_its_sockets_stem_whatever_folder_it_is_in() {
    let mut keepers = Processes::read(JOBS).keepers();
    keepers.sort_by_key(|(pid, _)| *pid);
    assert_eq!(keepers, vec![(600, Keeper::Session("job-a".into())), (700, Keeper::Session("job-b".into())), (710, Keeper::Terminal("1a2b3c4d-t1".into()))]);
}

#[test]
fn what_fleet_started_is_under_it_and_an_agent_under_its_keeper_is_not() {
    let mut under = Processes::read(JOBS).under(500);
    under.sort_unstable();
    assert_eq!(under, vec![800, 801, 810, 811, 820]);
}

#[test]
fn every_process_is_put_to_the_nearest_job_up_its_ancestry_else_fleet_else_other_and_they_add_up_to_the_machine() {
    let table = Processes::read(JOBS);
    let root = |job: &str, walk_build: bool| Root { job: job.into(), walk_build };
    let roots = HashMap::from([(600, root("job-a", false)), (700, root("job-b", false)), (710, root("job-b", false)), (800, root("job-b", false)), (810, root("job-a", true))]);
    let uses = table.uses(500, &roots);
    let cores = |owner: Owner| uses.get(&owner).map_or(0., |one| one.cores);
    assert!((cores(Owner::Job("job-a".into())) - 4.4).abs() < 1e-9, "its agent and cargo check, and the walk build Fleet runs for it");
    assert!((cores(Owner::Job("job-b".into())) - 3.1).abs() < 1e-9, "its agent, its terminal's tests and its Check bay car");
    assert!((cores(Owner::Fleet) - 0.51).abs() < 1e-9, "Fleet itself and the server it started for nobody");
    assert!((cores(Owner::Other) - 0.26).abs() < 1e-9);
    let total: f64 = uses.values().map(|one| one.cores).sum();
    assert!((total - table.busy_cores()).abs() < 1e-9, "the owners add up to the machine");
    let job_a = &uses[&Owner::Job("job-a".into())];
    assert_eq!(job_a.resident, (2048 + 500_000 + 8192 + 1_000_000 + 8192 + 600_000) * 1024);
    assert_eq!(job_a.busiest(), Some(Work::CargoCheck), "three cores checking against one building its walk");
    assert_eq!(job_a.work.get(&Work::WalkBuild).copied(), Some(1.));
    let job_b = &uses[&Owner::Job("job-b".into())];
    assert_eq!(job_b.busiest(), Some(Work::CargoCheck), "the car's two cores over the test binary's 0.9");
    assert!((job_b.work[&Work::Tests] - 0.9).abs() < 1e-9, "a test binary under a target folder, and the cargo nextest above it");
    assert_eq!(uses[&Owner::Other].busiest(), None, "a name with a space is never a compiler's");
}

#[test]
fn a_compile_with_no_cpu_still_says_what_the_job_is_doing() {
    let stopped = JOBS.replace("1:30.00 300.0 1000000 rustc", "1:30.00   0.0 1000000 rustc");
    let roots = HashMap::from([(600, Root { job: "job-a".into(), walk_build: false })]);
    let uses = Processes::read(&stopped).uses(500, &roots);
    assert_eq!(uses[&Owner::Job("job-a".into())].busiest(), Some(Work::CargoCheck), "a build held in its turn is still the Job's work");
    let idle = JOBS.lines().filter(|line| !line.contains(" 602 ") && !line.contains(" 603 ")).collect::<Vec<_>>().join("\n");
    let uses = Processes::read(&idle).uses(500, &roots);
    assert_eq!(uses[&Owner::Job("job-a".into())].busiest(), None, "an agent with nothing building");
}
