//! `armada mcp` — the agent's door, from the side an agent stands on.
//!
//! **Both halves of publishing it are here**: [`publish`] writes the entry into
//! a repository's own `.mcp.json` when Fleet starts, and [`speak`] is the
//! program that entry names. `api::door` is the door itself; this is its
//! audience.
//!
//! Three things decide whether a session is answered — the runtime file, the
//! repository the caller stands in, and the Manifest Fleet says it serves. The
//! second is a walk up from this process's own working directory, ending at a
//! repository root or the home directory, and every call names what it found
//! as `?manifest_id=`. No Job id is a request field on any tool.
//!
//! **None of it is authentication.** The listener is loopback with nothing in
//! front of it, so this selects a Manifest rather than granting one.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use config::Manifest;
use fleet::runtime::{self, Presence, ReadError, Staleness};
use ipc::door::{Answered, Asked};
use ipc::{ManifestSummary, ProtocolId};

use crate::loopback::Loopback;
use crate::setup::MANIFEST;

/// Register the door in `root`'s own agent configuration.
///
/// Written when Fleet starts, because that is the moment Armada knows a
/// repository is one it serves. The entry carries no port — [`speak`] finds
/// that — so the file is written once and does not move again, which is what
/// makes it a file a repository can commit rather than a diff every boot.
pub fn publish(root: &Path) -> Result<adapters::Published, std::io::Error> {
    adapters::publish_the_agents_door(
        &root.join(adapters::REPOSITORY_CONFIG),
        PROGRAM,
        &[crate::cli::MCP],
    )
}

/// The program a repository's configuration names.
///
/// **Bare, not this process's own path.** An absolute path would pin the entry
/// to where this binary happens to sit and make the file useless in another
/// checkout; a bare name is resolved on the agent's own `PATH`, which is where
/// the person running that agent installed `armada`.
const PROGRAM: &str = "armada";

/// Relay this session, or serve it the reason it cannot be relayed.
///
/// **A refusal is served, never exited.** A server that fails to start shows
/// its person a red line and shows the model nothing at all, so every answer
/// below — including "Armada is not running" — is an MCP session that opened.
pub fn speak() -> ExitCode {
    let hosted = std::env::var(adapters::leasing::Holder::SESSION_ENV).is_ok();
    let patience = if hosted { RESTART_PATIENCE } else { std::time::Duration::ZERO };
    match reached_patiently(patience, RESTART_POLL, reached) {
        Ok(reached) => {
            if let Some(said) = &reached.adopted {
                eprintln!("armada mcp: {said}");
            }
            let said = said_at_handshake(reached.adopted.as_deref(), |name| std::env::var(name).ok());
            carried(&reached.fleet, &reached.door, said.as_deref(), hosted)
        }
        Err(why) => {
            // Said on stderr as well, once: the person who started the session
            // reads their client's log, and the model reads the handshake.
            eprintln!("armada mcp: {why}");
            mute(&why)
        }
    }
}

/// What a caller that reached a Fleet holds: the Fleet, the door path naming its Manifest, what
/// the walk adopted, and the Manifest it stands in, where it stands in one.
///
/// **Shared by the relay and by `armada job`**, so the two find Fleet, refuse a stale port and scope
/// themselves to a Manifest by one piece of code.
pub(crate) struct Reached {
    pub(crate) fleet: Loopback,
    pub(crate) door: String,
    pub(crate) adopted: Option<String>,
    pub(crate) standing: Option<Standing>,
}

/// The Fleet this session may talk to, the door path naming its Manifest, and
/// what the walk adopted — or the sentence saying why there is not one.
pub(crate) fn reached() -> Result<Reached, String> {
    let cwd = std::env::current_dir()
        .map_err(|why| format!("the working directory could not be read: {why}"))?;
    let session = std::env::var(adapters::leasing::Holder::SESSION_ENV).ok();
    let found = standing_in(&cwd).or_else(|why| served_here(&cwd).ok_or(why));
    let door = door_for(found, session.as_deref())?;
    let adopted = match &door {
        Door::Within(standing) => standing.adopted(),
        Door::WithoutAManifest => None,
    };
    let at = runtime::machine_path().map_err(|why| why.to_string())?;
    let fleet = Loopback::at(listening(runtime::read(&at), &at)?);
    // **The one refusal the walk changes the meaning of.** Being told the
    // Manifest is the wrong one is confusing to a session that does not know it
    // resolved upward, so where it did, that is said first.
    let door = door_served(door, session.as_deref(), |id| {
        serving(id, &fleet).map_err(|why| match &adopted {
            Some(said) => format!("{said} {why}"),
            None => why,
        })
    })?;
    answering(&fleet)?;
    Ok(match door {
        Door::Within(standing) => Reached {
            fleet,
            door: api::door_within(standing.id()),
            adopted,
            standing: Some(standing),
        },
        Door::WithoutAManifest => Reached {
            fleet,
            door: api::door_without_a_manifest(),
            adopted: None,
            standing: None,
        },
    })
}

/// Which door a relay posts to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Door {
    Within(Standing),
    /// A session Fleet hosts, in a root with no `armada.yml` (Setup's) or one this Fleet does not serve.
    WithoutAManifest,
}

/// **A session Fleet started is relayed even where there is no Manifest**,
/// because its `--permission-prompt-tool` is on this door and a door with no
/// tools ends the session at its first call. Fleet places it by connection and
/// serves it its own acts only. Anything else with no Manifest is refused here.
pub(crate) fn door_for(
    standing: Result<Standing, String>,
    session: Option<&str>,
) -> Result<Door, String> {
    match (standing, session.map(str::trim).filter(|id| !id.is_empty())) {
        (Ok(standing), _) => Ok(Door::Within(standing)),
        (Err(_), Some(_)) => Ok(Door::WithoutAManifest),
        (Err(why), None) => Err(why),
    }
}

/// [`door_for`] again, once Fleet has said whether it serves the Manifest found.
/// **A session Fleet started, standing in a Manifest this Fleet does not serve,
/// is relayed as one standing in none**, for the same reason: its permission tool
/// is on this door (armada-fi4i).
pub(crate) fn door_served(
    door: Door,
    session: Option<&str>,
    serves: impl FnOnce(&str) -> Result<(), String>,
) -> Result<Door, String> {
    match door {
        Door::Within(standing) => door_for(serves(standing.id()).map(|()| standing), session),
        without => Ok(without),
    }
}

/// The Manifest a session resolved to, and where it was found.
///
/// **Carries the walk, not just its answer.** A session that resolved through an
/// ancestor is a session about a repository the person may not have thought they
/// were standing in, so the root it settled on is a value rather than something
/// only the search knew.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    id: String,
    root: PathBuf,
    /// Where the session actually started, when that is not [`Standing::root`].
    /// `None` is the ordinary case: a client reads the `.mcp.json` beside the
    /// `armada.yml`, so most sessions open at a root already.
    started: Option<PathBuf>,
}

impl Standing {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// What to add to the handshake where an ancestor was adopted. `None` where
    /// the session opened in the repository it is being answered about, because
    /// there is nothing to disclose.
    pub fn adopted(&self) -> Option<String> {
        let started = self.started.as_ref()?;
        Some(format!(
            "This job was started in {}, which has no {MANIFEST} of its own; it was resolved \
             upward to the repository at {}, and every answer here is about that one.",
            started.display(),
            self.root.display()
        ))
    }
}

/// The Manifest the caller is standing in, or the nearest one above it.
///
/// **The walk starts at the process's own working directory and nothing may
/// hand it another.** A directory a caller supplies is a directory a caller
/// chose, and a longer search does not relax that — this takes `cwd` so a test
/// can plant one, and [`speak`] is the only caller that can obtain it.
pub fn standing_in(cwd: &Path) -> Result<Standing, String> {
    found_in(cwd, std::env::var_os("HOME").map(PathBuf::from).as_deref())
}

/// The marker that ends a walk at a repository it did not start in.
///
/// A file in a worktree and a directory in a checkout, so `exists` rather than
/// `is_dir`: both are a repository root, and a Job's worktree is the first.
const REPOSITORY: &str = ".git";

/// The walk, with its ceiling handed in.
///
/// **Three things end it, and the first two are the point.** A repository root
/// with no Manifest is a repository Armada has not been set up for, and walking
/// past it would answer a session about the *parent* repository — a directory
/// nobody in that session is working in. The ceiling is the home directory,
/// because an `armada.yml` sitting there would otherwise be adopted by every
/// session anywhere under it. The filesystem root is the third and is only
/// reached from outside a home directory at all.
pub(crate) fn found_in(cwd: &Path, ceiling: Option<&Path>) -> Result<Standing, String> {
    let mut at = cwd;
    loop {
        if at.join(MANIFEST).is_file() {
            return read_at(at, cwd);
        }
        if at.join(REPOSITORY).exists() {
            // **A slot or a Job's worktree is its repository's own checkout**, and a Manifest
            // the root keeps out of git is not in it: a session Fleet moved into a work repository
            // slot lost every tool but its own seven (16 Oct 2026).
            if let Some(root) = checkout_root(at).filter(|root| root.join(MANIFEST).is_file()) {
                return read_at(root, cwd);
            }
            return Err(format!(
                "{} is a repository Armada has not been set up for — it has no {MANIFEST}, and \
                 the repository above it is not what you are working in. Nothing here says which \
                 Jobs you would be asking about.",
                at.display()
            ));
        }
        if Some(at) == ceiling {
            break;
        }
        match at.parent() {
            Some(parent) => at = parent,
            None => break,
        }
    }
    Err(format!(
        "there is no {MANIFEST} in {}, or in any directory above it — so nothing here says which \
         repository's Jobs you would be asking about. Armada answers inside one Manifest, and the \
         repository you are standing in is what selects it.",
        cwd.display()
    ))
}

/// The repository a checkout Armada made belongs to: `<root>` for `<root>/.armada/slots/<slot>`
/// and `<root>/.armada/worktrees/<job>`. `None` for any other directory.
fn checkout_root(at: &Path) -> Option<&Path> {
    let pool = at.parent()?;
    let armada = pool.parent()?;
    let kept = matches!(pool.file_name()?.to_str()?, "slots" | "worktrees");
    (kept && armada.file_name()? == ".armada").then(|| armada.parent()).flatten()
}

/// The Manifest Fleet serves at this root, where the disk holds none.
///
/// **Kit's copy is never on disk in the repository**, so the walk cannot find it while Fleet lists
/// it as whole, and a Job there lost every tool but its own (2 Nov 2026). A Fleet that does not
/// answer is `None`: the walk's own sentence says more than this one could.
fn served_here(cwd: &Path) -> Option<Standing> {
    let at = runtime::machine_path().ok()?;
    let fleet = Loopback::at(listening(runtime::read(&at), &at).ok()?);
    let answer = fleet.get(MANIFESTS).ok()?;
    if answer.status != 200 {
        return None;
    }
    let served: Vec<ManifestSummary> = ipc::decode("manifest list", &answer.body).ok()?;
    let ceiling = std::env::var_os("HOME").map(PathBuf::from);
    served_at(cwd, ceiling.as_deref(), &served)
}

/// [`found_in`]'s walk over what Fleet serves: the same three ends, the same slot rule.
pub(crate) fn served_at(cwd: &Path, ceiling: Option<&Path>, served: &[ManifestSummary]) -> Option<Standing> {
    let at_root = |root: &Path| {
        let root_is = |manifest: &&ManifestSummary| {
            Path::new(&manifest.path).parent().is_some_and(|parent| same_directory(parent, root))
        };
        served.iter().find(root_is).map(|manifest| Standing {
            id: manifest.id.as_str().to_string(),
            root: root.to_path_buf(),
            started: (root != cwd).then(|| cwd.to_path_buf()),
        })
    };
    let mut at = cwd;
    loop {
        if let Some(standing) = at_root(at) {
            return Some(standing);
        }
        if at.join(REPOSITORY).exists() {
            return checkout_root(at).and_then(at_root);
        }
        if Some(at) == ceiling {
            return None;
        }
        at = at.parent()?;
    }
}

/// Fleet writes a root as it was added and a process reads its cwd resolved, and the two differ
/// wherever a path passes through a link, as `/tmp` does on macOS.
fn same_directory(one: &Path, other: &Path) -> bool {
    one == other
        || matches!((one.canonicalize(), other.canonicalize()), (Ok(one), Ok(other)) if one == other)
}

/// The Manifest at a root the walk settled on.
///
/// **A file that is there and will not parse ends the walk too.** Carrying on
/// upward would answer the session from a different repository because this
/// one's `armada.yml` has a typo in it, which is the quietest possible way to
/// be wrong.
fn read_at(root: &Path, cwd: &Path) -> Result<Standing, String> {
    match Manifest::load(&root.join(MANIFEST)) {
        Ok(manifest) => Ok(Standing {
            id: manifest.id().as_str().to_string(),
            root: root.to_path_buf(),
            started: (root != cwd).then(|| cwd.to_path_buf()),
        }),
        Err(why) => Err(format!(
            "{}'s own {MANIFEST} could not be read, so this job has no Manifest to be \
             answered inside: {why}",
            root.display()
        )),
    }
}

/// The port to knock on, out of the runtime file.
pub fn listening(read: Result<Presence, ReadError>, at: &Path) -> Result<u16, String> {
    let found = match read {
        Ok(Presence::Running(found)) => found,
        Ok(Presence::NotRunning) => {
            return Err(format!(
                "Armada is not running on this machine — there is no runtime file at {}. Ask the \
                 person you are working with to start a Fleet in this repository.",
                at.display()
            ))
        }
        Ok(Presence::Stale {
            found,
            why: Staleness::PidDead,
        }) => {
            return Err(format!(
                "Armada is not running. The runtime file at {} names pid {}, and nothing holds \
                 that pid — the Fleet that wrote it did not exit cleanly.",
                at.display(),
                found.pid
            ))
        }
        // **Not connected, on purpose.** The port in that file is now whatever
        // the machine handed out next, and sending a fleet-control request to
        // an unrelated program is the failure `Staleness` exists to name.
        Ok(Presence::Stale {
            found,
            why: Staleness::PidHeldByAnother { .. },
        }) => {
            return Err(format!(
                "Armada is not running, and this job will not connect to port {}: the \
                 runtime file at {} names pid {}, which something else holds now, so that port \
                 may belong to an unrelated program.",
                found.port,
                at.display(),
                found.pid
            ))
        }
        Err(why) => {
            return Err(format!(
                "whether Armada is running could not be established, so nothing here will \
                 connect: {why}"
            ))
        }
    };
    // **A different protocol is said, not refused.** The door relays each
    // JSON-RPC message to Fleet's door route and Fleet answers it, so it reads
    // none of the wire it would be comparing. Refusing cut every Session's
    // tools at each Fleet restart that changed the protocol, because the door
    // is a process the session started earlier (8 Oct 2026).
    if found.protocol_id != ProtocolId::current() {
        eprintln!(
            "armada: the Fleet running speaks protocol {} and this `armada` speaks {}; \
             relaying anyway, since the door reads none of it.",
            found.protocol_id,
            ProtocolId::current()
        );
    }
    Ok(found.port)
}

/// Whether the Fleet at that port is serving the Manifest the caller stands in.
fn serving(standing: &str, fleet: &Loopback) -> Result<(), String> {
    let answer = fleet
        .get(MANIFESTS)
        .map_err(|why| format!("Armada did not answer: {why}"))?;
    if answer.status != 200 {
        return Err(format!(
            "Armada answered {} when asked which Manifest it serves, so this job cannot be \
             scoped to one.",
            answer.status
        ));
    }
    let served: Vec<ManifestSummary> = ipc::decode("manifest list", &answer.body)
        .map_err(|why| format!("what Armada serves could not be read: {why}"))?;
    stands_in(standing, &served)
}

/// Where Fleet says which Manifest it holds: the route `list_manifests` is
/// served at, and the one request here that is not a tool call.
const MANIFESTS: &str = "/manifests";

/// The comparison itself, which is the whole of the scoping rule.
pub fn stands_in(standing: &str, served: &[ManifestSummary]) -> Result<(), String> {
    match served
        .iter()
        .any(|manifest| manifest.id.as_str() == standing)
    {
        true => Ok(()),
        false => Err(format!(
            "you are standing in Manifest `{standing}`, and the Fleet on this machine is serving \
             {}. Nothing outside the Manifest you are standing in is reachable here.",
            listed(served)
        )),
    }
}

fn listed(served: &[ManifestSummary]) -> String {
    match served.is_empty() {
        true => String::from("no Manifest at all"),
        false => served
            .iter()
            .map(|manifest| format!("`{}` ({})", manifest.id.as_str(), manifest.path))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// Whether the door is there at all.
///
/// **One ping before the session opens.** A Fleet older than this binary is
/// serving the HTTP surface and not the agent's door, and the protocol ID check
/// above passes it: the door is not in the route table the ID hashes. Found
/// here, it is a sentence; found later, it is a 404 for every tool call.
fn answering(fleet: &Loopback) -> Result<(), String> {
    let answer = fleet
        .post(api::DOOR_PATH, PING.as_bytes())
        .map_err(|why| format!("Armada did not answer: {why}"))?;
    match answer.status {
        200 => Ok(()),
        404 => Err(format!(
            "the Fleet running on this machine does not serve an agent door at {} — it is \
             older than this `armada`, and what it serves cannot be reached this way.",
            api::DOOR_PATH
        )),
        status => Err(format!(
            "Armada answered {status} when asked whether its agent door is open."
        )),
    }
}

/// The cheapest message on the door, and one with no session behind it.
const PING: &str = r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#;

/// Carry every message to the door and every answer back. One line in, at most
/// one line out, which is what the stdio transport is.
///
/// `said` is the one thing this adds to what Fleet said, at the handshake and nowhere else:
/// [`said_at_handshake`].
fn carried(fleet: &Loopback, door: &str, said: Option<&str>, hosted: bool) -> ExitCode {
    let placed = if hosted { PLACED_PATIENCE } else { std::time::Duration::ZERO };
    each_message(|message| {
        match listed_once_placed(message, placed, PLACED_POLL, || posted_patiently(fleet, door, message)) {
            // A notification: acknowledged with 202 and no body, because
            // answering one is what JSON-RPC forbids.
            Ok(answer) if answer.status == 202 => None,
            // **The status decides, and an empty body is not silence.** A 404
            // carries no body either, and reading that as a notification is a
            // client left waiting for an answer to an id nothing will mention
            // again.
            Ok(answer) if answer.status == 200 && !answer.body.is_empty() => {
                Some(noting(answer.body, said))
            }
            Ok(answer) => refused(
                message,
                &format!(
                    "Armada answered {} to that call rather than a JSON-RPC message",
                    answer.status
                ),
            ),
            // **The Fleet went away mid-session.** Answered rather than
            // dropped: a client waiting on an id it will never hear about is a
            // session that hangs instead of a session that is told.
            Err(why) => refused(message, &format!("Armada stopped answering: {why}")),
        }
    })
}

/// What a Job in a terminal is told at the handshake. **Said here as well as in the mod's note**,
/// because an organization's Claude Code can pass the mod's prompt hooks over, and the handshake is
/// Fleet's own. It names the id by where to read it, never by the id: a `/clear` starts a Job under
/// another one, and a note given once would name the old.
const TERMINAL_JOB: &str = "A Job in a terminal is named by the CLAUDE_CODE_SESSION_ID in its Bash \
     environment: pass that as `session_id` to a tool here that takes one. Everything you do with \
     your Job is `armada job <act>` run from Bash, which passes it itself: `armada job` lists the \
     acts, `armada job <act> --help` says what one takes, and `armada job status` says which Job you \
     are. The same acts are tools on this server.";

/// What the relay says at its handshake besides Fleet's: where the walk adopted an ancestor, the
/// disclosure, and for a Job in a terminal [`TERMINAL_JOB`]. A Job Fleet hosts is told its id and its
/// acts in its start arguments, and a Drone has no such door, so neither is told it here.
pub(crate) fn said_at_handshake(adopted: Option<&str>, env: impl Fn(&str) -> Option<String>) -> Option<String> {
    let hosted = env(adapters::leasing::Holder::SESSION_ENV).is_some();
    let drone = env(adapter_traits::Environment::UNATTENDED).is_some();
    let terminal = (!hosted && !drone).then_some(TERMINAL_JOB);
    let said: Vec<&str> = [adopted, terminal].into_iter().flatten().collect();
    (!said.is_empty()).then(|| said.join(" "))
}

/// How long a call waits for a Fleet that is restarting, and how often it asks.
const RESTART_PATIENCE: std::time::Duration = std::time::Duration::from_secs(90);
const RESTART_POLL: std::time::Duration = std::time::Duration::from_secs(1);

/// `reach`, retried every `poll` until `patience` has passed.
///
/// **Only the relay of a Job Fleet hosts waits.** Such an agent can start while Fleet restarts, and
/// a door that went mute on the first miss serves no tools for the life of the process. `armada
/// job` calls `reached` directly and keeps its one try.
pub(crate) fn reached_patiently<T>(
    patience: std::time::Duration,
    poll: std::time::Duration,
    mut reach: impl FnMut() -> Result<T, String>,
) -> Result<T, String> {
    let began = std::time::Instant::now();
    loop {
        match reach() {
            Err(_) if began.elapsed() < patience => std::thread::sleep(poll),
            reached => return reached,
        }
    }
}

/// One message to Fleet. **A port nothing listens on is waited out**, because a
/// session's agent now outlives a Fleet restart and its permission asks must
/// reach the Fleet that comes back. A cut mid-answer is not retried: the call
/// may have run.
pub(crate) fn posted_patiently(
    fleet: &Loopback,
    door: &str,
    message: &[u8],
) -> Result<crate::loopback::Answer, crate::loopback::Unreachable> {
    let began = std::time::Instant::now();
    loop {
        match fleet.post(door, message) {
            Err(crate::loopback::Unreachable::NotListening { .. })
                if began.elapsed() < RESTART_PATIENCE =>
            {
                std::thread::sleep(RESTART_POLL);
            }
            answered => return answered,
        }
    }
}

/// How long a hosted Job's relay waits for Fleet to place it as the Job's, and how often it asks.
const PLACED_PATIENCE: std::time::Duration = std::time::Duration::from_secs(15);
const PLACED_POLL: std::time::Duration = std::time::Duration::from_secs(1);

/// `post`, asked again every `poll` until `patience` has passed, while it answers a `tools/list`
/// without the permission tool. **A hosted Job's list is read once**, as the agent boots, and one
/// without the tool its `--permission-prompt-tool` names exits the agent at its first command: a
/// Fleet that has not yet placed the process as the Job's must not be its last word.
pub(crate) fn listed_once_placed<E>(
    message: &[u8],
    patience: std::time::Duration,
    poll: std::time::Duration,
    mut post: impl FnMut() -> Result<crate::loopback::Answer, E>,
) -> Result<crate::loopback::Answer, E> {
    let listing = matches!(ipc::door::read(message, &[]), Asked::Tools { .. });
    let began = std::time::Instant::now();
    loop {
        let answer = post()?;
        let unplaced = listing && answer.status == 200 && !ipc::door::offers_asking(&answer.body);
        if !unplaced || began.elapsed() >= patience {
            return Ok(answer);
        }
        std::thread::sleep(poll);
    }
}

/// The disclosure, added to the one answer that carries instructions.
///
/// **Every other answer goes through untouched**, and so does this one where
/// nothing was adopted or where the message is not a handshake: `also_saying`
/// hands back `None` and the bytes Fleet sent are the bytes written.
pub(crate) fn noting(answer: Vec<u8>, adopted: Option<&str>) -> Vec<u8> {
    let Some(adopted) = adopted else {
        return answer;
    };
    match ipc::door::also_saying(&answer, adopted) {
        Some(said) => said.into_bytes(),
        None => answer,
    }
}

/// Serve a session that reaches no Fleet: a handshake that says why, and no
/// tools.
fn mute(why: &str) -> ExitCode {
    each_message(|message| refused(message, why))
}

/// One message, answered by this process rather than by Fleet.
pub(crate) fn refused(message: &[u8], why: &str) -> Option<Vec<u8>> {
    // No shapes, because there is no Fleet serving any: a `tools/call` that
    // arrives is refused by name before anything else looks at it.
    let answered = match ipc::door::read(message, &[]) {
        Asked::Nothing => return None,
        Asked::Handshake { id, revision } => Answered::Unreachable {
            id,
            revision,
            why: why.to_string(),
        },
        Asked::Ping { id } => Answered::Ping { id },
        Asked::Tools { id } => Answered::Tools {
            id,
            shapes: Vec::new(),
            always_loads: None,
        },
        Asked::Call { id, .. } | Asked::NotACall { id, .. } => Answered::Refused {
            id,
            why: why.to_string(),
        },
        Asked::NoSuchMethod { id, named } => Answered::NoSuchMethod { id, named },
        Asked::Unreadable { why } => Answered::Unreadable { why },
    };
    ipc::door::answer(answered).ok().map(String::into_bytes)
}

/// The transport: newline-delimited JSON, on this process's own stdin and
/// stdout.
fn each_message(mut answer: impl FnMut(&[u8]) -> Option<Vec<u8>>) -> ExitCode {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for message in stdin.lock().split(b'\n') {
        let Ok(message) = message else {
            // stdin is not readable. The session is over, and there is nothing
            // left to answer and nothing left to say that to.
            return ExitCode::FAILURE;
        };
        if message.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let Some(said) = answer(&message) else {
            continue;
        };
        // **Flushed per message.** The client is blocked on this answer, and a
        // buffered one is a session that looks wedged.
        if out
            .write_all(&said)
            .and_then(|()| out.write_all(b"\n"))
            .and_then(|()| out.flush())
            .is_err()
        {
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
