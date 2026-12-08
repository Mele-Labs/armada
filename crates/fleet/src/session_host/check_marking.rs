//! `mark_check_finding`: a hosted session says what it did with one finding of the review tools a rule ran
//! on its pull request. `docs/practices/protocol/the-checks-a-rule-runs-on-a-pull-request.md`.
//!
//! **Fleet reads what it is told.** A commit it names is looked for on the pull request's branch as the
//! forge lists it, a finding id must be one the set holds, and nothing is kept until its tool has ended,
//! so a mark is never made against findings that are still coming. **A finding is marked where its tool last
//! ended**, so a mark after a re-run is the re-run's. The mark that ends a round moves it on (`crate::check_rounds`).

use api::Refusal;
use ipc::{CheckFindingMarked, FindingMark, MarkCheckFinding};

use crate::daemon::Fleet;

const REFUSED: &str = "fleet.check_finding_refused";
const RUNNING: &str = "fleet.check_set_running";
/// The longest `why` may be: one sentence.
const WHY_AT_MOST: usize = 280;

impl Fleet {
    /// Keep the mark and draw the set again. Refused unless the set has ended, the finding is one of its own,
    /// and a `fixed` commit is on the pull request's branch.
    pub async fn check_finding_marked(
        self: &std::sync::Arc<Self>,
        caller: Option<api::Caller>,
        mark: MarkCheckFinding,
    ) -> Result<CheckFindingMarked, Refusal> {
        let id = self.waiting_session(caller, mark.session_id.as_ref())?;
        let (session, _) = self.session_and_hosting(&id).await?;
        if session.state == store::SessionState::Ended {
            return Err(self.closed(&id));
        }
        let refused = |why: String| self.hosted_refusal(REFUSED, &why);
        let kept = match (mark.fixed.as_deref().map(str::trim), mark.for_owner, mark.disputed) {
            (Some(commit), false, false) if commit.len() >= 7 && commit.bytes().all(|byte| byte.is_ascii_hexdigit()) => FindingMark::Fixed { commit: commit.to_lowercase() },
            (Some(commit), false, false) => return Err(refused(format!("`{commit}` is not a commit: give at least seven hexadecimal characters"))),
            (None, true, false) => FindingMark::ForOwner,
            (None, false, true) => FindingMark::Disputed,
            _ => return Err(refused(String::from("say one of fixed with a commit, for_owner true or disputed true"))),
        };
        let why = mark.why.as_deref().map(str::trim).filter(|why| !why.is_empty()).map(str::to_string);
        if mark.why.is_some() && why.is_none() {
            return Err(refused(String::from("a why with nothing in it is not one")));
        }
        // The owner rules on a dispute from its reason, so one without a reason cannot be spelled.
        if kept == FindingMark::Disputed && why.is_none() {
            return Err(refused(String::from("a dispute says why the finding is wrong, in one sentence in why")));
        }
        if why.as_deref().is_some_and(|why| why.chars().count() > WHY_AT_MOST) {
            return Err(refused(format!("why is one sentence of at most {WHY_AT_MOST} characters")));
        }
        let sets: Vec<store::KeptCheckSet> = {
            let store = self.store().lock().await;
            let sets = store.check_sets_of(&id).map_err(|why| self.ledger_fault(why))?;
            sets.into_iter().filter(|set| set.number == mark.number).collect()
        };
        if sets.is_empty() {
            return Err(refused(format!("no review tools ran on #{} for this job", mark.number)));
        }
        // The finding is marked where its tool last ended, so a mark after a re-run is the re-run's.
        let set = match self.finding_located(&sets, &mark.finding, false).await {
            Ok((set, _)) => set,
            Err(true) => {
                return Err(Refusal::IllegalMove(ipc::WireError::raised(
                    RUNNING,
                    format!("a review tool of #{} is still going, and the job is told when the last ends", mark.number),
                    self.run_id(),
                )))
            }
            Err(false) => return Err(refused(format!("no finding {} in the review tools of #{}", mark.finding, mark.number))),
        };
        if let FindingMark::Fixed { commit } = &kept {
            self.commit_on_branch(&set.manifest_id, set.number, &set.head, commit).await.map_err(refused)?;
        }
        let (word, commit) = match &kept {
            FindingMark::Fixed { commit } => ("fixed", Some(commit.as_str())),
            FindingMark::Disputed => ("disputed", None),
            _ => ("for_owner", None),
        };
        let at = self.now().as_str().to_string();
        self.store()
            .lock()
            .await
            .keep_check_mark(set.id, &mark.finding, word, commit, why.as_deref(), &at)
            .map_err(|why| self.ledger_fault(why))?;
        self.check_set_drawn(&set).await;
        // The last mark of the round, or of a finding the owner sent back, may end it.
        self.check_round_advanced(&id, &set.manifest_id, set.number).await;
        Ok(CheckFindingMarked { number: mark.number, finding: mark.finding, mark: kept })
    }

    /// Whether `commit` is on the pull request's branch, as the forge lists the branch's commits.
    async fn commit_on_branch(&self, manifest: &str, number: u64, set_head: &str, commit: &str) -> Result<(), String> {
        let served = self.repositories().serving(manifest).ok_or("the repository is not served now")?;
        let page = self
            .forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root: &str| vcs.pull_request_page(root, &number.to_string()))
            .await
            .ok_or_else(|| format!("the forge would not list the commits of #{number}, so {} cannot be read", crate::review_runs::short(commit)))?;
        let wanted = &commit[..7];
        let heads = page.head.iter().map(String::as_str).chain(std::iter::once(set_head));
        if page.commits.iter().any(|line| line.sha.to_lowercase().starts_with(wanted)) || heads.into_iter().any(|head| head.to_lowercase().starts_with(wanted)) {
            return Ok(());
        }
        let cut = match page.omitted.commits {
            0 => String::new(),
            more => format!(" The forge listed the newest commits and left {more} out."),
        };
        Err(format!("{} is not a commit on the branch of #{number}.{cut}", crate::review_runs::short(commit)))
    }
}
