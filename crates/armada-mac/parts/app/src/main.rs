//! Compose the shell and independent page crates.
use armada_mac_model::Voyage;
use armada_mac_voyage::VoyagePage;
use gpui::prelude::*;

#[cfg(feature = "dev-dynamic")]
use armada_mac_dev_shell::run;
#[cfg(not(feature = "dev-dynamic"))]
use armada_mac_shell::run;

fn page_style(cx: &gpui::App) -> armada_mac_kit::PageStyle {
    use armada_mac_shell::look::{token, ActiveLook};
    let look = cx.look();
    armada_mac_kit::PageStyle {
        space: look.length(token::SPACE_2),
        portrait: look.length(token::SPACE_6),
        radius: look.length(token::RADIUS_MD),
        panel: look.color(token::SURFACE_CARD),
        muted: look.color(token::FG_MUTED),
    }
}

fn main() {
    run(|cx| cx.new(|cx| VoyagePage::new(Voyage::sample(), page_style, cx)).into());
}
