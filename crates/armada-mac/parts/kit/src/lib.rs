//! Variable-height chat rows. GPUI retains list geometry between frames.
pub mod inspect;
use inspect::Inspect;
use gpui::{div, img, list, prelude::*, ClipboardItem, Hsla, Image, ListState, Pixels};
use armada_mac_model::{MessageBody, Voyage};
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
        if let MessageBody::Artifact(artifact) = &message.body {
            let diagram = artifact.diagram;
            return div().part(gpui::SharedString::from(format!("voyage.artifact.{index}")))
                .group("voyage-artifact")
                .py(style.space)
                .child(div().flex().flex_col().items_center()
                    .children(diagram.lines().map(|line| div().child(line))))
                .child(
                    div().flex().items_center().justify_between().gap(style.space).pt(style.space)
                        .text_color(style.muted)
                        .opacity(0.)
                        .group_hover("voyage-artifact", |style| style.opacity(1.))
                        .child(artifact.title)
                        .child(
                            div().id(("copy-artifact", index)).cursor_pointer()
                                .child("Copy diagram")
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(diagram.to_owned()));
                                }),
                        ),
                )
                .into_any_element();
        }
        let MessageBody::Text(body) = &message.body else { unreachable!() };
        let author = message.sender.map(|i| voyage.crew[i].name).unwrap_or("You");
        let row = div().part(gpui::SharedString::from(format!("voyage.message.{index}"))).flex().gap(style.space).py(style.space);
        let row = match message.sender {
            Some(i) => row.child(img(portraits[i].clone()).size(style.portrait).flex_none()),
            None => row.justify_end(),
        };
        row.child(div().min_w_0().flex().flex_col().bg(style.panel).rounded(style.radius)
            .p(style.space).child(div().text_color(style.muted).child(author)).child(body.clone()))
            .into_any_element()
    }).flex_1().min_h_0()
}
