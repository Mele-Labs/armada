//! Crew strip and conversation for one Voyage.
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
    style: fn(&App) -> PageStyle,
}

impl VoyagePage {
    pub fn new(voyage: Voyage, style: fn(&App) -> PageStyle, cx: &App) -> Self {
        let list = ListState::new(voyage.messages.len(), ListAlignment::Top, style(cx).portrait);
        Self { voyage: Rc::new(voyage), portraits: portraits(), list, style }
    }
}

impl Render for VoyagePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let style = (self.style)(cx);
        let crew = self.voyage.crew.iter().zip(self.portraits.iter()).map(|(member, image)| {
            div().flex().items_center().gap(style.space).p(style.space)
                .child(img(image.clone()).size(style.portrait).when(!member.working, |img| img.opacity(0.55)))
                .child(div().flex().flex_col().child(member.name)
                    .child(div().text_color(style.muted).child(member.status)))
        });
        div().size_full().flex().flex_col().gap(style.space).p(style.space)
            .child(self.voyage.title)
            .child(div().flex().flex_wrap().children(crew))
            .child(thread(self.voyage.clone(), self.portraits.clone(), self.list.clone(), style))
    }
}
