//! The two cards pinned in the Jobs list: Preview on top, in every grouping, and Done at the foot. A Job on a card is
//! drawn there and in no group. Each card is one box: a head band across the top in the state's hue, its rows under it,
//! and a hairline outline in that hue all round. Group headings fold here too.

use super::*;
use crate::titlebar::parts::{glyph, spinner, tip, Btn, Weight};

impl JobsList {
    /// A group heading's fold: a chevron in a column of its own, pressed to fold or unfold the group. The keys fold it too.
    pub(super) fn fold_chevron(&self, at: usize, head: &Head, cx: &mut Context<Self>) -> gpui::AnyElement {
        let look = cx.look();
        let column = look.length(token::SPACE_4);
        if !head.foldable() {
            return div().flex_none().w(column).into_any_element();
        }
        let (key, folded) = (head.key.clone(), head.folded);
        let stop = head.stop();
        let (name, said) = if folded { ("Unfold", format!("Unfold {}", head.name)) } else { ("Fold", format!("Fold {}", head.name)) };
        labelled(
            div()
                .id(("group-fold", at))
                .flex_none()
                .size(column)
                .flex()
                .items_center()
                .justify_center()
                .rounded(look.length(token::RADIUS_SM))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .child(svg().path(icon_path(if folded { "chevron-right" } else { "chevron-down" })).size(look.length(token::SPACE_3)).text_color(look.color(token::FG_MUTED)))
                .tooltip(tip(said.clone()))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.focused = stop.clone();
                    window.focus(&this.focus, cx);
                    this.set_group_fold(&key, !folded, cx);
                })),
            Role::Button,
            format!("{name} {}", head.name),
        )
        .into_any_element()
    }

    /// A card's head band: its chip, what its state is, and its key at the right.
    pub(super) fn render_card_head(&self, at: usize, card: &Card, cx: &mut Context<Self>) -> gpui::AnyElement {
        let look = cx.look();
        let ink = look.color(card.hue);
        let (glyph_name, word, sentence) = match card.kind {
            CardKind::Preview => ("eye", "Preview", "Ready Jobs with a build offered, and where the running preview holds each"),
            CardKind::Done => ("circle-check", "Done", "Jobs whose work is done and handed in"),
        };
        let chip = labelled(
            div()
                .id(("card-chip", at))
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .px(look.length(token::SPACE_2))
                .rounded_full()
                .bg(ink.opacity(0.16))
                .text_size(look.length(token::TEXT_2XS))
                .line_height(look.length(token::LEADING_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(ink)
                .tooltip(tip(sentence))
                .child(glyph(glyph_name, look.length(token::TEXT_2XS), ink))
                .child(word),
            Role::Status,
            word,
        );
        let said = card.said.clone().map(|said| -> gpui::AnyElement {
            labelled(
                div()
                    .id(("card-said", at))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(look.color(token::FG_MUTED))
                    .tooltip(tip(said.clone()))
                    .child(said.clone()),
                Role::Status,
                said,
            )
            .into_any_element()
        });
        let key = self.render_card_key(at, card, cx);
        let first = at == 0;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .when(!first, |card| card.mt(look.length(token::SPACE_4)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .min_h(look.length(token::H_CONTROL_LG))
                    .px(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_1))
                    .rounded_t(look.length(token::RADIUS_LG))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(ink.opacity(0.4))
                    .bg(ink.opacity(0.14))
                    .child(chip)
                    .child(said.unwrap_or_else(|| div().flex_1().into_any_element()))
                    .children(key),
            )
            .into_any_element()
    }

    /// The key at a head band's right: Refresh while something is not in the preview, a turning Refreshing while it builds, End all on Done.
    fn render_card_key(&self, at: usize, card: &Card, cx: &Context<Self>) -> Option<gpui::AnyElement> {
        let look = cx.look();
        match &card.key {
            CardKey::None => None,
            CardKey::Refreshing(stage) => {
                let said: SharedString = stage.clone().unwrap_or_else(|| "Refreshing".into());
                Some(
                    labelled(
                        Btn::new(SharedString::from(format!("card-refresh-{at}")), "Refreshing", Weight::Secondary).icon("rotate-cw").pending(true).draw(look, cx).tooltip(tip(said)),
                        Role::Status,
                        "Refreshing",
                    )
                    .into_any_element(),
                )
            }
            CardKey::Refresh => {
                let partner = crate::pairing::refresh_partner(crate::pairing::macs(cx)).map(|other| other.name.clone());
                let (name, said): (&str, SharedString) = match &partner {
                    Some(other) => ("Refresh both Macs", format!("Merge the offered branches onto latest main, restart Fleet, and have {other} build the same commit").into()),
                    None => ("Refresh preview", "Merge the offered branches onto latest main and restart Fleet".into()),
                };
                let key = Btn::new(SharedString::from(format!("card-refresh-{at}")), "Refresh", Weight::Secondary)
                    .icon("rotate-cw")
                    .draw(look, cx)
                    .tooltip(tip(said))
                    .on_click(cx.listener(|this, _, _, cx| this.refresh_preview(cx)));
                Some(labelled(key, Role::Button, name).into_any_element())
            }
            CardKey::EndAll => {
                let key = Btn::new(SharedString::from(format!("card-end-all-{at}")), "End all", Weight::Secondary)
                    .draw(look, cx)
                    .tooltip(tip("End every Job on this card, after one question"))
                    .on_click(cx.listener(|this, _, window, cx| this.ask_end_all(window, cx)));
                Some(labelled(key, Role::Button, "End all").into_any_element())
            }
        }
    }

    /// The same act as the title bar's Refresh: Fleet restarts onto a preview of the offered branches, both Macs where another is
    /// paired. `build_act` marks the rebuild on the build report at once, so every key reads it until Fleet's report says it ended.
    fn refresh_preview(&mut self, cx: &mut Context<Self>) {
        if let Some(fleet) = self.fleet() {
            let act = crate::pairing::refresh_act(crate::pairing::macs(cx));
            fleet.update(cx, |fleet, cx| fleet.build_act(act, cx));
        }
    }

    /// A row of a card: the Job's title, and at the right a fixed column, the build's chip on Preview and End on Done. A press opens
    /// the Job as any row does.
    pub(super) fn render_pinned(&self, at: usize, row: &Row, pin: &Pinned, cx: &mut Context<Self>) -> gpui::AnyElement {
        let look = cx.look();
        let hue = look.color(self.card_hue(at));
        let focused = self.focused.as_ref() == Some(&row.id);
        let opened = self.opened.as_ref() == Some(&row.id);
        let selected = self.selected.contains(&row.id);
        let first = matches!(self.lines.get(at.wrapping_sub(1)), Some(Line::Card(_)));
        let weight = if opened { token::WEIGHT_HEADING } else { token::WEIGHT_BODY };
        let column = look.length(token::SPACE_12) * 2.5;
        let (pressed, menu_on, hover_on, kept) = (row.id.clone(), row.id.clone(), row.id.clone(), row.id.clone());
        let store = Rc::clone(&self.bounds);
        let tail: gpui::AnyElement = match (&pin.built, pin.kind) {
            (Some((built, building)), CardKind::Preview) => {
                let (name, word, ink) = built.chip(*building);
                let ink = look.color(ink);
                let said: SharedString = built.chip_said(*building).into();
                let mark = if name == "loader-circle" {
                    spinner(SharedString::from(format!("built-turn-{}", row.id)), look.length(token::TEXT_2XS), ink, cx).into_any_element()
                } else {
                    glyph(name, look.length(token::TEXT_2XS), ink).into_any_element()
                };
                labelled(
                    div()
                        .id(SharedString::from(format!("built-{}", row.id)))
                        .flex_none()
                        .w(column)
                        .flex()
                        .justify_end()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(look.length(token::SPACE_1))
                                .px(look.length(token::SPACE_2))
                                .rounded_full()
                                .bg(ink.opacity(0.14))
                                .text_size(look.length(token::TEXT_2XS))
                                .line_height(look.length(token::LEADING_2XS))
                                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                                .text_color(ink)
                                .child(mark)
                                .child(word),
                        )
                        .tooltip(tip(said.clone())),
                    Role::Status,
                    format!("{word}: {said}"),
                )
                .into_any_element()
            }
            _ => {
                let id = row.id.clone();
                let key = Btn::new(SharedString::from(format!("pinned-end-{}", row.id)), "End", Weight::Secondary)
                    .draw(look, cx)
                    .tooltip(tip(format!("End {}", row.title)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.ask_end(&id, window, cx);
                    }));
                div().flex_none().flex().justify_end().child(labelled(key, Role::Button, format!("End {}", row.title))).into_any_element()
            }
        };
        let line = div()
            .id(SharedString::from(format!("pinned-{}", row.id)))
            .relative()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .min_h(look.length(token::H_CONTROL_LG))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_1))
            .bg(look.color(if opened { token::ACCENT_MUTED } else if selected { token::ACCENT_FAINT } else if focused { token::BG_HOVER } else { token::BG_SUNKEN }))
            .when(!opened, |line| line.hover(|style| style.bg(look.color(token::BG_HOVER))))
            .when(!first, |line| line.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
            .child(canvas(move |bounds, _, _| { store.borrow_mut().insert(kept, bounds); }, |_, _, _, _| {}).absolute().top_0().left_0().size_full())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .font_weight(FontWeight(look.number(weight)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(row.title.clone()),
            )
            .child(tail)
            .cursor_pointer()
            .on_hover(cx.listener(move |this, hovered: &bool, window, cx| this.hovered(hover_on.clone(), *hovered, window, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                this.focused = Some(menu_on.clone());
                this.open_menu(menu_on.clone(), event.position, false, window, cx);
            }))
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                this.focused = Some(pressed.clone());
                window.focus(&this.focus, cx);
                let keys = event.modifiers();
                if keys.platform {
                    this.toggle_selected(&pressed, cx);
                } else if keys.shift {
                    this.select_range(&pressed, cx);
                } else {
                    this.clear_selection(cx);
                    this.anchor = Some(pressed.clone());
                    this.opened = Some(pressed.clone());
                    this.card = None;
                    this.picks += 1;
                }
                cx.notify();
            }));
        let name = row.title.clone();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .border_l(look.length(token::BORDER_WIDTH))
            .border_r(look.length(token::BORDER_WIDTH))
            .border_color(hue.opacity(0.4))
            .when(pin.last, |card| card.border_b(look.length(token::BORDER_WIDTH)).rounded_b(look.length(token::RADIUS_LG)).overflow_hidden())
            .child(labelled(line, Role::Row, name))
            .into_any_element()
    }

    /// The hue of the card a line stands on: its head band's, found above it.
    fn card_hue(&self, at: usize) -> crate::look::Token {
        self.lines[..=at].iter().rev().find_map(|line| match line {
            Line::Card(card) => Some(card.hue),
            _ => None,
        }).unwrap_or(token::BORDER_DEFAULT)
    }

    /// End on a Done row: at once where the Job has nothing in flight, else after the list says what ending it leaves where it stands, as
    /// the Job's own End does. A Job on another Mac is ended there, so a press here says why not.
    pub(super) fn ask_end(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.record(id) else { return };
        if let Some(why) = crate::pairing::refusal(job, cx) {
            crate::toasts::tell(why, cx);
            return;
        }
        let in_flight = crate::job_parts::confirm::in_flight_of(job);
        if in_flight.is_empty() {
            self.end_row(id, cx);
            return;
        }
        let confirm = cx.new(|cx| crate::job_parts::confirm::Confirm::new("In flight", &["Ending the Job leaves these where they stand."], ("In flight", in_flight), "End job", "Keep going", true, cx));
        let job = id.clone();
        self.open_confirm(confirm, window, cx, move |this, cx| this.end_row(&job, cx));
    }

    /// End all on the Done card: one sheet that names each Job and what it holds in flight, and ends each the way End does.
    pub(super) fn ask_end_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<SharedString> = self
            .lines
            .iter()
            .filter_map(|line| match line {
                Line::Job(row) if row.pin.as_ref().is_some_and(|pin| pin.kind == CardKind::Done) => Some(row.id.clone()),
                _ => None,
            })
            .filter(|id| self.record(id).is_some_and(|job| crate::pairing::refusal(job, cx).is_none()))
            .collect();
        if ids.is_empty() {
            return;
        }
        let (mut list, mut under) = (Vec::new(), Vec::new());
        for id in &ids {
            let Some(job) = self.record(id) else { continue };
            list.push(title_of(job).to_string());
            under.push(false);
            for held in crate::job_parts::confirm::in_flight_of(job) {
                list.push(held);
                under.push(true);
            }
        }
        let confirm = cx.new(|cx| crate::job_parts::confirm::Confirm::new("End these Jobs?", &[], ("Jobs", list), "End all", "Keep them", true, cx).with_under(under));
        self.open_confirm(confirm, window, cx, move |this, cx| {
            for id in &ids {
                this.end_row(id, cx);
            }
        });
    }

    /// Open a sheet over the list with the keys on it. Yes runs `yes`; any way out gives the keys back to the list.
    fn open_confirm(&mut self, confirm: Entity<crate::job_parts::confirm::Confirm>, window: &mut Window, cx: &mut Context<Self>, yes: impl Fn(&mut Self, &mut Context<Self>) + 'static) {
        let decided = cx.subscribe_in(&confirm, window, move |this, _, _: &crate::job_parts::confirm::Decided, _, cx| yes(this, cx));
        let dismissed = cx.subscribe_in(&confirm, window, |this, _, _: &DismissEvent, window, cx| {
            this.confirm = None;
            window.focus(&this.focus, cx);
            cx.notify();
        });
        let keys = confirm.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.confirm = Some((confirm, vec![decided, dismissed]));
        cx.notify();
    }
}
