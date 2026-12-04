//! A tracker this build was never written for, taught by a mod's `tracker.toml`: how to list,
//! search and read over a command line, HTTP or an MCP server, and a `jq` filter from each answer to Armada's
//! issues. `docs/concepts/mods.md`, *Tracker mods*; `docs/concepts/tracker.md`, *Choosing a tracker*.
//!
//! [`file`] reads and checks the file without running anything, [`running`] runs what it names
//! within bounds, [`mcp`] calls a tool on a server, and [`mapping`] turns what `jq` printed into issues.

use std::sync::Arc;
use std::time::Duration;

use adapter_traits::{
    IssueWrite, NotTracked, OpenIssue, Outgoing, QueryGuide, ReadIssue, RequestSender, Secret, TokenNeeded, Tracker, TrackerWrites,
};

use crate::HttpRequests;

mod credential;
mod file;
mod mapping;
mod mcp;
mod metric;
mod running;
mod writes;

pub use credential::Credential;
pub use file::{problems, read, TrackerFile, MOST_BYTES};
pub use metric::{graph_recipe_problem, run_graph_recipe, run_metric};
use file::{Call, Transport};
use running::{failed_with, Escape, Fills};

/// How many open issues one listing keeps, newest edit first, as Jira's.
const LISTED: usize = 200;

/// How many issues one search keeps, as the trait says.
const SEARCHED: usize = 100;

/// The tracker mods on this machine, as a provider name this build has no tracker for is looked
/// up in. **Implemented where the mods are read**, so what counts as valid and tried is said once.
pub trait TaughtTrackers: Send + Sync {
    /// `None` where no mod is called `name`. The file where that mod is a tracker that is valid and
    /// passed a try of the file as it now stands; why it cannot be used where not.
    fn taught(&self, name: &str) -> Option<Result<TrackerFile, NotTaught>>;
}

/// Why a tracker mod cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotTaught {
    pub said: String,
    /// Where its last try failed only for a token this Mac's keychain lacks: what to make and where.
    pub needs_token: Option<TokenNeeded>,
}

impl NotTaught {
    pub fn said(said: impl Into<String>) -> NotTaught {
        NotTaught { said: said.into(), needs_token: None }
    }

    fn doing(self, doing: &'static str) -> NotTracked {
        match self.needs_token {
            Some(needed) => NotTracked::tokenless(doing, self.said, needed),
            None => NotTracked::of(doing, self.said),
        }
    }
}

/// A tracker read from its file.
pub struct TaughtTracker {
    file: TrackerFile,
    /// The longest an MCP exchange may take; [`running::WITHIN`] unless a test shortens it.
    within: Duration,
}

impl TaughtTracker {
    pub fn over(file: TrackerFile) -> TaughtTracker {
        TaughtTracker { file, within: running::WITHIN }
    }

    #[cfg(test)]
    pub(crate) fn within(mut self, within: Duration) -> TaughtTracker {
        self.within = within;
        self
    }

    /// The rows `call` answers with, filled from `fills`. **Every refusal is scrubbed of the
    /// credential**, which is read here, for this call, and dropped with it.
    fn rows(&self, call: &Call, asked: Fills<'_>, doing: &'static str) -> Result<Option<Vec<String>>, NotTracked> {
        let credential = self.credential(doing)?;
        let fills = Fills { query: asked.query, reference: asked.reference, credential: credential.as_ref(), ..Fills::default() };
        let Some(answer) = self.answer(&call.transport, &fills, doing)? else { return Ok(None) };
        let jq = ["jq".to_string(), "-r".to_string(), mapping::program(&call.map)];
        let mapped = running::run(&jq, Some(&answer)).map_err(|why| NotTracked::of(doing, fills.scrubbed(&why)))?;
        if !mapped.succeeded {
            return Err(NotTracked::of(doing, fills.scrubbed(&mapping::refusal_of(&mapped.stderr))));
        }
        let text = String::from_utf8_lossy(&mapped.stdout);
        Ok(Some(text.lines().filter(|line| !line.is_empty()).map(str::to_string).collect()))
    }

    /// What `transport` answers, filled from `fills`. `None` is a 404 for a call that names an
    /// issue. **Every refusal is scrubbed of the credential.**
    fn answer(&self, transport: &Transport, fills: &Fills<'_>, doing: &'static str) -> Result<Option<Vec<u8>>, NotTracked> {
        answer_of(transport, fills, doing, self.within)
    }

    /// The secret the credential command prints, or `None` where the file names none. **A token the keychain lacks is
    /// `needs_token`**, so Bridge offers to keep one rather than reading the sentence.
    fn credential(&self, doing: &'static str) -> Result<Option<Secret<String>>, NotTracked> {
        let Some(credential) = &self.file.credential else { return Ok(None) };
        match credential.read() {
            Ok(secret) => Ok(Some(secret)),
            Err(credential::Unread::Missing(said)) => {
                Err(NotTracked::tokenless(doing, format!("the credential was not read: {said}"), credential.needed()))
            }
            Err(credential::Unread::Failed(said)) => Err(NotTracked::of(doing, format!("the credential was not read: {said}"))),
        }
    }

    fn issues(&self, call: &Call, query: &str, doing: &'static str, most: usize) -> Result<Vec<OpenIssue>, NotTracked> {
        let fills = Fills { query: Some(query), ..Fills::default() };
        let rows = self.rows(call, fills, doing)?.unwrap_or_default();
        let mut issues: Vec<OpenIssue> = rows.iter().filter_map(|line| mapping::open_issue_of(line)).collect();
        // RFC 3339 in one zone sorts as text; a tracker that wrote no time keeps its own order.
        issues.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        issues.truncate(most);
        Ok(issues)
    }
}

/// What `transport` answers, filled from `fills`, an MCP exchange bounded by `within`. `None` is a 404 for a call that
/// names an issue. **Every refusal is scrubbed of the credential.** A tracker's call and a metric's are run by this alone.
fn answer_of(transport: &Transport, fills: &Fills<'_>, doing: &'static str, within: Duration) -> Result<Option<Vec<u8>>, NotTracked> {
    let answer = match transport {
        Transport::Cli { argv, env } => {
            let filled: Vec<String> = argv.iter().map(|one| fills.fill(one, Escape::Plain)).collect();
            let env: Vec<(String, String)> = env.iter().map(|(name, value)| (name.clone(), fills.fill(value, Escape::Plain))).collect();
            let ran = running::run_with_env(&filled, &env, None).map_err(|why| NotTracked::of(doing, fills.scrubbed(&why)))?;
            if !ran.succeeded {
                return Err(NotTracked::of(doing, fills.scrubbed(&failed_with(&ran))));
            }
            ran.stdout
        }
        Transport::Http { method, url, headers, body } => {
            let outgoing = Outgoing {
                method: method.clone(),
                url: fills.fill(url, Escape::Url),
                headers: headers.iter().map(|(name, value)| (name.clone(), fills.fill(value, Escape::Plain))).collect(),
                body: body.as_deref().map(|body| fills.fill(body, Escape::Json)),
            };
            let came = HttpRequests::within(running::WITHIN)
                .send(outgoing, running::MOST_OUTPUT)
                .map_err(|why| NotTracked::of(doing, fills.scrubbed(&why.said())))?;
            if came.status == 404 && fills.reference.is_some() {
                return Ok(None);
            }
            if came.status >= 400 {
                let said = String::from_utf8_lossy(&came.body);
                return Err(NotTracked::of(doing, fills.scrubbed(&format!("it answered {}: {said}", came.status))));
            }
            if came.truncated {
                return Err(NotTracked::of(doing, format!("the answer was larger than {} bytes", running::MOST_OUTPUT)));
            }
            came.body
        }
        Transport::Mcp { server, env, tool, arguments } => {
            let env: Vec<(String, String)> =
                env.iter().map(|(name, value)| (name.clone(), fills.fill(value, Escape::Plain))).collect();
            mcp::call(server, &env, tool, &fills.fill(arguments, Escape::Json), within)
                .map_err(|why| NotTracked::of(doing, fills.scrubbed(&why)))?
        }
    };
    Ok(Some(answer))
}

impl Tracker for TaughtTracker {
    fn open_issues(&self, _in_repo: &str) -> Result<Vec<OpenIssue>, NotTracked> {
        let doing = "listing the open issues";
        let (call, query) = match &self.file.list {
            Some(list) => (list, ""),
            None => (&self.file.search, self.file.guide.open.as_str()),
        };
        let mut issues = self.issues(call, query, doing, usize::MAX)?;
        issues.retain(|one| !one.closed);
        issues.truncate(LISTED);
        Ok(issues)
    }

    fn read_issue(&self, _in_repo: &str, reference: &str) -> Result<Option<ReadIssue>, NotTracked> {
        let reference = reference.trim();
        if reference.is_empty() {
            return Ok(None);
        }
        let fills = Fills { reference: Some(reference), ..Fills::default() };
        let rows = self.rows(&self.file.read, fills, "reading the issue")?;
        Ok(rows.and_then(|rows| rows.first().and_then(|line| mapping::read_issue_of(line))))
    }

    fn search_issues(&self, _in_repo: &str, query: &str) -> Result<Vec<OpenIssue>, NotTracked> {
        self.issues(&self.file.search, query, "searching the issues", SEARCHED)
    }

    fn issues_linked_in(&self, _in_repo: &str, text: &str) -> Vec<String> {
        let Some(regex) = self.file.reference.as_deref().and_then(|pattern| regex::Regex::new(pattern).ok()) else {
            return Vec::new();
        };
        let mut linked: Vec<String> = Vec::new();
        for found in regex.captures_iter(text) {
            // What the first group holds where the pattern has one, so a link can be matched whole
            // and name only its reference; the whole match where not.
            let reference = found.get(1).or_else(|| found.get(0)).map_or("", |one| one.as_str());
            if !reference.is_empty() && !linked.iter().any(|had| had == reference) {
                linked.push(reference.to_string());
            }
        }
        linked
    }

    fn query_guide(&self) -> QueryGuide {
        self.file.guide.clone()
    }
}

/// The writes the mod teaches. **Each is one call that answers nothing read**: it succeeds as a
/// program exits 0, an HTTP request is answered below 400, and an MCP tool does not say `isError`.
impl TrackerWrites for TaughtTracker {
    fn can(&self, write: &IssueWrite<'_>) -> Result<(), String> {
        self.file.writes.call_for(write).map(drop)
    }

    fn write(&self, _in_repo: &str, reference: &str, write: &IssueWrite<'_>) -> Result<(), NotTracked> {
        let doing = write.doing();
        let transport = self.file.writes.call_for(write).map_err(|why| NotTracked::of(doing, why))?;
        let reference = reference.trim();
        if reference.is_empty() {
            return Err(NotTracked::of(doing, "no issue was named"));
        }
        let (status, assignee) = match write {
            IssueWrite::Move { status } => (Some(*status), None),
            IssueWrite::Close { status } => (*status, None),
            IssueWrite::Assign { to } => (None, Some(*to)),
        };
        let credential = self.credential(doing)?;
        let fills = Fills { reference: Some(reference), status, assignee, credential: credential.as_ref(), ..Fills::default() };
        match self.answer(transport, &fills, doing)? {
            Some(_) => Ok(()),
            None => Err(NotTracked::of(doing, "the tracker has no such issue")),
        }
    }
}

/// A Manifest's provider that names a tracker mod, looked up at each call: **on the blocking
/// thread the call runs on**, and as the mod stands then, so a try that passes after Fleet
/// started is honoured without a restart.
pub(crate) struct Taught {
    pub(crate) name: String,
    pub(crate) mods: Arc<dyn TaughtTrackers>,
    /// What to say where no mod has the name either.
    pub(crate) unknown: String,
}

impl Taught {
    fn tracker(&self, doing: &'static str) -> Result<TaughtTracker, NotTracked> {
        match self.mods.taught(&self.name) {
            Some(Ok(file)) => Ok(TaughtTracker::over(file)),
            Some(Err(not)) => Err(not.doing(doing)),
            None => Err(NotTracked::of(doing, self.unknown.clone())),
        }
    }
}

impl Tracker for Taught {
    fn open_issues(&self, in_repo: &str) -> Result<Vec<OpenIssue>, NotTracked> {
        self.tracker("listing the open issues")?.open_issues(in_repo)
    }

    fn read_issue(&self, in_repo: &str, reference: &str) -> Result<Option<ReadIssue>, NotTracked> {
        self.tracker("reading the issue")?.read_issue(in_repo, reference)
    }

    fn search_issues(&self, in_repo: &str, query: &str) -> Result<Vec<OpenIssue>, NotTracked> {
        self.tracker("searching the issues")?.search_issues(in_repo, query)
    }

    fn issues_linked_in(&self, in_repo: &str, text: &str) -> Vec<String> {
        match self.tracker("linking the issues") {
            Ok(tracker) => tracker.issues_linked_in(in_repo, text),
            Err(_) => Vec::new(),
        }
    }

    fn query_guide(&self) -> QueryGuide {
        match self.tracker("teaching the query language") {
            Ok(tracker) => tracker.query_guide(),
            Err(not) => QueryGuide { guide: not.said, ..QueryGuide::default() },
        }
    }
}

impl TrackerWrites for Taught {
    fn can(&self, write: &IssueWrite<'_>) -> Result<(), String> {
        match self.mods.taught(&self.name) {
            Some(Ok(file)) => TaughtTracker::over(file).can(write),
            Some(Err(not)) => Err(not.said),
            None => Err(self.unknown.clone()),
        }
    }

    fn write(&self, in_repo: &str, reference: &str, write: &IssueWrite<'_>) -> Result<(), NotTracked> {
        self.tracker(write.doing())?.write(in_repo, reference, write)
    }
}
