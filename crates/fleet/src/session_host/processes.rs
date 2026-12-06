//! The processes a Job started, what they load the machine with, and ending them.
//!
//! **Ownership is [`Fleet::started_by`]'s**: the agent's process tree, and whatever runs a file from
//! a directory the Job holds. Every reading shells out, and one that fails is no reading, never an
//! error.

use std::collections::HashMap;
use std::process::Command;
use std::time::Duration;


use crate::daemon::Fleet;

/// How long a process is given after `TERM` before it is `KILL`ed.
pub const GRACE: Duration = Duration::from_secs(2);

/// One process a Job started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub command: String,
    /// The TCP port it listens on, if it does.
    pub port: Option<u16>,
}

/// What a Job's processes and its slot take. `None` where the reading could not be made.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Load {
    pub cpu_percent: Option<f32>,
    pub memory_bytes: Option<u64>,
    pub disk_bytes: Option<u64>,
}

/// `(pid, command)` for each line of `ps -axo pid=,command=`.
pub fn listed(listing: &str) -> Vec<(u32, String)> {
    listing
        .lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let (pid, command) = line.split_once(' ')?;
            Some((pid.parse().ok()?, command.trim().to_string()))
        })
        .collect()
}

/// `(pid, cpu percent, resident bytes)` for each line of `ps -o pid=,pcpu=,rss=`; `rss` is in KiB.
pub fn loads(listing: &str) -> Vec<(u32, f32, u64)> {
    listing
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid = fields.next()?.parse().ok()?;
            let cpu = fields.next()?.parse().ok()?;
            let kib: u64 = fields.next()?.parse().ok()?;
            Some((pid, cpu, kib * 1024))
        })
        .collect()
}

/// The bytes in `du -sk`'s first line.
pub fn disk(listing: &str) -> Option<u64> {
    let kib: u64 = listing.split_whitespace().next()?.parse().ok()?;
    Some(kib * 1024)
}

/// The bytes `sysctl -n hw.memsize` printed.
pub fn memory_of(listing: &str) -> Option<u64> {
    listing.trim().parse().ok()
}

/// The size of the volume in `df -k`'s second line: its second field, in KiB.
pub fn volume_of(listing: &str) -> Option<u64> {
    let kib: u64 = listing.lines().nth(1)?.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib * 1024)
}

/// What `command` printed, if it ran and succeeded.
fn printed(program: &str, args: &[&str]) -> Option<String> {
    let said = Command::new(program).args(args).output().ok()?;
    said.status.success().then(|| String::from_utf8_lossy(&said.stdout).into_owned())
}

impl Fleet {
    /// The processes the session started and that still run, its agent, its keeper and Fleet itself
    /// left out; the keeper by [`Self::started_by`].
    /// Blocking: it runs `ps` and `lsof`.
    pub fn processes_of(&self, id: &str, held: &[String]) -> Vec<Process> {
        let Some(table) = printed("ps", &["-axo", "pid=,command="]) else {
            return Vec::new();
        };
        let started = self.started_by(id, held);
        let agents = self.tree_roots(id);
        let ours = std::process::id();
        let mut found: Vec<(u32, String)> = listed(&table)
            .into_iter()
            .filter(|(pid, _)| *pid != ours && !agents.contains(pid) && started(*pid))
            .collect();
        found.sort_by_key(|(pid, _)| *pid);
        let ports: HashMap<u32, u16> = adapters::leasing::listening_ports().into_iter().collect();
        found
            .into_iter()
            .map(|(pid, command)| Process { pid, command, port: ports.get(&pid).copied() })
            .collect()
    }

    /// What `processes` and the folder `slot` take. Blocking.
    pub fn load_of(&self, processes: &[Process], slot: &str) -> Load {
        let reading = (!processes.is_empty())
            .then(|| {
                let pids: Vec<String> = processes.iter().map(|one| one.pid.to_string()).collect();
                printed("ps", &["-o", "pid=,pcpu=,rss=", "-p", &pids.join(",")])
            })
            .flatten()
            .map(|said| loads(&said));
        Load {
            cpu_percent: reading.as_ref().map(|all| all.iter().map(|(_, cpu, _)| cpu).sum()),
            memory_bytes: reading.as_ref().map(|all| all.iter().map(|(_, _, bytes)| bytes).sum()),
            disk_bytes: printed("du", &["-sk", slot]).and_then(|said| disk(&said)),
        }
    }

    /// The machine's memory and the size of the volume `slot` is on, to set a [`Load`] against. Blocking.
    pub fn machine_of(slot: &str) -> (Option<u64>, Option<u64>) {
        (
            printed("sysctl", &["-n", "hw.memsize"]).and_then(|said| memory_of(&said)),
            printed("df", &["-k", slot]).and_then(|said| volume_of(&said)),
        )
    }

    /// End the servers the session started in the slots it gave back: a process of its own that
    /// listens on a port and works inside one of `slots`. **A server run from a plain shell line has
    /// no `start_server` record**, so it kept its port and its file watcher in the slot the next
    /// holder took (armada-2340). A process with no port, such as the shell running the call that
    /// gave the slot back, is left. Blocking: it runs `ps` and `lsof`.
    pub fn servers_ended_in(&self, id: &str, slots: &[String]) {
        if slots.is_empty() {
            return;
        }
        let under: Vec<std::path::PathBuf> =
            slots.iter().map(|slot| std::fs::canonicalize(slot).unwrap_or_else(|_| slot.into())).collect();
        let pids: Vec<u32> = self
            .processes_of(id, slots)
            .into_iter()
            .filter(|one| one.port.is_some())
            .filter(|one| {
                adapters::leasing::working_directory(one.pid)
                    .is_some_and(|cwd| under.iter().any(|slot| cwd.starts_with(slot)))
            })
            .inspect(|one| eprintln!("job {id}: gave its slot back, so server pid {} is ended: {}", one.pid, one.command))
            .map(|one| one.pid)
            .collect();
        if !pids.is_empty() {
            adapters::leasing::end_pids(&pids, GRACE);
        }
    }

    /// End what the session started and left running: `TERM`, then `KILL` after a short wait.
    /// The listing is read now, while the agent's tree still stands, and the ending runs on a
    /// blocking thread; a no-op where `ps` will not answer. Call within a runtime.
    pub fn processes_ended(&self, id: &str, held: &[String]) {
        let processes = self.processes_of(id, held);
        // Named in the log, so a process that vanished at a close can be traced to it.
        for one in &processes {
            eprintln!("job {id}: closed, so pid {} is ended: {}", one.pid, one.command);
        }
        let pids: Vec<u32> = processes.into_iter().map(|one| one.pid).collect();
        if !pids.is_empty() {
            tokio::task::spawn_blocking(move || adapters::leasing::end_pids(&pids, GRACE));
        }
    }
}
