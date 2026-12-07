//! Variable-height chat rows. GPUI retains list geometry between frames.
pub mod inspect;
use inspect::Inspect;
use gpui::{div, img, list, prelude::*, Hsla, Image, ListState, Pixels};
use armada_mac_model::Voyage;
use std::{rc::Rc, sync::Arc};

#[derive(Clone, Copy)]
pub struct PageStyle {
    pub space: Pixels,
    pub portrait: Pixels,
    pub radius: Pixels,
    pub panel: Hsla,
    pub muted: Hsla,
}

pub fn thread(voyage: Rc<Voyage>, portraits: Rc<[Arc<Image>]>, state: ListState, style: PageStyle) -> impl IntoElement {
    list(state, move |index, _, _| {
        let message = &voyage.messages[index];
        let author = message.sender.map(|i| voyage.crew[i].name).unwrap_or("You");
        let row = div().part(gpui::SharedString::from(format!("voyage.message.{index}"))).flex().gap(style.space).py(style.space);
        let row = match message.sender {
            Some(i) => row.child(img(portraits[i].clone()).size(style.portrait).flex_none()),
            None => row.justify_end(),
        };
        row.child(div().min_w_0().flex().flex_col().bg(style.panel).rounded(style.radius)
            .p(style.space).child(div().text_color(style.muted).child(author)).child(message.body.clone()))
            .into_any_element()
    }).flex_1().min_h_0()
}
