//! What Fleet tells the owner of a pull request, against a scripted forge. The forge's words are
//! `adapters`' to assert; under test here is who is told what, when, and how many times: a hosted
//! Session, a terminal one and a Job, a hung job started again without a word, and a restart that
//! tells nobody twice.

use std::sync::Arc;
use std::time::Duration;

use adapter_traits::{CiState, FromOutside, PullQueue, RecentlyMerged, FollowedCheck, FollowedPull};
use api::{HostedSessions, Next, Sessions};
use ipc::{
    ManifestId, SendSessionMessage, SessionFact, SessionId, SessionOrigin, SessionReport, SessionRow, SessionVoice,
    SetWaitingFor, StartSession, TakeHeld, WaitingInput, WaitingSource,
};
use store::{AttachmentState, Holder, KeptAttachment};
use testkit::{Delivered, FakeVcs, FakeWorkProduct};

use crate::main_ci::{run, ONE};
use crate::main_fix::a_fleet_holding_bug;
use crate::session_host::{eventually, Shared, StandIn};
use fleet::daemon::Fleet;
use crate::slot_leases::{leased, released, By};
use fleet::test_support::tmp::TempDir;

pub type Hosted = Fleet;

pub const LOG_URL: &str = "https://forge.invalid/armada/actions/runs/9/job/31";

pub fn check(name: &str, state: CiState, required: bool) -> FollowedCheck {
    FollowedCheck {
        name: FromOutside::verbatim(name),
        state,
        required,
        hung: false,
        log_url: Some(FromOutside::verbatim(LOG_URL)),
    }
}

pub fn pull(number: u64, checks: Vec<FollowedCheck>) -> FollowedPull {
    FollowedPull {
        number,
        branch: FromOutside::verbatim(format!("armada/{number}")),
        url: FromOutside::verbatim(format!("https://forge.invalid/armada/pull/{number}")),
        author: None,
        head: Some(ONE.to_string()),
        conflicting: false,
        queue: PullQueue::Outside,
        checks,
        title: None,
        auto_merge: false,
        draft: false,
        approved: false,
    }
}

pub fn failing(number: u64) -> FollowedPull {
    pull(
        number,
        vec![
            check("test", CiState::Failed, false),
            check("ci", CiState::Failed, true),
        ],
    )
}

pub struct Rig {
    pub fleet: Arc<Hosted>,
    pub stand_in: Arc<StandIn>,
    pub _home: TempDir,
}

impl Rig {
    pub fn around(fleet: Hosted, stand_in: Arc<StandIn>, home: TempDir) -> Rig {
        Rig {
            fleet: Arc::new(fleet),
            stand_in,
            _home: home,
        }
    }

    pub fn manifest(&self) -> String {
        self.fleet
            .repositories()
            .first()
            .expect("served")
            .manifest()
            .id()
            .as_str()
            .to_string()
    }

    pub async fn reads(&self) {
        let served = self.fleet.repositories().served().remove(0);
        self.fleet.pulls_told(&served).await;
    }

    /// Fleet restarted: nothing it kept in memory survives, the store does.
    pub async fn restarts(&self) {
        *self.fleet.sweeping().lock().await = Default::default();
    }

    pub async fn holds(&self, holder: Holder, kind: &str, target: &str, state: AttachmentState) {
        let at = self.fleet.now().as_str().to_string();
        self.fleet
            .store()
            .lock()
            .await
            .attach(
                &KeptAttachment {
                    holder,
                    kind: kind.into(),
                    manifest_id: self.manifest(),
                    target: target.into(),
                    state,
                    detail: Default::default(),
                    since: at.clone(),
                    changed_at: at,
                },
                false,
            )
            .unwrap();
    }

    pub async fn a_hosted_session_on(&self, number: u64) -> String {
        let id = self
            .fleet
            .start_session(StartSession {
                project: None,
                manifest_id: ManifestId::carried(self.manifest()),
                title: None,
                model: None,
                effort: None,
                mode: None,
                root: None,
                fork: None,
                request: None,
                after: None,
                held: false,
                project_rows: Vec::new(),
                on_your_words: None,
                workflow: None,
            })
            .await
            .expect("started")
            .id;
        self.holds(
            Holder::session(id.as_str()),
            "pr",
            &number.to_string(),
            AttachmentState::Standing,
        )
        .await;
        id.as_str().to_string()
    }

    pub async fn a_terminal_session_on(&self, id: &str, number: u64) {
        self.fleet
            .report_session(SessionReport {
                harness: adapters::HOSTED_HARNESS.into(),
                session_id: SessionId::carried(id),
                fact: SessionFact::Started {
                    cwd: self
                        .fleet
                        .repositories()
                        .first()
                        .unwrap()
                        .root()
                        .to_string(),
                    title: None,
                    origin: SessionOrigin::Terminal,
                    mod_version: None,
                },
            })
            .await
            .unwrap();
        self.holds(
            Holder::session(id),
            "pr",
            &number.to_string(),
            AttachmentState::Standing,
        )
        .await;
    }

    pub async fn the_mod_asks(&self, id: &str) -> Vec<String> {
        self.fleet
            .take_held_messages(TakeHeld {
                session_id: id.into(),
                wait_ms: None,
            })
            .await
            .unwrap()
            .messages
    }

    pub async fn thread_of(&self, id: &str) -> Vec<SessionRow> {
        Arc::clone(&self.fleet)
            .get_session(SessionId::carried(id))
            .await
            .unwrap()
            .rows
    }

    pub async fn told(&self, recipient: &str, number: u64, cause: &str) -> bool {
        let root = self
            .fleet
            .repositories()
            .first()
            .unwrap()
            .root()
            .to_string();
        self.fleet
            .store()
            .lock()
            .await
            .pull_notice_kept(
                &root,
                number,
                if cause == "merged" { "" } else { ONE },
                cause,
                recipient,
            )
            .unwrap()
    }

    pub fn runs_sent_to_the_session(&self) -> Vec<String> {
        let started = self.stand_in.starts().len();
        (0..started)
            .flat_map(|at| self.stand_in.process(at).sent.lock().unwrap().clone())
            .collect()
    }
}

pub fn a_rig() -> Rig {
    let home = TempDir::new();
    let stand_in = Arc::new(StandIn::default());
    let fleet = a_fleet_holding_bug(&home, false).hosting_sessions_on(
        Arc::new(Shared(Arc::clone(&stand_in))),
        Duration::from_secs(600),
    );
    Rig::around(fleet, stand_in, home)
}

/// A rig whose repository holds `branch`, as one with the pull request's branch on it does.
pub fn a_rig_holding(branch: Option<&str>) -> Rig {
    let home = TempDir::new();
    let stand_in = Arc::new(StandIn::default());
    let mut fittings =
        crate::daemon::fittings(&home, FakeWorkProduct::changed(&["src/log.rs"]));
    fittings.noticing = fleet::noticing::Noticing::every(Duration::ZERO);
    if let Some(branch) = branch {
        fittings.vcs = std::sync::Arc::new(FakeVcs::new().with_ref_at(branch, ONE));
    }
    let fleet = Fleet::assembled(fittings).hosting_sessions_on(
        Arc::new(Shared(Arc::clone(&stand_in))),
        Duration::from_secs(600),
    );
    Rig::around(fleet, stand_in, home)
}

impl Rig {
    pub async fn a_session_that_worked(&self, id: &str, branch: &str, state: AttachmentState) {
        let root = self.fleet.repositories().first().unwrap().root().to_string();
        self.fleet
            .report_session(SessionReport {
                harness: adapters::HOSTED_HARNESS.into(),
                session_id: SessionId::carried(id),
                fact: SessionFact::Started {
                    cwd: root,
                    title: None,
                    origin: SessionOrigin::Terminal,
                    mod_version: None,
                },
            })
            .await
            .unwrap();
        self.holds(Holder::session(id), "branch", branch, state).await;
    }

    pub async fn holders_of_pull(&self, number: u64) -> Vec<String> {
        let manifest = self.manifest();
        self.fleet
            .store()
            .lock()
            .await
            .attachments_at("pr", &number.to_string(), Some(&manifest))
            .unwrap()
            .into_iter()
            .map(|row| row.holder.id)
            .collect()
    }
}

impl Rig {
    pub async fn claims(&self, id: &str, number: u64) -> Result<ipc::PullRequestClaimed, api::Refusal> {
        self.fleet
            .claim_pull_request(
                None,
                ipc::ClaimPullRequest {
                    number,
                    session_id: Some(SessionId::carried(id)),
                },
            )
            .await
    }

    pub async fn standing_holders_of_pull(&self, number: u64) -> Vec<String> {
        let manifest = self.manifest();
        self.fleet
            .store()
            .lock()
            .await
            .attachments_at("pr", &number.to_string(), Some(&manifest))
            .unwrap()
            .into_iter()
            .filter(|row| row.state == AttachmentState::Standing)
            .map(|row| row.holder.id)
            .collect()
    }
}

impl Rig {
    pub fn root(&self) -> String {
        self.fleet.repositories().first().unwrap().root().to_string()
    }

    /// A terminal Session reporting from `cwd`: its start, then the pull request it read there.
    pub async fn reports_from(&self, id: &str, cwd: &str, pull: Option<&str>) {
        let fact = |fact| SessionReport {
            harness: adapters::HOSTED_HARNESS.into(),
            session_id: SessionId::carried(id),
            fact,
        };
        self.fleet
            .report_session(fact(SessionFact::Started {
                cwd: cwd.into(),
                title: None,
                origin: SessionOrigin::Terminal,
                mod_version: None,
            }))
            .await
            .unwrap();
        for (kind, target) in [("branch", "armada/9"), ("pr", pull.unwrap_or(""))] {
            if target.is_empty() {
                continue;
            }
            self.fleet
                .report_session(fact(SessionFact::Attached {
                    attachment: ipc::AttachmentReport {
                        kind: kind.into(),
                        target: target.into(),
                        detail: Default::default(),
                    },
                }))
                .await
                .unwrap();
        }
    }

    pub async fn standing_of(&self, id: &str, kind: &str) -> Vec<(String, AttachmentState)> {
        self.fleet
            .store()
            .lock()
            .await
            .attachments_of(&Holder::session(id))
            .unwrap()
            .into_iter()
            .filter(|one| one.kind == kind)
            .map(|one| (one.target, one.state))
            .collect()
    }
}

pub fn written_by(mut pull: FollowedPull, login: &str) -> FollowedPull {
    pull.author = Some(FromOutside::verbatim(login));
    pull
}

/// A report a Job was started on, kept by the Job `reporter`, and the Job `fixer` that holds it.
pub async fn a_report_held_by(rig: &Rig, fixer: &str) -> String {
    let reporter = rig.a_hosted_session_on(900).await;
    let report = ipc::ReportBug {
        title: "Refresh drops the lease".into(),
        what: "The slot was unleased.".into(),
        steps: Vec::new(),
        errors: Vec::new(),
        logs: Vec::new(),
        session_id: Some(SessionId::carried(&reporter)),
    };
    let report_id = rig.fleet.report_bug(None, report).await.expect("reported").report_id;
    rig.holds(Holder::session(fixer), "report", &report_id, AttachmentState::Standing).await;
    report_id
}

pub fn merged_by(number: u64, author: Option<&str>, at: &str) -> RecentlyMerged {
    RecentlyMerged {
        number,
        title: FromOutside::verbatim("Keep the lease across a refresh"),
        branch: FromOutside::verbatim(format!("armada/{number}")),
        url: FromOutside::verbatim(format!("https://forge.invalid/armada/pull/{number}")),
        author: author.map(FromOutside::verbatim),
        merged_at: FromOutside::verbatim(at),
        commit: None,
    }
}

pub async fn merges_seen(rig: &Rig, merged: Vec<RecentlyMerged>) {
    rig.fleet.fake_vcs().main_ci.followed_are(Some(Vec::new()));
    rig.fleet.fake_vcs().main_ci.recently_merged_are(Some(merged));
    let served = rig.fleet.repositories().served().remove(0);
    rig.fleet.notice_merged(&served).await;
    rig.reads().await;
}

pub async fn reports_now(rig: &Rig) -> Vec<ipc::BugReport> {
    rig.fleet.list_bug_reports().await.expect("listed").reports
}
