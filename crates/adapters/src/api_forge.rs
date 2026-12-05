//! The forge asked over GitHub's API where it can be, and through `gh` where it cannot.
//!
//! **Per repository, never per call's mood.** A checkout whose `origin` is on `github.com` is
//! asked over [`GitHubApi`]; any other, or one with no remote, goes to [`GhForge`] whole. A call
//! `gh` holds no token for ([`ApiFailure::NoToken`]) also goes to `gh`, so nothing answers worse
//! than it did before. Any other failure is the forge's silence, as `gh`'s is.
//!
//! **Moved one method at a time.** A method not yet read over the API is `gh`'s, unchanged.

mod account;
mod ci;
mod comments;
mod compare;
pub(crate) use compare::commit_named;
mod connection;
mod diff;
mod issues;
mod named;
mod open_pulls;
mod page;
mod opening;
mod patches;
mod queue_runs;
mod readiness;
mod reading;
mod review_lists;
mod review_state;
mod reviewing;
pub(crate) mod source;
mod standing;
mod threads;
mod trackers;
mod writes;

use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use adapter_traits::{
    Base, Forge, LandingOnTheForge, Merged, NotDelivered, NotMerged, Opened, Review, UnderReview,
    Worktree,
};
use serde::Deserialize;

pub use trackers::ApiTrackers;
pub(crate) use trackers::{ApiLinkLookup, ApiTracker};

use crate::gh_forge::GhForge;
use crate::github_api::{ApiFailure, GitHubApi, GitHubRepository};

/// Every [`Forge`] method, over GitHub's API for a repository on `github.com`.
#[derive(Clone)]
pub struct ApiForge {
    api: GitHubApi,
    gh: GhForge,
    /// Which repository each checkout is, read from its remote once.
    known: Arc<Mutex<HashMap<String, Option<GitHubRepository>>>>,
}

impl fmt::Debug for ApiForge {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("ApiForge")
    }
}

impl Default for ApiForge {
    fn default() -> ApiForge {
        ApiForge::new()
    }
}

impl ApiForge {
    /// Asking `api.github.com` through the process's one client, which every clone of this shares.
    /// Makes no connection until the first call.
    pub fn new() -> ApiForge {
        ApiForge::through(GitHubApi::shared())
    }

    /// Asking through `api`, shared with whoever else holds it.
    pub fn through(api: GitHubApi) -> ApiForge {
        ApiForge { api, gh: GhForge, known: Arc::default() }
    }

    /// The repository `in_repo` is, if it is on `github.com`.
    fn on_github(&self, in_repo: &str) -> Option<GitHubRepository> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known
            .entry(in_repo.to_string())
            .or_insert_with(|| GitHubRepository::of_checkout(Path::new(in_repo)).ok())
            .clone()
    }

    /// The API's answer where the repository is GitHub's and `gh` holds a token, else `gh`'s.
    pub(crate) fn read<T>(
        &self,
        in_repo: &str,
        api: impl FnOnce(&GitHubApi, &GitHubRepository) -> Result<Option<T>, ApiFailure>,
        gh: impl FnOnce(&GhForge) -> Option<T>,
    ) -> Option<T> {
        self.read_said(in_repo, api, gh).ok()
    }

    /// [`read`](ApiForge::read), with the API's refusal as a sentence a person can act on.
    /// `Err(None)` is silence: no such thing, or `gh` had nothing.
    pub(crate) fn read_said<T>(
        &self,
        in_repo: &str,
        api: impl FnOnce(&GitHubApi, &GitHubRepository) -> Result<Option<T>, ApiFailure>,
        gh: impl FnOnce(&GhForge) -> Option<T>,
    ) -> Result<T, Option<String>> {
        let Some(repository) = self.on_github(in_repo) else {
            return gh(&self.gh).ok_or(None);
        };
        match api(&self.api, &repository) {
            Ok(answer) => answer.ok_or(None),
            Err(ApiFailure::NoToken(_)) => gh(&self.gh).ok_or(None),
            Err(failure) => Err(Some(failure.to_act_on())),
        }
    }
}

/// A pull request named by number, which is all the API takes; anything else goes to `gh`.
fn numbered(pull_request: &str) -> Option<u64> {
    pull_request.parse().ok()
}

/// `{ "login": ... }`, the shape every actor takes, with its `__typename` where a query asks.
#[derive(Deserialize)]
struct Login {
    login: Option<String>,
    #[serde(rename = "__typename")]
    kind: Option<String>,
}

fn login_of(actor: Option<Login>) -> String {
    actor.and_then(|it| it.login).unwrap_or_default()
}

/// The actor's login, and whether it is an app's.
fn author_of(actor: Option<Login>) -> (String, bool) {
    let kind = actor.as_ref().and_then(|it| it.kind.clone()).unwrap_or_default();
    let login = login_of(actor);
    let bot = crate::pull_request_detail::by_a_bot(&kind, &login);
    (login, bot)
}

/// A GraphQL list, whatever it holds; a `null` one is empty.
#[derive(Deserialize)]
struct Nodes<T> {
    nodes: Option<Vec<Option<T>>>,
}

impl<T> Nodes<T> {
    fn all(list: Option<Nodes<T>>) -> impl Iterator<Item = T> {
        list.and_then(|it| it.nodes).unwrap_or_default().into_iter().flatten()
    }
}

/// A refusal that is already the sentence.
fn identity(said: String) -> String {
    said
}

/// A thread's join, its panic carried on rather than swallowed.
fn joined<T>(thread: std::thread::ScopedJoinHandle<'_, T>) -> T {
    thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

impl Forge for ApiForge {
    fn open_for_review(
        &self,
        worktree: &Worktree,
        base: &Base,
        review: &Review,
    ) -> Result<Opened, NotDelivered> {
        self.written(
            worktree.path(),
            |api, repository| opening::open(api, repository, worktree.branch(), base.name(), review),
            |gh| gh.open_for_review(worktree, base, review),
            |said| NotDelivered::of("the pull request", said),
        )
    }

    fn under_review(&self, in_repo: &str, pull_request: &str, gate: &str) -> UnderReview {
        let gh = |gh: &GhForge| Some(gh.under_review(in_repo, pull_request, gate));
        let Some(number) = self.pull_number(in_repo, pull_request) else { return self.gh.under_review(in_repo, pull_request, gate) };
        self.read(in_repo, |api, repository| review_state::under_review(api, repository, number, gate), gh)
            .unwrap_or_else(UnderReview::unreadable)
    }

    fn inline_remarks(
        &self,
        in_repo: &str,
        pull_request: &str,
    ) -> Option<Vec<adapter_traits::Remark>> {
        let gh = |gh: &GhForge| gh.inline_remarks(in_repo, pull_request);
        // The trailing digits of whatever address it is, as `gh` reads them.
        let Some(number) = pull_request.rsplit('/').next().and_then(numbered) else { return gh(&self.gh) };
        self.read(in_repo, |api, repository| review_state::inline_remarks(api, repository, number), gh)
    }

    fn base_head_on_the_forge(&self, in_repo: &str, base: &str) -> Option<String> {
        self.read(
            in_repo,
            |api, repository| ci::head(api, repository, base),
            |gh| gh.base_head_on_the_forge(in_repo, base),
        )
    }

    fn ci_runs_on(&self, in_repo: &str, commit: &str) -> Option<adapter_traits::CiRuns> {
        self.read(
            in_repo,
            |api, repository| ci::runs(api, repository, commit),
            |gh| gh.ci_runs_on(in_repo, commit),
        )
    }

    fn queue_commit_of(&self, in_repo: &str, base: &str, number: u64) -> Option<String> {
        self.read(
            in_repo,
            |api, repository| ci::queue_commit_of(api, repository, base, number),
            |gh| gh.queue_commit_of(in_repo, base, number),
        )
    }

    fn queue_runs(&self, in_repo: &str, base: &str) -> Option<adapter_traits::QueueRuns> {
        self.read(
            in_repo,
            |api, repository| queue_runs::queue_runs(api, repository, base),
            |gh| gh.queue_runs(in_repo, base),
        )
    }

    fn infra_failures(&self, in_repo: &str, commit: &str) -> Option<Vec<adapter_traits::InfraFailure>> {
        self.read(
            in_repo,
            |api, repository| queue_runs::infra_failures(api, repository, commit),
            |gh| gh.infra_failures(in_repo, commit),
        )
    }

    fn cancel_run(&self, in_repo: &str, run_id: u64) -> Result<(), String> {
        self.written(
            in_repo,
            |api, repository| queue_runs::cancel(api, repository, run_id),
            |gh| gh.cancel_run(in_repo, run_id),
            identity,
        )
    }

    fn ci_log(
        &self,
        in_repo: &str,
        run: &adapter_traits::CiRun,
    ) -> Option<adapter_traits::FromOutside> {
        self.read(
            in_repo,
            |api, repository| ci::log(api, repository, run),
            |gh| gh.ci_log(in_repo, run),
        )
    }

    fn merged_by(&self, in_repo: &str, commit: &str) -> Option<adapter_traits::MergedPull> {
        self.read(
            in_repo,
            |api, repository| ci::merged_by(api, repository, commit),
            |gh| gh.merged_by(in_repo, commit),
        )
    }

    fn merge_queue(&self, in_repo: &str, base: &str) -> Option<adapter_traits::MergeQueue> {
        self.read(
            in_repo,
            |api, repository| open_pulls::merge_queue(api, repository, base),
            |gh| gh.merge_queue(in_repo, base),
        )
    }

    fn open_pull_requests(&self, in_repo: &str, gate: &str) -> Option<adapter_traits::OpenPulls> {
        self.read(
            in_repo,
            |api, repository| open_pulls::open_pulls(api, repository, gate),
            |gh| gh.open_pull_requests(in_repo, gate),
        )
    }

    fn open_pull_request(
        &self,
        in_repo: &str,
        gate: &str,
        number: u64,
    ) -> Option<adapter_traits::OpenPull> {
        self.read(
            in_repo,
            |api, repository| open_pulls::open_pull(api, repository, gate, number),
            |gh| gh.open_pull_request(in_repo, gate, number),
        )
    }

    fn open_pull_requests_by(
        &self,
        in_repo: &str,
        gate: &str,
        author: &str,
    ) -> Option<adapter_traits::OpenPulls> {
        self.read(
            in_repo,
            |api, repository| open_pulls::open_pulls_of(api, repository, gate, author),
            |gh| gh.open_pull_requests_by(in_repo, gate, author),
        )
    }

    fn pull_reading(&self, in_repo: &str, gate: &str) -> Option<adapter_traits::FollowedPulls> {
        self.read(
            in_repo,
            |api, repository| reading::read(api, repository, gate),
            |gh| gh.pull_reading(in_repo, gate),
        )
    }

    fn pull_list(&self, in_repo: &str, gate: &str) -> Result<adapter_traits::FollowedPulls, Option<String>> {
        self.read_said(
            in_repo,
            |api, repository| reading::listed(api, repository, gate),
            |gh| gh.pull_list(in_repo, gate).ok(),
        )
    }

    fn followed_pull(
        &self,
        in_repo: &str,
        gate: &str,
        number: u64,
    ) -> Option<adapter_traits::FollowedPull> {
        self.read(
            in_repo,
            |api, repository| reading::followed(api, repository, gate, number),
            |gh| gh.followed_pull(in_repo, gate, number),
        )
    }

    fn forge_login(&self, in_repo: &str) -> Option<String> {
        self.read(in_repo, |api, _| open_pulls::forge_login(api), |gh| gh.forge_login(in_repo))
    }

    fn recently_merged_pull_requests(
        &self,
        in_repo: &str,
        base: &str,
        limit: usize,
    ) -> Option<adapter_traits::RecentlyMergedPulls> {
        self.read(
            in_repo,
            |api, repository| open_pulls::recently_merged(api, repository, base, limit),
            |gh| gh.recently_merged_pull_requests(in_repo, base, limit),
        )
    }

    fn pull_request_diff(
        &self,
        in_repo: &str,
        pull_request: &str,
    ) -> Option<adapter_traits::PullRequestDiff> {
        let gh = |gh: &GhForge| gh.pull_request_diff(in_repo, pull_request);
        let Some(number) = self.pull_number(in_repo, pull_request) else { return gh(&self.gh) };
        self.read(in_repo, |api, repository| diff::read(api, repository, number), gh)
    }

    fn rerun_failed(
        &self,
        in_repo: &str,
        pull_request: &str,
    ) -> Result<adapter_traits::Rerun, adapter_traits::NotRerun> {
        self.written_on_pull(
            in_repo,
            pull_request,
            readiness::rerun_failed,
            |gh| gh.rerun_failed(in_repo, pull_request),
            |said| adapter_traits::NotRerun { said },
        )
    }

    fn recorded_laps(
        &self,
        in_repo: &str,
        commit: &str,
    ) -> Result<adapter_traits::LapsOnForge, adapter_traits::NotAsked> {
        self.gh.recorded_laps(in_repo, commit)
    }

    fn file_issue(
        &self,
        in_repo: &str,
        title: &str,
        body: &str,
    ) -> Result<adapter_traits::FiledIssue, adapter_traits::NotFiled> {
        self.written(
            in_repo,
            |api, repository| opening::file(api, repository, title, body),
            |gh| gh.file_issue(in_repo, title, body),
            |said| adapter_traits::NotFiled { said },
        )
    }

    /// `gh`'s, whole: on a merge queue it enqueues, and `landing::why_not` reads the sentences
    /// `gh` refuses with.
    fn merge(&self, in_repo: &str, pull_request: &str) -> Result<Merged, NotMerged> {
        self.gh.merge(in_repo, pull_request)
    }

    fn enable_auto_merge(&self, in_repo: &str, pull_request: &str) -> Result<(), String> {
        self.written_on_pull(
            in_repo,
            pull_request,
            readiness::enable_auto_merge,
            |gh| gh.enable_auto_merge(in_repo, pull_request),
            identity,
        )
    }

    fn disable_auto_merge(&self, in_repo: &str, pull_request: &str) -> Result<(), String> {
        self.written_on_pull(
            in_repo,
            pull_request,
            readiness::disable_auto_merge,
            |gh| gh.disable_auto_merge(in_repo, pull_request),
            identity,
        )
    }

    fn dequeue(&self, in_repo: &str, pull_request: &str) -> Result<(), String> {
        self.written_on_pull(in_repo, pull_request, readiness::dequeue, |gh| gh.dequeue(in_repo, pull_request), identity)
    }

    fn pull_request_facts(
        &self,
        in_repo: &str,
        pull_request: &str,
    ) -> Option<adapter_traits::PullRequestFacts> {
        let gh = |gh: &GhForge| gh.pull_request_facts(in_repo, pull_request);
        let Some(number) = self.pull_number(in_repo, pull_request) else { return gh(&self.gh) };
        self.read(in_repo, |api, repository| standing::facts(api, repository, number), gh)
    }

    fn pull_request_standing(
        &self,
        in_repo: &str,
        pull_request: &str,
        gate: &str,
    ) -> Option<(adapter_traits::PullRequestFacts, adapter_traits::WhatTheForgeRan)> {
        let gh = |gh: &GhForge| gh.pull_request_standing(in_repo, pull_request, gate);
        let Some(number) = self.pull_number(in_repo, pull_request) else { return gh(&self.gh) };
        self.read(in_repo, |api, repository| review_state::standing(api, repository, number, gate), gh)
    }

    fn mark_ready(&self, in_repo: &str, pull_request: &str) -> Result<(), String> {
        self.written_on_pull(
            in_repo,
            pull_request,
            readiness::mark_ready,
            |gh| gh.mark_ready(in_repo, pull_request),
            identity,
        )
    }

    /// `gh`'s, whole, as [`merge`](Forge::merge) is: a rare rule write, and not worth a second path.
    fn request_reviewers(&self, in_repo: &str, pull_request: &str, reviewers: &[&str]) -> Result<(), String> {
        self.gh.request_reviewers(in_repo, pull_request, reviewers)
    }

    fn can_request_reviewers(&self) -> Result<(), String> {
        Ok(())
    }

    /// The API's alone: `gh` reads the same token, so where the API has none `gh` has none either.
    fn account_repositories(&self, most: usize) -> Result<adapter_traits::AccountRepositories, String> {
        account::repositories(&self.api, most).map_err(|failure| failure.to_act_on())
    }

    fn pull_request_page(
        &self,
        in_repo: &str,
        pull_request: &str,
    ) -> Option<adapter_traits::PullRequestPageFacts> {
        self.pull_request_page_said(in_repo, pull_request).ok()
    }

    fn pull_request_page_said(
        &self,
        in_repo: &str,
        pull_request: &str,
    ) -> Result<adapter_traits::PullRequestPageFacts, Option<String>> {
        let gh = |gh: &GhForge| gh.pull_request_page(in_repo, pull_request);
        let Some(number) = numbered(pull_request) else { return gh(&self.gh).ok_or(None) };
        self.read_said(in_repo, |api, repository| page::read(api, repository, number), gh)
    }

    fn pull_request_file_patch(
        &self,
        in_repo: &str,
        pull_request: &str,
        path: &str,
    ) -> Option<adapter_traits::FilePatch> {
        self.pull_request_patches(in_repo, pull_request)
            .map(|files| crate::pull_request_patch::folded(files, path))
    }

    fn pull_request_patches(
        &self,
        in_repo: &str,
        pull_request: &str,
    ) -> Option<Vec<adapter_traits::PatchedFile>> {
        let gh = |gh: &GhForge| gh.pull_request_patches(in_repo, pull_request);
        let Some(number) = numbered(pull_request) else { return gh(&self.gh) };
        self.read(in_repo, |api, repository| patches::read(api, repository, number).map(Some), gh)
    }

    fn pull_request_compare(
        &self,
        in_repo: &str,
        base: &str,
        head: &str,
    ) -> Option<adapter_traits::ComparedPatches> {
        self.read(
            in_repo,
            |api, repository| compare::read(api, repository, base, head),
            |gh| gh.pull_request_compare(in_repo, base, head),
        )
    }

    fn commit_patches(&self, in_repo: &str, commit: &str) -> Option<Vec<adapter_traits::PatchedFile>> {
        self.read(
            in_repo,
            |api, repository| compare::commit(api, repository, commit),
            |gh| gh.commit_patches(in_repo, commit),
        )
    }

    // Not yet read over the API: gh's, unchanged.
    fn pull_request_file_at(
        &self,
        in_repo: &str,
        pull_request: &str,
        path: &str,
        side: adapter_traits::FileSide,
    ) -> Option<adapter_traits::FileAt> {
        self.gh.pull_request_file_at(in_repo, pull_request, path, side)
    }

    fn pull_request_comments(&self, in_repo: &str, number: u64) -> Option<Vec<adapter_traits::PullComment>> {
        self.read(
            in_repo,
            |api, repository| comments::read(api, repository, number),
            |gh| gh.pull_request_comments(in_repo, number),
        )
    }

    fn write_pull_request(
        &self,
        in_repo: &str,
        pull_request: &str,
        write: &adapter_traits::PullRequestWrite,
    ) -> Result<(), String> {
        self.written_on_pull(
            in_repo,
            pull_request,
            |api, repository, number| reviewing::write(api, repository, number, pull_request, write),
            |gh| gh.write_pull_request(in_repo, pull_request, write),
            identity,
        )
    }

    fn pull_review_list(
        &self,
        in_repo: &str,
        ask: &adapter_traits::ReviewListAsk<'_>,
    ) -> Result<Vec<adapter_traits::ListedPull>, adapter_traits::ListFailure> {
        use adapter_traits::ListFailure;
        if self.on_github(in_repo).is_none() {
            return self.gh.pull_review_list(in_repo, ask);
        }
        match review_lists::read(&self.api, ask) {
            Ok(Some(rows)) => Ok(rows),
            Ok(None) => Err(ListFailure::Other("The search would not mean what it says.".to_string())),
            // `gh` holds its own sign-in; when it too has nothing, there is no token to speak of.
            Err(ApiFailure::NoToken(_)) => self.gh.pull_review_list(in_repo, ask).map_err(|_| ListFailure::NoToken(crate::github_api::NO_TOKEN_SAID.to_string())),
            Err(failure) => Err(failure.listed()),
        }
    }

    fn open_pulls_numbered(
        &self,
        in_repo: &str,
        login: &str,
        pulls: &[adapter_traits::NumberedPull],
    ) -> Option<Vec<adapter_traits::ListedPull>> {
        self.read(
            in_repo,
            |api, _| review_lists::numbered(api, login, pulls),
            |gh| gh.open_pulls_numbered(in_repo, login, pulls),
        )
    }

    fn resolve_review_thread(
        &self,
        in_repo: &str,
        thread: &str,
        resolved: bool,
    ) -> Result<bool, String> {
        self.written(
            in_repo,
            |api, _| reviewing::resolve(api, thread, resolved),
            |gh| gh.resolve_review_thread(in_repo, thread, resolved),
            identity,
        )
    }

    fn landing(&self, in_repo: &str, pull_request: &str) -> LandingOnTheForge {
        let gh = |gh: &GhForge| Some(gh.landing(in_repo, pull_request));
        let Some(number) = self.pull_number(in_repo, pull_request) else { return self.gh.landing(in_repo, pull_request) };
        self.read(in_repo, |api, repository| standing::landing(api, repository, pull_request, number), gh)
            .unwrap_or_else(crate::landing::unknown)
    }

    fn open_branch_for_review(
        &self,
        in_repo: &str,
        base: &str,
        branch: &str,
        title: &str,
        body: &str,
    ) -> Result<String, NotDelivered> {
        self.written(
            in_repo,
            |api, repository| opening::open_branch(api, repository, base, branch, title, body),
            |gh| gh.open_branch_for_review(in_repo, base, branch, title, body),
            |said| NotDelivered::of("the pull request", said),
        )
    }
}
