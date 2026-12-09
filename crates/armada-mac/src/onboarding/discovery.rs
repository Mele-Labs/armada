use std::sync::LazyLock;

use gpui::{px, relative, Animation, AnimationExt};

use super::*;
use super::repositories::Repository;

const AVATAR_PNG: &[u8] = include_bytes!("../../design/fixtures/onboarding/quartermaster.png");
static AVATAR: LazyLock<Arc<Image>> =
    LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Png, AVATAR_PNG.to_vec())));
const PEEK_FRAMES: usize = 29;

// GPUI images have no paint rotation. Cache the quarter-degree tilts at the
// avatar's source resolution and animate placement without decoding per frame.
static PEEK: LazyLock<[Arc<gpui::RenderImage>; PEEK_FRAMES]> = LazyLock::new(|| {
    let source = image::load_from_memory(AVATAR_PNG).expect("the Quartermaster image decodes").to_rgba8();
    let center_x = (source.width() - 1) as f32 / 2.;
    let center_y = (source.height() - 1) as f32 / 2.;
    std::array::from_fn(|index| {
        let degrees = -3. + index as f32 * 0.25;
        let (sin, cos) = degrees.to_radians().sin_cos();
        let bitmap = image::RgbaImage::from_fn(source.width(), source.height(), |x, y| {
            let x = x as f32 - center_x;
            let y = y as f32 - center_y;
            let pixel = image::imageops::sample_bilinear(&source,
                (x * cos + y * sin + center_x + 0.5) / source.width() as f32,
                (-x * sin + y * cos + center_y + 0.5) / source.height() as f32)
                .unwrap_or(image::Rgba([0, 0, 0, 0]));
            image::Rgba([pixel[2], pixel[1], pixel[0], pixel[3]])
        });
        Arc::new(gpui::RenderImage::new(vec![image::Frame::new(bitmap)]))
    })
});

fn oscillation(phase: f32) -> f32 {
    (1. - (phase * std::f32::consts::TAU).cos()) / 2.
}

fn peek(avatar: gpui::Stateful<Div>, time: f32, lift_height: gpui::Pixels, radius: gpui::Pixels) -> gpui::Stateful<Div> {
    let lift = oscillation(time);
    let frame = (lift * (PEEK_FRAMES - 1) as f32).round() as usize;
    avatar.top(-lift_height * lift).child(gpui::canvas(|_, _, _| (), move |bounds, _, window, _| {
        let _ = window.paint_image(bounds, bounds, gpui::Corners::all(radius),
            PEEK[frame].clone(), 0, false);
    }).size_full())
}

fn radar(ring: gpui::Stateful<Div>, phase: f32, diameter: gpui::Pixels) -> gpui::Stateful<Div> {
    let expansion = 1. - (1. - (phase / 0.75).min(1.)).powi(3);
    let size = diameter * (0.92 + 0.50 * expansion);
    let origin = (diameter - size) / 2.;
    ring.size(size).top(origin).left(origin).opacity(0.75 * (1. - expansion))
}

fn lens(icon: gpui::Svg, time: f32) -> gpui::Svg {
    icon.with_transformation(gpui::Transformation::rotate(
        gpui::radians((-10. + 22. * oscillation(time)).to_radians())))
}

fn spyglass(badge: gpui::Stateful<Div>, time: f32, size: gpui::Pixels, overhang: gpui::Pixels, travel: gpui::Pixels) -> gpui::Stateful<Div> {
    let phase = oscillation(time);
    let offset = travel * phase;
    badge.bottom(-overhang + offset).right(-overhang - offset).size(size * (1. + 0.12 * phase))
}

const PROBES: [(&str, &str, f32, u64); 4] = [
    ("setup.scan_commands", "setup.scanning_detail", 0.15, 1050),
    ("setup.scan_ci", "setup.scanning_ci", 0.45, 1100),
    ("setup.scan_features", "setup.scanning_features", 0.72, 1050),
    ("setup.scan_signals", "setup.scanning_signals", 0.92, 950),
];

impl Onboarding {
    fn selected_probes(&self) -> impl DoubleEndedIterator<Item = usize> {
        // Setup displays feature discovery before CI. The scan runs CI first.
        let selected = [self.checklist[0], self.checklist[2], self.checklist[1], self.checklist[3]];
        selected.into_iter().enumerate().filter_map(|(index, enabled)| enabled.then_some(index))
    }

    pub(super) fn scan_repositories(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.discovery_task = None;
        self.discovery_stale = false;
        let probes: Vec<_> = self.selected_probes().collect();
        self.discovery_phase = probes.first().copied().filter(|_| !cx.reduce_motion());
        if self.discovery_phase.is_some() {
            self.discovery_task = Some(cx.spawn(async move |this, cx| {
                for (position, &index) in probes.iter().enumerate() {
                    let duration = PROBES[index].3;
                    cx.background_executor().timer(Duration::from_millis(duration)).await;
                    let _ = this.update(cx, |this, cx| {
                        this.discovery_phase = probes.get(position + 1).copied();
                        cx.notify();
                    });
                }
            }));
        }
        cx.notify();
    }

    pub(super) fn discovery(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let quiet = look.color("on-surface-variant");
        let warning = look.color("warning");
        let has_sample_api = self.repositories.iter().any(|repo| repo.sample == Some("shop-api"));
        let needs_credential = self.checklist[0] && has_sample_api && !self.credential_ready;
        let heading = words::get("setup.discovery_title");
        let action_row = || div().flex().items_center().gap(self.look.length("item-gap"));
        let banner = |fill, opacity| self.card().flex_row().flex_wrap().justify_between().items_center()
            .p(self.look.length("discovery-section-gap")).gap(self.look.length("discovery-section-gap")).bg(look.color("warning-container").opacity(fill))
            .border_color(warning.opacity(opacity));
        div().flex().flex_col().pt(self.look.length("item-gap")).gap(self.look.length("card-padding"))
            .child(div().flex().flex_wrap().items_start().justify_between().gap(self.look.length("discovery-section-gap"))
                .child(action_row().min_w_0().gap(self.look.length("discovery-section-gap"))
                    .child(self.discovery_avatar(40.))
                    .child(div().min_w_0().flex().flex_col()
                        .child(div().font_family("Fragment Mono").text_size(self.look.length("label-text"))
                            .text_color(look.color("secondary"))
                            .child(format!("{} · {} {}", words::get("setup.discovery_step"),
                                self.project.read(cx).value().trim(), words::get("setup.project_page")).to_uppercase()))
                        .child(labelled(div().id("setup.heading").font_family("Voyage Label")
                            .font_weight(look.weight("setup-heading-weight"))
                            .text_size(look.length("header-padding")).line_height(look.length("setup-heading-line"))
                            .child(heading), Role::Heading, heading))
                        .child(div().text_color(quiet).child(words::get("setup.discovery_intro")))))
                .child(action_row()
                    .child(self.action("setup.read_again", true, false, cx, Self::scan_repositories))
                    .child(self.action("setup.simulate_ci", self.checklist[2] && has_sample_api, false, cx, |this, _, cx| {
                        this.discovery_stale = true;
                        cx.notify();
                    }))))
            .when_some(self.discovery_phase, |page, phase| page.child(self.discovery_scan(phase, cx)))
            .when(needs_credential && self.discovery_phase.is_none(), |page| page.child(banner(0.20, 0.4)
                .child(action_row().child(self.discovery_icon("key", "warning", 18.))
                    .child(words::get("setup.discovery_hold")))
                .child(self.action("setup.open_sitting_link", true, false, cx, |this, window, cx| {
                    this.go(Route::SetupSitting, window, cx)
                }))))
            .when(self.discovery_stale && has_sample_api, |page| page.child(banner(0.30, 0.6)
                .child(action_row().child(self.discovery_icon("refresh-cw", "warning", 20.))
                    .child(words::get("setup.stale_ci")))
                .child(action_row()
                    .child(self.action("setup.fix_in_sitting", true, true, cx, |this, window, cx| {
                        this.go(Route::SetupSitting, window, cx);
                    }))
                    .child(self.action("setup.ignore_ci", true, false, cx, |this, _, cx| {
                        this.discovery_stale = false;
                        cx.notify();
                    })))))
            .children(self.repositories.chunks(3).enumerate().map(|(row, repos)| {
                div().flex().gap(self.look.length("panel-gap")).children((0..3).map(|column| {
                    let Some(repo) = repos.get(column) else { return div().flex_1().min_w_0().into_any_element(); };
                    self.discovery_result(repo, row * 3 + column, cx.reduce_motion())
                }))
            }))
            .child(div().flex().justify_between()
                .child(self.action("onboarding.back", true, false, cx, |this, window, cx| this.go(Route::Repositories, window, cx)))
                .child(self.action("onboarding.open_setup", true, true, cx, |this, window, cx| {
                    this.go(Route::SetupSitting, window, cx);
                })))
    }

    fn discovery_avatar(&self, size: f32) -> Div {
        div().relative().flex_shrink_0().size(px(size))
            .child(img(AVATAR.clone()).size_full().rounded(self.look.length("status-pill-radius")))
            .child(div().absolute().inset_0().rounded(self.look.length("status-pill-radius")).border(self.look.length("discovery-ring-border"))
                .border_color(self.look.color("primary")))
    }

    fn discovery_icon(&self, icon: &str, tone: &str, size: f32) -> gpui::Svg {
        gpui::svg().path(crate::assets::icon_path(icon)).size(px(size)).text_color(self.look.color(tone))
    }

    fn discovery_scan(&self, phase: usize, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let (_, activity, progress, _) = PROBES[phase];
        let previous = self.selected_probes().rev().find(|&index| index < phase).map_or(0., |index| PROBES[index].2);
        let reduced_motion = cx.reduce_motion();
        let sample = |period: u64| self.discovery_motion_sample.map(|time| {
            (time.as_millis() % period as u128) as f32 / period as f32
        });
        let ring = div().id("discovery-radar").absolute().size(self.look.length("discovery-radar-size")).rounded(self.look.length("status-pill-radius"))
            .border(self.look.length("discovery-ring-border")).border_color(look.color("primary").opacity(0.5));
        let diameter = look.length("discovery-radar-size");
        let animate_radar = move |element, time| radar(element, time, diameter);
        let ring = if let Some(time) = sample(1800) {
            visual_probe::part(animate_radar(ring, time), cx, "scan.radar".to_owned(), Some("scan".to_owned())).into_any_element()
        } else if reduced_motion {
            visual_probe::part(ring, cx, "scan.radar".to_owned(), Some("scan".to_owned())).into_any_element()
        } else {
            ring.with_animation("radar", Animation::new(Duration::from_millis(1800)).repeat(), animate_radar).into_any_element()
        };
        let avatar = div().id("discovery-peek").relative().size(self.look.length("discovery-avatar-size"))
            .border(self.look.length("discovery-ring-border")).border_color(look.color("primary")).rounded(self.look.length("status-pill-radius"));
        let lift_height = look.length("discovery-peek-lift");
        let radius = look.length("discovery-avatar-size") / 2. - look.length("discovery-ring-border");
        let animate_peek = move |element, time| peek(element, time, lift_height, radius);
        let avatar = if let Some(time) = sample(1600) {
            let time = if visual_probe::fault(cx, visual_probe::Fault::Motion) { 0. } else { time };
            visual_probe::part(animate_peek(avatar, time), cx, "scan.avatar".to_owned(), Some("scan".to_owned()))
                .into_any_element()
        } else if reduced_motion {
            visual_probe::part(self.discovery_avatar(48.).relative(), cx, "scan.avatar".to_owned(), Some("scan".to_owned())).into_any_element()
        } else {
            avatar.with_animation("peek", Animation::new(Duration::from_millis(1600)).repeat(), animate_peek).into_any_element()
        };
        let icon = self.discovery_icon("search", "primary", 14.);
        let icon = if let Some(time) = sample(1200) {
            lens(icon, time).into_any_element()
        } else if reduced_motion {
            icon.into_any_element()
        } else {
            icon.with_animation("discovery-lens", Animation::new(Duration::from_millis(1200)).repeat_synced(), lens).into_any_element()
        };
        let badge = div().id("discovery-spyglass").absolute().bottom(-self.look.length("discovery-spyglass-overhang")).right(-self.look.length("discovery-spyglass-overhang"))
            .size(self.look.length("discovery-spyglass-size")).rounded(self.look.length("status-pill-radius")).flex().items_center().justify_center().border(self.look.length("hairline"))
            .border_color(look.color("primary").opacity(0.6)).bg(look.color("surface-container-high"))
            .child(icon);
        let size = look.length("discovery-spyglass-size");
        let overhang = look.length("discovery-spyglass-overhang");
        let travel = look.length("discovery-spyglass-travel");
        let animate_spyglass = move |element, time| spyglass(element, time, size, overhang, travel);
        let badge = if let Some(time) = sample(1200) {
            visual_probe::part(animate_spyglass(badge, time), cx, "scan.spyglass".to_owned(), Some("scan".to_owned())).into_any_element()
        } else if reduced_motion {
            visual_probe::part(badge, cx, "scan.spyglass".to_owned(), Some("scan".to_owned())).into_any_element()
        } else {
            badge.with_animation("spyglass", Animation::new(Duration::from_millis(1200)).repeat_synced(), animate_spyglass).into_any_element()
        };
        let bar = div().id(("discovery-progress", phase)).h_full().rounded(self.look.length("status-pill-radius")).bg(look.color("primary"));
        let card = self.card().relative().p(self.look.length("card-padding")).gap(self.look.length("panel-gap")).border_color(look.color("primary").opacity(0.5))
            .child(div().flex().flex_wrap().justify_between().items_center().gap(self.look.length("panel-gap"))
                .child(div().flex().min_w_0().items_center().gap(self.look.length("panel-gap"))
                    .child(div().relative().size(self.look.length("discovery-radar-size")).flex_shrink_0().flex().justify_center().items_center()
                        .child(ring).child(avatar).child(badge))
                    .child(div().flex().flex_col().gap(self.look.length("discovery-tight-gap"))
                        .child(div().font_weight(look.weight("title-weight")).child(words::get("setup.scanning")))
                        .child(labelled(self.discovery_mono("secondary").id("discovery-activity").child(words::get(activity)),
                            Role::Status, words::get(activity)))))
                .child(self.action("setup.skip_scan", true, false, cx, |this, _, cx| {
                    this.discovery_task = None;
                    this.discovery_phase = None;
                    cx.notify();
                })))
            .child(labelled(div().id("discovery-progress-track").h(self.look.length("compact-meter-height")).rounded(self.look.length("status-pill-radius")).overflow_hidden()
                .bg(look.color("surface-container-highest"))
                .child(if reduced_motion { bar.w(relative(progress)).into_any_element() } else {
                    bar.with_animation("fill", Animation::new(Duration::from_millis(500)),
                        move |bar, time| bar.w(relative(previous + (progress - previous) * time))).into_any_element()
                }), Role::Status, format!("{} {}%", words::get("setup.scan_progress"), (progress * 100.).round())))
            .child(div().flex().gap(self.look.length("discovery-result-gap")).children(self.selected_probes().map(|index| {
                let label = PROBES[index].0;
                let (icon, tone, fill, border, state) = match index.cmp(&phase) {
                    std::cmp::Ordering::Less => ("circle-check", "success", look.color("success").opacity(0.08),
                        look.color("success").opacity(0.4), "setup.probe_done"),
                    std::cmp::Ordering::Equal => ("loader-circle", "primary", look.color("surface-container"),
                        look.color("primary").opacity(0.5), "setup.probe_active"),
                    std::cmp::Ordering::Greater => ("clock", "on-surface-variant", look.color("surface-container-low"),
                        look.color("outline-variant"), "setup.probe_waiting"),
                };
                labelled(crate::chartroom::list_row(look).id(("discovery-probe-state", index))
                    .flex_1().min_w_0().px(self.look.length("discovery-section-gap")).py(self.look.length("item-gap"))
                    .bg(fill).border(self.look.length("hairline")).border_color(border)
                    .child({
                        let icon = self.discovery_icon(icon, tone, 15.).flex_shrink_0();
                        if index == phase && !reduced_motion {
                            icon.with_animation(("discovery-probe", index), Animation::new(Duration::from_secs(1)).repeat(),
                                |icon, time| icon.with_transformation(gpui::Transformation::rotate(
                                    gpui::radians(std::f32::consts::TAU * time)))).into_any_element()
                        } else {
                            icon.into_any_element()
                        }
                    })
                    .child(self.discovery_mono(if index <= phase { "on-surface" } else { "on-surface-variant" })
                        .truncate().child(words::get(label))), Role::Status,
                    format!("{}, {}", words::get(label), words::get(state)))
            })));
        visual_probe::part(card, cx, "scan".to_owned(), None)
    }

    fn discovery_mono(&self, tone: &str) -> Div {
        div().font_family("Fragment Mono").text_size(self.look.length("label-text")).line_height(self.look.length("discovery-label-line"))
            .text_color(self.look.color(tone))
    }

    fn discovery_result(&self, repo: &Repository, index: usize, reduced_motion: bool) -> AnyElement {
        let (status, tone, checks, signal, signal_tone, landing) = match repo.sample {
            Some("shop-web") => ("setup.verified", "success", "setup.web_checks", "setup.web_signals", "secondary", "setup.web_landing"),
            Some("shop-api") if self.credential_ready => ("setup.verified", "success", "setup.api_checks", "setup.api_signals", "secondary", "setup.api_landing"),
            Some("shop-api") => ("setup.needs_credential", "error", "setup.api_checks", "setup.api_blocked", "error", "setup.api_landing"),
            Some("shop-docs") => ("onboarding.unchecked", "on-surface-variant", "setup.docs_checks", "setup.docs_signals", "on-surface-variant", "setup.docs_landing"),
            _ => ("onboarding.unchecked", "on-surface-variant", "setup.no_command_evidence", "setup.no_signal_evidence", "on-surface-variant", "setup.no_landing_evidence"),
        };
        let (status, tone) = if self.checklist[0] {
            (status, tone)
        } else {
            ("onboarding.unchecked", "on-surface-variant")
        };
        let look = &self.look;
        let card = self.card().id(("discovery-result", index)).flex_1().min_w_0().p(self.look.length("panel-gap")).gap(self.look.length("discovery-result-gap"))
            .border_color(if tone == "on-surface-variant" { look.color("outline-variant") } else { look.color(tone).opacity(0.5) })
            .child(div().flex().justify_between().items_start().gap(self.look.length("item-gap"))
                .child(div().min_w_0().font_weight(look.weight("title-weight")).child(repo.name.clone()))
                .child(self.discovery_mono(tone).flex_shrink_0().px(self.look.length("item-gap")).py(self.look.length("discovery-tight-gap")).rounded(self.look.length("status-pill-radius"))
                    .bg(if tone == "on-surface-variant" { look.color("surface-container-highest") } else { look.color(tone).opacity(0.16) })
                    .child(words::get(status))))
            .when(self.checklist[0], |card| card.child(self.discovery_mono("on-surface-variant").child(words::get(checks))))
            .when(self.checklist[3] && (self.checklist[0] || signal != "setup.docs_signals"), |card| {
                let (signal, tone) = if !self.checklist[0] && repo.sample == Some("shop-api") {
                    ("setup.api_signals", "secondary")
                } else { (signal, signal_tone) };
                card.child(self.discovery_mono(tone).child(words::get(signal)))
            })
            .when(self.checklist[2], |card| card.child(self.discovery_mono("on-surface").child(words::get(landing))));
        match self.discovery_phase {
            Some(phase) if index >= phase => card.opacity(0.45).into_any_element(),
            Some(phase) if index + 1 == phase && !reduced_motion => card.with_animation(
                ("result-reveal", phase), Animation::new(Duration::from_millis(300)),
                |card, time| card.opacity(0.45 + 0.55 * time),
            ).into_any_element(),
            _ => card.into_any_element(),
        }
    }
}
