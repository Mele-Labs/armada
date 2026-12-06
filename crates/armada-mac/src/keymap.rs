//! Stand-in for Classic's `keymap`: only the key context a text box is drawn under, Classic's own word for it.

/// The context every text box sets, so a bare key typed into one is typing and not a command.
pub const TEXT_BOX: &str = "Input";
