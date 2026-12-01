//! Fleet's side of a retro's live row: put on a hosted Session's thread while the retro is
//! written, and settled when a restart left one going. The row itself is `fleet_retro::live`.
//! `docs/concepts/retro.md`, *A Session's retro*.

use adapter_traits::{Ask, CallProgress};
use ipc::{RetroStage, SessionRow};
use tokio::time::Instant as Clock;

use fleet_retro::live::{Live, Progress, RESTARTED};
use crate::daemon::Fleet;
use crate::judging::Explaining;
use crate::judging::{said, watched, CallFailed};

impl Fleet {
    /// Put the row on a hosted Session's thread, at `stage`. **Called once a writing is
    /// accepted**, so a refused press adds none.
    pub(super) async fn retro_opened(&self, session: &str, stage: RetroStage) -> Live {
        let hosted = matches!(self.store().lock().await.hosting(session), Ok(Some(_)));
        if !hosted {
            return Live::none();
        }
        let id = format!("retro-{}", self.row_id(session));
        let progress = Progress::begin(id, self.instant(), stage);
        self.row_put(session, progress.row()).await;
        Live::on(session, progress)
    }

    pub(super) async fn retro_staged(&self, live: &mut Live, stage: RetroStage) {
        let Some(progress) = live.progress.as_mut() else {
            return;
        };
        if let Some(row) = progress.staged(stage, self.instant(), Clock::now()) {
            self.row_put(&live.session, row).await;
        }
    }

    /// The row's last word: kept, with its number, or not, with Fleet's.
    pub(super) async fn retro_closed<T>(
        &self,
        live: &mut Live,
        outcome: &Result<T, api::Refusal>,
        number: impl FnOnce(&T) -> i64,
    ) {
        let Some(progress) = live.progress.as_mut() else {
            return;
        };
        let row = match outcome {
            Ok(kept) => progress.written(number(kept), self.instant(), Clock::now()),
            Err(refused) => progress.failed(
                refused.error().message.clone(),
                self.instant(),
                Clock::now(),
            ),
        };
        self.row_put(&live.session, row).await;
    }

    /// The retro call. **Watched where the Session has a row**, and the unwatched call as
    /// before where it has none; the answer is the same either way.
    pub async fn retro_said(
        &self,
        live: &mut Live,
        explaining: &Explaining,
        ask: &Ask,
    ) -> Result<String, CallFailed> {
        let Some(progress) = live.progress.as_mut() else {
            return said(explaining.client.as_ref(), ask, explaining.budget).await;
        };
        let (tell, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let telling = move |frame: CallProgress| {
            let _ = tell.send(frame);
        };
        let call = watched(
            explaining.client.as_ref(),
            ask,
            explaining.budget,
            &telling,
            std::future::pending::<()>(),
        );
        tokio::pin!(call);
        let outcome = loop {
            let wake = progress.next_due();
            tokio::select! {
                out = &mut call => break out,
                Some(frame) = heard.recv() => progress.heard(frame),
                () = async {
                    match wake {
                        Some(at) => tokio::time::sleep_until(at).await,
                        None => std::future::pending().await,
                    }
                } => {}
            }
            if progress.due(Clock::now()) {
                let row = progress.sent(Clock::now());
                self.row_put(&live.session, row).await;
            }
        };
        while let Ok(frame) = heard.try_recv() {
            progress.heard(frame);
        }
        outcome
    }

    /// A thread as it is read: a `retro` row still going with no writing in this Fleet is one
    /// a restart left, and is kept and shown `failed`.
    pub async fn retro_rows_settled(
        &self,
        session: &str,
        rows: Vec<SessionRow>,
    ) -> Vec<SessionRow> {
        let going =
            |row: &SessionRow| matches!(row, SessionRow::Retro { stage, .. } if !stage.over());
        if !rows.iter().any(going)
            || self
                .hosts()
                .of(session)
                .writing_retro
                .load(std::sync::atomic::Ordering::Acquire)
        {
            return rows;
        }
        let since = self.instant();
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            match row {
                SessionRow::Retro {
                    id,
                    at,
                    stage,
                    characters,
                    ..
                } if !stage.over() => {
                    let gone = SessionRow::Retro {
                        id,
                        at,
                        stage: RetroStage::Failed,
                        stage_since: since.clone(),
                        characters,
                        items: Vec::new(),
                        retro: None,
                        why: Some(RESTARTED.to_string()),
                    };
                    self.row_put(session, gone.clone()).await;
                    out.push(gone);
                }
                other => out.push(other),
            }
        }
        out
    }
}
