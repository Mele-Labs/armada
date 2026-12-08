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
    /// A press on a card's stepper in flight, by Job: the number the map said before it and the number asked for. It draws until
    /// the map says anything else.
    pub places: std::collections::HashMap<String, (u8, u8)>,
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

impl<'a> Shape<'a> {
    /// Take the Job the thread is of out of the bands, to draw it first in its own: the node, wherever it stood.
    pub fn take(&mut self, job: &str) -> Option<&'a JobMapNode> {
        let is = |node: &JobMapNode| node.session_id.as_ref().is_some_and(|own| own.as_str() == job);
        if let Some(at) = self.now.iter().position(|boxed| is(boxed.node)) {
            return Some(self.now.remove(at).node);
        }
        for list in [&mut self.next, &mut self.later, &mut self.done] {
            if let Some(at) = list.iter().position(|node| is(node)) {
                return Some(list.remove(at));
            }
        }
        None
    }
}

/// The Jobs a map's own Job started itself, in band order: what the tree draws inside that Job's box. A Job those started stands
/// under its own starter in the map's own card, not here.
pub(super) fn started_here(map: &JobMap) -> Vec<&JobMapNode> {
    let root = map.session_id.as_str();
    in_band_order(map).into_iter().filter(|node| node.parent.as_str() == root).collect()
}

/// The most of a Job's own done Jobs the tree keeps a row for each; past it they fold into one row.
pub(super) const MOST_DONE_ROWS: usize = 3;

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

/// The most Jobs the folded line draws as a dot each. The open card still shows every Job.
pub(super) const MOST_DOTS: usize = 12;

/// What the folded line draws of a map: a dot for each Job still going, up to `MOST_DOTS`, a mark where more went uncounted,
/// and one mark for every Job that is done.
pub(super) struct Fold<'a> {
    /// The dots, in band order. The Job the thread is of is among them whatever its place.
    pub dots: Vec<&'a JobMapNode>,
    /// Live Jobs the dots leave out.
    pub more: bool,
    /// Some Job is done, so the line draws the done mark.
    pub done: bool,
}

/// Fold a map for the line. The Job the thread is of always has its dot: where the cut would drop it, it takes the last place.
/// A done Job draws no dot unless it is that Job.
pub(super) fn fold<'a>(map: &'a JobMap, this: Option<&str>) -> Fold<'a> {
    let ordered = in_band_order(map);
    let done = ordered.iter().any(|node| node.band == JobMapBand::Done);
    let mine = this.and_then(|id| ordered.iter().copied().find(|node| node.session_id.as_ref().is_some_and(|own| own.as_str() == id)));
    let live: Vec<&JobMapNode> = ordered.into_iter().filter(|node| node.band != JobMapBand::Done).collect();
    let mine_done = mine.is_some_and(|node| node.band == JobMapBand::Done);
    let mut dots: Vec<&JobMapNode> = live.iter().copied().take(MOST_DOTS - usize::from(mine_done)).collect();
    if let Some(node) = mine {
        if mine_done {
            dots.push(node);
        } else if !dots.iter().any(|dot| dot.id == node.id) {
            dots.pop();
            dots.push(node);
        }
    }
    let shown = dots.iter().filter(|dot| dot.band != JobMapBand::Done).count();
    Fold { more: live.len() > shown, dots, done }
}

/// The Job that asks the person, the first by the order they were started.
pub(super) fn asking(map: &JobMap) -> Option<&JobMapNode> {
    map.nodes.iter().find(|node| node.state == JobMapState::Asking)
}

/// The Job that started this one, as the `Started by` card names it: its id and its title. None where the Job was not started
/// or the starter has no title among the Jobs held, for a card never names a bare id.
pub(super) fn starter<'a>(record: &ipc::SessionRecord, find: impl Fn(&str) -> Option<&'a ipc::SessionRecord>) -> Option<(String, String)> {
    let parent = record.attachments.iter().find(|one| one.kind == "started_by")?.target.clone();
    let title = find(&parent)?.title.clone().filter(|title| !title.is_empty())?;
    Some((parent, title))
}

/// The step name a node is on, from its workflow's track.
pub(super) fn step_of(node: &JobMapNode) -> Option<&str> {
    let track = node.track.as_ref()?;
    track.steps.get(track.current? as usize).map(String::as_str)
}

/// `Deliver the child tab: Build`: the newest Job that is working and the step it is on, where it has one.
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
        JobMapState::Held => ("clock", token::STATUS_READY, "On its start card"),
        JobMapState::Queued => ("clock", token::STATUS_READY, "Queued"),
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

/// What a wait says on its chip: `Test library lands`, the Job waited on and the words of the condition, the plan's part after
/// it where the condition names one.
pub(super) fn wait_words(map: &JobMap, edge: &JobMapEdge) -> String {
    match edge.part.as_ref() {
        Some(part) => format!("{} {} {part}", waited_on(map, edge), condition_words(edge)),
        None => format!("{} {}", waited_on(map, edge), condition_words(edge)),
    }
}

/// The glyph of the Job an edge waits on, as its own box draws it; the map's own Job, which has no node, is the branch.
pub(super) fn waited_glyph(map: &JobMap, edge: &JobMapEdge) -> &'static str {
    map.nodes.iter().find(|node| node.session_id.as_ref() == Some(&edge.from)).map(|node| state_look(node.state).0).unwrap_or("git-branch")
}

/// The title of the Job an edge waits on: a node of the map, or the map's own Job.
pub(super) fn waited_on<'a>(map: &'a JobMap, edge: &JobMapEdge) -> &'a str {
    map.nodes.iter().find(|node| node.session_id.as_ref() == Some(&edge.from)).map(|node| node.title.as_str()).unwrap_or("This Job")
}

/// The edges that end at a node.
pub(super) fn into_node<'a>(map: &'a JobMap, node: &JobMapNode) -> Vec<&'a JobMapEdge> {
    map.edges.iter().filter(|edge| edge.to == node.id).collect()
}

/// The maps the mock Jobs carry, one per situation the card draws. `map` is the afternoon of a Job that started several: two
/// running, one of them asking the person and with a Job of its own inside; two queued behind them, one behind a Job that
/// waits on the person; two groups of the plan not yet handed to a Job; and one done. `trouble` is a Job whose Jobs are stuck,
/// paused, held on a start card, merged and ended with nothing to land; `capped` runs three at a time with one queued;
/// `all_done` has only Jobs that merged.
pub(crate) mod fixture {
    use ipc::{JobMap, JobMapActivity, JobMapAsk, JobMapBand, JobMapEdge, JobMapNode, JobMapPull, JobMapPullState, JobMapState, JobMapTrack, SessionId, StartCondition};

    /// The Job the fixture is the map of.
    pub(crate) const PARENT: &str = "mock-19";
    /// A Job `PARENT` started, which the map holds as a node.
    pub(crate) const CHILD: &str = "mock-22";
    /// The Jobs of the other situations: stuck, paused and held; a cap of three; only done. Their cards stand open, so a walk
    /// that opens one of them sees the card in the same press.
    pub(crate) const TROUBLE: &str = "mock-20";
    pub(crate) const CAPPED: &str = "mock-21";
    pub(crate) const ALL_DONE: &str = "mock-22";
    /// A Job that started sixty, and one of them: the line folds them into twelve dots, an ellipsis and one done mark.
    pub(crate) const REBUILD: &str = "mock-30";
    pub(crate) const REBUILD_CHILD: &str = "mock-31";
    /// A Job of the sixty that has Jobs of its own: the tree.
    pub(crate) const REBUILD_TREE: &str = "mock-32";

    /// The Jobs whose cards a mock scenario opens.
    pub(crate) fn open() -> std::collections::HashSet<String> {
        [TROUBLE, CAPPED, ALL_DONE].into_iter().map(String::from).collect()
    }

    /// Every map the mock scenario carries.
    pub(crate) fn maps() -> Vec<JobMap> {
        vec![map(), trouble(), capped(), all_done(), rebuild_map(), tree_map()]
    }

    fn merged(id: &str, parent: &str, title: &str, number: u64) -> JobMapNode {
        let mut done = node(id, parent, title, JobMapBand::Done, JobMapState::Merged);
        done.pull = Some(JobMapPull { number, state: JobMapPullState::Merged });
        done
    }

    fn working(id: &str, parent: &str, title: &str, doing: &str, minutes: i64, number: u64) -> JobMapNode {
        let mut running = node(id, parent, title, JobMapBand::Now, JobMapState::Working);
        running.track = Some(JobMapTrack { steps: steps(), current: Some(1) });
        running.activity = Some(JobMapActivity { text: doing.into(), since: Some(ago(minutes)) });
        running.pull = Some(JobMapPull { number, state: JobMapPullState::Running });
        running
    }

    fn trouble() -> JobMap {
        let mut worker = node("worker-job", TROUBLE, "Queue worker", JobMapBand::Now, JobMapState::Stuck);
        worker.track = Some(JobMapTrack { steps: steps(), current: Some(2) });
        worker.activity = Some(JobMapActivity { text: "No output for 14m, the test run has not returned".into(), since: Some(ago(14)) });
        worker.pull = Some(JobMapPull { number: 4021, state: JobMapPullState::Failed });
        let mut backoff = node("backoff-job", TROUBLE, "Backoff tuning", JobMapBand::Now, JobMapState::Paused);
        backoff.track = Some(JobMapTrack { steps: steps(), current: Some(1) });
        backoff.activity = Some(JobMapActivity { text: "Paused".into(), since: Some(ago(23)) });
        let mut store = node("store-job", TROUBLE, "Dead-letter store", JobMapBand::Next, JobMapState::Held);
        store.order = Some(1);
        let signing = merged("signing-job", TROUBLE, "Webhook signing", 4001);
        let replay = node("replay-job", TROUBLE, "Replay tool", JobMapBand::Done, JobMapState::Ended);
        JobMap { session_id: SessionId::carried(TROUBLE), places: 2, nodes: vec![worker, backoff, store, signing, replay], edges: Vec::new() }
    }

    fn capped() -> JobMap {
        let table = working("table-job", CAPPED, "Route table", "Moving the route table to the new matcher", 6, 4030);
        let middleware = working("middleware-job", CAPPED, "Middleware port", "Porting the auth middleware", 2, 4031);
        let paths = working("paths-job", CAPPED, "Path matcher", "Writing the wildcard tests", 11, 4032);
        let mut redirects = node("redirects-job", CAPPED, "Redirect rules", JobMapBand::Next, JobMapState::Queued);
        redirects.order = Some(1);
        JobMap {
            session_id: SessionId::carried(CAPPED),
            places: 3,
            nodes: vec![table, middleware, paths, redirects],
            edges: vec![edge("table-job", "redirects-job", StartCondition::PrLands, false, false)],
        }
    }

    fn all_done() -> JobMap {
        let nodes = [("Fixture loader", 3950), ("Cart totals", 3951), ("Promo codes", 3952), ("Receipt email", 3953), ("Address form", 3954), ("Tax table", 3955)]
            .into_iter()
            .enumerate()
            .map(|(at, (title, number))| merged(&format!("done-{at}"), ALL_DONE, title, number))
            .collect();
        JobMap { session_id: SessionId::carried(ALL_DONE), places: 2, nodes, edges: Vec::new() }
    }

    /// Sixty Jobs: fifty-two done, three running, one asking, two queued, two planned.
    pub(crate) fn rebuild_map() -> JobMap {
        const VERBS: [&str; 4] = ["Port", "Wire", "Check", "Draw"];
        const AREAS: [&str; 13] = ["Jobs list", "Thread header", "Composer", "Settings", "Doctor", "Cleanup", "Lessons", "Mods", "Palette", "Toasts", "Title bar", "Walk bar", "Terminal"];
        let mut nodes = vec![
            working(REBUILD_CHILD, REBUILD, "Fold the job map line", "Folding the dots into one mark", 4, 4150),
            working("rail-job", REBUILD, "Rail tab", "Narrowing the rail", 12, 4151),
            working(REBUILD_TREE, REBUILD, "Keymap source", "Reading actions.toml", 7, 4152),
        ];
        let mut asking = node("overlay-job", REBUILD, "Settings overlay", JobMapBand::Now, JobMapState::Asking);
        asking.track = Some(JobMapTrack { steps: steps(), current: Some(1) });
        asking.ask = Some(JobMapAsk { id: "overlay-ask".into(), text: "Should the overlay keep its last page?".into() });
        nodes.push(asking);
        for (at, title) in ["Account page", "Projects tab"].into_iter().enumerate() {
            let mut queued = node(&format!("queued-{at}"), REBUILD, title, JobMapBand::Next, JobMapState::Queued);
            queued.order = Some(at as u32 + 1);
            nodes.push(queued);
        }
        for (at, title) in ["Command palette", "Quick dispatch"].into_iter().enumerate() {
            let mut planned = node(&format!("plan:{REBUILD}:{at}"), REBUILD, title, JobMapBand::Later, JobMapState::Planned);
            planned.session_id = None;
            planned.group = Some(format!("later-{at}"));
            nodes.push(planned);
        }
        for at in 0..52 {
            let title = format!("{} {}", VERBS[at / AREAS.len()], AREAS[at % AREAS.len()]);
            nodes.push(if at % 5 == 0 { node(&format!("done-{at}"), REBUILD, &title, JobMapBand::Done, JobMapState::Ended) } else { merged(&format!("done-{at}"), REBUILD, &title, 4000 + at as u64) });
        }
        JobMap { session_id: SessionId::carried(REBUILD), places: 3, nodes, edges: Vec::new() }
    }

    /// What `REBUILD_TREE` started: one working, one stuck, one queued and two done.
    fn tree_map() -> JobMap {
        let mut reading = working("keys-read", REBUILD_TREE, "Read the action table", "Reading actions.toml", 5, 4160);
        reading.pull = None;
        let mut stuck = node("keys-bind", REBUILD_TREE, "Bind the palette keys", JobMapBand::Now, JobMapState::Stuck);
        stuck.activity = Some(JobMapActivity { text: "No output for 9m, the keymap test has not returned".into(), since: Some(ago(9)) });
        let mut queued = node("keys-settings", REBUILD_TREE, "Rebind in Settings", JobMapBand::Next, JobMapState::Queued);
        queued.order = Some(1);
        let nodes = vec![reading, stuck, queued, merged("keys-done-0", REBUILD_TREE, "Declare the actions", 4140), merged("keys-done-1", REBUILD_TREE, "Load the keymap source", 4141)];
        JobMap { session_id: SessionId::carried(REBUILD_TREE), places: 2, nodes, edges: vec![edge("keys-read", "keys-settings", StartCondition::PrLands, false, false)] }
    }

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
        // The Job the walk opens for the `Started by` card: its row in the Jobs list is this one.
        let mut library = node(CHILD, PARENT, "Deliver the child tab", JobMapBand::Now, JobMapState::Working);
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
                edge(CHILD, "export-job", StartCondition::PrLands, false, false),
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
        assert_eq!(shape.now.iter().map(|boxed| boxed.node.title.as_str()).collect::<Vec<_>>(), ["Environments", "Deliver the child tab"]);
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
        assert_eq!(shape.now.iter().map(|boxed| boxed.node.title.as_str()).collect::<Vec<_>>(), ["Vault probe", "Deliver the child tab"]);
    }

    #[test]
    fn the_dots_follow_the_bands_and_the_line_names_who_asks_and_the_newest_step() {
        let map = fixture::map();
        let order: Vec<&str> = in_band_order(&map).into_iter().map(|node| node.title.as_str()).collect();
        assert_eq!(order, ["Environments", "Vault probe", "Deliver the child tab", "Billing export", "Audit trail", "Rate limits", "Docs sweep", "Schema cleanup"]);
        assert_eq!(asking(&map).map(|node| node.title.as_str()), Some("Environments"));
        assert_eq!(newest_working(&map).as_deref(), Some("Deliver the child tab: Build"), "the last Job in the order they were started that works");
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
    fn a_started_job_names_its_starter_by_title_and_never_by_id() {
        let jobs = crate::mock::jobs("job-workflow").expect("the fixture decodes");
        let find = |id: &str| jobs.iter().find(|job| job.id.as_str() == id);
        let child = find(fixture::CHILD).expect("the mock Job the map holds");
        assert_eq!(starter(child, find), Some((fixture::PARENT.to_string(), "Move the review sheet into its own pane".to_string())));
        assert_eq!(starter(find(fixture::PARENT).expect("the parent"), find), None, "a Job nobody started has no starter");
        let mut untitled = jobs.clone();
        untitled.iter_mut().find(|job| job.id.as_str() == fixture::PARENT).expect("the parent").title = None;
        assert_eq!(starter(child, |id| untitled.iter().find(|job| job.id.as_str() == id)), None, "no title is known, so no card");
    }

    #[test]
    fn elapsed_time_is_said_in_minutes_then_hours() {
        let now = chrono::DateTime::parse_from_rfc3339("2026-11-30T12:00:00Z").unwrap().with_timezone(&chrono::Utc);
        assert_eq!(elapsed("2026-11-30T11:56:10Z", now).as_deref(), Some("3m"));
        assert_eq!(elapsed("2026-11-30T11:59:50Z", now).as_deref(), Some("<1m"));
        assert_eq!(elapsed("2026-11-30T10:55:00Z", now).as_deref(), Some("1h 05m"));
        assert_eq!(elapsed("nonsense", now), None);
    }

    #[test]
    fn sixty_jobs_fold_to_twelve_dots_an_ellipsis_and_one_done_mark() {
        let map = fixture::rebuild_map();
        assert_eq!(map.nodes.len(), 60);
        let folded = fold(&map, None);
        assert_eq!(folded.dots.len(), 8, "eight Jobs are still going, a dot each");
        assert!(folded.dots.iter().all(|node| node.band != JobMapBand::Done));
        assert!(!folded.more, "nothing is left out of eight");
        assert!(folded.done);
        let mut more = map.clone();
        let template = more.nodes[0].clone();
        for at in 0..10 {
            let mut extra = template.clone();
            extra.id = format!("extra-{at}");
            extra.session_id = Some(ipc::SessionId::carried(&extra.id));
            more.nodes.push(extra);
        }
        let folded = fold(&more, None);
        assert_eq!(folded.dots.len(), MOST_DOTS);
        assert!(folded.more);
        assert!(folded.dots.iter().all(|node| node.band != JobMapBand::Done), "a done Job draws no dot of its own");
    }

    #[test]
    fn the_job_the_thread_is_of_keeps_its_dot_past_the_cut() {
        let mut map = fixture::rebuild_map();
        let template = map.nodes[1].clone();
        for at in 0..10 {
            let mut extra = template.clone();
            extra.id = format!("extra-{at}");
            extra.session_id = Some(ipc::SessionId::carried(&extra.id));
            map.nodes.push(extra);
        }
        let last = map.nodes.iter().find(|node| node.id == "plan:mock-30:1").unwrap().clone();
        let mut mine = last.clone();
        mine.session_id = Some(ipc::SessionId::carried("mock-99"));
        mine.id = "mine".into();
        map.nodes.push(mine);
        let folded = fold(&map, Some("mock-99"));
        assert_eq!(folded.dots.len(), MOST_DOTS);
        assert_eq!(folded.dots.last().map(|node| node.id.as_str()), Some("mine"), "it takes the twelfth place");
        assert!(folded.more);
        let own_done = {
            let mut map = fixture::rebuild_map();
            map.nodes.iter_mut().find(|node| node.id == "done-1").unwrap().session_id = Some(ipc::SessionId::carried("mock-98"));
            map
        };
        let folded = fold(&own_done, Some("mock-98"));
        assert_eq!(folded.dots.last().map(|node| node.id.as_str()), Some("done-1"), "a done Job is a dot only where the thread is of it");
        assert!(folded.done);
    }

    #[test]
    fn the_done_mark_is_drawn_only_when_some_job_is_done() {
        let mut map = fixture::rebuild_map();
        assert!(fold(&map, None).done);
        map.nodes.retain(|node| node.band != JobMapBand::Done);
        assert!(!fold(&map, None).done);
        assert_eq!(fold(&map, None).dots.len(), 8);
    }
}
