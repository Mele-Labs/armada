//! How a round's test account stands for signing in, as Set up asks it: armada-90r5.4's `account_signed_in` signs it
//! in, or leaves it for the agent to finish, or raises its own Needs you item where he signs it in himself.

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use ipc::{AccountSignInStanding, RequestEnvironment, SignInStanding, TestAccount};

use crate::daemon::Fleet;

/// What an account answers where no session is live: every sign-in runs in a session Job's browser.
pub(crate) const NO_SESSION: &str = "No session of this round is live, so the account is signed in when one runs Set up";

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
    /// with no session live. A refusal is his to sign the account in, with its reason.
    pub(crate) async fn account_sign_in(&self, session: Option<&str>, environment: &RequestEnvironment, account: &TestAccount) -> SignInStanding {
        let Some(session) = session else {
            return SignInStanding::Yours { why: NO_SESSION.to_string() };
        };
        match self.account_signed_in(session, &environment.name, &account.name, false).await {
            Ok(answer) => match answer.standing {
                AccountSignInStanding::SignedIn => SignInStanding::SignedIn { profile: answer.profile },
                AccountSignInStanding::ByHand => SignInStanding::ByHand,
                AccountSignInStanding::Yours => SignInStanding::Yours { why: answer.said },
            },
            Err(refused) => SignInStanding::Yours { why: refused.error().message.clone() },
        }
    }
}
