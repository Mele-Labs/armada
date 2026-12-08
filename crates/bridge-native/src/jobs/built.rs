//! Where each Job's offered build stands against the running preview, as the Jobs list reads it: the same offers the
//! title bar and the In this build sheet read, matched to a Job by its id. A Job that offered nothing has no entry, so
//! a Job of a repository without a preview reads as it always has.

use std::collections::HashMap;

use crate::look::token;

use ipc::{FleetBuildReport, HeldOpenBy, PreviewOffers, PreviewState, PullRequestWait, SessionRecord};

/// One Job's newest offer against the running preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Built {
    /// The running preview holds it at its tip: he can try it now.
    In,
    /// Checked and ready, but the running preview does not hold it: Refresh preview brings it in.
    NotIn,
    /// Fleet is still merging it onto main and compiling it.
    Checking,
    /// Fleet's check failed it, with the first error or conflict where Fleet said one.
    Off(Option<String>),
}

impl Built {
    /// The row's second line while the Job stands Ready to try on this build.
    pub(super) fn said(&self) -> String {
        match self {
            Built::In => "In your preview: waits on your Looks good".into(),
            Built::NotIn => "Not in your preview yet: Refresh preview brings it in".into(),
            Built::Checking => "Checking that the build will work".into(),
            Built::Off(Some(why)) => format!("Off the preview list: {why}"),
            Built::Off(None) => "Off the preview list: Fleet's check failed it".into(),
        }
    }

    /// The word on the Preview card's chip, the glyph before it and the hue it wears. A build the running preview does not
    /// hold reads Building while Fleet rebuilds it.
    pub(super) fn chip(&self, building: bool) -> (&'static str, &'static str, crate::look::Token) {
        use crate::titlebar::offers::status_word;
        match self {
            Built::In => ("circle-check", status_word(PreviewState::Ready, true, building), token::STATUS_COMPLETED_SUCCESS),
            Built::NotIn if building => ("loader-circle", status_word(PreviewState::Ready, false, true), token::STATUS_RUNNING),
            Built::NotIn => ("refresh-cw", status_word(PreviewState::Ready, false, false), token::STATUS_AWAITING_REVIEW),
            Built::Checking => ("loader-circle", status_word(PreviewState::Checking, false, building), token::STATUS_RUNNING),
            Built::Off(_) => ("circle-x", status_word(PreviewState::Failed, false, building), token::STATUS_COMPLETED_FAILED),
        }
    }

    /// The tooltip of that chip: the full sentence.
    pub(super) fn chip_said(&self, building: bool) -> String {
        match self {
            Built::NotIn if building => "Your Mac is building the preview".into(),
            other => other.said(),
        }
    }
}

/// Where the preview's rebuild stands, as Fleet's build report and offers say it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Refresh {
    /// A rebuild is under way, from either Mac's press.
    pub(super) building: bool,
    /// Why the last rebuild did not take, in Fleet's words.
    pub(super) failed: Option<String>,
    /// The stage it has got to, for the key's tooltip.
    pub(super) stage: Option<String>,
}

/// The hue the Preview card wears, from the same reading as its state line.
pub(super) fn state_hue<'a>(rows: impl IntoIterator<Item = &'a Built>, refresh: &Refresh) -> crate::look::Token {
    let rows: Vec<&Built> = rows.into_iter().collect();
    if refresh.building {
        token::STATUS_RUNNING
    } else if refresh.failed.is_some() {
        token::STATUS_COMPLETED_FAILED
    } else if rows.iter().any(|built| matches!(built, Built::NotIn | Built::Off(_))) {
        token::STATUS_AWAITING_REVIEW
    } else if rows.iter().any(|built| matches!(built, Built::Checking)) {
        token::STATUS_RUNNING
    } else {
        token::STATUS_COMPLETED_SUCCESS
    }
}

/// The Preview card's state line: a rebuild first, then a failed one, then what the rows say. Never a count.
pub(super) fn state_said<'a>(rows: impl IntoIterator<Item = &'a Built>, refresh: &Refresh) -> String {
    if refresh.building {
        return "Building".into();
    }
    if let Some(why) = &refresh.failed {
        return format!("Refresh failed: {why}");
    }
    let rows: Vec<&Built> = rows.into_iter().collect();
    if rows.iter().any(|built| matches!(built, Built::NotIn | Built::Off(_))) {
        "Not in your preview yet".into()
    } else if rows.iter().any(|built| matches!(built, Built::Checking)) {
        "Checking".into()
    } else {
        "All in your preview".into()
    }
}

/// Each Job's newest offer, by the Job's id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Builds {
    by_job: HashMap<String, Built>,
    pub(super) refresh: Refresh,
}

impl Builds {
    /// The offers Fleet last listed, oldest first, so a Job's newer offer stands over its older one.
    pub(super) fn of(offers: Option<&PreviewOffers>) -> Builds {
        let mut by_job = HashMap::new();
        for one in offers.map(|offers| offers.offers.as_slice()).unwrap_or_default() {
            let built = match one.state {
                _ if one.in_build => Built::In,
                PreviewState::Checking => Built::Checking,
                PreviewState::Failed => Built::Off(one.why.clone()),
                PreviewState::Ready => Built::NotIn,
            };
            by_job.insert(one.session_id.as_str().to_string(), built);
        }
        // A restart under way leaves every offer `in_build` false, so a row reads Not in until the build is up.
        let building = offers.is_some_and(|offers| offers.restarting);
        Builds { by_job, refresh: Refresh { building, failed: None, stage: None } }
    }

    /// The same, with the build report's rebuild and failure: a Refresh from either Mac, and why the last one did not take.
    pub(super) fn with_build(mut self, report: Option<&FleetBuildReport>, macs: &[ipc::Mac]) -> Builds {
        if let Some(report) = report {
            let now = crate::titlebar::refreshing(report);
            self.refresh.building |= crate::titlebar::restarting(report);
            self.refresh.failed = report.failed.clone().filter(|_| !self.refresh.building);
            self.refresh.stage = now.map(|now| now.tip(macs));
        }
        self
    }

    pub(super) fn get(&self, job: &str) -> Option<&Built> {
        self.by_job.get(job)
    }
}

/// What keeps a Job open that is not him, said as the row's second line: its watch, a Job it started, its pull request.
/// None where nothing does. **The words the lead's board says** for the same fact (`leads::holds`).
pub(crate) fn held_said(job: &SessionRecord) -> Option<String> {
    Some(match job.held_open_by.first()? {
        HeldOpenBy::Watch { name } => format!("Waits on its watch {name}"),
        HeldOpenBy::Job { name } => format!("Waits on its Job {name}"),
        HeldOpenBy::PullRequest { number, on: PullRequestWait::Queue } => format!("Pull request #{number} in the merge queue"),
        HeldOpenBy::PullRequest { number, on: PullRequestWait::AutoMerge } => format!("Pull request #{number} merges once its Checks pass"),
        HeldOpenBy::PullRequest { number, on: PullRequestWait::Checks { .. } } => format!("Pull request #{number} waits on its Checks"),
    })
}
