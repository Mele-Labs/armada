//! In-memory document blocks keep their input entities when reordered.
use super::inspect::Inspect;
use gpui::{div, prelude::*, Context, Entity, SharedString, Subscription, Window};
use gpui_component::input::{Input, InputEvent, InputState};

struct Row {
    id: usize,
    kind: &'static str,
    input: Entity<InputState>,
    _events: Subscription,
}

#[derive(Clone)]
struct Moving(usize);
impl Render for Moving {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { div().child("Move block") }
}

pub struct Document {
    rows: Vec<Row>,
    next: usize,
    focus_on_draw: bool,
    menu: Option<usize>,
}
impl Document {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut doc = Self { rows: Vec::new(), next: 0, focus_on_draw:std::env::var("ARMADA_MAC_CAPTURE").as_deref()==Ok("voyage-typing"), menu: None };
        doc.insert(0, "Search inside files later, its own Voyage?", window, cx);
        doc
    }
    fn insert(&mut self, at: usize, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.next;
        self.next += 1;
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text.to_owned()));
        let events = cx.subscribe_in(&input, window, move |this, input, event, window, cx| {
            match event {
                InputEvent::PressEnter { .. } => {
                    let Some(at) = this.rows.iter().position(|row| row.id == id) else { return };
                    this.menu = None;
                    this.insert(at + 1, "", window, cx);
                    this.rows[at + 1].input.update(cx, |input,cx| input.focus(window,cx));
                    super::metrics::event("block inserted");
                }
                InputEvent::Change => {
                    this.menu = (input.read(cx).value().as_str() == "/").then_some(id);
                    super::metrics::event("text changed");
                }
                _ => return,
            }
            cx.notify();
        });
        self.rows.insert(at, Row { id, kind: "Text", input, _events: events });
    }
}
impl Render for Document {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.focus_on_draw) {
            let first=self.rows[0].input.clone();
            window.on_next_frame(move |window,cx| first.update(cx,|input,cx|input.focus(window,cx)));
        }
        let mut page = div().part("voyage.document").size_full().overflow_y_scroll().flex().flex_col();
        for row in &self.rows {
            let id = row.id;
            let handle = div().id(("block-grip", id)).cursor_pointer().child("⠿")
                .on_drag(Moving(id), |item,_,_,cx| cx.new(|_| Moving(item.0)));
            page = page.child(div().part(SharedString::from(format!("voyage.document.block.{id}"))).flex().items_center().gap_2()
                .on_drop(cx.listener(move |this, drag: &Moving, _, cx| {
                    if drag.0 == id { return; }
                    let Some(source) = this.rows.iter().position(|row| row.id == drag.0) else { return };
                    let moved = this.rows.remove(source);
                    let target = this.rows.iter().position(|row| row.id == id).unwrap_or(this.rows.len());
                    this.rows.insert(target, moved);
                    super::metrics::event("block moved"); cx.notify();
                })).child(handle).child(row.kind).child(div().flex_1().child(Input::new(&row.input))));
            if self.menu == Some(id) {
                page = page.child(div().flex().gap_2().children(["Text","Heading","Bullet"].map(|kind| {
                    div().id(SharedString::from(format!("block-kind-{kind}"))).cursor_pointer().child(kind)
                        .on_click(cx.listener(move |this,_,window,cx| {
                            if let Some(row) = this.rows.iter_mut().find(|row|row.id==id) {
                                row.kind=kind;
                                row.input.update(cx, |input,cx|{input.set_value("",window,cx);input.focus(window,cx)});
                            }
                            this.menu=None;cx.notify();
                        }))
                })));
            }
        }
        page
    }
}
