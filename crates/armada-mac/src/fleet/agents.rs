//! Fleet's local agent setup calls. The Settings view runs these off the UI thread.

use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::process::Command;
use std::time::Duration;

use http_body_util::{BodyExt as _, Full};
use hyper::body::Bytes;
use hyper::{Method, Request, StatusCode};
use hyper_util::rt::TokioIo;
use ipc::{AgentSignIn, HarnessSetup, HarnessSetups, HarnessSignedIn, InstallHarness, ModelChoices, ProtocolId, SignInHarness};
use serde::Deserialize;
use tokio::net::TcpStream;

use crate::{prefs, words};

const SETUP: &str = "/harness/setup";
const MODELS: &str = "/models";
const ACCOUNT_SIGN_IN: &str = "/agent/sign_in";

#[derive(Clone, Copy)]
pub enum Action {
    Install,
    SignIn,
    SignInAccount,
}

impl Action {
    pub fn run(self, harness: String) -> Result<(), String> {
        let (route, body) = match self {
            Self::Install => ("/harness/install", ipc::encode(&InstallHarness { harness })),
            Self::SignIn => ("/harness/sign_in", ipc::encode(&SignInHarness { harness, proxy: None })),
            Self::SignInAccount => return local(|port| async move {
                request::<AgentSignIn>(port, Method::POST, ACCOUNT_SIGN_IN, String::new()).await.map(drop)
            }),
        };
        let body = body.map_err(|why| why.to_string())?;
        local(|port| async move { request::<HarnessSetup>(port, Method::POST, route, body).await.map(drop) })
    }
}

pub fn setups() -> Result<Vec<HarnessSetup>, String> {
    local(|port| async move {
        let mut setups = request::<HarnessSetups>(port, Method::GET, SETUP, String::new()).await?.harnesses;
        if let Ok(models) = request::<ModelChoices>(port, Method::GET, MODELS, String::new()).await {
            if let Some(account_agent) = models.runs_on.into_iter().find(|agent| uses_account_sign_in(&agent.name)) {
                let sign_in = if account_agent.installed {
                    request::<AgentSignIn>(port, Method::GET, ACCOUNT_SIGN_IN, String::new()).await.ok()
                } else {
                    None
                };
                setups.insert(0, HarnessSetup {
                    harness: account_agent.name,
                    installed: account_agent.installed,
                    signing_in: sign_in.as_ref().is_some_and(|state| state.signing_in),
                    signed_in: sign_in.filter(|state| state.signed_out_since.is_none()).map(|_| HarnessSignedIn::Account),
                    ..HarnessSetup::default()
                });
            }
        }
        Ok(setups)
    })
}

pub fn uses_account_sign_in(name: &str) -> bool {
    name.eq_ignore_ascii_case(&prefs::get().agents.account_harness)
}

#[derive(Deserialize)]
struct RuntimeFile {
    protocol_id: ProtocolId,
    pid: u32,
    started_at: String,
    port: u16,
}

fn local<Answer, Read>(read: impl FnOnce(u16) -> Read) -> Result<Answer, String>
where
    Read: Future<Output = Result<Answer, String>>,
{
    let unavailable = || words::get("agents.fleet_unavailable").to_string();
    let path = super::support_dir().ok_or_else(unavailable)?.join("fleet.json");
    let bytes = std::fs::read(path).map_err(|_| unavailable())?;
    let fleet: RuntimeFile = ipc::decode("Fleet runtime", &bytes).map_err(|_| unavailable())?;
    if fleet.protocol_id != ProtocolId::current() {
        return Err(words::get("agents.protocol_mismatch").to_string());
    }
    let process = Command::new("/bin/ps")
        .args(["-o", "lstart=", "-p", &fleet.pid.to_string()])
        .output()
        .map_err(|_| unavailable())?;
    if !process.status.success() || String::from_utf8_lossy(&process.stdout).trim() != fleet.started_at {
        return Err(unavailable());
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .map_err(|why| why.to_string())?;
    runtime.block_on(async {
        let duration = Duration::from_secs(prefs::get().agents.request_timeout_seconds.max(1));
        tokio::time::timeout(duration, read(fleet.port)).await.map_err(|_| unavailable())?
    })
}

async fn request<Answer: serde::de::DeserializeOwned>(
    port: u16,
    method: Method,
    route: &'static str,
    body: String,
) -> Result<Answer, String> {
    let (status, bytes) = response(port, method, route, body).await?;
    decode_answer(route, status, &bytes)
}

pub(crate) async fn response(
    port: u16,
    method: Method,
    route: &'static str,
    body: String,
) -> Result<(StatusCode, Bytes), String> {
    let socket = TcpStream::connect(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
        .await
        .map_err(|why| why.to_string())?;
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(socket))
        .await
        .map_err(|why| why.to_string())?;
    tokio::spawn(connection);
    let request = Request::builder()
        .method(method)
        .uri(route)
        .header("host", format!("127.0.0.1:{port}"))
        .header("x-armada-caller", "bridge")
        .header("content-type", "application/json")
        .body(Full::new(Bytes::from(body)))
        .map_err(|why| why.to_string())?;
    let response = sender.send_request(request).await.map_err(|why| why.to_string())?;
    let status = response.status();
    let bytes = response.into_body().collect().await.map_err(|why| why.to_string())?.to_bytes();
    Ok((status, bytes))
}

fn decode_answer<Answer: serde::de::DeserializeOwned>(
    route: &'static str,
    status: StatusCode,
    bytes: &[u8],
) -> Result<Answer, String> {
    if status.is_success() {
        return ipc::decode(route, bytes).map_err(|why| why.to_string());
    }
    Err(ipc::decode::<ipc::WireError>(route, bytes)
        .map(|error| error.message)
        .unwrap_or_else(|_| format!("{} ({status})", words::get("agents.request_failed"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agents_show_fleets_refusal_on_a_failed_install() {
        let refusal = ipc::WireError::raised(
            "fleet.harness_not_installable",
            "An installer is required",
            ipc::RunId::carried("run"),
        );
        let body = ipc::encode(&refusal).expect("Fleet's refusal encodes");
        let answer = decode_answer::<HarnessSetup>(
            "/harness/install",
            StatusCode::UNPROCESSABLE_ENTITY,
            body.as_bytes(),
        );
        assert_eq!(answer, Err("An installer is required".to_string()));
    }
}
