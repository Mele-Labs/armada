//! Words the open Job's view says and the screens below it say the same way: how long ago a time was, a message as plain
//! text, a notice's name, and a path segment as a route carries it.

use chrono::{DateTime, Local};

/// A time as how long ago it was: `<1m ago`, `5m ago`, `3h ago`, `2d ago`.
pub(crate) fn age(at: &str, now: DateTime<Local>) -> Option<String> {
    let then = DateTime::parse_from_rfc3339(at).ok()?;
    let minutes = (now.with_timezone(&chrono::Utc) - then.with_timezone(&chrono::Utc)).num_minutes();
    Some(match minutes {
        ..=0 => "<1m ago".to_string(),
        1..=59 => format!("{minutes}m ago"),
        60..=1439 => format!("{}h ago", minutes / 60),
        _ => format!("{}d ago", minutes / 1440),
    })
}

/// The words of a message as plain text: formatting dropped, a line's words joined by spaces.
pub(crate) fn plain_of(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let mut line = line.trim();
        line = line.trim_start_matches('#').trim_start_matches('>').trim();
        for marker in ["- ", "* ", "+ "] {
            if let Some(rest) = line.strip_prefix(marker) {
                line = rest.trim();
            }
        }
        if !out.is_empty() && !line.is_empty() {
            out.push(' ');
        }
        out.push_str(line);
    }
    let mut plain = String::new();
    let mut chars = out.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '`' | '*' => {}
            '[' => {
                let label: String = chars.by_ref().take_while(|&c| c != ']').collect();
                if chars.peek() == Some(&'(') {
                    chars.by_ref().take_while(|&c| c != ')').for_each(drop);
                }
                plain.push_str(&label);
            }
            _ => plain.push(ch),
        }
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A path segment or a query value, percent-encoded (`encodeURIComponent`).
pub(crate) fn encoded(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// What each notice is called in the menu's heading, which reads "Disable <name>" (`NOTICE_NAMES`).
pub(crate) fn disable_label(word: &str) -> Option<&'static str> {
    Some(match word {
        "behind_base" => "Disable slot behind notice",
        "pr_checks_failed" => "Disable checks failed",
        "pr_conflicts" => "Disable conflicts",
        "pr_dropped" => "Disable left the queue",
        "pr_unmergeable" => "Disable unmergeable",
        "pr_merged" => "Disable merged",
        "pr_auto_merge" => "Disable auto-merge on",
        "pr_ready_to_merge" => "Disable ready to merge",
        "pr_queued" => "Disable in the queue",
        "pr_handed" => "Disable pull request handed over",
        "pr_comments" => "Disable review comments",
        "slot_free" => "Disable slot free",
        "slot_kept" => "Disable slot kept",
        "build_moved" => "Disable build moved",
        "write_clash" => "Disable write clash",
        "slot_stranded" => "Disable slot stranded",
        "main_red" => "Disable main red",
        "rail_nudge" => "Disable rail nudge",
        "rail_step" => "Disable step instructions",
        "stop_nudge" => "Disable stop nudge",
        "usage_trip" => "Disable usage notice",
        "limit_wake" => "Disable limit wake",
        "sign_in_wake" => "Disable sign-in wake",
        "plan_approved" => "Disable plan approved",
        "auto_land_refused" => "Disable auto land refused",
        "retro_note" => "Disable retro note",
        "reply_claim" => "Disable reply claim",
        "context_handoff" => "Disable context handoff",
        "walk_failed" => "Disable walk failed",
        "workflow_changed" => "Disable workflow changed",
        "delivery_asked" => "Disable delivery question",
        "delivery_chosen" => "Disable delivery chosen",
        "watch_saw" => "Disable watch",
        "taught" => "Disable taught",
        "issue_lost" => "Disable issue lost",
        "document_sketch" => "Disable document sketch",
        "task_marked" => "Disable task mark",
        "lifecycle_rule" => "Disable rule",
        "lifecycles_clear" => "Disable nothing holds it open",
        "operator" => "Disable operator",
        "started_job_ended" => "Disable ended by its starter",
        "gate_closed" => "Disable a gate closed",
        "gate_hold" => "Disable a gate holds",
        "claims" => "Disable claims",
        "wire_changed" => "Disable wire change",
        "red_streak" => "Disable red streak",
        "review_checks" => "Disable review tool findings",
        "secret_commands" => "Disable secret commands",
        "uat_asks" => "Disable UAT asks",
        "account_sign_in" => "Disable account sign-in",
        "check_bay" => "Disable Check bay",
        "standing_rule" => "Disable standing rule",
        _ => return None,
    })
}

/// A notice's word as the menu names it, with a capital.
pub fn notice_name(word: &str) -> String {
    let name = disable_label(word).and_then(|label| label.strip_prefix("Disable ")).map_or_else(|| word.replace('_', " "), str::to_string);
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// A page's file name under `.armada/documents/`, as Fleet cuts it (`page_name`). A round of margin talk names its page
/// so (`ThreadMargin::page`), where the page itself is named by Fleet's copy of it, a path.
pub(crate) fn page_file(page: &str) -> &str {
    const DOCUMENTS: &str = "/.armada/documents/";
    page.rsplit_once(DOCUMENTS).map(|(_, under)| under).or_else(|| page.strip_prefix(DOCUMENTS.trim_start_matches('/'))).unwrap_or(page)
}
