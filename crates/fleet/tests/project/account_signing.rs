//! A test account's sign-in through a real Fleet: every act runs in the account's profile, Bridge
//! takes each typed secret by its ticket once, and the sign-in is kept for Review. An account with no
//! way in asks the person on Needs you, and his answer is kept and told. An agent's `browser_type`
//! names a secret, never a ticket, and only for an account signed in.

use std::sync::Arc;
use std::time::Duration;

use api::{Next, Refusal, Sessions, Subscription};
use ipc::{
    AccountSignIn, AccountSignInBy, AccountSignInOutcome, AccountSignInStanding, AnswerBrowserRequest, AnswerWaiting,
    BrowserAct, BrowserAnswer, EnvironmentSite, Event, GetAccountSignIns, RequestEnvironmentWrite, SaveRequestEnvironment,
    SessionId, SignInMethod, TakeBrowserSecret, TestAccount, VariableWrite, WaitingItem, WaitingSource, WalkTarget,
};

use fleet_support::requesting::Held;
use fleet_support::session_host::{eventually, rig_fitted, Rig};
use api::{HostedSessions, Requests};

const LOGIN: &str = "https://staging.shop.test/login";
const HOME: &str = "https://staging.shop.test/orders";
const PASSWORD: &str = "pa55-of-tester-a-9876";

fn rig_holding() -> (Rig, Arc<Held>) {
    let held = Arc::new(Held::default());
    let planted = Arc::clone(&held);
    let secrets: Arc<dyn adapter_traits::RequestSecrets + Send + Sync> = planted;
    (rig_fitted(move |fittings| fittings.requests.secrets = secrets), held)
}

/// Staging, with tester-a signed in by its form and tester-b by nobody.
async fn keep_staging(rig: &Rig) {
    let account = |name: &str, sign_in: Option<SignInMethod>| TestAccount {
        name: name.into(),
        username: format!("{name}@shop.test"),
        password: "password".into(),
        site: None,
        code: None,
        sign_in,
    };
    let environment = RequestEnvironmentWrite {
        name: "staging".into(),
        variables: vec![VariableWrite::Secret { name: "password".into(), value: Some(PASSWORD.into()) }],
        sites: vec![EnvironmentSite { name: "shop".into(), url: HOME.into(), version: None }],
        accounts: vec![account("tester-a", Some(SignInMethod::Form { form: LOGIN.into() })), account("tester-b", None)],
        ..Default::default()
    };
    let save = SaveRequestEnvironment { repository: Some(rig.root.clone()), session_id: None, environment };
    rig.fleet.save_request_environment(None, save).await.expect("kept");
}

fn signing(session: &SessionId, account: &str) -> AccountSignIn {
    AccountSignIn { environment: "staging".into(), account: account.into(), by_hand: false, session_id: Some(session.clone()) }
}

fn page(url: &str) -> BrowserAnswer {
    BrowserAnswer::Page { url: url.into(), title: "Shop".into(), snapshot: "- heading \"Shop\"".into(), truncated: false }
}

/// Bridge, standing in for a login page that takes the password: answers each act as the site
/// would, taking each ticket from Fleet. Answers what it saw: each act's profile, and each value taken.
async fn bridge(rig: &Rig, watching: &mut Subscription, until_signed: bool) -> (Vec<Option<String>>, Vec<String>) {
    let (mut profiles, mut taken) = (Vec::new(), Vec::new());
    let mut signed = false;
    loop {
        let next = tokio::time::timeout(Duration::from_secs(5), watching.next()).await;
        let Ok(Some(Next::Send(delivered))) = next else { break };
        let Event::BrowserRequest(request) = delivered.event else { continue };
        profiles.push(request.profile.clone());
        let answer = match &request.act {
            BrowserAct::Open { url } => page(url),
            BrowserAct::Evaluate { expression } => {
                let found = if signed || !expression.contains("found") { "\"\"" } else { "\"up\"" };
                let url = if signed { HOME } else { LOGIN };
                BrowserAnswer::Evaluated { url: url.into(), title: "Shop".into(), result: Some(found.into()), truncated: false }
            }
            BrowserAct::TypeSecret { ticket, .. } => {
                let value = rig.fleet.take_browser_secret(TakeBrowserSecret { ticket: ticket.clone() }).await.expect("taken").value;
                let again = rig.fleet.take_browser_secret(TakeBrowserSecret { ticket: ticket.clone() }).await;
                assert_eq!(again.expect_err("once").error().code, "fleet.browser_secret_gone");
                signed = value == PASSWORD;
                taken.push(value);
                page(LOGIN)
            }
            _ => page(if signed { HOME } else { LOGIN }),
        };
        let answered = AnswerBrowserRequest { request_id: request.request_id.clone(), answer: Some(answer), error: None };
        rig.fleet.answer_browser_request(answered).await.expect("held");
        if until_signed && signed && matches!(request.act, BrowserAct::Snapshot) {
            break;
        }
    }
    (profiles, taken)
}

async fn sign_ins(rig: &Rig, job: &SessionId) -> Vec<(String, AccountSignInBy, AccountSignInOutcome)> {
    let asked = GetAccountSignIns { session_id: Some(job.clone()) };
    let listed = rig.fleet.get_sign_ins(None, asked).await.expect("read").sign_ins;
    listed.into_iter().map(|one| (one.account, one.by, one.outcome)).collect()
}

fn refused(refusal: Refusal) -> (u16, String) {
    (refusal.status(), refusal.error().code.clone())
}

#[tokio::test]
async fn fleet_signs_an_account_in_its_profile_and_bridge_takes_the_password_once() {
    let (rig, _held) = rig_holding();
    keep_staging(&rig).await;
    let job = rig.start().await;
    let mut watching = rig.fleet.events().subscribe();
    let fleet = Arc::clone(&rig.fleet);
    let asked = signing(&job, "tester-a");
    let call = tokio::spawn(async move { fleet.sign_in_account(None, asked).await });

    let (profiles, taken) = bridge(&rig, &mut watching, true).await;
    let answer = call.await.unwrap().expect("signed in");
    assert_eq!(answer.standing, AccountSignInStanding::SignedIn, "{}", answer.said);
    assert!(!ipc::encode(&answer).unwrap().contains(PASSWORD), "the agent is answered no secret");
    assert_eq!(taken, [PASSWORD], "Bridge took the password by its ticket");
    assert!(!profiles.is_empty() && profiles.iter().all(|one| one.as_deref() == Some(answer.profile.as_str())), "{profiles:?}");
    assert!(answer.profile.ends_with("/staging/tester-a"), "{}", answer.profile);
    assert_eq!(sign_ins(&rig, &job).await, [("tester-a".to_string(), AccountSignInBy::Fleet, AccountSignInOutcome::SignedIn)]);

    // The Job's own acts now run in that profile too.
    let fleet = Arc::clone(&rig.fleet);
    let session = job.clone();
    let call = tokio::spawn(async move { fleet.drive_browser(None, Some(session), BrowserAct::Open { url: HOME.into() }).await });
    let (profiles, _) = bridge_once(&rig, &mut watching, HOME).await;
    call.await.unwrap().expect("opened");
    assert_eq!(profiles, Some(answer.profile));
}

/// Answer the next act with a page at `url`, and say which profile it ran in.
async fn bridge_once(rig: &Rig, watching: &mut Subscription, url: &str) -> (Option<String>, ()) {
    loop {
        let next = tokio::time::timeout(Duration::from_secs(5), watching.next()).await.expect("an act");
        let Some(Next::Send(delivered)) = next else { panic!("the stream ended") };
        let Event::BrowserRequest(request) = delivered.event else { continue };
        let answered = AnswerBrowserRequest { request_id: request.request_id.clone(), answer: Some(page(url)), error: None };
        rig.fleet.answer_browser_request(answered).await.expect("held");
        return (request.profile, ());
    }
}

async fn sign_in_asks(rig: &Rig, job: &SessionId) -> Vec<WaitingItem> {
    let items = rig.fleet.published_hosted(job.as_str()).await.expect("a session").waiting_for;
    items.into_iter().filter(|one| one.source == WaitingSource::AccountSignIn).collect()
}

#[tokio::test]
async fn an_account_fleet_cannot_sign_in_asks_the_person_once_and_his_answer_is_kept_and_told() {
    let (rig, _held) = rig_holding();
    keep_staging(&rig).await;
    let job = rig.start().await;
    let mut watching = rig.fleet.events().subscribe();
    let fleet = Arc::clone(&rig.fleet);
    let asked = signing(&job, "tester-b");
    let call = tokio::spawn(async move { fleet.sign_in_account(None, asked).await });
    bridge_once(&rig, &mut watching, HOME).await;
    let answer = call.await.unwrap().expect("asked");
    assert_eq!(answer.standing, AccountSignInStanding::Yours);

    let items = sign_in_asks(&rig, &job).await;
    let [item] = &items[..] else { panic!("one ask: {items:?}") };
    assert_eq!(item.text, "Sign tester-b in on staging?");
    let labels: Vec<&str> = item.options.iter().map(|one| one.label.as_str()).collect();
    assert_eq!(labels, ["Signed in", "Skip"]);

    let said = AnswerWaiting {
        session_id: job.clone(),
        item_id: item.id.clone(),
        choice: Some(0),
        text: None,
        mode: None,
        fixed: None,
        extras: Default::default(),
    };
    Arc::clone(&rig.fleet).answer_waiting(said.clone()).await.expect("answered");
    assert!(sign_in_asks(&rig, &job).await.is_empty(), "settled");
    assert!(Arc::clone(&rig.fleet).answer_waiting(said).await.is_err(), "a second answer finds it settled");
    eventually(|| async { rig.stand_in.process(0).sent.lock().unwrap().iter().any(|told| told.contains("signed tester-b in")) }).await;
    assert_eq!(
        sign_ins(&rig, &job).await,
        [
            ("tester-b".to_string(), AccountSignInBy::Person, AccountSignInOutcome::Asked),
            ("tester-b".to_string(), AccountSignInBy::Person, AccountSignInOutcome::SignedIn),
        ]
    );
}

#[tokio::test]
async fn an_agent_names_a_secret_only_for_a_signed_in_account_and_never_a_ticket() {
    let (rig, _held) = rig_holding();
    keep_staging(&rig).await;
    let job = rig.start().await;
    let _watching = rig.fleet.events().subscribe();
    let field = WalkTarget { role: "textbox".into(), name: Some("Password".into()), exact: None, within: None };
    let typed = |ticket: &str| BrowserAct::TypeSecret { target: field.clone(), ticket: ticket.into(), submit: true };

    let none_signed = rig.fleet.drive_browser(None, Some(job.clone()), typed("secret:password")).await.expect_err("no account");
    assert_eq!(refused(none_signed), (422, "fleet.browser_refused".to_string()));
    let both = rig.fleet.drive_browser(None, Some(job.clone()), typed("secret:both")).await.expect_err("text and secret");
    assert_eq!(refused(both), (422, "fleet.browser_refused".to_string()));
    let ticket = rig.fleet.drive_browser(None, Some(job.clone()), typed("ticket-0123")).await.expect_err("only Fleet names one");
    assert_eq!(refused(ticket), (422, "fleet.browser_refused".to_string()));
    let cookie = BrowserAct::SetCookie { url: HOME.into(), ticket: "ticket-0123".into() };
    let cookie = rig.fleet.drive_browser(None, Some(job.clone()), cookie).await.expect_err("only Fleet puts a cookie");
    assert_eq!(refused(cookie), (422, "fleet.browser_refused".to_string()));

    let unknown = rig.fleet.sign_in_account(None, signing(&job, "tester-z")).await.expect_err("no such account");
    assert_eq!(refused(unknown), (404, "fleet.sign_in_unknown".to_string()));
}
