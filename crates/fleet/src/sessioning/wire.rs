//! The store rows and the wire records, each spelled as the other, and the plugin version check.

use super::*;
use crate::session_host::answers_kept::{answers_of, ANSWER};
use crate::session_host::drafting::{pull_request_draft, PR_DRAFT};

/// The `version` the `armada` plugin declares, where it carries one: the installed copy under `home`
/// first, which is the one a session loads, and the repository's own where there is none.
pub(super) fn mod_version_in(home: &str, root: &str) -> Option<String> {
    let installed = crate::runtime::mod_dir(home).join(adapters::MOD_INSTALLED_MANIFEST);
    let bytes = std::fs::read(installed)
        .or_else(|_| std::fs::read(std::path::Path::new(root).join(adapters::MOD_MANIFEST)))
        .ok()?;
    declared(&bytes)
}

/// The `version` Fleet's own copy of the plugin declares, and nothing of any repository's: the copy
/// is what a hosted Job's process loads, so it is what that process is older or newer than.
pub fn mod_copy_version(home: &str) -> Option<String> {
    declared(&std::fs::read(crate::runtime::mod_dir(home).join(adapters::MOD_INSTALLED_MANIFEST)).ok()?)
}

fn declared(bytes: &[u8]) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Manifest {
        version: Option<String>,
    }
    ipc::decode::<Manifest>("the armada plugin's manifest", bytes).ok()?.version
}

/// Whether `reported` is behind `current`. No version reported is behind; a version that does not
/// read as dotted numbers is behind unless it is the same text.
pub fn mod_is_older(reported: Option<&str>, current: &str) -> bool {
    let Some(reported) = reported else {
        return true;
    };
    let parts = |text: &str| -> Option<Vec<u64>> { text.split('.').map(|one| one.parse().ok()).collect() };
    match (parts(reported), parts(current)) {
        (Some(had), Some(want)) => had < want,
        _ => reported != current,
    }
}

pub(super) fn origin_text(origin: ipc::SessionOrigin) -> &'static str {
    match origin {
        ipc::SessionOrigin::Terminal => "terminal",
        ipc::SessionOrigin::Bridge => "bridge",
    }
}

pub(super) fn attachment_state(state: ipc::AttachmentState) -> AttachmentState {
    match state {
        ipc::AttachmentState::Standing => AttachmentState::Standing,
        ipc::AttachmentState::Spent => AttachmentState::Spent,
        ipc::AttachmentState::GivenBack => AttachmentState::GivenBack,
    }
}

pub(super) fn session_state(state: SessionState) -> store::SessionState {
    match state {
        SessionState::Live => store::SessionState::Live,
        SessionState::Ended => store::SessionState::Ended,
    }
}

pub(super) fn wire_instant(at: &str) -> ipc::Instant {
    ipc::Instant::carried(at)
}

pub(super) fn attachment_wire(row: &KeptAttachment) -> ipc::Attachment {
    let mut detail = row.detail.clone();
    // A link says what it points at, read from its address as it is served, so a link kept before this was known says it too.
    if row.kind == crate::session_links::LINK {
        match adapters::link_site(&row.target) {
            adapters::LinkSite::Claude => {
                detail.insert("place".to_string(), "claude".to_string());
            }
            adapters::LinkSite::External(site) => {
                detail.insert("place".to_string(), "external".to_string());
                detail.insert("site".to_string(), site.to_string());
            }
            adapters::LinkSite::Web => {}
        }
    }
    ipc::Attachment {
        kind: row.kind.clone(),
        manifest_id: (!row.manifest_id.is_empty()).then(|| ManifestId::carried(&row.manifest_id)),
        target: row.target.clone(),
        state: match row.state {
            AttachmentState::Standing => ipc::AttachmentState::Standing,
            AttachmentState::Spent => ipc::AttachmentState::Spent,
            AttachmentState::GivenBack => ipc::AttachmentState::GivenBack,
        },
        detail,
        since: wire_instant(&row.since),
        changed_at: wire_instant(&row.changed_at),
    }
}

pub(super) fn version_wire(row: &store::KeptAttachmentVersion) -> ipc::AttachmentVersion {
    ipc::AttachmentVersion {
        kind: row.kind.clone(),
        manifest_id: (!row.manifest_id.is_empty()).then(|| ManifestId::carried(&row.manifest_id)),
        target: row.target.clone(),
        state: match row.state {
            AttachmentState::Standing => ipc::AttachmentState::Standing,
            AttachmentState::Spent => ipc::AttachmentState::Spent,
            AttachmentState::GivenBack => ipc::AttachmentState::GivenBack,
        },
        detail: row.detail.clone(),
        at: wire_instant(&row.at),
        from_message: row.from_message.clone(),
        from_task: row.from_task.clone(),
    }
}

pub(super) fn held_wire(row: &KeptAttachment, title: Option<String>) -> ipc::Ownership {
    ipc::Ownership {
        holder: ipc::Holder { kind: ipc::HolderKind::Session, id: row.holder.id.clone() },
        attachment: attachment_wire(row),
        title,
    }
}

/// How full the context window is, as a ring draws it: the whole percent, rounded half up as the
/// ring's label is and clamped 0 to 100, with its band. Nothing without both figures or with an
/// empty window, which draws no ring.
pub fn context_reading(tokens: Option<u64>, window: Option<u64>) -> Option<(u8, ipc::RingBand)> {
    let (tokens, window) = (u128::from(tokens?), u128::from(window.filter(|window| *window > 0)?));
    let percent = ((tokens * 200 + window) / (window * 2)).min(100) as u8;
    Some((percent, ipc::RingBand::of(u32::from(percent))))
}

pub(super) fn session_wire(session: &KeptSession, held: &[KeptAttachment]) -> SessionRecord {
    SessionRecord {
        id: ipc::SessionId::carried(&session.id),
        mac: None,
        harness: session.harness.clone(),
        origin: if session.origin == "bridge" {
            ipc::SessionOrigin::Bridge
        } else {
            ipc::SessionOrigin::Terminal
        },
        manifest_id: session.manifest_id.as_deref().map(ManifestId::carried),
        cwd: session.cwd.clone(),
        title: session.title.clone(),
        state: match session.state {
            store::SessionState::Live => SessionState::Live,
            store::SessionState::Ended => SessionState::Ended,
        },
        started_at: wire_instant(&session.started_at),
        last_seen_at: wire_instant(&session.last_seen_at),
        last_turn_at: session.last_turn_at.as_deref().map(wire_instant),
        ended_at: session.ended_at.as_deref().map(wire_instant),
        end_reason: session.end_reason.clone(),
        usage: {
            let reading = context_reading(session.figures.context_tokens, session.figures.context_window);
            ipc::SessionUsage {
                context_tokens: session.figures.context_tokens,
                context_window: session.figures.context_window,
                cost_micros: session.figures.cost_micros,
                context_percent: reading.map(|(percent, _)| percent),
                context_band: reading.map(|(_, band)| band),
            }
        },
        // A draft's link to its pull request is served typed, in `pull_request_drafts`, and only while it waits.
        // His answers are served typed, in `answers`.
        attachments: held.iter().filter(|one| one.kind != PR_DRAFT && one.kind != ANSWER).map(attachment_wire).collect(),
        hosted: None,
        terminal: None,
        mod_out_of_date: false,
        mod_version: session.mod_version.clone(),
        tools_missing: None,
        running: Vec::new(),
        waiting_for: Vec::new(),
        with_parent: Vec::new(),
        with_first_mate: Vec::new(),
        done_since: None,
        done_summary: None,
        done_sign_off: None,
        so_far: None,
        standing: None,
        held_until: None,
        pace_held: None,
        snoozed_until: None,
        prioritised: false,
        context_breakdown: None,
        loadout_summary: None,
        on_your_words: false,
        r#mod: false,
        from_job: None,
        from_tab: None,
        mod_of_bay: false,
        operator: false,
        side_job: false,
        auto_land: false,
        activity: None,
        build: None,
        workflow: None,
        proposal: None,
        plan: None,
        touches: Vec::new(),
        workflow_step: None,
        judge_readings: Vec::new(),
        closed: Vec::new(),
        answers: answers_of(held),
        waits: None,
        also_waits: Vec::new(),
        queued_for_place: false,
        live_wait: None,
        later: Vec::new(),
        held_open_by: Vec::new(),
        slot_wait: None,
        stopped: None,
        repairing: None,
        stop_told_by: None,
        turn_since: None,
        last_heard_at: None,
        started: None,
        workflow_visits: Vec::new(),
        skipped_steps: Vec::new(),
        workflow_waiting_on: Vec::new(),
        workflow_strip: None,
        workflow_copy: None,
        in_flight: Vec::new(),
        mark: None,
        viewed_at: None,
        compact: None,
        lanes: None,
        pull_request_drafts: held
            .iter()
            .filter(|one| one.kind == PR_DRAFT && one.state == AttachmentState::Standing)
            .filter_map(pull_request_draft)
            .collect(),
        claim_waits: Vec::new(),
        clashes: Vec::new(),
        claims_unsent: false,
        answer_unread: false,
        features: Vec::new(),
    }
}

#[cfg(test)]
mod link_place_tests {
    use super::*;

    fn link(target: &str) -> KeptAttachment {
        KeptAttachment {
            holder: store::Holder::session("s1"),
            kind: crate::session_links::LINK.into(),
            manifest_id: String::new(),
            target: target.into(),
            state: AttachmentState::Spent,
            detail: std::collections::BTreeMap::from([("by".to_string(), "agent".to_string())]),
            since: "2026-11-25T10:00:00Z".into(),
            changed_at: "2026-11-25T10:00:00Z".into(),
        }
    }

    #[test]
    fn a_link_is_served_saying_what_it_points_at() {
        let claude = attachment_wire(&link("https://claude.ai/public/artifacts/abc"));
        assert_eq!(claude.detail.get("place").map(String::as_str), Some("claude"));
        let figma = attachment_wire(&link("https://www.figma.com/design/abc"));
        assert_eq!(figma.detail.get("place").map(String::as_str), Some("external"));
        assert_eq!(figma.detail.get("site").map(String::as_str), Some("Figma"));
        let plain = attachment_wire(&link("https://docs.rs/gpui"));
        assert_eq!(plain.detail.get("place"), None);
        assert_eq!(plain.detail.get("by").map(String::as_str), Some("agent"));
    }
}
