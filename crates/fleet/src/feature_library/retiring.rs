//! The owner's answer to a proposal to retire a feature: Fleet's half. `fleet_feature_library::retiring` has the answer; what stays here is
//! who may give it.

use api::Refusal;
use ipc::{AnswerRetire, RetireAnswered};

use crate::daemon::Fleet;

impl Fleet {
    /// `answer_retire`. **Nothing is kept on a refusal.**
    pub(super) async fn retire_answered(&self, caller: Option<api::Caller>, answer: AnswerRetire) -> Result<RetireAnswered, Refusal> {
        self.owner_or_operator_called(caller)?;
        self.feature_library().retire_answered(answer).await
    }
}
