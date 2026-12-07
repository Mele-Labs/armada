//! Crew strip and conversation for one Voyage.
mod dashboard;
mod editor;
mod metrics;
use armada_mac_kit::inspect;
use inspect::Inspect;
mod crew;
mod pane_parts;
pub use dashboard::VoyagePane;
use armada_mac_shell::look;
use armada_mac_shell::page_parts::{icon_path, labelled, tip, TEXT_BOX};
fn glyph(name: &str, size: gpui::Pixels, ink: gpui::Hsla) -> gpui::Svg {
    gpui::svg().path(icon_path(name)).size(size).flex_none().text_color(ink)
}
fn sans(look: &look::Look) -> gpui::SharedString {
    look.font_stack(look::token::FONT_SANS).into_iter().next().unwrap_or_default()
}
fn ring_colour(look: &look::Look) -> gpui::Hsla {
    look.edge(look::token::FOCUS_RING).map_or(look.color(look::token::ACCENT), |(_, colour)| colour)
}
use armada_mac_kit::{thread, PageStyle};
use armada_mac_model::Voyage;
use gpui::{div, img, prelude::*, App, Context, Image, ImageFormat, ListAlignment, ListState, Window};
use std::{rc::Rc, sync::{Arc, OnceLock}};

fn portraits() -> Rc<[Arc<Image>]> {
    static IMAGES: OnceLock<Vec<Arc<Image>>> = OnceLock::new();
    IMAGES.get_or_init(|| {
        use ImageFormat::{Gif, Png};
        let files: &[(ImageFormat, &[u8])] = &[
            (Gif, include_bytes!("../assets/first-mate.gif")),
            (Gif, include_bytes!("../assets/navigator.gif")),
            (Gif, include_bytes!("../assets/bosun.gif")),
            (Png, include_bytes!("../assets/carpenter.png")),
            (Png, include_bytes!("../assets/lookout.png")),
            (Png, include_bytes!("../assets/surveyor.png")),
            (Png, include_bytes!("../assets/quartermaster.png")),
        ];
        files.iter().map(|(format, bytes)| Arc::new(Image::from_bytes(*format, bytes.to_vec()))).collect()
    }).as_slice().into()
}

pub struct VoyagePage {
    voyage: Rc<Voyage>,
    portraits: Rc<[Arc<Image>]>,
    list: ListState,
    count: usize,
    animate: bool,
    style: fn(&App) -> PageStyle,
}

impl VoyagePage {
    pub fn new(voyage: Voyage, style: fn(&App) -> PageStyle, cx: &App) -> Self {
        let count = std::env::var("ARMADA_MAC_AVATARS").ok().and_then(|v| v.parse().ok()).unwrap_or(voyage.crew.len());
        let animate = std::env::var("ARMADA_MAC_MOTION").as_deref() != Ok("idle");
        let list = ListState::new(voyage.messages.len(), ListAlignment::Top, style(cx).portrait);
        let mut images=portraits().to_vec();
        if !animate {
            for (i,bytes) in [include_bytes!("../fixtures/crew/fm.jpg").as_slice(),include_bytes!("../fixtures/crew/nav.jpg"),include_bytes!("../fixtures/crew/bos.jpg")].into_iter().enumerate() {
                images[i]=Arc::new(Image::from_bytes(ImageFormat::Jpeg,bytes.to_vec()));
            }
        }
        Self { voyage: Rc::new(voyage), portraits: images.into(), list, style, count, animate }
    }
}

impl Render for VoyagePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = (self.style)(cx);
        let crew = self.voyage.crew.iter().zip(self.portraits.iter()).cycle().take(self.count).enumerate().map(|(index,(member, image))| {
            div().part(gpui::SharedString::from(format!("voyage.avatar.{index}"))).flex().items_center().gap(style.space).p(style.space)
                .child(img(image.clone()).size(style.portrait).when(!member.working || !self.animate, |img| img.opacity(0.55)))
                .child(div().flex().flex_col().child(member.name)
                    .child(div().text_color(style.muted).child(member.status)))
        });
        div().size_full().flex().flex_col().gap(style.space).p(style.space)
            .child(self.voyage.title)
            .child(div().flex().flex_wrap().children(crew))
            .child(thread(self.voyage.clone(), self.portraits.clone(), self.list.clone(), style))
    }
}
