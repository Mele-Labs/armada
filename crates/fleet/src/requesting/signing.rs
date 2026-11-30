//! Fleet's side of a test account's sign-in: the account a Job signed in, its secrets read at the
//! moment of use, the acts run in its profile, and the sign-ins kept for Review. The engine is
//! `crate::account_signing`; `docs/concepts/requests.md`, *Signing in*.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use adapter_traits::{AgentHarness, Delivery, Incoming, Outgoing, RequestFailure, RequestSender, Vcs, WorkProduct};
use api::Refusal;
use ipc::{
    AccountSecret, AccountSignIn, AccountSignInAnswer, AccountSignInBy, AccountSignInLogged, AccountSignInOutcome,
    AccountSignInStanding, AccountSignIns, BrowserAct, BrowserAnswer, BrowserError, BrowserSecret, GetAccountSignIns,
    RequestEnvironment, SessionId, TakeBrowserSecret, TestAccount, WireError,
};
use store::KeptSignIn;

use crate::account_signing::{self, after_agent_page, AccountSecrets, AfterPage, SignInPorts, SignedIn};
use crate::daemon::Fleet;
use crate::job_browser::{AGENT_BOTH, AGENT_CODE, AGENT_PASSWORD};

const SIGN_IN_UNKNOWN: &str = "fleet.sign_in_unknown";
const SIGN_IN_REFUSED: &str = "fleet.sign_in_refused";
const SIGNED_IN_AGAIN: &str = "fleet.browser_signed_in_again";
const SECRET_GONE: &str = "fleet.browser_secret_gone";
/// An API sign-in's answer read: a session cookie rides in a header, never far into a body.
const MOST_ANSWER: usize = 64 * 1024;

/// The test account a Job signed in last, whose profile its browser acts run in.
#[derive(Clone)]
pub(crate) struct SignedAccount {
    root: Option<String>,
    environment: RequestEnvironment,
    account: TestAccount,
    pub(crate) profile: String,
    /// The agent is signing in itself: a page at the sign-in address is its own doing, not an end.
    pub(crate) by_hand: bool,
}

/// Seconds since the epoch: when a code is made.
pub(crate) fn epoch_seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// The Job browser in one profile, and the shipped sender.
struct Ports<'a, H, V, W> {
    fleet: &'a Fleet<H, V, W>,
    session: &'a str,
    profile: &'a str,
    sender: Arc<dyn RequestSender + Send + Sync>,
}

impl<H, V, W> SignInPorts for Ports<'_, H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    async fn act(&self, act: BrowserAct) -> Result<BrowserAnswer, BrowserError> {
        // The agent's acts wait only while a secret is typed, so its `evaluate` never reads a field half filled.
        let typing = self.fleet.job_browser().typing_of(self.session);
        let _typing = match act {
            BrowserAct::TypeSecret { .. } => Some(typing.lock().await),
            _ => None,
        };
        match self.fleet.browser_act(self.session, Some(self.profile.to_string()), act).await {
            Ok(done) => done,
            Err(refusal) => Err(BrowserError::Failed { why: refusal.error().message.clone() }),
        }
    }

    async fn send(&self, request: Outgoing) -> Result<Incoming, RequestFailure> {
        let sender = self.sender.clone();
        tokio::task::spawn_blocking(move || sender.send(request, MOST_ANSWER))
            .await
            .unwrap_or_else(|why| Err(RequestFailure::Unreachable(why.to_string())))
    }

    fn now(&self) -> u64 {
        epoch_seconds()
    }
}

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
    /// `sign_in` through the door.
    pub(crate) async fn sign_in_asked(&self, caller: Option<api::Caller>, asked: AccountSignIn) -> Result<AccountSignInAnswer, Refusal> {
        let session = self
            .requesting_job(caller, asked.session_id.as_ref())
            .ok_or_else(|| self.unplaced("Name a Job: a test account is signed in for a Job, and this call gave no Job id."))?;
        self.account_signed_in(&session, asked.environment.trim(), asked.account.trim(), asked.by_hand).await
    }

    /// **Sign `account` of `environment` in for `session`**, in its own browser profile, which the
    /// Job's browser acts run in from now on. A round's Set up calls this for each account it needs:
    /// `standing` is `signed_in`, `by_hand` (the agent finishes) or `yours` (the person signs it in
    /// once, asked through Needs you, and only this account's cases wait). Kept for Review.
    pub(crate) async fn account_signed_in(
        &self,
        session: &str,
        environment: &str,
        account: &str,
        by_hand: bool,
    ) -> Result<AccountSignInAnswer, Refusal> {
        let root = self.requests_root(None, Some(session)).await?;
        let filling = self.filling_for(root.as_deref(), Some(session)).await?;
        let repository = filling.repository.clone().unwrap_or_else(|| String::from("unplaced"));
        let unknown = |why: String| Refusal::NotFound(WireError::raised(SIGN_IN_UNKNOWN, why, self.run_id()));
        let found = filling
            .environments
            .iter()
            .find(|one| one.name == environment)
            .cloned()
            .ok_or_else(|| unknown(format!("the project's Requests file holds no environment {environment:?}")))?;
        if found.production {
            let why = format!("{environment} is marked production, and no test account signs in there");
            return Err(Refusal::Unacceptable(WireError::raised(SIGN_IN_REFUSED, why, self.run_id())));
        }
        let (test_account, _) = account_signing::account_in(&found, account).map_err(unknown)?;
        let test_account = test_account.clone();
        let profile = account_signing::profile_of(&repository, environment, account);
        let secrets = match (&test_account.sign_in, by_hand) {
            (Some(_), false) => Some(self.secrets_of(session, &filling, &found, &test_account).await?),
            _ => None,
        };
        let signed = SignedAccount { root, environment: found, account: test_account, profile, by_hand: false };
        self.signed_in_as(session, signed, secrets.as_ref(), by_hand, false).await
    }

    /// Run one sign-in, keep it for Review, and hold the account as the Job's.
    async fn signed_in_as(
        &self,
        session: &str,
        mut signed: SignedAccount,
        secrets: Option<&AccountSecrets>,
        by_hand: bool,
        again: bool,
    ) -> Result<AccountSignInAnswer, Refusal> {
        let ports = Ports { fleet: self, session, profile: &signed.profile, sender: self.requests().sender.clone() };
        let tickets = &self.job_browser().tickets;
        let ended = account_signing::sign_in(&ports, tickets, &signed.environment, &signed.account, &signed.profile, secrets, by_hand).await;
        signed.by_hand = ended.answer.standing != AccountSignInStanding::SignedIn;
        self.job_browser().sign(session, signed);
        self.sign_in_kept(session, &ended, again).await;
        Ok(ended.answer)
    }

    /// Keep `ended` for Review. An ask of the person raises its Needs you item.
    async fn sign_in_kept(&self, session: &str, ended: &SignedIn, again: bool) {
        let logged = account_signing::logged(ended, session, self.now().as_str(), again);
        self.logged_kept(&logged).await;
        if ended.outcome == AccountSignInOutcome::Asked {
            self.published_hosted(session).await.ok();
        }
    }

    async fn logged_kept(&self, logged: &AccountSignInLogged) {
        let kept = KeptSignIn {
            id: 0,
            session_id: logged.session_id.as_str().to_string(),
            environment: logged.environment.clone(),
            account: logged.account.clone(),
            by: by_word(logged.by).to_string(),
            outcome: outcome_word(logged.outcome).to_string(),
            again: logged.again,
            why: logged.why.clone().unwrap_or_default(),
            at: logged.at.clone(),
        };
        // Best effort: a sign-in made stands whether or not Review could keep it.
        let _ = self.store().lock().await.keep_sign_in(&kept);
    }

    /// An account's secrets, read off the async threads: a Keychain read or a command may block.
    async fn secrets_of(
        &self,
        session: &str,
        filling: &super::Filling,
        environment: &RequestEnvironment,
        account: &TestAccount,
    ) -> Result<AccountSecrets, Refusal> {
        let (filling, name, account) = (filling.clone(), environment.name.clone(), account.clone());
        let secrets = self.requests().secrets.clone();
        let repository = filling.repository.clone();
        let read = tokio::task::spawn_blocking(move || account_signing::account_secrets(&filling, &name, &account, &*secrets))
            .await
            .map_err(|why| Refusal::Fault(WireError::raised(SIGN_IN_REFUSED, why.to_string(), self.run_id())))?;
        match read {
            Ok(secrets) => Ok(secrets),
            Err(unsent) => Err(self.unsent(unsent, Some(session), repository.as_deref()).await),
        }
    }

    /// The ticket for the secret an agent's `browser_type` names, and the secrets, to mask its answer.
    pub(crate) async fn agent_secret_ticket(
        &self,
        session: &str,
        signed: Option<&SignedAccount>,
        named: &str,
    ) -> Result<(String, AccountSecrets), Refusal> {
        let refused = |why: &str| Refusal::Unacceptable(WireError::raised("fleet.browser_refused", why.to_string(), self.run_id()));
        let which = match named {
            AGENT_PASSWORD => AccountSecret::Password,
            AGENT_CODE => AccountSecret::Code,
            AGENT_BOTH => return Err(refused("type text or a secret, one of the two")),
            _ => return Err(refused("only Fleet names a ticket: type a secret with browser_type's secret")),
        };
        let Some(signed) = signed else {
            return Err(refused("no test account is signed in for this Job: call sign_in first, by_hand to type its secrets yourself"));
        };
        let filling = self.filling_for(signed.root.as_deref(), Some(session)).await?;
        let secrets = self.secrets_of(session, &filling, &signed.environment, &signed.account).await?;
        let value = secrets
            .value(which, epoch_seconds())
            .ok_or_else(|| refused(&format!("{} names no code seed, so it has no authenticator code", signed.account.name)))?;
        Ok((self.job_browser().tickets.issue(value), secrets))
    }

    /// The agent typed an account's password itself: kept for Review, and its session looked after again.
    pub(crate) async fn agent_typed_password(&self, session: &str, signed: &SignedAccount) {
        self.job_browser().typed_by_hand(session);
        let logged = AccountSignInLogged {
            at: self.now().as_str().to_string(),
            session_id: SessionId::carried(session),
            environment: signed.environment.name.clone(),
            account: signed.account.name.clone(),
            by: AccountSignInBy::Agent,
            outcome: AccountSignInOutcome::Typed,
            again: false,
            why: None,
        };
        self.logged_kept(&logged).await;
    }

    /// The page an agent's act landed on: at the account's sign-in page, Fleet signs in again and the
    /// agent is told to rerun its step.
    pub(crate) async fn agent_page_looked_at(
        &self,
        session: &str,
        signed: &SignedAccount,
        answer: BrowserAnswer,
    ) -> Result<BrowserAnswer, Refusal> {
        if !account_signing::session_ended(&signed.environment, &signed.account, page_url(&answer)) {
            return Ok(answer);
        }
        let filling = self.filling_for(signed.root.as_deref(), Some(session)).await?;
        let secrets = self.secrets_of(session, &filling, &signed.environment, &signed.account).await?;
        let ports = Ports { fleet: self, session, profile: &signed.profile, sender: self.requests().sender.clone() };
        let tickets = &self.job_browser().tickets;
        let after = after_agent_page(&ports, tickets, &signed.environment, &signed.account, &signed.profile, Some(&secrets), answer).await;
        let again = match after {
            AfterPage::Through(answer) => return Ok(answer),
            AfterPage::SignedInAgain(again) => again,
        };
        let mut held = signed.clone();
        held.by_hand = again.answer.standing != AccountSignInStanding::SignedIn;
        self.job_browser().sign(session, held);
        self.sign_in_kept(session, &again, true).await;
        let words = account_signing::rerun_words(&again);
        Err(Refusal::IllegalMove(WireError::raised(SIGNED_IN_AGAIN, words, self.run_id())))
    }

    /// `take_browser_secret`: Bridge takes a ticket's value, once.
    pub(crate) fn browser_secret_taken(&self, asked: TakeBrowserSecret) -> Result<BrowserSecret, Refusal> {
        self.job_browser().tickets.take(asked.ticket.trim()).map(|value| BrowserSecret { value }).ok_or_else(|| {
            let why = String::from("no secret is held under that ticket: it was taken, or it waited too long");
            Refusal::NotFound(WireError::raised(SECRET_GONE, why, self.run_id()))
        })
    }

    /// `get_sign_ins`: every sign-in of the Job, oldest first.
    pub(crate) async fn account_sign_ins(&self, caller: Option<api::Caller>, asked: GetAccountSignIns) -> Result<AccountSignIns, Refusal> {
        let session = self
            .requesting_job(caller, asked.session_id.as_ref())
            .ok_or_else(|| self.unplaced("Name a Job: sign-ins are kept for a Job, and this call gave no Job id."))?;
        let kept = self.store().lock().await.sign_ins(&session).map_err(|why| self.ledger_fault(why))?;
        Ok(AccountSignIns { sign_ins: kept.into_iter().filter_map(read_back).collect() })
    }
}

fn page_url(answer: &BrowserAnswer) -> &str {
    match answer {
        BrowserAnswer::Page { url, .. } | BrowserAnswer::Screenshot { url, .. } | BrowserAnswer::Evaluated { url, .. } => url,
    }
}

fn by_word(by: AccountSignInBy) -> &'static str {
    match by {
        AccountSignInBy::Fleet => "fleet",
        AccountSignInBy::Agent => "agent",
        AccountSignInBy::Person => "person",
    }
}

fn outcome_word(outcome: AccountSignInOutcome) -> &'static str {
    match outcome {
        AccountSignInOutcome::SignedIn => "signed_in",
        AccountSignInOutcome::Failed => "failed",
        AccountSignInOutcome::Typed => "typed",
        AccountSignInOutcome::Asked => "asked",
    }
}

/// A kept sign-in as the wire spells it. A row whose words this build does not know is left out.
fn read_back(kept: KeptSignIn) -> Option<AccountSignInLogged> {
    let by = match kept.by.as_str() {
        "fleet" => AccountSignInBy::Fleet,
        "agent" => AccountSignInBy::Agent,
        "person" => AccountSignInBy::Person,
        _ => return None,
    };
    let outcome = match kept.outcome.as_str() {
        "signed_in" => AccountSignInOutcome::SignedIn,
        "failed" => AccountSignInOutcome::Failed,
        "typed" => AccountSignInOutcome::Typed,
        "asked" => AccountSignInOutcome::Asked,
        _ => return None,
    };
    Some(AccountSignInLogged {
        at: kept.at,
        session_id: SessionId::carried(kept.session_id),
        environment: kept.environment,
        account: kept.account,
        by,
        outcome,
        again: kept.again,
        why: Some(kept.why).filter(|why| !why.is_empty()),
    })
}
