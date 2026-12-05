//! The places a project's window may draw in its bar, the three starting kinds, and the order a project keeps
//! (`values.look.places`). **A place is drawn only once its screen is built**: one the order names before then stays in
//! the order and is left out of the bar, so it appears where he put it when it lands.

/// One place the design names, built or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Known {
    pub id: &'static str,
    pub label: &'static str,
    pub glyph: &'static str,
    /// This build has a screen for it.
    pub built: bool,
}

const fn known(id: &'static str, label: &'static str, glyph: &'static str, built: bool) -> Known {
    Known { id, label, glyph, built }
}

/// Every place, in the order `+ Place` lists them.
pub const KNOWN: &[Known] = &[
    known("jobs", "Jobs", "box", true),
    known("dashboard", "Dashboard", "layout-dashboard", true),
    known("features", "Features", "library", true),
    known("since", "Since you looked", "eye", true),
    known("who", "Who's on what", "users", true),
    known("reviews", "Reviews", "git-pull-request", true),
    known("needs", "Needs you", "hand", false),
    known("walks", "Walks", "footprints", false),
    known("previews", "Previews", "monitor-play", false),
    known("design", "Design", "pen-tool", false),
    known("wiki", "Wiki", "book-open", false),
    known("areas", "Areas", "map", false),
    known("issues", "Issues", "circle-dot", false),
    known("health", "Health", "activity", false),
    known("versions", "Versions", "layers", false),
];

/// The place by its id, where this build knows it.
pub fn find(id: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|place| place.id == id)
}

/// The places of a project with none saved and no kind: the bar every window drew before places were per project.
pub const UNSAVED: &[&str] = &["jobs", "dashboard", "features", "since", "who", "reviews"];

/// How a project starts. **Picked once when the project is added**: it fills the places, the first page and the chips,
/// and nothing reads it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    ShipFast,
    Team,
    Prototypes,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::ShipFast, Kind::Team, Kind::Prototypes];

    pub fn title(self) -> &'static str {
        match self {
            Kind::ShipFast => "Ship fast with walks",
            Kind::Team => "Team work",
            Kind::Prototypes => "Prototypes",
        }
    }

    pub fn places(self) -> &'static [&'static str] {
        match self {
            Kind::ShipFast => &["needs", "jobs", "walks", "previews", "design", "features", "wiki", "dashboard"],
            Kind::Team => &["areas", "reviews", "issues", "health", "jobs", "wiki", "dashboard"],
            Kind::Prototypes => &["versions", "jobs"],
        }
    }

    pub fn first(self) -> &'static str {
        self.places()[0]
    }

    /// The kind's places and first page, as the project's file keeps them.
    pub fn kept(self) -> ipc::PlacesSet {
        ipc::PlacesSet { order: self.places().iter().map(|id| id.to_string()).collect(), first: Some(self.first().to_string()) }
    }

    /// The values a project of this kind is created with: its chips and its places.
    pub fn values(self) -> ipc::ValuesSet {
        let look = Some(ipc::LookSet { places: Some(self.kept()), ..ipc::LookSet::default() });
        let reviews = |plans: Option<&str>, pull_requests: Option<&str>, walks: Option<&str>| {
            Some(ipc::ReviewsSet { plans: plans.map(str::to_string), pull_requests: pull_requests.map(str::to_string), walks: walks.map(str::to_string) })
        };
        match self {
            Kind::ShipFast => ipc::ValuesSet { reviews: reviews(None, None, Some("review")), preview: Some(true), delivery: Some("auto_land".into()), look, ..ipc::ValuesSet::default() },
            Kind::Team => ipc::ValuesSet { pr_mode: ipc::PrMode::from_wire("draft"), reviews: reviews(Some("review_and_approve"), Some("review"), None), look, ..ipc::ValuesSet::default() },
            Kind::Prototypes => ipc::ValuesSet { versions: Some(3), preview: Some(true), look, ..ipc::ValuesSet::default() },
        }
    }
}

/// A project's order and first page: what it saved, else the bar every window drew before.
pub fn of(project: Option<&ipc::Project>) -> (Vec<String>, Option<String>) {
    let saved = project.and_then(|project| project.values.as_ref()?.look.as_ref()?.places.clone());
    match saved {
        Some(places) => (places.order, places.first),
        None => (UNSAVED.iter().map(|id| id.to_string()).collect(), Some(UNSAVED[0].to_string())),
    }
}

/// The page the window opens on: the first page where its screen is built and the window draws it, else the first such
/// place in the order, else Jobs.
pub fn opening(order: &[String], first: Option<&str>, drawn: impl Fn(&str) -> bool) -> &'static str {
    let built = |id: &str| find(id).filter(|place| place.built && drawn(place.id)).map(|place| place.id);
    first.and_then(built).or_else(|| order.iter().find_map(|id| built(id))).unwrap_or("jobs")
}

/// The order Customize saves: the bar's places as he left them, and each place the bar did not draw (no screen yet, or
/// none in this window) kept after the place it followed before, so it lands where he put it.
pub fn kept_order(before: &[String], drawn_before: &[&str], after: &[&str]) -> Vec<String> {
    let mut kept: Vec<String> = after.iter().map(|id| id.to_string()).collect();
    let mut follows: Option<&str> = None;
    for id in before {
        // A place he took out is no anchor: the next one follows whatever came before it.
        if drawn_before.contains(&id.as_str()) || kept.contains(id) {
            if kept.contains(id) {
                follows = Some(id);
            }
            continue;
        }
        let at = follows.and_then(|one| kept.iter().position(|kept| kept == one)).map_or(0, |at| at + 1);
        kept.insert(at, id.clone());
        follows = Some(id);
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn customize_keeps_the_places_with_no_screen_where_they_stood() {
        let before = order(Kind::ShipFast.places());
        let drawn = ["jobs", "features", "dashboard"];
        // He moves Dashboard first and takes out Features.
        let kept = kept_order(&before, &drawn, &["dashboard", "jobs"]);
        assert_eq!(kept, ["needs", "dashboard", "jobs", "walks", "previews", "design", "wiki"]);
        assert_eq!(kept_order(&before, &drawn, &drawn), before, "no change saves the same order");
        let added = kept_order(&order(&["jobs"]), &["jobs"], &["jobs", "reviews"]);
        assert_eq!(added, ["jobs", "reviews"]);
    }

    fn order(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn every_kinds_place_is_known() {
        for kind in Kind::ALL {
            for id in kind.places() {
                assert!(find(id).is_some(), "{} names {id}", kind.title());
            }
        }
    }

    #[test]
    fn the_window_opens_on_the_first_page_or_the_first_built_place_after_it() {
        let all = |_: &str| true;
        assert_eq!(opening(&order(&["reviews", "jobs"]), Some("jobs"), all), "jobs");
        // Needs you has no screen yet: Jobs is the first place after it that does.
        assert_eq!(opening(&order(Kind::ShipFast.places()), Some("needs"), all), "jobs");
        assert_eq!(opening(&order(Kind::Team.places()), Some("areas"), all), "reviews");
        assert_eq!(opening(&order(&["versions"]), Some("versions"), all), "jobs", "no built place at all opens on Jobs");
        assert_eq!(opening(&order(&["reviews", "dashboard"]), None, |id| id != "reviews"), "dashboard", "a place this window does not draw is passed over");
    }

    #[test]
    fn a_project_with_no_places_saved_draws_the_bar_from_before() {
        let (order, first) = of(None);
        assert_eq!(order, UNSAVED);
        assert_eq!(first.as_deref(), Some("jobs"));
    }
}
