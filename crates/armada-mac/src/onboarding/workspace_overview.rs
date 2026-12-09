use gpui_component::Selectable;

use super::*;

impl Onboarding {
    pub(super) fn workspace_breadcrumb(&self, key: &'static str, route: Route, cx: &mut Context<Self>) -> impl IntoElement {
        let label = words::get(key);
        labelled(div().id(format!("{key}.breadcrumb")).child(
            Button::new(key).ghost().accessibility_label(label)
                .child(div().flex().items_center().gap(self.look.length("caption-gap"))
                    .child(gpui::svg().path(crate::assets::icon_path("arrow-left"))
                        .size(self.look.length("page-glyph-size")).text_color(self.look.color("on-surface-variant")))
                    .child(label))
                .on_click(cx.listener(move |this, _, window, cx| this.go(route, window, cx)))),
            Role::Button, label)
    }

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
        let modes = div().flex().p(look.length("caption-gap")).rounded(look.length("item-radius"))
            .border(look.length("hairline")).border_color(look.color("outline-variant"))
            .bg(look.color("surface-container-low"))
            .children([
                (true, "onboarding.voyages_gallery", "layout-grid"),
                (false, "onboarding.voyages_list", "list"),
            ].into_iter().map(|(gallery, key, icon)| {
                Button::new(key).ghost().selected(self.voyage_gallery == gallery).accessibility_label(words::get(key))
                    .child(div().flex().items_center().gap(look.length("caption-gap"))
                        .child(gpui::svg().path(crate::assets::icon_path(icon)).size(look.length("page-glyph-size")))
                        .child(words::get(key)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.voyage_gallery = gallery;
                        cx.notify();
                    }))
            }));
        let header = self.overview_heading("onboarding.voyages", "onboarding.voyages_order",
            div().flex().items_center().gap(look.length("item-gap")).child(modes)
                .child(self.action("onboarding.new_voyage", true, true, cx, |this, window, cx| {
                    this.go(Route::Compose, window, cx);
                })));
        let mut cards = vec![self.voyage_index_item(
            "offline-recovery", words::get("workspace_pages.offline_recovery").to_owned(),
            words::get("voyage_dock.gallery_summary"), "onboarding.sitting_ready", "warning",
            Route::OfflineRecoveryVoyage, cx,
        )];
        if let Some(voyage) = &self.voyage {
            let (status, tone) = match voyage.decision {
                Some(decision) => (decision, "success"),
                None if voyage.sitting_ready() => ("onboarding.sitting_ready", "warning"),
                None if voyage.crew_finished() => ("pull_requests.failed", "error"),
                None => ("onboarding.working", "secondary"),
            };
            cards.push(self.voyage_index_item("current", voyage.title.clone(), &voyage.repo, status, tone, Route::Voyage, cx));
        }
        div().flex().flex_col().gap(look.length("panel-gap")).child(header)
            .child(div().flex().gap(look.length("panel-gap"))
                .when(self.voyage_gallery, |grid| grid.flex_wrap())
                .when(!self.voyage_gallery, |list| list.flex_col())
                .children(cards))
    }

    fn voyage_index_item(
        &self, id: &'static str, title: String, detail: &str, status: &'static str, tone: &str,
        route: Route, cx: &mut Context<Self>,
    ) -> Div {
        let look = &self.look;
        let quiet = look.color("on-surface-variant");
        let names = div().flex_1().min_w_0().flex().flex_col().gap(look.length("caption-gap"))
            .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                .text_size(look.length("title-text")).truncate().child(title.clone()))
            .child(div().text_color(quiet).text_size(look.length("small-text")).whitespace_normal().line_clamp(2).child(detail.to_owned()));
        let roles = div().flex().items_center().gap(look.length("caption-gap"))
            .children(CREW_STEPS.into_iter().map(|post| {
                img(self.crew[post.index()].clone()).size(look.length("mark-size")).rounded(look.length("pill-radius"))
            }));
        let badge = div().flex_none().px(look.length("item-gap")).rounded(look.length("pill-radius"))
            .bg(look.color("surface-container-high")).text_color(look.color(tone))
            .text_size(look.length("label-text")).child(words::get(status));
        let face = if self.voyage_gallery {
            self.card().child(div().flex().items_center().justify_between().gap(look.length("item-gap"))
                .child(badge)).child(names)
                .child(div().flex().items_center().justify_between().pt(look.length("item-gap"))
                    .border_t(look.length("hairline")).border_color(look.color("outline-variant")).child(roles)
                    .child(gpui::svg().path(crate::assets::icon_path("arrow-right")).size(look.length("page-glyph-size"))
                        .text_color(quiet)))
        } else {
            self.card().flex_row().items_center().gap(look.length("panel-gap"))
                .child(names).child(badge).child(roles)
        };
        let button = Button::new(id).ghost().w_full().h_full().p(gpui::Pixels::ZERO).accessibility_label(title.clone())
            .child(face.w_full().overflow_hidden())
            .on_click(cx.listener(move |this, _, window, cx| this.go(route, window, cx)));
        div().when(self.voyage_gallery, |outer| outer.w(gpui::relative(0.46)).min_w(look.length("repo-card-min")))
            .child(labelled(div().id(format!("voyages.{id}")).child(button), Role::Button, title))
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
                        .child(div().text_color(look.color("on-surface-variant")).child(voyage.title.clone())))
                    .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                        .text_color(look.color(if voyage.inbox_read { "on-surface-variant" } else { "primary" }))
                        .child(words::get(state)))))
            .child(self.card().w(gpui::relative(0.40)).min_w_0()
                .child(div().flex().items_center().gap(look.length("item-gap"))
                    .child(img(self.crew[0].clone()).size(look.length("mark-size")).rounded_full())
                    .child(words::get("onboarding.first_mate")))
                .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                    .text_size(look.length("title-text")).child(voyage.title.clone()))
                .child(div().text_color(look.color("on-surface-variant")).child(words::get("sitting_review.prepared")))
                .child(div().flex().flex_wrap().gap(look.length("item-gap"))
                    .child(self.source_link("inbox.open_source", Self::sitting_name(voyage), cx, |this, window, cx| {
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
