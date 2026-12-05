//! The chips at the foot of a project's window: how its Jobs run, each one project value. **A chip reads and writes the
//! project's own value**: one the project does not set reads as off here, whatever Kit says.

use ipc::{PrMode, ReviewsSet, ValuesSet};

/// One chip, in the order the row draws them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    Walk,
    ApprovePlan,
    ReviewDiff,
    Draft,
    LandsItself,
    Preview,
    Versions,
}

/// How many versions the chip asks for when it is switched on.
pub const VERSIONS_ON: u8 = 3;

impl Chip {
    pub const ALL: [Chip; 7] = [Chip::Walk, Chip::ApprovePlan, Chip::ReviewDiff, Chip::Draft, Chip::LandsItself, Chip::Preview, Chip::Versions];

    pub fn id(self) -> &'static str {
        match self {
            Chip::Walk => "walk",
            Chip::ApprovePlan => "approve-plan",
            Chip::ReviewDiff => "review-diff",
            Chip::Draft => "draft",
            Chip::LandsItself => "lands-itself",
            Chip::Preview => "preview",
            Chip::Versions => "versions",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Chip::Walk => "A walk before it lands",
            Chip::ApprovePlan => "You approve the plan",
            Chip::ReviewDiff => "You review the diff",
            Chip::Draft => "Opens as a draft pull request",
            Chip::LandsItself => "Lands itself when checks pass",
            Chip::Preview => "You try it in your build",
            Chip::Versions => "Several versions side by side",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Chip::Walk => "footprints",
            Chip::ApprovePlan => "check",
            Chip::ReviewDiff => "file-diff",
            Chip::Draft => "git-pull-request",
            Chip::LandsItself => "git-merge",
            Chip::Preview => "monitor-play",
            Chip::Versions => "layers",
        }
    }

    /// The value the chip sets, as its tooltip names it.
    pub fn value(self) -> &'static str {
        match self {
            Chip::Walk => "reviews.walks",
            Chip::ApprovePlan => "reviews.plans",
            Chip::ReviewDiff => "reviews.pull_requests",
            Chip::Draft => "pr_mode",
            Chip::LandsItself => "delivery",
            Chip::Preview => "preview",
            Chip::Versions => "versions",
        }
    }

    pub fn on(self, values: &ValuesSet) -> bool {
        let review = |word: fn(&ReviewsSet) -> &Option<String>| values.reviews.as_ref().and_then(|set| word(set).as_deref());
        match self {
            Chip::Walk => review(|set| &set.walks) == Some("review"),
            Chip::ApprovePlan => review(|set| &set.plans) == Some("review_and_approve"),
            Chip::ReviewDiff => matches!(review(|set| &set.pull_requests), Some("review" | "review_and_approve")),
            Chip::Draft => values.pr_mode == PrMode::from_wire("draft"),
            Chip::LandsItself => values.delivery.as_deref() == Some("auto_land"),
            Chip::Preview => values.preview == Some(true),
            Chip::Versions => values.versions.is_some_and(|versions| versions > 1),
        }
    }

    /// The values with this chip switched to `on`. Off writes the plain opposite, so the project says it outright.
    pub fn set(self, values: &mut ValuesSet, on: bool) {
        match self {
            Chip::Walk => values.reviews.get_or_insert_with(ReviewsSet::default).walks = Some(if on { "review" } else { "off" }.into()),
            Chip::ApprovePlan => values.reviews.get_or_insert_with(ReviewsSet::default).plans = Some(if on { "review_and_approve" } else { "review" }.into()),
            Chip::ReviewDiff => values.reviews.get_or_insert_with(ReviewsSet::default).pull_requests = Some(if on { "review" } else { "off" }.into()),
            Chip::Draft => values.pr_mode = PrMode::from_wire(if on { "draft" } else { "ready" }),
            Chip::LandsItself => values.delivery = Some(if on { "auto_land" } else { "open_pr" }.into()),
            Chip::Preview => values.preview = Some(on),
            Chip::Versions => values.versions = Some(if on { VERSIONS_ON } else { 1 }),
        }
    }

    /// What the chip's tooltip says: the value it sets and what that value is now.
    pub fn said(self, values: &ValuesSet) -> String {
        let now = match self {
            Chip::Versions => values.versions.map_or("not set".to_string(), |versions| versions.to_string()),
            chip if chip.on(values) => "on".to_string(),
            _ => "off".to_string(),
        };
        format!("{}: {now}", self.value())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_chip_switched_on_reads_on_and_off_reads_off_and_leaves_the_others() {
        for chip in Chip::ALL {
            let mut values = ValuesSet::default();
            chip.set(&mut values, true);
            assert!(chip.on(&values), "{} on", chip.label());
            for other in Chip::ALL.into_iter().filter(|other| *other != chip) {
                assert!(!other.on(&values), "{} stays off when {} is switched", other.label(), chip.label());
            }
            chip.set(&mut values, false);
            assert!(!chip.on(&values), "{} off", chip.label());
        }
    }

    #[test]
    fn the_chips_read_the_values_the_design_names() {
        let mut values = ValuesSet::default();
        Chip::Versions.set(&mut values, true);
        assert_eq!(values.versions, Some(3));
        Chip::LandsItself.set(&mut values, true);
        assert_eq!(values.delivery.as_deref(), Some("auto_land"));
        Chip::ApprovePlan.set(&mut values, true);
        assert_eq!(values.reviews.as_ref().and_then(|set| set.plans.as_deref()), Some("review_and_approve"));
        assert_eq!(Chip::Versions.said(&values), "versions: 3");
    }
}
