//! A red main, fixed by one Job. **Fleet starts it whatever the Autopilot switch says** (the
//! owner's ruling of 13 Nov 2026, `.claude/decisions/2026-11-13-claims-store.md`): every reading of
//! main that finds a red no Job has taken starts one, once a red commit, and not where another Mac
//! already holds it. The press that answers a red main, `Fleet::red_fix_pressed`, is the same start.
//!
//! The claim is the one a Job takes with `take_main_red` (`crate::red_claim`), made for the new Job
//! before it is briefed, so a Fleet on another machine racing for the same red closes its own Job
//! unbriefed: first claim wins.

use std::sync::Arc;

use api::HostedSessions;
use ipc::{CloseSession, ManifestId, SessionId, SessionVoice, StartSession};
use store::{MainCi, TakenHow};

use crate::daemon::Fleet;
use crate::main_fix::brief_of;
use crate::red_claim::Taker;
use crate::repositories::Served;

const FLEET: &str = "Fleet";

fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

impl Fleet {
    /// Every served repository's red main that no Job has taken gets one fix Job, once a red commit.
    /// **No Autopilot gate**: a red is fixed, and a take that ended without a fix leaves the red to
    /// the band's buttons. Answers how many started.
    pub async fn reds_fixed(self: &Arc<Self>) -> usize {
        // Signed out, the Job could not act, and would hold the red from a Mac that can (armada-ajzo).
        if self.agent_sign_in().now().signed_out_since.is_some() {
            return 0;
        }
        let mut started = 0;
        for served in self.repositories().served() {
            let Ok((served, main)) = self.red_of(served.root()).await else { continue };
            let Some(red_at) = main.red_at.as_ref() else { continue };
            let taken = self.store().lock().await.main_fixes_of(&main.repository, red_at).is_ok_and(|takes| !takes.is_empty());
            if taken {
                continue;
            }
            if self.red_started(&served, &main, FLEET, "", false).await.is_some() {
                started += 1;
            }
        }
        started
    }

    /// A Job titled "Fix main" started on `main`'s red, the red claimed for it and its brief said in
    /// `by`'s name. **Nothing where the red is not free**, or the Job would not take its brief.
    /// `extra` is what the brief ends with, such as how the fix is to be got in. **`held` leaves the Job on its
    /// start card with the brief for the person**.
    pub async fn red_started(self: &Arc<Self>, served: &Served, main: &MainCi, by: &str, extra: &str, held: bool) -> Option<String> {
        self.red_is_free(main, false).await.ok()?;
        let started = self
            .start_session(StartSession {
                harness: None,
                project: None,
                manifest_id: ManifestId::carried(served.manifest().id().as_str()),
                title: Some("Fix main".to_string()),
                model: None,
                effort: None,
                mode: None,
                root: None,
                fork: None,
                request: None,
                after: None,
                held,
                project_rows: Vec::new(),
                on_your_words: None,
                workflow: None,
            })
            .await;
        let job = started.ok()?.id.as_str().to_string();
        let close = |job: &str| CloseSession { session_id: SessionId::carried(job) };
        if self.claim_red(main, &Taker::Session(job.clone()), false).await.is_err() {
            let _ = self.closed_and_parked(close(&job)).await;
            return None;
        }
        let facts = self.with_the_log(served, main, brief_of(main)).await;
        let said = format!("Main went red at {}.\n\n{facts}{extra}", short(main.red_commit()));
        let voice = SessionVoice::Session { id: by.to_lowercase(), title: by.to_string(), mac: None };
        let briefed = match held {
            true => self.held_with(&job, &said).await.is_ok(),
            false => self.first_message_from(&job, voice, &said).await.is_ok(),
        };
        if !briefed {
            self.release_red(main).await;
            let _ = self.closed_and_parked(close(&job)).await;
            return None;
        }
        self.recorded_session_take(main, &job, TakenHow::Dispatched, None).await;
        Some(job)
    }

    /// The red a press answers, where it is still `commit`'s and no Job holds it.
    pub async fn red_still(&self, manifest: &str, commit: &str) -> Option<(Served, MainCi)> {
        let served = self.served_named(Some(&ManifestId::carried(manifest))).ok()?;
        let (served, main) = self.red_of(served.root()).await.ok()?;
        if main.red_commit() != commit || self.taking(&main).await.is_some() {
            return None;
        }
        Some((served, main))
    }

    /// Whether `commit`'s red in `manifest` stands with no Job on it.
    pub async fn red_is_standing(&self, manifest: &str, commit: &str) -> bool {
        self.red_still(manifest, commit).await.is_some()
    }

}
