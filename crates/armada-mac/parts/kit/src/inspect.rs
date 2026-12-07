//! Option exposes the stable part ID and the Rust call site which drew it.
use gpui::{div, prelude::*, Div, SharedString, Stateful};
use std::{cell::Cell, panic::Location};
thread_local! { pub static ENABLED: Cell<bool> = const { Cell::new(false) }; }
pub trait Inspect {
    #[track_caller]
    fn part(self, id: impl Into<SharedString>) -> Stateful<Div>;
}
impl Inspect for Div {
    #[track_caller]
    fn part(self, id: impl Into<SharedString>) -> Stateful<Div> {
        let id=id.into();
        let where_=Location::caller();
        self.id(id.clone()).when(ENABLED.get(), |element| element.relative().child(
            div().absolute().whitespace_nowrap().top_0().left_0().bg(gpui::black()).text_color(gpui::white()).text_xs()
                .child(format!("{id} · {}:{}",where_.file(),where_.line()))))
    }
}
