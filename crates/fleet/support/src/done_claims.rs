//! A Job's done claim as its card reads it, for the tests of what a claim keeps and what his answer does.

use fleet::Fleet;
use ipc::{DoneClaim, OpenFactKind, SessionId};

/// The claim of a Job whose done stands, read as its row reads it, whether or not a turn hides the item.
pub async fn claim(fleet: &Fleet, id: &SessionId) -> Option<DoneClaim> {
    let store = fleet.store().lock().await;
    let session = store.session(id.as_str()).expect("the job reads")?;
    let flying = fleet.lifecycles_flying(&store, id.as_str());
    fleet.done_claim_of(&store, &session, &flying).expect("the claim reads")
}

/// The rows of `kind`, each as `text`, or `text: state` where it has a state.
pub fn rows(claim: &DoneClaim, kind: OpenFactKind) -> Vec<String> {
    claim
        .open
        .iter()
        .filter(|one| one.kind == kind)
        .map(|one| match &one.state {
            Some(state) => format!("{}: {state}", one.text),
            None => one.text.clone(),
        })
        .collect()
}
