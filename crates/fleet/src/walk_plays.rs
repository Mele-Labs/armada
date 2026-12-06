//! **A built walk is played headless before he is asked about it.** Every walk of the row, the one
//! shown and each take's, is played by the repository's `walks.shots` from the build kept for the
//! commit. One that does not play fails the row, and the Job is told the walk and the line the play
//! ended on, as a failed build is. `docs/concepts/session/showing-a-window.md`, *A native walk*.
//!
//! On 2 Dec 2026 a walk he opened stopped at its second step, because its first pressed a row
//! below the fold: a headless play finds that in seconds, where he found it after the build.

use std::path::Path;

use crate::approved_looks::{played_with, Played};
use crate::daemon::Fleet;
use crate::walk_builds::{shots_in, words_of, Ask};

/// How one walk's headless play ended: its pictures, or the line it ended on.
pub type Play = Result<Vec<ipc::WalkShot>, String>;

/// Where a walk stopped short of Ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    Build,
    Play,
}

/// A log line whose fields carry `why`, as the Armada app logs a walk that did not play.
#[derive(serde::Deserialize)]
struct Logged {
    fields: LoggedWhy,
}

#[derive(serde::Deserialize)]
struct LoggedWhy {
    why: String,
}

/// The line a headless play ended on, or `Ok` where it played: **the last line it printed on
/// stderr**, which a player writes as what stopped it, such as `step 2: nothing named "Done" to press`.
/// Where that line is a log line carrying a `why`, as the Armada app writes, the `why` is the line.
pub fn play_ended(played: Result<Played, String>) -> Result<(), String> {
    let played = played?;
    if played.code == Some(0) {
        return Ok(());
    }
    let last = played.stderr.lines().rev().map(str::trim).find(|line| !line.is_empty());
    let said = |line: &str| ipc::decode::<Logged>("a log line", line.as_bytes()).map_or_else(|_| line.to_string(), |logged| logged.fields.why);
    Err(last.map_or_else(|| format!("it exited {:?} and printed nothing on stderr", played.code), said))
}

/// What a row's plays leave on its build: the first walk's pictures, which native's card shows, and
/// each take's own under its name, which the phone's card tells apart.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pictures {
    pub shots: Vec<ipc::WalkShot>,
    pub take_shots: Vec<ipc::TakeShots>,
}

/// The row once its walks are played, in order: the first walk's pictures, and each of `takes`, a name
/// paired with its walk, with the pictures of that walk's play. Or why the first walk that did not play
/// fails it, naming the walk. **No take has pictures where none of the plays took one**, as in an app
/// with no headless play, so the phone's card draws no empty heading.
pub fn after_plays(plays: impl IntoIterator<Item = (String, Play)>, takes: &[(String, String)]) -> Result<Pictures, String> {
    let mut played: Vec<(String, Vec<ipc::WalkShot>)> = Vec::new();
    for (walk, play) in plays {
        let shots = play.map_err(|error| format!("the walk {walk} did not play: {error}"))?;
        played.push((walk, shots));
    }
    let take_shots: Vec<ipc::TakeShots> = takes
        .iter()
        .map(|(take, walk)| ipc::TakeShots {
            take: take.clone(),
            shots: played.iter().find(|(played, _)| played == walk).map(|(_, shots)| shots.clone()).unwrap_or_default(),
        })
        .collect();
    let take_shots = if take_shots.iter().all(|take| take.shots.is_empty()) { Vec::new() } else { take_shots };
    Ok(Pictures { shots: played.into_iter().next().map(|(_, shots)| shots).unwrap_or_default(), take_shots })
}

/// What the Job is told of a walk that stopped short of Ready at commit `short`, with why.
pub fn failed_told(url: &str, short: &str, why: &str, stopped: Stopped) -> String {
    match stopped {
        Stopped::Build => format!(
            "Your native walk {url} did not build at {short}: {why}. The person is not asked about it until it builds. \
             Fix it and commit: it builds again from your branch."
        ),
        Stopped::Play => format!(
            "Your native walk {url} built at {short} and did not play headless: {why}. The person is not asked about it \
             until it plays. Fix the walk or the screen and commit: it is built and played again from your branch."
        ),
    }
}

impl Fleet {
    /// `walk` played headless from the build at `binary` into `shots/<walk>` beside it, so its
    /// pictures go when the build is pruned, **with the build's env at utility priority**, so a
    /// loaded machine holds it in the build's turns. An app with no headless play is not played.
    pub(crate) async fn walk_played(&self, ask: &Ask, binary: &Path, walk: &str) -> Play {
        let Some(shots) = ask.place.walks.shots() else { return Ok(Vec::new()) };
        let into = binary.parent().ok_or("the build is kept in no folder")?.join("shots").join(walk);
        let _ = std::fs::remove_dir_all(&into);
        std::fs::create_dir_all(&into).map_err(|why| format!("{}: {why}", into.display()))?;
        let words = words_of(shots, &[("binary", &binary.display().to_string()), ("walk", walk), ("shots", &into.display().to_string())])?;
        let env = self.walk_env(&ask.session);
        play_ended(played_with(binary, &words, &env, checks_runner::Priority::Low).await)?;
        Ok(shots_in(&into, walk))
    }
}
