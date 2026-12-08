//! What Fleet learns about main's CI from the forge, and how often it asks.
//!
//! The forge is scripted: what the real commands print is `adapters`' to
//! assert. Under test here is what Fleet makes of an answer, what it keeps
//! across a restart, and which asks it does not make.


#[allow(unused_imports)]
use fleet_support::main_ci::*;



// -- why the forge is quiet

mod quiet_reason {
    use adapters::forge_tally::Failed;
    use core_model::Timestamp;
    use ipc::{Instant, QuietReason};

    use fleet::main_hub::quiet_reason;

    fn now() -> Timestamp {
        Timestamp::from_rfc3339("2026-11-16T17:53:30.000Z")
    }

    fn limited(retry_after: Option<u64>, spent_until: Option<u64>) -> Option<Failed> {
        Some(Failed { rate_limited: true, retry_after, spent_until, at: "2026-11-16T17:53:02.000Z".into(), ..Default::default() })
    }

    #[test]
    fn a_retry_after_counts_from_when_github_refused() {
        let until = Some(Instant::carried("2026-11-16T17:54:02.000Z"));
        assert_eq!(quiet_reason(limited(Some(60), Some(1_795_369_200)), &now()), QuietReason::RateLimited { until });
    }

    #[test]
    fn a_spent_window_waits_for_its_reset() {
        // 1_795_369_200 s is 2026-11-22T17:40:00Z.
        let until = Some(Instant::carried("2026-11-22T17:40:00.000Z"));
        assert_eq!(quiet_reason(limited(None, Some(1_795_369_200)), &now()), QuietReason::RateLimited { until });
    }

    #[test]
    fn a_limit_that_named_no_time_is_rate_limited_with_no_until() {
        assert_eq!(quiet_reason(limited(None, None), &now()), QuietReason::RateLimited { until: None });
    }

    #[test]
    fn any_other_failure_or_none_counted_is_not_answering() {
        let network = Some(Failed { rate_limited: false, ..Default::default() });
        assert_eq!(quiet_reason(network, &now()), QuietReason::NotAnswering);
        assert_eq!(quiet_reason(None, &now()), QuietReason::NotAnswering);
    }

    #[test]
    fn the_log_line_names_the_repository_the_call_and_what_the_forge_said() {
        let failed = Failed {
            caller: "crates/fleet/src/main_hub.rs:123 > crates/adapters/src/github_api.rs:354".into(),
            said: "HTTP 504: 504 Gateway Timeout".into(),
            ..Default::default()
        };
        let line = fleet::main_hub::went_quiet("/repo", Some(&failed), &now());
        assert!(line.contains("/repo"), "{line}");
        assert!(line.contains("main_hub.rs:123"), "{line}");
        assert!(line.contains("HTTP 504: 504 Gateway Timeout"), "{line}");
    }
}

// -- a quiet forge, logged

#[tokio::test]
async fn a_quiet_spell_is_logged_once_when_it_begins_and_again_after_an_answer() {
    let rig = fleet_support::pull_notices::a_rig();
    let first = rig.fleet.forge_visited("/repo", false).await;
    assert!(first.as_deref().is_some_and(|line| line.contains("/repo")), "{first:?}");
    assert_eq!(rig.fleet.forge_visited("/repo", false).await, None, "the same spell logs nothing more");
    assert_eq!(rig.fleet.forge_visited("/repo", true).await, None, "an answer logs nothing");
    assert!(rig.fleet.forge_visited("/repo", false).await.is_some(), "a new spell is logged");
}
