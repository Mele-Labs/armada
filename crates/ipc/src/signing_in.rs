//! Signing a test account in: Fleet types its secrets, so the agent never reads one.
//! `docs/concepts/requests.md`, *Signing in*, and `docs/practices/protocol/the-job-browser.md`.

use serde::{Deserialize, Serialize};

use crate::job_browser::BrowserAnswer;
use crate::sessions::SessionId;

/// Which of the signed-in account's secrets `browser_type` has Fleet type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountSecret {
    Password,
    /// The authenticator code Fleet makes from the account's seed at the moment it types it.
    Code,
}

/// `sign_in`: sign an environment's test account in, in its own browser profile, which the Job's
/// browser acts then run in. `POST /sessions/browser/sign_in`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountSignIn {
    pub environment: String,
    pub account: String,
    /// Open the sign-in page in the profile and leave the rest to the agent, which types the
    /// account's secrets with `browser_type`'s `secret`. Absent is `false`: Fleet signs in itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_hand: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// Where a sign-in stands once `sign_in` answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountSignInStanding {
    /// Fleet signed it in.
    SignedIn,
    /// The profile is open at the sign-in page for the agent to finish, asked or after Fleet failed.
    ByHand,
    /// The account names no way for Fleet to sign in: the person signs it in once, and a Needs you
    /// item asks them. Only this account's cases wait.
    Yours,
}

/// What `sign_in` answers. **Holds no secret**: `said` and `page` are put through the account's
/// secrets' masking before they leave Fleet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSignInAnswer {
    pub environment: String,
    pub account: String,
    /// The browser profile the Job's acts now run in.
    pub profile: String,
    pub standing: AccountSignInStanding,
    /// What happened, in a sentence: where Fleet stopped and why, when it did.
    pub said: String,
    /// The page as it stands after, where the browser was reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<BrowserAnswer>,
}

/// `take_browser_secret`: Bridge takes the value a `type_secret` or `set_cookie` act's ticket
/// holds, once. `POST /sessions/browser/secret`. Bridge only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakeBrowserSecret {
    pub ticket: String,
}

/// What `take_browser_secret` answers: the value, which no other call carries.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserSecret {
    pub value: String,
}

impl std::fmt::Debug for BrowserSecret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("BrowserSecret { .. }")
    }
}

/// Who signed an account in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountSignInBy {
    Fleet,
    /// The agent typed the password itself, through `browser_type`'s `secret`.
    Agent,
    /// The person, asked through Needs you.
    Person,
}

/// How one sign-in ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountSignInOutcome {
    SignedIn,
    /// Fleet stopped partway, and the agent was handed the page.
    Failed,
    /// The agent typed the password; whether the site took it, the next page says.
    Typed,
    /// The person was asked to sign in.
    Asked,
}

/// One sign-in, as Review lists it. `again` marks one made because a session ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSignInLogged {
    pub at: String,
    pub session_id: SessionId,
    pub environment: String,
    pub account: String,
    pub by: AccountSignInBy,
    pub outcome: AccountSignInOutcome,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// Where it stopped and why, where it did not sign in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// `get_sign_ins`: every sign-in of a Job, oldest first. `GET /sessions/browser/sign_ins?session_id=`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GetAccountSignIns {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSignIns {
    pub sign_ins: Vec<AccountSignInLogged>,
}
