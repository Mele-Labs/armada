//! The forge over GitHub's API against the forge through `gh`: each read moved to the API,
//! answered by a socket on this machine replaying what GitHub answered, gives the value `gh`'s
//! records fold to for the same pull request. `github_answers/` holds both: a `.json` is the API's
//! answer, a `.tsv` what `gh`'s reduction printed for it. `page_2190`, `patches_2190` and
//! `review_list` are this repository's own, trimmed; `*_reviewed` are made up, because nothing
//! here has been reviewed on the forge, and so is `review_list_asked`, whose `.tsv` is what jq
//! printed for it through `LINES`.

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use adapter_traits::{
    ComparedPatches, FilePatch, Forge, LatestReview, LatestReviewSaid, ListFailure, NumberedPull, ReviewList, ReviewListAsk, Said,
};

use super::github_api::{api, ok, serve, Reply};
use super::repo::TempRepo;
use crate::github_api::ApiFailure;
use crate::pull_request_detail::{folded, profile_from, with_profiles, with_teams};
use crate::pull_request_comments::comments_folded;
use crate::pull_request_patch::listed;
use crate::pull_request_threads::threads_folded;
use crate::pull_review_lists::{listed_folded, Teams};
use crate::ApiForge;

const LIST: &str = include_str!("github_answers/review_list.json");
const LIST_GH: &str = include_str!("github_answers/review_list.tsv");
const ASKED: &str = include_str!("github_answers/review_list_asked.json");
const ASKED_GH: &str = include_str!("github_answers/review_list_asked.tsv");
const NUMBERED: &str = include_str!("github_answers/review_list_numbered.json");
const NUMBERED_GH: &str = include_str!("github_answers/review_list_numbered.tsv");
const PAGE: &str = include_str!("github_answers/page_2190.json");
const PAGE_GH: &str = include_str!("github_answers/page_2190.tsv");
const REVIEWED: &str = include_str!("github_answers/page_reviewed.json");
const REVIEWED_MORE_FILES: &str = include_str!("github_answers/page_reviewed_more_files.json");
const REVIEWED_GH: &str = include_str!("github_answers/page_reviewed.tsv");
const THREADS: &str = include_str!("github_answers/threads_reviewed.json");
const THREADS_GH: &str = include_str!("github_answers/threads_reviewed.tsv");
const COMMENTS: &str = include_str!("github_answers/comments_reviewed.json");
const COMMENTS_GH: &str = include_str!("github_answers/comments_reviewed.tsv");
const PATCHES: &str = include_str!("github_answers/patches_2190.json");
const PATCHES_GH: &str = include_str!("github_answers/patches_2190.tsv");
/// What GitHub answers for the threads of a pull request nobody has commented a line of.
const NO_THREADS: &str = r#"{"data":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[]}}}}}"#;

fn lines(tsv: &str) -> Vec<String> {
    tsv.lines().filter(|line| !line.is_empty()).map(str::to_string).collect()
}

fn not_found() -> Reply {
    Reply { status: 404, headers: Vec::new(), body: r#"{"message":"Not Found"}"#.to_string() }
}

fn checkout(remote: &str) -> TempRepo {
    let repo = TempRepo::with_a_commit();
    repo.git(&["remote", "add", "origin", remote]);
    repo
}

fn on_github() -> TempRepo {
    checkout("https://github.com/Mele-Labs/armada.git")
}

/// Requests that answer only once `n` of them are in, or after a while alone: read one after
/// another, the first waits it out and is refused.
struct Together {
    arrived: Mutex<usize>,
    all_in: Condvar,
    n: usize,
}

impl Together {
    fn of(n: usize) -> Arc<Together> {
        Arc::new(Together { arrived: Mutex::new(0), all_in: Condvar::new(), n })
    }

    fn arrive(&self) -> bool {
        let mut arrived = self.arrived.lock().unwrap();
        *arrived += 1;
        self.all_in.notify_all();
        let (arrived, _) = self
            .all_in
            .wait_timeout_while(arrived, Duration::from_secs(3), |arrived| *arrived < self.n)
            .unwrap();
        *arrived >= self.n
    }
}

fn together(group: &Together, reply: Reply) -> Reply {
    if group.arrive() {
        reply
    } else {
        Reply { status: 503, headers: Vec::new(), body: r#"{"message":"asked alone"}"#.to_string() }
    }
}

#[test]
fn a_review_list_over_the_api_is_the_list_gh_reads() {
    let teams = Together::of(2);
    let server = serve(move |seen| match (seen.method.as_str(), seen.target.as_str()) {
        ("POST", "/graphql") if seen.body.contains("-user-review-requested") => together(&teams, ok(LIST)),
        ("POST", "/graphql") => ok(LIST),
        ("GET", "/user/teams?per_page=100") => {
            together(&teams, ok(r#"[{"slug":"platform","organization":{"login":"Mele-Labs"}}]"#))
        }
        _ => not_found(),
    });
    let forge = ApiForge::through(api(&server.url, &["t"]).0);
    let repo = on_github();
    let repositories = vec!["mele-labs/armada".to_string()];
    let ask = |list| ReviewListAsk { list, login: "NickMele", repositories: &repositories, most: 50 };

    let requested = forge.pull_review_list(&repo.root_str(), &ask(ReviewList::Requested)).unwrap();
    assert_eq!(requested, listed_folded(&lines(LIST_GH), Teams::Unwanted, "NickMele"));
    assert_eq!(requested.len(), 6, "the node that is no pull request is dropped");
    let mine = requested[0].my_latest.as_ref().expect("the person's own latest review");
    assert_eq!(mine.said, adapter_traits::LatestReviewSaid::Commented);
    assert_eq!(mine.commit.as_deref(), Some("1111111111111111111111111111111111111111"));
    assert_eq!(requested[1].my_latest, None);

    // The person is on Platform, the second team asked of #2712, and on no team asked of #2711.
    let team = forge.pull_review_list(&repo.root_str(), &ask(ReviewList::Team)).unwrap();
    let held = vec!["mele-labs/platform".to_string()];
    assert_eq!(team, listed_folded(&lines(LIST_GH), Teams::Held(&held), "NickMele"));
    let named: Vec<Option<&str>> = team.iter().map(|row| row.team.as_deref()).collect();
    assert_eq!(named, vec![None, None, Some("Platform"), Some("Reviewers"), None, None]);

    let searched = &server.seen()[0].body;
    assert!(searched.contains(r#""q":"is:pr is:open sort:updated-desc repo:mele-labs/armada user-review-requested:NickMele""#), "{searched}");
}

#[test]
fn the_time_he_was_asked_over_the_api_is_the_time_gh_reads_and_only_the_lists_that_ask_him_read_it() {
    let server = serve(|seen| match (seen.method.as_str(), seen.target.as_str()) {
        ("POST", "/graphql") => ok(ASKED),
        ("GET", "/user/teams?per_page=100") => ok(r#"[{"slug":"billing-reviewers","organization":{"login":"acme"}}]"#),
        _ => not_found(),
    });
    let forge = ApiForge::through(api(&server.url, &["t"]).0);
    let repo = checkout("https://github.com/acme/billing.git");
    let repositories = vec!["acme/billing".to_string()];
    let ask = |list| ReviewListAsk { list, login: "mira", repositories: &repositories, most: 50 };

    let requested = forge.pull_review_list(&repo.root_str(), &ask(ReviewList::Requested)).unwrap();
    assert_eq!(requested, listed_folded(&lines(ASKED_GH), Teams::Unwanted, "mira"));
    assert_eq!(requested[0].asked_at.as_deref(), Some("2026-11-14T09:00:00Z"));
    let team = forge.pull_review_list(&repo.root_str(), &ask(ReviewList::Team)).unwrap();
    let held = vec!["acme/billing-reviewers".to_string()];
    assert_eq!(team, listed_folded(&lines(ASKED_GH), Teams::Held(&held), "mira"));
    assert_eq!(team[0].asked_at.as_deref(), Some("2026-11-12T09:00:00Z"));
    forge.pull_review_list(&repo.root_str(), &ask(ReviewList::Assigned)).unwrap();

    let searches: Vec<String> = server.seen().into_iter().filter(|seen| seen.target == "/graphql").map(|seen| seen.body).collect();
    let asked: Vec<bool> = searches.iter().map(|body| body.contains(r#""asked":true"#)).collect();
    assert_eq!(asked, [true, true, false], "{searches:?}");
}

#[test]
fn pull_requests_read_by_number_over_the_api_are_the_open_ones_gh_reads_and_a_gone_one_costs_only_its_row() {
    let server = serve(|seen| match (seen.method.as_str(), seen.target.as_str()) {
        ("POST", "/graphql") => ok(NUMBERED),
        _ => not_found(),
    });
    let forge = ApiForge::through(api(&server.url, &["t"]).0);
    let repo = checkout("https://github.com/acme/billing.git");
    // acme/gone answers null, as a deleted repository or number does; acme/notes#2 is an issue.
    let pulls: Vec<NumberedPull> =
        [("acme/billing", 41), ("acme/billing", 38), ("acme/ledger", 7), ("acme/ledger", 9), ("acme/gone", 3), ("acme/notes", 2)]
        .map(|(repository, number)| NumberedPull { repository: repository.to_string(), number })
        .to_vec();

    let mut open = forge.open_pulls_numbered(&repo.root_str(), "mira", &pulls).unwrap();
    open.sort_by_key(|row| row.number);
    let mut gh = listed_folded(&lines(NUMBERED_GH), Teams::Unwanted, "mira");
    gh.sort_by_key(|row| row.number);
    assert_eq!(open, gh);
    let numbers: Vec<u64> = open.iter().map(|row| row.number).collect();
    assert_eq!(numbers, [9, 41], "a merged and a closed one are left out");
    assert_eq!(open[1].my_latest.as_ref().map(|it| it.said), Some(LatestReviewSaid::Commented));

    let asked = &server.seen()[0].body;
    assert!(asked.contains(r#"p3:resource(url:\"https://github.com/acme/ledger/pull/9\")"#), "{asked}");
    assert!(asked.contains(r#""me":"mira""#) && asked.contains(r#""asked":false"#), "{asked}");
}

#[test]
fn a_page_over_the_api_is_the_page_gh_reads() {
    let server = serve(|seen| match (seen.method.as_str(), seen.target.as_str()) {
        ("POST", "/graphql") if seen.body.contains("reviewThreads") => ok(NO_THREADS),
        ("POST", "/graphql") if seen.body.contains("baseRefName") => ok(PAGE),
        _ => not_found(),
    });
    let forge = ApiForge::through(api(&server.url, &["t"]).0);
    let repo = on_github();

    let page = forge.pull_request_page(&repo.root_str(), "2190").unwrap();
    assert_eq!(page, folded(&lines(PAGE_GH)).unwrap());
    let read = (page.conversation.len(), page.checks.len(), page.files.len(), page.commits.len());
    assert_eq!(read, (2, 4, 7, 4));
    assert_eq!(page.merge_state, adapter_traits::MergeState::Blocked, "the forge's own verdict on a merge");
}

#[test]
fn each_reviewers_latest_review_carries_its_commit_and_time_and_a_pending_one_is_nobodys() {
    const OID: &str = "56f4a35c21a3024703be8a3183109b4a607c0066";
    let reviewed = PAGE.replacen(
        "\"latestReviews\": {\n     \"nodes\": []",
        &format!(
            "\"latestReviews\": {{\"nodes\": [\
             {{\"author\": {{\"login\": \"ada\"}}, \"state\": \"APPROVED\", \"submittedAt\": \"2026-10-12T19:00:00Z\", \"commit\": {{\"oid\": \"{OID}\"}}}}, \
             {{\"author\": {{\"login\": \"grace\"}}, \"state\": \"PENDING\", \"submittedAt\": null, \"commit\": {{\"oid\": \"{OID}\"}}}}]"
        ),
        1,
    );
    assert_ne!(reviewed, PAGE, "the fixture's latestReviews moved");
    let server = serve(move |seen| match (seen.method.as_str(), seen.target.as_str()) {
        ("POST", "/graphql") if seen.body.contains("reviewThreads") => ok(NO_THREADS),
        ("POST", "/graphql") if seen.body.contains("baseRefName") => ok(&reviewed),
        _ => not_found(),
    });
    let forge = ApiForge::through(api(&server.url, &["t"]).0);
    let page = forge.pull_request_page(&on_github().root_str(), "2190").unwrap();

    let latest = LatestReview {
        said: LatestReviewSaid::Approved,
        commit: Some(OID.into()),
        submitted_at: Some("2026-10-12T19:00:00Z".into()),
    };
    assert_eq!(page.latest_reviews.clone().into_iter().collect::<Vec<_>>(), [("ada".to_string(), latest)]);

    let mut records = lines(PAGE_GH);
    records.push(format!("verdict\tada\tAPPROVED\t{OID}\t2026-10-12T19:00:00Z"));
    records.push(format!("verdict\tgrace\tPENDING\t{OID}\t"));
    assert_eq!(folded(&records).unwrap().latest_reviews, page.latest_reviews, "gh reads the same");
}

#[test]
fn a_page_the_api_refuses_says_why_and_what_to_do() {
    let server = serve(|_| Reply {
        status: 403,
        headers: Vec::new(),
        body: r#"{"message":"Resource protected by organization SAML enforcement"}"#.to_string(),
    });
    let forge = ApiForge::through(api(&server.url, &["t"]).0);
    let repo = on_github();

    let said = forge.pull_request_page_said(&repo.root_str(), "2190").unwrap_err().expect("a reason");
    assert!(said.contains("refused the token gh signed in with"), "names the cause: {said}");
    assert!(said.contains("Sign in again with `gh auth refresh -s repo`"), "names the step: {said}");
    assert!(said.contains("SAML enforcement"), "keeps the forge's own words: {said}");
    assert!(forge.pull_request_page(&repo.root_str(), "2190").is_none());
}

#[test]
fn a_reviewed_page_over_the_api_is_the_page_gh_reads_with_its_people_read_at_once() {
    // The page beside its threads; then three profiles and a team's people beside each other.
    let (first, people) = (Together::of(2), Together::of(4));
    let server = serve(move |seen| match (seen.method.as_str(), seen.target.as_str()) {
        ("POST", "/graphql") if seen.body.contains("more:files") => ok(REVIEWED_MORE_FILES),
        ("POST", "/graphql") if seen.body.contains("reviewThreads") => together(&first, ok(THREADS)),
        ("POST", "/graphql") if seen.body.contains("baseRefName") => together(&first, ok(REVIEWED)),
        ("GET", "/users/grace") => {
            together(&people, ok(r#"{"name":"Grace Hopper","html_url":"https://github.com/grace"}"#))
        }
        ("GET", "/users/linus") => together(&people, ok(r#"{"name":null,"html_url":"https://github.com/linus"}"#)),
        ("GET", "/users/barbara") => together(&people, not_found()),
        ("GET", "/orgs/mele-labs/teams/reviewers/members?per_page=100") => {
            together(&people, ok(r#"[{"login":"grace"}]"#))
        }
        _ => not_found(),
    });
    let forge = ApiForge::through(api(&server.url, &["t"]).0);
    let repo = on_github();

    let page = forge.pull_request_page(&repo.root_str(), "7").unwrap();
    let mut expected = folded(&lines(REVIEWED_GH)).unwrap();
    // `gh pr view` prints neither when a comment was edited nor the author's type, so a bot
    // whose login lacks `[bot]` reads as a person there. The API reads both.
    for said in &mut expected.conversation {
        match said {
            Said::Comment { id, edited_at, .. } if id == "IC_1" => *edited_at = Some("2026-10-15T10:30:00Z".into()),
            Said::Comment { id, bot, .. } if id == "IC_2" => *bot = true,
            _ => {}
        }
    }
    expected.threads = threads_folded(&lines(THREADS_GH));
    with_profiles(&mut expected.reviewers, |login| match login {
        "grace" => profile_from("Grace Hopper\thttps://github.com/grace"),
        "linus" => profile_from("\thttps://github.com/linus"),
        _ => None,
    });
    with_teams(&mut expected.reviewers, |slug| (slug == "reviewers").then(|| vec!["grace".to_string()]));
    assert_eq!(page, expected);
    assert_eq!(page.files.len(), 4, "the second page of files is read on");
    assert_eq!(page.reviewers[2].name.as_deref(), Some("Grace Hopper"));
    assert_eq!(page.reviewers[2].team.as_deref(), Some("reviewers"));
}

#[test]
fn comments_over_the_api_are_the_comments_gh_reads() {
    let server = serve(|seen| match (seen.method.as_str(), seen.target.as_str()) {
        ("POST", "/graphql") if seen.body.contains("reviewThreads") => ok(COMMENTS),
        _ => not_found(),
    });
    let forge = ApiForge::through(api(&server.url, &["t"]).0);
    let repo = on_github();

    let comments = forge.pull_request_comments(&repo.root_str(), 2190).unwrap();
    assert_eq!(comments, comments_folded(&lines(COMMENTS_GH)));
    assert_eq!(comments.len(), 6, "the review with no body is dropped");
}

#[test]
fn patches_over_the_api_are_the_patches_gh_reads() {
    let server = serve(|seen| match seen.target.as_str() {
        "/repos/mele-labs/armada/pulls/2190/files?per_page=100" => ok(PATCHES),
        _ => not_found(),
    });
    let forge = ApiForge::through(api(&server.url, &["t"]).0);
    let repo = on_github();
    let root = repo.root_str();

    let patches = forge.pull_request_patches(&root, "2190").unwrap();
    assert_eq!(patches, listed(&lines(PATCHES_GH)));
    assert_eq!(patches[0].blob.as_deref(), Some("5e1a2b3c4d5e6f708192a3b4c5d6e7f801234567"));
    let first = patches[0].patch.clone().unwrap();
    assert_eq!(forge.pull_request_file_patch(&root, "2190", &patches[0].path), Some(FilePatch::Patch(first)));
    assert_eq!(forge.pull_request_file_patch(&root, "2190", "crates/fleet/src/review.rs"), Some(FilePatch::NoPatch));
    assert_eq!(forge.pull_request_file_patch(&root, "2190", "nowhere.rs"), Some(FilePatch::NoSuchFile));
}

/// Which way a read went.
fn asked(forge: &ApiForge, root: &str, answer: Result<Option<&'static str>, ApiFailure>) -> Option<&'static str> {
    forge.read(root, |_, _| answer, |_| Some("gh"))
}

#[test]
fn a_repository_not_on_github_goes_to_gh_whole() {
    let forge = ApiForge::through(api("http://127.0.0.1:9", &["t"]).0);
    let elsewhere = checkout("https://git.example.com/team/tool.git");
    let no_remote = TempRepo::with_a_commit();
    let github = on_github();
    assert_eq!(asked(&forge, &elsewhere.root_str(), Ok(Some("api"))), Some("gh"));
    assert_eq!(asked(&forge, &no_remote.root_str(), Ok(Some("api"))), Some("gh"));
    assert_eq!(asked(&forge, &github.root_str(), Ok(Some("api"))), Some("api"));
}

#[test]
fn no_token_goes_to_gh_and_any_other_failure_is_silence() {
    let forge = ApiForge::through(api("http://127.0.0.1:9", &["t"]).0);
    let repo = on_github();
    let root = repo.root_str();
    assert_eq!(asked(&forge, &root, Err(ApiFailure::NoToken("not signed in".to_string()))), Some("gh"));
    assert_eq!(asked(&forge, &root, Err(ApiFailure::Unreachable("down".to_string()))), None);
}

#[test]
fn a_checkouts_repository_is_read_from_its_remote_once() {
    let forge = ApiForge::through(api("http://127.0.0.1:9", &["t"]).0);
    let repo = on_github();
    assert_eq!(asked(&forge, &repo.root_str(), Ok(Some("api"))), Some("api"));
    repo.git(&["remote", "set-url", "origin", "https://git.example.com/team/tool.git"]);
    assert_eq!(asked(&forge, &repo.root_str(), Ok(Some("api"))), Some("api"), "the remote is not read again");
}

#[test]
fn a_compare_answers_the_files_between_two_commits_and_a_base_the_forge_lost_is_base_gone() {
    let compared = format!(r#"{{"files":{PATCHES}}}"#);
    let server = serve(move |seen| match seen.target.as_str() {
        "/repos/mele-labs/armada/compare/aaaa1111...bbbb2222?per_page=100" => ok(&compared),
        _ => not_found(),
    });
    let forge = ApiForge::through(api(&server.url, &["t"]).0);
    let repo = on_github();
    let root = repo.root_str();

    assert_eq!(
        forge.pull_request_compare(&root, "aaaa1111", "bbbb2222"),
        Some(ComparedPatches::Patches(listed(&lines(PATCHES_GH))))
    );
    assert_eq!(forge.pull_request_compare(&root, "cccc3333", "bbbb2222"), Some(ComparedPatches::BaseGone));
    assert_eq!(forge.pull_request_compare(&root, "not a sha", "bbbb2222"), None);
}

/// The commit endpoint lists its files under `files` as a compare does, so the same files come
/// back; a commit the forge does not have, and a name that is not one, are silence.
#[test]
fn one_commits_files_are_read_from_the_commit_endpoint_and_a_commit_the_forge_lacks_is_silence() {
    let committed = format!(r#"{{"sha":"aaaa1111","files":{PATCHES}}}"#);
    let server = serve(move |seen| match seen.target.as_str() {
        "/repos/mele-labs/armada/commits/aaaa1111?per_page=100" => ok(&committed),
        _ => not_found(),
    });
    let forge = ApiForge::through(api(&server.url, &["t"]).0);
    let repo = on_github();
    let root = repo.root_str();

    assert_eq!(forge.commit_patches(&root, "aaaa1111"), Some(listed(&lines(PATCHES_GH))));
    assert_eq!(forge.commit_patches(&root, "cccc3333"), None);
    assert_eq!(forge.commit_patches(&root, "not a sha"), None);
}

#[test]
fn a_review_list_the_api_would_not_give_says_why_and_a_limit_says_when() {
    let server = serve(|seen| {
        if seen.body.contains("user-review-requested:") {
            Reply {
                status: 403,
                headers: vec![("retry-after", "120".to_string())],
                body: r#"{"message":"You have exceeded a secondary rate limit"}"#.to_string(),
            }
        } else {
            ok(r#"{"data":null,"errors":[{"type":"RATE_LIMITED","message":"API rate limit already exceeded for user ID 1."}]}"#)
        }
    });
    let forge = ApiForge::through(api(&server.url, &["t"]).0);
    let repo = on_github();
    let repositories = vec!["mele-labs/armada".to_string()];
    let ask = |list| ReviewListAsk { list, login: "NickMele", repositories: &repositories, most: 50 };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();

    match forge.pull_review_list(&repo.root_str(), &ask(ReviewList::Requested)) {
        Err(ListFailure::RateLimited { until: Some(until), .. }) => assert!((now + 115..=now + 125).contains(&until), "until {until}, now {now}"),
        other => panic!("the limit and its retry-after, not {other:?}"),
    }
    // Held now: the next list is not asked, and says the same, with the hold's time.
    match forge.pull_review_list(&repo.root_str(), &ask(ReviewList::Mine)) {
        Err(ListFailure::RateLimited { until: Some(until), .. }) => assert!(until > now + 60, "{until}"),
        other => panic!("held, not {other:?}"),
    }
    assert_eq!(server.seen().len(), 1);
}

#[test]
fn a_graphql_rate_limit_is_a_limit_with_a_time_and_not_a_token_problem() {
    let server = serve(|_| ok(r#"{"data":null,"errors":[{"type":"RATE_LIMITED","message":"API rate limit already exceeded for user ID 1."}]}"#));
    let forge = ApiForge::through(api(&server.url, &["t"]).0);
    let repo = on_github();
    let repositories = vec!["mele-labs/armada".to_string()];
    let ask = ReviewListAsk { list: ReviewList::Mine, login: "NickMele", repositories: &repositories, most: 50 };
    match forge.pull_review_list(&repo.root_str(), &ask) {
        Err(ListFailure::RateLimited { until: Some(_), .. }) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn each_api_failure_is_a_list_failure_a_person_can_be_told() {
    assert_eq!(ApiFailure::NoToken("x".into()).listed().said(), crate::github_api::NO_TOKEN_SAID);
    assert_eq!(ApiFailure::Unreachable("x".into()).listed().said(), crate::github_api::UNREACHABLE_SAID);
    let refused = ApiFailure::Refused { status: 429, said: "slow down".into(), limit: None };
    assert_eq!(refused.listed(), ListFailure::RateLimited { until: None, said: crate::github_api::LIMITED_SAID.into() });
    let spent = crate::github_api::RateLimit { remaining: Some(0), reset_at: Some(4_102_444_800), retry_after: None };
    let refused = ApiFailure::Refused { status: 403, said: "API rate limit exceeded".into(), limit: Some(spent) };
    assert_eq!(refused.listed(), ListFailure::RateLimited { until: Some(4_102_444_800), said: crate::github_api::LIMITED_SAID.into() });
    assert!(matches!(ApiFailure::Refused { status: 502, said: "bad".into(), limit: None }.listed(), ListFailure::Other(_)));
}
