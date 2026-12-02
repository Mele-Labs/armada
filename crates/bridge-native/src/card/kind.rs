//! What a card is called, as words, a registry glyph and a hue, and the times its Later menu offers.

use chrono::{DateTime, Local};

use crate::look::{token, Token};

/// The kind of a card: the chip's word, the glyph that marks its row, and the hue both take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    pub word: &'static str,
    pub glyph: &'static str,
    pub hue: Token,
    pub ground: Token,
}

const REVIEW: (Token, Token) = (token::STATUS_AWAITING_REVIEW, token::STATUS_AWAITING_REVIEW_BG);
const WALK: (Token, Token) = (token::ACCENT_HOVER, token::ACCENT_MUTED);

const fn kind(word: &'static str, glyph: &'static str, (hue, ground): (Token, Token)) -> Kind {
    Kind { word, glyph, hue, ground }
}

/// A Job's own question as Needs you draws it on the card.
pub const QUESTION: Kind = kind("Question", "message-circle-question-mark", REVIEW);

/// A native walk: the chip of its viewer card in a Job's thread and of its row in Needs you.
pub const WALK_KIND: Kind = kind("Walk", "eye", WALK);

/// The Approve a Job raises when it thinks its step is done, on a step that ends on his Approve: the card Needs you draws for it.
pub const STEP_DONE: Kind = kind("Step done", "circle-check", REVIEW);

/// The Later menu: each choice's id, its words, and when it brings the item back, from `now`. A
/// morning is 09:00; next week is Monday's.
pub fn later_choices(now: DateTime<Local>) -> [(&'static str, &'static str, DateTime<Local>); 4] {
    let nine = |days: u64| {
        (now.date_naive() + chrono::Days::new(days)).and_hms_opt(9, 0, 0).and_then(|at| at.and_local_timezone(Local).earliest()).unwrap_or(now + chrono::Duration::days(days as i64))
    };
    let to_monday = 7 - u64::from(chrono::Datelike::weekday(&now).num_days_from_monday());
    [
        ("later_hour", "1 hour", now + chrono::Duration::hours(1)),
        ("later_hours", "3 hours", now + chrono::Duration::hours(3)),
        ("later_morning", "Tomorrow morning", nine(1)),
        ("later_week", "Next week", nine(to_monday)),
    ]
}

/// When a Later item comes back, as the menu and its tooltip say it, in his clock: `15:05`, `tomorrow 09:00`,
/// `Mon 16 Nov 09:00`.
pub fn back_at(at: DateTime<Local>, now: DateTime<Local>) -> String {
    let held = crate::settings::time::held();
    let time = crate::settings::time::time_of(at, ipc::time_format::TimeFormat { seconds: false, ..held });
    let days = (at.date_naive() - now.date_naive()).num_days();
    match days {
        0 => time,
        1 => format!("tomorrow {time}"),
        _ => format!("{} {time}", at.format("%a %-d %b")),
    }
}
