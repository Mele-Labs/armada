//! A live Job that waits on another Job: it pauses when its turn ends, and Fleet resumes it when the condition holds
//! (`wait_on_job`, `clear_wait`; `docs/concepts/session/pausing-a-job.md`, *A wait on another Job*).
//!
//! Fleet sends the wait on the Job's record (`SessionRecord.live_wait`) with its own sentence, `said`, and this draws
//! that sentence as it is given. What lives here is what the screens share: the mark a row wears, the two steps of the
//! picker that sets a wait, the bodies of the two calls and the call itself.

use gpui::{App, SharedString};
use ipc::{LiveWait, LiveWaitStanding, SessionRecord, SessionState, StartCondition};

use crate::dropdown::{Entry, Row};
use crate::look::{token, Token};
use crate::titlebar::id_of;

/// The route a wait is set on. Fleet keeps it on the Mac that holds the Job.
pub const WAIT_ROUTE: &str = "/sessions/wait_on";

/// The route a wait is dropped on.
pub const CLEAR_ROUTE: &str = "/sessions/clear_wait";

/// Why the act is off where no other Job could be waited on.
pub const NO_OTHER: &str = "No other live Job on this Mac";

/// What the picker's second step answers when Esc goes back to the first.
pub const BACK: &str = "wait-back";

/// The wait as a row wears it: the clock and Fleet's sentence for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub standing: LiveWaitStanding,
    pub said: SharedString,
}

/// The mark a Job's row wears, or none for a Job that waits on nothing.
pub fn mark(wait: &LiveWait) -> Mark {
    Mark { standing: wait.standing, said: wait.said.clone().into() }
}

impl Mark {
    /// The wait paused the Job, so the clock stands where the pause mark would: the pause is the wait's.
    pub fn stands_for_pause(&self) -> bool {
        self.standing == LiveWaitStanding::Paused
    }

    /// Muted, as the pause mark is; a wait held back by an open walk takes the colour of a Job that is ready to go on.
    pub fn hue(&self) -> Token {
        match self.standing {
            LiveWaitStanding::HeldForWalk => token::STATUS_READY,
            LiveWaitStanding::Due | LiveWaitStanding::Paused | LiveWaitStanding::PausedByYou => token::FG_MUTED,
        }
    }
}

/// Whether a Job can be given a wait: one Fleet hosts that is live. A Job that ended has no turn to pause at.
pub fn offered(job: &SessionRecord) -> bool {
    job.hosted.is_some() && job.state == SessionState::Live
}

/// The Jobs the one named can wait on: the other live Jobs this Mac hosts.
pub fn others<'a>(jobs: &'a [SessionRecord], waiting: &str) -> Vec<&'a SessionRecord> {
    jobs.iter().filter(|job| job.id.as_str() != waiting && offered(job) && job.mac.is_none()).collect()
}

/// What a Job's menus offer of waits: Wait on a Job, off with why where it cannot be asked, and Clear the wait where the Job has one.
pub struct Offer {
    pub wait_off: Option<SharedString>,
    /// `Some` where the Job has a wait to clear, holding why clearing it is off.
    pub clear: Option<Option<SharedString>>,
}

/// A Job as the picker's first step lists it: its id, its title and where it works.
pub struct Choice {
    pub id: String,
    pub title: String,
    pub under: Option<String>,
}

/// The first step: the field that finds a Job, then each Job with its repository under the title.
pub fn job_entries(choices: &[Choice]) -> Vec<Entry> {
    let mut entries = vec![Entry::Search { label: "Find a Job", to_rule: false }];
    entries.extend(choices.iter().map(|choice| {
        let row = Row::new(id_of(format!("wait-job:{}", choice.id)), choice.title.clone()).icon("clock");
        Entry::Row(match &choice.under {
            Some(under) => row.under(under.clone()),
            None => row,
        })
    }));
    entries
}

/// The Job a first-step row names, and none for a row that is not one of the picker's.
pub fn job_of(row: &str) -> Option<&str> {
    row.strip_prefix("wait-job:")
}

/// The second step: what the wait lasts until. The Job chosen heads it, then Ends, PR pushed and PR lands, and one entry
/// for each group of its plan where it has one.
pub fn condition_entries(on: &SessionRecord, title: &str) -> Vec<Entry> {
    let mut entries = vec![Entry::Off { label: format!("Wait on {title}").into(), hint: "The Job waited on" }];
    entries.push(Entry::Row(Row::new("wait-when:ends", "Ends")));
    entries.push(Entry::Row(Row::new("wait-when:pushed", "PR pushed")));
    entries.push(Entry::Row(Row::new("wait-when:lands", "PR lands")));
    if let Some(plan) = on.plan.as_ref() {
        for group in &plan.groups {
            entries.push(Entry::Row(Row::new(id_of(format!("wait-when:group:{}", group.id)), format!("Group done: {}", group.title))));
        }
    }
    entries
}

/// The condition a second-step row names, and none for a row that is not one of the picker's.
pub fn condition_of(row: &str) -> Option<StartCondition> {
    match row.strip_prefix("wait-when:")? {
        "ends" => Some(StartCondition::Ends),
        "pushed" => Some(StartCondition::PrPushed),
        "lands" => Some(StartCondition::PrLands),
        other => other.strip_prefix("group:").map(|group| StartCondition::GroupDone { group: group.to_string() }),
    }
}

/// What is posted to `/sessions/wait_on`: `WaitOnJob`, naming the Job that waits.
pub fn wait_body(waiting: &str, on: &str, condition: StartCondition) -> Result<String, ipc::Unencodable> {
    ipc::encode(&ipc::WaitOnJob { session_id: Some(ipc::SessionId::carried(waiting.to_string())), on: on.to_string(), condition })
}

/// What is posted to `/sessions/clear_wait`: `ClearWait`, naming the Job that waits.
pub fn clear_body(waiting: &str) -> Result<String, ipc::Unencodable> {
    ipc::encode(&ipc::ClearWait { session_id: Some(ipc::SessionId::carried(waiting.to_string())) })
}

/// The wait a walk's stand-in for Fleet gives a Job: the Job waited on, the condition, and a sentence in the words Fleet
/// uses. Mock data only; a live Fleet sends its own.
pub fn stand_in(on: &SessionRecord, title: &str, condition: StartCondition) -> LiveWait {
    let until = match &condition {
        StartCondition::Ends => format!("{title} ends"),
        StartCondition::PrPushed => format!("{title} pushes a pull request"),
        StartCondition::PrLands => format!("{title} merges"),
        StartCondition::GroupDone { group } => {
            let part = on.plan.as_ref().and_then(|plan| plan.groups.iter().find(|one| &one.id == group)).map_or(group.as_str(), |one| one.title.as_str());
            format!("{title} finishes {part}")
        }
        StartCondition::TaskDone { task } => format!("{title} finishes {task}"),
    };
    LiveWait {
        on: ipc::SessionLink { id: on.id.clone(), title: title.to_string() },
        condition,
        pull: None,
        part_title: None,
        by: ipc::WaitBy::You,
        standing: LiveWaitStanding::Due,
        said: format!("Pauses when this turn ends, until {until}"),
    }
}

/// A wait asked of Fleet. It answers the Job's record and publishes it, so nothing is kept here; a refusal is said in a
/// toast in Fleet's own sentence.
pub fn post(port: Option<u16>, route: &'static str, body: Result<String, ipc::Unencodable>, cx: &mut App) {
    let Some(port) = port else {
        crate::toasts::tell("Fleet is not connected", cx);
        return;
    };
    let body = match body {
        Ok(body) => body,
        Err(why) => {
            crate::toasts::tell(format!("{why:?}"), cx);
            return;
        }
    };
    cx.spawn(async move |cx| {
        let answer = cx
            .background_executor()
            .spawn(async move {
                let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                runtime.block_on(crate::transport::post(port, route, body))
            })
            .await;
        let said = match answer {
            Ok((status, _)) if (200..300).contains(&status) => return,
            Ok((status, bytes)) => crate::refusal::Refusal::read("POST", route, status, &bytes).to_string(),
            Err(why) => why,
        };
        cx.update(|cx| crate::toasts::tell(said, cx));
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: &str) -> SessionRecord {
        crate::mock::jobs("job-waits").expect("the fixture decodes").into_iter().find(|job| job.id.as_str() == id).expect("a Job of the fixture")
    }

    fn rows(entries: &[Entry]) -> Vec<(&'static str, String)> {
        entries.iter().filter_map(|entry| match entry { Entry::Row(row) => Some((row.id, row.label.to_string())), _ => None }).collect()
    }

    #[test]
    fn a_wait_the_pause_is_the_waits_stands_in_place_of_the_pause_mark_and_the_rest_sit_beside_the_state() {
        let of = |standing| mark(&LiveWait { standing, ..stand_in(&job("mock-01"), "Fix", StartCondition::Ends) });
        assert!(of(LiveWaitStanding::Paused).stands_for_pause());
        assert!(!of(LiveWaitStanding::Due).stands_for_pause());
        assert!(!of(LiveWaitStanding::PausedByYou).stands_for_pause(), "his pause stays, and the clock sits beside it");
        assert!(!of(LiveWaitStanding::HeldForWalk).stands_for_pause());
    }

    #[test]
    fn the_mark_says_fleets_sentence_as_it_was_given() {
        let wait = LiveWait { said: "Paused until Fix login redirect merges".into(), ..stand_in(&job("mock-01"), "Fix", StartCondition::PrLands) };
        assert_eq!(mark(&wait).said, "Paused until Fix login redirect merges");
    }

    #[test]
    fn a_fixture_job_with_a_wait_gives_its_row_the_clock_and_its_tooltip() {
        let waiting = job("mock-01");
        let wait = waiting.live_wait.as_ref().expect("the fixture's first Job waits");
        assert_eq!(mark(wait).said, wait.said.as_str());
        assert!(job("mock-04").live_wait.is_none());
    }

    #[test]
    fn only_a_live_hosted_job_on_this_mac_can_be_waited_on_and_never_the_one_that_waits() {
        let mut jobs = crate::mock::jobs("job-waits").expect("the fixture decodes");
        let listed = |jobs: &[SessionRecord]| others(jobs, "mock-02").iter().map(|job| job.id.as_str().to_string()).collect::<Vec<_>>();
        assert!(!listed(&jobs).contains(&"mock-02".to_string()));
        assert!(listed(&jobs).iter().all(|id| jobs.iter().any(|job| job.id.as_str() == id && job.hosted.is_some() && job.state == SessionState::Live)));
        let first = listed(&jobs).first().cloned().expect("another Job is live");
        let held = jobs.iter_mut().find(|job| job.id.as_str() == first).expect("the Job");
        held.state = SessionState::Ended;
        assert!(!listed(&jobs).contains(&first), "an ended Job is not offered");
        let held = jobs.iter_mut().find(|job| job.id.as_str() != "mock-02" && job.hosted.is_some() && job.state == SessionState::Live).expect("another");
        let id = held.id.as_str().to_string();
        held.mac = Some("air".into());
        assert!(!listed(&jobs).contains(&id), "a Job on another Mac is not offered");
    }

    #[test]
    fn the_first_step_finds_a_job_and_lists_each_with_its_repository() {
        let choices = vec![
            Choice { id: "mock-01".into(), title: "Fix the merge line freshness chip".into(), under: Some("armada".into()) },
            Choice { id: "mock-04".into(), title: "Audit the docs index".into(), under: None },
        ];
        let entries = job_entries(&choices);
        assert!(matches!(entries.first(), Some(Entry::Search { label: "Find a Job", .. })));
        assert_eq!(rows(&entries), vec![("wait-job:mock-01", "Fix the merge line freshness chip".to_string()), ("wait-job:mock-04", "Audit the docs index".to_string())]);
        assert_eq!(job_of("wait-job:mock-04"), Some("mock-04"));
        assert_eq!(job_of("project:armada"), None);
    }

    #[test]
    fn the_second_step_offers_three_conditions_and_a_group_done_for_each_group_of_the_plan() {
        let planned = job("mock-01");
        let groups: Vec<String> = planned.plan.as_ref().expect("a plan").groups.iter().map(|group| format!("Group done: {}", group.title)).collect();
        let listed = rows(&condition_entries(&planned, "Fix the merge line freshness chip"));
        let labels: Vec<&str> = listed.iter().map(|row| row.1.as_str()).collect();
        assert_eq!(&labels[..3], ["Ends", "PR pushed", "PR lands"]);
        assert_eq!(labels[3..], groups.iter().map(String::as_str).collect::<Vec<_>>()[..]);
        let bare = rows(&condition_entries(&job("mock-04"), "Audit the docs index"));
        assert_eq!(bare.len(), 3, "a Job with no plan has no group to wait on");
    }

    #[test]
    fn a_second_step_row_names_its_condition() {
        assert_eq!(condition_of("wait-when:ends"), Some(StartCondition::Ends));
        assert_eq!(condition_of("wait-when:pushed"), Some(StartCondition::PrPushed));
        assert_eq!(condition_of("wait-when:lands"), Some(StartCondition::PrLands));
        assert_eq!(condition_of("wait-when:group:g2"), Some(StartCondition::GroupDone { group: "g2".into() }));
        assert_eq!(condition_of("wait-job:mock-01"), None);
    }

    #[test]
    fn the_wait_body_names_the_job_that_waits_the_one_waited_on_and_the_condition() {
        assert_eq!(wait_body("mock-02", "mock-01", StartCondition::PrLands).expect("encodes"), r#"{"session_id":"mock-02","on":"mock-01","condition":{"kind":"pr_lands"}}"#);
        assert_eq!(
            wait_body("mock-02", "mock-01", StartCondition::GroupDone { group: "g2".into() }).expect("encodes"),
            r#"{"session_id":"mock-02","on":"mock-01","condition":{"kind":"group_done","group":"g2"}}"#
        );
    }

    #[test]
    fn the_clear_body_names_the_job_that_waits() {
        assert_eq!(clear_body("mock-02").expect("encodes"), r#"{"session_id":"mock-02"}"#);
    }
}
