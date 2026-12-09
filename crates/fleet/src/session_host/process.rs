//! The process a hosted session runs in, behind one interface. Since 23.49.
//!
//! **Built to change**: a test plants a host that
//! answers with events, and a host elsewhere is a second implementation. What
//! it is asked to carry is a [`Start`] and what it gives back is a [`Process`]
//! and a stream of [`Heard`].
//!
//! **One live process per open session**, unlike a one-shot process per message: the
//! process stays up so another session's message can start a turn in it, and
//! Fleet ends it after a quiet spell and resumes it on the next message.
//!
//! **The process is a keeper's, not Fleet's** (`keeper.rs`): the agent runs
//! under `armada session-keep`, and Fleet holds a connection to it. A Fleet
//! that restarts finds the keeper again with [`Processes::reattach`].

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use adapter_traits::{DroneEvent, McpConfig};
use adapters::{HeadlessAgent, HostedHarness, HostedLaunch};
use ipc::SessionMode;
use tokio::sync::mpsc;

use crate::detach::Detached;
use crate::drone::{environment, HostPaths};

/// What one process of a session is started with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    /// The repository's root before the first write, the leased slot after.
    pub directory: String,
    /// The id Fleet minted, which the agent CLI is told to use.
    pub session: String,
    /// Whether a process of this session has run before.
    pub resuming: bool,
    /// The session whose conversation the first process starts as a copy of.
    pub forking: Option<String>,
    /// What every process of a fork is told it is. Read only with `forking`, which is refused without it.
    pub fork_note: Option<String>,
    /// The transcript line the copy ends at, included. Read only with `forking`. Since 23.79.
    pub fork_cut: Option<String>,
    /// What every process of the session inherits, appended to its system prompt: its
    /// predecessor's hand-over and the logbook.
    pub note: Option<String>,
    /// What another session addresses this one by.
    pub name: String,
    /// The CLI the process is: the Job's own, else the machine's.
    pub harness: HostedHarness,
    pub model: Option<String>,
    /// The models switched on when the process starts, which it and its subagents are held to.
    pub models: Vec<String>,
    pub effort: Option<String>,
    pub mode: SessionMode,
    /// Directories beyond the working one the session may read: where its
    /// attachments are kept.
    pub readable: Vec<String>,
    /// Whether the process may reach the connectors on the person's account: the served
    /// repository's `connectors`, on where there is no Manifest.
    pub connectors: bool,
    /// Tokens at which the process compacts its conversation: `tokens.compactionWindow` as it
    /// stood when the process started.
    pub compaction_window: i64,
    /// How long a subagent's prompt cache is held, `5m` or `1h`: `tokens.subagentCacheTtl` as it
    /// stood when the process started.
    pub subagent_cache_ttl: String,
    /// The skills the process is started without, never a repository's own nor Armada's.
    pub skills_off: Vec<String>,
    /// Whether the process is asked for its thinking summaries: `harness.thinkingSummaries` as it
    /// stood when the process started.
    pub thinking_summaries: bool,
    /// The Operator's own session, told its project's Operator prompt in place of a Job's rules.
    pub operator: Option<adapters::OperatorPrompt>,
    /// Each plugin's server the process holds beside Armada's door, by the plugin's name, with the command that starts
    /// it: the Job's project's plugins and the owner's own, as they stood when the process started.
    pub plugins: Vec<(String, Vec<String>)>,
    pub kit_servers: Vec<(String, ipc::ServerAddress)>,
}

/// What a process says, in the order it said it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    Events(Vec<DroneEvent>),
    /// The commands a line asked for or answered, as `adapters::session_runs` reads them.
    Ran(Vec<adapters::session_runs::Record>),
    /// What a subagent inside the process did, under the call that started it. Its words are not the
    /// agent's and are not drawn, but its reads, edits and commands are the session's work.
    Subagent { events: Vec<DroneEvent>, call: Option<String> },
    /// Subagents a line started: the call of each, the type it asked for, and whether it runs in the background.
    Spawned(Vec<adapters::SubagentCall>),
    /// What the stream's `init` line said the agent has: slash commands and
    /// skills, by name. Since 23.51.
    Commands(Vec<String>),
    /// Fleet is connected to a process that was already running, and `busy`
    /// says whether it was in the middle of a turn.
    Attached {
        busy: bool,
    },
    /// A `control_response`: what the process answered a control line Fleet wrote. Not a turn's.
    Answered(adapters::ControlAnswer),
    /// The process is gone, whoever ended it.
    Gone,
}

pub type Sink = mpsc::UnboundedSender<Heard>;

/// One live process.
pub trait Process: Send + Sync {
    fn pid(&self) -> Option<u32>;

    /// Queue one line on its input. Best effort: a process that is gone says
    /// so through [`Heard::Gone`].
    fn send(&self, line: String);

    /// End it and what it started.
    fn end(&self);

    /// The last of what it said on its error output, and how it ended, for a
    /// process that is gone. Empty where there is none.
    fn complaint(&self) -> String {
        String::new()
    }
}

/// Something that can start a session's process.
pub trait Processes: Send + Sync + 'static {
    fn start(&self, start: &Start, sink: Sink) -> Result<Arc<dyn Process>, String>;

    /// The process a Fleet before this one started for `session`, if it is
    /// still running. Nothing is restarted: the thread continues from what the
    /// process said while Fleet was away.
    fn reattach(&self, _session: &str, _sink: Sink) -> Option<Arc<dyn Process>> {
        None
    }

    /// What a Job given no harness runs on: `harness.agent`, where it is installed.
    fn default_harness(&self) -> HostedHarness {
        HostedHarness::AgentCli
    }

    /// Whether a Job may be started on `harness` on this machine.
    fn installed(&self, harness: HostedHarness) -> bool {
        harness == HostedHarness::AgentCli
    }

    /// Where the Codex CLI is installed, if it is: what its models are asked of.
    fn codex_path(&self) -> Option<String> {
        None
    }

    /// Codex was installed at `at` while Fleet ran: a Job may name it from now on.
    fn codex_installed_at(&self, _at: String) {}

    /// Every Codex Job started from now on runs through `proxy`, or on Codex's own account where
    /// it is `None`. A Job already running keeps what it started with.
    fn codex_through(&self, _proxy: Option<adapters::CodexProxy>) {}

    /// What Codex left in `session`'s thread after its turn: its account's windows and the context.
    /// **Blocking**: it reads a file.
    fn codex_reading(&self, _session: &str) -> Option<adapters::CodexReading> {
        None
    }

    /// `session` ended: what was written for its process alone goes.
    fn wound_up(&self, _session: &str) {}
}

/// The agent CLI, as a live process under Fleet.
pub struct ProcessHost {
    agent: HeadlessAgent,
    /// The `armada` binary that runs a session's keeper.
    exe: PathBuf,
    /// Where each session's keeper socket and spool are.
    keepers: PathBuf,
    door: PathBuf,
    path: String,
    home: String,
    user: String,
    /// What the agent's own builds may take: `crate::drone::HostPaths::width`.
    width: checks_runner::CheckWidth,
    port: u16,
    /// Where each Job's scratch folder is: `crate::scratch`.
    attachments: PathBuf,
    /// The Codex CLI, where it is installed: what a Job given it runs on in place of `agent`. Moved
    /// by an install from Bridge.
    codex: RwLock<Option<String>>,
    /// The proxy a Codex Job runs through, where Codex is signed in to one.
    codex_proxy: RwLock<Option<adapters::CodexProxy>>,
    /// What a Job given no harness runs on.
    harness: HostedHarness,
}

/// The verb the agent's door runs. **The program is this binary's own path**, which only Fleet's
/// file names: a repository's `.mcp.json` is committed and so names `armada` bare, and a bare name
/// is not on a Job's path where Fleet is an app's.
const DOOR_ARGS: &[&str] = &["mcp"];

/// The door's configuration file.
const DOOR_FILE: &str = "session-mcp.json";

/// Beside the door's file, the folder of one file per Job that holds plugins: the door and each plugin's server.
const JOB_SERVERS: &str = "session-mcp";

/// How long a keeper has to bind its socket.
const KEEPER_WITHIN: Duration = Duration::from_secs(10);

/// The longest a unix socket's path may be on macOS, less its terminator.
const SOCKET_PATH_MOST: usize = 103;

/// A Job's id as Fleet mints it, standing in for every one when a folder is measured.
const LONGEST_SESSION: &str = "00000000-0000-0000-0000-000000000000";

/// Where keepers go when the machine folder is too deep for a socket: `/tmp/armada-<user>/sessions`.
pub const PRIVATE_ROOT: &str = "/tmp";

/// Where each Job's keeper socket goes: `machine/sessions` while a socket there fits, so keepers
/// already running are found after an upgrade. A long username puts it past the limit, and then a
/// folder of this user's own under /tmp, which anyone may write to: Fleet refuses one it did not make
/// private, since a keeper's socket drives an agent. One refused there gives way to the user's own
/// temporary folder, which macOS makes for that user alone.
pub fn keepers_dir(machine: &Path, home: &Path, user: &str) -> Result<PathBuf, String> {
    keepers_dir_under(machine, home, user, Path::new(PRIVATE_ROOT), &std::env::temp_dir())
}

fn keepers_dir_under(machine: &Path, home: &Path, user: &str, root: &Path, own: &Path) -> Result<PathBuf, String> {
    let usual = machine.join("sessions");
    if fits(&usual) {
        keepers_made(&usual, home, root)?;
        return Ok(usual);
    }
    let private = root.join(format!("armada-{user}")).join("sessions");
    let refused = match keepers_made(&private, home, root) {
        Ok(()) => return Ok(private),
        Err(refused) => refused,
    };
    let own = own.join("armada-sessions");
    match fits(&own) && keepers_made(&own, home, root).is_ok() {
        true => Ok(own),
        false => Err(refused),
    }
}

fn fits(keepers: &Path) -> bool {
    keepers.join(format!("{LONGEST_SESSION}.sock")).as_os_str().len() <= SOCKET_PATH_MOST
}

/// Make the keepers' folder if it is gone, as /tmp's cleaning may leave it. One under `root` is made
/// 0700 and refused unless it is a folder owned by whoever owns `home` that nobody else may open.
pub fn keepers_made(keepers: &Path, home: &Path, root: &Path) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    let Some(private) = keepers.parent().filter(|_| keepers.starts_with(root)) else {
        return std::fs::create_dir_all(keepers).map_err(|why| why.to_string());
    };
    let made = |dir: &Path| match std::fs::DirBuilder::new().mode(0o700).create(dir) {
        Err(why) if why.kind() != std::io::ErrorKind::AlreadyExists => Err(format!("{}: {why}", dir.display())),
        _ => Ok(()),
    };
    made(private)?;
    let owner = std::fs::metadata(home).map_err(|why| format!("{}: {why}", home.display()))?.uid();
    let found = std::fs::symlink_metadata(private).map_err(|why| format!("{}: {why}", private.display()))?;
    if !found.is_dir() || found.uid() != owner || found.mode() & 0o777 != 0o700 {
        return Err(format!(
            "{} is not a folder only this user can open, so Fleet keeps no job sockets in it",
            private.display()
        ));
    }
    made(keepers)
}

impl ProcessHost {
    fn socket_of(&self, session: &str) -> Result<PathBuf, String> {
        let socket = self.keepers.join(format!("{session}.sock"));
        match socket.as_os_str().len() > SOCKET_PATH_MOST {
            true => Err(format!(
                "{} is too long for a socket path",
                socket.display()
            )),
            false => Ok(socket),
        }
    }

    pub fn on_this_machine(
        host: &crate::daemon::Host,
        width: checks_runner::CheckWidth,
    ) -> ProcessHost {
        ProcessHost {
            agent: HeadlessAgent::at(host.agent_binary.clone()),
            exe: std::env::current_exe().unwrap_or_else(|_| PathBuf::from("armada")),
            keepers: PathBuf::from(&host.keepers_dir),
            door: std::path::Path::new(&host.mcp_config).with_file_name(DOOR_FILE),
            path: host.path.clone(),
            home: host.home.clone(),
            user: host.user.clone(),
            width,
            port: host.port,
            attachments: PathBuf::from(&host.attachments_dir),
            codex: RwLock::new(host.codex_binary.clone()),
            codex_proxy: RwLock::new(host.codex_proxy.clone()),
            harness: host.harness,
        }
    }
}

impl ProcessHost {
    /// The agent's door file, naming this binary by its path.
    fn door_published(&self) -> Result<adapters::Published, std::io::Error> {
        adapters::publish_the_agents_door(&self.door, &self.exe.to_string_lossy(), DOOR_ARGS)
    }

    /// The servers file `start`'s process reads: the shared door's where it holds no plugin, else one of its own with
    /// the door and each plugin's server, written again at every start.
    fn servers_of(&self, start: &Start, kit: &[adapters::HostedMcpServer]) -> Result<PathBuf, String> {
        self.door_published().map_err(|why| why.to_string())?;
        if start.plugins.is_empty() && kit.is_empty() {
            return Ok(self.door.clone());
        }
        let own = job_servers_beside(&self.door, &start.session);
        adapters::publish_the_jobs_servers(&own, &self.exe.to_string_lossy(), DOOR_ARGS, &start.plugins, kit)
            .map_err(|why| format!("the job's plugins could not be given to it: {why}"))?;
        Ok(own)
    }
}

/// `session`'s own servers file, in [`JOB_SERVERS`] beside the door's file `door`.
fn job_servers_beside(door: &Path, session: &str) -> PathBuf {
    door.with_file_name(JOB_SERVERS).join(format!("{session}.json"))
}

/// What Fleet sets in the Operator's process and no Job's. The mod reads it as `ARMADA_DRONE` is read.
const OPERATOR_ENV: &str = "ARMADA_OPERATOR";

impl Processes for ProcessHost {
    fn start(&self, start: &Start, sink: Sink) -> Result<Arc<dyn Process>, String> {
        let scratch = crate::scratch::scratch_under(&self.attachments, &start.session);
        let _ = std::fs::create_dir_all(&scratch);
        let env = environment(
            HostPaths {
                path: &self.path,
                home: &self.home,
                user: &self.user,
                width: self.width,
            },
            &[],
        )
        // The id `armada worktree lease` holds a slot under, so Fleet ending
        // and resuming this process does not read as the lease's holder gone.
        .and_then(|env| env.and(adapters::leasing::Holder::SESSION_ENV, &start.session))
        .and_then(|env| env.and(crate::scratch::SCRATCH_ENV, &scratch.to_string_lossy()))
        // The mod's hooks read it, so the Operator is never held to a Job's `waiting_for`.
        .and_then(|env| match start.operator {
            Some(_) => env.and(OPERATOR_ENV, "1"),
            None => Ok(env),
        })
        .map_err(|why| why.said())?;
        let kit = start.kit_servers.iter().map(|(name, address)| {
            let headers_helper = match address {
                ipc::ServerAddress::Http { url } => adapters::McpHeaderKeys::command(&self.exe.to_string_lossy(), name, url)?,
                ipc::ServerAddress::Stdio { .. } => None,
            };
            Ok::<_, String>(adapters::HostedMcpServer {
                name: name.clone(),
                address: address.clone(),
                headers_helper,
            })
        }).collect::<Result<Vec<_>, _>>()?;
        let door = McpConfig::only_these(&self.servers_of(start, &kit)?.to_string_lossy())
            .map_err(|why| why.said())?;
        // A conversation resumed from another directory (a Session moving into
        // its slot) is not found by the CLI unless it is put where it looks. Codex finds its
        // thread by id from anywhere.
        if let Some(old) = start
            .forking
            .as_deref()
            .or(start.resuming.then_some(start.session.as_str()))
            .filter(|_| start.harness == HostedHarness::AgentCli)
        {
            adapters::terminal_thread::bring_conversation_to(&self.home, old, &start.directory)
                .map_err(|why| {
                    format!(
                        "the conversation would not follow into {}: {why}",
                        start.directory
                    )
                })?;
        }
        let hosted = HostedLaunch::at(
            &start.directory,
            &start.session,
            start.resuming,
            &start.name,
            start.model.as_deref(),
            start.effort.as_deref(),
            start.mode,
            door,
            env,
            &format!("http://127.0.0.1:{}/sessions/gate", self.port),
            start.readable.clone(),
        )
        .map_err(|why| why.to_string())?
        .limited_to(&start.models)
        .with_kit_servers(kit);
        let hosted = match (&start.forking, &start.fork_note) {
            (Some(old), note) => hosted
                .forking(old, note.as_deref().unwrap_or_default())
                .map_err(|why| why.to_string())?,
            (None, _) => hosted,
        };
        let hosted = match &start.fork_cut {
            Some(line) => hosted.cut_at(line).map_err(|why| why.to_string())?,
            None => hosted,
        };
        let hosted = match &start.note {
            Some(note) => hosted.noting(note),
            None => hosted,
        };
        let hosted = match &start.operator {
            Some(prompt) => hosted.as_operator(prompt.clone()),
            None => hosted,
        };
        let hosted = match start.connectors {
            true => hosted,
            false => hosted.without_connectors(),
        };
        let hosted = hosted.compacting_at(start.compaction_window).caching_subagents_for(&start.subagent_cache_ttl).without_skills(&start.skills_off);
        let hosted = match start.thinking_summaries {
            true => hosted.summarising_thinking(),
            false => hosted,
        };
        // The copy's plugin, when it holds one: a job gets the mod whether or not the person ever
        // installed it into their CLI.
        let plugin = crate::runtime::mod_dir(&self.home);
        let hosted = match plugin.join(adapters::MOD_INSTALLED_MANIFEST).is_file() {
            true => hosted
                .loading_mod(&plugin.join("armada").to_string_lossy())
                .map_err(|why| why.to_string())?,
            false => hosted,
        };
        // A Job's rust-analyzer stops compiling on save; the Operator has no slot to compile in.
        let hosted = match start.operator.is_none() && adapters::quiet_analyzer::official_enabled(&self.home) {
            true => {
                let quiet = adapters::quiet_analyzer::written_in(&crate::runtime::support_dir(&self.home))
                    .map_err(|why| format!("the quiet rust-analyzer plugin was not written: {why}"))?;
                hosted
                    .quieting_rust_analyzer(&quiet.to_string_lossy())
                    .map_err(|why| why.to_string())?
            }
            false => hosted,
        };
        keepers_made(&self.keepers, Path::new(&self.home), Path::new(PRIVATE_ROOT))?;
        let codex = self.codex_path();
        let proxy = self.codex_proxy.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let launch = match (start.harness, &codex) {
            (HostedHarness::Codex, Some(codex)) => {
                let thread = self.keepers.join(format!("{}.codex-thread", start.session));
                // A Job switched onto it starts a thread of its own, not one it left before.
                if !start.resuming {
                    let _ = std::fs::remove_file(&thread);
                }
                adapters::render_codex_through(
                    &hosted,
                    codex,
                    &self.exe.to_string_lossy(),
                    DOOR_ARGS,
                    &thread.to_string_lossy(),
                    proxy.as_ref(),
                )
            }
            (HostedHarness::Codex, None) => return Err(not_installed(start.harness)),
            (HostedHarness::AgentCli, _) => self.agent.render_hosted_session(&hosted),
        }
        .map_err(|why| why.to_string())?;
        let socket = self.socket_of(&start.session)?;
        let spool = self.keepers.join(format!("{}.spool", start.session));
        // **One keeper per Job**: one still running is adopted or stopped first.
        if let Some(stream) = super::keeper::make_way(&socket, KEEPER_WITHIN)? {
            return super::kept::attached(stream, self.agent.clone(), sink, &socket, &spool);
        }
        let log = spool.with_extension("log");
        let logged = fresh_log(&log).map_err(|why| format!("the agent's log could not be made: {why}"))?;
        let alone = super::keeper::ALONE_FOR.as_secs().to_string();
        let mut keeper = Detached::program(&self.exe)
            .arg("session-keep")
            .arg(&socket)
            .arg(&spool)
            .arg(&alone)
            .arg("--")
            .arg(launch.program())
            .args(launch.args())
            .in_directory(launch.directory())
            .in_environment(launch.environment())
            .outliving_fleet()
            .writing_output_to(&logged)
            .map_err(|why| why.to_string())?
            .spawn()
            .map_err(|why| format!("the agent would not start: {why}"))?;
        // A keeper binds within milliseconds. Polled, because the trait this
        // answers is not async, and bounded, so a keeper that died says so.
        let waited = std::time::Instant::now();
        let stream = loop {
            if let Some(stream) = super::kept::connect(&socket) {
                break stream;
            }
            if let Ok(Some(status)) = keeper.try_wait() {
                return Err(format!("the agent exited ({status}) before it came up"));
            }
            if waited.elapsed() > KEEPER_WITHIN {
                return Err(format!("the agent did not come up within {} seconds", KEEPER_WITHIN.as_secs()));
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        super::kept::attached(stream, self.agent.clone(), sink, &socket, &spool)
    }

    fn reattach(&self, session: &str, sink: Sink) -> Option<Arc<dyn Process>> {
        let socket = self.socket_of(session).ok()?;
        let spool = self.keepers.join(format!("{session}.spool"));
        // A keeper gone with lines nobody heard is played back once, and ends as it did. `armada-tt08`.
        let stream = super::kept::connect(&socket).or_else(|| super::keeper::left_behind(&spool))?;
        super::kept::attached(stream, self.agent.clone(), sink, &socket, &spool).ok()
    }

    fn default_harness(&self) -> HostedHarness {
        self.harness
    }

    fn installed(&self, harness: HostedHarness) -> bool {
        harness == HostedHarness::AgentCli || self.codex_path().is_some()
    }

    fn codex_path(&self) -> Option<String> {
        self.codex.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    fn codex_installed_at(&self, at: String) {
        *self.codex.write().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(at);
    }

    fn codex_through(&self, proxy: Option<adapters::CodexProxy>) {
        *self.codex_proxy.write().unwrap_or_else(std::sync::PoisonError::into_inner) = proxy;
    }

    /// Its own servers file goes, written again at its next start. `armada-nt3i`.
    fn wound_up(&self, session: &str) {
        let _ = std::fs::remove_file(job_servers_beside(&self.door, session));
    }

    fn codex_reading(&self, session: &str) -> Option<adapters::CodexReading> {
        let thread = std::fs::read_to_string(self.keepers.join(format!("{session}.codex-thread"))).ok();
        let mut reading = adapters::codex_reading(Path::new(&self.home), thread.as_deref())?;
        // The newest thread's windows are the account's all the same, but its context is not this Job's.
        if thread.is_none() {
            reading.context = None;
        }
        Some(reading)
    }
}

/// Why a Job given `harness` was not started, as the person reads it.
/// A start's log, empty and held for append: the keeper's own error and the agent's, which it writes
/// later, land in one file. **The last start's log is kept as `<id>.previous.log`**, since a start
/// that follows a death would otherwise wipe the line that says why the agent died.
fn fresh_log(log: &Path) -> std::io::Result<std::fs::File> {
    if std::fs::metadata(log).is_ok_and(|kept| kept.len() > 0) {
        std::fs::rename(log, log.with_extension(PREVIOUS_LOG))?;
    }
    std::fs::write(log, "")?;
    std::fs::OpenOptions::new().append(true).open(log)
}

/// The extension of the log a start before the last one left.
pub const PREVIOUS_LOG: &str = "previous.log";

pub fn not_installed(harness: HostedHarness) -> String {
    format!("{} is not installed on this Mac, so this Job cannot run on it. Install it, or pick another.", harness.name())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::tmp::TempDir;
    use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn a_start_keeps_the_last_starts_log_beside_its_own() {
        let dir = Short::new();
        let log = dir.0.join("job.log");
        std::fs::write(&log, "permission-prompt-tool not found\n").expect("the first start's log");
        let mut fresh = fresh_log(&log).expect("the second start's log");
        std::io::Write::write_all(&mut fresh, b"second\n").expect("written");
        assert_eq!(std::fs::read_to_string(&log).expect("read"), "second\n");
        let kept = dir.0.join("job.previous.log");
        assert_eq!(std::fs::read_to_string(&kept).expect("kept"), "permission-prompt-tool not found\n");
        std::fs::write(&log, "").expect("an empty start");
        fresh_log(&log).expect("a third start");
        assert_eq!(std::fs::read_to_string(&kept).expect("kept"), "permission-prompt-tool not found\n", "an empty log does not replace the kept one");
    }

    /// A short folder straight under /tmp, since a machine folder only fits a socket where its path is
    /// short, and the system temporary folder is not on macOS.
    struct Short(PathBuf);

    impl Short {
        fn new() -> Short {
            let path = PathBuf::from(format!("/tmp/ak-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            std::fs::create_dir_all(&path).expect("a short folder");
            Short(path)
        }
        /// A path under this folder whose socket path, `sessions/<id>.sock`, is `socket` bytes long.
        fn machine_for(&self, socket: usize) -> PathBuf {
            let own = "/sessions/".len() + LONGEST_SESSION.len() + ".sock".len();
            let wanted = socket - own - self.0.as_os_str().len() - 1;
            self.0.join("m".repeat(wanted))
        }
    }

    impl Drop for Short {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The door a Job's agent reads names the binary Fleet is, by its path: a bare `armada` is on no
    /// Job's path where Fleet is an app's.
    #[test]
    fn the_door_file_names_this_binary_by_its_path() {
        let home = TempDir::new();
        let exe = PathBuf::from("/Applications/Armada.app/Contents/Resources/bin/armada");
        let host = ProcessHost {
            agent: HeadlessAgent::at(String::from("the-agent")),
            exe: exe.clone(),
            keepers: home.path().join("sessions"),
            door: home.path().join(DOOR_FILE),
            path: String::new(),
            home: home.path().to_string_lossy().to_string(),
            user: String::from("someone"),
            width: checks_runner::CheckWidth::read(1),
            port: 1,
            attachments: home.path().join("attachments"),
            codex: RwLock::new(None),
            codex_proxy: RwLock::new(None),
            harness: HostedHarness::AgentCli,
        };

        host.door_published().expect("written");

        let written = std::fs::read_to_string(home.path().join(DOOR_FILE)).expect("the file");
        assert!(written.contains(&exe.to_string_lossy().to_string()), "{written}");
    }

    /// A Job that holds plugins reads a servers file of its own, with the door and each plugin's server; one that holds
    /// none reads the shared door's.
    #[test]
    fn a_job_holding_a_plugin_reads_the_door_and_the_plugins_server_from_a_file_of_its_own() {
        let home = TempDir::new();
        let exe = PathBuf::from("/opt/armada/bin/armada");
        let host = ProcessHost {
            agent: HeadlessAgent::at(String::from("the-agent")),
            exe: exe.clone(),
            keepers: home.path().join("sessions"),
            door: home.path().join(DOOR_FILE),
            path: String::new(),
            home: home.path().to_string_lossy().to_string(),
            user: String::from("someone"),
            width: checks_runner::CheckWidth::read(1),
            port: 1,
            attachments: home.path().join("attachments"),
            codex: RwLock::new(None),
            codex_proxy: RwLock::new(None),
            harness: HostedHarness::AgentCli,
        };
        let mut start = Start {
            directory: home.path().to_string_lossy().to_string(),
            session: String::from("s-plugins"),
            resuming: false,
            forking: None,
            fork_note: None,
            fork_cut: None,
            note: None,
            name: String::from("job"),
            harness: HostedHarness::AgentCli,
            model: None,
            models: Vec::new(),
            effort: None,
            mode: SessionMode::Ask,
            readable: Vec::new(),
            connectors: true,
            compaction_window: 0,
            subagent_cache_ttl: String::new(),
            skills_off: Vec::new(),
            thinking_summaries: false,
            operator: None,
            plugins: Vec::new(),
            kit_servers: Vec::new(),
        };

        assert_eq!(host.servers_of(&start, &[]), Ok(home.path().join(DOOR_FILE)));

        start.plugins = vec![(String::from("tickets"), vec![String::from("/opt/tickets-mcp"), String::from("--stdio")])];
        let own = host.servers_of(&start, &[]).expect("written");
        assert_eq!(own, home.path().join(JOB_SERVERS).join("s-plugins.json"));
        let written = std::fs::read_to_string(&own).expect("the file");
        assert!(written.contains(&exe.to_string_lossy().to_string()), "the door stays: {written}");
        assert!(written.contains(ipc::door::SERVER), "{written}");
        assert!(written.contains(r#""tickets""#) && written.contains("/opt/tickets-mcp") && written.contains("--stdio"), "{written}");
        let shared = std::fs::read_to_string(home.path().join(DOOR_FILE)).expect("the shared file");
        assert!(!shared.contains("tickets"), "another Job never sees this one's plugins: {shared}");

        // `armada-nt3i`: the file goes when the Job ends, and the shared door's stays.
        host.wound_up(&start.session);
        assert!(!own.exists(), "{} outlived its Job", own.display());
        assert!(home.path().join(DOOR_FILE).exists());
    }

    fn mode_of(path: &Path) -> u32 {
        std::fs::metadata(path).expect("the folder is there").mode() & 0o777
    }

    #[test]
    fn a_machine_folder_whose_sockets_fit_keeps_them_and_is_made() {
        let (short, root, home) = (Short::new(), TempDir::new(), TempDir::new());
        let machine = short.machine_for(SOCKET_PATH_MOST);

        let made = keepers_dir_under(&machine, home.path(), "nick", root.path(), &short.0);

        assert_eq!(made, Ok(machine.join("sessions")));
        assert!(machine.join("sessions").is_dir());
        assert!(!root.path().join("armada-nick").exists(), "nothing is made under the private root");
    }

    #[test]
    fn a_machine_folder_one_byte_too_deep_moves_to_a_private_folder_made_0700() {
        let (short, root, home) = (Short::new(), TempDir::new(), TempDir::new());
        let machine = short.machine_for(SOCKET_PATH_MOST + 1);

        let made = keepers_dir_under(&machine, home.path(), "nick", root.path(), &short.0);

        let private = root.path().join("armada-nick");
        assert_eq!(made, Ok(private.join("sessions")));
        assert_eq!(mode_of(&private), 0o700);
        assert_eq!(mode_of(&private.join("sessions")), 0o700);
        assert!(!machine.exists(), "the machine folder is not made");
    }

    #[test]
    fn a_private_folder_others_can_open_is_refused_for_the_users_own_temporary_folder() {
        let (short, root, home) = (Short::new(), TempDir::new(), TempDir::new());
        let machine = short.machine_for(SOCKET_PATH_MOST + 1);
        let open = root.path().join("armada-nick");
        std::fs::create_dir(&open).unwrap();
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();

        let made = keepers_dir_under(&machine, home.path(), "nick", root.path(), &short.0);

        assert_eq!(made, Ok(short.0.join("armada-sessions")));
        assert!(short.0.join("armada-sessions").is_dir());
        assert!(!open.join("sessions").exists(), "nothing is put in the open folder");
        assert_eq!(mode_of(&open), 0o755, "the open folder is left as it was");
    }

    #[test]
    fn an_open_private_folder_with_no_temporary_folder_that_fits_is_an_error_naming_it() {
        let (short, root, home) = (Short::new(), TempDir::new(), TempDir::new());
        let machine = short.machine_for(SOCKET_PATH_MOST + 1);
        let too_deep = short.0.join("t".repeat(80));
        let open = root.path().join("armada-nick");
        std::fs::create_dir(&open).unwrap();
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();

        let made = keepers_dir_under(&machine, home.path(), "nick", root.path(), &too_deep);

        let why = made.expect_err("no folder is safe");
        assert!(why.contains(&open.display().to_string()), "it names the open folder: {why}");
        assert!(!open.join("sessions").exists());
        assert!(!too_deep.exists());
    }

    #[test]
    fn a_private_folder_that_is_a_link_to_a_0700_folder_is_refused() {
        let (short, root, home, elsewhere) = (Short::new(), TempDir::new(), TempDir::new(), TempDir::new());
        let machine = short.machine_for(SOCKET_PATH_MOST + 1);
        let target = elsewhere.path().join("theirs");
        std::fs::create_dir(&target).unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o700)).unwrap();
        let link = root.path().join("armada-nick");
        symlink(&target, &link).unwrap();

        let made = keepers_dir_under(&machine, home.path(), "nick", root.path(), &short.0);

        assert_eq!(made, Ok(short.0.join("armada-sessions")));
        assert!(!target.join("sessions").exists(), "nothing is put where the link leads");
    }
}
