//! What the forge says about a repository's base branch: where it stands, what
//! CI ran on that commit, a failed job's log, and the pull request that merged
//! it. `docs/concepts/fleet.md`, *What Fleet knows about main's CI*.
//!
//! **Five small asks, never one big one**, so Fleet pays for each only when it
//! needs it: the head is a ref lookup, the runs are asked once the head moves,
//! a log is asked for a failed job only, and the pull request only for a red.
//! The open pull requests are one listing, whatever their number.
//!
//! **No parse**, `crate::under_review`'s way: `--jq` reduces to `@tsv` and the
//! vendor's words (`success`, `timed_out`, ...) stop in [`state_of`].

use std::io::Read;
use std::process::Stdio;

use adapter_traits::{
    CiRun, CiRuns, CiState, FromOutside, MergedPull, OpenPull, OpenPulls, PullFacts,
    PullMergeable, PullReview, RecentlyMerged, RecentlyMergedPulls,
};

use crate::delivery::{read_in, run_in, FORGE};
use crate::under_review::as_written;

/// How much of a log's end is kept. A failure is printed last and a log runs to
/// megabytes; 256 KiB holds a runner's whole summary with room to spare.
pub(crate) const LOG_TAIL: usize = 256 * 1024;

const RUNS: &str = "\
    .check_runs[] | [(.id | tostring), (.name // \"\"), (.status // \"\"), \
    (.conclusion // \"\"), (.html_url // .details_url // \"\")] | @tsv";

/// The commit `base` is at on the forge, read as a ref and nothing dearer.
pub(crate) fn head(in_repo: &str, base: &str) -> Option<String> {
    let path = format!("repos/{{owner}}/{{repo}}/git/ref/heads/{base}");
    let said = asked(in_repo, &["api", &path, "--jq", ".object.sha"])?;
    let sha = said.trim();
    is_a_commit(sha).then(|| sha.to_string())
}

/// Every CI job on `commit`. `None` where the forge would not answer.
pub(crate) fn runs(in_repo: &str, commit: &str) -> Option<CiRuns> {
    if !is_a_commit(commit) {
        return None;
    }
    let path = format!("repos/{{owner}}/{{repo}}/commits/{commit}/check-runs?per_page=100");
    let said = asked(in_repo, &["api", "--paginate", &path, "--jq", RUNS])?;
    let rows = rows_of_lines(&said).map(|row| {
        superseded_as_skipped(row, |id| {
            let path = format!("repos/{{owner}}/{{repo}}/check-runs/{id}/annotations");
            asked(in_repo, &["api", &path, "--jq", ".[].message"])
        })
    });
    Some(folded_rows(rows))
}

/// The commit the merge queue last tested pull request `number` on: the head of the newest
/// queue run whose branch the forge named for it. The branch is gone once the entry is, and the
/// run and its commit are not.
pub(crate) fn queue_commit_of(in_repo: &str, base: &str, number: u64) -> Option<String> {
    let path = "repos/{owner}/{repo}/actions/runs?event=merge_group&per_page=100";
    let jq = format!(
        ".workflow_runs[] | select(.head_branch | startswith(\"{}\")) | .head_sha",
        queue_branch_prefix(base, number)
    );
    let said = asked(in_repo, &["api", path, "--jq", &jq])?;
    said.lines().map(str::trim).find(|line| is_a_commit(line)).map(str::to_string)
}

/// `gh-readonly-queue/main/pr-12-`: the dash ends the number, so #1 is not #12.
pub(crate) fn queue_branch_prefix(base: &str, number: u64) -> String {
    format!("gh-readonly-queue/{base}/pr-{number}-")
}

/// **One job a name.** A commit that went through the merge queue and then main has a run of the
/// same jobs from each, and a re-run adds a third. The newest stands, by the forge's own id, which
/// only grows; a skipped job never replaces one that ran, because a path filter on the later run
/// is not a pass for the earlier run's failure.
#[cfg(test)]
pub(crate) fn folded_runs(lines: &str) -> CiRuns {
    folded_rows(rows_of_lines(lines))
}

fn rows_of_lines(lines: &str) -> impl Iterator<Item = RunRow> + '_ {
    lines.lines().filter(|line| !line.is_empty()).filter_map(run_of_line)
}

/// GitHub's annotation on a job its concurrency group cancelled because a newer one was waiting.
const SUPERSEDED: &str = "Canceling since a higher priority waiting request";

/// **A job cancelled for a newer one waiting did not fail**: it reads as skipped, so a release
/// dropped for the next push's release is no red main (bug armada-6epa). A job cancelled at its
/// timeout or by a person says otherwise in its annotations, and stays a failure. `annotations`
/// reads a cancelled job's annotation messages by its id, and is asked of no other job.
pub(crate) fn superseded_as_skipped(mut row: RunRow, annotations: impl FnOnce(&str) -> Option<String>) -> RunRow {
    let cancelled =
        row.conclusion == "cancelled" && !row.id.is_empty() && row.id.bytes().all(|byte| byte.is_ascii_digit());
    if cancelled && annotations(&row.id).is_some_and(|said| said.lines().any(|line| line.trim_start().starts_with(SUPERSEDED))) {
        row.conclusion = "skipped".to_string();
    }
    row
}

/// One job as the forge lists it: its id, name, status, conclusion and where a person reads it.
/// An empty id is no job.
pub(crate) struct RunRow {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) status: String,
    pub(crate) conclusion: String,
    pub(crate) url: String,
}

fn run_of_line(line: &str) -> Option<RunRow> {
    let mut field = line.split('\t');
    let (handle, name) = (field.next()?, field.next()?);
    Some(RunRow {
        id: handle.to_string(),
        name: as_written(name),
        status: field.next().unwrap_or_default().to_string(),
        conclusion: field.next().unwrap_or_default().to_string(),
        url: as_written(field.next().unwrap_or_default()),
    })
}

/// [`folded_runs`] over rows already read, however they were.
pub(crate) fn folded_rows(rows: impl IntoIterator<Item = RunRow>) -> CiRuns {
    let mut kept: Vec<((bool, u64), CiRun)> = Vec::new();
    for row in rows {
        if row.id.is_empty() {
            continue;
        }
        let rank = (row.conclusion != "skipped", row.id.parse().unwrap_or(0));
        let run = CiRun {
            name: FromOutside::verbatim(row.name),
            state: state_of(&row.status, &row.conclusion),
            handle: FromOutside::verbatim(row.id),
            log_url: (!row.url.is_empty()).then(|| FromOutside::verbatim(row.url)),
        };
        match kept.iter_mut().find(|(_, it)| it.name == run.name) {
            Some(held) if held.0 < rank => *held = (rank, run),
            Some(_) => {}
            None => kept.push((rank, run)),
        }
    }
    kept.into_iter().map(|(_, run)| run).collect()
}

/// This forge's words for how a job came out. **A conclusion with no name here
/// is a failure**, never a pass: see [`CiState`].
pub(crate) fn state_of(status: &str, conclusion: &str) -> CiState {
    match conclusion {
        "success" | "neutral" | "skipped" => CiState::Passed,
        "" if status != "completed" => CiState::Pending,
        _ => CiState::Failed,
    }
}

/// The end of one job's log, with the forge's per-line timestamps taken off so
/// a runner's own summary lines read as the runner printed them.
pub(crate) fn log(in_repo: &str, run: &CiRun) -> Option<FromOutside> {
    let id = run.handle.as_written();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let path = format!("repos/{{owner}}/{{repo}}/actions/jobs/{id}/logs");
    let mut child = crate::background::command(FORGE)
        .args(["api", &path])
        .current_dir(in_repo)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let kept = tail(child.stdout.take()?, LOG_TAIL);
    let done = child.wait().ok()?;
    done.success()
        .then(|| FromOutside::verbatim(without_timestamps(&String::from_utf8_lossy(&kept))))
}

/// The last `keep` bytes of a stream, holding no more than twice that at once.
pub(crate) fn tail(mut from: impl Read, keep: usize) -> Vec<u8> {
    let (mut held, mut chunk) = (Vec::new(), vec![0u8; 64 * 1024]);
    while let Ok(n) = from.read(&mut chunk) {
        if n == 0 {
            break;
        }
        held.extend_from_slice(&chunk[..n]);
        if held.len() > keep * 2 {
            held.drain(..held.len() - keep);
        }
    }
    let at = held.len().saturating_sub(keep);
    held.split_off(at)
}

/// `2026-10-06T10:00:00.1234567Z text` is `text`. A line that does not start
/// that way is left alone.
pub(crate) fn without_timestamps(log: &str) -> String {
    let mut out = String::with_capacity(log.len());
    for line in log.lines() {
        let line = line.trim_start_matches('\u{feff}');
        out.push_str(stamped(line).unwrap_or(line));
        out.push('\n');
    }
    out
}

fn stamped(line: &str) -> Option<&str> {
    let bytes = line.as_bytes();
    let shaped = bytes.len() > 21
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[10] == b'T';
    let end = line.find("Z ").filter(|at| *at <= 32)?;
    shaped.then(|| &line[end + 2..])
}

/// The pull request that put `commit` on the base: the forge's own mapping
/// where it names one whose merge commit this is, otherwise what a merge
/// commit's subject says.
pub(crate) fn merged_by(in_repo: &str, commit: &str) -> Option<MergedPull> {
    if !is_a_commit(commit) {
        return None;
    }
    let path = format!("repos/{{owner}}/{{repo}}/commits/{commit}/pulls");
    let jq = format!(
        ".[] | select(.merge_commit_sha == \"{commit}\") | \
         [(.number | tostring), (.html_url // \"\"), (.head.ref // \"\")] | @tsv"
    );
    if let Some(said) = asked(in_repo, &["api", &path, "--jq", &jq]) {
        if let Some(pull) = said.lines().find_map(pull_of_line) {
            return Some(pull);
        }
    }
    let path = format!("repos/{{owner}}/{{repo}}/commits/{commit}");
    let subject = asked(
        in_repo,
        &[
            "api",
            &path,
            "--jq",
            ".commit.message | split(\"\\n\") | .[0]",
        ],
    )?;
    named_in(subject.trim())
}

fn pull_of_line(line: &str) -> Option<MergedPull> {
    let mut field = line.split('\t');
    let number = field.next()?.parse().ok()?;
    let url = field.next().unwrap_or_default();
    let branch = field.next().unwrap_or_default();
    Some(MergedPull {
        number,
        url: (!url.is_empty()).then(|| FromOutside::verbatim(as_written(url))),
        branch: (!branch.is_empty()).then(|| FromOutside::verbatim(as_written(branch))),
    })
}

/// A merge commit's subject: `Merge pull request #12 from owner/branch`, or a
/// squash's `title (#12)`. Anything else names no pull request.
pub(crate) fn named_in(subject: &str) -> Option<MergedPull> {
    let (number, branch) = match subject.strip_prefix("Merge pull request #") {
        Some(rest) => {
            let (number, from) = rest.split_once(' ')?;
            let branch = from.strip_prefix("from ")?.split_once('/')?.1;
            (number, Some(branch))
        }
        None => {
            let inside = subject.strip_suffix(')')?.rsplit_once("(#")?.1;
            (inside, None)
        }
    };
    Some(MergedPull {
        number: number.parse().ok()?,
        url: None,
        branch: branch.map(FromOutside::verbatim),
    })
}

/// `gh`'s listing: each pull request's checks ride on it as `name US status US
/// conclusion`, joined by `RS`. A status context has no `name`, `status` or
/// `conclusion`, so its `context` and `state` stand in.
const OPEN_PULLS: &str = "\
    .[] | [(.number | tostring), (.title // \"\"), (.headRefName // \"\"), (.url // \"\"), \
    (.author.login // \"\"), \
    ([.statusCheckRollup[]? | [(.name // .context // \"\"), (.status // \"\"), \
    (.conclusion // .state // \"\")] | join(\"\\u001f\")] | join(\"\\u001e\")), \
    (.headRefOid // \"\"), (if .autoMergeRequest then \"1\" else \"0\" end), \
    (.createdAt // \"\"), (.updatedAt // \"\"), (if .isDraft then \"1\" else \"0\" end), \
    (.mergeable // \"\"), (.reviewDecision // \"\"), (.additions // \"\" | tostring), \
    (.deletions // \"\" | tostring)] | @tsv";

/// The open pull requests a first listing asks for, and the fewer it asks for when the forge
/// will not answer that many. Each carries its checks, so a repository with many checks a pull
/// request times the forge out at the first (a large work repository: 100 is a 504, 25 answers in 5s).
pub(crate) const LISTED: [&str; 2] = ["100", "25"];

/// Every open pull request, `None` where the forge would not answer. `gate` is the check whose
/// result is a pull request's `ci`, where it has one. **A listing the forge will not answer is
/// asked again for fewer**; a pull request someone holds that it left out is read by number.
pub(crate) fn open_pulls(in_repo: &str, gate: &str) -> Option<OpenPulls> {
    open_pulls_by(|args| asked(in_repo, args), gate)
}

fn open_pulls_by(ask: impl Fn(&[&str]) -> Option<String>, gate: &str) -> Option<OpenPulls> {
    listing(ask, gate, &[])
}

/// One author's open pull requests, read as [`open_pulls`] reads each: the person's own, which a
/// busy repository's newest can leave out. `None` where the forge would not answer, and for an
/// author `gh` would read as a flag.
pub(crate) fn open_pulls_of(in_repo: &str, gate: &str, author: &str) -> Option<OpenPulls> {
    authored_by(|args| asked(in_repo, args), gate, author)
}

fn authored_by(ask: impl Fn(&[&str]) -> Option<String>, gate: &str, author: &str) -> Option<OpenPulls> {
    if author.is_empty() || author.starts_with('-') {
        return None;
    }
    listing(ask, gate, &["--author", author])
}

/// `gh pr list` of the open pull requests `only` narrows it to, at each of [`LISTED`]'s sizes
/// until one answers.
fn listing(ask: impl Fn(&[&str]) -> Option<String>, gate: &str, only: &[&str]) -> Option<OpenPulls> {
    // **Every open one is listed without its review decision**, which times the forge out as
    // `crate::api_forge`'s list says; one author's carry it.
    let fields = match only.is_empty() {
        true => "number,title,headRefName,url,author,statusCheckRollup,headRefOid,autoMergeRequest,\
                 createdAt,updatedAt,isDraft,mergeable,additions,deletions",
        false => "number,title,headRefName,url,author,statusCheckRollup,headRefOid,autoMergeRequest,\
                  createdAt,updatedAt,isDraft,mergeable,reviewDecision,additions,deletions",
    };
    let said = LISTED.iter().find_map(|limit| {
        let mut args = vec!["pr", "list", "--state", "open"];
        args.extend_from_slice(only);
        args.extend([
            "--limit",
            limit,
            "--json",
            fields,
            "--jq",
            OPEN_PULLS,
        ]);
        ask(&args)
    })?;
    Some(said.lines().filter_map(|line| open_pull_of_line(line, gate)).collect())
}

/// One open pull request by its number, read as [`open_pulls`] reads each: for a pull request a
/// session or Job holds that the list's cap left out. `None` where the forge would not answer or
/// the pull request is not open.
pub(crate) fn open_pull(in_repo: &str, gate: &str, number: u64) -> Option<OpenPull> {
    let number = number.to_string();
    let jq = format!("select(.state == \"OPEN\") | [.] | {OPEN_PULLS}");
    let said = asked(
        in_repo,
        &[
            "pr",
            "view",
            &number,
            "--json",
            "state,number,title,headRefName,url,author,statusCheckRollup,headRefOid,\
             autoMergeRequest,createdAt,updatedAt,isDraft,mergeable,reviewDecision,additions,\
             deletions",
            "--jq",
            &jq,
        ],
    )?;
    said.lines().find_map(|line| open_pull_of_line(line, gate))
}

/// The login `gh` is signed in as: `gh api user`. `None` where it is not signed in, would not
/// answer, or printed nothing.
pub(crate) fn forge_login(in_repo: &str) -> Option<String> {
    let run = run_in(in_repo, FORGE, &["api", "user", "--jq", ".login"]).ok()?;
    if !run.status.success() {
        return None;
    }
    let login = String::from_utf8_lossy(&run.stdout).trim().to_string();
    (!login.is_empty()).then_some(login)
}

const MERGED_PULLS: &str = "\
    .[] | [(.number | tostring), (.title // \"\"), (.headRefName // \"\"), (.url // \"\"), \
    (.author.login // \"\"), (.mergedAt // \"\"), (.mergeCommit.oid // \"\")] | @tsv";

/// The newest `limit` pull requests merged into `base`, newest first. `None`
/// where the forge would not answer.
pub(crate) fn recently_merged(
    in_repo: &str,
    base: &str,
    limit: usize,
) -> Option<RecentlyMergedPulls> {
    if base.is_empty() || base.starts_with('-') {
        return None;
    }
    let limit = limit.to_string();
    let said = asked(
        in_repo,
        &[
            "pr",
            "list",
            "--state",
            "merged",
            "--base",
            base,
            "--limit",
            &limit,
            "--json",
            "number,title,headRefName,url,author,mergedAt,mergeCommit",
            "--jq",
            MERGED_PULLS,
        ],
    )?;
    Some(newest_first(said.lines().filter_map(merged_of_line).collect()))
}

/// Newest merge first, by the instant the forge gave.
pub(crate) fn newest_first(mut merged: Vec<RecentlyMerged>) -> Vec<RecentlyMerged> {
    merged.sort_by(|a, b| b.merged_at.as_written().cmp(a.merged_at.as_written()));
    merged
}

pub(crate) fn merged_of_line(line: &str) -> Option<RecentlyMerged> {
    let mut field = line.split('\t');
    let number = field.next()?.parse().ok()?;
    let title = field.next().unwrap_or_default();
    let branch = field.next().unwrap_or_default();
    let url = field.next().unwrap_or_default();
    let author = field.next().unwrap_or_default();
    let merged_at = field.next().unwrap_or_default();
    let commit = field.next().unwrap_or_default();
    (!merged_at.is_empty()).then(|| RecentlyMerged {
        number,
        title: FromOutside::verbatim(as_written(title)),
        branch: FromOutside::verbatim(as_written(branch)),
        url: FromOutside::verbatim(as_written(url)),
        author: (!author.is_empty()).then(|| FromOutside::verbatim(as_written(author))),
        merged_at: FromOutside::verbatim(as_written(merged_at)),
        commit: is_a_commit(commit).then(|| FromOutside::verbatim(commit)),
    })
}

pub(crate) fn open_pull_of_line(line: &str, gate: &str) -> Option<OpenPull> {
    let mut field = line.split('\t');
    let number = field.next()?.parse().ok()?;
    let title = field.next().unwrap_or_default();
    let branch = field.next().unwrap_or_default();
    let url = field.next().unwrap_or_default();
    let author = field.next().unwrap_or_default();
    let rollup = field.next().unwrap_or_default();
    let head = field.next().unwrap_or_default();
    let auto_merge = field.next() == Some("1");
    let facts = pull_facts_of(field);
    let checks: Vec<(String, CiState)> = rollup
        .split('\u{1e}')
        .filter(|one| !one.is_empty())
        .map(|one| {
            let mut part = one.split('\u{1f}');
            let name = part.next().unwrap_or_default();
            let status = part.next().unwrap_or_default().to_ascii_lowercase();
            let conclusion = part.next().unwrap_or_default().to_ascii_lowercase();
            (as_written(name), check_state_of(&status, &conclusion))
        })
        .collect();
    Some(open_pull_built(
        OpenRead {
            number,
            title: as_written(title),
            branch: as_written(branch),
            url: as_written(url),
            author: as_written(author),
            checks,
            head: head.to_string(),
            auto_merge,
            facts,
        },
        gate,
    ))
}

/// One open pull request as the forge told it, its words already as written.
pub(crate) struct OpenRead {
    pub(crate) number: u64,
    pub(crate) title: String,
    pub(crate) branch: String,
    pub(crate) url: String,
    pub(crate) author: String,
    /// Each check's name and how it came out.
    pub(crate) checks: Vec<(String, CiState)>,
    pub(crate) head: String,
    pub(crate) auto_merge: bool,
    pub(crate) facts: PullFacts,
}

/// [`OpenRead`], with the verdict the gate (or else every check) gives and the checks that failed.
pub(crate) fn open_pull_built(read: OpenRead, gate: &str) -> OpenPull {
    let OpenRead { number, title, branch, url, author, checks, head, auto_merge, facts } = read;
    let deciding: Vec<&(String, CiState)> = match checks.iter().any(|(name, _)| name == gate) {
        true => checks.iter().filter(|(name, _)| name == gate).collect(),
        false => checks.iter().collect(),
    };
    let ci = [CiState::Failed, CiState::Pending, CiState::Passed]
        .into_iter()
        .find(|state| deciding.iter().any(|(_, one)| one == state));
    OpenPull {
        number,
        title: FromOutside::verbatim(title),
        branch: FromOutside::verbatim(branch),
        url: FromOutside::verbatim(url),
        author: (!author.is_empty()).then(|| FromOutside::verbatim(author)),
        ci,
        head: is_a_commit(&head).then_some(head),
        auto_merge,
        facts,
        failing: checks
            .iter()
            .filter(|(_, state)| *state == CiState::Failed)
            .map(|(name, _)| FromOutside::verbatim(name.as_str()))
            .collect(),
    }
}

/// The listing's last seven fields, each absent where the line stops short or
/// the forge left it empty. **A word with no name here is `Unknown`**, never a
/// conflict or a refusal nobody found.
fn pull_facts_of<'a>(mut field: impl Iterator<Item = &'a str>) -> PullFacts {
    let named = |text: Option<&'a str>| {
        text.filter(|one| !one.is_empty())
            .map(|one| FromOutside::verbatim(as_written(one)))
    };
    let opened_at = named(field.next());
    let updated_at = named(field.next());
    let draft = field.next() == Some("1");
    let mergeable = field.next().filter(|one| !one.is_empty()).map(mergeable_word);
    let review = field.next().map(review_word);
    let count = |text: Option<&str>| text.and_then(|one| one.parse().ok());
    PullFacts {
        opened_at,
        updated_at,
        draft,
        mergeable,
        review,
        additions: count(field.next()),
        deletions: count(field.next()),
    }
}

/// This forge's word for whether a pull request merges cleanly.
pub(crate) fn mergeable_word(word: &str) -> PullMergeable {
    match word {
        "MERGEABLE" => PullMergeable::Clean,
        "CONFLICTING" => PullMergeable::Conflicting,
        _ => PullMergeable::Unknown,
    }
}

/// This forge's word for where review stands; none is the absence of a decision.
pub(crate) fn review_word(word: &str) -> PullReview {
    match word {
        "APPROVED" => PullReview::Approved,
        "CHANGES_REQUESTED" => PullReview::ChangesRequested,
        "REVIEW_REQUIRED" => PullReview::ReviewRequired,
        _ => PullReview::None,
    }
}

/// How one check on a pull request came out, in the words `gh` lists: a
/// check run's `status` and `conclusion`, or a status context's `state` alone.
/// **Only a check that ended with a word for failing here is a failure**: a
/// word with no name here is pending, so a word the forge adds never tells a
/// Job its pull request failed. Lowercase words.
pub(crate) fn check_state_of(status: &str, conclusion: &str) -> CiState {
    let ended = matches!(status, "completed" | "");
    match conclusion {
        "success" | "neutral" | "skipped" => CiState::Passed,
        "failure" | "error" | "cancelled" | "timed_out" | "action_required" | "startup_failure" if ended => {
            CiState::Failed
        }
        _ => CiState::Pending,
    }
}

pub(crate) fn is_a_commit(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.chars().all(|c| c.is_ascii_hexdigit())
}

pub(crate) fn asked(in_repo: &str, args: &[&str]) -> Option<String> {
    let run = read_in(in_repo, FORGE, args).ok()?;
    run.status
        .success()
        .then(|| String::from_utf8_lossy(&run.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_queue_branch_prefix_ends_its_number_so_one_pull_request_is_not_another() {
        let prefix = queue_branch_prefix("main", 26);
        assert!("gh-readonly-queue/main/pr-26-b04cc295a8".starts_with(&prefix));
        assert!(!"gh-readonly-queue/main/pr-2649-b04cc295a8".starts_with(&prefix));
    }

    /// A forge that times out listing 100 is asked for 25, and that answer is the listing.
    #[test]
    fn a_listing_the_forge_will_not_answer_is_asked_again_for_fewer() {
        let asked = std::cell::RefCell::new(Vec::new());
        let listed = open_pulls_by(
            |args| {
                let limit = args[args.iter().position(|it| *it == "--limit").unwrap() + 1];
                asked.borrow_mut().push(limit.to_string());
                (limit == "25").then(|| "12\tt\tb\tu\tnick\t".to_string())
            },
            "ci",
        )
        .unwrap();
        assert_eq!(*asked.borrow(), ["100", "25"]);
        assert_eq!(listed.iter().map(|pull| pull.number).collect::<Vec<_>>(), [12]);
        assert!(open_pulls_by(|_| None, "ci").is_none());
    }

    /// **The listing of every open one asks no review decision**, which a repository with hundreds
    /// open times the forge out on. One author's asks it, so the person's own still carry it.
    #[test]
    fn only_one_authors_listing_asks_the_review_decision() {
        let fields = |only: &[&str]| {
            let asked = std::cell::RefCell::new(String::new());
            listing(
                |args| {
                    *asked.borrow_mut() = args[args.iter().position(|it| *it == "--json").unwrap() + 1].to_string();
                    None
                },
                "ci",
                only,
            );
            asked.into_inner()
        };
        assert!(!fields(&[]).contains("reviewDecision"), "{}", fields(&[]));
        assert!(fields(&["--author", "octocat"]).contains("reviewDecision"));
    }

    /// The person's own listing is the open listing narrowed to their login, and asked again for
    /// fewer as it is. A login `gh` would read as a flag is not asked at all.
    #[test]
    fn one_authors_listing_is_the_open_listing_narrowed_to_their_login() {
        let asked = std::cell::RefCell::new(Vec::new());
        let listed = authored_by(
            |args| {
                asked.borrow_mut().push(args.iter().map(|it| it.to_string()).collect::<Vec<_>>());
                let limit = args[args.iter().position(|it| *it == "--limit").unwrap() + 1];
                (limit == "25").then(|| "12\tt\tb\tu\toctocat\t".to_string())
            },
            "ci",
            "octocat",
        )
        .unwrap();
        let asked = asked.into_inner();
        assert_eq!(asked.len(), 2, "100, then 25");
        assert_eq!(asked[0][..6], ["pr", "list", "--state", "open", "--author", "octocat"]);
        assert_eq!(listed.iter().map(|pull| pull.number).collect::<Vec<_>>(), [12]);
        let never = |_: &[&str]| -> Option<String> { panic!("a flag is not a login") };
        assert!(authored_by(never, "ci", "--web").is_none());
        assert!(authored_by(never, "ci", "").is_none());
    }

    #[test]
    fn auto_merge_is_the_last_field_and_absent_means_off() {
        assert!(
            open_pull_of_line("12\tt\tb\tu\tnick\t\t\t1", "ci")
                .unwrap()
                .auto_merge
        );
        assert!(
            !open_pull_of_line("12\tt\tb\tu\tnick\t\t\t0", "ci")
                .unwrap()
                .auto_merge
        );
        assert!(!open_pull_of_line("12\tt\tb\tu\tnick\t", "ci").unwrap().auto_merge);
    }

    #[test]
    fn runs_come_back_named_as_the_forge_names_them() {
        let lines = "11\tci\tcompleted\tfailure\thttps://forge.invalid/r/actions/runs/1/job/11\n\
                     12\tlint\tcompleted\tsuccess\t\n\
                     13\tdeploy\tin_progress\t\t\n";
        let runs = folded_runs(lines);
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[0].name.as_written(), "ci");
        assert_eq!(runs[0].state, CiState::Failed);
        assert_eq!(
            runs[0].log_url.as_ref().map(|url| url.as_written()),
            Some("https://forge.invalid/r/actions/runs/1/job/11")
        );
        assert_eq!(runs[1].state, CiState::Passed);
        assert!(runs[1].log_url.is_none());
        assert_eq!(runs[2].state, CiState::Pending);
    }

    #[test]
    fn a_job_run_by_the_queue_and_again_on_main_is_one_job_the_newest() {
        // The merge queue's run (ids 1x) and main's own push run (ids 2x) of one commit.
        let lines = "10\tapp_smoke_shard (4)\tcompleted\tfailure\t\n\
                     11\tdesktop_test\tcompleted\tfailure\t\n\
                     12\tacceptance\tcompleted\tfailure\t\n\
                     20\tapp_smoke_shard (4)\tcompleted\tsuccess\t\n\
                     21\tdesktop_test\tcompleted\tfailure\t\n\
                     22\tacceptance\tcompleted\tskipped\t\n";
        let runs = folded_runs(lines);
        let seen: Vec<(&str, CiState)> = runs
            .iter()
            .map(|run| (run.name.as_written(), run.state))
            .collect();
        assert_eq!(
            seen,
            [
                ("app_smoke_shard (4)", CiState::Passed),
                ("desktop_test", CiState::Failed),
                ("acceptance", CiState::Failed),
            ]
        );
        assert_eq!(runs[1].handle.as_written(), "21");
    }

    fn row(id: &str, conclusion: &str) -> RunRow {
        RunRow {
            id: id.to_string(),
            name: "release".to_string(),
            status: "completed".to_string(),
            conclusion: conclusion.to_string(),
            url: String::new(),
        }
    }

    #[test]
    fn a_job_cancelled_for_a_newer_one_waiting_reads_as_skipped_and_a_timeout_stays_failed() {
        let superseded = "Canceling since a higher priority waiting request for release exists";
        let dropped = superseded_as_skipped(row("145950005085", "cancelled"), |_| Some(superseded.to_string()));
        assert_eq!(folded_rows([dropped])[0].state, CiState::Passed, "a release that never ran is no red main");

        let timeout = "The job running on runner r has exceeded the maximum execution time of 180 minutes.";
        let timed_out = superseded_as_skipped(row("11", "cancelled"), |_| Some(timeout.to_string()));
        assert_eq!(folded_rows([timed_out])[0].state, CiState::Failed);

        let unread = superseded_as_skipped(row("12", "cancelled"), |_| None);
        assert_eq!(folded_rows([unread])[0].state, CiState::Failed, "annotations the forge would not give");

        let failed = superseded_as_skipped(row("13", "failure"), |_| panic!("only a cancelled job is asked"));
        assert_eq!(folded_rows([failed])[0].state, CiState::Failed);
    }

    #[test]
    fn a_dropped_job_never_replaces_one_that_ran() {
        let superseded = "Canceling since a higher priority waiting request for release exists";
        let ran = row("20", "failure");
        let dropped = superseded_as_skipped(row("21", "cancelled"), |_| Some(superseded.to_string()));
        assert_eq!(folded_rows([ran, dropped])[0].state, CiState::Failed);
    }

    #[test]
    fn a_conclusion_with_no_name_here_is_never_a_pass() {
        assert_eq!(state_of("completed", "something_new"), CiState::Failed);
        assert_eq!(state_of("completed", "cancelled"), CiState::Failed);
        assert_eq!(state_of("completed", ""), CiState::Failed);
        assert_eq!(state_of("queued", ""), CiState::Pending);
    }

    #[test]
    fn a_check_word_with_no_name_here_is_pending_and_never_failed() {
        assert_eq!(check_state_of("completed", "something_new"), CiState::Pending);
        assert_eq!(check_state_of("completed", "stale"), CiState::Pending);
        assert_eq!(check_state_of("completed", ""), CiState::Pending);
        assert_eq!(check_state_of("", "something_new"), CiState::Pending);
        assert_eq!(check_state_of("waiting", ""), CiState::Pending);
        assert_eq!(check_state_of("completed", "failure"), CiState::Failed);
        assert_eq!(check_state_of("completed", "timed_out"), CiState::Failed);
        assert_eq!(check_state_of("", "error"), CiState::Failed, "a status context's own word");
        assert_eq!(check_state_of("completed", "success"), CiState::Passed);
    }

    #[test]
    fn the_forges_timestamps_come_off_every_line_and_nothing_else_does() {
        let log = "2026-10-06T10:00:00.1234567Z        FAIL [   0.016s] (1/2) nt tests::a\n\
                   no stamp on this one\n";
        assert_eq!(
            without_timestamps(log),
            "       FAIL [   0.016s] (1/2) nt tests::a\nno stamp on this one\n"
        );
    }

    #[test]
    fn only_the_end_of_a_long_log_is_kept() {
        let long: Vec<u8> = (0..200_000u32).map(|n| (n % 251) as u8).collect();
        let kept = tail(&long[..], 1000);
        assert_eq!(kept.len(), 1000);
        assert_eq!(kept, long[long.len() - 1000..]);
        assert_eq!(tail(&b"short"[..], 1000), b"short");
    }

    #[test]
    fn a_merge_commits_subject_names_its_pull_request() {
        let merge = named_in("Merge pull request #1812 from Mele-Labs/armada/cache").unwrap();
        assert_eq!(merge.number, 1812);
        assert_eq!(merge.branch.unwrap().as_written(), "armada/cache");
        assert_eq!(named_in("Fix the thing (#77)").unwrap().number, 77);
        assert!(named_in("Fix the thing").is_none());
        assert!(named_in("Merge branch 'x' into main").is_none());
    }

    #[test]
    fn a_merged_pull_request_is_read_with_its_time_and_merge_commit() {
        let commit = "c".repeat(40);
        let line = format!("1839\tAdd it\tarmada/it\thttps://forge.invalid/pull/1839\tnick\t2026-10-06T21:00:00Z\t{commit}");
        let pull = merged_of_line(&line).unwrap();
        assert_eq!(pull.number, 1839);
        assert_eq!(pull.merged_at.as_written(), "2026-10-06T21:00:00Z");
        assert_eq!(pull.commit.unwrap().as_written(), commit);
        assert_eq!(pull.author.unwrap().as_written(), "nick");
        let bare = merged_of_line("7\tt\tb\tu\t\t2026-10-06T21:00:00Z\t").unwrap();
        assert!(bare.author.is_none() && bare.commit.is_none());
        assert!(merged_of_line("8\tt\tb\tu\t\t\t").is_none(), "not merged");
    }

    #[test]
    fn only_a_commit_shaped_word_is_ever_put_in_a_path() {
        assert!(is_a_commit(&"a".repeat(40)));
        assert!(!is_a_commit("main; rm -rf"));
        assert!(!is_a_commit(""));
    }

    #[test]
    fn a_pull_requests_head_is_kept_only_where_it_is_a_commit() {
        let sha = "b".repeat(40);
        let line = format!("12\tt\tb\tu\tnick\t\t{sha}");
        assert_eq!(open_pull_of_line(&line, "ci").unwrap().head, Some(sha));
        assert_eq!(
            open_pull_of_line("12\tt\tb\tu\tnick\t\tnot", "ci").unwrap().head,
            None
        );
        assert_eq!(open_pull_of_line("12\tt\tb\tu\tnick\t", "ci").unwrap().head, None);
    }

    #[test]
    fn a_pull_requests_ci_is_the_check_named_ci_where_there_is_one() {
        let line = "12\tAdd a cache\tarmada/cache\thttps://forge.invalid/pull/12\tnick\t\
                    ci\u{1f}COMPLETED\u{1f}SUCCESS\u{1e}desktop_test\u{1f}COMPLETED\u{1f}FAILURE";
        let pull = open_pull_of_line(line, "ci").unwrap();
        assert_eq!(pull.number, 12);
        assert_eq!(pull.title.as_written(), "Add a cache");
        assert_eq!(pull.branch.as_written(), "armada/cache");
        assert_eq!(pull.author.unwrap().as_written(), "nick");
        assert_eq!(pull.ci, Some(CiState::Passed));
        let failing: Vec<&str> = pull.failing.iter().map(|one| one.as_written()).collect();
        assert_eq!(failing, ["desktop_test"]);
    }

    #[test]
    fn a_repository_names_the_check_that_decides_and_ci_is_then_only_a_check() {
        let line = "12\tt\tb\tu\tnick\t\
                    ci\u{1f}COMPLETED\u{1f}FAILURE\u{1e}build\u{1f}COMPLETED\u{1f}SUCCESS";
        assert_eq!(open_pull_of_line(line, "ci").unwrap().ci, Some(CiState::Failed));
        assert_eq!(open_pull_of_line(line, "build").unwrap().ci, Some(CiState::Passed));
    }

    #[test]
    fn with_no_check_named_ci_every_check_decides() {
        let running =
            "13\tt\tb\tu\t\tlint\u{1f}COMPLETED\u{1f}SUCCESS\u{1e}build\u{1f}IN_PROGRESS\u{1f}";
        assert_eq!(
            open_pull_of_line(running, "ci").unwrap().ci,
            Some(CiState::Pending)
        );
        let failed = "14\tt\tb\tu\t\tlint\u{1f}COMPLETED\u{1f}SUCCESS\u{1e}build\u{1f}COMPLETED\u{1f}TIMED_OUT";
        assert_eq!(open_pull_of_line(failed, "ci").unwrap().ci, Some(CiState::Failed));
    }

    #[test]
    fn a_listing_names_when_it_opened_whether_it_merges_and_what_the_review_says() {
        let line = "12\tt\tb\tu\tnick\t\t\t0\t2026-10-13T09:10:00Z\t2026-10-13T11:40:00Z\t1\t\
                    CONFLICTING\tCHANGES_REQUESTED\t120\t4";
        let facts = open_pull_of_line(line, "ci").unwrap().facts;
        assert_eq!(facts.opened_at.unwrap().as_written(), "2026-10-13T09:10:00Z");
        assert_eq!(facts.updated_at.unwrap().as_written(), "2026-10-13T11:40:00Z");
        assert!(facts.draft);
        assert_eq!(facts.mergeable, Some(PullMergeable::Conflicting));
        assert_eq!(facts.review, Some(PullReview::ChangesRequested));
        assert_eq!((facts.additions, facts.deletions), (Some(120), Some(4)));
    }

    #[test]
    fn a_word_with_no_name_is_unknown_and_an_empty_decision_is_none_not_absent() {
        let clean = "12\tt\tb\tu\tn\t\t\t0\ta\tb\t0\tMERGEABLE\tAPPROVED\t0\t0";
        let facts = open_pull_of_line(clean, "ci").unwrap().facts;
        assert_eq!(facts.mergeable, Some(PullMergeable::Clean));
        assert_eq!(facts.review, Some(PullReview::Approved));
        assert!(!facts.draft);
        assert_eq!((facts.additions, facts.deletions), (Some(0), Some(0)));
        let odd = "12\tt\tb\tu\tn\t\t\t0\t\t\t0\tSOMETHING_NEW\t\t\t";
        let facts = open_pull_of_line(odd, "ci").unwrap().facts;
        assert_eq!(facts.mergeable, Some(PullMergeable::Unknown));
        assert_eq!(facts.review, Some(PullReview::None));
        assert!(facts.opened_at.is_none() && facts.additions.is_none());
        let short = open_pull_of_line("12\tt\tb\tu\tn\t\t\t0", "ci").unwrap().facts;
        assert_eq!(short, PullFacts::default());
    }

    #[test]
    fn a_pull_request_nothing_ran_on_has_no_ci_and_a_status_context_is_read_by_its_state() {
        let none = open_pull_of_line("15\tt\tb\tu\t\t", "ci").unwrap();
        assert_eq!(none.ci, None);
        assert!(none.author.is_none());
        let context = "16\tt\tb\tu\ta\tbuild\u{1f}\u{1f}PENDING\u{1e}ci\u{1f}\u{1f}FAILURE";
        let pull = open_pull_of_line(context, "ci").unwrap();
        assert_eq!(pull.ci, Some(CiState::Failed));
        assert_eq!(pull.failing.len(), 1);
    }
}
