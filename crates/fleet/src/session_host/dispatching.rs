//! The person's dispatch (`dispatch_job`): the Job starts as he asked, and what follows it is sent into it. Parked ideas
//! are Fleet's own list (`parked_ideas`), kept from before, since a Bridge that is closed when one was parked has no list
//! to put it in.

use std::sync::Arc;

use api::{HostedSessions, Refusal};
use ipc::{DispatchJob, DispatchThen, JobDispatched, ParkedIdea, ParkedIdeas, SendSessionNotes, SessionId, SessionRecord, WireError};

use crate::daemon::Fleet;

impl Fleet {
    /// `dispatch_job`: a plain start.
    pub async fn job_dispatched(self: &Arc<Self>, dispatch: DispatchJob) -> Result<JobDispatched, Refusal> {
        let session = Box::pin(self.dispatch_started(dispatch)).await?;
        Ok(JobDispatched { session: Some(session), parked: None })
    }

    /// The Job `dispatch` makes, and what followed it sent into it.
    pub async fn dispatch_started(self: &Arc<Self>, dispatch: DispatchJob) -> Result<SessionRecord, Refusal> {
        let DispatchJob { start, then, .. } = dispatch;
        let record = Box::pin(Arc::clone(self).started_reading(start)).await?;
        self.dispatch_sent(&record.id, then).await;
        Ok(record)
    }

    /// `list_parked_ideas`.
    pub async fn parked_ideas_wire(&self) -> Result<ParkedIdeas, Refusal> {
        let kept = self.store().lock().await.parked_ideas().map_err(|why| self.ledger_fault(why))?;
        let mut ideas = Vec::new();
        for one in kept {
            match ipc::decode::<DispatchJob>("an idea kept for later", one.body.as_bytes()) {
                Ok(dispatch) => ideas.push(ParkedIdea { id: one.id, dispatch, at: one.created_at }),
                Err(why) => self.warned("an idea kept for later does not read", why.to_string()),
            }
        }
        Ok(ParkedIdeas { ideas })
    }

    /// `remove_parked_idea`.
    pub async fn parked_idea_removed(&self, id: &str) -> Result<ParkedIdeas, Refusal> {
        let removed = self.store().lock().await.remove_parked_idea(id).map_err(|why| self.ledger_fault(why))?;
        if !removed {
            let wire = WireError::raised("fleet.parked_idea_unknown", format!("no idea is kept for later under {id}"), self.run_id());
            return Err(Refusal::Unacceptable(wire));
        }
        self.parked_ideas_wire().await
    }

    /// `then`, sent into `session` in order. One that is refused is warned of and the rest go on.
    ///
    /// **Each send runs on a task of its own**, so it starts at the top of a worker's stack. Polled inline it ran
    /// beneath every layer of the router and the whole start, and a note's send overflowed the stack and aborted
    /// Fleet (21 Nov).
    async fn dispatch_sent(self: &Arc<Self>, session: &SessionId, then: Vec<DispatchThen>) {
        for send in then {
            let fleet = Arc::clone(self);
            let session = session.clone();
            let sent = tokio::spawn(async move {
                match send {
                    DispatchThen::Notes(notes) => fleet.send_session_notes(SendSessionNotes { session_id: session, notes }).await.map(|_| ()),
                    DispatchThen::Message(message) => fleet.send_session_message_aiming(message.to(session), None).await.map(|_| ()),
                }
            })
            .await;
            match sent {
                Ok(Ok(())) => {}
                Ok(Err(why)) => self.warned("what followed a dispatch was not sent", format!("{why:?}")),
                Err(why) => self.warned("what followed a dispatch was not sent", why.to_string()),
            }
        }
    }

}

