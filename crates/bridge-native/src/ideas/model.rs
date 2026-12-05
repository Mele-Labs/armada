//! What the Ideas tab draws, worked out from the rows Fleet holds: each idea as a line of the table or a card of the board,
//! the filter, the sort and the grouping, and where a dragged card lands. No window and no Fleet here, so every rule is tested.
//!
//! Fleet owns the facts (the stage, who moved it, what it links to). This file only orders and cuts them for the eye.

use std::collections::BTreeMap;

use ipc::{IdeaLink, IdeaStage, IdeaTest, MoveBy, ProjectHolder, ProjectRow, StageFact, SubProject};
use serde::{Deserialize, Serialize};

/// The stages, in the order the board's columns stand.
pub const STAGES: [IdeaStage; 7] = [IdeaStage::Idea, IdeaStage::Shaping, IdeaStage::Planned, IdeaStage::Building, IdeaStage::Landed, IdeaStage::InYourBuild, IdeaStage::Done];

/// The filter's stand-in for an idea that belongs to no sub project.
pub const NO_SUB_PROJECT: &str = "";

pub fn title(stage: IdeaStage) -> &'static str {
    match stage {
        IdeaStage::Idea => "Idea",
        IdeaStage::Shaping => "Shaping",
        IdeaStage::Planned => "Planned",
        IdeaStage::Building => "Building",
        IdeaStage::Landed => "Landed",
        IdeaStage::InYourBuild => "In your build",
        IdeaStage::Done => "Done",
    }
}

/// A word for an element id: `in-your-build`.
pub fn slug(stage: IdeaStage) -> &'static str {
    match stage {
        IdeaStage::Idea => "idea",
        IdeaStage::Shaping => "shaping",
        IdeaStage::Planned => "planned",
        IdeaStage::Building => "building",
        IdeaStage::Landed => "landed",
        IdeaStage::InYourBuild => "in-your-build",
        IdeaStage::Done => "done",
    }
}

/// Where the stage stands among the seven, first is 0.
pub fn rank(stage: IdeaStage) -> usize {
    STAGES.iter().position(|one| *one == stage).unwrap_or(0)
}

/// The stage before or after, none past either end.
pub fn neighbour(stage: IdeaStage, forward: bool) -> Option<IdeaStage> {
    let at = rank(stage);
    if forward {
        STAGES.get(at + 1).copied()
    } else {
        at.checked_sub(1).map(|before| STAGES[before])
    }
}

/// Where a card let go over a column goes: the column's stage, and nothing where it is the card's own.
pub fn drop_target(from: IdeaStage, onto: IdeaStage) -> Option<IdeaStage> {
    (from != onto).then_some(onto)
}

/// Who moved an idea last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mover {
    You,
    Fleet(StageFact),
    /// A Job proposed it and he confirmed it, by the Job's title.
    Job(String),
}

impl Mover {
    /// The name a card and a cell show.
    pub fn text(&self) -> String {
        match self {
            Mover::You => "You".to_string(),
            Mover::Fleet(_) => "Fleet".to_string(),
            Mover::Job(title) => title.clone(),
        }
    }

    /// What Fleet saw, for the tooltip of a move it made. Empty for the other two.
    pub fn fact(&self) -> String {
        let Mover::Fleet(fact) = self else { return String::new() };
        match fact {
            StageFact::Quiz { .. } => "A quiz round on the idea was answered".to_string(),
            StageFact::Design { .. } => "A design for it was written".to_string(),
            StageFact::PlanApproved { .. } => "A plan for it was approved".to_string(),
            StageFact::PullOpened { number, .. } => format!("Pull request #{number} opened"),
            StageFact::Merged { number, .. } => format!("Pull request #{number} merged"),
            StageFact::InBuild { build } => format!("The build {build} holds the merge"),
            StageFact::RoundSignedOff { round } => format!("Round {round} was signed off"),
            StageFact::JobStarted { .. } => "A Job started on it".to_string(),
            StageFact::JobFinished { .. } => "A Job that held it finished".to_string(),
            StageFact::JobLetGo { .. } => "A Job let go of it".to_string(),
        }
    }
}

/// The newest move, as the table's Last move cell and a card's foot read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    /// The move's id, which `undo_idea_move` names. A move he just made and Fleet has not answered has none.
    pub id: String,
    pub at: String,
    pub by: Mover,
}

/// What a chip on a row or a card says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chip {
    Pull(u64),
    Job(String),
}

impl Chip {
    pub fn text(&self) -> String {
        match self {
            Chip::Pull(number) => format!("#{number}"),
            Chip::Job(title) => title.clone(),
        }
    }
}

/// One idea: a task row, with what the table and the board show of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Idea {
    pub id: String,
    pub parent: Option<String>,
    pub title: String,
    pub stage: IdeaStage,
    /// A stage a Job proposed and nobody confirmed, with the Job's title.
    pub proposed: Option<(IdeaStage, String)>,
    pub moved: Option<Moved>,
    /// The sub project's id.
    pub sub_project: Option<String>,
    pub pulls: Vec<u64>,
    /// The Jobs it links to, by title.
    pub jobs: Vec<String>,
    pub test: Option<IdeaTest>,
    /// The Job that added it. None is him.
    pub added_by: Option<String>,
}

impl Idea {
    /// Pull requests first, then Jobs, as they were linked.
    pub fn chips(&self) -> Vec<Chip> {
        self.pulls.iter().map(|number| Chip::Pull(*number)).chain(self.jobs.iter().map(|title| Chip::Job(title.clone()))).collect()
    }

    pub fn added_text(&self) -> String {
        self.added_by.clone().unwrap_or_else(|| "You".to_string())
    }
}

fn holder_title(holder: &ProjectHolder) -> String {
    holder.title.clone().filter(|title| !title.trim().is_empty()).unwrap_or_else(|| "A Job".to_string())
}

/// The sub project an idea belongs to: the first, in the order Fleet lists them, whose Jobs or orchestrator hold it, added it
/// or are linked to it. The task row carries no sub project of its own.
pub fn sub_project_of(held_by: Option<&str>, added_by: Option<&str>, linked: &[&str], subs: &[SubProject]) -> Option<String> {
    let mut sessions: Vec<&str> = Vec::new();
    sessions.extend(held_by);
    sessions.extend(added_by);
    sessions.extend(linked.iter().copied());
    subs.iter()
        .find(|sub| sessions.iter().any(|session| sub.orchestrator.as_ref().is_some_and(|one| one.as_str() == *session) || sub.jobs.iter().any(|one| one.as_str() == *session)))
        .map(|sub| sub.id.clone())
}

/// The ideas of a project's rows, in the order Fleet keeps them.
pub fn ideas_of(rows: &[ProjectRow], subs: &[SubProject]) -> Vec<Idea> {
    rows.iter()
        .filter_map(|row| {
            let ProjectRow::Task { id, title, held_by, parent, pulls, stage, proposed, last_move, links, test, added_by, .. } = row else { return None };
            let jobs: Vec<(&str, String)> = links
                .iter()
                .filter_map(|link| match link {
                    IdeaLink::Job { session_id, title } => Some((session_id.as_str(), title.clone().filter(|text| !text.trim().is_empty()).unwrap_or_else(|| "A Job".to_string()))),
                    _ => None,
                })
                .collect();
            let linked: Vec<&str> = jobs.iter().map(|(session, _)| *session).collect();
            let sub_project = sub_project_of(held_by.as_ref().map(|holder| holder.session_id.as_str()), added_by.as_ref().map(|holder| holder.session_id.as_str()), &linked, subs);
            Some(Idea {
                id: id.clone(),
                parent: parent.clone(),
                title: title.clone(),
                stage: *stage,
                proposed: proposed.as_ref().map(|one| (one.stage, holder_title(&one.by))),
                moved: last_move.as_ref().map(|one| Moved {
                    id: one.id.clone(),
                    at: one.at.as_str().to_string(),
                    by: match &one.by {
                        MoveBy::Person => Mover::You,
                        MoveBy::Fleet { fact } => Mover::Fleet(fact.clone()),
                        MoveBy::Job { holder } => Mover::Job(holder_title(holder)),
                    },
                }),
                sub_project,
                pulls: pulls.iter().map(|pull| pull.number).collect(),
                jobs: jobs.into_iter().map(|(_, title)| title).collect(),
                test: *test,
                added_by: added_by.as_ref().map(holder_title),
            })
        })
        .collect()
}

// ---- what he sees: filter, sort, group -------------------------------------------------------------

/// A column of the table, which is also what the sort is by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Column {
    Title,
    Stage,
    SubProject,
    Links,
    LastMove,
    AddedBy,
}

impl Column {
    pub const ALL: [Column; 6] = [Column::Title, Column::Stage, Column::SubProject, Column::Links, Column::LastMove, Column::AddedBy];

    /// The header's words.
    pub fn title(self) -> &'static str {
        match self {
            Column::Title => "Title",
            Column::Stage => "Stage",
            Column::SubProject => "Sub project",
            Column::Links => "Links",
            Column::LastMove => "Last move",
            Column::AddedBy => "Added by",
        }
    }

    /// The word the sort button says after its colon.
    pub fn sorted_word(self) -> &'static str {
        match self {
            Column::Title => "title",
            Column::Stage => "stage",
            Column::SubProject => "sub project",
            Column::Links => "links",
            Column::LastMove => "moved",
            Column::AddedBy => "added by",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Column::Title => "title",
            Column::Stage => "stage",
            Column::SubProject => "sub-project",
            Column::Links => "links",
            Column::LastMove => "last-move",
            Column::AddedBy => "added-by",
        }
    }
}

/// What the table's lines are grouped by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    #[default]
    None,
    Stage,
    SubProject,
}

impl Group {
    pub const ALL: [Group; 3] = [Group::None, Group::Stage, Group::SubProject];

    pub fn word(self) -> &'static str {
        match self {
            Group::None => "none",
            Group::Stage => "stage",
            Group::SubProject => "sub project",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Group::None => "none",
            Group::Stage => "stage",
            Group::SubProject => "sub-project",
        }
    }
}

/// Table or board.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Table,
    Board,
}

/// What a view of the ideas keeps: the filter, the sort and the grouping. A saved view is a name over one of these and a mode.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Query {
    /// The stages shown. Empty is every stage.
    pub stages: Vec<IdeaStage>,
    /// The sub projects shown, by id, with [`NO_SUB_PROJECT`] for ideas that have none. Empty is all.
    pub sub_projects: Vec<String>,
    pub sort: Column,
    pub descending: bool,
    pub group: Group,
}

impl Default for Query {
    /// Everything not done, newest move first, in no groups.
    fn default() -> Self {
        Query { stages: not_done(), sub_projects: Vec::new(), sort: Column::LastMove, descending: true, group: Group::None }
    }
}

/// Every stage but the last.
pub fn not_done() -> Vec<IdeaStage> {
    STAGES[..6].to_vec()
}

impl Query {
    /// Whether an idea passes the two filters.
    pub fn shows(&self, idea: &Idea) -> bool {
        let stage = self.stages.is_empty() || self.stages.contains(&idea.stage);
        let sub = self.sub_projects.is_empty() || self.sub_projects.iter().any(|one| one == idea.sub_project.as_deref().unwrap_or(NO_SUB_PROJECT));
        stage && sub
    }

    /// The stage button's words.
    pub fn stage_word(&self) -> String {
        let mut stages = self.stages.clone();
        stages.sort_by_key(|stage| rank(*stage));
        stages.dedup();
        match stages.as_slice() {
            [] => "All stages".to_string(),
            [one] => title(*one).to_string(),
            many if *many == not_done().as_slice() => "Not done".to_string(),
            _ => "Some stages".to_string(),
        }
    }

    /// The sub project button's words, given the names of the sub projects.
    pub fn sub_project_word(&self, names: &[(String, String)]) -> String {
        match self.sub_projects.as_slice() {
            [] => "All sub projects".to_string(),
            [one] if one == NO_SUB_PROJECT => "No sub project".to_string(),
            [one] => names.iter().find(|(id, _)| id == one).map_or_else(|| "A sub project".to_string(), |(_, name)| name.clone()),
            _ => "Some sub projects".to_string(),
        }
    }

    pub fn sort_word(&self) -> String {
        format!("Sort: {}", self.sort.sorted_word())
    }

    pub fn group_word(&self) -> String {
        format!("Group: {}", self.group.word())
    }

    /// The column pressed in the header: the sort moves to it, or turns over where it was already the one.
    pub fn sorted_by(&mut self, column: Column) {
        if self.sort == column {
            self.descending = !self.descending;
        } else {
            self.sort = column;
            // Time reads newest first, the rest from the start of the alphabet.
            self.descending = column == Column::LastMove;
        }
    }

    /// A stage turned on or off in the filter.
    pub fn toggle_stage(&mut self, stage: IdeaStage) {
        let mut now: Vec<IdeaStage> = if self.stages.is_empty() { STAGES.to_vec() } else { self.stages.clone() };
        if let Some(at) = now.iter().position(|one| *one == stage) {
            now.remove(at);
        } else {
            now.push(stage);
        }
        now.sort_by_key(|one| rank(*one));
        // Every stage on is no filter; none on would show nothing, which is a filter nobody means.
        self.stages = if now.len() == STAGES.len() || now.is_empty() { Vec::new() } else { now };
    }

    /// A sub project turned on or off in the filter, given every id there is to turn on.
    pub fn toggle_sub_project(&mut self, id: &str, every: &[String]) {
        let mut now: Vec<String> = if self.sub_projects.is_empty() { every.to_vec() } else { self.sub_projects.clone() };
        if let Some(at) = now.iter().position(|one| one == id) {
            now.remove(at);
        } else {
            now.push(id.to_string());
        }
        let all_on = every.iter().all(|one| now.contains(one));
        self.sub_projects = if all_on || now.is_empty() { Vec::new() } else { now };
    }
}

/// The names of the sub projects by id, for the sort and the group heads: `(id, name)`.
pub type Names = [(String, String)];

fn name_of(id: Option<&str>, names: &Names) -> String {
    id.and_then(|id| names.iter().find(|(one, _)| one == id).map(|(_, name)| name.clone())).unwrap_or_default()
}

fn compare(column: Column, a: &Idea, b: &Idea, names: &Names) -> std::cmp::Ordering {
    match column {
        Column::Title => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
        Column::Stage => rank(a.stage).cmp(&rank(b.stage)),
        Column::SubProject => {
            // An idea with none sorts after the named ones, and first where the sort is turned over.
            let (x, y) = (name_of(a.sub_project.as_deref(), names).to_lowercase(), name_of(b.sub_project.as_deref(), names).to_lowercase());
            x.is_empty().cmp(&y.is_empty()).then(x.cmp(&y))
        }
        Column::Links => a.chips().len().cmp(&b.chips().len()),
        Column::LastMove => a.moved.as_ref().map(|one| one.at.as_str()).cmp(&b.moved.as_ref().map(|one| one.at.as_str())),
        Column::AddedBy => a.added_text().to_lowercase().cmp(&b.added_text().to_lowercase()),
    }
}

/// Indexes of `ideas` sorted by the query, the same sort `Query` names. Ties keep Fleet's order.
fn sorted(mut at: Vec<usize>, ideas: &[Idea], query: &Query, names: &Names) -> Vec<usize> {
    at.sort_by(|a, b| {
        let order = compare(query.sort, &ideas[*a], &ideas[*b], names);
        if query.descending {
            order.reverse()
        } else {
            order
        }
    });
    at
}

/// One line of the table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// A group's head: its key, its words and, for a stage, the stage whose hue it wears.
    Head { key: String, title: String, stage: Option<IdeaStage> },
    /// An idea, by its place in the list, one step in where it is a sub idea.
    Row { at: usize, depth: u8 },
}

/// The visible ideas in table order: each top idea in the sort, followed by its visible sub ideas in the same sort. A sub idea
/// whose parent is not shown stands as a top idea, so a filter never hides it behind a parent that is gone.
fn ordered(ideas: &[Idea], query: &Query, names: &Names) -> Vec<(usize, u8)> {
    let visible: Vec<usize> = (0..ideas.len()).filter(|at| query.shows(&ideas[*at])).collect();
    let is_shown = |id: &str| visible.iter().any(|at| ideas[*at].id == id);
    let tops: Vec<usize> = visible.iter().copied().filter(|at| ideas[*at].parent.as_deref().is_none_or(|parent| !is_shown(parent))).collect();
    let mut out = Vec::new();
    for top in sorted(tops, ideas, query, names) {
        out.push((top, 0));
        let children: Vec<usize> = visible.iter().copied().filter(|at| ideas[*at].parent.as_deref() == Some(ideas[top].id.as_str())).collect();
        out.extend(sorted(children, ideas, query, names).into_iter().map(|child| (child, 1)));
    }
    out
}

/// The table's lines: the ideas in order, under a head for each group where the query groups them. A group is a head and the
/// ideas whose top idea falls in it, so a sub idea stays under its parent whatever its own stage.
pub fn lines(ideas: &[Idea], query: &Query, names: &Names) -> Vec<Line> {
    let rows = ordered(ideas, query, names);
    if query.group == Group::None {
        return rows.into_iter().map(|(at, depth)| Line::Row { at, depth }).collect();
    }
    // A top idea and the ideas under it, by the top's group.
    let mut keyed: Vec<(String, String, Option<IdeaStage>, Vec<(usize, u8)>)> = Vec::new();
    let mut top_key = String::new();
    for (at, depth) in rows {
        if depth == 0 {
            let idea = &ideas[at];
            let (key, text, stage) = match query.group {
                Group::Stage => (slug(idea.stage).to_string(), title(idea.stage).to_string(), Some(idea.stage)),
                _ => match idea.sub_project.as_deref() {
                    Some(id) => (id.to_string(), name_of(Some(id), names), None),
                    None => (NO_SUB_PROJECT.to_string(), "No sub project".to_string(), None),
                },
            };
            top_key = key.clone();
            if !keyed.iter().any(|one| one.0 == key) {
                keyed.push((key, text, stage, Vec::new()));
            }
        }
        if let Some(group) = keyed.iter_mut().find(|one| one.0 == top_key) {
            group.3.push((at, depth));
        }
    }
    match query.group {
        Group::Stage => keyed.sort_by_key(|one| one.2.map_or(0, rank)),
        _ => keyed.sort_by(|a, b| (a.0.is_empty(), a.1.to_lowercase()).cmp(&(b.0.is_empty(), b.1.to_lowercase()))),
    }
    keyed
        .into_iter()
        .flat_map(|(key, text, stage, rows)| std::iter::once(Line::Head { key, title: text, stage }).chain(rows.into_iter().map(|(at, depth)| Line::Row { at, depth })))
        .collect()
}

// ---- the board -------------------------------------------------------------------------------------

/// A card of the board: an idea at the stage it is at, or its dashed ghost at the stage a Job proposed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub at: usize,
    pub ghost: bool,
}

/// One column of the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lane {
    pub stage: IdeaStage,
    pub cards: Vec<Card>,
}

/// The seven columns, each with the cards that pass the filters, in the sort, and after them the ghosts of the proposals that
/// name its stage. An idea whose proposal names the stage it is at has no ghost.
pub fn lanes(ideas: &[Idea], query: &Query, names: &Names) -> Vec<Lane> {
    let visible: Vec<usize> = (0..ideas.len()).filter(|at| query.shows(&ideas[*at])).collect();
    let order = sorted(visible, ideas, query, names);
    STAGES
        .iter()
        .map(|stage| {
            let mut cards: Vec<Card> = order.iter().copied().filter(|at| ideas[*at].stage == *stage).map(|at| Card { at, ghost: false }).collect();
            cards.extend(order.iter().copied().filter(|at| ideas[*at].proposed.as_ref().is_some_and(|(proposed, _)| proposed == stage && ideas[*at].stage != *stage)).map(|at| Card { at, ghost: true }));
            Lane { stage: *stage, cards }
        })
        .collect()
}

// ---- a move made and not yet answered -------------------------------------------------------------

/// A move he made that the rows have not caught up with: the stage, and the id of the newest move the idea had when he made it.
/// The idea is drawn at `stage` until its newest move is another one, or it is at `stage`, or the act is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub stage: IdeaStage,
    pub was: Option<String>,
}

/// The ideas as he has moved them: each pending one at its new stage, its proposal gone, moved by him just now.
pub fn apply(ideas: &mut [Idea], pending: &BTreeMap<String, Pending>, now: &str) {
    for idea in ideas.iter_mut() {
        if let Some(one) = pending.get(&idea.id) {
            idea.stage = one.stage;
            idea.proposed = None;
            idea.moved = Some(Moved { id: String::new(), at: now.to_string(), by: Mover::You });
        }
    }
}

/// Drop what the rows caught up with.
pub fn settle(pending: &mut BTreeMap<String, Pending>, ideas: &[Idea]) {
    pending.retain(|id, one| {
        let Some(idea) = ideas.iter().find(|idea| idea.id == *id) else { return false };
        let now = idea.moved.as_ref().map(|moved| moved.id.clone());
        now == one.was && idea.stage != one.stage
    });
}

/// How an idea's last move reads in the table: who, and how long ago.
pub fn moved_text(idea: &Idea, now: chrono::DateTime<chrono::Utc>) -> String {
    match &idea.moved {
        Some(moved) => {
            let ago = crate::features::librarian::ago(&moved.at, now);
            if ago.is_empty() {
                moved.by.text()
            } else {
                format!("{}, {ago}", moved.by.text())
            }
        }
        None => String::new(),
    }
}

/// What a test chip says, none where Fleet said nothing.
pub fn test_word(test: Option<IdeaTest>) -> Option<&'static str> {
    test.map(|test| match test {
        IdeaTest::Passing => "Passing",
        IdeaTest::Failing => "Failing",
        IdeaTest::NotTested => "Not tested",
    })
}

/// A saved view: a name over a mode and a query, kept for one project on this Mac.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedView {
    pub name: String,
    pub mode: Mode,
    pub query: Query,
}
