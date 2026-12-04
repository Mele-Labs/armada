//! Which links a For line keeps: the plan, then pull requests, then issues, at most two, and nothing else an
//! agent gives. `docs/concepts/artifact.md`, *The For line*.

use crate::{ArtifactFor, ArtifactLink, ArtifactLinkKind, ForLink};

fn given(label: &str, url: &str) -> ForLink {
    ForLink { label: label.into(), url: url.into() }
}

fn link(kind: ArtifactLinkKind, label: &str, target: &str) -> ArtifactLink {
    ArtifactLink { kind, label: label.into(), target: target.into() }
}

#[test]
fn an_address_that_is_not_a_pull_request_or_an_issue_is_dropped_and_each_forge_spelling_is_kept() {
    let links = [
        given("Spec", "https://example.com/spec"),
        given("Merge request", "https://gitlab.com/a/b/-/merge_requests/12?tab=diffs"),
        given("Ticket", "https://linear.app/team/issue/ABC-12/a-title"),
    ];
    let (kept, dropped) = ArtifactFor::kept(None, &links);
    let targets: Vec<String> = kept.unwrap().links.into_iter().map(|one| one.target).collect();
    assert_eq!(targets, ["https://gitlab.com/a/b/-/merge_requests/12?tab=diffs", "https://linear.app/team/issue/ABC-12/a-title"]);
    assert_eq!(dropped, ["`Spec` (https://example.com/spec), which is not a pull request or an issue"]);
    let only_spec = ArtifactFor::checked(Some("Why."), &[given("Spec", "https://example.com/pull/abc")]).unwrap().unwrap();
    assert!(only_spec.links.is_empty(), "a pull path with no number is no pull request");
}

#[test]
fn the_plan_comes_first_then_pull_requests_and_the_issue_past_the_second_is_not_kept() {
    let said = ArtifactFor::checked(Some("Why."), &[given("Issue 7", "https://github.com/a/b/issues/7"), given("PR 9", "https://github.com/a/b/pull/9")]).unwrap();
    let fleets = vec![link(ArtifactLinkKind::PlanStep, "Plan", "plan"), link(ArtifactLinkKind::PullRequest, "#9 Take drafts out", "#9")];
    let line = ArtifactFor::with_links(said, fleets).unwrap();
    // Fleet's #9 is the agent's PR 9, so it is not linked again, and the issue is third.
    assert_eq!(line.links, [link(ArtifactLinkKind::PlanStep, "Plan", "plan"), link(ArtifactLinkKind::Link, "PR 9", "https://github.com/a/b/pull/9")]);
}
