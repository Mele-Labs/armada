//! Signing a test account in without the agent reading a secret. `docs/concepts/requests.md`,
//! *Signing in*.
//!
//! **Fleet reads the secrets and Bridge types them.** A password or an authenticator code goes to
//! Bridge as a one-time [`Tickets`] entry, so the `browser.request` event and every answer the
//! agent reads carry a ticket, never a value. An API sign-in's cookie goes the same way.
//!
//! [`sign_in`] is the whole of one sign-in over [`SignInPorts`], a function of values, so the claim
//! is proved with a stand-in browser and sender (`crates/acceptance/tests/uat_sign_in.rs`). Fleet
//! runs it with the Job browser and the shipped sender (`crate::account_signing_serving`).

pub mod codes;

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use adapter_traits::{Incoming, Outgoing, RequestFailure, RequestSecrets, Secret};
use ipc::{
    AccountSecret, AccountSignInLogged, BrowserAct, BrowserAnswer, BrowserError, RequestEnvironment, AccountSignInAnswer, AccountSignInBy, SignInMethod,
    AccountSignInOutcome, AccountSignInStanding, TestAccount, WalkTarget,
};
use serde::Serialize;

use crate::requesting::{hidden, Filling, Unsent};

/// How long a ticket stands before Bridge takes it. One act's typing, with room for a slow page.
const TICKET_LIVES: Duration = Duration::from_secs(60);
/// The most pages a form sign-in goes through: a username page, a password page, a provider's
/// own two and a code page, with one to spare.
const MOST_PAGES: usize = 6;
/// What Fleet names each field it found, so a `type` act's target reaches exactly that one.
const FIELD: &str = "armada-sign-in-";

/// What a sign-in drives. **A seam**: Fleet's is the Job browser in the account's profile and the
/// shipped request sender; a test's is a stand-in site.
pub trait SignInPorts {
    /// One act in the account's profile, answered as Bridge answers it.
    fn act(&self, act: BrowserAct) -> impl Future<Output = Result<BrowserAnswer, BrowserError>> + Send;
    /// One HTTP request: an API sign-in's post.
    fn send(&self, request: Outgoing) -> impl Future<Output = Result<Incoming, RequestFailure>> + Send;
    /// Seconds since the epoch, read when a code is made.
    fn now(&self) -> u64;
}

/// Values held for Bridge to take once, by ticket. **Never written down**, and a ticket not taken
/// in [`TICKET_LIVES`] is gone.
#[derive(Default)]
pub struct Tickets(Mutex<BTreeMap<String, (Secret<String>, Instant)>>);

impl Tickets {
    /// Hold `value` and name the ticket that takes it.
    pub fn issue(&self, value: String) -> String {
        let ticket = format!("ticket-{:032x}", rand::random::<u128>());
        if let Ok(mut held) = self.0.lock() {
            held.retain(|_, (_, at)| at.elapsed() < TICKET_LIVES);
            held.insert(ticket.clone(), (Secret::new(value), Instant::now()));
        }
        ticket
    }

    /// The value, once. `None` for a ticket unknown, taken or stale.
    pub fn take(&self, ticket: &str) -> Option<String> {
        let (value, at) = self.0.lock().ok()?.remove(ticket)?;
        (at.elapsed() < TICKET_LIVES).then(|| value.expose().clone())
    }
}

/// An account's secrets, read at the moment of use. **No `Debug`**, and nothing here is kept.
pub struct AccountSecrets {
    password: Secret<String>,
    /// The seed as written, kept for masking, and its bytes.
    seed: Option<(Secret<String>, Vec<u8>)>,
}

impl AccountSecrets {
    pub fn new(password: String, seed: Option<String>) -> Result<AccountSecrets, String> {
        let seed = match seed {
            Some(written) => {
                let bytes = codes::seed(&written).ok_or("its code seed is not base32")?;
                Some((Secret::new(written), bytes))
            }
            None => None,
        };
        Ok(AccountSecrets { password: Secret::new(password), seed })
    }

    /// The value `secret` names now: a code is made at this moment.
    pub fn value(&self, secret: AccountSecret, now: u64) -> Option<String> {
        match secret {
            AccountSecret::Password => Some(self.password.expose().clone()),
            AccountSecret::Code => self.seed.as_ref().map(|(_, bytes)| codes::code(bytes, now)),
        }
    }

    /// Each value to take back out of what the agent reads, by the name it is put back as.
    fn masks(&self, now: u64) -> Vec<(String, String)> {
        let mut masks = vec![(String::from("password"), self.password.expose().clone())];
        if let Some((written, bytes)) = &self.seed {
            masks.push((String::from("code seed"), written.expose().clone()));
            // The code of the step before, this one and the next: one typed a moment ago is still on screen.
            for step in [now.saturating_sub(30), now, now + 30] {
                masks.push((String::from("code"), codes::code(bytes, step)));
            }
        }
        masks
    }
}

/// `account`'s secrets in `environment`, read from the Keychain or by command as a send's are.
pub fn account_secrets(
    filling: &Filling,
    environment: &str,
    account: &TestAccount,
    secrets: &dyn RequestSecrets,
) -> Result<AccountSecrets, Unsent> {
    let password = format!("{{{{{}}}}}", account.password);
    let seed = account.code.as_ref().map(|code| format!("{{{{{code}}}}}"));
    let texts: Vec<&str> = std::iter::once(password.as_str()).chain(seed.as_deref()).collect();
    let values = filling.values(Some(environment), &texts, secrets)?;
    let read = |name: &str| values.value(name).map(str::to_string);
    let password = read(&account.password).ok_or_else(|| {
        Unsent::Unkept(format!("{}'s password, {}, has no value: keep one in the Keychain", account.name, account.password))
    })?;
    let seed = match &account.code {
        Some(name) => Some(read(name).ok_or_else(|| {
            Unsent::Unkept(format!("{}'s code seed, {name}, has no value: keep one in the Keychain", account.name))
        })?),
        None => None,
    };
    AccountSecrets::new(password, seed).map_err(|why| Unsent::Refused(format!("{}: {why}", account.name)))
}

/// The browser profile an account's sign-ins are kept in: one per repository, environment and account.
pub fn profile_of(repository: &str, environment: &str, account: &str) -> String {
    format!("{repository}/{environment}/{account}")
}

/// The account `named` in `environment`, with the address its sign-in starts at: the method's own
/// page, else its site's, else the environment's first site. Plain `{{name}}`s are filled.
pub fn account_in<'a>(environment: &'a RequestEnvironment, named: &str) -> Result<(&'a TestAccount, Option<String>), String> {
    let account = environment
        .accounts
        .iter()
        .find(|one| one.name == named)
        .ok_or_else(|| format!("{:?} holds no test account {named:?}", environment.name))?;
    let site = match &account.site {
        Some(site) => environment.sites.iter().find(|one| &one.name == site),
        None => environment.sites.first(),
    };
    let start = account
        .sign_in
        .as_ref()
        .and_then(SignInMethod::page)
        .map(str::to_string)
        .or_else(|| site.map(|one| one.url.clone()))
        .map(|url| plain_filled(environment, &url));
    Ok((account, start))
}

/// The site an API sign-in's cookie is put in for: the account's, else the environment's first.
fn site_of(environment: &RequestEnvironment, account: &TestAccount) -> Option<String> {
    let site = match &account.site {
        Some(site) => environment.sites.iter().find(|one| &one.name == site),
        None => environment.sites.first(),
    };
    site.map(|one| plain_filled(environment, &one.url))
}

/// `text` with each `{{name}}` of a plain variable filled. A secret never fills an address.
fn plain_filled(environment: &RequestEnvironment, text: &str) -> String {
    environment.variables.iter().fold(text.to_string(), |text, variable| match variable {
        ipc::RequestVariable::Plain { name, value } => {
            text.replace(&format!("{{{{{name}}}}}"), value).replace(&format!("{{{{ {name} }}}}"), value)
        }
        _ => text,
    })
}

/// Whether a page at `url` says `account`'s session ended: it is at the method's sign-in page.
/// The query and fragment are not compared, so a `?next=` a site adds still matches.
pub fn session_ended(environment: &RequestEnvironment, account: &TestAccount, url: &str) -> bool {
    let Some(page) = account.sign_in.as_ref().and_then(SignInMethod::page) else { return false };
    let page = plain_filled(environment, page);
    let bare = |address: &str| address.split(['?', '#']).next().unwrap_or("").trim_end_matches('/').to_ascii_lowercase();
    let (page, url) = (bare(&page), bare(url));
    !page.is_empty() && url == page
}

/// How one sign-in ended, for the agent and for Review.
pub struct SignedIn {
    pub answer: AccountSignInAnswer,
    pub by: AccountSignInBy,
    pub outcome: AccountSignInOutcome,
    /// Where it stopped and why, where it did not sign in.
    pub why: Option<String>,
}

/// Sign `account` in, in the profile `ports` drives. `by_hand` opens its sign-in page and leaves
/// the rest to the agent. **What it answers holds no secret**: every value read is taken back out.
pub async fn sign_in(
    ports: &impl SignInPorts,
    tickets: &Tickets,
    environment: &RequestEnvironment,
    account: &TestAccount,
    profile: &str,
    secrets: Option<&AccountSecrets>,
    by_hand: bool,
) -> SignedIn {
    let (_, start) = account_in(environment, &account.name).unwrap_or((account, None));
    let answered = |standing, said: String, page: Option<BrowserAnswer>| AccountSignInAnswer {
        environment: environment.name.clone(),
        account: account.name.clone(),
        profile: profile.to_string(),
        standing,
        said,
        page,
    };
    let opened = |url: Option<String>| async move {
        match url {
            Some(url) => ports.act(BrowserAct::Open { url }).await.ok(),
            None => None,
        }
    };
    let Some(method) = account.sign_in.as_ref().filter(|_| !by_hand) else {
        let page = opened(start.clone()).await;
        let (standing, said, outcome) = match (&account.sign_in, by_hand) {
            (Some(_), _) | (None, true) => (
                AccountSignInStanding::ByHand,
                format!(
                    "{}'s sign-in page is open in its profile. Type its secrets with browser_type's secret: \
                     password or code.",
                    account.name
                ),
                AccountSignInOutcome::Failed,
            ),
            (None, false) => (
                AccountSignInStanding::Yours,
                format!(
                    "{} names no way for Fleet to sign it in, so the owner signs it in once in its profile; \
                     Needs you asks them. Carry on with the cases of other accounts.",
                    account.name
                ),
                AccountSignInOutcome::Asked,
            ),
        };
        let by = if standing == AccountSignInStanding::Yours { AccountSignInBy::Person } else { AccountSignInBy::Agent };
        let masked = mask_page(page, secrets, ports.now());
        return SignedIn { answer: answered(standing, said, masked), by, outcome, why: None };
    };
    let Some(secrets) = secrets else {
        let page = opened(start).await;
        let why = String::from("its secrets could not be read");
        return SignedIn {
            answer: answered(AccountSignInStanding::ByHand, format!("Fleet could not sign {} in: {why}.", account.name), page),
            by: AccountSignInBy::Fleet,
            outcome: AccountSignInOutcome::Failed,
            why: Some(why),
        };
    };
    let ended = match method {
        SignInMethod::Form { form } => by_form(ports, tickets, &plain_filled(environment, form), &account.username, secrets).await,
        SignInMethod::Api { api, cookie, .. } => {
            let site = site_of(environment, account);
            by_api(ports, tickets, &plain_filled(environment, api), cookie, site, &account.username, secrets).await
        }
    };
    let now = ports.now();
    match ended {
        Ok(page) => SignedIn {
            answer: answered(AccountSignInStanding::SignedIn, format!("Fleet signed {} in.", account.name), mask_page(page, Some(secrets), now)),
            by: AccountSignInBy::Fleet,
            outcome: AccountSignInOutcome::SignedIn,
            why: None,
        },
        Err(Stopped { step, why, page }) => {
            let why = hidden(&format!("{step}: {why}"), &secrets.masks(now));
            let said = format!(
                "Fleet could not sign {} in, at {why}. The page is open in its profile: finish by hand, typing its \
                 secrets with browser_type's secret.",
                account.name
            );
            SignedIn {
                answer: answered(AccountSignInStanding::ByHand, said, mask_page(page, Some(secrets), now)),
                by: AccountSignInBy::Fleet,
                outcome: AccountSignInOutcome::Failed,
                why: Some(why),
            }
        }
    }
}

/// Where a sign-in stopped, and the page it stopped on.
struct Stopped {
    step: &'static str,
    why: String,
    page: Option<BrowserAnswer>,
}

fn stopped(step: &'static str, why: impl Into<String>, page: Option<BrowserAnswer>) -> Stopped {
    Stopped { step, why: why.into(), page }
}

fn failed(error: BrowserError) -> String {
    match error {
        BrowserError::NotFound => String::from("the field was not on the page"),
        BrowserError::TimedOut => String::from("the page did not load in time"),
        BrowserError::Failed { why } => why,
    }
}

/// Marks the username, password and code fields the page shows, so a `type` reaches each one, and
/// answers which it found: `u`, `p` and `c`, in that order. A username alone counts only before a
/// password was typed, since a signed-in page may hold a field named for an email.
const FIND_FIELDS: &str = r#"(() => {
  const shown = e => !e.disabled && e.getClientRects().length > 0 && getComputedStyle(e).visibility !== 'hidden';
  const words = e => [e.name, e.id, e.placeholder, e.getAttribute('aria-label'), e.autocomplete].join(' ');
  const fields = [...document.querySelectorAll('input')].filter(e => shown(e) && !['hidden', 'submit', 'button', 'checkbox', 'radio', 'image', 'reset', 'file'].includes(e.type));
  const password = fields.find(e => e.type === 'password');
  const code = fields.find(e => e !== password && (e.autocomplete === 'one-time-code' || /otp|totp|one.?time|2fa|mfa|verification|\bcode\b/i.test(words(e))));
  const others = fields.filter(e => e !== password && e !== code);
  const username = others.find(e => e.type === 'email' || /user|email|login|account/i.test(words(e))) ?? (password ? others.find(e => e.type === 'text') : undefined);
  let found = '';
  for (const [letter, field] of [['u', username], ['p', password], ['c', code]]) {
    if (field) { field.setAttribute('role', 'textbox'); field.setAttribute('aria-label', 'armada-sign-in-' + letter); found += letter; }
  }
  return found;
})()"#;

/// Empties every password field and the code field, so a sign-in that stopped leaves nothing an
/// agent's `evaluate` could read.
const CLEAR_FIELDS: &str = r#"(() => { for (const e of document.querySelectorAll('input')) { if (e.type === 'password' || e.getAttribute('aria-label') === 'armada-sign-in-c') e.value = ''; } return true; })()"#;

fn field(letter: char) -> WalkTarget {
    WalkTarget { role: String::from("textbox"), name: Some(format!("{FIELD}{letter}")), exact: Some(true), within: None }
}

/// Which fields the page shows, and where it is.
async fn fields(ports: &impl SignInPorts) -> Result<(String, String), String> {
    match ports.act(BrowserAct::Evaluate { expression: FIND_FIELDS.to_string() }).await {
        Ok(BrowserAnswer::Evaluated { url, result, .. }) => {
            let found = result.unwrap_or_default().trim_matches('"').to_string();
            Ok((url, found.chars().filter(|c| "upc".contains(*c)).collect()))
        }
        Ok(_) => Err(String::from("the page answered something other than the fields")),
        Err(error) => Err(failed(error)),
    }
}

async fn page_now(ports: &impl SignInPorts) -> Option<BrowserAnswer> {
    ports.act(BrowserAct::Snapshot).await.ok()
}

/// Stop: empty the secret fields first, then take the page as it stands.
async fn stop(ports: &impl SignInPorts, step: &'static str, why: impl Into<String>) -> Stopped {
    let _ = ports.act(BrowserAct::Evaluate { expression: CLEAR_FIELDS.to_string() }).await;
    stopped(step, why, page_now(ports).await)
}

/// Open `form` and type into each page of it until no sign-in field is left.
async fn by_form(
    ports: &impl SignInPorts,
    tickets: &Tickets,
    form: &str,
    username: &str,
    secrets: &AccountSecrets,
) -> Result<Option<BrowserAnswer>, Stopped> {
    if let Err(error) = ports.act(BrowserAct::Open { url: form.to_string() }).await {
        return Err(stopped("opening the sign-in page", failed(error), None));
    }
    let mut typed_password = false;
    let mut last: Option<(String, String)> = None;
    for _ in 0..MOST_PAGES {
        let (url, found) = match fields(ports).await {
            Ok(fields) => fields,
            Err(why) => return Err(stop(ports, "finding the sign-in fields", why).await),
        };
        let signing = found.contains('p') || found.contains('c') || (found.contains('u') && !typed_password);
        if !signing {
            return Ok(page_now(ports).await);
        }
        if last.as_ref() == Some(&(url.clone(), found.clone())) {
            return Err(stop(ports, "submitting", "the site showed the same sign-in fields again, so it did not take the username, password or code").await);
        }
        last = Some((url, found.clone()));
        let (has_password, has_code) = (found.contains('p'), found.contains('c'));
        if found.contains('u') {
            let act = BrowserAct::Type { target: field('u'), text: username.to_string(), submit: !has_password && !has_code };
            if let Err(error) = ports.act(act).await {
                return Err(stop(ports, "typing the username", failed(error)).await);
            }
        }
        if has_password {
            let ticket = tickets.issue(secrets.password.expose().clone());
            if let Err(error) = ports.act(BrowserAct::TypeSecret { target: field('p'), ticket, submit: !has_code }).await {
                return Err(stop(ports, "typing the password", failed(error)).await);
            }
            typed_password = true;
        }
        if has_code {
            let Some(code) = secrets.value(AccountSecret::Code, ports.now()) else {
                return Err(stop(ports, "the authenticator code", "the page asks for one, and the account names no code seed").await);
            };
            let ticket = tickets.issue(code);
            if let Err(error) = ports.act(BrowserAct::TypeSecret { target: field('c'), ticket, submit: true }).await {
                return Err(stop(ports, "typing the authenticator code", failed(error)).await);
            }
        }
    }
    Err(stop(ports, "submitting", format!("{MOST_PAGES} sign-in pages went by without reaching the site")).await)
}

#[derive(Serialize)]
struct Posted<'a> {
    username: &'a str,
    password: &'a str,
}

/// Post the username and password to `api`, and put the cookie named `cookie` it answers into the
/// profile for `site`, then open `site`.
async fn by_api(
    ports: &impl SignInPorts,
    tickets: &Tickets,
    api: &str,
    cookie: &str,
    site: Option<String>,
    username: &str,
    secrets: &AccountSecrets,
) -> Result<Option<BrowserAnswer>, Stopped> {
    let Some(site) = site else { return Err(stopped("the session cookie", "the environment has no site to put it in", None)) };
    let body = ipc::encode(&Posted { username, password: secrets.password.expose() })
        .map_err(|_| stopped("posting the sign-in", "the username would not write as JSON", None))?;
    let request = Outgoing {
        method: String::from("POST"),
        url: api.to_string(),
        headers: vec![(String::from("content-type"), String::from("application/json"))],
        body: Some(body),
    };
    let answered = ports.send(request).await.map_err(|why| stopped("posting the sign-in", why.said(), None))?;
    if !(200..400).contains(&answered.status) {
        return Err(stopped("posting the sign-in", format!("the endpoint answered {}", answered.status), None));
    }
    let line = answered
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("set-cookie"))
        .map(|(_, value)| value)
        .find(|value| value.trim_start().split('=').next().map(str::trim) == Some(cookie))
        .ok_or_else(|| stopped("the session cookie", format!("the answer set no cookie named {cookie}"), None))?;
    let ticket = tickets.issue(line.clone());
    if let Err(error) = ports.act(BrowserAct::SetCookie { url: site.clone(), ticket }).await {
        return Err(stopped("putting the session cookie in the profile", failed(error), None));
    }
    match ports.act(BrowserAct::Open { url: site }).await {
        Ok(page) => Ok(Some(page)),
        Err(error) => Err(stopped("opening the site", failed(error), None)),
    }
}

/// `page` with every secret value taken out of its text.
fn mask_page(page: Option<BrowserAnswer>, secrets: Option<&AccountSecrets>, now: u64) -> Option<BrowserAnswer> {
    let Some(secrets) = secrets else { return page };
    let masks = secrets.masks(now);
    page.map(|page| match page {
        BrowserAnswer::Page { url, title, snapshot, truncated } => BrowserAnswer::Page {
            url: hidden(&url, &masks),
            title: hidden(&title, &masks),
            snapshot: hidden(&snapshot, &masks),
            truncated,
        },
        other => other,
    })
}

/// What `answer` reads with `account`'s secrets taken out, for an agent's own act in its profile.
pub fn masked(answer: BrowserAnswer, secrets: &AccountSecrets, now: u64) -> BrowserAnswer {
    let masks = secrets.masks(now);
    match answer {
        BrowserAnswer::Page { url, title, snapshot, truncated } => BrowserAnswer::Page {
            url: hidden(&url, &masks),
            title: hidden(&title, &masks),
            snapshot: hidden(&snapshot, &masks),
            truncated,
        },
        BrowserAnswer::Evaluated { url, title, result, truncated } => BrowserAnswer::Evaluated {
            url: hidden(&url, &masks),
            title: hidden(&title, &masks),
            result: result.map(|result| hidden(&result, &masks)),
            truncated,
        },
        other => other,
    }
}

/// What an agent's act in an account's profile comes to.
pub enum AfterPage {
    /// The page, as Bridge answered it.
    Through(BrowserAnswer),
    /// The page was the account's sign-in page, so the session had ended and Fleet signed in again.
    /// The agent is told to rerun its step, with [`rerun_words`].
    SignedInAgain(SignedIn),
}

/// Look at the page an agent's act landed on: at the account's sign-in page, sign in again by the
/// same method. A sign-in Fleet cannot make is answered as one, for the agent to finish by hand.
#[allow(clippy::too_many_arguments)]
pub async fn after_agent_page(
    ports: &impl SignInPorts,
    tickets: &Tickets,
    environment: &RequestEnvironment,
    account: &TestAccount,
    profile: &str,
    secrets: Option<&AccountSecrets>,
    answer: BrowserAnswer,
) -> AfterPage {
    let url = match &answer {
        BrowserAnswer::Page { url, .. } | BrowserAnswer::Screenshot { url, .. } | BrowserAnswer::Evaluated { url, .. } => url,
    };
    if account.sign_in.is_none() || !session_ended(environment, account, url) {
        return AfterPage::Through(answer);
    }
    AfterPage::SignedInAgain(sign_in(ports, tickets, environment, account, profile, secrets, false).await)
}

/// What the agent is told when its act found the session ended.
pub fn rerun_words(signed: &SignedIn) -> String {
    let answer = &signed.answer;
    match answer.standing {
        AccountSignInStanding::SignedIn => format!(
            "{}'s session on {} had ended, so Fleet signed it in again. Rerun the step.",
            answer.account, answer.environment
        ),
        _ => format!("{}'s session on {} had ended. {}", answer.account, answer.environment, answer.said),
    }
}

/// One sign-in as Review lists it.
pub fn logged(signed: &SignedIn, session: &str, at: &str, again: bool) -> AccountSignInLogged {
    AccountSignInLogged {
        at: at.to_string(),
        session_id: ipc::SessionId::carried(session),
        environment: signed.answer.environment.clone(),
        account: signed.answer.account.clone(),
        by: signed.by,
        outcome: signed.outcome,
        again,
        why: signed.why.clone(),
    }
}
