//! The first mate's reading of an item (`read`, `about_jobs`, `area`) crosses on `WaitingInput` and `WaitingItem`, and an
//! item that names none leaves every key off.

use crate::{WaitingInput, WaitingItem};

#[test]
fn an_item_with_the_first_mates_reading_crosses_with_it() {
    let input = serde_json::json!({
        "id": "merge",
        "text": "Land the tab bar?",
        "read": "Green, and nothing else touches it",
        "about_jobs": ["s-1", "s-2"],
        "area": "Navigation"
    });
    let read: WaitingInput = serde_json::from_value(input.clone()).unwrap();
    assert_eq!(read.read.as_deref(), Some("Green, and nothing else touches it"));
    assert_eq!(read.about_jobs.iter().map(|job| job.as_str()).collect::<Vec<_>>(), ["s-1", "s-2"]);
    assert_eq!(read.area.as_deref(), Some("Navigation"));
    assert_eq!(serde_json::to_value(&read).unwrap(), input);

    let item = serde_json::json!({
        "id": "merge",
        "text": "Land the tab bar?",
        "since": "2026-12-03T09:00:00Z",
        "source": "agent",
        "read": "Green, and nothing else touches it",
        "about_jobs": ["s-1"],
        "area": "Navigation"
    });
    let read: WaitingItem = serde_json::from_value(item.clone()).unwrap();
    assert_eq!((read.read.as_deref(), read.about_jobs.len(), read.area.as_deref()), (Some("Green, and nothing else touches it"), 1, Some("Navigation")));
    assert_eq!(serde_json::to_value(&read).unwrap(), item);
}

#[test]
fn an_item_naming_none_leaves_the_keys_off() {
    let input = serde_json::json!({"id": "merge", "text": "Land the tab bar?"});
    let read: WaitingInput = serde_json::from_value(input.clone()).unwrap();
    assert_eq!((read.read, read.about_jobs.len(), read.area), (None, 0, None));
    let item = serde_json::json!({"id": "merge", "text": "Land the tab bar?", "since": "2026-12-03T09:00:00Z", "source": "agent"});
    let read: WaitingItem = serde_json::from_value(item.clone()).unwrap();
    let written = serde_json::to_value(&read).unwrap();
    assert_eq!(written, item, "no read, about_jobs or area key, never null");
}
