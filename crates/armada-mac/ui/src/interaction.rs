//! Pointer feedback for Chartroom controls. Animation changes paint only.

use std::time::{Duration, Instant};

use gpui::{div, prelude::*, AnyElement, App, Hsla, Pixels, SharedString, Window};

use crate::tokens::Tokens;

pub fn hover_feedback(
    look: &Tokens, id: impl Into<SharedString>, enabled: bool, element: impl IntoElement,
) -> AnyElement {
    let content = element.into_any_element();
    if !enabled {
        return content;
    }
    HoverFeedback {
        id: id.into(),
        shade: look.color("on-surface").opacity(0.10),
        radius: look.length("item-radius"),
        duration: look.duration("state-change"),
        content,
    }.into_any_element()
}

#[derive(IntoElement)]
struct HoverFeedback {
    id: SharedString,
    shade: Hsla,
    radius: Pixels,
    duration: Duration,
    content: AnyElement,
}

struct Transition {
    from: f32,
    target: f32,
    started: Instant,
}

impl Transition {
    fn amount(&self, now: Instant, duration: Duration) -> f32 {
        let elapsed = now.saturating_duration_since(self.started);
        if elapsed >= duration {
            return self.target;
        }
        let t = elapsed.as_secs_f32() / duration.as_secs_f32();
        self.from + (self.target - self.from) * (1. - (1. - t).powi(3))
    }
}

impl RenderOnce for HoverFeedback {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id: SharedString = format!("hover:{}", self.id).into();
        let now = cx.background_executor().now();
        let state = window.use_keyed_state(id.clone(), cx, |_, _| Transition { from: 0., target: 0., started: now });
        let duration = if cx.reduce_motion() { Duration::ZERO } else { self.duration };
        let transition = state.read(cx);
        let amount = transition.amount(now, duration);
        if amount != transition.target {
            window.request_animation_frame();
        }
        div().id(id).relative().child(self.content)
            .when(amount > 0., |row| row.child(div().absolute().inset_0()
                .rounded(self.radius).bg(self.shade.opacity(amount))))
            .on_hover(move |hovered, _, cx| {
                let now = cx.background_executor().now();
                state.update(cx, |transition, cx| {
                    let target = if *hovered { 1. } else { 0. };
                    if target != transition.target {
                        *transition = Transition { from: transition.amount(now, duration), target, started: now };
                        cx.notify();
                    }
                });
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_can_reverse_without_a_jump_and_respects_reduce_motion() {
        let start = Instant::now();
        let duration = Duration::from_millis(120);
        let enter = Transition { from: 0., target: 1., started: start };
        let mid = start + duration / 2;
        let amount = enter.amount(mid, duration);
        assert!(amount > 0. && amount < 1.);
        let leave = Transition { from: amount, target: 0., started: mid };
        assert_eq!(leave.amount(mid, duration), amount);
        assert_eq!(leave.amount(mid + duration, duration), 0.);
        assert_eq!(enter.amount(start, Duration::ZERO), 1.);
    }
}
