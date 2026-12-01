//! Deploying a project's store against a Cloudflare double: the tunnel's sign-in is tried first, a
//! refusal of every sign-in asks for a pasted token and changes nothing, a pasted token is kept once
//! it works, and a refused rate limit puts the Worker up without it.
//! `docs/contracts/central-store.md`, *Deploying a store*.

use std::sync::Arc;

use adapter_traits::{Cloudflare, CloudflareTokens, Secret};
use testkit::{CloudflareCall, FakeCloudflare, FakeCloudflareTokens, FakeWorkProduct};

use fleet::store_deploy::{Deployed, Deploying, worker_name};
use crate::daemon::fittings;
use fleet::test_support::tmp::TempDir;

pub const ACCOUNT: &str = "acc0001";
pub const TUNNEL: &str = "tunnel-token";
pub const PASTED: &str = "pasted-token";
pub const PAGE: &str = "https://dash.example/tokens";

pub fn deploying(cloudflare: &Arc<FakeCloudflare>, tokens: &Arc<FakeCloudflareTokens>, tunnel: bool) -> Deploying {
    Deploying {
        cloudflare: Arc::clone(cloudflare) as Arc<dyn Cloudflare>,
        tokens: Arc::clone(tokens) as Arc<dyn CloudflareTokens>,
        tunnel: Arc::new(move || tunnel.then(|| (ACCOUNT.to_string(), Secret::new(TUNNEL.to_string())))),
        script: Arc::from("export default {};"),
        token_page: PAGE.to_string(),
    }
}

pub fn uploaded_with(cloudflare: &FakeCloudflare) -> Vec<String> {
    cloudflare.calls().into_iter().filter(|call: &CloudflareCall| call.method == "upload_worker").map(|call| call.token).collect()
}
