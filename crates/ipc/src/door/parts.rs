//! A text answer over the cap, read in parts through the same tool.
//!
//! The route answers whole every time and the door sends the window an agent asked for, so
//! the rest of a cut answer is one tool call away and never a shell line (`armada-1527`).

use super::MOST_A_TOOL_MAY_ANSWER;

/// The argument every read takes for the rest of a cut answer: a byte offset into the whole.
///
/// **Read by the door and never put on the path**, because it is not among a route's segments
/// or query names, so the route answers exactly as it does without it.
pub const PART_FROM: &str = "part_from";

/// Whether the rest of a cut answer can be asked for, and from where.
///
/// **A command has no next part.** Calling one again acts again, so only a read is offered
/// [`PART_FROM`] and a cut command's note cannot tell an agent to repeat it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parts {
    /// A read, answered from byte `from` of the whole. `tool` is the name the agent calls it by.
    Read { tool: &'static str, from: usize },
    /// A command, which acts each time it is called.
    Command,
}

/// The text one answer is sent as: the whole where it fits, or the window `parts` asks for,
/// cut on a char boundary and saying where it stands in the whole.
pub(super) fn windowed(whole: &str, parts: Parts, less: &str) -> String {
    let total = whole.len();
    let (tool, asked) = match parts {
        Parts::Read { tool, from } => (Some(tool), from),
        Parts::Command => (None, 0),
    };
    if asked == 0 && total <= MOST_A_TOOL_MAY_ANSWER {
        return whole.to_string();
    }
    // A plain sentence and not an error: an agent told it failed would ask again.
    if asked >= total {
        return format!(
            "This answer is {total} bytes, so `{PART_FROM}: {asked}` is past its end and you \
             have read all of it."
        );
    }
    let from = boundary(whole, asked);
    let end = boundary(whole, (from + MOST_A_TOOL_MAY_ANSWER).min(total));
    let part = &whole[from..end];
    if end == total {
        return format!("{part}\n\n[bytes {from} to {total} of {total}: the end of this answer.]");
    }
    let next = match tool {
        Some(tool) => format!(
            "For the next part, call `{tool}` again with the same arguments and \
             `{PART_FROM}: {end}`."
        ),
        None => String::from("Calling this tool again acts again, so it has no next part."),
    };
    format!(
        "{part}\n\n[cut at {end} of {total} bytes, showing bytes {from} to {end}. {next} {less} \
         Everything you pull in stays in this job.]"
    )
}

/// The char boundary at or before `at`, so no window splits a character.
fn boundary(text: &str, mut at: usize) -> usize {
    while at > 0 && !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}
