//! A reading and a change as the store keeps them, and back as the wire carries them.

use ipc::{CompileCores, LimitChange, LimitChangedBy, SettingValue, VitalsDoing, VitalsReading, VitalsShare, VitalsWho};
use store::{KeptChanger, KeptLimitChange, KeptShare, KeptVitals, KeptWho};

pub(super) fn kept(reading: &VitalsReading) -> KeptVitals {
    KeptVitals {
        at_ms: reading.at_ms,
        load: [reading.load1, reading.load5, reading.load15],
        busy_cores: reading.busy_cores,
        pressure: reading.pressure,
        memory_used_gb: reading.memory_used_gb,
        compressed_gb: reading.compressed_gb,
        swap_used_gb: reading.swap_used_gb,
        swap_total_gb: reading.swap_total_gb,
        disk_free_gib: reading.disk_free_gib,
        fleet_cpu_percent: reading.fleet_cpu_percent,
        check_slots_in_use: reading.check_slots_in_use,
        check_slots: reading.check_slots,
        checks_waiting: reading.checks_waiting,
        longest_wait_seconds: reading.longest_wait_seconds,
        compiler_tokens_in_use: reading.compiler_tokens_in_use,
        compiler_pool: reading.compiler_pool,
        drones_working: reading.drones_working,
        compile_cores: reading.compile_cores.map(|cores| [cores.armada_check, cores.fleet_build, cores.rust_analyzer, cores.bare_cargo]),
        by_job: reading.by_job.iter().map(share_kept).collect(),
        by_job_ms: reading.by_job_ms,
        by_job_skipped: reading.by_job_skipped,
    }
}

/// Each `VitalsDoing` as the wire spells it, which is how the store keeps it.
const DOINGS: [(VitalsDoing, &str); 5] = [
    (VitalsDoing::CargoCheck, "cargo_check"),
    (VitalsDoing::CargoBuild, "cargo_build"),
    (VitalsDoing::Tests, "tests"),
    (VitalsDoing::WalkBuild, "walk_build"),
    (VitalsDoing::Agent, "agent"),
];

fn share_kept(share: &VitalsShare) -> KeptShare {
    let who = match &share.who {
        VitalsWho::Job { session_id, title } => KeptWho::Job { id: session_id.clone(), title: title.clone() },
        VitalsWho::Fleet => KeptWho::Fleet,
        VitalsWho::OtherApps => KeptWho::OtherApps,
    };
    let doing = share.doing.and_then(|doing| DOINGS.iter().find(|(one, _)| *one == doing)).map(|(_, said)| said.to_string());
    KeptShare { who, cores: share.cores, memory_gb: share.memory_gb, doing }
}

/// A `doing` this build does not know is read as idle.
fn share_wire(kept: &KeptShare) -> VitalsShare {
    let who = match &kept.who {
        KeptWho::Job { id, title } => VitalsWho::Job { session_id: id.clone(), title: title.clone() },
        KeptWho::Fleet => VitalsWho::Fleet,
        KeptWho::OtherApps => VitalsWho::OtherApps,
    };
    let doing = kept.doing.as_deref().and_then(|said| DOINGS.iter().find(|(_, one)| *one == said).map(|(doing, _)| *doing));
    VitalsShare { who, cores: kept.cores, memory_gb: kept.memory_gb, doing }
}

pub(super) fn wire(kept: &KeptVitals) -> VitalsReading {
    VitalsReading {
        at_ms: kept.at_ms,
        load1: kept.load[0],
        load5: kept.load[1],
        load15: kept.load[2],
        busy_cores: kept.busy_cores,
        pressure: kept.pressure,
        memory_used_gb: kept.memory_used_gb,
        compressed_gb: kept.compressed_gb,
        swap_used_gb: kept.swap_used_gb,
        swap_total_gb: kept.swap_total_gb,
        disk_free_gib: kept.disk_free_gib,
        fleet_cpu_percent: kept.fleet_cpu_percent,
        check_slots_in_use: kept.check_slots_in_use,
        check_slots: kept.check_slots,
        checks_waiting: kept.checks_waiting,
        longest_wait_seconds: kept.longest_wait_seconds,
        compiler_tokens_in_use: kept.compiler_tokens_in_use,
        compiler_pool: kept.compiler_pool,
        drones_working: kept.drones_working,
        compile_cores: kept.compile_cores.map(|[armada_check, fleet_build, rust_analyzer, bare_cargo]| CompileCores {
            armada_check,
            fleet_build,
            rust_analyzer,
            bare_cargo,
        }),
        by_job: kept.by_job.iter().map(share_wire).collect(),
        by_job_ms: kept.by_job_ms,
        by_job_skipped: kept.by_job_skipped,
    }
}

pub(super) fn change(kept: &KeptLimitChange) -> LimitChange {
    LimitChange {
        id: kept.id,
        at_ms: kept.at_ms,
        key: kept.key.clone(),
        from: SettingValue::Integer(kept.from),
        to: SettingValue::Integer(kept.to),
        by: match &kept.by {
            KeptChanger::Owner => LimitChangedBy::Owner,
            KeptChanger::Job { id, title } => LimitChangedBy::Job { session_id: id.clone(), title: title.clone() },
            KeptChanger::Agent => LimitChangedBy::Agent,
        },
        undoes: kept.undoes,
        undone_by: kept.undone_by,
    }
}
