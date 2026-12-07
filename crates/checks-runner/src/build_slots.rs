//! One pool of compiler slots for the whole machine, handed to every build
//! Fleet starts. `docs/concepts/manifest.md`, *How wide a Check runs*.
//!
//! **A GNU make jobserver on a named fifo.** Cargo and rustc take a token from
//! it before each job, so five builds share the pool instead of each starting
//! one job per core. A fifo, not an inherited pipe, because Fleet starts agents
//! detached and a Drone's own builds begin hours after its spawn.
//!
//! **A build is one implicit job plus what it takes from the fifo**, and each
//! build brings its own, so `k` builds peak at `pool + k`. The fifo holds
//! `limits.compilerCoresKeptBack` fewer than the cores, shipped at 4, the owner's
//! choice of 16 Oct 2026: five builds then peak near the cores, and a lone build
//! still gets most of them. [`CompilerPool::keep_back`] resizes it while builds run.
//!
//! **A killed build loses its tokens for good**, which is measured: `kill -9`
//! on a cargo holding all four of four left an empty fifo. Tokens are anonymous
//! bytes, so the only repair is [`BuildSlots::settle`]: when the pool is short
//! and no compiler is running, what is missing was lost, and it is written back.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use crate::Priority;

/// What a process names itself when it holds tokens: cargo takes one per job
/// and rustc takes them for its own codegen threads.
const COMPILERS: [&str; 3] = ["cargo", "rustc", "rustdoc"];

/// Consecutive looks at a short pool with no compiler running before the
/// shortfall is called lost. One look would write tokens back in the gap
/// between a build's `cargo` exiting and its tokens landing in the fifo.
const LOOKS_BEFORE_LOST: u32 = 2;

static OFFERED: OnceLock<String> = OnceLock::new();

/// Hand the pool to every build this process starts from here on: `flags` is
/// what [`BuildSlots::flags`] returns. Once per process; a second offer is
/// ignored, so a Fleet's pool cannot be swapped under a running build.
pub fn offer(flags: String) {
    let _ = OFFERED.set(flags);
}

/// The pool this process offers, as the value of `MAKEFLAGS`.
pub fn offered() -> Option<&'static str> {
    OFFERED.get().map(String::as_str)
}

/// `CARGO_BUILD_JOBS` for a build that has no pool, and nothing for one that
/// does. **Cargo ignores the variable and `-j` when it inherits a jobserver**
/// (`-j` with a warning), so this is the fallback and never a ceiling.
pub fn build_cap(width: crate::CheckWidth) -> Option<(String, String)> {
    let inherited = std::env::var("MAKEFLAGS").is_ok_and(|flags| flags.contains("--jobserver-auth"));
    cap(width, offered().is_some() || inherited)
}

/// [`build_cap`] with whether a pool is offered or inherited said, so a test run inside a Check, which inherits the
/// Check's pool through `MAKEFLAGS`, can still read the no-pool answer (armada-glwt).
pub(crate) fn cap(width: crate::CheckWidth, pooled: bool) -> Option<(String, String)> {
    if pooled {
        return None;
    }
    Some((
        "CARGO_BUILD_JOBS".to_string(),
        width.get().to_string(),
    ))
}

/// What one [`BuildSlots::settle`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settled {
    /// Tokens in the fifo when looked at.
    pub free: u32,
    /// Written back because a build that held them was gone.
    pub restored: u32,
    /// Dropped because a late return had put the pool over its size.
    pub trimmed: u32,
    /// The fifo had to be made again.
    pub recreated: bool,
}

pub struct BuildSlots {
    path: PathBuf,
    pool: Arc<Mutex<Pool>>,
    short_looks: AtomicU32,
}

/// The fifo and what it should hold, shared with every [`CompilerPool`] handle.
struct Pool {
    cores: u32,
    tokens: u32,
    /// Tokens a shrink could not take back because builds held them: each is
    /// taken out of the fifo when it comes back, before anything else.
    owed: u32,
    // Held open read-write so the fifo always has a writer and a reader, and a
    // read on it returns "empty" instead of end-of-file.
    held: File,
    // Read-only and never read: Darwin answers `FIONREAD` on a fifo only through
    // a read-only descriptor, and with 0 through a read-write one.
    peek: File,
}

/// A handle on the pool that resizes it and reads it, held by Fleet while the
/// pool itself is owned by [`keep`]'s task.
#[derive(Clone)]
pub struct CompilerPool {
    pool: Arc<Mutex<Pool>>,
}

/// The tokens a pool of `cores` holds with `kept_back` left for everything else. Never none.
fn tokens_for(cores: u32, kept_back: u32) -> u32 {
    cores.saturating_sub(kept_back).max(1)
}

impl CompilerPool {
    /// Leave `kept_back` cores out of the pool, from now. **A build keeps what it holds**: a
    /// shrink takes back what the fifo has free, and the rest as builds return it.
    pub fn keep_back(&self, kept_back: u32) -> io::Result<u32> {
        let mut pool = lock(&self.pool);
        let size = tokens_for(pool.cores, kept_back);
        if size > pool.tokens {
            let grown = size - pool.tokens;
            let cancelled = grown.min(pool.owed);
            pool.owed -= cancelled;
            put(&pool.held, grown - cancelled)?;
        } else if size < pool.tokens {
            let shrunk = pool.tokens - size;
            let taken = take_up_to(&pool.held, shrunk)?;
            pool.owed += shrunk - taken;
        }
        pool.tokens = size;
        Ok(size)
    }

    pub fn size(&self) -> u32 {
        lock(&self.pool).tokens
    }

    /// Tokens builds hold now, read off the bytes waiting in the fifo without taking one.
    /// `None` where the fifo would not say.
    pub fn in_use(&self) -> Option<u32> {
        let pool = lock(&self.pool);
        let waiting = waiting_in(&pool.peek)?;
        Some((pool.tokens + pool.owed).saturating_sub(waiting))
    }
}

/// Never held across a read that blocks: the fifo is opened without blocking.
fn lock(pool: &Mutex<Pool>) -> MutexGuard<'_, Pool> {
    pool.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The bytes a read of `file` would return now, as `FIONREAD` says.
#[allow(unsafe_code)]
fn waiting_in(file: &File) -> Option<u32> {
    let mut waiting: libc::c_int = 0;
    // SAFETY: `FIONREAD` writes one `c_int` through the pointer, which outlives the call.
    let said = unsafe { libc::ioctl(file.as_raw_fd(), libc::FIONREAD, &mut waiting) };
    (said == 0).then(|| u32::try_from(waiting).unwrap_or(0))
}

impl BuildSlots {
    /// The pool at `path`, `kept_back` fewer than `cores`, and never empty.
    ///
    /// **A fifo already there is kept**, with what builds still running hold
    /// of it: a Fleet that crashed leaves its Drones building, and a fresh pool
    /// would hand their share out twice. Anything else at the path is replaced.
    ///
    /// **A fifo nobody has open loses what it held**, so a Fleet that died with
    /// no build running leaves an empty one. Where no compiler runs, nothing
    /// holds a token and the pool is filled whatever it found.
    pub fn open(path: &Path, cores: u32, kept_back: u32) -> io::Result<BuildSlots> {
        BuildSlots::open_asking(path, cores, kept_back, compiler_running)
    }

    pub(crate) fn open_asking(
        path: &Path,
        cores: u32,
        kept_back: u32,
        compiler_running: impl FnOnce() -> bool,
    ) -> io::Result<BuildSlots> {
        let path = &without_a_space(path)?;
        let tokens = tokens_for(cores, kept_back);
        let reused = make_fifo(path)?;
        let held = open_held(path)?;
        let peek = open_peek(path)?;
        let slots = BuildSlots {
            path: path.to_path_buf(),
            pool: Arc::new(Mutex::new(Pool { cores, tokens, owed: 0, held, peek })),
            short_looks: AtomicU32::new(0),
        };
        if !reused || !compiler_running() {
            let pool = lock(&slots.pool);
            take_all(&pool.held)?;
            put(&pool.held, tokens)?;
        }
        Ok(slots)
    }

    /// The handle Fleet resizes the pool through once [`keep`] owns it.
    pub fn sizing(&self) -> CompilerPool {
        CompilerPool { pool: Arc::clone(&self.pool) }
    }

    /// The value for `MAKEFLAGS`.
    pub fn flags(&self) -> String {
        format!("-j --jobserver-auth=fifo:{}", self.path.display())
    }

    pub fn size(&self) -> u32 {
        lock(&self.pool).tokens
    }

    /// Look at the pool and repair it. `compiler_running` is asked only when
    /// the pool is short, and a shortfall is only called lost after
    /// [`LOOKS_BEFORE_LOST`] looks in a row that found no compiler.
    pub fn settle(&mut self, compiler_running: impl FnOnce() -> bool) -> io::Result<Settled> {
        let mut pool = lock(&self.pool);
        let recreated = !is_fifo(&self.path);
        if recreated {
            make_fifo(&self.path)?;
            pool.held = open_held(&self.path)?;
            pool.peek = open_peek(&self.path)?;
        }
        let mut free = take_all(&pool.held)?;
        // What a shrink was owed comes out of what came back, before anything is counted.
        let paid = free.min(pool.owed);
        pool.owed -= paid;
        free -= paid;
        let tokens = pool.tokens;
        let (keep, restored, trimmed) = if free > tokens {
            self.short_looks.store(0, Ordering::Relaxed);
            (tokens, 0, free - tokens)
        } else if free < tokens {
            let idle = !compiler_running();
            let looks = if idle {
                self.short_looks.fetch_add(1, Ordering::Relaxed) + 1
            } else {
                self.short_looks.store(0, Ordering::Relaxed);
                0
            };
            if recreated || looks >= LOOKS_BEFORE_LOST {
                self.short_looks.store(0, Ordering::Relaxed);
                // Nothing is out, so nothing owed is coming back.
                pool.owed = 0;
                (tokens, tokens - free, 0)
            } else {
                (free, 0, 0)
            }
        } else {
            self.short_looks.store(0, Ordering::Relaxed);
            (free, 0, 0)
        };
        put(&pool.held, keep)?;
        Ok(Settled {
            free,
            restored,
            trimmed,
            recreated,
        })
    }

}

/// Read every token that is there. A build waiting on the fifo waits the
/// microseconds until [`put`] returns them.
fn take_all(held: &File) -> io::Result<u32> {
    take_up_to(held, u32::MAX)
}

/// Read at most `most` tokens, as many as are there.
fn take_up_to(mut held: &File, most: u32) -> io::Result<u32> {
    let mut taken = 0;
    let mut buffer = [0u8; 64];
    while taken < most {
        let room = usize::try_from(most - taken).unwrap_or(buffer.len()).min(buffer.len());
        match held.read(&mut buffer[..room]) {
            Ok(0) => return Ok(taken),
            Ok(n) => taken += n as u32,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(taken),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(taken)
}

fn put(mut held: &File, count: u32) -> io::Result<()> {
    held.write_all(&vec![b'+'; count as usize])
}

/// Settle `slots` every `every` until the runtime ends, telling `said` what a
/// look repaired. The pool is owned by the task, so nothing else can write to
/// it between looks.
pub fn keep(
    mut slots: BuildSlots,
    every: std::time::Duration,
    said: impl Fn(Settled) + Send + 'static,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(every).await;
            let Ok((held, settled)) = tokio::task::spawn_blocking(move || {
                let settled = slots.settle(compiler_running);
                (slots, settled)
            })
            .await
            else {
                return;
            };
            slots = held;
            if let Ok(done) = settled {
                if done.restored + done.trimmed > 0 || done.recreated {
                    said(done);
                }
            }
        }
    })
}

/// Whether a compiler is running anywhere on this machine, by name.
///
/// **Any compiler, not only Fleet's.** A build started outside Fleet holds no
/// token of this pool, and counting it only delays a repair that a quiet
/// machine makes a moment later. When the table cannot be read, one is assumed
/// running: tokens are written back late rather than twice.
pub fn compiler_running() -> bool {
    let (program, args) = Priority::Low.command(
        "ps".to_string(),
        vec!["-axo".to_string(), "comm=".to_string()],
        Path::new("/"),
    );
    let Ok(listing) = Command::new(program).args(args).output() else {
        return true;
    };
    if !listing.status.success() {
        return true;
    }
    names_a_compiler(&String::from_utf8_lossy(&listing.stdout))
}

/// Whether a `ps -o comm=` listing names a compiler, by the last part of its path.
fn names_a_compiler(listing: &str) -> bool {
    listing
        .lines()
        .filter_map(|line| line.trim().rsplit('/').next())
        .any(|name| COMPILERS.contains(&name))
}

#[cfg(test)]
pub(crate) fn names_a_compiler_for_test(listing: &str) -> bool {
    names_a_compiler(listing)
}

/// `path`, or where a space in it would split `MAKEFLAGS`, the same file name
/// under `/tmp/armada-<uid>`, a directory only this user may enter.
///
/// **Fleet's machine directory is under `Application Support`**, so the pool
/// was refused at every start on the owner's Mac until 20 Nov 2026 and every
/// build kept its own width: eight at once took the load average to 37.
/// `/tmp` is emptied at a restart, and [`BuildSlots::settle`] makes a fifo
/// that went missing again.
#[allow(unsafe_code)]
fn without_a_space(path: &Path) -> io::Result<PathBuf> {
    if !path.to_string_lossy().contains(char::is_whitespace) {
        return Ok(path.to_path_buf());
    }
    let name = path
        .file_name()
        .filter(|name| !name.to_string_lossy().contains(char::is_whitespace))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "a jobserver file name with a space cannot be written into MAKEFLAGS",
            )
        })?;
    // SAFETY: `getuid` takes nothing and cannot fail.
    let uid = unsafe { libc::getuid() };
    let dir = PathBuf::from(format!("/tmp/armada-{uid}"));
    match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    // Another user could have made it first, or put a link there: take only
    // a real directory that is this user's and nobody else's.
    let held = std::fs::symlink_metadata(&dir)?;
    if !held.is_dir() || held.uid() != uid || held.mode() & 0o077 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{} is not this user's own directory", dir.display()),
        ));
    }
    Ok(dir.join(name))
}

fn is_fifo(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|held| held.file_type().is_fifo())
}

/// Make the fifo, or find it already made. `true` when it was already there.
fn make_fifo(path: &Path) -> io::Result<bool> {
    if is_fifo(path) {
        return Ok(true);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if std::fs::symlink_metadata(path).is_ok() {
        std::fs::remove_file(path)?;
    }
    let made = Command::new("/usr/bin/mkfifo")
        .args(["-m", "600"])
        .arg(path)
        .status()?;
    if made.success() {
        Ok(false)
    } else {
        Err(io::Error::other(format!("mkfifo exited {made}")))
    }
}

fn open_held(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
}

fn open_peek(path: &Path) -> io::Result<File> {
    OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path)
}
