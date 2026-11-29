//! What the Vitals page reads off the operating system, from canned listings.

use crate::machine_vitals::{compile_cores, swap_usage, vm_pages, Processes, Starter};

/// Fleet's pid in the listing below.
const FLEET: u32 = 500;

/// A machine with one compile of each kind: an agent's `armada check`, a gate Check Fleet started, rust-analyzer's
/// check, and an agent's own `cargo build` under its keeper, which Fleet also started.
const LISTING: &str = "\
    1     0 142:26.76   0.6 launchd          /sbin/launchd
  500     1  12:00.00  85.0 armada           /Users/user/Library/Application Support/Armada/fleet/Armada Fleet.app/Contents/MacOS/armada serve
  600   500   0:01.00   0.0 armada           /Users/user/.local/bin/armada session-keep --session s1
  601   600   3:00.00   9.0 node             node agent
  602   601   0:00.10   0.0 zsh              /bin/zsh -c armada check test --changed
  603   602   0:00.50   0.1 armada           armada check test --changed
  604   603   0:00.20   0.1 cargo            /Users/user/.cargo/bin/cargo nextest run
  605   604   1:30.00 300.0 rustc            /Users/user/.rustup/toolchains/stable/bin/rustc --crate-name ipc
  700   500   0:00.30   0.0 cargo            cargo test -p fleet
  701   700   0:40.00 200.0 rustc            rustc --crate-name fleet
  800     1   5:00.00   1.0 rust-analyzer    /Users/user/.cargo/bin/rust-analyzer
  801   800   0:00.10   0.0 cargo            cargo check --workspace
  802   801   0:20.00 100.0 rustc            rustc --crate-name store
  900   601   0:00.10   0.0 cargo            cargo build
  901   900 1-00:00:10.00  50.0 rustc        rustc --crate-name api
  950     1   0:01.00   5.0 Google Chrome He /Applications/Google Chrome.app/Contents/MacOS/Google Chrome Helper rustc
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
fn cores_by_who_started_it_are_cpu_spent_between_two_readings_over_the_time_between() {
    let before = Processes::read(LISTING).compiles(FLEET);
    let later = LISTING.replace("   1:30.00 300.0 rustc ", "   1:40.00 300.0 rustc ").replace("   0:40.00 200.0 rustc ", "   0:45.00 200.0 rustc ");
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
