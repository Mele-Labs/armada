use super::*;
use gpui_component::Selectable;

struct Entry {
    title: &'static str,
    detail: &'static str,
    time: &'static str,
    author: Post,
    source: Route,
}

const LOG: [Entry; 4] = [
    Entry { title: "inbox.recovery", detail: "inbox.recovery_detail", time: "inbox.recovery_time",
        author: Post::FirstMate, source: Route::OfflineRecoveryVoyage },
    Entry { title: "inbox.rename", detail: "inbox.rename_detail", time: "inbox.rename_time",
        author: Post::Surveyor, source: Route::RecoveryReplayLog },
    Entry { title: "inbox.pacing", detail: "inbox.pacing_detail", time: "inbox.pacing_time",
        author: Post::Bosun, source: Route::Foundation(armada_mac_ui::workspace_page::Page::Pacing) },
    Entry { title: "inbox.tree", detail: "inbox.tree_detail", time: "inbox.tree_time",
        author: Post::Carpenter, source: Route::SampleVoyage(workspace_overview::SampleVoyage::WindowTree) },
];

impl Onboarding {
    pub(super) fn recovery_log(&self, cx: &mut Context<Self>) -> Div {
        self.card().child(words::get("inbox.rename_detail"))
            .child(div().font_family("Fragment Mono").child(words::get("inbox.replay_error")))
            .child(self.source_link("inbox.recovery", words::get("workspace_pages.offline_recovery").to_owned(),
                cx, |this, window, cx| this.go(Route::OfflineRecoveryVoyage, window, cx)))
    }

    pub(super) fn recovery_policy_sitting(&self, cx: &mut Context<Self>) -> Div {
        let mut card = self.card().child(words::get("inbox.policy_detail"));
        if let Some(policy) = self.recovery_policy {
            card = card.child(words::get("inbox.decision_recorded")).child(words::get(policy));
        } else {
            for key in ["inbox.defer_writes", "inbox.require_update"] {
                card = card.child(self.action(key, true, false, cx, move |this, _, cx| {
                    this.recovery_policy = Some(key);
                    cx.notify();
                }));
            }
        }
        card.child(self.source_link("inbox.thread", words::get("workspace_pages.offline_recovery").to_owned(),
            cx, |this, window, cx| this.go(Route::OfflineRecoveryVoyage, window, cx)))
    }

    pub(super) fn overnight_inbox(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let quiet = look.color("on-surface-variant");
        let sitting_unread = self.voyage.as_ref().is_some_and(|v| v.sitting_ready() && !v.inbox_read);
        let unread = self.inbox_unread.iter().filter(|read| **read).count() + usize::from(sitting_unread);
        let actions = div().flex().gap(look.length("item-gap"))
            .child(self.action("inbox.mark_all_read", unread > 0, false, cx, |this, _, cx| {
                this.inbox_unread.fill(false);
                if let Some(v) = this.voyage.as_mut().filter(|v| v.sitting_ready()) { v.inbox_read = true; }
                cx.notify();
            }))
            .child(self.action("inbox.open_sittings", true, true, cx, |this, window, cx| this.go(Route::Sittings, window, cx)));
        let mut feed = self.card().p(gpui::Pixels::ZERO).gap(gpui::Pixels::ZERO).flex_1().min_w_0().overflow_hidden();
        for (index, entry) in LOG.iter().enumerate() {
            let tint = look.color(if self.inbox_unread[index] { "primary" } else { "outline-variant" });
            let row = div().flex().items_center().p(look.length("panel-gap")).w_full().gap(look.length("item-gap"))
                .border_b(look.length("hairline")).border_color(look.color("outline-variant"))
                .when(self.inbox_selection == index, |row| row.bg(look.color("surface-container-high"))
                    .border_l(look.length("hairline")).border_color(look.color("primary")))
                .child(img(self.crew[entry.author.index()].clone()).flex_none().size(look.length("inbox-portrait")).rounded(look.length("pill-radius")))
                .child(div().flex_1().min_w_0().flex().flex_col().gap(look.length("caption-gap"))
                    .child(div().flex().items_center().gap(look.length("item-gap"))
                    .when(self.inbox_unread[index], |line| line.child(div().flex_none().size(look.length("status-dot")).rounded(look.length("pill-radius")).bg(tint)))
                    .child(div().flex_1().font_weight(look.weight("title-weight")).child(words::get(entry.title)))
                    .child(div().font_family("Fragment Mono").text_color(quiet).child(words::get(entry.time))))
                .child(div().text_color(quiet).whitespace_normal().child(words::get(entry.detail))));
            let state = words::get(if self.inbox_unread[index] { "inbox.unread" } else { "inbox.read" });
            feed = feed.child(Button::new(entry.title).ghost().w_full().h_auto().p(gpui::Pixels::ZERO)
                .selected(self.inbox_selection == index)
                .accessibility_label(format!("{}, {}, {}", words::get(entry.title), state, words::get(entry.time))).child(row)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.inbox_selection = index;
                    this.inbox_unread[index] = false;
                    cx.notify();
                })));
        }
        let sitting = self.voyage.as_ref().filter(|v| v.sitting_ready());
        if let Some(voyage) = sitting {
            let label = Self::sitting_name(voyage);
            let select = Button::new("inbox.sitting_ready").ghost().w_full()
                .accessibility_label(label.clone()).label(label)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.inbox_selection = LOG.len();
                    if let Some(v) = &mut this.voyage { v.inbox_read = true; }
                    cx.notify();
                }));
            feed = feed.child(labelled(div().id("inbox.sitting-row").child(select), Role::Button,
                words::get("inbox.sitting_ready")));
        }
        let entry = LOG.get(self.inbox_selection).unwrap_or(&LOG[0]);
        let recovery = self.inbox_selection == 0;
        let detail = self.card().gap(look.length("card-padding")).p(look.length("inbox-detail-padding")).w(gpui::relative(0.40)).min_w_0()
            .child(div().flex().items_center().gap(look.length("item-gap"))
                .child(img(self.crew[entry.author.index()].clone()).size(look.length("mark-size")).rounded(look.length("pill-radius")))
                .child(div().flex_1().font_weight(look.weight("title-weight")).child(words::get(entry.author.words().0)))
                .when(recovery, |row| row.child(if self.recovery_policy.is_some() {
                    self.voyage_status("inbox.decision_recorded", "success")
                } else { self.voyage_status("voyage_gallery.needs_decision", "warning") })))
            .child(div().font_family("Voyage Label").text_size(look.length("title-text"))
                .child(words::get(if recovery { "inbox.policy" } else { entry.title })))
            .child(div().whitespace_normal().text_color(quiet)
                .child(words::get(if recovery { "inbox.policy_detail" } else { entry.detail })))
            .when(recovery, |card| card.child(div().font_family("Fragment Mono").whitespace_normal()
                .border_l(look.length("hairline")).border_color(look.color("primary"))
                .p(look.length("item-gap")).child(words::get("inbox.diff"))))
            .child(div().flex().items_center().flex_wrap().gap(look.length("item-gap"))
                .when(recovery, |row| row.child(self.action("inbox.review", true, true, cx,
                    |this, window, cx| this.go(Route::RecoveryPolicySitting, window, cx))))
                .child(self.source_link("inbox.thread", words::get(if recovery { "inbox.thread" } else { entry.title }).to_owned(), cx,
                    move |this, window, cx| this.go(entry.source, window, cx))));
        let detail = match sitting.filter(|_| self.inbox_selection == LOG.len()) {
            Some(voyage) => self.card().w(gpui::relative(0.40)).min_w_0()
                .child(div().font_family("Voyage Label").text_size(look.length("title-text")).child(voyage.title.clone()))
                .child(words::get("sitting_review.prepared"))
                .child(self.source_link("inbox.open_source", Self::sitting_name(voyage), cx,
                    |this, window, cx| this.go(Route::Review, window, cx)))
                .child(self.action(if voyage.inbox_read { "inbox.mark_unread" } else { "inbox.mark_read" },
                    true, false, cx, |this, _, cx| {
                        if let Some(v) = &mut this.voyage { v.inbox_read = !v.inbox_read; }
                        cx.notify();
                    })),
            None => detail,
        };
        div().flex().flex_col().gap(look.length("panel-gap"))
            .child(div().font_family("Fragment Mono").text_color(quiet)
                .child(words::get("inbox.overnight").replace("{count}", &unread.to_string())))
            .child(self.overview_heading("inbox.title", "inbox.summary", actions))
            .child(div().flex().items_start().gap(look.length("inbox-pane-gap")).child(feed).child(detail))
    }
}
