//! The caret, drawn over the page by a view of its own, which also notes where selected words stand. Its blink draws
//! this view again, and the page under it is drawn from gpui's cache.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{point, prelude::*, size, Bounds, ContentMask, Context, Entity, Role, Subscription, Task, Window};

use super::{LiveText, BLINK};
use crate::look::{token, ActiveLook};

pub(in crate::job_view::blocks) struct Caret {
    editor: Entity<LiveText>,
    on: bool,
    /// Whether the last frame drew it: it blinks only while it is drawn.
    seen: Rc<Cell<bool>>,
    _blink: Option<Task<()>>,
    _moved: Subscription,
}

impl Caret {
    pub(in crate::job_view::blocks) fn new(editor: Entity<LiveText>, cx: &mut Context<Self>) -> Self {
        let moved = cx.observe(&editor, |caret, _, cx| caret.restart(cx));
        Caret { editor, on: true, seen: Rc::default(), _blink: None, _moved: moved }
    }

    /// The caret moved or the words changed: it shows at once, and blinks from there.
    fn restart(&mut self, cx: &mut Context<Self>) {
        self.on = true;
        self._blink = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(BLINK).await;
            let going = this.update(cx, |this, cx| {
                // Each frame that draws the caret sets it again.
                if !this.seen.replace(false) {
                    this.on = true;
                    return false;
                }
                this.on = !this.on;
                cx.notify();
                true
            });
            if !matches!(going, Ok(true)) {
                return;
            }
        }));
        cx.notify();
    }
}

impl Render for Caret {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (editor, on, seen) = (self.editor.clone(), self.on, self.seen.clone());
        let look = cx.look().clone();
        gpui::canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                // Selected words are noted as the caret is, so a walk's ring keeps off what he is working on.
                if let Some(selected) = editor.read(cx).selection_drawn(window) {
                    window.with_content_mask(Some(ContentMask { bounds }), |window| crate::labels::note(Role::Mark, "Selection", selected, None, window, cx));
                    return;
                }
                let Some((at, line)) = editor.read(cx).caret_drawn(window) else { return };
                seen.set(true);
                let wide = look.length(token::BORDER_WIDTH) * 2.;
                let caret = Bounds::new(point(at.x - wide / 2., at.y), size(wide, line));
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    if on {
                        window.paint_quad(gpui::fill(caret, look.color(token::ACCENT)));
                    }
                    crate::labels::note(Role::Caret, "Caret", caret, None, window, cx);
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}
