//! The line Fleet adds ahead of a message that names something, as a Job is told it.

use ipc::{SessionTag, TagKind};

use fleet::session_host::mention_line;

fn tag(kind: TagKind, id: &str, title: &str, url: Option<&str>) -> (SessionTag, Option<String>) {
    (
        SessionTag {
            kind,
            id: id.to_string(),
            title: title.to_string(),
            url: url.map(str::to_string),
        },
        None,
    )
}

#[test]
fn an_issue_is_named_by_number_title_and_address() {
    let line = mention_line(&[tag(
        TagKind::Issue,
        "214",
        "The title",
        Some("https://forge.invalid/o/r/issues/214"),
    )]);
    assert_eq!(
        line.as_deref(),
        Some(r#"The person named: issue #214 "The title" (https://forge.invalid/o/r/issues/214)."#)
    );
}

#[test]
fn an_issue_named_by_a_trackers_key_is_said_as_the_key_without_a_hash() {
    let line = mention_line(&[tag(TagKind::Issue, "ABC-12", "Walk it", Some("https://acme.invalid/browse/ABC-12"))]);
    assert_eq!(
        line.as_deref(),
        Some(r#"The person named: issue ABC-12 "Walk it" (https://acme.invalid/browse/ABC-12)."#)
    );
}

#[test]
fn the_number_bridge_puts_in_a_title_is_not_said_twice() {
    let line = mention_line(&[
        tag(TagKind::Issue, "219", "#219 Walk it", None),
        tag(TagKind::PullRequest, "220", "#220 Land it", None),
    ])
    .expect("a line");
    assert_eq!(
        line,
        r#"The person named: issue #219 "Walk it"; pull request #220 "Land it"."#
    );
}

#[test]
fn a_title_that_only_looks_like_the_prefix_is_left_alone() {
    let line = mention_line(&[tag(TagKind::Issue, "21", "#219 Walk it", None)]).expect("a line");
    assert_eq!(line, r##"The person named: issue #21 "#219 Walk it"."##);
}

#[test]
fn a_pull_request_carries_its_address_only_when_it_has_one() {
    let with = mention_line(&[tag(
        TagKind::PullRequest,
        "5",
        "Five",
        Some("https://forge.invalid/o/r/pull/5"),
    )])
    .expect("a line");
    assert_eq!(
        with,
        r#"The person named: pull request #5 "Five" (https://forge.invalid/o/r/pull/5)."#
    );
    let without = mention_line(&[tag(TagKind::PullRequest, "5", "Five", None)]).expect("a line");
    assert_eq!(without, r#"The person named: pull request #5 "Five"."#);
}

#[test]
fn a_reported_bug_is_named_by_its_title() {
    let line = mention_line(&[tag(TagKind::Report, "01jreport", "Preview restart drops the lease", None)]);
    assert_eq!(
        line.as_deref(),
        Some(r#"The person named: reported bug "Preview restart drops the lease"."#)
    );
}

#[test]
fn a_terminal_is_named_by_its_id_and_name_and_the_line_says_to_pass_the_id() {
    let line = mention_line(&[tag(TagKind::Terminal, "t2", "Terminal 2", None)]);
    assert_eq!(
        line.as_deref(),
        Some(r#"The person named: terminal t2 "Terminal 2" (pass t2 as `terminal` to type_in_terminal or read_terminal)."#)
    );
}

#[test]
fn a_tool_is_said_as_the_armada_tool_the_agent_uses() {
    let line = mention_line(&[tag(TagKind::Tool, "takes", "Takes", None)]);
    assert_eq!(
        line.as_deref(),
        Some("The person asked for Takes: put the options to them with `add_part` of kind `takes`, one scene each, your pick first.")
    );
}

#[test]
fn a_prototype_is_said_as_a_scene_in_armada_and_a_clickable_page_elsewhere() {
    let line = mention_line(&[tag(TagKind::Tool, "prototype", "Prototype", None)]);
    assert_eq!(
        line.as_deref(),
        Some("The person asked for Prototype: in Armada, show a scene with `show_prototype` and edit its files after, since each save redraws it; in any other repository, write a page that moves under `.armada/documents/`, linking the app's own stylesheets, as the `armada:writing-a-document` skill says under A clickable prototype.")
    );
}

#[test]
fn the_api_client_names_each_requests_tool_the_agent_can_call() {
    let line = mention_line(&[tag(TagKind::Tool, "api-client", "API Client", None)]);
    assert_eq!(
        line.as_deref(),
        Some("The person asked for API Client: send it with `send_request` or `send_requests`, save it with `save_request_to_collection`, and read saved requests and their runs with `get_requests`, `list_request_runs` and `get_request_run`.")
    );
}

#[test]
fn a_tool_follows_what_the_message_names_and_an_unknown_tool_says_nothing() {
    let line = mention_line(&[tag(TagKind::Tool, "sketch", "Sketch", None), tag(TagKind::Issue, "219", "#219 Walk it", None)]);
    assert_eq!(
        line.as_deref(),
        Some("The person named: issue #219 \"Walk it\".\nThe person asked for Sketch: draw it with `show_sketch` as a `mock` of the screen.")
    );
    assert_eq!(mention_line(&[tag(TagKind::Tool, "kettle", "Kettle", None)]), None);
}

#[test]
fn a_saved_request_is_said_by_its_collection_and_request_to_load_and_send() {
    let line = mention_line(&[tag(TagKind::Request, "c1/r7", "List orders", None)]);
    assert_eq!(
        line.as_deref(),
        Some("The person tagged the saved request \"List orders\": load it with `get_requests` (collection `c1`, request `r7`) and send it with `send_request` by that id.")
    );
}

#[test]
fn a_new_request_is_said_as_one_to_build_send_and_save() {
    let line = mention_line(&[tag(TagKind::Request, "new", "New request", None)]);
    assert_eq!(
        line.as_deref(),
        Some("The person asked for a new request: build it, send it with `send_request`, and save it with `save_request_to_collection`.")
    );
}

#[test]
fn a_request_whose_id_has_an_empty_half_says_nothing() {
    for id in ["/r7", "c1/", "/", "c1"] {
        assert_eq!(mention_line(&[tag(TagKind::Request, id, "List orders", None)]), None, "{id}");
    }
}

#[test]
fn a_request_follows_what_the_message_names_and_a_tool_comes_before_it() {
    let line = mention_line(&[
        tag(TagKind::Request, "c1/r7", "List orders", None),
        tag(TagKind::Tool, "sketch", "Sketch", None),
        tag(TagKind::Issue, "219", "#219 Walk it", None),
    ]);
    assert_eq!(
        line.as_deref(),
        Some("The person named: issue #219 \"Walk it\".\nThe person asked for Sketch: draw it with `show_sketch` as a `mock` of the screen.\nThe person tagged the saved request \"List orders\": load it with `get_requests` (collection `c1`, request `r7`) and send it with `send_request` by that id.")
    );
}

#[test]
fn a_feature_is_said_by_its_project_and_slug_to_read_with_the_brief() {
    let line = mention_line(&[tag(TagKind::Feature, "p1/feature-catalog", "Feature catalog", None)]);
    assert_eq!(
        line.as_deref(),
        Some("The person tagged the feature \"Feature catalog\": read its page with `get_feature_brief` (project `p1`, feature `feature-catalog`).")
    );
}

#[test]
fn a_feature_whose_id_has_no_slash_or_an_empty_half_says_nothing() {
    for id in ["/feature-catalog", "p1/", "/", "feature-catalog"] {
        assert_eq!(mention_line(&[tag(TagKind::Feature, id, "Feature catalog", None)]), None, "{id}");
    }
}

#[test]
fn a_feature_beside_a_job_leaves_the_job_in_the_named_list_and_has_its_own_line() {
    let line = mention_line(&[
        tag(TagKind::Feature, "p1/feature-catalog", "Feature catalog", None),
        tag(TagKind::Issue, "219", "#219 Walk it", None),
    ]);
    assert_eq!(
        line.as_deref(),
        Some("The person named: issue #219 \"Walk it\".\nThe person tagged the feature \"Feature catalog\": read its page with `get_feature_brief` (project `p1`, feature `feature-catalog`).")
    );
}

#[test]
fn a_design_component_is_said_with_its_file_and_how_to_read_it_from_the_catalogue() {
    let line = mention_line(&[tag(TagKind::Design, "component/Kbd", "Kbd", Some("apps/pocket/src/Kbd.tsx"))]);
    assert_eq!(
        line.as_deref(),
        Some("The person tagged the design component \"Kbd\" (file `apps/pocket/src/Kbd.tsx`): read it with `get_design_catalogue` (area `components`, match `Kbd`).")
    );
}

#[test]
fn a_design_pattern_is_said_to_have_no_file_and_how_to_read_it_from_the_catalogue() {
    let line = mention_line(&[tag(TagKind::Design, "pattern/Empty state", "Empty state", None)]);
    assert_eq!(
        line.as_deref(),
        Some("The person tagged the design pattern \"Empty state\", which has no file of its own: read it with `get_design_catalogue` (area `patterns`, match `Empty state`).")
    );
}

#[test]
fn a_design_tag_whose_id_is_not_a_component_or_a_pattern_by_name_says_nothing() {
    for id in ["component/", "pattern/", "token/--space-8", "Kbd", "/Kbd"] {
        assert_eq!(mention_line(&[tag(TagKind::Design, id, "Kbd", None)]), None, "{id}");
    }
}

#[test]
fn an_artifact_is_said_by_its_kind_title_and_job_to_read_with_get_artifact() {
    let (sketch, _) = tag(TagKind::Artifact, "s1/sketch:Bay layout", "Bay layout", None);
    let line = mention_line(&[(sketch, Some("Rework the bays".to_string()))]);
    assert_eq!(
        line.as_deref(),
        Some("The person tagged the sketch \"Bay layout\" of the Job \"Rework the bays\": read it with `get_artifact` (job `s1`, artifact `sketch:Bay layout`).")
    );
    // A page's id is a path: the id splits at its first slash, and a Job whose title Fleet does not know is named by its id.
    let line = mention_line(&[tag(TagKind::Artifact, "s2//kept/documents/lease.html", "Lease expiry", None)]);
    assert_eq!(
        line.as_deref(),
        Some("The person tagged the page \"Lease expiry\" of the Job s2: read it with `get_artifact` (job `s2`, artifact `/kept/documents/lease.html`).")
    );
}

#[test]
fn an_artifact_whose_id_has_no_slash_or_an_empty_half_says_nothing() {
    for id in ["s1/", "/sketch:Bay layout", "/", "sketch:Bay layout"] {
        assert_eq!(mention_line(&[tag(TagKind::Artifact, id, "Bay layout", None)]), None, "{id}");
    }
}

#[test]
fn a_design_entry_and_an_artifact_beside_an_issue_each_have_a_line_of_their_own() {
    let line = mention_line(&[
        tag(TagKind::Artifact, "s1/draft:Description for #41", "Description for #41", None),
        tag(TagKind::Design, "pattern/Empty state", "Empty state", None),
        tag(TagKind::Issue, "219", "#219 Walk it", None),
    ]);
    assert_eq!(
        line.as_deref(),
        Some("The person named: issue #219 \"Walk it\".\nThe person tagged the design pattern \"Empty state\", which has no file of its own: read it with `get_design_catalogue` (area `patterns`, match `Empty state`).\nThe person tagged the draft \"Description for #41\" of the Job s1: read it with `get_artifact` (job `s1`, artifact `draft:Description for #41`).")
    );
}
