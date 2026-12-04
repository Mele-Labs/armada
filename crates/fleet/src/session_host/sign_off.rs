//! The line a Job's agent signs off with on its done card, given with `all_done`: a fact from the work said with some
//! character, the one place the voice contract lets copy play (owner, 3 Dec 2026;
//! `docs/contracts/design-system/voice-copy.md`). **Fleet checks the line's shape, not its wit**: a rule it breaks
//! refuses the call by name, so the agent can write it again.

/// A sign-off that breaks one of the rules below. A 422, and nothing is given back or kept.
pub const SIGN_OFF_REFUSED: &str = "fleet.sign_off_refused";

/// The longest line the card draws whole, in characters.
pub const LONGEST: usize = 90;

/// The rule `line` breaks, said so the agent can fix it, or `None` for a line Fleet keeps. `line` is trimmed.
pub fn broken(line: &str) -> Option<String> {
    if line.chars().any(|c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')) {
        return Some("A sign-off is one line, with no line breaks".into());
    }
    let long = line.chars().count();
    if long > LONGEST {
        return Some(format!("A sign-off is at most {LONGEST} characters, and this one is {long}"));
    }
    if line.contains(['\u{2014}', '\u{2013}']) {
        return Some("A sign-off has no em or en dash: use a comma, a colon or a full stop".into());
    }
    if line.chars().any(pictograph) {
        return Some("A sign-off has no emoji".into());
    }
    None
}

/// An emoji or a mark that only travels with one: pictographs, symbols drawn as emoji, flags, keycaps and joiners.
fn pictograph(c: char) -> bool {
    matches!(
        c as u32,
        0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0xFE0F | 0x200D | 0x20E3
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_plain_line_is_kept() {
        assert_eq!(broken("Two flickers fixed, zero ships sunk."), None);
        assert_eq!(broken(&"a".repeat(LONGEST)), None, "the longest line is kept");
    }

    #[test]
    fn each_broken_rule_is_named() {
        assert!(broken("Fixed it.\nShipped it.").is_some_and(|why| why.contains("one line")));
        assert!(broken(&"a".repeat(LONGEST + 1)).is_some_and(|why| why.contains("at most 90 characters, and this one is 91")));
        assert!(broken("Fixed it \u{2014} and shipped it.").is_some_and(|why| why.contains("em or en dash")));
        assert!(broken("Pages 3\u{2013}5 read again.").is_some_and(|why| why.contains("em or en dash")));
        assert!(broken("Shipped it \u{1F680}").is_some_and(|why| why.contains("emoji")));
        assert!(broken("Sunny again \u{2600}\u{FE0F}").is_some_and(|why| why.contains("emoji")));
    }
}
