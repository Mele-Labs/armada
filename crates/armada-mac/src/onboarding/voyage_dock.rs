//! Rearrangeable Voyage fixture blocks and a side-by-side reference dock.

use gpui::prelude::*;
use gpui::{Render, SharedString};

use super::{div, words, Context, Div, Onboarding, Route, Window};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Block {
    Sitting,
    Plan,
    Thread,
    Evidence,
}

impl Block {
    fn title(self) -> &'static str {
        match self {
            Self::Sitting => "voyage_dock.sitting",
            Self::Plan => "voyage_dock.plan",
            Self::Thread => "voyage_dock.thread",
            Self::Evidence => "voyage_dock.evidence",
        }
    }
}

#[derive(Clone, Copy)]
enum Reference {
    Policy,
    PullRequest,
    Trace,
}

impl Reference {
    fn title(self) -> &'static str {
        match self {
            Self::Policy => "voyage_dock.policy",
            Self::PullRequest => "voyage_dock.pr",
            Self::Trace => "voyage_dock.trace",
        }
    }

    fn detail(self) -> &'static str {
        match self {
            Self::Policy => "voyage_dock.policy_body",
            Self::PullRequest => "pr_fixture.lookout_note",
            Self::Trace => "voyage_dock.trace_body",
        }
    }
}

#[derive(Clone, Copy)]
struct Drag(Block);

struct Preview(SharedString);

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(self.0.clone())
    }
}

pub(super) struct Dock {
    visible: Vec<Block>,
    hidden: Vec<Block>,
    picker: bool,
    reference: Option<Reference>,
    last_reference: Reference,
    page_share: f32,
    swapped: bool,
    expanded: bool,
    decision: Option<&'static str>,
    thread_artifacts: bool,
}

impl Default for Dock {
    fn default() -> Self {
        Self {
            visible: vec![Block::Sitting, Block::Plan, Block::Thread, Block::Evidence],
            hidden: Vec::new(),
            picker: false,
            reference: None,
            last_reference: Reference::Policy,
            page_share: 0.5,
            swapped: false,
            expanded: false,
            decision: None,
            thread_artifacts: false,
        }
    }
}

impl Dock {
    pub(super) fn open_fixture_reference(&mut self) {
        self.reference = Some(Reference::Policy);
    }

    fn move_block(&mut self, block: Block, gap: usize) {
        let Some(source) = self
            .visible
            .iter()
            .position(|candidate| *candidate == block)
        else {
            return;
        };
        self.visible.remove(source);
        self.visible.insert(gap - usize::from(source < gap), block);
    }
}

impl Onboarding {
    fn open_dock_reference(&mut self, reference: Reference, cx: &mut Context<Self>) {
        self.voyage_dock.reference = Some(reference);
        self.voyage_dock.last_reference = reference;
        cx.notify();
    }

    fn dock_links(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .gap(self.look.length("caption-gap"))
            .children(
                [Reference::Policy, Reference::PullRequest, Reference::Trace]
                    .into_iter()
                    .map(|reference| {
                        self.action(reference.title(), true, false, cx, move |this, _, cx| {
                            this.open_dock_reference(reference, cx)
                        })
                    }),
            )
    }

    pub(super) fn offline_recovery_voyage(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let plan = div()
            .flex()
            .flex_col()
            .gap(look.length("item-gap"))
            .children(
                [
                    ("voyage_dock.plan_trace", Reference::Trace),
                    ("voyage_dock.plan_ids", Reference::PullRequest),
                    ("voyage_dock.plan_policy", Reference::Policy),
                    ("voyage_dock.plan_sidebar", Reference::Policy),
                ]
                .map(|(key, reference)| {
                    div().id(key).child(
                        crate::chartroom::list_row(look)
                            .child(div().flex_1().child(words::get(key)))
                            .child(self.action(
                                reference.title(),
                                true,
                                false,
                                cx,
                                move |this, _, cx| this.open_dock_reference(reference, cx),
                            )),
                    )
                }),
            );
        let thread = div()
            .flex()
            .flex_col()
            .gap(look.length("item-gap"))
            .children(
                [
                    "voyage_dock.thread_report",
                    "voyage_dock.thread_trace",
                    "voyage_dock.trace_body",
                ]
                .map(|key| {
                    crate::chartroom::list_row(look)
                        .child(words::get("onboarding.first_mate"))
                        .child(div().flex_1().child(words::get(key)))
                }),
            )
            .child(self.dock_links(cx));
        div()
            .flex()
            .flex_col()
            .gap(look.length("panel-gap"))
            .child(
                self.action("onboarding.voyages", true, false, cx, |this, window, cx| {
                    this.go(Route::Voyages, window, cx)
                }),
            )
            .child(
                div()
                    .font_family("Voyage Label")
                    .text_size(look.length("display-text"))
                    .child(words::get("workspace_pages.offline_recovery")),
            )
            .child(self.voyage_dock(plan, thread, cx))
    }

    fn voyage_dock(&self, plan: Div, thread: Div, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let state = &self.voyage_dock;
        let mut plan = Some(plan);
        let mut thread = Some(thread);
        let mut blocks = div().flex().flex_col().flex_1().min_w_0();
        for (index, block) in state.visible.iter().copied().enumerate() {
            let content = match block {
                Block::Plan => plan.take().unwrap_or_else(div),
                Block::Thread => div()
                    .child(
                        div()
                            .flex()
                            .gap(look.length("caption-gap"))
                            .child(self.action(
                                "voyage_dock.thread_all",
                                true,
                                !state.thread_artifacts,
                                cx,
                                |this, _, cx| {
                                    this.voyage_dock.thread_artifacts = false;
                                    cx.notify();
                                },
                            ))
                            .child(self.action(
                                "artifacts.title",
                                true,
                                state.thread_artifacts,
                                cx,
                                |this, _, cx| {
                                    this.voyage_dock.thread_artifacts = true;
                                    cx.notify();
                                },
                            )),
                    )
                    .child(if state.thread_artifacts {
                        self.dock_links(cx)
                    } else {
                        thread.take().unwrap_or_else(div)
                    }),
                Block::Sitting => div()
                    .flex()
                    .flex_col()
                    .gap(look.length("item-gap"))
                    .child(self.dock_links(cx))
                    .child(
                        div()
                            .font_weight(look.weight("title-weight"))
                            .child(words::get("voyage_dock.sitting_prompt")),
                    )
                    .when(state.decision.is_none(), |body| {
                        body.child(words::get("voyage_dock.sitting_detail")).child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(look.length("caption-gap"))
                                .children(["voyage_dock.reject", "voyage_dock.defer"].map(|key| {
                                    self.action(
                                        key,
                                        true,
                                        key == "voyage_dock.defer",
                                        cx,
                                        move |this, _, cx| {
                                            this.voyage_dock.decision = Some(key);
                                            cx.notify();
                                        },
                                    )
                                })),
                        )
                    })
                    .when_some(state.decision, |body, decision| {
                        body.child(words::get("voyage_dock.recorded"))
                            .child(words::get(decision))
                            .child(self.action(
                                "voyage_dock.change_decision",
                                true,
                                false,
                                cx,
                                |this, _, cx| {
                                    this.voyage_dock.decision = None;
                                    cx.notify();
                                },
                            ))
                    }),
                Block::Evidence => div()
                    .child(words::get("voyage_dock.trace_body"))
                    .child(self.dock_links(cx)),
            };
            let accent = look.color("primary");
            blocks = blocks
                .child(
                    div()
                        .id(("voyage.gap", index))
                        .h(look.length("item-gap"))
                        .drag_over(move |gap, _: &Drag, _, _| gap.bg(accent))
                        .on_drop(cx.listener(move |this, drag: &Drag, _, cx| {
                            this.voyage_dock.move_block(drag.0, index);
                            cx.notify();
                        })),
                )
                .child(
                    div().id(block.title()).child(
                        self.card()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_wrap()
                                    .gap(look.length("caption-gap"))
                                    .child(
                                        div()
                                            .id(block.title())
                                            .cursor_grab()
                                            .flex_1()
                                            .child(words::get(block.title()))
                                            .on_drag(Drag(block), move |_, _, _, cx| {
                                                cx.new(|_| {
                                                    Preview(words::get(block.title()).into())
                                                })
                                            }),
                                    )
                                    .child(self.action(
                                        "home_blocks.earlier",
                                        index > 0,
                                        false,
                                        cx,
                                        move |this, _, cx| {
                                            this.voyage_dock.move_block(block, index - 1);
                                            cx.notify();
                                        },
                                    ))
                                    .child(self.action(
                                        "home_blocks.later",
                                        index + 1 < state.visible.len(),
                                        false,
                                        cx,
                                        move |this, _, cx| {
                                            this.voyage_dock.move_block(block, index + 2);
                                            cx.notify();
                                        },
                                    ))
                                    .child(self.action(
                                        "voyage_dock.remove",
                                        true,
                                        false,
                                        cx,
                                        move |this, _, cx| {
                                            this.voyage_dock
                                                .visible
                                                .retain(|candidate| *candidate != block);
                                            this.voyage_dock.hidden.push(block);
                                            cx.notify();
                                        },
                                    )),
                            )
                            .child(content),
                    ),
                );
        }
        let end = state.visible.len();
        let accent = look.color("primary");
        blocks = blocks.child(
            div()
                .id("voyage.gap.end")
                .h(look.length("item-gap"))
                .drag_over(move |gap, _: &Drag, _, _| gap.bg(accent))
                .on_drop(cx.listener(move |this, drag: &Drag, _, cx| {
                    this.voyage_dock.move_block(drag.0, end);
                    cx.notify();
                })),
        );
        let toolbar = div()
            .flex()
            .flex_wrap()
            .gap(look.length("item-gap"))
            .children(
                [
                    ("voyage_dock.split_40", 0.4),
                    ("voyage_dock.split_50", 0.5),
                    ("voyage_dock.split_65", 0.65),
                ]
                .into_iter()
                .map(|(key, share)| {
                    self.action(
                        key,
                        state.reference.is_some(),
                        state.page_share == share,
                        cx,
                        move |this, _, cx| {
                            this.voyage_dock.page_share = share;
                            cx.notify();
                        },
                    )
                }),
            )
            .child(self.action(
                "voyage_dock.swap",
                state.reference.is_some(),
                false,
                cx,
                |this, _, cx| {
                    this.voyage_dock.swapped = !this.voyage_dock.swapped;
                    cx.notify();
                },
            ))
            .child(self.action(
                if state.reference.is_some() {
                    "voyage_dock.hide"
                } else {
                    "voyage_dock.show"
                },
                true,
                false,
                cx,
                |this, _, cx| {
                    this.voyage_dock.expanded = false;
                    if this.voyage_dock.reference.take().is_none() {
                        this.voyage_dock.reference = Some(this.voyage_dock.last_reference);
                    }
                    cx.notify();
                },
            ))
            .child(self.action(
                "home_blocks.add",
                !state.hidden.is_empty(),
                state.picker,
                cx,
                |this, _, cx| {
                    this.voyage_dock.picker = !this.voyage_dock.picker;
                    cx.notify();
                },
            ));
        let mut columns = div().flex().items_start().gap(look.length("panel-gap"));
        if let Some(reference) = state.reference {
            let panel = self
                .card()
                .w(gpui::relative(if state.expanded {
                    1.
                } else {
                    1. - state.page_share
                }))
                .flex_none()
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .gap(look.length("item-gap"))
                        .child(words::get(reference.title()))
                        .child(self.action(
                            if state.expanded {
                                "voyage_dock.back"
                            } else {
                                "voyage_dock.expand"
                            },
                            true,
                            false,
                            cx,
                            |this, _, cx| {
                                this.voyage_dock.expanded = !this.voyage_dock.expanded;
                                cx.notify();
                            },
                        ))
                        .child(
                            self.action("voyage_dock.hide", true, false, cx, |this, _, cx| {
                                this.voyage_dock.reference = None;
                                this.voyage_dock.expanded = false;
                                cx.notify();
                            }),
                        ),
                )
                .child(words::get(reference.detail()))
                .when(matches!(reference, Reference::PullRequest), |panel| {
                    panel.child(self.action(
                        "pr_fixture.inspect",
                        true,
                        false,
                        cx,
                        |this, window, cx| this.go(Route::FixturePullRequest(422), window, cx),
                    ))
                });
            columns = if state.expanded {
                columns.child(panel)
            } else if state.swapped {
                columns.child(panel).child(blocks)
            } else {
                columns.child(blocks).child(panel)
            };
        } else {
            columns = columns.child(blocks);
        }
        div()
            .flex()
            .flex_col()
            .child(toolbar)
            .when(state.picker, |page| {
                page.child(
                    self.card()
                        .children(state.hidden.iter().copied().map(|block| {
                            self.action(block.title(), true, false, cx, move |this, _, cx| {
                                this.voyage_dock
                                    .hidden
                                    .retain(|candidate| *candidate != block);
                                this.voyage_dock.visible.push(block);
                                this.voyage_dock.picker = false;
                                cx.notify();
                            })
                        })),
                )
            })
            .child(columns)
    }
}
