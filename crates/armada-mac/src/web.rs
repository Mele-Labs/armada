//! Stand-in for Classic's `web`: this app draws no web page, so a frame paints none and there are none to park.
//! `labels` calls these around each frame, as Classic's does.

use gpui::{App, Window};

/// A web page painted in a frame. None here.
#[derive(Clone)]
pub struct Painted;

pub fn painted_mark(_cx: &App) -> usize {
    0
}

pub fn painted_since(_mark: usize, _cx: &App) -> Vec<Painted> {
    Vec::new()
}

pub fn paint_again(_pages: &[Painted], _window: &mut Window, _cx: &mut App) {}

pub fn after_frame(_window: &mut Window, _cx: &mut App) {}
