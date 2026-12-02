//! Starts the native Bridge. The app is the library (`lib.rs`), so its tests, test programs and the
//! crates split out of it link one build of it. `docs/spikes/ci-test-compile.md`, *The native Bridge
//! split into crates*.

fn main() -> std::process::ExitCode {
    bridge_native::run()
}
