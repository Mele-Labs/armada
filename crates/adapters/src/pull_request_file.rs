//! One file of a pull request whole, at its head or at the base its diff is against.
//!
//! Two reads: the pull request's two commits, then the file's raw bytes at one of them. The raw
//! media type returns the file as committed, so a picture is not wrapped in base64 and JSON by
//! the forge only to be unwrapped here.

use adapter_traits::{FileAt, FileSide};

use crate::delivery::run_in;

/// `None` is the forge's silence: no tool, nobody signed in, no such pull request, any failure
/// but the file's absence.
pub(crate) fn read(in_repo: &str, pull_request: &str, path: &str, side: FileSide) -> Option<FileAt> {
    // The number goes into the endpoint, so it is a number or nothing.
    if pull_request.is_empty() || !pull_request.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    // No such file can be committed under a name like these, and the forge would read them as
    // another endpoint.
    let Some(endpoint) = contents_endpoint(path) else { return Some(FileAt::NoSuchFile) };
    let pull = format!("repos/{{owner}}/{{repo}}/pulls/{pull_request}");
    let run = run_in(in_repo, "gh", &["api", &pull, "--jq", ".head.sha, .base.sha"]).ok()?;
    if !run.status.success() {
        return None;
    }
    let sha = commit_at(&String::from_utf8_lossy(&run.stdout), side)?;
    let endpoint = format!("{endpoint}?ref={sha}");
    let run = run_in(
        in_repo,
        "gh",
        &["api", "-H", "Accept: application/vnd.github.raw", &endpoint],
    )
    .ok()?;
    if run.status.success() {
        return Some(FileAt::Bytes(run.stdout));
    }
    absent(&String::from_utf8_lossy(&run.stderr)).then_some(FileAt::NoSuchFile)
}

/// The endpoint that reads `path`, each segment percent-encoded so a `?`, a `#` or a space in a
/// name stays in the path. `None` for a name no file has: empty, or with an empty, `.` or `..`
/// segment.
pub(crate) fn contents_endpoint(path: &str) -> Option<String> {
    let mut endpoint = String::from("repos/{owner}/{repo}/contents");
    for segment in path.split('/') {
        if matches!(segment, "" | "." | "..") {
            return None;
        }
        endpoint.push('/');
        for byte in segment.bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => endpoint.push(byte as char),
                other => endpoint.push_str(&format!("%{other:02X}")),
            }
        }
    }
    Some(endpoint)
}

/// The commit for `side` out of what jq printed: the head's sha on one line, the base's on the next.
pub(crate) fn commit_at(printed: &str, side: FileSide) -> Option<String> {
    let mut lines = printed.lines().map(str::trim);
    let (head, base) = (lines.next()?, lines.next()?);
    let sha = match side {
        FileSide::Head => head,
        FileSide::Base => base,
    };
    (!sha.is_empty() && sha.bytes().all(|byte| byte.is_ascii_hexdigit())).then(|| sha.to_string())
}

/// Whether the forge's stderr says the file is not at that commit.
pub(crate) fn absent(said: &str) -> bool {
    said.contains("HTTP 404")
}
