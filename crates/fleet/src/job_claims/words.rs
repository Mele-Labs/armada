//! What Fleet tells a Job about its claims, and the line its record shows while it waits. Bare
//! facts, each with what ends the wait: `docs/concepts/fleet.md`, *Claims a Job holds*.

use adapter_traits::Claimant;

use super::{WaitedOn, Wanted};
use crate::clashing::listed;

/// Who holds a claim, as a person reads it: the Job's title, the person and their Mac.
pub fn holder_named(by: &Claimant) -> String {
    let job = match by.title.trim() {
        "" => "a Job".to_string(),
        title => format!("Job \"{title}\""),
    };
    match by.name.trim() {
        "" => format!("{job} on {}", by.holder.machine),
        name => format!("{job} on {name}'s Mac {}", by.holder.machine),
    }
}

/// The word that starts a wait.
pub fn waiting(item: &str, on: &WaitedOn) -> String {
    match on {
        WaitedOn::Job(by) => format!(
            "{item} is claimed by {}. Leave {item} and work on nothing it needs. Fleet tells you when the claim ends.",
            holder_named(by)
        ),
        WaitedOn::Person(person) => format!(
            "{item} is assigned to {person} in beads, so it is their work. Leave {item} and work on nothing it needs. Fleet tells you when it is unassigned."
        ),
        WaitedOn::Main => format!("{item} fails on main too. Main's own fix covers it."),
    }
}

/// The word that ends a wait: nobody else holds the item now.
pub fn wait_over(item: &str) -> String {
    format!("{item} is free now. Carry on with it.")
}

/// The word that ends a wait on an item that closed meanwhile.
pub fn item_closed(item: &str) -> String {
    format!("{item} closed or left your Job while you waited on it. Fleet holds no claim on it for you.")
}

/// The word to a Job whose files another Job holds, or reached after it: the two agree which lands first, and say so.
/// **A Job it cannot write to is never named as one to message** (3 Dec 2026), such as one on a Mac that does not
/// share it: the bare fact is said.
pub fn files_shared(files: &[&Wanted], by: &Claimant, messageable: bool) -> String {
    let paths: Vec<String> = files.iter().map(|file| file.named.clone()).collect();
    match messageable {
        true => format!(
            "{} also writes {}. Message it at {} to agree which of you lands first, record that with `settle_clash`, and call `raise_conflict` if you cannot agree.",
            holder_named(by),
            listed(&paths),
            crate::session_host::address_of(&by.holder.id)
        ),
        false => format!("{} also writes {}. It cannot be messaged from this Job.", holder_named(by), listed(&paths)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use adapter_traits::{Holder, HolderKind};

    #[test]
    fn a_holder_is_named_by_job_person_and_mac() {
        let holder = Holder::new(HolderKind::Session, "j1", "home", 0).expect("a holder");
        assert_eq!(holder_named(&Claimant::new(holder.clone(), "nick", "Fix the flaky queue test")), "Job \"Fix the flaky queue test\" on nick's Mac home");
        assert_eq!(holder_named(&Claimant::new(holder, "", "")), "a Job on home");
    }

    #[test]
    fn a_job_that_cannot_be_messaged_is_never_named_as_one_to_message() {
        let holder = Holder::new(HolderKind::Session, "c3cfbb15-0000", "home", 0).expect("a holder");
        let by = Claimant::new(holder, "nick", "Sub project");
        let file = Wanted::file("crates/a.rs");
        let reachable = files_shared(&[&file], &by, true);
        assert!(reachable.contains("Message it at s-c3cfbb15"), "{reachable}");
        let unreachable = files_shared(&[&file], &by, false);
        assert_eq!(unreachable, "Job \"Sub project\" on nick's Mac home also writes `crates/a.rs`. It cannot be messaged from this Job.");
    }
}
