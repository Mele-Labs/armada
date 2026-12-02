//! What Fleet asks him itself, in no Job: the pick's request and how Fleet's answer reads. The rows are `list_to_review`'s
//! `fleet`, held by the connection; the Cockpit's Needs you draws and answers them.

use ipc::{AnswerFleetAsk, FleetAskAnswered, FleetAskKind};

use crate::refusal::Refusal;

/// `answer_fleet_ask`.
pub const ROUTE: &str = "/sessions/fleet_asks/answer";

/// The body of a pick: the row's id and the index of the option.
pub fn body(id: &str, choice: usize) -> Result<String, String> {
    let choice = u32::try_from(choice).map_err(|why| why.to_string())?;
    serde_json::to_string(&AnswerFleetAsk { id: id.to_string(), choice }).map_err(|why| why.to_string())
}

/// What a pick did, or the sentence to draw under the row: Fleet's own where it refused, else why the call failed.
pub fn answered(read: Result<(u16, Vec<u8>), String>) -> Result<FleetAskAnswered, String> {
    match read {
        Ok((status, bytes)) if (200..300).contains(&status) => ipc::decode::<FleetAskAnswered>("FleetAskAnswered", &bytes).map_err(|why| why.to_string()),
        Ok((status, bytes)) => Err(Refusal::read("POST", ROUTE, status, &bytes).to_string()),
        Err(why) => Err(why),
    }
}

/// The mark a kind of ask wears.
pub fn glyph_of(kind: FleetAskKind) -> &'static str {
    match kind {
        FleetAskKind::RedMain => "circle-x",
        FleetAskKind::ShortDisk => "hard-drive",
        FleetAskKind::NewPullRequest => "git-pull-request",
        FleetAskKind::RepositoryInNoProject => "folder",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_is_the_rows_id_and_the_index_of_the_option() {
        assert_eq!(body("disk:armada", 1).as_deref(), Ok(r#"{"id":"disk:armada","choice":1}"#));
    }

    #[test]
    fn a_pick_that_was_carried_out_says_the_job_it_started() {
        let started = answered(Ok((200, br#"{"started":"job-9"}"#.to_vec()))).expect("answered");
        assert_eq!(started.started.as_ref().map(|id| id.as_str()), Some("job-9"));
        assert_eq!(answered(Ok((200, b"{}".to_vec()))).expect("answered").started, None);
    }

    #[test]
    fn a_refusal_is_fleets_own_sentence() {
        let wire = br#"{"code":"fleet.fleet_ask_not_done","message":"Main is no longer red there.","run_id":"r","fields":{},"chain":[]}"#.to_vec();
        assert_eq!(answered(Ok((409, wire))), Err("Main is no longer red there.".to_string()));
        assert_eq!(answered(Err("connection refused".into())), Err("connection refused".to_string()));
    }
}
