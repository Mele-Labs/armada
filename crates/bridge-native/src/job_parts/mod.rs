//! What the open Job's view and the Start-a-Job sheet share with the screens below them, kept here so those screens
//! never name either: each piece is the one its first home drew or read, and that home names it from here.
//!
//! | Piece | File |
//! |---|---|
//! | How long ago, a message as plain text, a notice's name, a path segment encoded, a page's file name | `words.rs` |
//! | The mono face, a glyph at the thread's sizes, a tooltip | `glyphs.rs` |
//! | A pull request's address and Manifest, a state as a chip | `pulls.rs` |
//! | The confirm dialog, and what a Job has in flight | `confirm.rs` |
//! | A Job's steps as the strip and the list row read them | `track.rs` |
//! | A message box's kept drafts | `drafts.rs` |
//! | Where he left off, kept between runs | `place.rs` |
//! | A canvas's rail of presses | `rails.rs` |
//! | The mods Fleet lists | `mods.rs` |
//! | What the sheet offers, and its ask to Fleet | `start.rs` |
//! | A Job's boat, from its id | `boat.rs` |
//! | What a place with nothing in it draws | `empty_places.rs` |

pub(crate) mod boat;
pub(crate) mod confirm;
pub(crate) mod drafts;
pub(crate) mod empty_places;
pub(crate) mod glyphs;
pub(crate) mod mods;
pub(crate) mod place;
pub(crate) mod pulls;
pub(crate) mod rails;
pub(crate) mod start;
pub(crate) mod track;
pub(crate) mod words;
