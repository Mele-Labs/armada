//! The map of the Jobs below a Job, worked into what the card draws: which Jobs stand in which band, which grandchildren
//! nest in which box, and the words of each state. Fleet works the map out (`get_job_map`); this sorts it for the eye and
//! draws nothing, so what it says can be tested without a window. `job_map_draw.rs` draws it, twice: as the folded line
//! pinned under the thread's header and as the body of the Child Jobs tab.

use std::collections::HashSet;

use ipc::{JobMap, JobMapBand, JobMapEdge, JobMapNode, JobMapState, StartCondition};

use crate::look::{token, Token};

/// What the view keeps of the maps: whether each Job's card is open, and the maps of a mock scenario, which never change.
#[derive(Default)]
pub(super) struct MapState {
    /// The Jobs whose card is open under the header. Kept for the life of the view, so a card he opened is open when he is back.
    pub open: HashSet<String>,
    /// The maps a mock scenario shows, by the Job they are of.
    pub mock: Vec<JobMap>,
}

/// A box of the Now band: a Job, and the Jobs it started that run inside its box.
pub(super) struct Boxed<'a> {
    pub node: &'a JobMapNode,
    pub inside: Vec<&'a JobMapNode>,
}

/// The nodes of a map sorted into the bands of the card.
pub(super) struct Shape<'a> {
    pub now: Vec<Boxed<'a>>,
    pub next: Vec<&'a JobMapNode>,
    pub later: Vec<&'a JobMapNode>,
    pub done: Vec<&'a JobMapNode>,
}

/// Sort a map into its bands. A Job started by a Job that stands in Now is drawn inside that box, at any depth, unless it has
/// ended; every other node stands in the band Fleet gave it.
pub(super) fn shape(map: &JobMap) -> Shape<'_> {
    let root = map.session_id.as_str();
    let by_session = |id: &str| map.nodes.iter().find(|node| node.session_id.as_ref().is_some_and(|own| own.as_str() == id));
    // The top of a node's line of starters: the Job below the map's own Job that it came from.
    let head_of = |node: &JobMapNode| {
        let mut at = node;
        for _ in 0..map.nodes.len() {
            match by_session(at.parent.as_str()) {
                Some(above) if at.parent.as_str() != root => at = above,
                _ => break,
            }
        }
        at.id.clone()
    };
    let top = |node: &JobMapNode| node.parent.as_str() == root;
    let in_now = |node: &JobMapNode| top(node) && node.band == JobMapBand::Now;
    let mut shape = Shape { now: Vec::new(), next: Vec::new(), later: Vec::new(), done: Vec::new() };
    let mut nested: Vec<(&JobMapNode, String)> = Vec::new();
    for node in &map.nodes {
        if !top(node) && node.band != JobMapBand::Done && map.nodes.iter().any(|head| head.id == head_of(node) && in_now(head)) {
            nested.push((node, head_of(node)));
            continue;
        }
        match node.band {
            JobMapBand::Now => shape.now.push(Boxed { node, inside: Vec::new() }),
            JobMapBand::Next => shape.next.push(node),
            JobMapBand::Later => shape.later.push(node),
            JobMapBand::Done => shape.done.push(node),
        }
    }
    for (node, head) in nested {
        if let Some(boxed) = shape.now.iter_mut().find(|boxed| boxed.node.id == head) {
            boxed.inside.push(node);
        }
    }
    shape.next.sort_by_key(|node| node.order.unwrap_or(u32::MAX));
    shape
}

/// Every node in band order, which is the order of the dots of the folded line.
pub(super) fn in_band_order(map: &JobMap) -> Vec<&JobMapNode> {
    let rank = |band: JobMapBand| match band {
        JobMapBand::Now => 0,
        JobMapBand::Next => 1,
        JobMapBand::Later => 2,
        JobMapBand::Done => 3,
    };
    let mut all: Vec<&JobMapNode> = map.nodes.iter().collect();
    all.sort_by_key(|node| (rank(node.band), node.order.unwrap_or(u32::MAX)));
    all
}

/// The Job that asks the person, the first by the order they were started.
pub(super) fn asking(map: &JobMap) -> Option<&JobMapNode> {
    map.nodes.iter().find(|node| node.state == JobMapState::Asking)
}

/// The step name a node is on, from its workflow's track.
pub(super) fn step_of(node: &JobMapNode) -> Option<&str> {
    let track = node.track.as_ref()?;
    track.steps.get(track.current? as usize).map(String::as_str)
}

/// `Test library: Build`: the newest Job that is working and the step it is on, where it has one.
pub(super) fn newest_working(map: &JobMap) -> Option<String> {
    let node = map.nodes.iter().rev().find(|node| node.state == JobMapState::Working)?;
    Some(match step_of(node) {
        Some(step) => format!("{}: {step}", node.title),
        None => node.title.clone(),
    })
}

/// A state as its glyph draws it: the registry glyph, the hue of its frame and the words of its tooltip.
pub(super) fn state_look(state: JobMapState) -> (&'static str, Token, &'static str) {
    match state {
        JobMapState::Working => ("circle-dot", token::STATUS_RUNNING, "Working"),
        JobMapState::Stuck => ("circle-alert", token::STATUS_ESCALATED, "Stuck"),
        JobMapState::Asking => ("message-circle-question-mark", token::STATUS_AWAITING_REVIEW, "Asks you"),
        JobMapState::Paused => ("circle-pause", token::STATUS_NOT_STARTED, "Paused"),
        JobMapState::Held => ("play", token::STATUS_READY, "On its start card"),
        JobMapState::Queued => ("hourglass", token::STATUS_READY, "Queued"),
        JobMapState::Planned => ("circle-dashed", token::STATUS_NOT_STARTED, "Planned"),
        JobMapState::Merged => ("circle-check", token::STATUS_COMPLETED_SUCCESS, "Merged"),
        JobMapState::Ended => ("circle-check", token::STATUS_COMPLETED_SUCCESS, "Ended"),
    }
}

/// The label on an arrow, in the words of the condition it draws.
pub(super) fn condition_words(edge: &JobMapEdge) -> &'static str {
    match edge.condition {
        StartCondition::Ends => "ends",
        StartCondition::PrPushed => "PR pushed",
        StartCondition::PrLands => "lands",
        StartCondition::GroupDone { .. } => "group done",
        StartCondition::TaskDone { .. } => "task done",
    }
}

/// How long ago: `<1m`, `4m`, `1h 05m`.
pub(super) fn elapsed(since: &str, now: chrono::DateTime<chrono::Utc>) -> Option<String> {
    let then = chrono::DateTime::parse_from_rfc3339(since).ok()?;
    let minutes = (now - then.with_timezone(&chrono::Utc)).num_minutes().max(0);
    Some(match minutes {
        0 => "<1m".to_string(),
        1..=59 => format!("{minutes}m"),
        _ => format!("{}h {:02}m", minutes / 60, minutes % 60),
    })
}

/// The title of the Job an edge waits on: a node of the map, or the map's own Job.
pub(super) fn waited_on<'a>(map: &'a JobMap, edge: &JobMapEdge) -> &'a str {
    map.nodes.iter().find(|node| node.session_id.as_ref() == Some(&edge.from)).map(|node| node.title.as_str()).unwrap_or("This Job")
}

/// The edges that end at a node.
pub(super) fn into_node<'a>(map: &'a JobMap, node: &JobMapNode) -> Vec<&'a JobMapEdge> {
    map.edges.iter().filter(|edge| edge.to == node.id).collect()
}

/// A map as Fleet would answer for a Job that started the Jobs of a real afternoon: two running, one of them asking the
/// person and with a Job of its own inside; two queued behind them, one behind a Job that waits on the person; two groups
/// of the plan not yet handed to a Job; and one done.
pub(crate) mod fixture {
    use ipc::{JobMap, JobMapActivity, JobMapAsk, JobMapBand, JobMapEdge, JobMapNode, JobMapPull, JobMapPullState, JobMapState, JobMapTrack, SessionId, StartCondition};

    /// The Job the fixture is the map of.
    pub(crate) const PARENT: &str = "mock-19";

    fn steps() -> Vec<String> {
        ["Plan", "Build", "Check", "Land"].map(String::from).to_vec()
    }

    fn node(id: &str, parent: &str, title: &str, band: JobMapBand, state: JobMapState) -> JobMapNode {
        JobMapNode {
            id: id.into(),
            session_id: Some(SessionId::carried(id)),
            group: None,
            parent: SessionId::carried(parent),
            title: title.into(),
            band,
            state,
            order: None,
            track: None,
            activity: None,
            ask: None,
            pull: None,
        }
    }

    fn edge(from: &str, to: &str, condition: StartCondition, met: bool, held_on_you: bool) -> JobMapEdge {
        JobMapEdge { from: SessionId::carried(from), to: to.into(), condition, part: None, met, held_on_you }
    }

    /// `minutes` ago, as Fleet writes an instant.
    fn ago(minutes: i64) -> ipc::Instant {
        ipc::Instant::carried((chrono::Utc::now() - chrono::Duration::minutes(minutes)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
    }

    pub(crate) fn map() -> JobMap {
        let mut environments = node("env-job", PARENT, "Environments", JobMapBand::Now, JobMapState::Asking);
        environments.track = Some(JobMapTrack { steps: steps(), current: Some(1) });
        environments.activity = Some(JobMapActivity { text: "Reading the staging secrets".into(), since: Some(ago(9)) });
        environments.ask = Some(JobMapAsk { id: "env-ask".into(), text: "Should staging share the production secrets store?".into() });
        let mut vault = node("vault-job", "env-job", "Vault probe", JobMapBand::Now, JobMapState::Working);
        vault.track = Some(JobMapTrack { steps: steps(), current: Some(1) });
        let mut library = node("library-job", PARENT, "Test library", JobMapBand::Now, JobMapState::Working);
        library.track = Some(JobMapTrack { steps: steps(), current: Some(1) });
        library.activity = Some(JobMapActivity { text: "Writing the round tests".into(), since: Some(ago(4)) });
        library.pull = Some(JobMapPull { number: 4012, state: JobMapPullState::Running });
        let mut export = node("export-job", PARENT, "Billing export", JobMapBand::Next, JobMapState::Queued);
        export.order = Some(1);
        let mut audit = node("audit-job", PARENT, "Audit trail", JobMapBand::Next, JobMapState::Queued);
        audit.order = Some(2);
        let mut limits = node("plan:mock-19:limits", PARENT, "Rate limits", JobMapBand::Later, JobMapState::Planned);
        limits.session_id = None;
        limits.group = Some("limits".into());
        let mut sweep = node("plan:mock-19:sweep", PARENT, "Docs sweep", JobMapBand::Later, JobMapState::Planned);
        sweep.session_id = None;
        sweep.group = Some("sweep".into());
        let mut schema = node("schema-job", PARENT, "Schema cleanup", JobMapBand::Done, JobMapState::Merged);
        schema.pull = Some(JobMapPull { number: 3987, state: JobMapPullState::Merged });
        JobMap {
            session_id: SessionId::carried(PARENT),
            places: 2,
            nodes: vec![environments, vault, library, export, audit, limits, sweep, schema],
            edges: vec![
                edge("library-job", "export-job", StartCondition::PrLands, false, false),
                edge("env-job", "audit-job", StartCondition::PrPushed, false, true),
                edge("schema-job", "audit-job", StartCondition::Ends, true, false),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(nodes: &[&JobMapNode]) -> Vec<String> {
        nodes.iter().map(|node| node.title.clone()).collect()
    }

    #[test]
    fn the_nodes_stand_in_their_bands_and_a_grandchild_in_its_starters_box() {
        let map = fixture::map();
        let shape = shape(&map);
        assert_eq!(shape.now.iter().map(|boxed| boxed.node.title.as_str()).collect::<Vec<_>>(), ["Environments", "Test library"]);
        assert_eq!(titles(&shape.now[0].inside), ["Vault probe"]);
        assert!(shape.now[1].inside.is_empty());
        assert_eq!(titles(&shape.next), ["Billing export", "Audit trail"]);
        assert_eq!(titles(&shape.later), ["Rate limits", "Docs sweep"]);
        assert_eq!(titles(&shape.done), ["Schema cleanup"]);
    }

    #[test]
    fn a_grandchild_of_a_job_that_is_not_running_stands_in_its_own_band() {
        let mut map = fixture::map();
        map.nodes.iter_mut().find(|node| node.id == "env-job").unwrap().band = JobMapBand::Done;
        let shape = shape(&map);
        assert!(titles(&shape.done).contains(&"Environments".to_string()));
        assert_eq!(shape.now.iter().map(|boxed| boxed.node.title.as_str()).collect::<Vec<_>>(), ["Vault probe", "Test library"]);
    }

    #[test]
    fn the_dots_follow_the_bands_and_the_line_names_who_asks_and_the_newest_step() {
        let map = fixture::map();
        let order: Vec<&str> = in_band_order(&map).into_iter().map(|node| node.title.as_str()).collect();
        assert_eq!(order, ["Environments", "Vault probe", "Test library", "Billing export", "Audit trail", "Rate limits", "Docs sweep", "Schema cleanup"]);
        assert_eq!(asking(&map).map(|node| node.title.as_str()), Some("Environments"));
        assert_eq!(newest_working(&map).as_deref(), Some("Test library: Build"), "the last Job in the order they were started that works");
    }

    #[test]
    fn a_map_with_nobody_asking_names_no_one() {
        let mut map = fixture::map();
        map.nodes.iter_mut().for_each(|node| node.ask = None);
        map.nodes.iter_mut().filter(|node| node.state == JobMapState::Asking).for_each(|node| node.state = JobMapState::Working);
        assert!(asking(&map).is_none());
    }

    #[test]
    fn an_arrow_is_labelled_with_its_condition_and_a_wait_names_the_job_waited_on() {
        let map = fixture::map();
        let audit = map.nodes.iter().find(|node| node.id == "audit-job").unwrap();
        let edges = into_node(&map, audit);
        assert_eq!(edges.iter().map(|edge| (waited_on(&map, edge), condition_words(edge), edge.met, edge.held_on_you)).collect::<Vec<_>>(), [("Environments", "PR pushed", false, true), ("Schema cleanup", "ends", true, false)]);
    }

    #[test]
    fn elapsed_time_is_said_in_minutes_then_hours() {
        let now = chrono::DateTime::parse_from_rfc3339("2026-11-30T12:00:00Z").unwrap().with_timezone(&chrono::Utc);
        assert_eq!(elapsed("2026-11-30T11:56:10Z", now).as_deref(), Some("3m"));
        assert_eq!(elapsed("2026-11-30T11:59:50Z", now).as_deref(), Some("<1m"));
        assert_eq!(elapsed("2026-11-30T10:55:00Z", now).as_deref(), Some("1h 05m"));
        assert_eq!(elapsed("nonsense", now), None);
    }
}
