//! The done card's claim on the wire: the goal, what is still open, and where the claim's retro stands.

use crate::{decode, encode, shape, ClaimRetro, DoneClaim, OpenFact, OpenFactKind, WaitingItem};

#[test]
fn a_done_claim_says_its_shape() {
    let kinds = "later|pull_request|watch|job|ticket|deploy|other|gate|feature_sections|picture";
    assert_eq!(
        shape::of::<DoneClaim>(),
        format!("{{goal: string, open?: [{{kind: {kinds}, text: string, state?: string}}], retro?: pending|written|failed, retro_why?: string}}")
    );
}

#[test]
fn an_item_carries_the_claim_and_one_without_it_reads() {
    let claim = DoneClaim {
        goal: "Ask him whether the goal was met".into(),
        open: vec![OpenFact { kind: OpenFactKind::PullRequest, text: "PR #812".into(), state: Some("Ready".into()) }],
        retro: Some(ClaimRetro::Pending),
        retro_why: None,
    };
    let written = encode(&claim).unwrap();
    assert_eq!(
        written,
        r#"{"goal":"Ask him whether the goal was met","open":[{"kind":"pull_request","text":"PR #812","state":"Ready"}],"retro":"pending"}"#
    );
    let bare = br#"{"id":"done:2026-12-01T10:00:00.000Z","text":"Done","since":"2026-12-01T10:00:00.000Z","source":"done"}"#;
    let read: WaitingItem = decode("an item", bare).expect("a Fleet that sends no claim reads");
    assert!(read.done.is_none());
    assert_eq!(ClaimRetro::from_word("written"), Some(ClaimRetro::Written));
    assert_eq!(ClaimRetro::from_word("asked"), None);
}
