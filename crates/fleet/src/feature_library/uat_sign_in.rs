//! How a round's test account stands for signing in, as Set up asks it. **A seam armada-90r5.4 fills**: its
//! `account_signed_in` signs the account in, or raises its own Needs you item where he signs it in himself, and this
//! body becomes a call to it.

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use ipc::{RequestEnvironment, SignInStanding, TestAccount};

use crate::daemon::Fleet;

/// What every account answers until armada-90r5.4 lands.
pub(crate) const NOT_YET: &str = "Fleet signs test accounts in from armada-90r5.4; sign this one in yourself once";

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// How `account` of `environment` stands for the session Job `session`, absent where he ran Set up from Bridge
    /// with no session live. armada-90r5.4 replaces this body with `account_signed_in`.
    pub(crate) async fn account_sign_in(&self, session: Option<&str>, environment: &RequestEnvironment, account: &TestAccount) -> SignInStanding {
        let _ = (session, environment, account);
        SignInStanding::Yours { why: NOT_YET.to_string() }
    }
}
