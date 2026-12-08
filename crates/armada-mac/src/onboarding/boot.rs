//! Native rendition of the Stitch boot panel, using its skiff and wave art.

use std::{sync::Arc, time::Duration};

use gpui::{div, img, prelude::*, relative, App, Div, Focusable, Image, ImageFormat, RenderImage, Window};

use crate::{look::home_fixture_tokens::Tokens, words};

pub(super) const FRAMES: usize = 72;
const INTERVAL: Duration = Duration::from_millis(40);

pub(super) struct Art {
    ship: Arc<Image>,
    light: [Arc<RenderImage>; 2],
    waves: [Arc<Image>; 2],
}

impl Art {
    pub(super) fn load(look: &Tokens) -> Self {
        let png = |bytes: &[u8]| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()));
        Self {
            light: [-18_f32, 18.].map(|degrees| soft_light(look, degrees.to_radians())),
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
        let bob = -look.length("boot-bob") * ((1. - (phase / 2.8).cos()) / 2.);
        let sweep = (1. - (phase / 3.2).cos()) / 2.;
        let light_pulse = 0.25 + 0.5 * sweep;
        let light_width = look.length("boot-light-width");
        let light_height = look.length("boot-light-height");
        let backdrop = look.color("surface");
        let panel = div().relative().flex().flex_col().items_center()
                .w(look.length("boot-width")).gap(look.length("panel-gap"))
                .p(look.length("shell-padding")).pb(look.length("boot-footer"))
                .bg(look.color("surface-dim"))
                .children(self.light.iter().zip([1. - sweep, sweep]).map(|(light, weight)| {
                    img(light.clone()).absolute()
                        .left((look.length("boot-width") - light_width) / 2. + look.length("boot-light-offset"))
                        .top(look.length("shell-padding") + bob
                            + (look.length("boot-ship-height") - light_height) / 2.)
                        .w(light_width).h(light_height).opacity(light_pulse * weight)
                }))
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

/// Rasterize the diffuse light once. GPUI's rounded fills have a hard edge,
/// even at low opacity. The light fades to transparent before the image edge.
fn soft_light(look: &Tokens, angle: f32) -> Arc<RenderImage> {
    let width = f32::from(look.length("boot-light-width")) as u32;
    let height = f32::from(look.length("boot-light-height")) as u32;
    let amber: gpui::Rgba = look.color("primary").into();
    let byte = |channel: f32| (channel * 255.).round() as u8;
    let falloff = 2.6_f32;
    let edge = (-falloff).exp();
    let (sin, cos) = angle.sin_cos();
    let width_f = width as f32;
    let height_f = height as f32;
    let bitmap = image::RgbaImage::from_fn(width, height, |x, y| {
        let dx = x as f32 + 0.5 - width_f / 2.;
        let dy = y as f32 + 0.5 - height_f / 2.;
        let nx = (dx * cos + dy * sin) / (width_f * 0.47);
        let ny = (-dx * sin + dy * cos) / (height_f * 0.39);
        let distance = nx * nx + ny * ny;
        let alpha = (((-falloff * distance).exp() - edge) / (1. - edge)).max(0.) * 0.1;
        image::Rgba([byte(amber.b), byte(amber.g), byte(amber.r), byte(alpha)])
    });
    Arc::new(RenderImage::new(vec![image::Frame::new(bitmap)]))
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
