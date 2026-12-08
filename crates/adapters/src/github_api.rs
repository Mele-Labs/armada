//! Fleet's calls to GitHub over HTTPS through one pooled client, in place of a
//! `gh` process for each. A `gh` call measured about 0.9 s: the process, a
//! keychain read for the token, a fresh TLS handshake, then GitHub. A call here
//! is GitHub's own time on a connection already open. `gh` stays for two
//! things: reading the token once, and `pr merge`.
//!
//! **One client for the whole Fleet**, cloned by `Arc`, so calls from every
//! blocking thread share its pool, and over HTTP/2 one connection.
//!
//! **The client is built on the first call, never by [`GitHubApi::new`]**:
//! `reqwest`'s blocking client panics if it is made on an async worker, and a
//! call is only ever made from a thread that may block (`spawn_blocking`), as
//! for [`HttpStore`](crate::HttpStore). Making a `GitHubApi` does no I/O, so it
//! can be made anywhere, and dropping it hands the client to a thread of its
//! own, because dropping one joins its runtime thread.
//!
//! **Only `github.com`.** A repository on any other host is
//! [`NotGitHub::Elsewhere`], so the caller routes the whole repository to the
//! `gh` adapter rather than mixing the two.

use std::fmt;
use std::io::Read;
use std::panic::Location;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use adapter_traits::{ListFailure, Secret};
use reqwest::blocking::{Client, Response};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE, LINK, LOCATION};
use reqwest::redirect::Policy;
use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::forge_address::{remote_of, ForgeAddress};
use crate::forge_tally::{self, Api, Outcome};

/// The one host this adapter answers for.
pub const GITHUB_HOST: &str = "github.com";
pub(crate) const API_BASE: &str = "https://api.github.com";
/// The REST version every call is pinned to, so a change at GitHub is opted into.
const API_VERSION: &str = "2022-11-28";

/// The waits a client is built with. **Set once, before the first client is made**, by
/// [`GitHubApi::timed`]; one never set holds the shipped values, which is what the CLI and a test get.
/// The settings `timeouts.forgeConnectSeconds` and its four neighbours say them, and carry the arguments.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Timings {
    pub(crate) connect: Duration,
    pub(crate) request: Duration,
    /// A download read as it arrives, a job's log, may run longer than a call to the API.
    pub(crate) download: Duration,
    /// The wait where GitHub named none, as a secondary limit's refusal may not; it doubles for each
    /// refusal that follows a hold, up to `unnamed_longest`. GitHub asks for at least a minute.
    pub(crate) unnamed: Duration,
    pub(crate) unnamed_longest: Duration,
}

impl Timings {
    pub(crate) const SHIPPED: Timings = Timings {
        connect: Duration::from_secs(10),
        request: Duration::from_secs(30),
        download: Duration::from_secs(120),
        unnamed: Duration::from_secs(180),
        unnamed_longest: Duration::from_secs(900),
    };

    pub(crate) fn chosen() -> Timings {
        TIMINGS.get().copied().unwrap_or(Timings::SHIPPED)
    }
}

static TIMINGS: OnceLock<Timings> = OnceLock::new();
/// How long one stream is read before it is cut and opened again: the blocking client has no timeout
/// for a silence, only for a whole request, and a reconnect costs one read of the pull request.
const STREAM_FOR: Duration = Duration::from_secs(600);
/// Enough idle HTTP/1.1 connections for Fleet's blocking pool; over HTTP/2 one is used.
const IDLE_PER_HOST: usize = 8;
const IDLE_FOR: Duration = Duration::from_secs(90);
/// The longest a refusal's own words are kept.
const SAID_AT_MOST: usize = 300;

/// A repository on `github.com`, which this adapter can answer for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubRepository {
    address: ForgeAddress,
}

/// Why a checkout is not this adapter's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotGitHub {
    /// It is on another forge: route the whole repository to the `gh` adapter.
    Elsewhere(ForgeAddress),
    /// It has no remote a forge address can be read from.
    NoRemote,
}

impl GitHubRepository {
    pub fn of(address: ForgeAddress) -> Result<GitHubRepository, NotGitHub> {
        if address.host() == GITHUB_HOST {
            Ok(GitHubRepository { address })
        } else {
            Err(NotGitHub::Elsewhere(address))
        }
    }

    /// The repository a checkout's `origin` names.
    pub fn of_checkout(root: &Path) -> Result<GitHubRepository, NotGitHub> {
        GitHubRepository::of(remote_of(root).ok_or(NotGitHub::NoRemote)?)
    }

    pub fn address(&self) -> &ForgeAddress {
        &self.address
    }

    /// `/repos/owner/name`, which every REST path about the repository starts with.
    pub fn path(&self) -> String {
        format!("/repos/{}", self.address.slug())
    }
}

/// The pages of a list as far as the caller let it be read, and whether more were left.
#[derive(Debug)]
pub struct Paged {
    pub pages: Vec<Answer>,
    /// **The list was cut**: the last page read named a next one, and the cap stopped there.
    pub cut: bool,
}

/// One answer below 400: its status and its body, to decode.
#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
    next: Option<String>,
}

impl Answer {
    pub fn decode<T: DeserializeOwned>(&self, expected: &'static str) -> Result<T, ApiFailure> {
        ipc::decode(expected, &self.body).map_err(|why| ApiFailure::Malformed(why.to_string()))
    }
}

/// What GitHub said about its rate limit on a 403 or 429. No call sleeps or retries here:
/// the client holds every call for the wait it reads from this (`hold_for`), and a held call fails at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RateLimit {
    /// Calls left in the window: `x-ratelimit-remaining`.
    pub remaining: Option<u64>,
    /// When the window resets, in seconds since the epoch: `x-ratelimit-reset`.
    pub reset_at: Option<u64>,
    /// Seconds to wait, for a secondary limit: `retry-after`.
    pub retry_after: Option<u64>,
}

/// Why a call did not answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiFailure {
    /// `gh` would not give a token.
    NoToken(String),
    /// Nothing answered: no network, a timeout.
    Unreachable(String),
    /// GitHub answered 400 or above. `limit` is read on a 403 or a 429.
    Refused { status: u16, said: String, limit: Option<RateLimit> },
    /// A GraphQL answer carried `errors`, whatever its status: their messages.
    GraphQl(Vec<String>),
    /// A body that could not be read, or written.
    Malformed(String),
    /// Not asked: GitHub refused for its rate limit, and every call waits out the hold.
    HeldBack { seconds: u64 },
    /// A GraphQL answer named the rate limit, as `errors` beside a 200. `seconds` is the hold it
    /// started, which is the wait it named no time for.
    RateLimited { said: Vec<String>, seconds: u64 },
}

impl fmt::Display for ApiFailure {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiFailure::NoToken(why) => write!(out, "No GitHub token: {why}"),
            ApiFailure::Unreachable(why) => write!(out, "GitHub did not answer: {why}"),
            ApiFailure::Refused { status, said, limit } => {
                write!(out, "GitHub answered {status}: {said}")?;
                match limit {
                    Some(RateLimit { retry_after: Some(seconds), .. }) => write!(out, " (retry after {seconds} s)"),
                    Some(RateLimit { remaining: Some(0), reset_at: Some(at), .. }) => {
                        write!(out, " (rate limit spent until {at})")
                    }
                    _ => Ok(()),
                }
            }
            ApiFailure::GraphQl(messages) => write!(out, "GitHub refused the query: {}", messages.join("; ")),
            ApiFailure::Malformed(why) => write!(out, "{why}"),
            ApiFailure::HeldBack { seconds } => {
                write!(out, "Not asked: GitHub is rate-limiting us, held for {seconds} s more")
            }
            ApiFailure::RateLimited { said, seconds } => {
                write!(out, "GitHub is rate-limiting us, held for {seconds} s: {}", said.join("; "))
            }
        }
    }
}

impl ApiFailure {
    /// What happened and what to do about it, for a person reading a panel.
    pub fn to_act_on(&self) -> String {
        match self {
            ApiFailure::NoToken(_) => {
                "GitHub has no token for this machine. Run `gh auth login`, then open it again.".to_string()
            }
            ApiFailure::Unreachable(_) => {
                "GitHub did not answer. Check the network, then open it again.".to_string()
            }
            ApiFailure::Refused { limit: Some(RateLimit { retry_after: Some(seconds), .. }), .. } => {
                format!("GitHub's rate limit is spent. Open it again in {seconds} seconds.")
            }
            ApiFailure::Refused { limit: Some(RateLimit { remaining: Some(0), reset_at: Some(at), .. }), .. } => {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |since| since.as_secs());
                let minutes = at.saturating_sub(now).div_ceil(60);
                format!("GitHub's rate limit is spent for about {minutes} minutes. Open it again after that.")
            }
            ApiFailure::Refused { status: 401 | 403, said, .. } => format!(
                "GitHub refused the token gh signed in with ({said}). Sign in again with `gh auth refresh -s repo`, \
                 authorize it for the organization's SSO, then open it again."
            ),
            ApiFailure::Refused { status, said, .. } => {
                format!("GitHub answered {status} ({said}). Open it again in a minute.")
            }
            ApiFailure::GraphQl(messages) => {
                format!("GitHub would not read it: {}. Open it again; if it stays, check the token's access.", messages.join("; "))
            }
            ApiFailure::Malformed(_) => {
                "GitHub's answer could not be read. Open it again; if it stays, update Armada.".to_string()
            }
            ApiFailure::HeldBack { seconds } | ApiFailure::RateLimited { seconds, .. } => {
                format!("GitHub is rate-limiting us. Open it again in {} minutes.", seconds.div_ceil(60))
            }
        }
    }

    /// Why a review list was not read: the rate limit with the time GitHub gave, else the plain reason.
    pub(crate) fn listed(&self) -> ListFailure {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |it| it.as_secs());
        match self {
            ApiFailure::NoToken(_) => ListFailure::NoToken(NO_TOKEN_SAID.to_string()),
            ApiFailure::Unreachable(_) => ListFailure::Unreachable(UNREACHABLE_SAID.to_string()),
            ApiFailure::HeldBack { seconds } | ApiFailure::RateLimited { seconds, .. } => {
                ListFailure::RateLimited { until: Some(now + seconds), said: LIMITED_SAID.to_string() }
            }
            ApiFailure::Refused { status, said, limit } if limits(*status, said, *limit) => ListFailure::RateLimited {
                until: match limit {
                    Some(RateLimit { retry_after: Some(seconds), .. }) => Some(now + seconds),
                    Some(RateLimit { remaining: Some(0), reset_at: Some(at), .. }) => Some(*at),
                    _ => None,
                },
                said: LIMITED_SAID.to_string(),
            },
            other => ListFailure::Other(other.to_act_on()),
        }
    }
}

/// What a person reads for each way a review list was not read.
pub(crate) const LIMITED_SAID: &str = "GitHub is rate-limiting us";
pub(crate) const NO_TOKEN_SAID: &str = "GitHub has no token for this machine. Run `gh auth login`, then open Reviews again.";
pub(crate) const UNREACHABLE_SAID: &str = "GitHub did not answer. Check the network, then open Reviews again.";

fn names_the_limit(said: &str) -> bool {
    said.to_ascii_lowercase().contains("rate limit")
}

/// Whether a refusal is the rate limit: a 429, a 403 that names a wait or an empty window, or any
/// refusal whose words name it.
fn limits(status: u16, said: &str, limit: Option<RateLimit>) -> bool {
    status == 429 || limit.is_some_and(|it| it.retry_after.is_some() || it.remaining == Some(0)) || names_the_limit(said)
}

type ReadToken = dyn Fn() -> Result<Secret<String>, ApiFailure> + Send + Sync;

/// GitHub's API, through one client every clone shares.
#[derive(Clone)]
pub struct GitHubApi {
    inner: Arc<Inner>,
}

struct Inner {
    base: String,
    client: OnceLock<Client>,
    /// Read once, and again only on a 401.
    token: Mutex<Option<Secret<String>>>,
    /// Until when every call is held after a rate-limit refusal.
    hold: Mutex<Hold>,
    read_token: Box<ReadToken>,
    timings: Timings,
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Some(client) = self.client.take() {
            // Dropping a client joins its runtime thread, which must not block an async worker.
            std::thread::spawn(move || drop(client));
        }
    }
}

impl Default for GitHubApi {
    fn default() -> GitHubApi {
        GitHubApi::new()
    }
}

impl GitHubApi {
    /// `api.github.com`, with the token `gh` holds for `github.com`. No I/O until the first call.
    pub fn new() -> GitHubApi {
        GitHubApi::against(API_BASE, || token_from_gh(GITHUB_HOST))
    }

    /// Hold the forge client to these waits. **Only the first call counts, and only before the first
    /// client is made**: the client is built once, on its first call, with its timeouts in it, so
    /// Fleet says them as it starts and a change reaches the next start. `unnamed` is the hold after a
    /// rate limit refusal that names none, doubled for each refusal that follows, up to `unnamed_longest`.
    pub fn timed(connect: Duration, request: Duration, download: Duration, unnamed: Duration, unnamed_longest: Duration) {
        let _ = TIMINGS.set(Timings { connect, request, download, unnamed, unnamed_longest });
    }

    /// The one client for the whole process, so every reader of the forge shares its connections.
    /// Made on first use, like any other, and never dropped.
    pub fn shared() -> GitHubApi {
        static SHARED: OnceLock<GitHubApi> = OnceLock::new();
        SHARED.get_or_init(GitHubApi::new).clone()
    }

    /// Another address and token source: a socket on this machine in the tests.
    pub(crate) fn against(
        base: &str,
        read_token: impl Fn() -> Result<Secret<String>, ApiFailure> + Send + Sync + 'static,
    ) -> GitHubApi {
        GitHubApi {
            inner: Arc::new(Inner {
                base: base.trim_end_matches('/').to_string(),
                client: OnceLock::new(),
                token: Mutex::new(None),
                hold: Mutex::new(Hold::default()),
                read_token: Box::new(read_token),
                timings: Timings::chosen(),
            }),
        }
    }

    #[track_caller]
    pub fn get(&self, path: &str) -> Result<Answer, ApiFailure> {
        self.counted(Location::caller(), Api::Rest, self.call(Method::GET, &self.url(path), None))
    }

    /// `path` asked for in another media type, as a diff is: `application/vnd.github.v3.diff`.
    #[track_caller]
    pub fn get_as(&self, path: &str, accept: &'static str) -> Result<Answer, ApiFailure> {
        let answer = apart(|| answer_of(self.respond(&Method::GET, &self.url(path), None, Some(accept))?));
        self.counted(Location::caller(), Api::Rest, answer)
    }

    /// Where `path` sends the caller on, as a log's download is: the `Location` of its redirect,
    /// which is not followed. The redirect is the API's own and carries the token; what it points
    /// at, a short-lived address on GitHub's storage, is read with [`GitHubApi::download`].
    #[track_caller]
    pub fn get_redirect_target(&self, path: &str) -> Result<String, ApiFailure> {
        self.counted(Location::caller(), Api::Rest, self.redirect_target(path))
    }

    fn redirect_target(&self, path: &str) -> Result<String, ApiFailure> {
        let response = apart(|| self.respond(&Method::GET, &self.url(path), None, None))?;
        if !response.status().is_redirection() {
            answer_of(response)?;
            return Err(ApiFailure::Malformed("GitHub named nowhere else to read it.".to_string()));
        }
        let target = response.headers().get(LOCATION).and_then(|it| it.to_str().ok());
        match target {
            Some(target) if target.starts_with("https://") || target.starts_with("http://") => Ok(target.to_string()),
            _ => Err(ApiFailure::Malformed("GitHub redirected to an address that cannot be read.".to_string())),
        }
    }

    /// `url` read as it arrives, **with no `Authorization` header**: the address of a download
    /// carries its own permission, and the token is not GitHub's storage's to hold. A redirect
    /// from it is not followed.
    pub fn download(&self, url: &str) -> Result<Box<dyn Read + Send>, ApiFailure> {
        let response = apart(|| {
            self.client()?
                .get(url)
                .header(ACCEPT, "*/*")
                .timeout(self.inner.timings.download)
                .send()
                .map_err(|why| ApiFailure::Unreachable(why.without_url().to_string()))
        })?;
        let status = response.status().as_u16();
        if status >= 300 {
            return Err(ApiFailure::Refused { status, said: String::new(), limit: None });
        }
        Ok(Box::new(response))
    }

    /// A server-sent stream opened at `url`, read as it arrives. **Only an address inside the API's
    /// own**: the stream carries the token, and an address a reply named could be anywhere. Not
    /// counted as a call, and it ends after [`STREAM_FOR`] whatever it is saying, so a connection that
    /// went silent without closing holds a thread for that long and no longer.
    pub(crate) fn stream_from(&self, url: &str) -> Result<Response, ApiFailure> {
        if !url.starts_with(&format!("{}/", self.inner.base)) {
            return Err(ApiFailure::Malformed("GitHub named a stream outside its own address.".to_string()));
        }
        if let Some(seconds) = self.held_for() {
            return Err(ApiFailure::HeldBack { seconds });
        }
        let opened = apart(|| {
            let client = self.client()?;
            let mut response = None;
            for fresh in [false, true] {
                let sent = client
                    .get(url)
                    .header(AUTHORIZATION, self.bearer(fresh)?)
                    .header(ACCEPT, "text/event-stream")
                    .timeout(STREAM_FOR)
                    .send()
                    .map_err(|why| ApiFailure::Unreachable(why.without_url().to_string()))?;
                let unauthorized = sent.status().as_u16() == 401;
                response = Some(sent);
                if !unauthorized {
                    break;
                }
            }
            response.ok_or_else(|| ApiFailure::Unreachable("The stream was not asked for.".to_string()))
        })?;
        match opened.status().as_u16() {
            ..=399 => Ok(opened),
            _ => answer_of(opened).and(Err(ApiFailure::Malformed("The stream refused with no failure.".to_string()))),
        }
    }

    /// The pages of a list, following `Link: rel="next"`, at most `most_pages` of them; a list
    /// with more says it was [`cut`](Paged::cut). A next link off this API's address is not
    /// followed: it would carry the token there.
    #[track_caller]
    pub fn get_paged(&self, path: &str, most_pages: usize) -> Result<Paged, ApiFailure> {
        let at = Location::caller();
        let within = format!("{}/", self.inner.base);
        let mut url = self.url(path);
        let mut pages = Vec::new();
        while pages.len() < most_pages {
            let page = self.counted(at, Api::Rest, self.call(Method::GET, &url, None))?;
            let next = page.next.clone().filter(|next| next.starts_with(&within));
            pages.push(page);
            match next {
                Some(_) if pages.len() == most_pages => return Ok(Paged { pages, cut: true }),
                Some(next) => url = next,
                None => break,
            }
        }
        Ok(Paged { pages, cut: false })
    }

    /// `POST /graphql`, returning `data`. An answer carrying `errors` is
    /// [`ApiFailure::GraphQl`], since GitHub sends them with a 200.
    #[track_caller]
    pub fn graphql<T: DeserializeOwned, V: Serialize>(&self, query: &str, variables: &V) -> Result<T, ApiFailure> {
        self.counted(Location::caller(), Api::GraphQl, self.graphql_read(query, variables))
    }

    fn graphql_read<T: DeserializeOwned, V: Serialize>(&self, query: &str, variables: &V) -> Result<T, ApiFailure> {
        let answer = self.call(Method::POST, &self.url("/graphql"), Some(&encoded(&GraphQlRequest { query, variables })?))?;
        // Errors first: `data` beside them may hold nulls `T` cannot be read from.
        let errors: GraphQlErrors = answer.decode("a GraphQL answer")?;
        if let Some(errors) = errors.errors.filter(|errors| !errors.is_empty()) {
            return Err(ApiFailure::GraphQl(errors.into_iter().map(|error| error.message).collect()));
        }
        let reply: GraphQlData<T> = answer.decode("a GraphQL answer")?;
        reply.data.ok_or_else(|| ApiFailure::Malformed("A GraphQL answer carried no data.".to_string()))
    }

    #[track_caller]
    pub fn post<B: Serialize>(&self, path: &str, body: &B) -> Result<Answer, ApiFailure> {
        let at = Location::caller();
        self.counted(at, Api::Rest, self.call(Method::POST, &self.url(path), Some(&encoded(body)?)))
    }

    #[track_caller]
    pub fn patch<B: Serialize>(&self, path: &str, body: &B) -> Result<Answer, ApiFailure> {
        let at = Location::caller();
        self.counted(at, Api::Rest, self.call(Method::PATCH, &self.url(path), Some(&encoded(body)?)))
    }

    #[track_caller]
    pub fn put<B: Serialize>(&self, path: &str, body: &B) -> Result<Answer, ApiFailure> {
        let at = Location::caller();
        self.counted(at, Api::Rest, self.call(Method::PUT, &self.url(path), Some(&encoded(body)?)))
    }

    #[track_caller]
    pub fn delete(&self, path: &str) -> Result<Answer, ApiFailure> {
        self.counted(Location::caller(), Api::Rest, self.call(Method::DELETE, &self.url(path), None))
    }

    /// A `DELETE` that names what to remove in its body, as removing a label or a reviewer does.
    #[track_caller]
    pub fn delete_with<B: Serialize>(&self, path: &str, body: &B) -> Result<Answer, ApiFailure> {
        let at = Location::caller();
        self.counted(at, Api::Rest, self.call(Method::DELETE, &self.url(path), Some(&encoded(body)?)))
    }

    fn url(&self, path: &str) -> String {
        format!("{}/{}", self.inner.base, path.trim_start_matches('/'))
    }

    /// The call, and on a 401 the token read again and the call made once more.
    fn call(&self, method: Method, url: &str, body: Option<&[u8]>) -> Result<Answer, ApiFailure> {
        apart(|| answer_of(self.respond(&method, url, body, None)?))
    }

    /// The response itself, for a caller that reads more of it than its body.
    fn respond(
        &self,
        method: &Method,
        url: &str,
        body: Option<&[u8]>,
        accept: Option<&'static str>,
    ) -> Result<Response, ApiFailure> {
        if let Some(seconds) = self.held_for() {
            return Err(ApiFailure::HeldBack { seconds });
        }
        let client = self.client()?;
        let first = self.send(client, method, url, body, accept, false)?;
        if first.status().as_u16() != 401 {
            return Ok(first);
        }
        drop(first);
        self.send(client, method, url, body, accept, true)
    }

    fn send(
        &self,
        client: &Client,
        method: &Method,
        url: &str,
        body: Option<&[u8]>,
        accept: Option<&'static str>,
        fresh_token: bool,
    ) -> Result<Response, ApiFailure> {
        let mut request = client.request(method.clone(), url).header(AUTHORIZATION, self.bearer(fresh_token)?);
        if let Some(accept) = accept {
            request = request.header(ACCEPT, accept);
        }
        if let Some(body) = body {
            request = request.header(CONTENT_TYPE, "application/json").body(body.to_vec());
        }
        // The URL is left off: it says nothing a person can act on.
        request.send().map_err(|why| ApiFailure::Unreachable(why.without_url().to_string()))
    }

    /// The token as a sensitive header, read from `gh` the first time and when `fresh`.
    /// The lock is held over the read, so threads arriving together run `gh` once.
    fn bearer(&self, fresh: bool) -> Result<HeaderValue, ApiFailure> {
        let mut held = self.inner.token.lock().unwrap_or_else(PoisonError::into_inner);
        let token = match held.take() {
            Some(token) if !fresh => token,
            _ => (self.inner.read_token)()?,
        };
        let header = HeaderValue::from_str(&format!("Bearer {}", token.expose()));
        *held = Some(token);
        let mut header = header.map_err(|_| ApiFailure::NoToken("gh gave a token no header can carry.".to_string()))?;
        header.set_sensitive(true);
        Ok(header)
    }

    /// Seconds left of a hold, where one is on.
    fn held_for(&self) -> Option<u64> {
        let hold = self.inner.hold.lock().unwrap_or_else(PoisonError::into_inner);
        let left = hold.until?.checked_duration_since(std::time::Instant::now())?;
        Some(left.as_secs().max(1))
    }

    /// `answer`, counted as one call from `at`, and a rate-limit refusal turned into a hold every call
    /// of this client waits out. **Rate-limited** is a 429, a 403 that names a wait or an empty
    /// window, or any refusal whose words name the rate limit: a secondary limit's 403 may carry no
    /// headers, and GraphQL's comes as an error beside a 200.
    fn counted<T>(&self, at: &'static Location<'static>, api: Api, answer: Result<T, ApiFailure>) -> Result<T, ApiFailure> {
        match &answer {
            Ok(_) => {
                self.inner.hold.lock().unwrap_or_else(PoisonError::into_inner).streak = 0;
                forge_tally::counted(at, api, Outcome::Answered, None);
            }
            Err(ApiFailure::NoToken(_) | ApiFailure::HeldBack { .. }) => {}
            Err(ApiFailure::Refused { status, said, limit }) if limits(*status, said, *limit) => {
                self.held(*limit);
                forge_tally::counted(at, api, Outcome::RateLimited, Some((said.clone(), *limit)));
            }
            Err(ApiFailure::GraphQl(messages)) if messages.iter().any(|it| names_the_limit(it)) => {
                self.held(None);
                forge_tally::counted(at, api, Outcome::RateLimited, Some((messages.join("; "), None)));
                // Said as the limit it is, with the wait: not as a query GitHub would not read.
                let seconds = self.held_for().unwrap_or(1);
                return Err(ApiFailure::RateLimited { said: messages.clone(), seconds });
            }
            Err(failure) => forge_tally::counted(at, api, Outcome::Failed, Some((failure.to_string(), None))),
        }
        answer
    }

    /// Every call held for as long as GitHub said, or a few minutes where it named no time.
    fn held(&self, limit: Option<RateLimit>) {
        let now = std::time::Instant::now();
        let epoch = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |it| it.as_secs());
        let mut hold = self.inner.hold.lock().unwrap_or_else(PoisonError::into_inner);
        // A refusal soon after a hold ended means the hold was too short: the next one doubles.
        let again = hold.until.is_some_and(|until| now < until + AGAIN_WITHIN);
        let streak = if again { hold.streak.saturating_add(1) } else { 0 };
        let until = now + hold_for(limit, streak, epoch, jitter_seed(), &self.inner.timings);
        hold.until = Some(hold.until.map_or(until, |was| was.max(until)));
        hold.streak = streak;
    }

    /// The one client, built by the first call on whichever blocking thread makes it.
    /// Two threads racing both build one; the loser's is dropped on its own blocking thread.
    fn client(&self) -> Result<&Client, ApiFailure> {
        if let Some(client) = self.inner.client.get() {
            return Ok(client);
        }
        let client = built(&self.inner.base, &self.inner.timings)?;
        Ok(self.inner.client.get_or_init(|| client))
    }
}

/// `work` on a thread of its own. **The blocking client panics waiting on a runtime's task**, and
/// Fleet asks the forge from its handlers' tasks as well as from blocking threads; a thread per
/// call costs microseconds beside the network, and the connections stay the shared client's.
fn apart<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| scope.spawn(work).join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
}

/// **A redirect is followed only within the API's own origin**, a renamed repository's. One that
/// leaves it, a log's download, is handed back as the answer, so the caller chooses what, if
/// anything, goes with it: the client's redirect handling would carry the token.
fn built(base: &str, timings: &Timings) -> Result<Client, ApiFailure> {
    let within = reqwest::Url::parse(base).ok().map(|it| it.origin());
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("application/vnd.github+json"));
    headers.insert("x-github-api-version", HeaderValue::from_static(API_VERSION));
    Client::builder()
        .user_agent("armada")
        .default_headers(headers)
        .connect_timeout(timings.connect)
        .timeout(timings.request)
        .pool_max_idle_per_host(IDLE_PER_HOST)
        .pool_idle_timeout(IDLE_FOR)
        .redirect(Policy::custom(move |attempt| match &within {
            Some(within) if attempt.url().origin() == *within && attempt.previous().len() < 10 => attempt.follow(),
            _ => attempt.stop(),
        }))
        .build()
        .map_err(|why| ApiFailure::Unreachable(format!("The GitHub client could not be made: {why}")))
}

#[derive(Serialize)]
struct GraphQlRequest<'a, V> {
    query: &'a str,
    variables: &'a V,
}

#[derive(Deserialize)]
struct GraphQlData<T> {
    data: Option<T>,
}

#[derive(Deserialize)]
struct GraphQlErrors {
    errors: Option<Vec<GraphQlError>>,
}

#[derive(Deserialize)]
struct GraphQlError {
    message: String,
}

/// A hold after a rate-limit refusal: until when, and how many refusals came back to back.
#[derive(Debug, Default)]
struct Hold {
    until: Option<std::time::Instant>,
    streak: u32,
}

/// No hold longer than this, whatever a header says.
const LONGEST_HOLD: Duration = Duration::from_secs(3600);
/// A refusal this soon after a hold ended counts as the same spell.
const AGAIN_WITHIN: Duration = Duration::from_secs(600);

/// How long to hold: `retry-after`, else a spent window's reset, else `unnamed`'s first wait doubled per
/// `streak`, up to its longest. **Jitter of up to a quarter, at most a minute, is added**, so the callers a hold released
/// do not all ask in the same second. `now` is seconds since the epoch, for the reset.
pub(crate) fn hold_for(limit: Option<RateLimit>, streak: u32, now: u64, seed: u64, timings: &Timings) -> Duration {
    let named = match limit {
        Some(RateLimit { retry_after: Some(seconds), .. }) => Some(Duration::from_secs(seconds)),
        Some(RateLimit { remaining: Some(0), reset_at: Some(at), .. }) => Some(Duration::from_secs(at.saturating_sub(now))),
        _ => None,
    };
    let base = named
        .unwrap_or_else(|| (timings.unnamed * 2u32.saturating_pow(streak.min(8))).min(timings.unnamed_longest))
        .clamp(Duration::from_secs(1), LONGEST_HOLD);
    let spread = (base.as_secs() / 4).min(60);
    base + Duration::from_secs(seed % (spread + 1))
}

/// A number that differs from call to call, for jitter: the clock's nanoseconds.
fn jitter_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |it| u64::from(it.subsec_nanos()))
}

/// GitHub's own words on a refusal: `{"message": ..., "errors": [{"message": ...}]}`. A 422's
/// message is only "Validation Failed"; what was wrong is in the errors.
#[derive(Deserialize)]
struct Refusal {
    message: Option<String>,
    errors: Option<Vec<Detail>>,
}

#[derive(Deserialize)]
struct Detail {
    message: Option<String>,
}

/// A request body, through `ipc`'s encoder: this crate parses no JSON by hand.
fn encoded<B: Serialize>(body: &B) -> Result<Vec<u8>, ApiFailure> {
    ipc::encode(body).map(String::into_bytes).map_err(|why| ApiFailure::Malformed(why.to_string()))
}

fn answer_of(response: Response) -> Result<Answer, ApiFailure> {
    let status = response.status().as_u16();
    let header = |name: &str| response.headers().get(name).and_then(|it| it.to_str().ok()).map(str::trim);
    if let (Some(resource), Some(Ok(remaining))) =
        (header("x-ratelimit-resource"), header("x-ratelimit-remaining").map(str::parse::<u64>))
    {
        forge_tally::left(resource, remaining);
    }
    let next = response.headers().get(LINK).and_then(|link| link.to_str().ok()).and_then(next_link);
    let limit = matches!(status, 403 | 429).then(|| rate_limit_of(response.headers()));
    let body = response
        .bytes()
        .map_err(|why| ApiFailure::Unreachable(why.without_url().to_string()))?
        .to_vec();
    if status >= 400 {
        return Err(ApiFailure::Refused { status, said: said_in(&body), limit });
    }
    Ok(Answer { status, body, next })
}

fn said_in(body: &[u8]) -> String {
    let said = match ipc::decode::<Refusal>("a refusal", body) {
        Ok(Refusal { message: Some(message), errors }) => {
            let details: Vec<String> = errors.into_iter().flatten().filter_map(|it| it.message).collect();
            match details.is_empty() {
                true => message,
                false => format!("{message}: {}", details.join("; ")),
            }
        }
        _ => String::from_utf8_lossy(body).into_owned(),
    };
    said.chars().take(SAID_AT_MOST).collect()
}

fn rate_limit_of(headers: &HeaderMap) -> RateLimit {
    let number = |name: &str| headers.get(name)?.to_str().ok()?.trim().parse().ok();
    RateLimit {
        remaining: number("x-ratelimit-remaining"),
        reset_at: number("x-ratelimit-reset"),
        retry_after: number("retry-after"),
    }
}

/// The `rel="next"` target in a `Link` header:
/// `<https://api.github.com/...?page=2>; rel="next", <...>; rel="last"`.
pub(crate) fn next_link(link: &str) -> Option<String> {
    link.split(',').find_map(|part| {
        let (target, parameters) = part.split_once(';')?;
        let next = parameters.split(';').any(|parameter| {
            parameter
                .trim()
                .strip_prefix("rel=")
                .is_some_and(|rel| rel.trim_matches('"').split_whitespace().any(|one| one == "next"))
        });
        next.then(|| target.trim().trim_start_matches('<').trim_end_matches('>').to_string())
    })
}

/// The token `gh` holds for `host`, read at utility priority like Fleet's other reads.
fn token_from_gh(host: &str) -> Result<Secret<String>, ApiFailure> {
    token_read(&["auth", "token", "--hostname", host])
}

/// The token `gh` holds for `login` on GitHub, for a store's enrol to read once. A refusal says `gh`
/// is not signed in as `login`, and never carries the token.
pub fn forge_token_as(login: &str) -> Result<Secret<String>, String> {
    token_from_gh_as(GITHUB_HOST, login).map_err(|why| format!("gh is not signed in to GitHub as {login}: {why}"))
}

/// The token `gh` holds for `login` on `host`, whichever account is active: `gh` can hold several.
pub(crate) fn token_from_gh_as(host: &str, login: &str) -> Result<Secret<String>, ApiFailure> {
    token_read(&["auth", "token", "--hostname", host, "--user", login])
}

fn token_read(args: &[&str]) -> Result<Secret<String>, ApiFailure> {
    let run = crate::background::command("gh")
        .args(args)
        .output()
        .map_err(|why| ApiFailure::NoToken(format!("gh could not be started: {why}")))?;
    if !run.status.success() {
        return Err(ApiFailure::NoToken(String::from_utf8_lossy(&run.stderr).trim().to_string()));
    }
    match String::from_utf8(run.stdout) {
        Ok(token) if !token.trim().is_empty() => Ok(Secret::new(token.trim().to_string())),
        _ => Err(ApiFailure::NoToken("gh printed no token.".to_string())),
    }
}
