//! Which rules apply to one repository, from Kit's and the repository's own.
//!
//! **Resolved as lifecycles are**, by the same reading ([`crate::resolving`]): the narrower scope
//! wins, then yours over the repository's, the loser is still listed and marked, and a Project's
//! rules committed to its home are read by its members from there. **Armada carries no rule**, so
//! with no file anywhere nothing applies and the engine plans nothing.
//!
//! **A rule that names a lifecycle or a state the lifecycles that apply here lack is set aside**,
//! with the sentence, rather than loaded to wait on a fact nobody will ever see. **So is a rule that
//! runs a review tool or a judge nobody has by that id** ([`Rules::applying_with_known`]): config
//! cannot know them, so whoever holds them hands the ids in.

use std::path::{Path, PathBuf};

use core_model::rule::{Act, Rule, RuleId};
use core_model::{Lifecycle, LifecycleScope, ManifestId, PieceSource};

use crate::piece::{LeftOut, Written};
use crate::resolving::{resolve, Rank, Resolved, Scoped};
use crate::project::Projects;

use super::parse;

impl Scoped for Rule {
    type Id = RuleId;

    fn id(&self) -> &RuleId {
        Rule::id(self)
    }

    fn id_text(&self) -> &str {
        Rule::id(self).as_str()
    }

    fn scope(&self) -> &LifecycleScope {
        Rule::scope(self)
    }
}

/// One rule that applies, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleFile {
    rule: Rule,
    rank: Rank,
    path: PathBuf,
    overridden_by: Option<Rank>,
    hides: Option<PieceSource>,
}

impl RuleFile {
    pub fn rule(&self) -> &Rule {
        &self.rule
    }

    pub fn rank(&self) -> Rank {
        self.rank
    }

    /// Where it was read.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The rank of the one that runs instead of this. Absent on the one that runs.
    pub fn overridden_by(&self) -> Option<Rank> {
        self.overridden_by
    }

    /// The place whose file this one replaced because it says something else.
    pub fn hides(&self) -> Option<PieceSource> {
        self.hides
    }
}

impl From<Resolved<Rule>> for RuleFile {
    fn from(one: Resolved<Rule>) -> RuleFile {
        // Nothing is built in, so a rule that applies was always read from somewhere.
        RuleFile {
            rule: one.piece,
            rank: one.rank,
            path: one.path.unwrap_or_default(),
            overridden_by: one.overridden_by,
            hides: one.hides,
        }
    }
}

/// The rules that apply to one repository, and the files set aside.
#[derive(Debug, Default)]
pub struct Rules {
    files: Vec<RuleFile>,
    left_out: Vec<LeftOut>,
}

impl Rules {
    /// What applies to `repository`: every file in `written` whose scope names it, merged by id.
    /// `projects` says which Projects hold the repository, and `lifecycles` are the ones that
    /// apply to it, which a rule's names are checked against.
    pub fn applying_to(
        repository: &ManifestId,
        projects: &Projects,
        lifecycles: &[&Lifecycle],
        written: impl IntoIterator<Item = Written>,
    ) -> Rules {
        Rules::applying_with_tools(repository, projects, lifecycles, None, written)
    }

    /// As [`Rules::applying_to`], and a rule that runs a review tool whose id is not in `tools` is
    /// set aside as well, with the id in the sentence. `None` checks no id.
    pub fn applying_with_tools(
        repository: &ManifestId,
        projects: &Projects,
        lifecycles: &[&Lifecycle],
        tools: Option<&[&str]>,
        written: impl IntoIterator<Item = Written>,
    ) -> Rules {
        Rules::applying_with_known(repository, projects, lifecycles, tools, None, written)
    }

    /// As [`Rules::applying_with_tools`], and a rule that runs a judge whose id is not in `judges`
    /// is set aside the same way. `None` checks no id.
    pub fn applying_with_known(
        repository: &ManifestId,
        projects: &Projects,
        lifecycles: &[&Lifecycle],
        tools: Option<&[&str]>,
        judges: Option<&[&str]>,
        written: impl IntoIterator<Item = Written>,
    ) -> Rules {
        let read = |path: &Path, text: &str| {
            let rule = parse(path, text).map_err(|why| why.to_string())?;
            let mut unknown: Vec<String> = rule.unknown_in(lifecycles).iter().map(ToString::to_string).collect();
            for act in rule.does() {
                match act {
                    Act::RunReviewTools { tools: picked, .. } => {
                        for pick in picked.iter().filter(|pick| tools.is_some_and(|known| !known.contains(&pick.id.as_str()))) {
                            unknown.push(format!("runs the review tool `{}`, and no review tool has that id", pick.id.as_str()));
                        }
                    }
                    Act::RunJudges { judges: named } => {
                        for id in named.iter().filter(|id| judges.is_some_and(|known| !known.contains(&id.as_str()))) {
                            unknown.push(format!("runs the judge `{}`, and no judge has that id", id.as_str()));
                        }
                    }
                    _ => {}
                }
            }
            match unknown.is_empty() {
                true => Ok(rule),
                false => Err(format!("{} {}", path.display(), unknown.join("; it "))),
            }
        };
        let (resolved, left_out) = resolve(repository, projects, Vec::new(), written, read);
        Rules { files: resolved.into_iter().map(RuleFile::from).collect(), left_out }
    }

    /// Every rule that applies: the one that runs for each id and each one it replaced.
    pub fn files(&self) -> &[RuleFile] {
        &self.files
    }

    /// The files set aside, and why.
    pub fn left_out(&self) -> &[LeftOut] {
        &self.left_out
    }

    /// One rule for each id: the one that runs.
    pub fn running(&self) -> impl Iterator<Item = &Rule> {
        self.files.iter().filter(|file| file.overridden_by.is_none()).map(|file| &file.rule)
    }

    /// The rule of this id that runs, if one applies.
    pub fn get(&self, id: &RuleId) -> Option<&Rule> {
        self.running().find(|rule| rule.id() == id)
    }

    /// The rules that run, copied: what a Job freezes when it starts, and what the engine is
    /// handed.
    pub fn frozen(&self) -> Vec<Rule> {
        self.running().cloned().collect()
    }
}
