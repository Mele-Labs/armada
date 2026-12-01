//! UAT sign-in's claim (armada-90r5.4): **an account with a form plus an authenticator code is
//! signed in by Fleet with the agent never holding the secret; its session is expired by hand
//! mid-case, Fleet signs in again, the step reruns, and Review lists the re-sign-in.**
//!
//! The site is a stand-in that answers the Job browser's acts as Bridge would, and takes a typed
//! secret by its ticket as Bridge does. Nothing opens a socket, a page or a Keychain.
//!
//! | Proved | Not proved |
//! |---|---|
//! | Fleet types the username, the password and a code made from the seed, and the site takes them | That Bridge types into a real page. `bridge-native` `job_browser` tests |
//! | No act Bridge is sent, and nothing the agent is answered, holds the password, the seed or a code | That `browser_type`'s `secret` is refused without an account. `fleet::tests::account_signing` |
//! | A page at the sign-in address after the session ended signs in again, and the step then reruns through | That the person's Needs you item is raised. `fleet::tests::account_signing` |
//! | Review's entries list the first sign-in and the re-sign-in, `again` | That they are kept in the store. `fleet::tests::account_signing` |

use std::sync::{Arc, Mutex};

use adapter_traits::{Incoming, Outgoing, RequestFailure};
use fleet::account_signing::{
    after_agent_page, logged, profile_of, rerun_words, sign_in, AccountSecrets, AfterPage, SignInPorts, Tickets,
};
use ipc::{
    AccountSignInBy, AccountSignInOutcome, AccountSignInStanding, BrowserAct, BrowserAnswer, BrowserError,
    EnvironmentSite, RequestEnvironment, RequestVariable, SignInMethod, TestAccount,
};

const LOGIN: &str = "https://staging.shop.test/login";
const HOME: &str = "https://staging.shop.test/orders";
const USERNAME: &str = "tester-a@shop.test";
const PASSWORD: &str = "pa55-of-tester-a-9876";
/// "12345678901234567890" in base32, RFC 6238's SHA-1 seed.
const SEED: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
/// RFC 6238's time, whose six-digit code is `081804`.
const NOW: u64 = 1_111_111_109;
const CODE: &str = "081804";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Showing {
    Password,
    Code,
    Orders,
}

/// A site behind a login form, then an authenticator code page.
struct Site {
    tickets: Arc<Tickets>,
    showing: Mutex<Showing>,
    session: Mutex<bool>,
    username: Mutex<Option<String>>,
    /// Each act it was sent, as the `browser.request` event carries it.
    acts: Mutex<Vec<String>>,
    /// Each password and code it was typed, by Bridge from a ticket.
    typed: Mutex<Vec<String>>,
}

impl Site {
    fn new(tickets: Arc<Tickets>) -> Site {
        Site {
            tickets,
            showing: Mutex::new(Showing::Password),
            session: Mutex::new(false),
            username: Mutex::new(None),
            acts: Mutex::new(Vec::new()),
            typed: Mutex::new(Vec::new()),
        }
    }

    /// The session ends, as a session timeout on the server would.
    fn expire(&self) {
        *self.session.lock().unwrap() = false;
    }

    fn page(&self) -> BrowserAnswer {
        let (url, snapshot) = match *self.showing.lock().unwrap() {
            Showing::Password => (LOGIN, "- textbox \"Email\"\n- textbox \"Password\": \"••••\"\n- button \"Sign in\""),
            Showing::Code => (LOGIN, "- textbox \"Authenticator code\"\n- button \"Verify\""),
            Showing::Orders => (HOME, "- heading \"Orders\" [level=1]\n- row \"Order 1042\""),
        };
        BrowserAnswer::Page { url: url.into(), title: "Shop".into(), snapshot: snapshot.into(), truncated: false }
    }

    fn field_of(act: &BrowserAct) -> Option<String> {
        match act {
            BrowserAct::Type { target, .. } | BrowserAct::TypeSecret { target, .. } => target.name.clone(),
            _ => None,
        }
    }
}

impl SignInPorts for Site {
    async fn act(&self, act: BrowserAct) -> Result<BrowserAnswer, BrowserError> {
        self.acts.lock().unwrap().push(ipc::encode(&act).unwrap());
        match &act {
            BrowserAct::Open { url } if url == HOME => {
                let signed = *self.session.lock().unwrap();
                *self.showing.lock().unwrap() = if signed { Showing::Orders } else { Showing::Password };
            }
            BrowserAct::Open { url } if url == LOGIN => *self.showing.lock().unwrap() = Showing::Password,
            BrowserAct::Open { url } => return Err(BrowserError::Failed { why: format!("{url} does not load") }),
            BrowserAct::Evaluate { expression } => {
                let found = match (expression.contains("found"), *self.showing.lock().unwrap()) {
                    (false, _) => "true",
                    (true, Showing::Password) => "\"up\"",
                    (true, Showing::Code) => "\"c\"",
                    (true, Showing::Orders) => "\"\"",
                };
                let url = if *self.showing.lock().unwrap() == Showing::Orders { HOME } else { LOGIN };
                return Ok(BrowserAnswer::Evaluated { url: url.into(), title: "Shop".into(), result: Some(found.into()), truncated: false });
            }
            BrowserAct::Type { text, .. } if Site::field_of(&act).as_deref() == Some("armada-sign-in-u") => {
                *self.username.lock().unwrap() = Some(text.clone());
            }
            BrowserAct::TypeSecret { ticket, submit, .. } => {
                let value = self.tickets.take(ticket).ok_or(BrowserError::Failed { why: "the ticket was gone".into() })?;
                self.typed.lock().unwrap().push(value.clone());
                let mut showing = self.showing.lock().unwrap();
                match (Site::field_of(&act).as_deref(), *showing) {
                    (Some("armada-sign-in-p"), Showing::Password) if *submit => {
                        let right = self.username.lock().unwrap().as_deref() == Some(USERNAME) && value == PASSWORD;
                        if right {
                            *showing = Showing::Code;
                        }
                    }
                    (Some("armada-sign-in-c"), Showing::Code) if value == CODE => {
                        *self.session.lock().unwrap() = true;
                        *showing = Showing::Orders;
                    }
                    _ => {}
                }
            }
            BrowserAct::Snapshot => {}
            other => return Err(BrowserError::Failed { why: format!("the site does not take {other:?}") }),
        }
        Ok(self.page())
    }

    async fn send(&self, _request: Outgoing) -> Result<Incoming, RequestFailure> {
        panic!("a form sign-in posts nothing")
    }

    fn now(&self) -> u64 {
        NOW
    }
}

fn staging() -> RequestEnvironment {
    RequestEnvironment {
        name: "staging".into(),
        variables: vec![
            RequestVariable::Secret { name: "TESTER_A_PASSWORD".into() },
            RequestVariable::Secret { name: "TESTER_A_SEED".into() },
        ],
        sites: vec![EnvironmentSite { name: "shop".into(), url: HOME.into(), version: None }],
        accounts: vec![TestAccount {
            name: "tester-a".into(),
            username: USERNAME.into(),
            password: "TESTER_A_PASSWORD".into(),
            site: Some("shop".into()),
            code: Some("TESTER_A_SEED".into()),
            sign_in: Some(SignInMethod::Form { form: LOGIN.into() }),
        }],
        ..RequestEnvironment::default()
    }
}

/// Whether `text` holds a secret: the password, the seed or the code.
fn holds_a_secret(text: &str) -> bool {
    [PASSWORD, SEED, CODE].iter().any(|secret| text.contains(secret))
}

#[tokio::test]
async fn a_form_and_code_account_is_signed_in_and_again_when_its_session_ends() {
    let tickets = Arc::new(Tickets::default());
    let site = Site::new(tickets.clone());
    let environment = staging();
    let account = &environment.accounts[0];
    let profile = profile_of("acme--shop", "staging", "tester-a");
    let secrets = AccountSecrets::new(PASSWORD.into(), Some(SEED.into())).unwrap();
    let mut review = Vec::new();

    // Fleet signs the account in: the username typed, the password and a code from the seed by ticket.
    let first = sign_in(&site, &tickets, &environment, account, &profile, Some(&secrets), false).await;
    assert_eq!(first.answer.standing, AccountSignInStanding::SignedIn, "{}", first.answer.said);
    assert!(*site.session.lock().unwrap(), "the site took the username, password and code");
    assert_eq!(*site.typed.lock().unwrap(), [PASSWORD, CODE], "Bridge typed the password, then the code made at NOW");
    review.push(logged(&first, "01JOB", "2026-11-30T10:00:00Z", false));

    // The case's step runs through while the session lasts.
    let step = BrowserAct::Open { url: HOME.into() };
    let page = site.act(step.clone()).await.unwrap();
    let AfterPage::Through(BrowserAnswer::Page { url, .. }) =
        after_agent_page(&site, &tickets, &environment, account, &profile, Some(&secrets), page).await
    else {
        panic!("the orders page goes through to the agent");
    };
    assert_eq!(url, HOME);

    // Mid-case, the session is expired by hand, and the step lands on the sign-in page.
    site.expire();
    let page = site.act(step.clone()).await.unwrap();
    let AfterPage::SignedInAgain(again) =
        after_agent_page(&site, &tickets, &environment, account, &profile, Some(&secrets), page).await
    else {
        panic!("a page at the sign-in address signs in again");
    };
    assert_eq!(again.answer.standing, AccountSignInStanding::SignedIn, "{}", again.answer.said);
    assert!(rerun_words(&again).ends_with("Rerun the step."), "the agent is told to rerun its step");
    review.push(logged(&again, "01JOB", "2026-11-30T10:20:00Z", true));

    // The step reruns, and goes through.
    let page = site.act(step).await.unwrap();
    let AfterPage::Through(BrowserAnswer::Page { url, snapshot, .. }) =
        after_agent_page(&site, &tickets, &environment, account, &profile, Some(&secrets), page).await
    else {
        panic!("the rerun step goes through");
    };
    assert_eq!(url, HOME);
    assert!(snapshot.contains("Orders"));

    // Review lists both sign-ins, Fleet's, the second marked again.
    let listed: Vec<_> = review.iter().map(|one| (one.account.as_str(), one.by, one.outcome, one.again)).collect();
    assert_eq!(
        listed,
        [
            ("tester-a", AccountSignInBy::Fleet, AccountSignInOutcome::SignedIn, false),
            ("tester-a", AccountSignInBy::Fleet, AccountSignInOutcome::SignedIn, true),
        ]
    );

    // The agent never held a secret: no act sent to Bridge, no answer, no Review entry holds one.
    for act in site.acts.lock().unwrap().iter() {
        assert!(!holds_a_secret(act), "an act carried a secret: {act}");
    }
    for answer in [&first.answer, &again.answer] {
        assert!(!holds_a_secret(&ipc::encode(answer).unwrap()), "the agent was answered a secret");
    }
    for entry in &review {
        assert!(!holds_a_secret(&ipc::encode(entry).unwrap()));
    }
    // And each ticket was taken once: none is left to take again.
    assert!(site.acts.lock().unwrap().iter().filter(|act| act.contains("type_secret")).count() == 4);
}
