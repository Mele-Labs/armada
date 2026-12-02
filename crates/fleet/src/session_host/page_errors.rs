//! `report_page_error`: a script a Job's page wrote threw, uncaught, as Bridge read the page, and the Job is told in the
//! `document_sketch` notice, as it is told of a sketch that will not draw. Once an error, at most three a revision.
//! `crates/ipc/operations/report_page_error.toml` is the contract.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use api::Refusal;
use ipc::{ArtifactForm, PageErrorTold, ReportPageError};

use super::archiving::ARTIFACT_NOT_HELD;
use super::documents::shown_page;
use super::page_sealed::ARTIFACT_REVISION_UNKNOWN;
use crate::daemon::Fleet;

/// The most different errors a Job is told of one revision of one page.
pub const MOST_A_REVISION: usize = 3;
/// What an error's message is cut to.
pub const MOST_CHARS: usize = 300;

/// The errors each Job was told of, a set of messages to each (Job, page, revision). In memory only, so a Fleet
/// started again may tell one more time.
#[derive(Default)]
pub struct ToldErrors(std::sync::Mutex<HashMap<(String, String, u32), BTreeSet<String>>>);

impl ToldErrors {
    /// Whether `message` is one to tell, kept as told where it is: not told already, and under the cap.
    pub fn first_telling(&self, key: (String, String, u32), message: &str) -> bool {
        let mut told = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let messages = told.entry(key).or_default();
        if messages.contains(message) || messages.len() >= MOST_A_REVISION {
            return false;
        }
        messages.insert(message.to_string())
    }
}

/// `message` cut to [`MOST_CHARS`] characters.
pub fn cut(message: &str) -> String {
    message.trim().chars().take(MOST_CHARS).collect()
}

/// The line the Job is told, `path` the page as it writes it.
pub fn script_error_told(path: &str, revision: u32, message: &str, line: Option<u32>, column: Option<u32>) -> String {
    let at = match (line, column) {
        (Some(line), Some(column)) => format!(" (line {line}, column {column})"),
        (Some(line), None) => format!(" (line {line})"),
        (None, _) => String::new(),
    };
    format!("In the page {path}, revision {revision}, a script of the page threw as it was read: {message}{at}. Fix the script and write the page again.")
}

impl Fleet {
    /// `report_page_error`: the page and revision checked, and the Job told off the request's path where it is one to tell.
    pub async fn page_error_reported(self: Arc<Self>, report: ReportPageError) -> Result<PageErrorTold, Refusal> {
        let id = report.session_id.as_str().trim().to_string();
        let artifact = self.artifact_held(&id, &report.artifact).await?;
        if artifact.form != ArtifactForm::Page {
            return Err(self.hosted_refusal(ARTIFACT_NOT_HELD, &format!("`{}` is not a page, and only a page runs scripts", artifact.title)));
        }
        if !artifact.revisions.iter().any(|one| one.number == report.revision) {
            let newest = artifact.revisions.last().map_or(0, |one| one.number);
            return Err(self.hosted_refusal(
                ARTIFACT_REVISION_UNKNOWN,
                &format!("revision {} of `{}` is not kept. Kept: 1 to {newest}", report.revision, artifact.title),
            ));
        }
        let message = cut(&report.message);
        if !self.page_errors_told().first_telling((id.clone(), artifact.id.clone(), report.revision), &message) {
            return Ok(PageErrorTold { told: false });
        }
        let line = script_error_told(&shown_page(&artifact.id), report.revision, &message, report.line, report.column);
        let fleet = Arc::clone(&self);
        // Off the request's path, as a page's kept notice is: a word to the Job is a send.
        tokio::spawn(async move {
            let _ = fleet.told_by_fleet(&id, &line, ipc::Notice::DocumentSketch).await;
        });
        Ok(PageErrorTold { told: true })
    }
}

