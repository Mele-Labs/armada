//! The Voyage page. Its shell supplies the model and the surrounding theme.
use std::rc::Rc;
use armada_mac_model::Voyage;
use gpui::{div, prelude::*, Context, Window};

pub struct VoyagePage {
    voyage: Rc<Voyage>,
}

impl VoyagePage {
    pub fn new(voyage: Voyage) -> Self {
        Self { voyage: Rc::new(voyage) }
    }
}

impl Render for VoyagePage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().flex_col()
            .child(self.voyage.title.clone())
            .child(armada_mac_kit::thread(self.voyage.clone()))
    }
}
