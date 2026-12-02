//! The claim, written before the code: **a script a Job's page wrote that throws as Bridge reads the page is told to
//! the Job in the `document_sketch` notice, naming the page as the Job writes it, the revision, the message cut to 300
//! characters, and its line and column where Bridge read them. Each error is told once, and at most three a revision.
//! A page the Job does not hold, or a revision never kept, is refused.**
//! `crates/ipc/operations/report_page_error.toml`.

use std::sync::Arc;

use api::HostedSessions;
use ipc::{ReportPageError, SessionId, SessionRow};

use fleet::session_host::page_errors::{cut, script_error_told, ToldErrors, MOST_CHARS};
use fleet_support::page_actions::{a_job, page_holding, review};
use fleet_support::session_host::{eventually, rig_placing, Rig};

fn reporting(id: &SessionId, artifact: &str, revision: u32, message: &str) -> ReportPageError {
    ReportPageError { session_id: id.clone(), artifact: artifact.into(), revision, message: message.into(), line: Some(3), column: None }
}

async fn script_notices(rig: &Rig, id: &SessionId) -> Vec<String> {
    rig.rows(id)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { notice: Some(word), text, .. } if word == "document_sketch" && text.contains("a script of the page threw") => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn a_script_error_is_told_with_its_line_and_column_where_it_has_them() {
    let path = ".armada/documents/flaky.html";
    assert_eq!(
        script_error_told(path, 2, "x is not defined", Some(14), Some(9)),
        "In the page .armada/documents/flaky.html, revision 2, a script of the page threw as it was read: x is not defined (line 14, column 9). Fix the script and write the page again."
    );
    assert_eq!(
        script_error_told(path, 2, "x is not defined", Some(14), None),
        "In the page .armada/documents/flaky.html, revision 2, a script of the page threw as it was read: x is not defined (line 14). Fix the script and write the page again."
    );
    assert_eq!(
        script_error_told(path, 1, "x is not defined", None, Some(9)),
        "In the page .armada/documents/flaky.html, revision 1, a script of the page threw as it was read: x is not defined. Fix the script and write the page again."
    );
}

#[test]
fn a_script_error_message_is_cut_on_a_char_boundary() {
    let long = "é".repeat(MOST_CHARS + 5);
    let cut = cut(&long);
    assert_eq!(cut.chars().count(), MOST_CHARS);
    assert!(long.starts_with(&cut));
}

#[test]
fn a_revision_is_told_each_script_error_once_and_three_at_most() {
    let told = ToldErrors::default();
    let key = || ("job".to_string(), "page".to_string(), 1);
    assert!(told.first_telling(key(), "a"));
    assert!(!told.first_telling(key(), "a"));
    assert!(told.first_telling(key(), "b"));
    assert!(told.first_telling(key(), "c"));
    assert!(!told.first_telling(key(), "d"));
    assert!(told.first_telling(("job".to_string(), "page".to_string(), 2), "d"));
}

#[tokio::test]
async fn a_script_error_on_a_page_the_job_does_not_hold_or_a_revision_never_kept_is_refused() {
    let rig = rig_placing(None);
    let (id, at) = a_job(&rig).await;
    let path = page_holding(&rig, &id, at, &review("")).await;

    let other = std::path::Path::new(&rig.root).join(".armada/documents/other.html").to_string_lossy().into_owned();
    let refused = Arc::clone(&rig.fleet).report_page_error(reporting(&id, &other, 1, "boom")).await.expect_err("refused");
    assert_eq!(refused.error().code, "fleet.artifact_not_held");

    let refused = Arc::clone(&rig.fleet).report_page_error(reporting(&id, &path, 2, "boom")).await.expect_err("refused");
    assert_eq!(refused.error().code, "fleet.artifact_revision_unknown");
    assert!(script_notices(&rig, &id).await.is_empty());
}

#[tokio::test]
async fn a_script_error_is_told_once_and_a_fourth_on_a_revision_is_not() {
    let rig = rig_placing(None);
    let (id, at) = a_job(&rig).await;
    let path = page_holding(&rig, &id, at, &review("")).await;
    let report = |message: &str| Arc::clone(&rig.fleet).report_page_error(reporting(&id, &path, 1, message));

    assert!(report("x is not defined").await.expect("reported").told);
    assert!(!report("x is not defined").await.expect("reported").told, "the same error is told once");
    assert!(report("y is not defined").await.expect("reported").told);
    assert!(report("z is not defined").await.expect("reported").told);
    assert!(!report("w is not defined").await.expect("reported").told, "a fourth on the revision is not told");

    eventually(|| async { script_notices(&rig, &id).await.len() == 3 }).await;
    assert_eq!(
        script_notices(&rig, &id).await.first().map(String::as_str),
        Some("In the page .armada/documents/flaky.html, revision 1, a script of the page threw as it was read: x is not defined (line 3). Fix the script and write the page again.")
    );
}
