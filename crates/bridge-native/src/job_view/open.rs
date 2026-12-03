//! The work still open on a Job, which the Plan tab draws under its track since it took in Open: what has not landed,
//! an issue still open or a pull request not merged that no group still to finish works, and what Fleet is to do for
//! the Job.

use gpui::{div, prelude::*, AnyElement, Context, Role, SharedString};
use ipc::{FleetActState, SessionPlanGroup};

use super::now::{beat, lead, named, words};
use super::rows::tip;
use super::side::Stands;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};

impl JobView {
    /// What Fleet is to do for the Job, as another worker's beats are (`comingList`).
    fn fleet_coming(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let coming: Vec<AnyElement> = self
            .thread(id, cx)
            .iter()
            .flat_map(|held| held.head.fleet_acts.iter())
            .filter(|act| act.state == FleetActState::Coming)
            .map(|act| {
                let key = format!("fleet:{}", act.id);
                let said = words(look, act.said.clone(), token::FG_MUTED, false, false, false).id(SharedString::from(format!("open-fleet-said:{}", act.id)));
                let said = match act.why.clone() {
                    Some(why) => said.tooltip(tip(why)).into_any_element(),
                    None => said.into_any_element(),
                };
                labelled(named(&key, beat(look, lead(look, &key, "server", token::FG_SUBTLE, "Fleet", false), said, None, None)), Role::Group, act.said.clone()).into_any_element()
            })
            .collect();
        (!coming.is_empty()).then(|| labelled(div().id("open-fleet").flex().flex_col().pt(look.length(token::SPACE_2)).children(coming), Role::List, "Fleet").into_any_element())
    }

    /// What has not landed, then what Fleet is to do (`openMade`, `comingList`).
    pub(super) fn open_work(&self, id: &SharedString, job: &ipc::SessionRecord, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let place = super::side::placed(job);
        let held: Vec<&SessionPlanGroup> = job.plan.iter().flat_map(|plan| plan.groups.iter()).filter(|group| place(group) != Stands::Done).collect();
        let rows: Vec<AnyElement> = self.not_landed(job, &held, look, cx).into_iter().chain(self.fleet_coming(id, look, cx)).collect();
        (!rows.is_empty()).then(|| div().flex().flex_col().children(rows).into_any_element())
    }
}
