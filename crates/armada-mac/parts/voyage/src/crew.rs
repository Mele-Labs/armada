//! The crew's faces, as the Voyage pane and the sitting draw them: a round portrait, ringed in the accent while that crew member
//! is working. The pictures are the ones the crew design page embeds, kept beside the walks' fixtures; no Fleet wire carries one yet.

use std::sync::{Arc, OnceLock};

use gpui::{div, img, point, prelude::*, px, BoxShadow, Div, Image, ImageFormat, ObjectFit, Pixels, StyledImage};

use crate::look::{token, Look};

/// The five who crew a Voyage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crew {
    FirstMate,
    Navigator,
    Bosun,
    Carpenter,
    Lookout,
}

impl Crew {
    /// The name a person reads, which a portrait's label carries.
    pub fn name(self) -> &'static str {
        match self {
            Crew::FirstMate => "First mate",
            Crew::Navigator => "Navigator",
            Crew::Bosun => "Bosun",
            Crew::Carpenter => "Carpenter",
            Crew::Lookout => "Lookout",
        }
    }

    fn at(self) -> usize {
        self as usize
    }

    fn bytes(self) -> &'static [u8] {
        match self {
            Crew::FirstMate => include_bytes!("../fixtures/crew/fm.jpg"),
            Crew::Navigator => include_bytes!("../fixtures/crew/nav.jpg"),
            Crew::Bosun => include_bytes!("../fixtures/crew/bos.jpg"),
            Crew::Carpenter => include_bytes!("../fixtures/crew/car.jpg"),
            Crew::Lookout => include_bytes!("../fixtures/crew/look.jpg"),
        }
    }
}

/// The face of `who` as gpui decodes it, made once so the asset cache keeps one decode of each.
fn face(who: Crew) -> Arc<Image> {
    static FACES: OnceLock<Vec<Arc<Image>>> = OnceLock::new();
    let faces = FACES.get_or_init(|| {
        [Crew::FirstMate, Crew::Navigator, Crew::Bosun, Crew::Carpenter, Crew::Lookout]
            .into_iter()
            .map(|one| Arc::new(Image::from_bytes(ImageFormat::Jpeg, one.bytes().to_vec())))
            .collect()
    });
    faces[who.at()].clone()
}

/// A round portrait `side` across (`.pt`). `live` rings it in the accent with a soft halo, as a crew member at work is
/// shown; `dim` greys it and fades it, as one asleep is.
pub fn portrait(look: &Look, who: Crew, side: Pixels, live: bool, dim: bool) -> Div {
    let edge = if live { look.color(token::ACCENT) } else { look.color(token::BORDER_DEFAULT) };
    let halo = vec![BoxShadow { color: look.color(token::ACCENT_FAINT), offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: look.length(token::SPACE_1) - px(1.), inset: false }];
    div()
        .flex_none()
        .size(side)
        .rounded(side / 2.)
        .overflow_hidden()
        .border(look.length(token::BORDER_WIDTH))
        .border_color(edge)
        .bg(look.color(token::BG_HOVER))
        .when(live, |face| face.shadow(halo))
        .when(dim, |face| face.opacity(0.4))
        .child(img(if live { crate::portraits()[who.at()].clone() } else { face(who) }).size_full().object_fit(ObjectFit::Cover).grayscale(dim))
}
