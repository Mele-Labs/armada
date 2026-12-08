use gpui_component::Selectable;

use super::*;

impl Onboarding {
    pub(super) fn overview_heading(&self, key: &'static str, detail: &'static str, actions: Div) -> Div {
        let look = &self.look;
        div().flex().flex_wrap().items_end().justify_between().gap(look.length("rail-padding"))
            .pb(look.length("rail-padding")).border_b_1().border_color(look.color("outline-variant"))
            .child(div().flex().flex_col().gap(look.length("caption-gap"))
                .child(labelled(div().id("workspace.heading").font_family("Voyage Label")
                    .font_weight(look.weight("title-weight")).text_size(look.length("display-text"))
                    .line_height(look.length("display-line")).child(words::get(key)), Role::Heading, words::get(key)))
                .child(div().text_color(look.color("on-surface-variant")).child(words::get(detail))))
            .child(actions)
    }

    pub(super) fn voyages(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let modes = div().flex().gap(look.length("caption-gap")).children([
            (true, "onboarding.voyages_gallery"), (false, "onboarding.voyages_list"),
        ].into_iter().map(|(gallery, key)| Button::new(key).label(words::get(key))
            .selected(self.voyage_gallery == gallery).on_click(cx.listener(move |this, _, _, cx| {
                this.voyage_gallery = gallery;
                cx.notify();
            }))));
        let header = self.overview_heading("onboarding.voyages", "onboarding.voyages_order",
            div().flex().items_center().gap(look.length("item-gap")).child(modes)
                .child(self.action("onboarding.new_voyage", true, true, cx, |this, window, cx| {
                    this.go(Route::Compose, window, cx);
                })));
        let page = div().flex().flex_col().gap(look.length("panel-gap")).child(header);
        let Some(voyage) = &self.voyage else {
            return page.child(self.card().child(words::get("onboarding.no_voyages")));
        };
        let (status, tone) = match voyage.decision {
            Some(decision) => (decision, "success"),
            None if voyage.sitting_ready() => ("onboarding.sitting_ready", "warning"),
            None if voyage.crew_finished() => ("pull_requests.failed", "error"),
            None => ("onboarding.working", "secondary"),
        };
        let open = Button::new("workspace.voyage").ghost().flex_1().min_w_0()
            .accessibility_label(voyage.request.clone())
            .child(div().min_w_0().truncate().child(voyage.request.clone()))
            .on_click(cx.listener(|this, _, window, cx| this.go(Route::Voyage, window, cx)));
        let info = div().flex().items_center().justify_between().gap(look.length("item-gap"))
            .child(open)
            .child(div().flex_shrink_0().px(look.length("item-gap")).rounded_full().bg(look.color("surface-container-high"))
                .text_color(look.color(tone)).text_size(look.length("label-text")).child(words::get(status)));
        let repo = div().font_family("Fragment Mono").text_size(look.length("label-text"))
            .text_color(look.color("on-surface-variant")).child(voyage.repo.clone());
        if self.voyage_gallery {
            page.child(self.card().self_start().w(gpui::relative(0.33)).min_w(look.length("repo-card-min"))
                .child(div().h(look.length("voyage-gallery-preview-height")).rounded(look.length("item-radius"))
                    .bg(look.color("surface-container-high")))
                .child(info).child(repo))
        } else {
            page.child(crate::chartroom::list_row(look).justify_between().child(info).child(repo))
        }
    }

    pub(super) fn inbox(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let actions = div().flex().items_center().gap(look.length("item-gap"))
            .child(self.action("inbox.mark_all_read", self.voyage.as_ref().is_some_and(|voyage| voyage.sitting_ready() && !voyage.inbox_read),
                false, cx, |this, _, cx| {
                    if let Some(voyage) = &mut this.voyage {
                        voyage.inbox_read = true;
                        cx.notify();
                    }
                }))
            .child(self.action("inbox.open_sittings", true, true, cx, |this, window, cx| this.go(Route::Sittings, window, cx)));
        let page = div().flex().flex_col().gap(look.length("panel-gap"))
            .child(self.overview_heading("inbox.title", "inbox.summary", actions));
        if self.voyage.as_ref().is_some_and(Voyage::change_holds_uat) {
            return page.child(self.card().child(self.change_alert(cx)));
        }
        let Some(voyage) = self.voyage.as_ref().filter(|voyage| voyage.sitting_ready()) else {
            return page.child(self.card().child(words::get("inbox.empty")));
        };
        let state = if voyage.inbox_read { "inbox.read" } else { "inbox.unread" };
        let toggle = if voyage.inbox_read { "inbox.mark_unread" } else { "inbox.mark_read" };
        page.child(div().flex().items_start().gap(look.length("panel-gap"))
            .child(self.card().flex_1().min_w_0().p(look.length("item-gap"))
                .child(crate::chartroom::list_row(look)
                    .child(div().flex_1().min_w_0().flex().flex_col()
                        .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                            .child(words::get("inbox.sitting_ready")))
                        .child(div().text_color(look.color("on-surface-variant")).child(voyage.request.clone())))
                    .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                        .text_color(look.color(if voyage.inbox_read { "on-surface-variant" } else { "primary" }))
                        .child(words::get(state)))))
            .child(self.card().w(gpui::relative(0.40)).min_w_0()
                .child(div().flex().items_center().gap(look.length("item-gap"))
                    .child(img(self.crew[0].clone()).size(look.length("mark-size")).rounded_full())
                    .child(words::get("onboarding.first_mate")))
                .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                    .text_size(look.length("title-text")).child(voyage.request.clone()))
                .child(div().text_color(look.color("on-surface-variant")).child(words::get("sitting_review.prepared")))
                .child(div().flex().flex_wrap().gap(look.length("item-gap"))
                    .child(self.action("inbox.open_source", true, true, cx, |this, window, cx| {
                        if let Some(voyage) = &mut this.voyage {
                            voyage.inbox_read = true;
                        }
                        this.go(Route::Review, window, cx);
                    }))
                    .child(self.action(toggle, true, false, cx, |this, _, cx| {
                        if let Some(voyage) = &mut this.voyage {
                            voyage.inbox_read = !voyage.inbox_read;
                            cx.notify();
                        }
                    })))))
    }
}
