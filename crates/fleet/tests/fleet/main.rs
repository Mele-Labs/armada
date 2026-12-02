//! Fleet itself: its process, runtime, peers, servers, watches, usage, models and mods.
//!
//! A test program of `fleet`'s, one of eight under `tests/`: it links the built library and
//! reaches what is private there through the `test-support` feature, so the library is not
//! compiled again for it. Every `*.rs` beside this is a module of it, listed by `build.rs`.
//! `docs/practices/rust.md`, *Testing*.

include!("mods.inc");
