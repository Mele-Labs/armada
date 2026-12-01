//! What the Session a pick starts is briefed from, as far as it names nothing of Fleet's: the
//! address a reported bug is offered under, the issue, and the words a brief is built of.

use store::KeptBugReport;

/// The address a reported bug is offered and picked under, in place of a tracker's.
pub const REPORT_URL: &str = "report:";

/// The issue a Session is started on.
pub struct Issue<'a> {
    pub url: &'a str,
    pub title: &'a str,
    /// What the tracker listed of its body, for when the issue cannot be read in full.
    pub excerpt: &'a str,
}

/// `body`, with the picker's reason said at its foot where Autopilot chose.
pub fn foot(body: String, because: Option<&str>) -> String {
    match because {
        Some(why) => format!("{}\n\nAutopilot picked this issue: {why}", body.trim_end()),
        None => body.trim_end().to_string(),
    }
}

/// A report as a brief, the parts Bridge's own brief of one has: the title, what happened, then the
/// steps numbered, the errors and the logs, each left out where empty.
pub fn report_brief(report: &KeptBugReport) -> String {
    let mut brief = format!("{}\n\n{}", report.title, report.what);
    let mut part = |name: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            brief.push_str(&format!("\n\n{name}\n{}", lines.join("\n")));
        }
    };
    part("Steps", report.steps.iter().enumerate().map(|(at, one)| format!("{}. {one}", at + 1)).collect());
    part("Errors", report.errors.clone());
    part("Logs", report.logs.clone());
    brief
}
