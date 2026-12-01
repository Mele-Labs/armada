//! A hosted Job is started with `tokens.subagentCacheTtl` as it stands at that moment: five minutes
//! where nothing is saved, and what a save changed it to for the Jobs started after the save.
//! `docs/concepts/session/where-the-tokens-went.md`, *Settings that change it*.

use fleet_support::session_host::{eventually, rig_fitted, Rig};
use fleet::test_support::tmp::TempDir;
#[allow(unused_imports)]
use fleet_support::subagent_cache_ttl::*;


#[tokio::test]
async fn a_started_job_is_handed_five_minutes_until_the_setting_says_an_hour() {
    let (_rig, start, _home) = started_with("{}").await;
    assert_eq!(start.subagent_cache_ttl, "5m", "nothing saved ships five minutes");
    let (_rig, start, _home) = started_with(r#"{"tokens.subagentCacheTtl": "1h"}"#).await;
    assert_eq!(start.subagent_cache_ttl, "1h");
}
