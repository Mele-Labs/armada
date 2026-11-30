//! `--prototype-pictures <part.json> <dir>`: one prototype part drawn headless, a PNG a state in the scene's order and
//! `states.json` beside them, so Fleet can show the phone a scene only this app can draw.
//! `crates/ipc/operations/get_prototype_pictures.toml`.
//!
//! **A state is never cut.** Each is laid out in a window [`FIRST_HEIGHT`] tall and measured; where one is taller, the
//! window opens again as tall as the tallest, and each picture is cropped to its own state's height. A scene that fills
//! whatever height it is given is drawn [`FIRST_HEIGHT`] tall. A scene that declares no state is one picture, of the
//! state id [`WHOLE`].

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use gpui::{px, size, AnyWindowHandle, AppContext, Entity, HeadlessAppContext};
use ipc::PrototypeStateFile;

use super::markup;
use super::{Home, PrototypeView, Source};

/// The width a state is drawn at where the command line names none, in points: a phone's.
pub const WIDTH: f32 = 480.;
/// The height each state is first laid out in.
const FIRST_HEIGHT: f32 = 960.;
/// The tallest window drawn, in points: twice it is under the largest texture the GPU draws.
const MOST_HEIGHT: f32 = 8000.;
/// The one picture of a scene that declares no state.
pub const WHOLE: &str = "scene";

/// The file in the folder that says, in one line, why nothing was drawn. Fleet reads it.
pub const TROUBLE: &str = "trouble.txt";

/// The scene in `source` in a window of `width` by `height` points.
fn opened(cx: &mut HeadlessAppContext, source: &Source, width: f32, height: f32) -> Result<(AnyWindowHandle, Entity<PrototypeView>), String> {
    let held: Rc<RefCell<Option<Entity<PrototypeView>>>> = Rc::default();
    let keep = held.clone();
    let source = source.clone();
    let handle: AnyWindowHandle = cx
        .open_window(size(px(width), px(height)), move |_, cx| {
            let view = cx.new(|cx| PrototypeView::new(source, Home::Shot, cx));
            *keep.borrow_mut() = Some(view.clone());
            view
        })
        .map_err(|why| why.to_string())?
        .into();
    let view = held.borrow().clone().ok_or("the scene's window did not open")?;
    cx.update_window(handle, |_, window, _| window.activate_window()).map_err(|why| why.to_string())?;
    Ok((handle, view))
}

/// `state` drawn, and how tall the scene was laid out.
fn shown(cx: &mut HeadlessAppContext, handle: AnyWindowHandle, view: &Entity<PrototypeView>, state: &str) -> Result<f32, String> {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.go(state, cx))).map_err(|why| why.to_string())?;
    super::shots::draw(cx, handle, 3)?;
    let tall = cx.update_window(handle, |_, _, cx| view.read(cx).scene_height()).map_err(|why| why.to_string())?;
    tall.ok_or_else(|| format!("the state {state} was not laid out"))
}

/// Draw each state of the part in the file `part` into `dir`, `width` points wide.
pub fn run(part: &Path, dir: &Path, width: f32) -> Result<(), String> {
    let text = std::fs::read(part).map_err(|why| format!("{}: {why}", part.display()))?;
    let prototype: ipc::PrototypePart = ipc::decode("a prototype part", &text).map_err(|why| format!("{}: {why}", part.display()))?;
    let scene = markup::parse(&prototype.markup).map_err(|why| format!("the scene did not parse: {why}"))?;
    let mut views: Vec<markup::View> = scene.views.iter().filter(|view| !view.id.is_empty()).cloned().collect();
    if views.is_empty() {
        let title = Some(scene.title.trim()).filter(|title| !title.is_empty()).unwrap_or(&prototype.scene).to_string();
        views.push(markup::View { id: WHOLE.to_string(), title, says: None });
    }
    std::fs::create_dir_all(dir).map_err(|why| format!("{}: {why}", dir.display()))?;
    let source = Source::from(&prototype);
    let mut cx = crate::shot_check::headless();

    let (mut handle, mut view) = opened(&mut cx, &source, width, FIRST_HEIGHT)?;
    let mut heights = Vec::new();
    for one in &views {
        heights.push(shown(&mut cx, handle, &view, &one.id)?);
    }
    let tallest = heights.iter().copied().fold(FIRST_HEIGHT, f32::max).min(MOST_HEIGHT);
    let window = if tallest > FIRST_HEIGHT {
        (handle, view) = opened(&mut cx, &source, width, tallest.ceil())?;
        tallest.ceil()
    } else {
        FIRST_HEIGHT
    };

    let mut written = Vec::new();
    for (at, one) in views.iter().enumerate() {
        let tall = shown(&mut cx, handle, &view, &one.id)?.min(window);
        let picture = cx.capture_screenshot(handle).map_err(|why| why.to_string())?;
        let scale = picture.width() as f32 / width;
        let cut = ((tall * scale).ceil() as u32).clamp(1, picture.height());
        let picture = image::imageops::crop_imm(&picture, 0, 0, picture.width(), cut).to_image();
        let file = format!("{:02}-{}.png", at + 1, crate::shot_check::slug(&one.id));
        let path = dir.join(&file);
        picture.save(&path).map_err(|why| format!("{}: {why}", path.display()))?;
        written.push(PrototypeStateFile { id: one.id.clone(), title: one.title.clone(), says: one.says.clone(), file, width: picture.width(), height: picture.height() });
    }
    let path = dir.join("states.json");
    let listed = ipc::encode(&written).map_err(|why| why.to_string())?;
    std::fs::write(&path, listed).map_err(|why| format!("{}: {why}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(markup: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("prototype-pictures-{}-{}", std::process::id(), markup.len()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("part.json");
        let prototype = ipc::PrototypePart { scene: "ready.html".into(), markup: markup.into(), ..Default::default() };
        std::fs::write(&file, ipc::encode(&prototype).unwrap()).unwrap();
        file
    }

    #[test]
    fn markup_with_no_scene_is_refused_in_one_line_before_anything_is_drawn() {
        let out = std::env::temp_dir().join(format!("prototype-pictures-out-{}", std::process::id()));
        let why = run(&part("<p>no scene here</p>"), &out, WIDTH).unwrap_err();
        assert_eq!(why, "the scene did not parse: the markup has no <scene>");
        assert!(!out.exists(), "nothing is written");
    }

}
