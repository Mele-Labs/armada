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
    run(|window, cx| {
        let mut fixture = Voyage::sample();
        if let Some(n) = std::env::var("ARMADA_MAC_MESSAGES").ok().and_then(|n| n.parse::<usize>().ok()) {
            fixture.messages = (0..n).map(|i| armada_mac_model::Message {
                sender: Some(i % fixture.crew.len()),
                body: armada_mac_model::MessageBody::Text(format!(
                    "Item {} · message {i}. The crew reviews the change and records the next step.", i % 4 + 1
                )),
            }).collect();
        }
        let chat = cx.new(|cx| VoyagePage::new(fixture, page_style, cx));
        cx.new(|cx| armada_mac_voyage::VoyagePane::mock(chat, window, cx)).into()
    });
}
