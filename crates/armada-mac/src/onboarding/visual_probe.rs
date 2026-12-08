//! Headless-only measurements for the Stitch/GPUI comparison pilot.

use std::{collections::BTreeMap, path::PathBuf};

use gpui::{canvas, prelude::*, AbsoluteLength, App, Pixels, Rgba, Window};
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Fault {
    Footer,
    Weight,
    Corners,
    Motion,
}

pub(super) struct Probe {
    path: PathBuf,
    fault: Option<Fault>,
    parts: BTreeMap<String, Value>,
}

impl gpui::Global for Probe {}

impl Probe {
    pub(super) fn from_env() -> Result<Option<Self>, String> {
        let Some(path) = std::env::var_os("ARMADA_VISUAL_PARTS") else { return Ok(None) };
        let fault = match std::env::var("ARMADA_VISUAL_FAULT").as_deref() {
            Err(std::env::VarError::NotPresent) => None,
            Ok("footer") => Some(Fault::Footer),
            Ok("weight") => Some(Fault::Weight),
            Ok("corners") => Some(Fault::Corners),
            Ok("motion") => Some(Fault::Motion),
            _ => return Err("unknown ARMADA_VISUAL_FAULT".to_owned()),
        };
        Ok(Some(Self { path: path.into(), fault, parts: BTreeMap::new() }))
    }

    pub(super) fn save(&self, window: &Window) -> Result<(), String> {
        let viewport = window.viewport_size();
        let report = json!({
            "version": 1,
            "viewport": [f32::from(viewport.width), f32::from(viewport.height)],
            "parts": self.parts,
        });
        std::fs::write(&self.path, report.to_string()).map_err(|why| why.to_string())
    }
}

pub(super) fn fault(cx: &App, fault: Fault) -> bool {
    cx.try_global::<Probe>().is_some_and(|probe| probe.fault == Some(fault))
}

fn length(length: Option<AbsoluteLength>, rem: Pixels) -> f32 {
    length.map_or(0., |length| length.to_pixels(rem).into())
}

pub(super) fn part<E: Styled + ParentElement>(
    mut element: E, cx: &App, id: String, parent: Option<String>,
) -> E {
    if cx.try_global::<Probe>().is_none() {
        return element;
    }
    let style = element.style();
    let opacity = style.opacity.unwrap_or(1.);
    let radii = style.corner_radii.clone();
    let widths = style.border_widths.clone();
    let rgba = |color| {
        let Rgba { r, g, b, a } = Rgba::from(color);
        [r, g, b, a]
    };
    let border = style.border_color.map(rgba);
    let fill = style.background.as_ref().and_then(|fill| fill.color()).and_then(|fill| fill.as_solid()).map(rgba);
    element.child(canvas(|_, _, _| (), move |bounds, _, window, cx| {
        let rem = window.rem_size();
        let text = window.text_style();
        cx.global_mut::<Probe>().parts.insert(id.clone(), json!({
            "parent": parent,
            "bounds": [f32::from(bounds.origin.x), f32::from(bounds.origin.y),
                f32::from(bounds.size.width), f32::from(bounds.size.height)],
            "font_weight": text.font_weight.0,
            "font_family": text.font_family.as_ref(),
            "font_size": f32::from(text.font_size.to_pixels(rem)),
            "opacity": opacity,
            "radii": ([radii.top_left, radii.top_right, radii.bottom_right, radii.bottom_left].map(|edge| length(edge, rem))),
            "borders": ([widths.top, widths.right, widths.bottom, widths.left].map(|edge| length(edge, rem))),
            "border_color": border,
            "fill": fill,
        }));
    }).absolute().inset_0())
}
