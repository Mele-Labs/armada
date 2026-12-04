//! What the fake forge says about one pull request, and what it was asked to
//! write on one. Its own file for `merging`'s reason: it is scripted through
//! `&self`, because nobody reads or readies a pull request until the Fleet
//! holding this fake exists.

use adapter_traits::{
    ComparedPatches, FileAt, FilePatch, FileSide, ListFailure, ListedPull, PatchedFile, PullRequestFacts, PullRequestPageFacts, PullRequestStanding, PullRequestWrite,
    Remark, ReviewList, ReviewListAsk, UnderReview,
};

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use super::{commit, Delivered, FakeVcs};

/// How long a review list read waits for the others it was told to arrive with.
const ALONE_FOR: Duration = Duration::from_secs(2);

/// Reads that answer only once `n` of them are in at once.
#[derive(Debug)]
pub(super) struct Together {
    arrived: Mutex<usize>,
    all_in: Condvar,
    n: usize,
}

impl Together {
    /// Whether the others came before [`ALONE_FOR`] was up.
    fn arrive(&self) -> bool {
        let mut arrived = self.arrived.lock().expect("not poisoned");
        *arrived += 1;
        self.all_in.notify_all();
        let (arrived, _) = self
            .all_in
            .wait_timeout_while(arrived, ALONE_FOR, |arrived| *arrived < self.n)
            .expect("not poisoned");
        *arrived >= self.n
    }
}

/// What the forge answers, and what the next write to it comes to.
#[derive(Debug, Clone)]
pub(super) struct PullRequests {
    /// `None` is the forge's silence, which is also the default.
    pub(super) facts: Option<PullRequestFacts>,
    /// The forge's reply to taking a pull request out of draft.
    pub(super) ready: Result<(), String>,
    /// The forge's reply to turning auto-merge off.
    pub(super) auto_merge_off: Result<(), String>,
    /// What the forge answers for a pull request's page. `None` is silence.
    pub(super) page: Option<PullRequestPageFacts>,
    /// The sentence the forge gives for a page it will not read, when it gives one.
    pub(super) page_said: Option<String>,
    /// A page for one pull request, by number, ahead of `page`. `None` is silence for that one.
    pub(super) pages: Vec<(String, Option<PullRequestPageFacts>)>,
    /// The paths the person's commits changed, and every history read asked: authors and count.
    pub(super) touched: Vec<String>,
    pub(super) touched_asked: Vec<(Vec<String>, usize)>,
    /// What the forge answers for one file's patch. `None` is silence.
    pub(super) file_patch: Option<FilePatch>,
    /// What the forge answers for every file's patch. `None` is silence.
    pub(super) patches: Option<Vec<PatchedFile>>,
    /// What the forge answers for a compare of two commits, by base and head. One not here is silent.
    pub(super) compared: Vec<((String, String), ComparedPatches)>,
    /// Every compare asked, as base and head.
    pub(super) compares_asked: Vec<(String, String)>,
    /// What the forge answers for one commit's files, by the commit as asked. One not here is silent.
    pub(super) commit_patches: Vec<(String, Vec<PatchedFile>)>,
    /// What the forge answers for one file whole, by path and side. One not here is silent.
    pub(super) file_at: Vec<((String, FileSide), FileAt)>,
    /// The forge's reply to a write on a pull request.
    pub(super) written: Result<(), String>,
    /// What the forge answers for each review list. A list with no entry is silent.
    pub(super) review_lists: Vec<(ReviewList, Vec<ListedPull>)>,
    /// Review list reads that answer only alongside the others.
    pub(super) review_lists_together: Option<Arc<Together>>,
    /// Held shut by `hold_review_lists`: every list read waits for it.
    pub(super) review_lists_held: Option<Arc<super::Hold>>,
    /// Why a list nobody scripted is silent. Absent is a plain silence.
    pub(super) review_lists_failure: Option<ListFailure>,
    /// The forge's reply to resolving or reopening a review thread.
    pub(super) thread_resolved: Result<(), String>,
    /// What the forge's facts become once a merge, a ready or an auto-merge is
    /// taken, as a real forge's would. A test that wants them to stay put
    /// scripts nothing.
    pub(super) follows_writes: bool,
    /// Held shut by `hold_reads_after_a_write`, and whether a write has been taken since.
    pub(super) hold_after_write: Option<Arc<super::Hold>>,
    pub(super) wrote: bool,
}

impl Default for PullRequests {
    fn default() -> PullRequests {
        PullRequests {
            facts: None,
            ready: Ok(()),
            auto_merge_off: Ok(()),
            page: None,
            page_said: None,
            pages: Vec::new(),
            touched: Vec::new(),
            touched_asked: Vec::new(),
            file_patch: None,
            patches: None,
            compared: Vec::new(),
            compares_asked: Vec::new(),
            commit_patches: Vec::new(),
            file_at: Vec::new(),
            written: Ok(()),
            review_lists: Vec::new(),
            review_lists_together: None,
            review_lists_held: None,
            review_lists_failure: None,
            thread_resolved: Ok(()),
            follows_writes: true,
            hold_after_write: None,
            wrote: false,
        }
    }
}

impl PullRequests {
    /// A write the forge took, as it would show on the next read.
    pub(super) fn took_ready(&mut self) {
        self.wrote = true;
        if let (true, Some(facts)) = (self.follows_writes, self.facts.as_mut()) {
            if facts.standing == PullRequestStanding::Draft {
                facts.standing = PullRequestStanding::Open;
            }
        }
    }

    pub(super) fn took_auto_merge(&mut self) {
        self.wrote = true;
        if let (true, Some(facts)) = (self.follows_writes, self.facts.as_mut()) {
            facts.auto_merge = true;
        }
    }

    pub(super) fn took_auto_merge_off(&mut self) {
        self.wrote = true;
        if let (true, Some(facts)) = (self.follows_writes, self.facts.as_mut()) {
            facts.auto_merge = false;
        }
    }

    pub(super) fn took_merge(&mut self) {
        self.wrote = true;
        if let (true, Some(facts)) = (self.follows_writes, self.facts.as_mut()) {
            facts.standing = PullRequestStanding::Merged;
        }
    }
}

impl FakeVcs {
    /// `Forge::enable_auto_merge`, and the forge showing it on the next read.
    pub(super) fn auto_merge_asked(&self, pull_request: &str) -> Result<(), String> {
        let answered = commit::auto_merge(self, pull_request);
        if answered.is_ok() {
            self.pull_requests
                .lock()
                .expect("not poisoned")
                .took_auto_merge();
        }
        answered
    }

    /// `Forge::disable_auto_merge`: recorded, answered as scripted, and shown on the next read.
    pub(super) fn auto_merge_withdrawn(&self, pull_request: &str) -> Result<(), String> {
        self.delivered
            .lock()
            .expect("not poisoned")
            .push(Delivered::AutoMergeOff {
                pull_request: pull_request.to_string(),
            });
        let mut forge = self.pull_requests.lock().expect("not poisoned");
        let answered = forge.auto_merge_off.clone();
        if answered.is_ok() {
            forge.took_auto_merge_off();
        }
        answered
    }

    /// `Forge::pull_request_facts`: recorded, then answered as scripted.
    pub(super) fn pull_request_read(&self, pull_request: &str) -> Option<PullRequestFacts> {
        let held = {
            let forge = self.pull_requests.lock().expect("not poisoned");
            forge.hold_after_write.clone().filter(|_| forge.wrote)
        };
        if let Some(held) = held {
            held.pass();
        }
        self.delivered
            .lock()
            .expect("not poisoned")
            .push(Delivered::ReadPullRequest {
                pull_request: pull_request.to_string(),
            });
        self.pull_requests
            .lock()
            .expect("not poisoned")
            .facts
            .clone()
    }

    /// `Forge::mark_ready`: recorded, then answered as scripted.
    pub(super) fn ready_asked(&self, pull_request: &str) -> Result<(), String> {
        self.delivered
            .lock()
            .expect("not poisoned")
            .push(Delivered::MarkedReady {
                pull_request: pull_request.to_string(),
            });
        let mut forge = self.pull_requests.lock().expect("not poisoned");
        let answered = forge.ready.clone();
        if answered.is_ok() {
            forge.took_ready();
        }
        answered
    }

    /// `Forge::request_reviewers`: recorded, then taken.
    pub(super) fn reviewers_asked(&self, pull_request: &str, reviewers: &[&str]) -> Result<(), String> {
        self.delivered.lock().expect("not poisoned").push(Delivered::RequestedReviewers {
            pull_request: pull_request.to_string(),
            reviewers: reviewers.iter().map(|one| one.to_string()).collect(),
        });
        Ok(())
    }

    /// `Forge::pull_request_page`: recorded, then answered as scripted.
    pub(super) fn page_read(&self, pull_request: &str) -> Option<PullRequestPageFacts> {
        self.delivered
            .lock()
            .expect("not poisoned")
            .push(Delivered::ReadPullRequestPage {
                pull_request: pull_request.to_string(),
            });
        let forge = self.pull_requests.lock().expect("not poisoned");
        match forge.pages.iter().find(|(number, _)| number == pull_request) {
            Some((_, page)) => page.clone(),
            None => forge.page.clone(),
        }
    }

    /// `Forge::pull_request_page_said`: the page as scripted, else the sentence said, else silence.
    pub(super) fn page_said_read(&self, pull_request: &str) -> Result<PullRequestPageFacts, Option<String>> {
        self.page_read(pull_request)
            .ok_or_else(|| self.pull_requests.lock().expect("not poisoned").page_said.clone())
    }

    /// `Vcs::paths_touched_by`: recorded, then answered as scripted.
    pub(super) fn history_read(&self, authors: &[String], commits: usize) -> Vec<String> {
        let mut forge = self.pull_requests.lock().expect("not poisoned");
        forge.touched_asked.push((authors.to_vec(), commits));
        forge.touched.clone()
    }

    /// `Forge::pull_request_file_patch`: recorded, then answered as scripted.
    pub(super) fn file_patch_read(&self, pull_request: &str, path: &str) -> Option<FilePatch> {
        self.delivered
            .lock()
            .expect("not poisoned")
            .push(Delivered::ReadPullRequestFilePatch {
                pull_request: pull_request.to_string(),
                path: path.to_string(),
            });
        self.pull_requests.lock().expect("not poisoned").file_patch.clone()
    }

    /// `Forge::pull_request_patches`: recorded, then answered as scripted.
    pub(super) fn patches_read(&self, pull_request: &str) -> Option<Vec<PatchedFile>> {
        self.delivered
            .lock()
            .expect("not poisoned")
            .push(Delivered::ReadPullRequestPatches {
                pull_request: pull_request.to_string(),
            });
        self.pull_requests.lock().expect("not poisoned").patches.clone()
    }

    /// `Forge::write_pull_request`: recorded, then answered as scripted.
    pub(super) fn write_asked(
        &self,
        pull_request: &str,
        write: &PullRequestWrite,
    ) -> Result<(), String> {
        self.delivered
            .lock()
            .expect("not poisoned")
            .push(Delivered::WroteOnPullRequest {
                pull_request: pull_request.to_string(),
                write: write.clone(),
            });
        self.pull_requests.lock().expect("not poisoned").written.clone()
    }

    /// `Forge::pull_review_list`: recorded, then answered as scripted. A list nobody
    /// scripted is the forge's silence, or the failure said for it with `now_review_lists_fail`.
    pub(super) fn review_list_read(&self, ask: &ReviewListAsk<'_>) -> Result<Vec<ListedPull>, ListFailure> {
        self.delivered
            .lock()
            .expect("not poisoned")
            .push(Delivered::AskedForReviewList {
                list: ask.list,
                login: ask.login.to_string(),
                repositories: ask.repositories.to_vec(),
            });
        let held = self.pull_requests.lock().expect("not poisoned").review_lists_held.clone();
        if let Some(held) = held {
            held.pass();
        }
        let together = self.pull_requests.lock().expect("not poisoned").review_lists_together.clone();
        let silent = || ListFailure::Other("Nothing was scripted for it.".to_string());
        if together.is_some_and(|together| !together.arrive()) {
            return Err(self.pull_requests.lock().expect("not poisoned").review_lists_failure.clone().unwrap_or_else(silent));
        }
        let forge = self.pull_requests.lock().expect("not poisoned");
        let Some(rows) = forge.review_lists.iter().find(|(list, _)| *list == ask.list) else {
            return Err(forge.review_lists_failure.clone().unwrap_or_else(silent));
        };
        Ok(rows.1.iter().take(ask.most).cloned().collect())
    }

    /// `Forge::resolve_review_thread`: recorded, then answered as scripted.
    pub(super) fn thread_resolution_asked(&self, thread: &str, resolved: bool) -> Result<bool, String> {
        self.delivered
            .lock()
            .expect("not poisoned")
            .push(Delivered::ResolvedReviewThread {
                thread: thread.to_string(),
                resolved,
            });
        self.pull_requests
            .lock()
            .expect("not poisoned")
            .thread_resolved
            .clone()
            .map(|()| resolved)
    }

    /// Say why every review list nobody scripted is not read: the rate limit, say.
    pub fn now_review_lists_fail(&self, failure: ListFailure) {
        self.pull_requests.lock().expect("not poisoned").review_lists_failure = Some(failure);
    }

    /// Say what the forge answers for one review list. Say nothing, and that list is silent.
    pub fn now_review_list(&self, list: ReviewList, rows: Vec<ListedPull>) {
        let mut forge = self.pull_requests.lock().expect("not poisoned");
        forge.review_lists.retain(|(held, _)| *held != list);
        forge.review_lists.push((list, rows));
    }

    /// Make one review list silent again, as a forge that stopped answering.
    pub fn review_list_silent(&self, list: ReviewList) {
        self.pull_requests.lock().expect("not poisoned").review_lists.retain(|(held, _)| *held != list);
    }

    /// Hold each review list read until `n` are being read at once. One left alone for two seconds
    /// is silent, which is what reading the lists one after another comes to.
    pub fn review_lists_answer_together(&self, n: usize) {
        let together = Together { arrived: Mutex::new(0), all_in: Condvar::new(), n };
        self.pull_requests.lock().expect("not poisoned").review_lists_together = Some(Arc::new(together));
    }

    /// Say that resolving or reopening a review thread is refused, in the forge's own sentence.
    pub fn resolving_a_thread_refuses(&self, said: &str) {
        self.pull_requests.lock().expect("not poisoned").thread_resolved = Err(said.to_string());
    }

    /// Every list the forge was asked for, in order, with the login and repositories asked.
    pub fn review_lists_asked(&self) -> Vec<(ReviewList, String, Vec<String>)> {
        self.delivered
            .lock()
            .expect("not poisoned")
            .iter()
            .filter_map(|it| match it {
                Delivered::AskedForReviewList {
                    list,
                    login,
                    repositories,
                } => Some((*list, login.clone(), repositories.clone())),
                _ => None,
            })
            .collect()
    }

    /// Every thread resolved or reopened, in order, with whether it was resolved.
    pub fn review_thread_resolutions(&self) -> Vec<(String, bool)> {
        self.delivered
            .lock()
            .expect("not poisoned")
            .iter()
            .filter_map(|it| match it {
                Delivered::ResolvedReviewThread { thread, resolved } => Some((thread.clone(), *resolved)),
                _ => None,
            })
            .collect()
    }

    /// Say what the forge shows on a pull request's page, or that it is silent.
    pub fn now_pull_request_page(&self, page: Option<PullRequestPageFacts>) {
        self.pull_requests.lock().expect("not poisoned").page = page;
    }

    /// Say why the forge will not show a page, in a sentence a person can act on.
    pub fn now_pull_request_page_said(&self, said: Option<String>) {
        self.pull_requests.lock().expect("not poisoned").page_said = said;
    }

    /// Say what the forge shows on one pull request's page, ahead of the page said for the rest.
    pub fn now_page_of_pull_request(&self, number: u64, page: Option<PullRequestPageFacts>) {
        let mut forge = self.pull_requests.lock().expect("not poisoned");
        forge.pages.retain(|(held, _)| *held != number.to_string());
        forge.pages.push((number.to_string(), page));
    }

    /// Say which paths the person's commits changed.
    pub fn now_paths_touched(&self, paths: &[&str]) {
        self.pull_requests.lock().expect("not poisoned").touched = paths.iter().map(|path| path.to_string()).collect();
    }

    /// Every history read asked, in order, as the authors named and the commits counted.
    pub fn paths_touched_asked(&self) -> Vec<(Vec<String>, usize)> {
        self.pull_requests.lock().expect("not poisoned").touched_asked.clone()
    }

    /// Say what the forge holds for a file's patch, or that it is silent.
    pub fn now_pull_request_file_patch(&self, patch: Option<FilePatch>) {
        self.pull_requests.lock().expect("not poisoned").file_patch = patch;
    }

    /// `Forge::pull_request_compare`: recorded, then answered as scripted.
    pub(super) fn compare_read(&self, base: &str, head: &str) -> Option<ComparedPatches> {
        let mut held = self.pull_requests.lock().expect("not poisoned");
        held.compares_asked.push((base.to_string(), head.to_string()));
        held.compared
            .iter()
            .find(|((from, to), _)| from == base && to == head)
            .map(|(_, answer)| answer.clone())
    }

    /// Say what the forge answers for a compare from `base` to `head`.
    pub fn now_pull_request_compare(&self, base: &str, head: &str, answer: ComparedPatches) {
        let mut held = self.pull_requests.lock().expect("not poisoned");
        held.compared.retain(|((from, to), _)| !(from == base && to == head));
        held.compared.push(((base.to_string(), head.to_string()), answer));
    }

    /// `Forge::commit_patches`: answered as scripted for that commit, else silent.
    pub(super) fn commit_patches_read(&self, commit: &str) -> Option<Vec<PatchedFile>> {
        let held = self.pull_requests.lock().expect("not poisoned");
        held.commit_patches.iter().find(|(named, _)| named == commit).map(|(_, files)| files.clone())
    }

    /// Say what the forge answers for one commit's files.
    pub fn now_commit_patches(&self, commit: &str, files: Vec<PatchedFile>) {
        let mut held = self.pull_requests.lock().expect("not poisoned");
        held.commit_patches.retain(|(named, _)| named != commit);
        held.commit_patches.push((commit.to_string(), files));
    }

    /// `Forge::pull_request_file_at`: answered as scripted for that path and side, else silent.
    pub(super) fn file_at_read(&self, path: &str, side: FileSide) -> Option<FileAt> {
        let held = self.pull_requests.lock().expect("not poisoned");
        held.file_at.iter().find(|((named, at), _)| named == path && *at == side).map(|(_, answer)| answer.clone())
    }

    /// Say what the forge answers for a file whole at one side of a pull request.
    pub fn now_pull_request_file_at(&self, path: &str, side: FileSide, answer: FileAt) {
        let mut held = self.pull_requests.lock().expect("not poisoned");
        held.file_at.retain(|((named, at), _)| !(named == path && *at == side));
        held.file_at.push(((path.to_string(), side), answer));
    }

    /// Every compare asked of the forge, as base and head.
    pub fn compares_asked(&self) -> Vec<(String, String)> {
        self.pull_requests.lock().expect("not poisoned").compares_asked.clone()
    }

    /// Say what the forge holds for every file's patch, or that it is silent.
    pub fn now_pull_request_patches(&self, files: Option<Vec<PatchedFile>>) {
        self.pull_requests.lock().expect("not poisoned").patches = files;
    }

    /// Say that a write on a pull request is refused, in the forge's own sentence.
    pub fn write_on_pull_request_refuses(&self, said: &str) {
        self.pull_requests.lock().expect("not poisoned").written = Err(said.to_string());
    }

    /// Every write the forge was asked to take, in order, with the pull request's number.
    pub fn pull_request_writes(&self) -> Vec<(String, PullRequestWrite)> {
        self.delivered
            .lock()
            .expect("not poisoned")
            .iter()
            .filter_map(|it| match it {
                Delivered::WroteOnPullRequest {
                    pull_request,
                    write,
                } => Some((pull_request.clone(), write.clone())),
                _ => None,
            })
            .collect()
    }

    /// A merge the forge took, as it shows on the next read.
    pub(super) fn pull_request_merged(&self) {
        self.pull_requests
            .lock()
            .expect("not poisoned")
            .took_merge();
    }

    /// Say what the forge shows of a pull request from now on, or that it is
    /// silent. **Writes taken afterwards show on the next read**, as a real
    /// forge's would: a merge makes it merged, a ready makes a draft open.
    pub fn now_pull_request(&self, facts: Option<adapter_traits::PullRequestFacts>) {
        self.pull_requests.lock().expect("not poisoned").facts = facts;
    }

    /// Say what the forge answers when auto-merge is asked for: `Err` is its
    /// own sentence. `&self`, as [`now_pull_request`](FakeVcs::now_pull_request).
    pub fn now_auto_merge(&self, answer: Result<(), String>) {
        self.delivery.lock().expect("not poisoned").auto_merge = answer;
    }

    /// Say that turning auto-merge off is refused, in the forge's own sentence.
    pub fn auto_merge_off_refuses(&self, said: &str) {
        self.pull_requests.lock().expect("not poisoned").auto_merge_off = Err(said.to_string());
    }

    /// How many times auto-merge was turned off.
    pub fn times_asked_to_stop_auto_merge(&self) -> usize {
        self.counted(|it| matches!(it, Delivered::AutoMergeOff { .. }))
    }

    /// Say that taking a pull request out of draft is refused, in the forge's
    /// own sentence.
    pub fn ready_refuses(&self, said: &str) {
        self.pull_requests.lock().expect("not poisoned").ready = Err(said.to_string());
    }

    /// How many times a pull request was taken out of draft.
    pub fn times_asked_to_ready(&self) -> usize {
        self.counted(|it| matches!(it, Delivered::MarkedReady { .. }))
    }

    /// How many times auto-merge was asked for.
    pub fn times_asked_for_auto_merge(&self) -> usize {
        self.counted(|it| matches!(it, Delivered::AutoMerge { .. }))
    }

    /// Say what the forge says about the open pull request: who has looked at
    /// it, what ran against it, what anybody wrote.
    ///
    /// `&self` for [`now_landed`](FakeVcs::now_landed)'s reason — nothing is
    /// reviewed until the Job that opened the pull request has finished, by
    /// which time the fake is inside a Fleet.
    pub fn now_under_review(&self, under_review: UnderReview) {
        self.delivery.lock().expect("not poisoned").under_review = under_review;
    }

    /// How many times the forge has been asked what is happening on an open
    /// pull request. **Counted apart from the merge question**, because the two
    /// ride one rotation and a test proving the sweep did not grow a second
    /// loop is counting these against those.
    pub fn times_asked_what_is_under_review(&self) -> usize {
        self.counted(|it| matches!(it, Delivered::AskedWhatIsUnderReview { .. }))
    }

    /// Say what the forge answers for inline diff comments. `&self` for
    /// [`now_under_review`](FakeVcs::now_under_review)'s reason.
    pub fn now_inline_remarks(&self, remarks: Option<Vec<Remark>>) {
        self.delivery.lock().expect("not poisoned").inline_remarks = remarks;
    }

    /// How many times the forge has been asked for inline comments — the
    /// query the sweep makes once per turn on an open pull request.
    pub fn times_asked_for_inline_remarks(&self) -> usize {
        self.counted(|it| matches!(it, Delivered::AskedForInlineRemarks { .. }))
    }
}
