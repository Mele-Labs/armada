//! Compose the shell and independent page crates.
use armada_mac_model::Voyage;
use armada_mac_voyage::VoyagePage;
use gpui::prelude::*;

#[cfg(feature = "dev-dynamic")]
use armada_mac_dev_shell::run;
#[cfg(not(feature = "dev-dynamic"))]
use armada_mac_shell::run;

fn main() {
    run(|cx| cx.new(|_| VoyagePage::new(Voyage::sample())).into());
}
