//! Shared page elements. GPUI asks for the rows in the current viewport.
use std::rc::Rc;
use armada_mac_model::Voyage;
use gpui::{div, prelude::*, uniform_list, IntoElement};

pub fn thread(voyage: Rc<Voyage>) -> impl IntoElement {
    uniform_list("voyage-thread", voyage.messages.len(), move |range, _, _| {
        voyage.messages[range].iter().map(|message| {
            div().flex().flex_col()
                .child(message.author.clone())
                .child(message.body.clone())
        }).collect()
    }).flex_1()
}
