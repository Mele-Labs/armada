//! The Checks a repository keeps for the moment a pull request opens, run on a Job's changes when
//! its agent goes to open one. `docs/contracts/configuration.md`, *Where a Check runs*.
//!
//! **Which Checks, and for which paths, is `config::pre_pr_checks`'s** and so `armada covers`'s: a
//! workspace's Check runs when the change reaches that workspace, and not otherwise.
//!
//! **Quiet where it cannot tell**: a Job with no slot, or changes that will not read, answers
//! `passed`. The pull request is then opened as it was before this existed, and CI is the gate.
//!
//! **Answered within [`ANSWER_WITHIN`] whatever the Checks take**: the hook stops waiting soon after,
//! and a hook that gave up could only say Fleet did not answer. A Check the time does not reach is
//! named in `unrun` rather than run, and the agent is told which and why.
//!
//! **Not where the slot has uncommitted changes**: the Checks read files on disk, so they would
//! pass on work the pull request will not carry. The agent is told to commit, and no Check runs.

use std::path::Path;
use std::time::{Duration, Instant};

use api::Refusal;
use config::settings as keys;
use checks_runner::{Attempt, CheckWidth};
use ipc::{CheckBeforePr, ManifestId, PrePrCheckRan, PrePrChecked};
use verification::Exit;

use crate::approved_looks_checking::Compared;
use crate::daemon::Fleet;

const PRE_PR_UNNAMED: &str = "fleet.pre_pr_unnamed";

/// **How long the whole answer may take**: every Check and the looks after them. Under the 300 s the
/// mod's hook waits (`PRE_PR_WAIT_MS` in `plugins/armada/hooks/register.ts`), so the hook always reads
/// an answer, and a Fleet that is out or wedged is the only silence it reports.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(270);

/// Less time than this left is not worth starting a Check in: it is named as unrun instead.
const LEAST_TURN: Duration = Duration::from_secs(1);

/// The name `unrun` gives the kept looks when the time ran out before they were compared.
const LOOKS: &str = "looks";

/// What a pre-PR Check is held to: how long one is given before it counts as failed, and how many of the
/// last lines of its output the agent is told. `timeouts.prePrCheckSeconds` and `limits.prePrTailLines`
/// say them. `whole` is [`ANSWER_WITHIN`], which no setting moves since the hook's wait is fixed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub budget: Duration,
    pub tail_lines: usize,
    pub whole: Duration,
}

impl Bounds {
    /// What the two settings are on this machine now.
    pub fn now(settings: &config::settings::Resolved) -> Bounds {
        Bounds {
            budget: settings.get(keys::PRE_PR_CHECK_SECONDS),
            tail_lines: usize::try_from(settings.get(keys::PRE_PR_TAIL_LINES)).unwrap_or(0),
            whole: ANSWER_WITHIN,
        }
    }

    /// The values the settings ship with, for a test.
    #[cfg(any(test, feature = "test-support"))]
    pub const SHIPPED: Bounds = Bounds { budget: Duration::from_secs(4 * 60), tail_lines: 40, whole: ANSWER_WITHIN };
}

/// One Check to run: its key, its command, the directory it runs in, the exit it expects and the
/// width its `${width}` is filled with, as at a gate.
pub struct ToRun {
    pub name: String,
    pub run: String,
    pub dir: std::path::PathBuf,
    pub expect: i64,
    pub width: CheckWidth,
}

/// Run each in turn, and say what they came to. **Every Check runs, so a second failure is in the
/// same answer as the first** and the agent fixes both before it asks again, while `bounds.whole` lasts.
pub async fn ran(checks: Vec<ToRun>, bounds: Bounds) -> PrePrChecked {
    ran_by(checks, bounds, Instant::now() + bounds.whole).await
}

/// `ran`, against a deadline set when the call arrived. **A Check is given its budget or what is
/// left, whichever is less**; one the deadline cut short, or never reached, is unrun, not failed.
async fn ran_by(checks: Vec<ToRun>, bounds: Bounds, until: Instant) -> PrePrChecked {
    let mut ran: Vec<PrePrCheckRan> = Vec::new();
    let mut unrun: Vec<String> = Vec::new();
    for check in checks {
        let left = until.saturating_duration_since(Instant::now());
        if left < LEAST_TURN {
            unrun.push(check.name);
            continue;
        }
        let given = bounds.budget.min(left);
        let run = checks_runner::resolve_width(&check.run, check.width);
        let attempt = checks_runner::run(&run, &check.dir, given).await;
        if given < bounds.budget && matches!(attempt.exit, Exit::TimedOut { .. }) {
            unrun.push(check.name);
            continue;
        }
        ran.push(PrePrCheckRan {
            passed: passed(&attempt.exit, check.expect),
            tail: tail(&run, &attempt, bounds.tail_lines),
            name: check.name,
        });
    }
    PrePrChecked {
        passed: ran.iter().all(|one| one.passed),
        says: says(&ran, &unrun, bounds.whole),
        checks: ran,
        unrun,
    }
}

/// How many dirty paths the agent is told by name.
const DIRTY_LISTED: usize = 10;

/// **The Checks read the slot's files, and the pull request carries its commits**: an agent that
/// formatted and did not commit would pass here and open a pull request with the unformatted code.
/// So a slot with any uncommitted change that git does not ignore (untracked files too, since a new
/// file left out of the commit is left out of the pull request) answers `passed: false` and runs
/// nothing. `None` where the slot is clean or git will not say, so the Checks run as before.
pub fn commit_first(slot: &Path) -> Option<PrePrChecked> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(slot)
        .args(["--no-optional-locks", "status", "--porcelain", "-z", "--untracked-files=all"])
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut dirty: Vec<String> = Vec::new();
    let mut entries = text.split('\0');
    while let Some(entry) = entries.next() {
        if entry.len() > 3 {
            dirty.push(entry[3..].to_string());
        }
        // A rename or copy names its old path in the entry after.
        if entry.starts_with('R') || entry.starts_with('C') {
            entries.next();
        }
    }
    if dirty.is_empty() {
        return None;
    }
    let mut says = String::from(
        "Not opened: this repository checks a change before its pull request opens, and the Checks read the files \
         on disk while the pull request carries only what is committed. Commit these changes, then run gh pr create again:\n",
    );
    for path in dirty.iter().take(DIRTY_LISTED) {
        says.push_str(&format!("  {path}\n"));
    }
    if dirty.len() > DIRTY_LISTED {
        says.push_str(&format!("  and {} more\n", dirty.len() - DIRTY_LISTED));
    }
    Some(PrePrChecked { passed: false, says, ..PrePrChecked::default() })
}

/// `ran`, once the slot's changes are committed. No Check to run asks nothing of the slot.
pub async fn ran_in(slot: std::path::PathBuf, checks: Vec<ToRun>, bounds: Bounds) -> PrePrChecked {
    ran_in_by(slot, checks, bounds, Instant::now() + bounds.whole).await
}

async fn ran_in_by(slot: std::path::PathBuf, checks: Vec<ToRun>, bounds: Bounds, until: Instant) -> PrePrChecked {
    if checks.is_empty() {
        return ran_by(checks, bounds, until).await;
    }
    let held = tokio::task::spawn_blocking(move || commit_first(&slot)).await.ok().flatten();
    match held {
        Some(answer) => answer,
        None => ran_by(checks, bounds, until).await,
    }
}

fn passed(exit: &Exit, expect: i64) -> bool {
    matches!(exit, Exit::Code(code) if i64::from(*code) == expect)
}

/// The command and the last lines of what it printed, or why it never printed anything.
fn tail(command: &str, attempt: &Attempt, tail_lines: usize) -> String {
    let printed = format!("{}{}", attempt.output.stdout, attempt.output.stderr);
    let lines: Vec<&str> = printed.lines().collect();
    let kept = lines[lines.len().saturating_sub(tail_lines)..].join("\n");
    let ended = match &attempt.exit {
        Exit::Code(code) => format!("exited {code}"),
        Exit::Signalled { signal } => format!("ended by signal {signal}"),
        Exit::TimedOut { after } => format!("timed out after {}s", after.as_secs()),
        Exit::NeverRan(why) => format!("never ran: {why:?}"),
    };
    format!("$ {command}\n{kept}\n({ended})")
}

/// What the agent reads where something failed or never ran: empty where all ran and passed.
fn says(ran: &[PrePrCheckRan], unrun: &[String], whole: Duration) -> String {
    let failed: Vec<&PrePrCheckRan> = ran.iter().filter(|one| !one.passed).collect();
    let short = (!unrun.is_empty()).then(|| {
        format!(
            "Not run, since the pre-PR checks have {} s in all and it ran out first: {}.",
            whole.as_secs(),
            unrun.join(", ")
        )
    });
    if failed.is_empty() {
        return match short {
            Some(short) => format!(
                "The pre-PR checks did not all run. {short} Every check that ran passed. Run gh pr create again \
                 to open the pull request without the rest; CI is then their only gate.\n"
            ),
            None => String::new(),
        };
    }
    let mut out = String::from(
        "Not opened: this repository checks a change before its pull request opens, and the Checks below failed. \
         Fix them, commit, and run gh pr create again.\n",
    );
    for one in failed {
        out.push_str(&format!("\n{} failed:\n{}\n", one.name, one.tail));
    }
    if let Some(short) = short {
        out.push_str(&format!("\n{short}\n"));
    }
    out
}

/// The slot `id` holds that `dir` is in, read through links on both sides: the slot a pull request is
/// opened from, which need not be the one the Job's row names.
fn held_slot_holding(served: &crate::repositories::Served, id: &str, dir: &Path) -> Option<String> {
    let real = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let dir = real(dir);
    crate::slot_holders::slots_of(served, id)
        .into_iter()
        .map(|slot| adapter_traits::slot_path(served.root().trim_end_matches('/'), slot))
        .find(|slot| dir.starts_with(real(Path::new(slot))))
}

impl Fleet {
    /// `check_before_pr`: the pre-PR Checks the Job's changes reach, run in its slot. **The Job is
    /// placed by the connection** where Fleet hosts it, else by the body, as `show_window`'s is.
    pub async fn pre_pr_checked(
        &self,
        caller: Option<api::Caller>,
        asked: CheckBeforePr,
    ) -> Result<PrePrChecked, Refusal> {
        let id = caller
            .and_then(|caller| self.session_holding(&caller))
            .or_else(|| asked.session_id.map(|named| named.as_str().trim().to_string()))
            .filter(|id| !id.is_empty())
            .ok_or_else(|| self.hosted_refusal(PRE_PR_UNNAMED, "a job whose pull request is to open"))?;
        let bounds = Bounds::now(&self.machine_settings().now());
        let until = Instant::now() + bounds.whole;
        let (_, hosting) = self.session_and_hosting(&id).await?;
        let served = self.served_named(Some(&ManifestId::carried(&hosting.manifest_id)))?;
        let nothing = PrePrChecked { passed: true, ..PrePrChecked::default() };
        if hosting.lease_slot.is_none() {
            return Ok(nothing);
        }
        let slot = asked
            .dir
            .as_deref()
            .and_then(|dir| held_slot_holding(&served, &id, Path::new(dir)))
            .unwrap_or_else(|| Self::directory_of(&served, &hosting));
        let base = crate::clashing::base_of(&served);
        let read = slot.clone();
        let changed = tokio::task::spawn_blocking(move || crate::clashing::changed_since_base(Path::new(&read), &base))
            .await;
        let configured = match changed {
            Ok(Ok(changed)) => {
                self.configured_checked(&served, &slot, changed.into_iter().collect(), bounds, until).await
            }
            _ => nothing,
        };
        Ok(self.with_looks(&id, configured, bounds.whole, until).await)
    }

    /// **The looks the Job kept, set against its head commit** after the Checks: a look that drifted fails
    /// the pull request's opening as a Check does, and the Job is told which steps and where the pictures are.
    /// A Job that kept none runs nothing. A slot with changes to commit is told that first, as before.
    /// **The looks get what is left of the answer's time**, and where it runs out they are unrun.
    async fn with_looks(&self, id: &str, mut answer: PrePrChecked, whole: Duration, until: Instant) -> PrePrChecked {
        if answer.checks.is_empty() && !answer.passed {
            return answer;
        }
        let left = until.saturating_duration_since(Instant::now());
        let wait = crate::approved_looks_checking::BUILD_WAIT.min(left);
        // At least a moment: a Job that kept no looks answers at once, and is not told they ran out.
        let looks = match tokio::time::timeout(left.max(LEAST_TURN), self.looks_compared(id, None, wait)).await {
            Ok(looks) => looks,
            Err(_) => {
                answer.unrun.push(LOOKS.to_string());
                answer.says = says(&answer.checks, &answer.unrun, whole);
                return answer;
            }
        };
        if looks.is_empty() {
            return answer;
        }
        for (look, compared) in looks {
            let (passed, tail) = match compared {
                Compared::Same => (true, String::new()),
                Compared::Drifted(text) | Compared::Unrun(text) => (false, text),
            };
            answer.checks.push(PrePrCheckRan { name: format!("look:{}", look.walk), passed, tail });
        }
        answer.passed = answer.checks.iter().all(|one| one.passed);
        answer.says = says(&answer.checks, &answer.unrun, whole);
        answer
    }

    async fn configured_checked(
        &self,
        served: &crate::repositories::Served,
        slot: &str,
        changed: Vec<String>,
        bounds: Bounds,
        until: Instant,
    ) -> PrePrChecked {
        let workspaces = served.workspaces();
        let to_run: Vec<ToRun> = config::pre_pr_checks(served.manifest(), &workspaces, &changed)
            .into_iter()
            .filter_map(|(manifest, name)| {
                let check = manifest.check(name)?;
                Some(ToRun {
                    name: match manifest.dir() {
                        "" => name.to_string(),
                        dir => format!("{dir}:{name}"),
                    },
                    run: check.run().to_string(),
                    dir: Path::new(&slot).join(manifest.dir()),
                    expect: check.expect_exit_code(),
                    width: self.places_width().narrowed_to(check.width()),
                })
            })
            .collect();
        ran_in_by(std::path::PathBuf::from(slot), to_run, bounds, until).await
    }
}
