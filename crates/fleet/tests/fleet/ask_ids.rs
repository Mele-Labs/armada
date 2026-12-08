//! A call's id names its card row in a thread the store keeps, so a restarted Fleet never mints
//! one an earlier run minted (armada-c2bb).

use core_model::Timestamp;
use fleet::asks::{AskHold, Asks};
use ipc::{AskingToRun, ManifestId};

fn shell(command: &str) -> AskingToRun {
    let body = format!("{{\"tool_name\":\"Bash\",\"input\":{{\"command\":\"{command}\"}}}}");
    ipc::decode("a permission question", body.as_bytes()).expect("the fixture decodes")
}

fn calls(asks: &Asks, at: &Timestamp, count: usize) -> Vec<String> {
    let manifest = ManifestId::carried("armada");
    (0..count).map(|n| asks.minted(&manifest, &shell(&format!("ls {n}")), at).0.call).collect()
}

#[test]
fn a_fleet_restarted_mints_no_call_id_the_run_before_it_minted() {
    let hold = AskHold::of(std::time::Duration::from_secs(600));
    let first_start = Timestamp::from_rfc3339("2026-12-07T10:00:00.000Z");
    let before = calls(&Asks::holding_for(hold, &first_start), &first_start, 20);

    let restarted = Timestamp::from_rfc3339("2026-12-07T10:00:05.000Z");
    let after = calls(&Asks::holding_for(hold, &restarted), &restarted, 20);

    let repeated: Vec<&String> = after.iter().filter(|call| before.contains(call)).collect();
    assert!(repeated.is_empty(), "a restart minted ids its run before had: {repeated:?}");
    assert!(after.iter().all(|call| call.starts_with("call-")), "{after:?}");
}
