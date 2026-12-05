//! A task as an idea, between the store's words and the wire's. `docs/practices/protocol/projects.md`, *Ideas*.
//!
//! The store keeps a move's `by` as the JSON of the fact or the holder, since it parses none of it; this file writes that
//! JSON through `ipc` and reads it back. **A fact reads back as the same text it was written as**, which is how an undone
//! fact is matched against the next one Fleet sees.

use ipc::{IdeaLink, IdeaMove, IdeaProposal, IdeaStage, Instant, MoveBy, ProjectHolder, StageFact};
use store::{KeptHolder, KeptIdeaLink, KeptIdeaMove, KeptMoveBy, KeptMoveKind, KeptStage, KeptTaskIdea};

pub fn stage_on_the_wire(stage: KeptStage) -> IdeaStage {
    match stage {
        KeptStage::Idea => IdeaStage::Idea,
        KeptStage::Shaping => IdeaStage::Shaping,
        KeptStage::Planned => IdeaStage::Planned,
        KeptStage::Building => IdeaStage::Building,
        KeptStage::Landed => IdeaStage::Landed,
        KeptStage::InYourBuild => IdeaStage::InYourBuild,
        KeptStage::Done => IdeaStage::Done,
    }
}

pub fn stage_kept(stage: IdeaStage) -> KeptStage {
    match stage {
        IdeaStage::Idea => KeptStage::Idea,
        IdeaStage::Shaping => KeptStage::Shaping,
        IdeaStage::Planned => KeptStage::Planned,
        IdeaStage::Building => KeptStage::Building,
        IdeaStage::Landed => KeptStage::Landed,
        IdeaStage::InYourBuild => KeptStage::InYourBuild,
        IdeaStage::Done => KeptStage::Done,
    }
}

/// A move he made, at `at`.
pub fn by_person(at: &str) -> KeptMoveBy {
    KeptMoveBy::person(at)
}

/// A move Fleet made on `fact`, at `at`.
pub fn by_fact(fact: &StageFact, at: &str) -> KeptMoveBy {
    KeptMoveBy::fleet(ipc::encode(fact).unwrap_or_default(), at)
}

/// A move a Job proposed and he confirmed, at `at`.
pub fn by_job(holder: &ProjectHolder, at: &str) -> KeptMoveBy {
    KeptMoveBy::job(ipc::encode(holder).unwrap_or_default(), at)
}

/// One move on the wire. **A move whose fact or holder this build cannot read is shown as his**, so the record keeps every
/// move and the stage it came from.
pub fn move_on_the_wire(kept: KeptIdeaMove) -> IdeaMove {
    let by = match kept.by {
        KeptMoveKind::Fleet => ipc::decode::<StageFact>("a stage fact", kept.detail.as_bytes()).map(|fact| MoveBy::Fleet { fact }).unwrap_or(MoveBy::Person),
        KeptMoveKind::Job => ipc::decode::<ProjectHolder>("a project holder", kept.detail.as_bytes()).map(|holder| MoveBy::Job { holder }).unwrap_or(MoveBy::Person),
        KeptMoveKind::Person => MoveBy::Person,
    };
    IdeaMove { id: kept.id, from: stage_on_the_wire(kept.from), to: stage_on_the_wire(kept.to), by, at: Instant::carried(kept.at), undone: kept.undone }
}

/// The link as kept: its kind, and its key, the JSON of it without its title.
pub fn link_kept(link: &IdeaLink) -> KeptIdeaLink {
    let (bare, title) = match link {
        IdeaLink::Feature { slug, title } => (IdeaLink::Feature { slug: slug.clone(), title: None }, title),
        IdeaLink::Design { entry, title } => (IdeaLink::Design { entry: entry.clone(), title: None }, title),
        IdeaLink::Job { session_id, title } => (IdeaLink::Job { session_id: session_id.clone(), title: None }, title),
        IdeaLink::Case { owner, case, title } => (IdeaLink::Case { owner: owner.clone(), case: case.clone(), title: None }, title),
    };
    let kind = match bare {
        IdeaLink::Feature { .. } => "feature",
        IdeaLink::Design { .. } => "design",
        IdeaLink::Job { .. } => "job",
        IdeaLink::Case { .. } => "case",
    };
    KeptIdeaLink { kind: kind.to_string(), key: ipc::encode(&bare).unwrap_or_default(), title: title.clone().unwrap_or_default() }
}

/// A link on the wire, `None` where this build cannot read its key.
pub fn link_on_the_wire(kept: KeptIdeaLink) -> Option<IdeaLink> {
    let title = Some(kept.title).filter(|title| !title.is_empty());
    let read = ipc::decode::<IdeaLink>("an idea link", kept.key.as_bytes()).ok()?;
    Some(match read {
        IdeaLink::Feature { slug, .. } => IdeaLink::Feature { slug, title },
        IdeaLink::Design { entry, .. } => IdeaLink::Design { entry, title },
        IdeaLink::Job { session_id, .. } => IdeaLink::Job { session_id, title },
        IdeaLink::Case { owner, case, .. } => IdeaLink::Case { owner, case, title },
    })
}

fn holder_on_the_wire(holder: KeptHolder) -> ProjectHolder {
    ProjectHolder { session_id: holder.session, title: holder.title }
}

/// The idea fields of a task row on the wire.
pub struct IdeaOnTheWire {
    pub stage: IdeaStage,
    pub proposed: Option<IdeaProposal>,
    pub last_move: Option<IdeaMove>,
    pub links: Vec<IdeaLink>,
    pub folded_into: Vec<String>,
    pub page: bool,
    pub added_by: Option<ProjectHolder>,
}

pub fn idea_on_the_wire(kept: KeptTaskIdea) -> IdeaOnTheWire {
    IdeaOnTheWire {
        stage: stage_on_the_wire(kept.stage),
        proposed: kept.proposed.map(|one| IdeaProposal { stage: stage_on_the_wire(one.stage), by: holder_on_the_wire(one.by), at: Instant::carried(one.at) }),
        last_move: kept.last_move.map(move_on_the_wire),
        links: kept.links.into_iter().filter_map(link_on_the_wire).collect(),
        folded_into: kept.folded_into,
        page: kept.page,
        added_by: kept.added_by.map(holder_on_the_wire),
    }
}

/// What a task sent to another Mac carries of its idea: where it stands, what it links to, what it folded into and who
/// added it. Its moves and its page stay where they were made.
pub fn idea_sent(stage: IdeaStage, links: &[IdeaLink], folded_into: &[String], added_by: Option<&ProjectHolder>) -> KeptTaskIdea {
    KeptTaskIdea {
        stage: stage_kept(stage),
        proposed: None,
        last_move: None,
        links: links.iter().map(link_kept).collect(),
        folded_into: folded_into.to_vec(),
        page: false,
        added_by: added_by.map(|holder| KeptHolder { session: holder.session_id.clone(), title: holder.title.clone() }),
    }
}
