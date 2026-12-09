//! Independent review fixtures pinned to the Pull requests and PR #422 Stitch handoffs.

use gpui::prelude::*;
use gpui_component::{
    button::ButtonVariants,
    menu::{DropdownMenu, PopupMenuItem},
    Selectable,
};

use super::{div, words, Button, Context, Div, Onboarding, Post, Route};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Filter {
    #[default]
    All,
    Review,
    Stack,
    Ready,
    Mine,
}

#[derive(Default)]
pub(super) struct Triage {
    filter: Filter,
    pocket: Option<bool>,
    sync_feedback: Option<gpui::Task<()>>,
    review_ran: bool,
    review_tools_open: bool,
    review_tools: [bool; 4],
    expanded_file: Option<usize>,
    review_decision: Option<&'static str>,
    resolved: bool,
    merged: std::collections::BTreeSet<u16>,
}

struct Request {
    number: u16,
    title: &'static str,
    branch: &'static str,
    author: &'static str,
    pocket: bool,
    filter: Filter,
    status: &'static str,
    checks: &'static str,
    check_tone: &'static str,
    badge: Option<Post>,
    accent: &'static str,
    additions: u16,
    deletions: u16,
}

const REQUESTS: &[Request] = &[
    Request {
        number: 422,
        title: "Fix Window tree focus ring on macOS Sequoia",
        branch: "fix/window-tree-focus",
        author: "Alex Rivera",
        badge: Some(Post::Lookout),
        accent: "primary",
        pocket: false,
        filter: Filter::Review,
        status: "pr_fixture.review",
        checks: "pr_fixture.check_focus",
        check_tone: "secondary",
        additions: 84,
        deletions: 19,
    },
    Request {
        number: 418,
        title: "Pin stable operation IDs in recovery journal",
        branch: "voyage/offline-recovery-1",
        author: "Carpenter",
        badge: Some(Post::Carpenter),
        accent: "success",
        pocket: false,
        filter: Filter::Ready,
        status: "pr_fixture.first",
        checks: "pr_fixture.check_six_passed",
        check_tone: "success",
        additions: 112,
        deletions: 28,
    },
    Request {
        number: 419,
        title: "Defer v1.4 Pocket writes until Mac lease syncs",
        branch: "voyage/offline-recovery-2",
        author: "First mate",
        badge: Some(Post::FirstMate),
        accent: "warning",
        pocket: true,
        filter: Filter::Review,
        status: "pr_fixture.review",
        checks: "pr_fixture.check_five_passed",
        check_tone: "success",
        additions: 64,
        deletions: 12,
    },
    Request {
        number: 421,
        title: "Add composer harness, model, and effort toolbar",
        branch: "feat/composer-toolbar",
        author: "You",
        badge: Some(Post::Navigator),
        accent: "success",
        pocket: false,
        filter: Filter::Ready,
        status: "pr_fixture.approved_two",
        checks: "pr_fixture.check_seven_passed",
        check_tone: "success",
        additions: 196,
        deletions: 44,
    },
    Request {
        number: 420,
        title: "Attach replay trace logs to Surveyor evidence",
        branch: "voyage/offline-recovery-3",
        author: "Surveyor",
        badge: Some(Post::Surveyor),
        accent: "secondary",
        pocket: false,
        filter: Filter::Stack,
        status: "pr_fixture.third",
        checks: "pr_fixture.check_running",
        check_tone: "secondary",
        additions: 48,
        deletions: 7,
    },
    Request {
        number: 417,
        title: "Batch Pocket sitting notifications over APNs",
        branch: "feat/apns-batch",
        author: "Samira Chen",
        badge: Some(Post::Bosun),
        accent: "error",
        pocket: true,
        filter: Filter::All,
        status: "pr_fixture.changes",
        checks: "pr_fixture.check_failed",
        check_tone: "error",
        additions: 134,
        deletions: 51,
    },
    Request {
        number: 415,
        title: "Update Flagship Formation app icon assets",
        branch: "chore/flagship-icons",
        author: "You",
        badge: None,
        accent: "on-surface-variant",
        pocket: false,
        filter: Filter::Mine,
        status: "pr_fixture.draft",
        checks: "pr_fixture.check_pending",
        check_tone: "warning",
        additions: 22,
        deletions: 18,
    },
    Request {
        number: 414,
        title: "Clean up stale skiff worktree locks on exit",
        branch: "fix/skiff-locks",
        author: "Devon Park",
        badge: None,
        accent: "success",
        pocket: false,
        filter: Filter::All,
        status: "pr_fixture.auto_merge",
        checks: "pr_fixture.check_six_passed",
        check_tone: "success",
        additions: 39,
        deletions: 14,
    },
];

impl Request {
    fn predecessor(&self) -> Option<u16> {
        match self.number {
            419 => Some(418),
            420 => Some(419),
            _ => None,
        }
    }

    fn target_description(&self) -> String {
        self.predecessor().map_or_else(|| format!("{} → main", self.branch), |number|
            words::get("pr_fixture.stacked_on").replace("{number}", &number.to_string()))
    }

    fn repository(&self) -> &'static str {
        if self.pocket {
            "armada-pocket"
        } else {
            "armada-mac"
        }
    }

    fn matches(&self, filter: Filter) -> bool {
        match filter {
            Filter::All => true,
            Filter::Stack => matches!(self.number, 418..=420),
            Filter::Mine => self.author == "You",
            other => self.filter == other,
        }
    }
}

impl Onboarding {
    fn fixture_pr_matches(&self, request: &Request, filter: Filter) -> bool {
        request.matches(filter)
            && !(request.number == 422
                && filter == Filter::Review
                && self.triage.review_decision.is_some())
    }

    fn fixture_pr_status(&self, request: &Request) -> &'static str {
        self.triage
            .review_decision
            .filter(|_| request.number == 422)
            .unwrap_or(request.status)
    }

    fn fixture_pr_status_chip(&self, request: &Request) -> Div {
        let status = self.fixture_pr_status(request);
        let (fill, ink) = match status {
            "pr_fixture.approved" | "pr_fixture.approved_two" | "pr_fixture.first" => ("success-container", "success"),
            "pr_fixture.changes" => ("error-container", "error"),
            "pr_fixture.review" => ("primary-container", "on-primary-container"),
            "pr_fixture.third" => ("secondary-container", "secondary"),
            _ => ("surface-container-highest", "on-surface-variant"),
        };
        div()
            .flex_none()
            .px(self.look.length("item-gap"))
            .py(self.look.length("hairline"))
            .rounded(self.look.length("pill-radius"))
            .bg(self.look.color(fill))
            .text_size(self.look.length("label-text"))
            .text_color(self.look.color(ink))
            .child(words::get(status))
    }

    fn primary_pr_button(&self, button: Button, cx: &mut Context<Self>) -> Button {
        let look = &self.look;
        button.custom(super::ButtonCustomVariant::new(cx).color(look.color("primary"))
            .foreground(look.color("on-primary")).hover(look.color("primary-hover"))
            .active(look.color("primary-pressed"))).bg(look.color("primary"))
    }

    fn evidence_chip(&self, label: String, tone: &str, marker: Option<&str>) -> Div {
        let look = &self.look;
        let ink = look.color(tone);
        div().flex_none().flex().items_center().gap(look.length("caption-gap"))
            .font_family("Fragment Mono").text_size(look.length("label-text"))
            .px(look.length("rail-workspace-inset")).py(look.length("caption-gap"))
            .rounded(look.length("caption-gap")).border(look.length("hairline"))
            .border_color(ink.opacity(0.25)).bg(ink.opacity(0.12)).text_color(ink)
            .when_some(marker, |chip, marker| {
                if marker == "dot" {
                    chip.child(div().flex_none().size(look.length("status-badge-dot")).rounded(look.length("pill-radius")).bg(ink))
                } else {
                    chip.child(gpui::svg().flex_none().size(look.length("body-text"))
                        .path(crate::assets::icon_path(marker)).text_color(ink))
                }
            }).child(label)
    }

    pub(super) fn fixture_pull_requests(&self, cx: &mut Context<Self>) -> Div {
        let open = |request: &&Request| !self.triage.merged.contains(&request.number);
        let ready = REQUESTS
            .iter()
            .filter(open)
            .filter(|request| request.matches(Filter::Ready))
            .count();
        let filter_buttons = [
            (Filter::All, "pr_fixture.all"),
            (Filter::Review, "pr_fixture.review"),
            (Filter::Stack, "pr_fixture.stack"),
            (Filter::Ready, "pr_fixture.ready"),
            (Filter::Mine, "pr_fixture.mine"),
        ];
        let repo_buttons = [
            (None, "pr_fixture.all_repos"),
            (Some(false), "pr_fixture.mac_repo"),
            (Some(true), "pr_fixture.pocket_repo"),
        ];
        let query = self
            .pull_request_query
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let visible: Vec<_> = REQUESTS
            .iter()
            .filter(open)
            .filter(|request| {
                self.fixture_pr_matches(request, self.triage.filter)
                    && self
                        .triage
                        .pocket
                        .is_none_or(|pocket| pocket == request.pocket)
            })
            .filter(|request| {
                request.title.to_lowercase().contains(&query)
                    || request.branch.contains(&query)
                    || request.repository().contains(&query)
                    || request.author.to_lowercase().contains(&query)
                    || format!("#{}", request.number).contains(&query)
            })
            .collect();
        let visible_count = words::get(if visible.len() == 1 { "pr_fixture.visible_one" } else { "pr_fixture.visible_many" })
            .replace("{count}", &visible.len().to_string());
        let look = &self.look;
        let repo_label = repo_buttons
            .iter()
            .find(|(repo, _)| *repo == self.triage.pocket)
            .map_or("pr_fixture.all_repos", |(_, key)| *key);
        let selection = self.triage.pocket;
        let view = cx.entity().downgrade();
        let repo_menu = Button::new("pr.fixture.repos")
            .min_w(look.length("pr-repo-width"))
            .accessibility_label(words::get(repo_label))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length("item-gap"))
                    .child(words::get(repo_label))
                    .child(
                        gpui::svg()
                            .path(crate::assets::icon_path("chevron-down"))
                            .size(look.length("page-glyph-size"))
                            .text_color(look.color("on-surface-variant")),
                    ),
            )
            .dropdown_menu(move |menu, _, _| {
                repo_buttons.into_iter().fold(menu, |menu, (repo, key)| {
                    let view = view.clone();
                    menu.item(
                        PopupMenuItem::new(words::get(key))
                            .checked(selection == repo)
                            .on_click(move |_, _, cx| {
                                let _ = view.update(cx, |this, cx| {
                                    this.triage.pocket = repo;
                                    cx.notify();
                                });
                            }),
                    )
                })
            });
        let filter_strip = div()
            .flex()
            .flex_wrap()
            .gap(look.length("caption-gap"))
            .p(look.length("caption-gap"))
            .rounded(look.length("item-radius"))
            .bg(look.color("surface-container-low"))
            .border(look.length("hairline"))
            .border_color(look.color("outline-variant"))
            .children(filter_buttons.into_iter().map(|(filter, key)| {
                let count = REQUESTS
                    .iter()
                    .filter(open)
                    .filter(|request| self.fixture_pr_matches(request, filter))
                    .count();
                Button::new(key)
                    .ghost()
                    .selected(self.triage.filter == filter)
                    .when(self.triage.filter != filter, |tab| tab.text_color(look.color("on-surface-variant")))
                    .label(format!("{} ({count})", words::get(key)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.triage.filter = filter;
                        cx.notify();
                    }))
            }));
        let search_controls = div().flex().flex_wrap().items_center().max_w_full()
            .gap(look.length("pr-search-gap"))
            .child(super::labelled(
                div().id("pr.fixture.search").w(look.length("pr-search-width")).max_w_full()
                    .child(super::Input::new(&self.pull_request_query).prefix(gpui::svg()
                        .path(crate::assets::icon_path("search")).size(look.length("page-glyph-size"))
                        .text_color(look.color("on-surface-variant")))),
                super::Role::TextInput,
                words::get("pr_fixture.search"),
            ))
            .child(repo_menu);
        let filters = div().flex().flex_wrap().items_center().justify_between()
            .gap(look.length("panel-gap"))
            .child(filter_strip.max_w_full())
            .child(search_controls);
        div()
            .flex()
            .flex_col()
            .gap(look.length("grid-gap"))
            .child(self.workspace_page_header(
                words::get("pr_fixture.repo_context").replace("{count}", &REQUESTS.iter().filter(open).count().to_string()).to_uppercase(),
                "pull_requests.title",
                "pr_fixture.description",
                div().flex().items_center().gap(look.length("item-gap"))
                    .child(self.action(if self.triage.sync_feedback.is_some() { "pr_fixture.synced" } else { "pr_fixture.sync" },
                        true, false, cx, |this, _, cx| {
                            this.triage.sync_feedback = Some(cx.spawn(async move |view, cx| {
                                cx.background_executor().timer(std::time::Duration::from_millis(1800)).await;
                                let _ = view.update(cx, |this, cx| {
                                    this.triage.sync_feedback = None;
                                    cx.notify();
                                });
                            }));
                            cx.notify();
                        }))
                    .child(self.named_action(
                    "pr_fixture.merge_ready",
                    words::get("pr_fixture.merge_ready").replace("{count}", &ready.to_string()).into(),
                    ready > 0,
                    true,
                    cx,
                    |this, _, cx| {
                        this.triage.merged.extend(
                            REQUESTS
                                .iter()
                                .filter(|request| request.matches(Filter::Ready))
                                .map(|request| request.number),
                        );
                        cx.notify();
                    },
                )),
            ).mx(-look.length("shell-padding")).mt(-look.length("shell-padding")))
            .children(self.connected_pull_request_card(cx))
            .child(div().flex().flex_wrap().gap(look.length("panel-gap")).children([
                (Filter::Review, "pr_fixture.review", "pr_fixture.awaiting", "primary", "message-square"),
                (Filter::Ready, "pr_fixture.ready", "pr_fixture.green", "success", "circle-check"),
                (Filter::Stack, "pr_fixture.stack_heading", "pr_fixture.stacked", "secondary", "sailboat"),
            ].into_iter().map(|(filter, heading, phrase, tone, icon)| {
                let mut matching: Vec<_> = REQUESTS.iter().filter(open)
                    .filter(|request| self.fixture_pr_matches(request, filter)).collect();
                if filter == Filter::Stack {
                    matching.sort_by_key(|request| request.number);
                }
                let count = words::get(phrase).replace("{count}", &matching.len().to_string());
                let mut detail = matching.iter().map(|request| {
                    if filter == Filter::Stack { return format!("#{}", request.number); }
                    let name = match request.number {
                        422 => words::get("pr_fixture.short_focus"), 419 => words::get("pr_fixture.short_lease"),
                        418 => words::get("pr_fixture.short_recovery"), 421 => words::get("pr_fixture.short_composer"),
                        _ => request.title,
                    };
                    format!("#{} {name}", request.number)
                }).collect::<Vec<_>>().join(if filter == Filter::Stack { " → " } else { " · " });
                if filter == Filter::Stack && !detail.is_empty() {
                    detail = format!("{} · {detail}", words::get("workspace_pages.offline_recovery"));
                }
                let ink = look.color(tone);
                let label = words::get(heading);
                div().flex_1().min_w(look.length("repo-card-min")).child(
                    Button::new(format!("pr.summary.{heading}")).ghost().w_full().h_auto().p(look.length("voyage-card-padding"))
                        .accessibility_label(format!("{label}, {count}"))
                        .rounded(look.length("pr-summary-radius")).bg(look.color("surface-container"))
                        .border(look.length("hairline")).border_color(if filter == Filter::Review {
                            ink.opacity(0.4)
                        } else { look.color("outline-variant") })
                        .child(div().w_full().flex().items_center().justify_between().gap(look.length("item-gap"))
                            .child(div().flex_1().min_w_0().flex().flex_col().gap(look.length("caption-gap"))
                                .child(div().text_color(ink).text_size(look.length("label-text")).child(label.to_uppercase()))
                                .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                                    .text_size(look.length("pr-summary-headline")).line_height(look.length("pr-summary-line")).child(count))
                                .child(div().text_color(look.color("on-surface-variant")).text_size(look.length("small-text")).font_weight(look.weight("regular-weight")).child(detail)))
                            .child(div().size(look.length("inbox-portrait")).flex_none().flex().items_center().justify_center()
                                .rounded(look.length("item-radius")).bg(ink.opacity(0.12)).border(look.length("hairline"))
                                .border_color(ink.opacity(0.3)).child(gpui::svg().path(crate::assets::icon_path(icon))
                                    .size(look.length("glyph-size")).text_color(ink))))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.triage.filter = filter;
                            cx.notify();
                        })))
            })))
            .child(filters)
            .child(
                self.card().p(look.length("voyage-card-padding")).gap(look.length("repo-column-gap"))
                    .child(div().flex().flex_wrap().items_center().justify_between().gap(look.length("item-gap"))
                        .child(div().flex().flex_wrap().items_center().gap(look.length("pr-search-gap"))
                            .child(gpui::svg().path(crate::assets::icon_path("sailboat"))
                                .size(look.length("page-glyph-size")).text_color(look.color("primary")))
                            .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                                .text_size(look.length("body-text")).child(words::get("pr_fixture.merge_order")))
                            .child(self.evidence_chip(words::get("pr_fixture.stacked").replace("{count}",
                                &REQUESTS.iter().filter(open).filter(|request| request.matches(Filter::Stack)).count().to_string()),
                                "secondary", None)))
                        .child(div().text_size(look.length("small-text")).text_color(look.color("on-surface-variant"))
                            .child(words::get("pr_fixture.merge_order_hint"))))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(self.look.length("item-gap"))
                            .children(
                                REQUESTS
                                    .iter()
                                    .filter(open)
                                    .filter(|request| request.matches(Filter::Stack))
                                    .map(|request| {
                                        let (rank, name, evidence) = match request.number {
                                            418 => ("pr_fixture.rank_first", "pr_fixture.stack_ids", "pr_fixture.stack_approved"),
                                            419 => ("pr_fixture.rank_second", "pr_fixture.stack_pocket", "pr_fixture.stack_review"),
                                            _ => ("pr_fixture.rank_third", "pr_fixture.stack_trace", "pr_fixture.stack_running"),
                                        };
                                        let title =
                                            format!("#{} {}", request.number, words::get(name));
                                        let accessible_title = title.clone();
                                        super::labelled(div().id(("pr.stack", usize::from(request.number)))
                                            .flex_1().min_w(look.length("repo-card-min")).child(
                                            Button::new((
                                                "pr.merge_order",
                                                usize::from(request.number),
                                            ))
                                            .ghost()
                                            .w_full()
                                            .h(look.length("pr-stack-row-height"))
                                            .border(look.length("hairline")).border_color(look.color(request.accent).opacity(0.35))
                                            .accessibility_label(title.clone())
                                            .bg(look.color("surface-container-low"))
                                            .child(
                                                div()
                                                    .flex()
                                                    .w_full()
                                                    .min_w_0()
                                                    .items_center()
                                                    .gap(look.length("item-gap"))
                                                    .child(
                                                        div()
                                                            .flex_none()
                                                            .text_size(look.length("label-text"))
                                                            .px(look.length("item-gap")).rounded(look.length("caption-gap"))
                                                            .bg(look.color(request.accent).opacity(0.15))
                                                            .text_color(look.color(request.accent))
                                                            .child(words::get(rank)),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .flex()
                                                            .flex_col()
                                                            .items_start()
                                                            .child(
                                                                div()
                                                                    .max_w_full()
                                                                    .truncate()
                                                                    .child(title),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_size(
                                                                        look.length("label-text"),
                                                                    )
                                                                    .text_color(look.color(request.accent))
                                                                    .child(words::get(evidence)),
                                                            ),
                                                    )
                                                    .child(
                                                        gpui::svg()
                                                            .path(crate::assets::icon_path(
                                                                "chevron-right",
                                                            ))
                                                            .size(look.length("page-glyph-size")).text_color(look.color("on-surface-variant"))
                                                            .flex_none(),
                                                    ),
                                            )
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.go(
                                                    Route::FixturePullRequest(request.number),
                                                    window,
                                                    cx,
                                                )
                                            })),
                                        ), super::Role::Button, accessible_title)
                                    }),
                            ),
                    ),
            )
            .child(
                self.card().p_0().gap_0()
                    .child(
                        div().flex().flex_wrap().items_center().justify_between()
                            .gap(look.length("item-gap")).px(look.length("card-padding"))
                            .py(look.length("pr-queue-header-inset")).bg(look.color("surface-container-low"))
                            .child(div().flex().items_center().gap(look.length("item-gap"))
                                .child(div().font_family("Voyage Label")
                                    .font_weight(look.weight("title-weight"))
                                    .text_size(look.length("title-text"))
                                    .child(words::get("pr_fixture.triage")))
                                .child(super::labelled(div().id("pr.queue.count").font_family("Fragment Mono")
                                    .text_size(look.length("label-text"))
                                    .text_color(look.color("on-surface-variant"))
                                    .child(visible_count.clone()), super::Role::Label, visible_count)))
                            .child(div().min_w_0().truncate().font_family("Fragment Mono")
                                .text_size(look.length("label-text"))
                                .text_color(look.color("on-surface-variant"))
                                .child(words::get("pr_fixture.inspect_hint"))),
                    )
                    .when(visible.is_empty(), |queue| {
                        queue.child(words::get("pull_requests.empty"))
                    })
                    .children(visible.into_iter().map(|request| {
                        crate::chartroom::list_row(look)
                            .rounded_none().flex_wrap().p(look.length("panel-gap"))
                            .bg(look.color("surface-container"))
                            .border_t(look.length("hairline")).border_color(look.color("outline-variant"))
                            .relative()
                            .child(div().absolute().left_0().top_0().bottom_0()
                                .w(look.length("focus-width")).bg(look.color(request.accent)))
                            .child(div().size(look.length("pr-queue-avatar")).mr(look.length("item-gap")).flex_none()
                                .flex().items_center().justify_center().rounded(look.length("pill-radius"))
                                .bg(look.color("surface-container-high")).border(look.length("hairline"))
                                .border_color(look.color(request.accent).opacity(0.4))
                                .map(|badge| match request.badge {
                                    Some(post) => badge.child(gpui::img(self.crew[post.index()].clone())
                                        .size_full().rounded(look.length("pill-radius"))),
                                    None if request.number == 415 => badge.child(gpui::svg()
                                        .path(crate::assets::icon_path("sailboat")).size(look.length("glyph-size"))),
                                    None => badge.child(request.author.split_whitespace()
                                        .filter_map(|name| name.chars().next()).collect::<String>()),
                                }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(div().flex().flex_wrap().items_center().gap(look.length("item-gap"))
                                        .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                                            .text_color(look.color(request.accent)).child(format!("#{}", request.number)))
                                        .child(Button::new(("pr.title", usize::from(request.number))).ghost().p_0().h_auto()
                                            .label(request.title).text_color(look.color("on-surface"))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.go(Route::FixturePullRequest(request.number), window, cx);
                                            })))
                                        .child(self.fixture_pr_status_chip(request)))
                                    .child(div().flex().flex_wrap().items_center().gap(look.length("caption-gap"))
                                        .font_family("Fragment Mono").text_size(look.length("label-text"))
                                        .text_color(look.color("on-surface-variant"))
                                        .child(format!("{} · {} · {} ·", request.repository(), request.target_description(), request.author))
                                        .child(div().text_color(look.color("success")).child(format!("+{}", request.additions)))
                                        .child(div().text_color(look.color("error")).child(format!("-{}", request.deletions)))
                                        .when(request.number == 422, |row| row.child(words::get("pr_fixture.focus_files")))))
                            .child(self.evidence_chip(words::get(request.checks).to_owned(), request.check_tone,
                                matches!(request.number, 422 | 418).then_some("dot")))
                            .when_some(match request.number {
                                422 => Some(if self.triage.resolved { 1 } else { 2 }),
                                418 | 421 => Some(0),
                                417 => Some(3),
                                _ => None,
                            }, |row, count| row.child(self.evidence_chip(
                                words::get("pr_fixture.open_threads").replace("{count}", &count.to_string()),
                                "on-surface-variant", (request.number == 422 || request.number == 418).then_some("messages-square"))))
                            .when(request.number == 419, |row| row.child(self.evidence_chip(
                                words::get("pr_fixture.one_decision").to_owned(), "warning", Some("messages-square"))))
                            .when(request.number == 422, |row| row.child(self.evidence_chip(
                                words::get("pr_fixture.lookout_ran").to_owned(), "primary", Some("wrench"))))
                            .when(request.number != 421, |row| row.child(
                                Button::new(("pr.inspect", u32::from(request.number)))
                                    .when(request.number == 422 && self.fixture_pr_matches(request, Filter::Review), |button| {
                                        self.primary_pr_button(button, cx)
                                    })
                                    .label(words::get(
                                        if self.fixture_pr_matches(request, Filter::Review) {
                                            "pr_fixture.review_pr"
                                        } else {
                                            "pr_fixture.inspect"
                                        },
                                    ))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.go(
                                            Route::FixturePullRequest(request.number),
                                            window,
                                            cx,
                                        )
                                    })),
                            ))
                            .when(request.matches(Filter::Ready), |row| {
                                let name = words::get("pr_fixture.merge_named")
                                    .replace("{number}", &request.number.to_string());
                                row.child(
                                    Button::new(("pr.merge_one", usize::from(request.number)))
                                        .label(words::get("pr_fixture.merge"))
                                        .accessibility_label(name)
                                        .map(|button| self.primary_pr_button(button, cx))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.triage.merged.insert(request.number);
                                            cx.notify();
                                        })),
                                )
                            })
                    })),
            )
    }

    pub(super) fn fixture_pull_request(&self, number: u16, window: &gpui::Window, cx: &mut Context<Self>) -> Div {
        let Some(request) = REQUESTS.iter().find(|request| request.number == number) else {
            return self.fixture_pull_requests(cx);
        };
        let look = &self.look;
        let wide = window.viewport_size().width >= look.length("pr-detail-breakpoint");
        let target = request.target_description();
        let branch_context = if request.predecessor().is_some() {
            format!("{} · {target}", request.branch)
        } else { target };
        let is_focus_review = number == 422;
        let review = div()
            .flex()
            .flex_wrap()
            .gap(look.length("item-gap"))
            .children(is_focus_review.then(|| {
                div()
                    .flex()
                    .flex_wrap()
                    .gap(look.length("item-gap"))
                    .child(
                        self.action("pr_fixture.run_review", true, true, cx, |this, _, cx| {
                            this.triage.review_tools_open = !this.triage.review_tools_open;
                            if !this.triage.review_ran {
                                this.triage.review_tools = [true, true, false, false];
                            }
                            cx.notify();
                        }),
                    )
                    .children(
                        [("pr_fixture.request_changes", "pr_fixture.changes"), ("pr_fixture.approve_pr", "pr_fixture.approved")].map(|(action, decision)| {
                            self.named_action(
                                action, words::get(if self.triage.review_decision == Some(decision) { decision } else { action }).into(),
                                self.triage.review_decision != Some(decision),
                                false,
                                cx,
                                move |this, _, cx| {
                                    this.triage.review_decision = Some(decision);
                                    cx.notify();
                                },
                            )
                        }),
                    )
            }));
        div()
            .flex()
            .flex_col()
            .gap(look.length("panel-gap"))
            .child(div().flex().flex_col().gap(look.length("repo-column-gap"))
                .mx(-look.length("shell-padding")).mt(-look.length("shell-padding"))
                .px(look.length("shell-padding")).pt(look.length("grid-gap")).pb(look.length("card-padding"))
                .bg(look.color("surface")).border_b(look.length("hairline")).border_color(look.color("outline-variant"))
                .child(div().flex().flex_wrap().items_center().justify_between().gap(look.length("item-gap"))
                    .child(self.workspace_breadcrumb("pull_requests.title", Route::PullRequests, cx))
                    .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                        .text_color(look.color("secondary")).child(format!("{} · {} · +{} -{}{}",
                            request.repository(), branch_context, request.additions, request.deletions,
                            if is_focus_review { words::get("pr_fixture.focus_file_summary") } else { "" }))))
                .child(div().flex().flex_wrap().items_end().justify_between().gap(look.length("panel-gap"))
                    .child(div().flex_1().min_w(look.length("repo-card-min")).flex().flex_col().gap(look.length("caption-gap"))
                        .child(div().flex().items_center().gap(look.length("pr-search-gap"))
                            .child(self.evidence_chip(format!("PR #{number}"), "primary", None))
                            .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                                .text_color(look.color("on-surface-variant")).child(words::get(if is_focus_review {
                                    "pr_fixture.opened_focus_by"
                                } else { "pr_fixture.opened_by" }).replace("{author}", request.author))))
                        .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                            .text_size(look.length("pr-detail-title")).child(request.title)))
                    .child(review)))
            .when(is_focus_review && self.triage.review_tools_open, |page| {
                page.child(self.fixture_review_tools(cx))
            })
            .child(
                div().flex().when(!wide, |body| body.flex_col()).items_start().gap(look.length("grid-gap"))
                    .child(
                        div().min_w_0().when(wide, |column| column.flex_1()).when(!wide, |column| column.w_full())
                            .flex().flex_col().gap(look.length("card-padding"))
                            .child(self.fixture_pr_overview(request, cx))
                            .when(is_focus_review, |content| {
                                content.child(self.fixture_changesets(cx))
                            }),
                    )
                    .child(
                        div()
                            .when(wide, |aside| aside.w(gpui::relative(0.32)).flex_none())
                            .when(!wide, |aside| aside.w_full())
                            .flex()
                            .flex_col()
                            .gap(look.length("panel-gap"))
                            .child(self.fixture_reviewers(request))
                            .child(
                                self.card()
                                    .child(words::get("pr_fixture.checks"))
                                    .child(words::get(request.checks))
                                    .when(is_focus_review, |checks| {
                                        checks.children(
                                            [
                                                "pr_fixture.snapshot",
                                                "pr_fixture.swift_test",
                                                "pr_fixture.swiftlint",
                                                "pr_fixture.a11y",
                                            ]
                                            .map(
                                                |key| {
                                                    crate::chartroom::list_row(look)
                                                        .child(words::get(key))
                                                },
                                            ),
                                        )
                                    }),
                            )
                            .when(is_focus_review, |aside| {
                                aside.child(
                                    self.card()
                                        .child(words::get("pr_fixture.comments"))
                                        .child(words::get("pr_fixture.lookout_note"))
                                        .child(self.action(
                                            if self.triage.resolved {
                                                "pr_fixture.reopen"
                                            } else {
                                                "pr_fixture.resolve"
                                            },
                                            true,
                                            false,
                                            cx,
                                            |this, _, cx| {
                                                this.triage.resolved = !this.triage.resolved;
                                                cx.notify();
                                            },
                                        ))
                                        .when(self.triage.review_ran, |card| {
                                            card.child(words::get("pr_fixture.review_completed"))
                                        }),
                                )
                            }),
                    ),
            )
    }

    fn fixture_reviewers(&self, request: &Request) -> Div {
        let look = &self.look;
        let heading = div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
            .text_size(look.length("title-text")).child(words::get("pr_fixture.review"));
        let panel = self.card().p(look.length("panel-gap")).gap(look.length("repo-column-gap"));
        if request.number != 422 {
            return panel.child(heading).child(words::get(request.status));
        }
        let (owner_state, owner_tone, owner_icon) = match self.triage.review_decision {
            Some("pr_fixture.approved") => ("pr_fixture.approved", "success", Some("circle-check")),
            Some("pr_fixture.changes") => ("pr_fixture.changes", "warning", Some("pencil")),
            _ => ("pr_fixture.review_requested", "primary", None),
        };
        let count = words::get("pr_fixture.required_count").replace("{count}",
            if self.triage.review_decision.is_none() { "1" } else { "0" });
        panel.child(div().flex().items_center().justify_between().child(heading)
            .child(super::labelled(div().id("pr.required").child(self.evidence_chip(count.clone(),
                if self.triage.review_decision.is_some() { owner_tone } else { "primary" }, None)
                .py(look.length("hairline")).line_height(look.length("body-text"))
                .rounded(look.length("pill-radius"))), super::Role::Label, count)))
            .child(div().flex().flex_col().gap(look.length("item-gap")).children([
                (None, "pr_fixture.code_owner_name", owner_state, owner_tone, owner_icon),
                (Some(Post::Lookout), "crew.lookout", "pr_fixture.inline_note", "warning", Some("message-square")),
                (Some(Post::FirstMate), "onboarding.first_mate", "pr_fixture.approved", "success", Some("circle-check")),
            ].into_iter().map(|(post, name, state, tone, icon)| {
                let ink = look.color(tone);
                crate::chartroom::list_row(look).px(look.length("pr-search-gap")).py(look.length("item-gap")).gap(look.length("pr-search-gap"))
                    .border(look.length("hairline")).border_color(look.color("outline-variant"))
                    .when(post.is_none(), |row| row.bg(ink.opacity(0.09)).border_color(ink.opacity(0.35)))
                    .child(div().size(look.length("pr-review-avatar")).flex_none().flex().items_center().justify_center()
                        .rounded(look.length("pill-radius")).bg(look.color("surface-container-high"))
                        .map(|avatar| match post {
                            Some(post) => avatar.child(gpui::img(self.crew[post.index()].clone()).size_full().rounded(look.length("pill-radius"))),
                            None => avatar.child(gpui::svg().path(crate::assets::icon_path("user-round"))
                                .size(look.length("page-glyph-size")).text_color(look.color("on-surface-variant"))),
                        }))
                    .child(div().flex_1().min_w_0().flex().flex_col()
                        .child(div().font_family("Voyage Label").text_size(look.length("body-text")).child(words::get(name)))
                        .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                            .text_color(if matches!(post, Some(Post::Lookout)) { look.color("on-surface-variant") } else { ink })
                            .child(words::get(state))))
                    .map(|row| match icon {
                        Some(icon) => row.child(gpui::svg().path(crate::assets::icon_path(icon)).size(look.length("page-glyph-size")).text_color(ink)),
                        None => row.child(div().size(look.length("status-dot")).rounded(look.length("pill-radius")).bg(ink)),
                    })
            })))
    }

    fn fixture_pr_overview(&self, request: &Request, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let focus = request.number == 422;
        self.card().gap(look.length("repo-column-gap"))
            .child(div().flex().flex_wrap().items_center().justify_between().gap(look.length("item-gap"))
                .child(div().flex().items_center().gap(look.length("item-gap"))
                    .child(gpui::svg().path(crate::assets::icon_path("file-text"))
                        .size(look.length("page-glyph-size")).text_color(look.color("primary")))
                    .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                        .text_size(look.length("title-text")).child(words::get("pr_fixture.overview"))))
                .when(focus, |header| header.child(Button::new("pr.overview.voyage").ghost()
                    .label(words::get("pr_fixture.focus_voyage")).rounded(look.length("pill-radius"))
                    .bg(look.color("secondary-container")).text_color(look.color("secondary"))
                    .on_click(cx.listener(|this, _, window, cx| this.go(
                        Route::SampleVoyage(super::workspace_overview::SampleVoyage::WindowTree), window, cx))))))
            .child(div().text_size(look.length("body-text")).text_color(look.color("on-surface-variant"))
                .child(if focus { words::get("pr_fixture.focus_overview") } else { request.title }))
            .when(focus, |card| card.child(div().flex().flex_wrap().items_center().gap(look.length("panel-gap"))
                .font_family("Fragment Mono").text_size(look.length("label-text")).text_color(look.color("on-surface-variant"))
                .child(div().flex().items_center().gap(look.length("caption-gap")).text_color(look.color("success"))
                    .child(div().size(look.length("status-badge-dot")).rounded(look.length("pill-radius")).bg(look.color("success")))
                    .child(words::get("pr_fixture.no_conflicts")))
                .child("·").child(words::get("pr_fixture.focus_files_changed")).child("·")
                .child(words::get(if self.triage.resolved { "pr_fixture.single_open_thread" } else { "pr_fixture.two_open_threads" }))))
    }

    fn fixture_changesets(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        self.card()
            .child(words::get("pr_fixture.changesets"))
            .children(
                [
                    (
                        "WindowTreeRow.swift",
                        "pr_fixture.focus_stroke",
                        ".stroke(ringStroke, lineWidth: isRowFocused ? 2 : 0)",
                    ),
                    (
                        "OutlineCoordinator.swift",
                        "pr_fixture.responder",
                        "restoreFirstResponderIfNeeded(for: item)",
                    ),
                    (
                        "FocusTokens.swift",
                        "pr_fixture.focus_token",
                        r#"static let beaconAmberInset = Color("BeaconAmber")"#,
                    ),
                    (
                        "FocusRingTests.swift",
                        "pr_fixture.focus_test",
                        "XCTAssertTrue(row.hasVisibleBeaconFocusRing)",
                    ),
                ]
                .into_iter()
                .enumerate()
                .map(|(index, (file, key, patch))| {
                    let open = self.triage.expanded_file == Some(index);
                    self.card()
                        .p(look.length("item-gap"))
                        .bg(look.color("surface-container-low"))
                        .child(
                            Button::new(("pr.file", index))
                                .ghost()
                                .label(file)
                                .selected(open)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.triage.expanded_file =
                                        if open { None } else { Some(index) };
                                    cx.notify();
                                })),
                        )
                        .when(open, |section| {
                            section.child(words::get(key)).child(
                                div()
                                    .font_family("Fragment Mono")
                                    .whitespace_normal()
                                    .text_color(look.color("success"))
                                    .child(patch),
                            )
                        })
                }),
            )
    }

    fn fixture_review_tools(&self, cx: &mut Context<Self>) -> Div {
        self.card()
            .child(words::get("pr_fixture.review_tools"))
            .children(
                [
                    "pr_fixture.tool_risks",
                    "pr_fixture.tool_lookout",
                    "pr_fixture.tool_bugs",
                    "pr_fixture.tool_performance",
                ]
                .into_iter()
                .enumerate()
                .map(|(index, key)| {
                    Button::new(key)
                        .label(words::get(key))
                        .selected(self.triage.review_tools[index])
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.triage.review_tools[index] = !this.triage.review_tools[index];
                            cx.notify();
                        }))
                }),
            )
            .child(
                div()
                    .flex()
                    .gap(self.look.length("item-gap"))
                    .child(
                        self.action("pr_fixture.cancel", true, false, cx, |this, _, cx| {
                            this.triage.review_tools_open = false;
                            cx.notify();
                        }),
                    )
                    .child(self.action(
                        "pr_fixture.run_selected",
                        self.triage.review_tools.contains(&true),
                        true,
                        cx,
                        |this, _, cx| {
                            this.triage.review_tools_open = false;
                            this.triage.review_ran = true;
                            cx.notify();
                        },
                    )),
            )
    }
}
