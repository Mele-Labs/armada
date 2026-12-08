//! Native rendition of the Stitch boot panel, using its skiff and wave art.

use std::{sync::Arc, time::Duration};

use gpui::{div, img, prelude::*, relative, App, Div, Focusable, Image, ImageFormat, Window};

use crate::{look::home_fixture_tokens::Tokens, words};

pub(super) const FRAMES: usize = 72;
const INTERVAL: Duration = Duration::from_millis(40);

pub(super) struct Art {
    ship: Arc<Image>,
    waves: [Arc<Image>; 2],
}

impl Art {
    pub(super) fn load() -> Self {
        let png = |bytes: &[u8]| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()));
        Self {
            ship: png(include_bytes!("../../design/fixtures/onboarding/skiff.png")),
            waves: [
                png(include_bytes!("../../design/fixtures/onboarding/wave.png")),
                png(include_bytes!("../../design/fixtures/onboarding/wave-front.png")),
            ],
        }
    }

    pub(super) fn draw(&self, frame: usize, look: &Tokens) -> Div {
        let elapsed = frame as f32 * INTERVAL.as_secs_f32();
        let phase = elapsed * std::f32::consts::TAU;
        let bob = (phase / 2.8).sin() * look.length("caption-gap");
        let beacon = (phase / 3.2).sin() * 0.06 + 0.12;
        let backdrop = look.color("surface");
        let panel = div().relative().flex().flex_col().items_center()
                .w(look.length("boot-width")).gap(look.length("panel-gap"))
                .p(look.length("shell-padding")).pb(look.length("boot-footer"))
                .bg(look.color("surface-dim"))
                .child(div().absolute().top_0().w_full().h(look.length("boot-beacon"))
                    .rounded(look.length("pill-radius")).bg(look.color("primary")).opacity(beacon))
                .child(img(self.ship.clone()).relative().top(bob)
                    .w(look.length("boot-ship-width")).h(look.length("boot-ship-height")))
                .child(div().text_color(look.color("on-surface")).text_size(look.length("title-text")).child(words::get("window.title")))
                .child(div().text_color(look.color("secondary")).text_size(look.length("small-text")).child(words::get("onboarding.boot")))
                .child(div().w(look.length("boot-track")).h(look.length("rank-height"))
                    .rounded(look.length("pill-radius")).overflow_hidden().bg(look.color("surface-container-highest"))
                    .child(div().w(relative(frame as f32 / FRAMES as f32)).h_full()
                        .rounded(look.length("pill-radius")).bg(look.color("primary"))))
                .children(self.waves.iter().enumerate().map(|(layer, wave)| {
                    let speed = if layer == 0 { 4.2 } else { -6.5 };
                    let shift = (elapsed / speed).rem_euclid(1.);
                    div().absolute().bottom_0().left_0().w_full().h(look.length("boot-wave-height")).overflow_hidden()
                        .child(img(wave.clone()).absolute().left(-look.length("boot-width") * shift)
                            .w(look.length("boot-wave-width")).h_full())
                }));
        div().size_full().flex().items_center().justify_center().bg(backdrop)
            .child(crate::chartroom::rounded_media_frame(look, backdrop, panel))
    }
}

pub(super) fn start(view: &gpui::Entity<super::Onboarding>, window: &Window, cx: &mut App) {
    if cx.reduce_motion() {
        return;
    }
    view.update(cx, |this, cx| {
        this.boot_frame = Some(0);
        cx.spawn_in(window, async move |this, cx| {
            for frame in 1..=FRAMES {
                cx.background_executor().timer(INTERVAL).await;
                if this.update_in(cx, |this, window, cx| {
                    this.boot_frame = (frame < FRAMES).then_some(frame);
                    if this.boot_frame.is_none() {
                        this.project.read(cx).focus_handle(cx).focus(window, cx);
                    }
                    cx.notify();
                }).is_err() {
                    break;
                }
            }
        }).detach();
    });
}
