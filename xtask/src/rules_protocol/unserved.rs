//! The other direction: an operation the inventory names and nothing serves.
//!
//! The rule beside this one runs from the routes to the inventory, and that is
//! the direction it argues for. It is not enough. Ten queries carried
//! `agent_access = "Yes"` and no route at all, and nothing could see them: the
//! forward rule reads what is served, so what is not served is invisible to it.
//!
//! **The allowance names a reason per operation, never a bare list.** An
//! exemption with no sentence beside it is the same silent default `#696`
//! existed to remove, and the gate prints these so the next person deciding
//! reads the argument rather than the gap.

use std::collections::BTreeMap;
use std::path::Path;

use crate::Report;

use super::{operations, rows, served_rows, INVENTORY, SERVED_TABLE};

/// Why the idea and page operations have no route yet: the wire names them first, so Fleet's store is written against
/// one set of types. **Each row goes when Fleet serves the operation**, and the rule refuses it staying.
const IDEAS_NOT_KEPT: &str = "the wire for ideas and project pages is named before Fleet's store keeps them; \
     `docs/practices/protocol/projects.md`, *Ideas* and *Pages*";

/// An operation the inventory names, that nothing serves, and why not.
///
/// **A reason per row.** It is refused once the operation gains a route, so
/// the list shrinks on its own rather than outliving the decisions in it.
const NOT_BUILT: &[(&str, &str)] = &[
    ("move_idea", IDEAS_NOT_KEPT),
    ("confirm_idea_proposal", IDEAS_NOT_KEPT),
    ("propose_idea_stage", IDEAS_NOT_KEPT),
    ("undo_idea_move", IDEAS_NOT_KEPT),
    ("get_idea_moves", IDEAS_NOT_KEPT),
    ("link_idea", IDEAS_NOT_KEPT),
    ("unlink_idea", IDEAS_NOT_KEPT),
    ("add_idea", IDEAS_NOT_KEPT),
    ("get_project_page", IDEAS_NOT_KEPT),
    ("write_project_page", IDEAS_NOT_KEPT),
    ("add_project_note", IDEAS_NOT_KEPT),
    ("remove_project_page", IDEAS_NOT_KEPT),
    ("set_sub_project_release", IDEAS_NOT_KEPT),
    (
        "restart_fleet",
        "Restarting Fleet is Bridge's own `launchctl kickstart -k` (`crates/bridge-native/src/\
         restart_fleet.rs`), not a route: the process being restarted cannot serve it, and a \
         Fleet too old for any route is the one it is most needed against",
    ),
];

/// Rule: every operation the inventory names is served, or says why not.
pub fn every_operation_the_inventory_names_is_served(root: &Path) -> Report {
    let mut report = Report::new("every operation the inventory names is served, or says why not");

    let Ok(inventory) = crate::read_entry_dirs(root, &[INVENTORY]) else {
        report.fail(format!("{INVENTORY} — the operation inventory itself"));
        return report;
    };
    let Some(table) = served_rows(root, &mut report) else {
        return report;
    };

    check(&inventory, &table, &mut report);
    report
}

/// Every check the rule makes, over the two files as text.
pub(super) fn check(inventory: &str, table: &str, report: &mut Report) {
    let named = operations(inventory);
    let served: Vec<String> = rows(table)
        .into_iter()
        .map(|(operation, _, _)| operation)
        .collect();
    if named.is_empty() || served.is_empty() {
        // A rule that compares nothing passes on every repository, including a
        // broken one. This is the failure the forward rule already refuses on
        // an empty `SERVED`, arriving from the other side.
        report.fail(format!(
            "{INVENTORY} named {} operations and {SERVED_TABLE} served {} — a comparison of \
             nothing",
            named.len(),
            served.len()
        ));
        return;
    }
    let allowed: BTreeMap<&str, &str> = NOT_BUILT.iter().copied().collect();

    for (operation, kind) in &named {
        let routed = served.contains(operation);
        match (routed, allowed.get(operation.as_str())) {
            (false, None) => report.fail(format!(
                "{INVENTORY} names `{operation}` ({kind}) and {SERVED_TABLE} serves it at no \
                 route. \
                 Route it, or say in `xtask`'s NOT_BUILT why it has none — a name with \
                 nothing behind it is a call that 404s, or an event nothing ever publishes"
            )),
            // **Refused once it is built**, so the allowance shrinks on its own
            // rather than outliving the decision in it.
            (true, Some(_)) => report.fail(format!(
                "`{operation}` is served and is still in `xtask`'s NOT_BUILT. Delete the row: \
                 an allowance for something that exists is an argument nobody will reread"
            )),
            _ => continue,
        }
    }

    // Printed whether or not anything failed, because the list is the decision.
    // A person reading `FAIL` on the next operation should see, in the same
    // output, which ones are deliberately unbuilt and why.
    for (operation, because) in NOT_BUILT {
        report.warn(format!(
            "{INVENTORY} names `{operation}` and nothing serves it, deliberately: {because}"
        ));
    }
}

#[cfg(test)]
mod tests;
