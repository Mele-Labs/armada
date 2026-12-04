//! A project's first mate's reads answer small where it names nothing narrower: `get_vitals` a summary, `list_issues` the
//! open ones and at most 30, and `list_first_mate_acts` today's. **Filled into the call at the door**, so what it named
//! stands and nobody else's call changes. `fleet::project_session::defaults`.

use api::Admitting;

use crate::project_gate::{call, two};

#[tokio::test]
async fn a_first_mates_reads_are_narrowed_where_it_named_nothing_narrower() {
    let two = two().await;
    let fleet = two.rig.fleet.as_ref();

    let vitals = fleet.call_resolved(two.caller_a, &call("get_vitals", "GET", "/vitals?span=15m".into(), None)).await.expect("narrowed");
    assert_eq!(vitals.path, "/vitals?span=15m&summary=true");
    let whole = call("get_vitals", "GET", "/vitals?summary=false".into(), None);
    assert!(fleet.call_resolved(two.caller_a, &whole).await.is_none(), "what it named stands");

    let issues = format!("/issues/{}", two.rig.manifest.as_str());
    let listed = fleet.call_resolved(two.caller_a, &call("list_issues", "GET", issues.clone(), None)).await.expect("narrowed");
    assert_eq!(listed.path, format!("{issues}?state=open&limit=30"));
    let named = fleet.call_resolved(two.caller_a, &call("list_issues", "GET", format!("{issues}?limit=5&q=tabs"), None)).await.expect("narrowed");
    assert_eq!(named.path, format!("{issues}?limit=5&q=tabs&state=open"), "its own limit stands");

    let acts = format!("/projects/project/{}/first_mate/acts", two.a);
    let today = fleet.call_resolved(two.caller_a, &call("list_first_mate_acts", "GET", acts.clone(), None)).await.expect("narrowed");
    let since = today.path.strip_prefix(&format!("{acts}?since=")).expect("a since").replace("%3A", ":");
    let now = fleet.now().as_str().to_string();
    assert!(since.len() >= 10 && since.as_str() <= now.as_str(), "{since} is no later than {now}");
    let asked = call("list_first_mate_acts", "GET", format!("{acts}?since=2026-01-01T00%3A00%3A00Z"), None);
    assert!(fleet.call_resolved(two.caller_a, &asked).await.is_none(), "a since it named stands");

    let for_bridge = call("get_vitals", "GET", "/vitals".into(), None);
    assert!(fleet.call_resolved(api::Caller::at("127.0.0.1:52999".parse().expect("an address")), &for_bridge).await.is_none(), "a caller that is no first mate");
}
