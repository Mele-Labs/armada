use std::{fs, path::Path, sync::Arc};

use gpui::{
    App, HeadlessAppContext, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PlatformInput, Role, Window,
};
use ipc::{LookReport, LookStep};

use crate::{home_fixture::HomeFixture, labels::LabelBook};
use super::{viewport, HOME, STEPS};

fn input(window: &mut Window, cx: &mut App, step: usize) -> Result<(), String> {
    let button = match step {
        1 | 2 => "Open sitting",
        3 => "Back to Home",
        4 | 5 => {
            let key = if step == 4 { "tab" } else { "enter" };
            let keystroke = Keystroke::parse(key).map_err(|why| why.to_string())?;
            window.dispatch_keystroke(keystroke, cx);
            return Ok(());
        }
        _ => return Ok(()),
    };
    let position = cx.global::<LabelBook>().find(window.window_handle().window_id(), Role::Button, button)
        .ok_or_else(|| format!("no button named {button}"))?.bounds.center();
    let modifiers = Modifiers::none();
    window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent {
        position, modifiers, pressed_button: None,
    }), cx);
    if step != 1 {
        window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent {
            position, modifiers, button: MouseButton::Left, click_count: 1, first_mouse: false,
        }), cx);
        window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent {
            position, modifiers, button: MouseButton::Left, click_count: 1,
        }), cx);
    }
    Ok(())
}

fn show<T>(result: Result<T, impl std::fmt::Display>) -> Result<T, String> {
    result.map_err(|why| why.to_string())
}

pub(super) fn play(shots: &Path, comparison: Option<(&Path, &Path)>) -> Result<i32, String> {
    show(fs::create_dir_all(shots))?;
    let platform = gpui_platform::current_platform(true);
    let mut cx = HeadlessAppContext::with_platform(
        platform.text_system(), Arc::new(crate::assets::Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| cx.set_reduce_motion(true));
    let view = cx.update(HomeFixture::create)?;
    let window = show(cx.open_window(viewport(), move |window, cx| {
        view.read(cx).focus.clone().focus(window, cx);
        view
    }))?;
    show(cx.update_window(window.into(), |_, window, _| window.activate_window()))?;
    let mut report = LookReport { walk: HOME.into(), steps: Vec::new(), drifted: false };
    for (step, _) in STEPS.iter().enumerate() {
        for _ in 0..3 {
            cx.run_until_parked();
            show(cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx)))?;
        }
        show(cx.update_window(window.into(), |_, window, cx| input(window, cx, step)))??;
        for _ in 0..3 {
            cx.run_until_parked();
            show(cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx)))?;
        }
        let heading = if step == 2 || step == 5 { "Sitting" } else { "Home" };
        let found = show(cx.update_window(window.into(), |_, window, cx| {
            cx.global::<LabelBook>().find(window.window_handle().window_id(), Role::Heading, heading).is_some()
        }))?;
        if !found {
            return Err(format!("step {} did not reach {heading}", step + 1));
        }
        let picture = show(cx.capture_screenshot(window.into()))?;
        let file = format!("{HOME}-{:02}.png", step + 1);
        show(picture.save(shots.join(&file)))?;
        if let Some((against, _)) = comparison {
            let old = match image::open(against.join(&file)) {
                Ok(old) => Some(old.into_rgba8()),
                Err(image::ImageError::IoError(why)) if why.kind() == std::io::ErrorKind::NotFound => None,
                Err(why) => return Err(why.to_string()),
            };
            let matching = old.as_ref().filter(|old| old.dimensions() == picture.dimensions());
            let (mean, cells) = matching.map_or((1., 1.), |old| differences(old, &picture));
            let drifted = mean != 0.;
            report.drifted |= drifted;
            report.steps.push(LookStep {
                step: (step + 1) as u32, file, drifted, missing: old.is_none(), mean, cells,
                side_by_side: None, difference: None,
            });
        }
    }
    show(fs::write(shots.join(format!("{HOME}-steps.txt")), STEPS.join("\n") + "\n"))?;
    if let Some((_, out)) = comparison {
        show(fs::create_dir_all(out))?;
        show(fs::write(out.join("report.json"), show(ipc::encode(&report))?))?;
    }
    Ok(i32::from(report.drifted))
}

fn differences(before: &image::RgbaImage, after: &image::RgbaImage) -> (f32, f32) {
    let mut sum = 0u64;
    let mut changed = 0u64;
    for (left, right) in before.pixels().zip(after.pixels()) {
        let delta = left.0.iter().zip(right.0).map(|(left, right)| left.abs_diff(right)).max().unwrap_or_default();
        sum += u64::from(delta);
        changed += u64::from(delta > 16);
    }
    let count = f64::from(after.width()) * f64::from(after.height());
    ((sum as f64 / (count * 255.)) as f32, (changed as f64 / count) as f32)
}
