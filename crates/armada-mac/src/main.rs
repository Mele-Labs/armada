//! Starts Armada. The app is the library (`lib.rs`), so its tests link the same build.

fn main() {
    if let Some(status) = armada_mac::preview_update::run_if_requested() {
        std::process::exit(status);
    }
    if let Some(status) = armada_mac::walk::run_if_requested() {
        std::process::exit(status);
    }
    armada_mac::run();
}
