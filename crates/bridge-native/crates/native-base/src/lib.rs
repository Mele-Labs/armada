//! The pieces of the native Bridge that name nothing else in it. Every screen reads them, so a
//! change to a screen rebuilds the app crate and leaves this one, and its tests, as they were.
//! `bridge-native` re-exports each module, so `crate::look` and the rest read as before.

pub mod assets;
pub mod keymap;
pub mod labels;
pub mod log;
// A screen reads only some of what `look` offers so far.
#[allow(dead_code)]
pub mod look;
pub mod web;

/// Written by `cargo xtask verify-vocabulary --write` from `crates/core-model/domain/`. Not edited.
#[allow(dead_code)]
pub mod generated {
    pub mod actions;
    pub mod vocabulary;
}
