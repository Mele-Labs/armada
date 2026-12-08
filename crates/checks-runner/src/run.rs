//! Running one Check in one worktree, bounded.
//! **There is no shell.** A Manifest's `run` is split into a program and its
//! arguments and executed directly. Handing the string to `sh -c` would make
//! the two failures this module exists to separate indistinguishable: a shell
//! reports *command not found* as exit `127`, and `127` is also a code a real
//! program returns. The Check would then fail — correctly, this time — for a
//! reason nobody could read, and a step expecting `127` would pass on a command
//! that was never installed. Spawning the program directly makes "not found" an
//! operating system error before any code exists. The cost is that a `run`
//! string cannot pipe, redirect or chain, which is consistent with what a Check
//! is: a command and an exit code, with nothing reading its output. A
//! repository that needs a pipeline writes a script and names the script.
//!
//! **A hanging Check is a failure, and its children go with it.** The child is
//! put in a process group of its own and the whole group is ended when the
//! budget expires. Killing only the process Fleet started leaves the test
//! runner it spawned holding the worktree and the CPU, which is v1's shape of
//! this failure: the Job ends, the machine does not notice, and the next Job is
//! slower for reasons nobody connects.
//!
//! **Nothing here reads the output** but to drop two line shapes. It is captured
//! so a person can read it and returned to the caller; no branch in this file
//! decides on a byte of it. Deciding which lines were the failure is a Judge's
//! question answered by reading the diff, and a runner that grepped stdout
//! would answer it badly. The lines dropped are cargo's `Running \`rustc ...\`` and
//! `Fresh <crate>` (`crate::cargo_lines`), which every run's `CARGO_TERM_VERBOSE` makes cargo print.

use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use verification::{Exit, NeverRan};

use crate::cargo_lines::WithoutRunning;
use crate::Priority;

/// How much of a Check's output is kept.
///
/// **The tail, not the head.** A test runner prints its failures last, and a
/// runaway command prints forever — so keeping the beginning would keep the
/// part nobody needs and grow without bound doing it.
pub const CAPTURE_LIMIT: usize = 64 * 1024;

/// How much of a Check's output is written to the live file before it stops.
///
/// **A bound on the disk, not on what the gate keeps.** The tail the record
/// keeps is [`CAPTURE_LIMIT`] and is unaffected. This stops a runaway command
/// filling a disk with a file whose only reader is a person watching it, and
/// the file says where it stopped rather than simply ending.
const LIVE_LIMIT: u64 = 8 * 1024 * 1024;

/// What the live file says where it stops being written.
const LIVE_CUT: &[u8] =
    b"\n--- the rest was not written here; the Check log recorded at the ruling keeps its tail ---\n";

/// What a Check printed, for a person to read.
///
/// Lossy on purpose, and it says so: `truncated` is what stops a reader
/// treating a cut-off log as a complete one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    /// Whether either stream was longer than the capture limit.
    pub truncated: bool,
}

/// What Fleet sets on each process it starts, so its sweep can find the ones a gone Fleet left.
/// `fleet::orphans` reads it under this name.
pub const FLEETS_MARK: &str = "ARMADA_SPAWNED_BY";

/// One Check, run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attempt {
    /// How it ended. **The fact the gate reads**, and the only part of this
    /// value anything decides on.
    pub exit: Exit,
    /// What it printed. Read by a person, never by a rule.
    pub output: Output,
}

impl Attempt {
    fn never(why: NeverRan) -> Attempt {
        Attempt {
            exit: Exit::NeverRan(why),
            output: Output::default(),
        }
    }
}

/// Run a Manifest Check's command in a Job's worktree, bounded by `budget`.
///
/// Every way this can go wrong produces an [`Exit`] that the gate cannot
/// compare into a pass. There is no error return, because there is no failure
/// here that means *the Check has not been decided* — a Check that could not be
/// started is a Check that failed.
pub async fn run(command: &str, worktree: &Path, budget: Duration) -> Attempt {
    run_writing(command, worktree, budget, None).await
}

/// [`run`], and every chunk of output appended to `live` as it is read, so a
/// person watching a Check that takes minutes can read what it has printed so
/// far. **Nothing decides on that file**: the [`Attempt`] handed back is
/// captured exactly as [`run`] captures it.
///
/// **Both streams go into one file, in the order they arrived.** That is what
/// a terminal shows, and it is the only order there is while the Check is
/// still running. The recorded Check log keeps the two apart behind markers,
/// because by then each has been captured whole; this file cannot, and does
/// not pretend to.
///
/// **A file that will not open costs the Check nothing.** It runs, and is
/// ruled on, exactly as it would have with `None`: what is lost is a person's
/// view of it, and refusing to run a Check because a log would not open would
/// lose the verdict as well.
pub async fn run_writing(
    command: &str,
    worktree: &Path,
    budget: Duration,
    live: Option<&Path>,
) -> Attempt {
    run_writing_with_env(command, worktree, budget, live, &[]).await
}

/// [`run_writing`], with additional environment variables set on the spawned
/// process.
///
/// **Additive over whatever this process already has, never a clear.** Unlike
/// a Drone's own spawn — `crate::drone::environment`'s `env_clear` argument —
/// a Check or a preparation command already inherits Fleet's own environment,
/// so setting `ARMADA_PORT_<name>` here is one more variable on top of that
/// rather than a second policy about what a spawned process sees.
pub async fn run_writing_with_env(
    command: &str,
    worktree: &Path,
    budget: Duration,
    live: Option<&Path>,
    env: &[(String, String)],
) -> Attempt {
    let writing = live.map_or(Writing::Nowhere, Writing::Fresh);
    run_until(
        command,
        worktree,
        budget,
        writing,
        env,
        std::future::pending(),
        Priority::Normal,
    )
    .await
}

/// Where a run's output is written as it arrives.
#[derive(Clone, Copy, Debug)]
pub enum Writing<'p> {
    Nowhere,
    /// Truncated first: one run, one file.
    Fresh(&'p Path),
    /// Added to the end, so a Check's prerequisites and the Check itself read
    /// as one log in the order they ran.
    Appending(&'p Path),
}

/// [`run_writing_with_env`], ended early the moment `stop` completes, at
/// `priority`.
///
/// **A stop ends the whole group**, for the budget's reason: the test runner a
/// command started would otherwise outlive the person pressing Stop. What
/// printed before it is kept, and the exit is the signal that ended it.
///
/// **The one function every other entry point in this module delegates to.**
/// `run`, `run_writing` and `run_writing_with_env` are this with `Writing::
/// Nowhere` or a `Fresh` file and a `stop` that never completes; a run started
/// from the sheet is this with `Writing::Appending`, a Job's own port
/// environment, and a stop a person's own press can complete.
pub async fn run_until<S: std::future::Future<Output = ()>>(
    command: &str,
    worktree: &Path,
    budget: Duration,
    writing: Writing<'_>,
    env: &[(String, String)],
    stop: S,
    priority: Priority,
) -> Attempt {
    let stop = async move {
        stop.await;
        Stop::Force
    };
    run_stoppable(command, worktree, budget, writing, env, stop, priority, GRACE).await
}

/// How a stop ends a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// `SIGTERM` to the group, then `SIGKILL` if it is still there after the grace period.
    Graceful,
    /// `SIGKILL` to the group at once.
    Force,
}

/// How long a graceful stop waits for the group to go before it is killed.
pub const GRACE: Duration = Duration::from_secs(5);

/// [`run_until`] with a stop that says how: a person's Stop asks the group to end, and Force Stop
/// does not ask. **What printed while the group wound down is kept**, and a group that ends on
/// `SIGTERM` is the exit it reports.
#[allow(clippy::too_many_arguments)]
pub async fn run_stoppable<S: std::future::Future<Output = Stop>>(
    command: &str,
    worktree: &Path,
    budget: Duration,
    writing: Writing<'_>,
    env: &[(String, String)],
    stop: S,
    priority: Priority,
    grace: Duration,
) -> Attempt {
    let Some((program, args)) = split(command) else {
        return Attempt::never(NeverRan::NothingToRun);
    };
    run_words(program, args, worktree, budget, writing, env, stop, priority, grace).await
}

/// [`run_stoppable`] for a command already in whole argument items, which nothing splits: a
/// watch's, whose values may hold a space or a quote.
#[allow(clippy::too_many_arguments)]
pub async fn run_words<S: std::future::Future<Output = Stop>>(
    program: String,
    args: Vec<String>,
    worktree: &Path,
    budget: Duration,
    writing: Writing<'_>,
    env: &[(String, String)],
    stop: S,
    priority: Priority,
    grace: Duration,
) -> Attempt {
    let (spawned, args) = priority.command(program.clone(), args, worktree);

    let mut spawning = Command::new(&spawned);
    spawning
        .args(&args)
        .current_dir(worktree);
    // The group leads itself and is this process's to end, so it must not carry the orphan sweep's
    // mark it inherited: a Job's shell keeps the mark of whatever started its agent, and once that
    // is gone Fleet's sweep ended every Check the shell ran within a minute (armada-v02c). Before
    // the caller's own, so a watch Fleet runs keeps the mark it passes.
    spawning.env_remove(FLEETS_MARK);
    // Before the caller's own, so a Job's environment can still say otherwise.
    if let Some(flags) = crate::offered() {
        spawning.env("MAKEFLAGS", flags);
    }
    // Cargo's `-v`, which passes through nextest: it says why each crate is rebuilt.
    spawning.env("CARGO_TERM_VERBOSE", "true");
    spawning
        .envs(
            env.iter()
                .map(|(name, value)| (name.as_str(), value.as_str())),
        )
        // A Check that waits on input waits forever, and the budget would be
        // the only thing that ended it. Null is what makes it fail fast.
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    // Zero means "a new group, led by the child". The group id is then the
    // child's pid, which is what the timeout path signals.
    spawning.process_group(0);

    let mut child = match spawning.spawn() {
        Ok(child) => child,
        Err(error) => return Attempt::never(not_started(error, program, worktree)),
    };

    let group = child.id();
    let (Some(mut stdout), Some(mut stderr)) = (child.stdout.take(), child.stderr.take()) else {
        return Attempt::never(NeverRan::NotSpawned {
            program,
            kind: std::io::ErrorKind::BrokenPipe,
        });
    };

    let mut out = Vec::new();
    let mut err = Vec::new();
    let live = Mutex::new(match writing {
        Writing::Nowhere => None,
        Writing::Fresh(path) => Live::create(path),
        Writing::Appending(path) => Live::append(path),
    });
    let locked = LockWait::default();
    let building = Building::default();
    let finished = {
        let mut reading = std::pin::pin!(async {
            let (_, _, status) = tokio::try_join!(
                pumped(&mut stdout, &mut out, &live, &locked, &building),
                pumped(&mut stderr, &mut err, &live, &locked, &building),
                child.wait(),
            )?;
            Ok::<std::process::ExitStatus, std::io::Error>(status)
        });
        tokio::select! {
            ran = within(budget, &locked, &building, &mut reading) => Some(ran),
            how = stop => match how {
                Stop::Force => None,
                // Asked to go: the group is told, and what it prints on the way out is kept.
                // A group still there after the grace period is ended as a forced stop is.
                Stop::Graceful => {
                    signal_group(group, libc::SIGTERM);
                    tokio::time::timeout(grace, &mut reading).await.ok().map(Ok)
                }
            },
        }
    };

    match finished {
        Some(Ok(Ok(status))) => Attempt {
            exit: ended(&status),
            output: captured(&out, &err),
        },
        Some(Ok(Err(error))) => Attempt::never(NeverRan::NotSpawned {
            program,
            kind: error.kind(),
        }),
        // Stopped from outside. The group first, for the ordering below.
        None => {
            end_the_group(group);
            let _ = child.kill().await;
            Attempt {
                exit: Exit::Signalled {
                    signal: libc::SIGKILL,
                },
                output: captured(&out, &err),
            }
        }
        Some(Err(_)) => {
            // The group first and the child second. A group signalled after
            // its leader has been reaped can land on a recycled group id, and
            // the ordering is what makes that unreachable rather than rare.
            end_the_group(group);
            let _ = child.kill().await;
            Attempt {
                exit: Exit::TimedOut { after: budget },
                output: captured(&out, &err),
            }
        }
    }
}

/// Read one stream to its end, keeping every byte and writing each chunk on.
///
/// **The same bytes `read_to_end` would have kept**, in the same buffer, so
/// what [`captured`] makes of them does not depend on whether anybody was
/// watching. The chunk is written to the live file after it is kept, and a
/// write that fails is dropped rather than returned: the stream is the Check's
/// and the file is a person's.
async fn pumped<R: AsyncRead + Unpin>(
    from: &mut R,
    into: &mut Vec<u8>,
    live: &Mutex<Option<Live>>,
    locked: &LockWait,
    building: &Building,
) -> std::io::Result<()> {
    let mut chunk = [0u8; 8 * 1024];
    let mut without = WithoutRunning::default();
    loop {
        let read = from.read(&mut chunk).await?;
        locked.saw(&chunk[..read]);
        building.saw(&chunk[..read]);
        let kept = if read == 0 {
            without.finish()
        } else {
            without.feed(&chunk[..read])
        };
        into.extend_from_slice(&kept);
        // Never held across an `.await`: the lock covers one `write` call on a
        // file, and the other stream waits for that and nothing longer.
        if !kept.is_empty() {
            if let Ok(mut held) = live.lock() {
                if let Some(file) = held.as_mut() {
                    file.wrote(&kept);
                }
            }
        }
        if read == 0 {
            return Ok(());
        }
    }
}

/// What cargo prints when another process holds the build directory or the package cache, and it waits for it.
const LOCK_WAIT: &[u8] = b"Blocking waiting for file lock";

/// How long the run has waited on a lock another process holds, which its budget does not charge it for
/// (bug armada-5094): a Check queued behind a Job build Fleet paused for memory compiled nothing in 900 s and
/// was killed. The wait runs from cargo's [`LOCK_WAIT`] line to the next thing the run prints.
#[derive(Default)]
struct LockWait(Mutex<(Option<Instant>, Duration)>);

impl LockWait {
    fn saw(&self, chunk: &[u8]) {
        let Ok(mut held) = self.0.lock() else { return };
        let (since, waited) = &mut *held;
        let now = Instant::now();
        if chunk.windows(LOCK_WAIT.len()).any(|window| window == LOCK_WAIT) {
            since.get_or_insert(now);
        } else if let Some(from) = since.take() {
            *waited += now - from;
        }
    }

    fn waited(&self) -> Duration {
        let Ok(held) = self.0.lock() else { return Duration::ZERO };
        held.1 + held.0.map_or(Duration::ZERO, |from| from.elapsed())
    }
}

/// What cargo prints as it starts and ends a build, right-aligned as its status lines are.
const COMPILING: &[u8] = b"   Compiling ";
const FINISHED: &[u8] = b"    Finished ";

/// How long cargo has spent compiling, which the budget does not charge either (bug armada-u8hy): on a loaded
/// Mac a cold compile of Fleet's tests ran past 900 s, and a killed rustc keeps nothing of the crate it was in,
/// so every retry started over. A build runs from cargo's first [`COMPILING`] line to its [`FINISHED`] line.
#[derive(Default)]
struct Building(Mutex<(Option<Instant>, Duration)>);

impl Building {
    fn saw(&self, chunk: &[u8]) {
        let Ok(mut held) = self.0.lock() else { return };
        let (since, built) = &mut *held;
        let now = Instant::now();
        if since.is_none() && holds(chunk, COMPILING) {
            *since = Some(now);
        }
        if holds(chunk, FINISHED) {
            if let Some(from) = since.take() {
                *built += now - from;
            }
        }
    }

    fn built(&self) -> Duration {
        let Ok(held) = self.0.lock() else { return Duration::ZERO };
        held.1 + held.0.map_or(Duration::ZERO, |from| from.elapsed())
    }
}

fn holds(chunk: &[u8], line: &[u8]) -> bool {
    chunk.windows(line.len()).any(|window| window == line)
}

/// `reading`, or `Err` once it has run `budget` past the time it waited on a lock and spent compiling. Each is
/// forgiven up to one more `budget`, so a lock whose holder never lets go, or a build that never finishes, still
/// ends the run.
async fn within<F: std::future::Future>(
    budget: Duration,
    locked: &LockWait,
    building: &Building,
    reading: F,
) -> Result<F::Output, ()> {
    let started = tokio::time::Instant::now();
    let clock = async {
        loop {
            let deadline = started + budget + locked.waited().min(budget) + building.built().min(budget);
            if tokio::time::Instant::now() >= deadline {
                return;
            }
            tokio::time::sleep_until(deadline).await;
        }
    };
    tokio::select! {
        ran = reading => Ok(ran),
        () = clock => Err(()),
    }
}

/// The file a Check's output is written to while it runs, and how much of it
/// has been.
struct Live {
    file: std::fs::File,
    written: u64,
    cut: bool,
}

impl Live {
    /// Truncated rather than appended to: a gate run again on the same attempt
    /// writes the same name, and a file holding two runs would read as one.
    fn create(path: &Path) -> Option<Live> {
        std::fs::File::create(path).ok().map(|file| Live {
            file,
            written: 0,
            cut: false,
        })
    }

    /// Added to rather than truncated, counting what is already there against
    /// the limit so a run of several commands is bounded as one file.
    fn append(path: &Path) -> Option<Live> {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()?;
        let written = file.metadata().map(|held| held.len()).unwrap_or_default();
        Some(Live {
            file,
            written,
            cut: false,
        })
    }

    /// Unbuffered on purpose: a `BufWriter` here would hold back exactly the
    /// last few lines a person watching is waiting for.
    fn wrote(&mut self, chunk: &[u8]) {
        if self.cut {
            return;
        }
        if self.written + chunk.len() as u64 > LIVE_LIMIT {
            self.cut = true;
            let _ = self.file.write_all(LIVE_CUT);
            return;
        }
        if self.file.write_all(chunk).is_ok() {
            self.written += chunk.len() as u64;
        }
    }
}

/// Why the spawn failed, with the one ambiguity resolved.
///
/// The operating system reports both a missing program and a missing working
/// directory as *not found*, and the two need opposite responses — install the
/// tool, or find out what removed a running Job's checkout. The worktree is
/// probed only on that path, so the ordinary spawn costs no extra call.
pub(crate) fn not_started(error: std::io::Error, program: String, worktree: &Path) -> NeverRan {
    match error.kind() {
        std::io::ErrorKind::NotFound if !worktree.is_dir() => NeverRan::WorktreeGone {
            worktree: worktree.display().to_string(),
        },
        std::io::ErrorKind::NotFound => NeverRan::NoSuchCommand { program },
        kind => NeverRan::NotSpawned { program, kind },
    }
}

/// A code, or the signal that meant there was none.
pub(crate) fn ended(status: &std::process::ExitStatus) -> Exit {
    use std::os::unix::process::ExitStatusExt;
    match status.code() {
        Some(code) => Exit::Code(code),
        // Unreachable on Unix without a signal, and an absent code with no
        // signal is still not a code — so it is reported as a signal of zero
        // rather than folded into `Exit::Code`.
        None => Exit::Signalled {
            signal: status.signal().unwrap_or(0),
        },
    }
}

/// Send `SIGKILL` to the child's whole process group.
///
/// `SIGKILL` rather than `SIGTERM`: the budget has already expired, so a
/// graceful shutdown window would be a second budget nobody configured.
#[allow(unsafe_code)]
pub(crate) fn end_the_group(group: Option<u32>) {
    signal_group(group, libc::SIGKILL);
}

/// `SIGKILL` to the process group `group`, for a caller outside this crate that started a program
/// with `process_group(0)` and so leads the group: the one place `libc::killpg` is called from here,
/// so the caller needs no `unsafe` and no `libc`. A group already gone is not an error.
pub fn end_group(group: u32) {
    signal_group(Some(group), libc::SIGKILL);
}

/// User and system time of every child this process has waited for, and their own waited-for
/// children, so far. Taken before and after a run, the difference is that run's CPU time. `None`
/// where the system call refused.
#[allow(unsafe_code)]
pub fn children_cpu() -> Option<Duration> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: `getrusage` writes one `rusage` through the pointer, which points at one, and only
    // reads the integer `who`. The value is read only where it answered zero.
    let usage = unsafe {
        if libc::getrusage(libc::RUSAGE_CHILDREN, usage.as_mut_ptr()) != 0 {
            return None;
        }
        usage.assume_init()
    };
    let of = |time: libc::timeval| -> Option<Duration> {
        Some(Duration::from_secs(u64::try_from(time.tv_sec).ok()?) + Duration::from_micros(u64::try_from(time.tv_usec).ok()?))
    };
    Some(of(usage.ru_utime)? + of(usage.ru_stime)?)
}

/// Send `signal` to the child's whole process group.
#[allow(unsafe_code)]
fn signal_group(group: Option<u32>, signal: libc::c_int) {
    let Some(group) = group else { return };
    // SAFETY: `killpg` is a plain system call taking two integers. The group
    // id is the child's own pid, made a group leader by `process_group(0)`
    // above, so the signal reaches the Check's processes and nothing else.
    unsafe {
        libc::killpg(group as libc::pid_t, signal);
    }
}

/// The tail of each stream, as text.
fn captured(stdout: &[u8], stderr: &[u8]) -> Output {
    let truncated = stdout.len() > CAPTURE_LIMIT || stderr.len() > CAPTURE_LIMIT;
    Output {
        stdout: tail(stdout),
        stderr: tail(stderr),
        truncated,
    }
}

fn tail(bytes: &[u8]) -> String {
    let from = bytes.len().saturating_sub(CAPTURE_LIMIT);
    String::from_utf8_lossy(&bytes[from..]).into_owned()
}

/// Split a `run` string into a program and its arguments.
///
/// Single and double quotes group a word and are not kept. Nothing else is
/// interpreted — no variable expansion, no escapes, no globbing — because each
/// of those is a shell feature and this is not a shell. `None` where the string
/// holds no program at all.
///
/// **Public so that it stays the only one.** The reader outside this crate is
/// `fleet::drifting`, which answers whether what a `run` line names is still in
/// the repository and therefore has to agree, word for word, with what the
/// runner would actually execute. A second splitter written there would agree
/// until the first quoted argument, and then drift and the runner would
/// disagree about what a line invokes with nothing comparing them.
pub fn split(command: &str) -> Option<(String, Vec<String>)> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;

    for c in command.chars() {
        match (quote, c) {
            (Some(open), c) if c == open => quote = None,
            (Some(_), c) => word.push(c),
            (None, '\'') | (None, '"') => {
                quote = Some(c);
                // An empty quoted string is an argument, and it would otherwise
                // vanish along with the quotes that made it.
                started = true;
            }
            (None, c) if c.is_whitespace() => {
                if started || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            (None, c) => word.push(c),
        }
    }
    if started || !word.is_empty() {
        words.push(word);
    }

    let mut words = words.into_iter();
    let program = words.next()?;
    Some((program, words.collect()))
}
