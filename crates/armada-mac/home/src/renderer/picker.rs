//! The in-place Home block picker uses the overview slot's registered kinds.

use gpui::{div, prelude::*, Context, Div, FocusHandle, Role, Window};
use gpui_component::button::Button;

use super::HomeFixture;

const BUDGET: &str = "fixture.home.budget";

pub(super) struct Picker {
    focus: FocusHandle,
}

impl HomeFixture {
    pub(super) fn open_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_inspector();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        self.picker = Some(Picker { focus });
        cx.notify();
    }

    pub(super) fn close_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picker = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn block_picker_prompt(&self, cx: &mut Context<Self>) -> Div {
        armada_mac_ui::chartroom::card(&self.look, self.color("surface-container-low"))
            .flex_row().items_center().justify_between()
            .child(div().flex().items_center().gap(self.length("item-gap"))
                .child(div().font_family("Fragment Mono").px(self.length("item-gap"))
                    .rounded(self.length("item-radius")).bg(self.color("surface-container-high")).child("/"))
                .child(self.word("home_blocks.add_hint")))
            .child(self.inspector_button("home_blocks.add", cx, Self::open_picker))
    }

    pub(super) fn block_picker(&self, cx: &mut Context<Self>) -> Option<Div> {
        let picker = self.picker.as_ref()?;
        let mut card = armada_mac_ui::chartroom::card(&self.look, self.color("surface-container-high"));
        card = card.child(div().flex().items_center().justify_between()
            .child(self.word("home_blocks.add"))
            .child(self.inspector_button("home_blocks.close_picker", cx, Self::close_picker)));
        Some(if self.layout.can_insert(BUDGET) {
            let label = self.word("home_blocks.add_budget");
            let button = Button::new("home.add-budget").label(label).track_focus(&picker.focus).tab_stop(true)
                .on_click(cx.listener(|this, _, window, cx| {
                    if this.layout.insert(BUDGET, this.layout.order().len()) {
                        this.save_layout();
                        this.close_picker(window, cx);
                    }
                }));
            card.child(self.label(div().id("home.add-budget-target").self_start().child(button), Role::Button, label))
        } else {
            card.child(div().id("home.blocks-empty").track_focus(&picker.focus).child(self.word("home_blocks.no_blocks")))
        })
    }
}
