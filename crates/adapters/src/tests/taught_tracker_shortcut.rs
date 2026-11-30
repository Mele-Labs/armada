//! The Shortcut tracker Armada ships, `packages/mods/shortcut/tracker.toml`, as the file is, against
//! a socket on this machine in place of Shortcut's host. **The answers are shaped from Shortcut's
//! published REST v3 schema, not recorded from a workspace**: none can be reached from here.

use adapter_traits::{IssueField, IssueWrite, LinkedPullRequestState, Tracker, TrackerWrites};

use super::scratch::Scratch;
use super::taught_tracker::script;
use super::taught_tracker_http::{answer, serve};
use crate::taught_tracker::{self, TaughtTracker};

const SHIPPED: &str = include_str!("../../../../packages/mods/shortcut/tracker.toml");
const SEARCHED: &str = include_str!("shortcut_answers/search.json");
const STORY: &str = include_str!("shortcut_answers/story.json");

const TOKEN: &str = "sc-tok/3n";
const HOST: &str = "https://api.app.shortcut.com";
const KEYCHAIN: &str = r#"argv = ["security", "find-generic-password", "-s", "shortcut-token", "-w"]"#;

/// The shipped file with its host at `url` and its Keychain read replaced by a script printing [`TOKEN`].
fn shipped_at(url: &str, dir: &Scratch) -> TaughtTracker {
    assert!(SHIPPED.contains(HOST) && SHIPPED.contains(KEYCHAIN), "the shipped file names Shortcut's host and the Keychain");
    let token = script(dir, "token", &format!("printf '%s\\n' '{TOKEN}'"));
    let text = SHIPPED.replace(HOST, url).replace(KEYCHAIN, &format!("argv = [\"{token}\"]"));
    TaughtTracker::over(taught_tracker::read(&text).expect("the shipped file reads"))
}

fn fields(all: &[IssueField]) -> Vec<(String, Vec<String>)> {
    all.iter().map(|one| (one.name.clone(), one.values.iter().map(|value| value.as_written().to_string()).collect())).collect()
}

fn named(pairs: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    pairs.iter().map(|(name, values)| (name.to_string(), values.iter().map(|one| one.to_string()).collect())).collect()
}

fn token_header(request: &str) -> bool {
    request.to_ascii_lowercase().contains(&format!("\r\nshortcut-token: {TOKEN}\r\n"))
}

#[test]
fn the_shipped_shortcut_tracker_searches_lists_and_reads_stories_with_its_token_in_the_header() {
    let dir = Scratch::new();
    let (url, server) =
        serve(vec![answer("200 OK", SEARCHED), answer("200 OK", SEARCHED), answer("200 OK", STORY), answer("404 Not Found", "{}")]);
    let tracker = shipped_at(&url, &dir);

    let found = tracker.search_issues("/repo", "type:bug label:payments").expect("searched");
    assert_eq!(found.iter().map(|one| one.reference.as_str()).collect::<Vec<_>>(), ["123", "124"]);
    assert_eq!(found[0].title.as_written(), "Checkout fails on an empty cart");
    assert_eq!(found[0].url.as_written(), "https://app.shortcut.com/acme/story/123/checkout-fails-on-an-empty-cart");
    assert_eq!(found[0].labels.iter().map(|one| one.as_written()).collect::<Vec<_>>(), ["payments"]);
    assert_eq!(
        fields(&found[0].fields),
        named(&[("Status", &["500000007"]), ("State", &["Started"]), ("Type", &["bug"]), ("Estimate", &["3"])])
    );
    // A story with no estimate has no Estimate field, rather than an empty one.
    assert_eq!(fields(&found[1].fields), named(&[("Status", &["500000005"]), ("State", &["Unstarted"]), ("Type", &["feature"])]));

    assert_eq!(tracker.open_issues("/repo").expect("listed").len(), 2);

    let story = tracker.read_issue("/repo", "123").expect("read").expect("a story");
    assert_eq!(story.body.as_written(), "Steps to reproduce:\n1. Empty the cart\n2. Press Pay");
    assert_eq!(story.opened_at, "2026-11-20T10:00:00Z");
    assert!(!story.closed);
    // A deleted comment is left out.
    assert_eq!(story.comments.iter().map(|one| one.body.as_written()).collect::<Vec<_>>(), ["Seen on staging too."]);
    assert_eq!(story.linked_pull_requests.len(), 1);
    assert_eq!((story.linked_pull_requests[0].number, story.linked_pull_requests[0].state), (42, LinkedPullRequestState::Open));
    assert_eq!(fields(&story.fields)[0], named(&[("Status", &["500000007"])])[0]);
    assert_eq!(tracker.read_issue("/repo", "999").expect("a 404 is no story"), None);

    let requests = server.join().unwrap();
    assert!(
        requests[0].starts_with(
            "GET /api/v3/search/stories?query=type%3Abug%20label%3Apayments&entity_types=story&detail=slim&page_size=250 HTTP/1.1"
        ),
        "{}",
        requests[0]
    );
    assert!(requests[1].starts_with("GET /api/v3/search/stories?query=%21is%3Adone%20%21is%3Aarchived&"), "{}", requests[1]);
    assert!(requests[2].starts_with("GET /api/v3/stories/123 HTTP/1.1"), "{}", requests[2]);
    assert!(requests.iter().all(|one| token_header(one)), "{requests:?}");
}

#[test]
fn the_shipped_shortcut_tracker_moves_and_closes_a_story_by_writing_its_state_id() {
    let dir = Scratch::new();
    let (url, server) = serve(vec![answer("200 OK", STORY), answer("200 OK", STORY), answer("400 Bad Request", "{}")]);
    let tracker = shipped_at(&url, &dir);

    tracker.write("/repo", "123", &IssueWrite::Move { status: "500000008" }).expect("moved");
    // With no `[close]`, a close is the move to the state id the ticket lifecycle gives Closed.
    tracker.write("/repo", "123", &IssueWrite::Close { status: Some("500000010") }).expect("closed");
    // A word that is no state id is Shortcut's to refuse.
    let refused = tracker.write("/repo", "123", &IssueWrite::Move { status: "In Progress" }).expect_err("refused");
    assert!(refused.said.contains("400"), "{}", refused.said);

    let requests = server.join().unwrap();
    for (request, id) in requests.iter().zip(["500000008", "500000010"]) {
        assert!(request.starts_with("PUT /api/v3/stories/123 HTTP/1.1"), "{request}");
        assert!(token_header(request) && request.to_ascii_lowercase().contains("\r\ncontent-type: application/json\r\n"), "{request}");
        assert!(request.ends_with(&format!(r#"{{"workflow_state_id": {id}}}"#)), "{request}");
    }
}

#[test]
fn the_shipped_shortcut_tracker_links_sc_references_and_story_addresses_by_their_number() {
    let dir = Scratch::new();
    let tracker = shipped_at("http://127.0.0.1:9", &dir);
    let text = "Fixes sc-123 and SC-9, see https://app.shortcut.com/acme/story/456/a-slug, then sc-123 again; not disc-12 or sc-";
    assert_eq!(tracker.issues_linked_in("/repo", text), ["123", "9", "456"]);
}
