//! The librarian's `since_you_looked` part: the one paragraph at the top of Since you looked.
//! `docs/concepts/feature-catalog.md`, *Librarian* and *Since you looked*.
//!
//! **Facts in, a paragraph out, and nothing is asked where there are no facts.** The facts are the page's own list, which
//! costs no model: the features new, changed or waiting on him since this part last ran, each with its merged pull request
//! titles. A small model, the one that sorts his messages (`models.dispute`), turns them into at most three short sentences.
//! It is one call, and it is spent from the night's share (`features.librarianModelShare`).
//!
//! **Fleet's half.** `fleet_feature_library::since_paragraph` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use crate::daemon::Fleet;

pub use fleet_feature_library::since_paragraph::*;

impl Fleet {
    /// The part for `project`: what moved since `since` (the instant it last ran, none where it never has), asked once
    /// where it did and `calls_left` allows a call.
    pub(super) async fn since_paragraph(&self, project: &str, since: Option<&str>, calls_left: u32) -> Since {
        let facts = match self.since_facts(project, since).await {
            Ok(facts) if !facts.is_empty() => facts,
            _ => return Since::NoFacts,
        };
        if calls_left == 0 {
            return Since::ShareSpent;
        }
        match self.story_asked(&question(&facts)).await {
            Ok(reply) => paragraph_of(&reply).map_or(Since::Failed, Since::Wrote),
            Err(why) => {
                eprintln!("fleet: the librarian's paragraph for project {project} was not written: {why}");
                Since::Failed
            }
        }
    }
}
