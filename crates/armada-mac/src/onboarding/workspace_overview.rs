use gpui_component::Selectable;

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum SampleVoyage {
    FileViewer,
    Pacing,
    WindowTree,
    MacApp,
}

pub(super) struct VoyageCard<'a> {
    pub(super) id: &'static str,
    pub(super) title: String,
    summary: &'a str,
    status: &'static str,
    tone: &'static str,
    activity: &'static str,
    illustration: Option<&'static str>,
    pub(super) route: Route,
}

impl SampleVoyage {
    pub(super) const ALL: [Self; 4] = [Self::FileViewer, Self::Pacing, Self::WindowTree, Self::MacApp];

    fn labels(self) -> (&'static str, &'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::FileViewer => ("voyage_gallery.file_viewer", "voyage_gallery.file_viewer_summary", "voyage_gallery.building", "secondary", "voyage_gallery.file_viewer_activity"),
            Self::Pacing => ("foundation.pacing", "voyage_gallery.pacing_summary", "voyage_gallery.plan_review", "warning", "voyage_gallery.pacing_activity"),
            Self::WindowTree => ("voyage_gallery.window_tree", "voyage_gallery.window_tree_summary", "voyage_gallery.landed", "success", "voyage_gallery.window_tree_activity"),
            Self::MacApp => ("voyage_gallery.mac_app", "voyage_gallery.mac_app_summary", "voyage_gallery.designing", "tertiary", "voyage_gallery.mac_app_activity"),
        }
    }

    pub(super) fn title(self) -> &'static str {
        self.labels().0
    }

    fn evidence(self) -> (&'static str, Route) {
        use armada_mac_home::PageId;
        use armada_mac_ui::workspace_page::Page;
        match self {
            Self::FileViewer => ("workspace_pages.file_viewer", Route::Page(PageId::FileViewerNotes)),
            Self::Pacing => ("foundation.pacing", Route::Foundation(Page::Pacing)),
            Self::WindowTree => ("workspace_pages.sequoia", Route::Page(PageId::SequoiaFocusSpec)),
            Self::MacApp => ("foundation.design", Route::Foundation(Page::Design)),
        }
    }
}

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
            .child(self.overview_title(key, detail))
            .child(actions)
    }

    fn overview_title(&self, key: &'static str, detail: &'static str) -> Div {
        let look = &self.look;
        div().flex().flex_col().gap(look.length("caption-gap"))
            .child(labelled(div().id("workspace.heading").font_family("Voyage Label")
                .font_weight(look.weight("title-weight")).text_size(look.length("display-text"))
                .line_height(look.length("display-line")).child(words::get(key)), Role::Heading, words::get(key)))
            .child(div().text_color(look.color("on-surface-variant")).child(words::get(detail)))
    }

    pub(super) fn workspace_page_header(&self, eyebrow: String, title: &'static str, detail: &'static str, controls: Div) -> Div {
        let look = &self.look;
        let heading = div().flex().flex_col().gap(look.length("caption-gap"))
            .child(labelled(div().id("workspace.header.context").font_family("Fragment Mono").text_size(look.length("label-text"))
                .line_height(look.length("status-badge-line")).text_color(look.color("secondary")).child(eyebrow.clone()), Role::Label, eyebrow))
            .child(self.overview_title(title, detail));
        div().px(look.length("shell-padding")).pt(look.length("header-padding"))
            .pb(look.length("header-bottom")).border_b(look.length("hairline"))
            .border_color(look.color("outline-variant").opacity(0.6))
            .flex().flex_wrap().items_end().justify_between().gap(look.length("panel-gap"))
            .child(heading).child(controls)
    }

    pub(super) fn voyage_cards(&self) -> Vec<VoyageCard<'_>> {
        let mut cards = vec![VoyageCard {
            id: "offline-recovery",
            illustration: Some("voyages/recovery.webp"),
            title: words::get("workspace_pages.offline_recovery").to_owned(),
            summary: words::get("voyage_gallery.recovery_summary"),
            status: "voyage_gallery.needs_decision",
            tone: "warning",
            activity: "voyage_gallery.recovery_activity",
            route: Route::OfflineRecoveryVoyage,
        }];
        cards.extend(SampleVoyage::ALL.map(|sample| {
            let (title, summary, status, tone, activity) = sample.labels();
            VoyageCard {
                id: title, title: words::get(title).to_owned(), summary: words::get(summary), status, tone, activity,
                illustration: Some(match sample {
                    SampleVoyage::FileViewer => "voyages/viewer.webp",
                    SampleVoyage::Pacing => "voyages/pacing.webp",
                    SampleVoyage::WindowTree => "voyages/tree.webp",
                    SampleVoyage::MacApp => "voyages/mac.webp",
                }),
                route: Route::SampleVoyage(sample),
            }
        }));
        if let Some(voyage) = &self.voyage {
            let (status, tone) = voyage.work_status(&self.post_enabled);
            cards.push(VoyageCard { id: "current", illustration: None, title: voyage.title.clone(), summary: &voyage.repo,
                status, tone, activity: "voyage_gallery.current_activity", route: Route::Voyage });
        }
        cards
    }

    pub(super) fn voyages(&self, window: &Window, cx: &mut Context<Self>) -> Div {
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
                        .child(gpui::svg().path(crate::assets::icon_path(icon)).size(look.length("page-glyph-size"))
                            .text_color(look.color(if self.voyage_gallery == gallery { "on-surface" } else { "on-surface-variant" })))
                        .child(words::get(key)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.voyage_gallery = gallery;
                        cx.notify();
                    }))
            }));
        let controls =
            div().flex().items_center().gap(look.length("item-gap")).child(modes)
                .child(self.action("onboarding.new_voyage", true, true, cx, |this, window, cx| {
                    this.go(Route::Compose, window, cx);
                }));
        let cards = self.voyage_cards();
        let count = words::get("voyage_gallery.active_count").replace("{count}", &cards.len().to_string());
        let header = self.workspace_page_header(count, "onboarding.voyages", "onboarding.voyages_order", controls);
        let width = window.viewport_size().width;
        let columns = if width >= look.length("voyage-gallery-wide") { 3 }
            else if width >= look.length("voyage-gallery-medium") { 2 } else { 1 };
        div().flex().flex_col().gap(look.length("voyage-gallery-header-gap")).child(header)
            .child(div().px(look.length("shell-padding")).pb(look.length("header-padding")).gap(look.length("card-padding"))
                .when(self.voyage_gallery, |grid| grid.grid().grid_cols(columns))
                .when(!self.voyage_gallery, |list| list.flex().flex_col())
                .children(cards.into_iter().map(|card| self.voyage_index_item(card, cx))))
    }

    pub(super) fn sample_voyage(&self, sample: SampleVoyage, cx: &mut Context<Self>) -> Div {
        let (title, summary, status, tone, activity) = sample.labels();
        let (evidence, route) = sample.evidence();
        div().flex().flex_col().gap(self.look.length("panel-gap"))
            .child(div().flex().child(self.workspace_breadcrumb("onboarding.voyages", Route::Voyages, cx)))
            .child(self.overview_heading(title, summary, div().child(self.voyage_status(status, tone))))
            .child(self.card().child(words::get(activity))
                .child(div().flex().child(self.source_link(evidence, words::get(evidence).to_owned(), cx,
                    move |this, window, cx| this.go(route, window, cx)))))
    }

    pub(super) fn voyage_status(&self, status: &'static str, tone: &str) -> Div {
        let tint = self.look.color(tone);
        div().flex_none().flex().items_center().gap(self.look.length("status-badge-gap"))
            .px(self.look.length("status-badge-inset")).py(self.look.length("status-badge-pad-y"))
            .rounded(self.look.length("pill-radius"))
            .border(self.look.length("hairline")).border_color(tint.opacity(0.3))
            .bg(tint.opacity(0.12)).text_color(tint)
            .child(div().size(self.look.length("status-badge-dot")).rounded(self.look.length("pill-radius")).bg(tint))
            .font_family("Voyage Label").font_weight(self.look.weight("title-weight"))
            .text_size(self.look.length("label-text")).line_height(self.look.length("status-badge-line")).child(words::get(status))
    }

    fn voyage_index_item(&self, card: VoyageCard<'_>, cx: &mut Context<Self>) -> Div {
        let VoyageCard { id, title, summary, status, tone, activity, illustration, route } = card;
        let look = &self.look;
        let quiet = look.color("on-surface-variant");
        let heading = div().flex_1().min_w_0().font_family("Voyage Label")
            .font_weight(look.weight("title-weight")).text_size(look.length("title-text"))
            .child(title.clone());
        let description = div().font_weight(look.weight("regular-weight")).text_color(quiet).text_size(look.length("small-text"))
            .whitespace_normal().child(summary.to_owned());
        let activity = div().font_weight(look.weight("regular-weight")).font_family("Fragment Mono").text_color(quiet)
            .text_size(look.length("label-text")).child(words::get(activity));
        let badge = self.voyage_status(status, tone);
        let body = if self.voyage_gallery {
            div().flex().flex_col().gap(look.length("voyage-card-gap")).p(look.length("voyage-card-padding"))
                .child(div().flex().flex_col().gap(look.length("voyage-card-copy-gap"))
                    .child(div().flex().items_start().justify_between().gap(look.length("voyage-card-gap"))
                        .child(heading).child(badge))
                    .child(description))
                .child(div().flex().items_center().justify_between().pt(look.length("item-gap"))
                    .border_t(look.length("hairline")).border_color(look.color("outline-variant")).child(activity)
                    .child(gpui::svg().path(crate::assets::icon_path("arrow-right")).size(look.length("page-glyph-size"))
                        .text_color(quiet)))
        } else {
            div().flex().items_center().gap(look.length("panel-gap")).p(look.length("card-padding"))
                .child(div().flex_1().min_w_0().flex().flex_col().gap(look.length("caption-gap"))
                    .child(heading).child(description)).child(badge).child(activity)
        };
        let open = Button::new(id).ghost().w_full().h_auto().p(gpui::Pixels::ZERO)
            .accessibility_label(title.clone()).child(body.w_full())
            .on_click(cx.listener(move |this, _, window, cx| this.go(route, window, cx)));
        let group = format!("voyages.{id}");
        let mut card = self.card().group(group.clone()).p(gpui::Pixels::ZERO)
            .gap(gpui::Pixels::ZERO).overflow_hidden();
        if self.voyage_gallery {
            let source = self.voyage_illustrations.get(id).cloned().map(gpui::ImageSource::from)
                .or_else(|| illustration.map(gpui::ImageSource::from));
            let edit = Button::new(format!("edit-{id}")).label(words::get("voyage_gallery.edit"))
                .accessibility_label(words::get("voyage_gallery.edit_named").replace("{title}", &title))
                .on_click(cx.listener(move |this, _, window, cx| this.choose_illustration(id, window, cx)));
            card = card.child(div().relative().flex_none().w_full().aspect_ratio(16.0 / 9.0)
                .bg(look.color("surface-container-high"))
                .when_some(source, |frame, source| frame.child(img(source).absolute().inset_0().size_full()
                    .object_fit(gpui::ObjectFit::Cover)))
                .child(div().id(format!("illustration-control-{id}")).absolute()
                    .bottom(look.length("item-gap")).right(look.length("item-gap"))
                    .opacity(0.).group_hover(group, |style| style.opacity(1.))
                    .in_focus(|style| style.opacity(1.)).child(edit)));
        }
        div().w_full().min_w_0().child(card.child(open))
    }

    fn choose_illustration(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let selected = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true, directories: false, multiple: false, prompt: Some(words::get("voyage_gallery.edit").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = selected.await else { return };
            if let Some(path) = paths.into_iter().next() {
                let _ = this.update_in(cx, |this, _, cx| {
                    this.voyage_illustrations.insert(id, path);
                    cx.notify();
                });
            }
        }).detach();
    }

    pub(super) fn inbox(&self, cx: &mut Context<Self>) -> Div {
        let page = self.overnight_inbox(cx);
        if self.voyage.as_ref().is_some_and(Voyage::change_holds_uat) {
            return page.child(self.card().child(self.change_alert(cx)));
        }
        page
    }
}
