//! `armada` — one binary, and its verbs.
//!
//! `serve` is the daemon; `check` and `run` execute one thing the repository's
//! Manifest declares; `covers` names the Checks a change hits; `clean` gives its worktrees, branches and Jobs back;
//! `mcp` relays an agent's session to the door Fleet serves; `worktree` leases
//! from the pool of warm worktrees. Each verb's own
//! module holds what it does and why.
//!
//! # What exits non-zero
//!
//! A genuine refusal — a command line that could not be read, a name the
//! Manifest does not declare, a Fleet that would not start, a clean that could
//! not finish. `check` and `run` carry the command's own exit code out, because
//! a person running a Check by hand wants the answer the Check gave.
//!
//! **`serve` against a live Fleet exits `0`** and names the pid. The state the
//! caller asked for is the state that already holds, and v1's `start` carried a
//! test by that name. `serve`'s module doc holds the whole argument, including
//! the one launchd-shaped rule that is deliberately not implemented yet.

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;

use armada::clean::Scope;
use armada::cli::{self, TestMapAct, Usage, Verb, WorktreeAct};
use armada::declared::{Asked, Registry};
use armada::{clean, declared, leasing, say, serve};

#[tokio::main]
async fn main() -> ExitCode {
    let asked = match cli::read(std::env::args().skip(1)) {
        Ok(asked) => asked,
        Err(misread) => {
            eprintln!("{misread}");
            return ExitCode::FAILURE;
        }
    };

    match asked {
        Verb::Help => {
            print!("{Usage}");
            ExitCode::SUCCESS
        }
        Verb::Serve { repository } => match serve::serve(repository).await {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                chain("Fleet did not start", why.as_ref());
                ExitCode::FAILURE
            }
        },
        Verb::Check {
            name,
            tests,
            changed,
        } => {
            let paths = match changed {
                true => match changed_on_stdin() {
                    Ok(paths) => Some(paths),
                    Err(code) => return code,
                },
                false => None,
            };
            let tests: Vec<&str> = tests.iter().map(String::as_str).collect();
            let asked = match (tests.is_empty(), &paths) {
                (false, _) => Asked::Tests(&tests),
                (true, Some(paths)) => armada::reaching::asked_changed(
                    paths,
                    checks_runner::Priority::from_env(),
                    checks_runner::CheckWidth::is_sole_tenant(),
                ),
                (true, None) => Asked::Whole,
            };
            declared_by_the_manifest(Registry::Checks, &name, asked, "check").await
        }
        Verb::Run { name } => {
            declared_by_the_manifest(Registry::Commands, &name, Asked::Whole, "run").await
        }
        Verb::Covers => checks_this_change_hits(),
        Verb::Clean { everything } => clean_this_repository(everything),
        // **Blocking, on the runtime's own thread, and alone there.** This
        // verb is a pipe with one message in flight; nothing else is running
        // to be starved. `armada::mcp` holds the argument.
        Verb::Mcp => armada::mcp::speak(),
        Verb::McpHeaders { args } => {
            let result = match args.as_slice() {
                [name, url] => adapters::McpHeaderKeys::write_headers(name, url, std::io::stdout().lock()),
                _ => Err(String::from("An MCP header helper needs its server name and URL.")),
            };
            match result {
                Ok(()) => ExitCode::SUCCESS,
                Err(why) => {
                    eprintln!("{why}");
                    ExitCode::FAILURE
                }
            }
        }
        Verb::SessionKeep { args } => match fleet::session_host::keeper::run(args).await {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                eprintln!("{why}");
                ExitCode::FAILURE
            }
        },
        Verb::CodexTurns { args } => match args.iter().position(|arg| arg == "--") {
            Some(2) => {
                let code = tokio::task::spawn_blocking(move || adapters::run_turns(&args[0], &args[1], &args[3..]))
                    .await
                    .unwrap_or(1);
                ExitCode::from(u8::try_from(code).unwrap_or(1))
            }
            _ => {
                eprintln!("usage: armada codex-turns <job> <thread file> -- <codex> <flags>");
                ExitCode::FAILURE
            }
        },
        Verb::TerminalKeep { args } => {
            // Blocking threads and sleeps, so off the runtime's workers.
            match tokio::task::spawn_blocking(move || fleet::terminal_keeping::run(args)).await {
                Ok(Ok(())) => ExitCode::SUCCESS,
                Ok(Err(why)) => {
                    eprintln!("{why}");
                    ExitCode::FAILURE
                }
                Err(why) => {
                    eprintln!("{why}");
                    ExitCode::FAILURE
                }
            }
        }
        Verb::Report => {
            let Ok(cwd) = std::env::current_dir() else {
                eprintln!("the working directory could not be read");
                return ExitCode::FAILURE;
            };
            // Blocking reads and a blocking request, so off the runtime's workers.
            match tokio::task::spawn_blocking(move || armada::reporting::report(&cwd)).await {
                Ok(text) => {
                    println!("{text}");
                    ExitCode::SUCCESS
                }
                Err(why) => {
                    eprintln!("{why}");
                    ExitCode::FAILURE
                }
            }
        }
        Verb::Job(act) => armada::job::run(act),
        Verb::BuildRevert => build_reverted(),
        Verb::BuildRehearse => build_rehearsed(),
        Verb::BuildSwap => build_swapped(),
        Verb::BuildPreviewPair { from, to, revert } => preview_pair_swapped(&from, &to, revert),
        Verb::BuildSettle { was } => build_settled(was),
        Verb::FleetStart => fleet_started(),
        Verb::DiskReclaim { help } => armada::disk::run(help),
        Verb::Worktree(act) => worktree_verb(act),
        Verb::TestMap(TestMapAct::Record { check, out }) => record_the_test_map(&check, &out),
        Verb::WatchLine { reader, values } => watch_line(reader, values).await,
    }
}

/// Where the kept builds and the store are, or none and why on stderr.
fn kept_support() -> Option<PathBuf> {
    let Some(home) = std::env::var_os("HOME") else {
        eprintln!("HOME is not set, so there are no kept builds to read");
        return None;
    };
    Some(fleet::runtime::support_dir(&home.to_string_lossy()))
}

/// Start the Fleet launchd holds, and say which of the three it was. The label and plist are the ones `scripts/restart` uses.
fn fleet_started() -> ExitCode {
    let Some(support) = kept_support() else {
        return ExitCode::FAILURE;
    };
    let alive = |pid| matches!(fleet::process::holder_of(pid), Ok(fleet::process::Holder::Held(_)));
    if let Some(pid) = armada::fleet_start::restart_under_way(&support, alive) {
        eprintln!("A restart is under way as pid {pid}, and it starts Fleet itself. Its log is ~/Library/Logs/Armada/restart.log.");
        return ExitCode::FAILURE;
    }
    let label = fleet::kept_builds::fleet_label();
    let plist = support.join(format!("{label}.plist"));
    let started = std::env::var_os("HOME")
        .ok_or_else(|| String::from("HOME is not set"))
        .and_then(|home| armada::fleet_start::uid_of(std::path::Path::new(&home)))
        .and_then(|uid| armada::fleet_start::start(&armada::fleet_start::OnThisMac, uid, &label, &plist));
    match started {
        Ok(started) => {
            println!("{started}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// Open a copy of the store with this build, and say if it could not.
fn build_rehearsed() -> ExitCode {
    let Some(support) = kept_support() else {
        return ExitCode::FAILURE;
    };
    match fleet::kept_builds::rehearse(&support, &fleet::kept_builds::OnThisMac) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// Wait for the Fleet just booted to answer, or swap back and say why. Fails either way it did not answer.
fn build_settled(was: Option<u32>) -> ExitCode {
    let Some(support) = kept_support() else {
        return ExitCode::FAILURE;
    };
    let label = fleet::kept_builds::fleet_label();
    let stamp = fleet::kept_builds::stamp_now();
    match fleet::kept_builds::settle(&support, &label, was, &stamp, &fleet::kept_builds::OnThisMac) {
        Ok(fleet::kept_builds::Settled::Healthy) => ExitCode::SUCCESS,
        Ok(fleet::kept_builds::Settled::SwappedBack { why, reverted }) => {
            eprintln!("{why}");
            eprintln!("Swapped back: Fleet runs {}, and {} is marked as one that did not come up", reverted.to.name, reverted.from.name);
            ExitCode::FAILURE
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn preview_pair_swapped(from: &str, to: &str, revert: bool) -> ExitCode {
    let Some(support) = kept_support() else { return ExitCode::FAILURE };
    let label = fleet::kept_builds::fleet_label();
    let stamp = fleet::kept_builds::stamp_now();
    match fleet::kept_builds::transition_preview_pair(
        &support, &label, &stamp, from, to, revert, &fleet::kept_builds::OnThisMac,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// Swap onto the kept snapshot and say where Fleet is now. Fleet's Swap press starts it, detached,
/// from the running build, which settles the swap and swaps back from a Fleet that does not answer.
fn build_swapped() -> ExitCode {
    let Some(support) = kept_support() else {
        return ExitCode::FAILURE;
    };
    let label = fleet::kept_builds::fleet_label();
    let stamp = fleet::kept_builds::stamp_now();
    let outcome = fleet::kept_builds::swap_onto(&support, &label, &stamp, &fleet::kept_builds::OnThisMac);
    // The Fleet that started this reads the file back, once a Fleet is up again.
    fleet::kept_builds::swap_ended(&support, &outcome);
    match outcome {
        Ok(fleet::kept_builds::Settled::Healthy) => {
            println!("Swapped onto the kept build");
            ExitCode::SUCCESS
        }
        Ok(fleet::kept_builds::Settled::SwappedBack { why, reverted }) => {
            eprintln!("{why}");
            eprintln!("Swapped back: Fleet runs {}, and {} is marked as one that did not come up", reverted.to.name, reverted.from.name);
            ExitCode::FAILURE
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// Swap Fleet and Bridge back onto the build before this one, and say where they are now.
fn build_reverted() -> ExitCode {
    let Some(support) = kept_support() else {
        return ExitCode::FAILURE;
    };
    // The same override `scripts/restart` reads, so a scratch Fleet's revert never reaches the owner's.
    let label = fleet::kept_builds::fleet_label();
    let stamp = fleet::kept_builds::stamp_now();
    let outcome = fleet::kept_builds::revert(&support, &label, &stamp, &fleet::kept_builds::OnThisMac);
    // The Fleet that started this reads the file back, once a Fleet is up again.
    fleet::kept_builds::revert_ended(&support, &outcome);
    match outcome {
        Ok(reverted) => {
            println!("Fleet runs {}, built {} from {}", reverted.to.name, reverted.to.built_at, reverted.to.commit);
            println!("{} is kept as the previous build", reverted.from.name);
            if reverted.native_reopened {
                println!("The native Bridge reopened on it");
            }
            if let Some(copy) = reverted.store_copy {
                println!("The store as it stood before: {}", copy.display());
            }
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// One reading by an Armada watch reader, in the folder Fleet ran it in, printed as its line.
/// **Off the runtime's workers**: a reader calls its provider with a blocking client.
async fn watch_line(reader: String, values: Vec<String>) -> ExitCode {
    let Ok(cwd) = std::env::current_dir() else {
        eprintln!("the working directory could not be read");
        return ExitCode::FAILURE;
    };
    let read = tokio::task::spawn_blocking(move || adapters::read_watch(&reader, &values, &cwd)).await;
    let line = match read {
        Ok(Ok(reading)) => ipc::watch_line(&reading).map_err(|why| why.to_string()),
        Ok(Err(why)) => Err(why),
        Err(why) => Err(why.to_string()),
    };
    match line {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// Measure one Check's laps here and write them to `out`. Slow and heavy by design: CI runs it
/// after a merge, and it is never a command for a shared machine's foreground.
fn record_the_test_map(check: &str, out: &std::path::Path) -> ExitCode {
    let Ok(root) = std::env::current_dir() else {
        eprintln!("the working directory could not be read");
        return ExitCode::FAILURE;
    };
    let jobs = armada::settings::now_or_shipped().get(config::settings::DRONES_AT_ONCE);
    let width = checks_runner::CheckWidth::read(usize::try_from(jobs).unwrap_or(1));
    match armada::recording::record(&root, check, out, width, &armada::recording::collector_for) {
        Ok(recorded) => {
            println!("{recorded}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn worktree_verb(act: WorktreeAct) -> ExitCode {
    let Ok(cwd) = std::env::current_dir() else {
        eprintln!("the working directory could not be read");
        return ExitCode::FAILURE;
    };
    ExitCode::from(match act {
        WorktreeAct::Lease { branch, existing } => leasing::lease(&cwd, &branch, existing),
        WorktreeAct::Release { path } => leasing::release(&cwd, path),
        WorktreeAct::Status => leasing::status(&cwd),
        WorktreeAct::Add => leasing::reshape(&cwd, |pool| {
            pool.add()
                .map(|n| format!("slot-{n} added; the next lease makes it"))
        }),
        WorktreeAct::Remove { slot } => leasing::reshape(&cwd, |pool| {
            pool.remove(slot).map(|()| format!("slot-{slot} removed"))
        }),
        WorktreeAct::Close { slot } => leasing::reshape(&cwd, |pool| {
            pool.close(slot)
                .map(|()| format!("slot-{slot} closed; no lease takes it until it is opened"))
        }),
        WorktreeAct::Open { slot } => leasing::reshape(&cwd, |pool| {
            pool.open(slot).map(|()| format!("slot-{slot} open"))
        }),
    })
}

/// Run one Check or one Command in the repository the caller is standing in.
///
/// **The working directory, never a search upward.** `Setup::at` refuses to
/// adopt an ancestor's Manifest for the daemon, and a Check that quietly ran
/// under a different repository's declaration would be the same failure with
/// less warning.
async fn declared_by_the_manifest(
    registry: Registry,
    name: &str,
    asked: Asked<'_>,
    verb: &str,
) -> ExitCode {
    let root = match std::env::current_dir() {
        Ok(root) => root,
        Err(why) => {
            eprintln!("the working directory could not be read: {why}");
            return ExitCode::FAILURE;
        }
    };
    let slots = declared::machine_slots();
    let filter = match asked {
        Asked::Tests(tests) => Some(tests.join(" ")),
        _ => None,
    };
    // A Session's agent running a Check in its slot: Fleet is told at both ends. Only a Check.
    let told = match registry {
        Registry::Checks => armada::session_checks::begin(&root, name, filter.as_deref()),
        Registry::Commands => None,
    };
    let began = std::time::Instant::now();
    let cpu_before = checks_runner::children_cpu();
    let executed = declared::execute_told(
        &root,
        registry,
        name,
        asked,
        armada::settings::now_or_shipped().get(config::settings::CHECK_SECONDS),
        slots.as_ref(),
        // Agent priority unless `ARMADA_CHECK_PRIORITY=normal`, which the
        // merge line sets on every Check it runs.
        checks_runner::Priority::from_env(),
        told.as_ref(),
        Some(&armada::test_map::from_fleet),
    )
    .await;
    let cpu = cpu_before.zip(checks_runner::children_cpu()).map(|(before, after)| after.saturating_sub(before));
    match executed {
        Ok(ran) => {
            if let Some(told) = told {
                told.end(&ran, began.elapsed(), cpu);
            }
            say::ran(&ran, verb);
            ExitCode::from(ran.status())
        }
        Err(why) => {
            if let Some(told) = told {
                told.refused(&why.to_string(), began.elapsed(), cpu);
            }
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// Print, one per line, every Check the Manifest in the working directory runs
/// on the paths read from stdin. Nothing printed is an answer: no Check applies.
fn checks_this_change_hits() -> ExitCode {
    let root = match std::env::current_dir() {
        Ok(root) => root,
        Err(why) => {
            eprintln!("the working directory could not be read: {why}");
            return ExitCode::FAILURE;
        }
    };
    let changed = match changed_on_stdin() {
        Ok(changed) => changed,
        Err(code) => return code,
    };
    match declared::covering(&root, &changed) {
        Ok(names) => {
            for name in names {
                println!("{name}");
            }
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// The changed paths, one per line on stdin, for `covers` and `check --changed`.
fn changed_on_stdin() -> Result<Vec<String>, ExitCode> {
    let mut read = String::new();
    if let Err(why) = std::io::Read::read_to_string(&mut std::io::stdin(), &mut read) {
        eprintln!("the changed paths could not be read from stdin: {why}");
        return Err(ExitCode::FAILURE);
    }
    Ok(read
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect())
}

fn clean_this_repository(everything: bool) -> ExitCode {
    let (Ok(root), Ok(runtime_file)) = (std::env::current_dir(), fleet::runtime::machine_path())
    else {
        eprintln!("the working directory and HOME are both needed, and one of them is not there");
        return ExitCode::FAILURE;
    };
    let machine: PathBuf = runtime_file
        .parent()
        .expect("the runtime file has a directory")
        .to_path_buf();

    let scope = match everything {
        true => Scope::AndTheMachine,
        false => Scope::Repository,
    };
    match clean::clean(&root, &machine, scope) {
        Ok(cleaned) => {
            say::cleaned(&cleaned);
            match cleaned.faults.is_empty() {
                true => ExitCode::SUCCESS,
                // Every fault was already named on its own line. This is only
                // the status, so a script wrapping it can tell.
                false => ExitCode::FAILURE,
            }
        }
        Err(why) => {
            // **The reason leads and the outcome trails.** This read
            // `nothing was cleaned: {why}`, and the owner read the first
            // three words as "nothing is running" and stopped there — which
            // is the opposite of what it was saying. What a person can act on
            // goes first; that nothing happened is the least useful part and
            // is what a reader infers anyway from a command that refused.
            eprintln!("{why}\n\nNothing was cleaned.");
            ExitCode::FAILURE
        }
    }
}

/// The whole cause chain, outermost first.
///
/// A failure is carried as a chain rather than a sentence, and printing only
/// the outermost link would throw away the part that says what actually went
/// wrong — which is the entire reason the chain is not flattened until it
/// reaches the wire.
fn chain(what: &str, why: &dyn Error) {
    eprintln!("{what}: {why}");
    let mut cause = why.source();
    while let Some(link) = cause {
        eprintln!("  caused by: {link}");
        cause = link.source();
    }
}
