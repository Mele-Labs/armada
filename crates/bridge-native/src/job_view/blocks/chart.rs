//! A chart block: its own spec with its rows inline, or one of the Job's live graphs by id, drawn by the thread's own
//! compiler and plot so it reads as a graph card does. A live one is drawn again whenever its rows move.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, Context, Role, SharedString};
use ipc::blocks::BlockBody;
use ipc::graph::Spec;

use super::theme::Shape;
use super::BlockPage;
use crate::graph::compile;
use crate::graph::plot::{GraphPlot, Inks};
use crate::graph::{feeds, Form};
use crate::labels::labelled;
use crate::look::token;

impl BlockPage {
    /// Every chart block worked out again: an inline spec on its own rows, a live graph on the rows the Job's book holds.
    pub(super) fn draw_charts(&mut self, cx: &mut Context<Self>) {
        let Some(document) = self.document().cloned() else { return };
        let book = feeds::book(&self.job, cx);
        let cards = feeds::of_job(&self.job, cx);
        let none: BTreeMap<String, Vec<ipc::graph::Row>> = BTreeMap::new();
        let mut charts = std::collections::HashMap::new();
        let mut live = false;
        for block in document.every_block() {
            let BlockBody::Chart { spec, graph } = &block.body else { continue };
            let id = &super::key_of(block);
            let drawn = match (spec, graph) {
                (Some(spec), _) => compile::compile(spec, &[], &none).map(Rc::new).map_err(|why| why.to_string()),
                (None, Some(graph)) => {
                    live = true;
                    match (cards.iter().find(|card| card.id == *graph), &book) {
                        (Some(card), Some(book)) => match &card.form {
                            Form::Chart { spec, .. } => compile::compile(spec, &[], book.read(cx)).map(Rc::new).map_err(|why| why.to_string()),
                            Form::Strip(_) => Err("A stat strip draws in the thread, not in a document".to_string()),
                        },
                        _ => Err(format!("This Job has no graph {graph}")),
                    }
                }
                (None, None) => Err("The chart names no spec and no graph".to_string()),
            };
            charts.insert(id.clone(), drawn);
        }
        self.charts = charts;
        if live && self.book.is_none() {
            if let Some(book) = book {
                self.book = Some(cx.observe(&book, |this: &mut BlockPage, _, cx| {
                    this.draw_charts(cx);
                    cx.notify();
                }));
            }
        }
    }

    /// While the bar for selected words or a chart stands, no chart reads out under the pointer, so none covers it.
    pub(super) fn chart(&self, id: &str, spec: Option<&Spec>, graph: Option<&str>, shape: &Rc<Shape>) -> AnyElement {
        let look = &shape.look;
        let title = spec.and_then(|spec| spec.title.as_ref()).map(|title| title.text().to_string()).or_else(|| graph.map(str::to_string)).unwrap_or_default();
        let name = if title.is_empty() { "Chart".to_string() } else { format!("Chart: {title}") };
        let drawn = match self.charts.get(id) {
            Some(Ok(chart)) => {
                let tall = if chart.scatter { look.length(token::SPACE_12) * 5. } else { look.length(token::SPACE_12) * 4.5 };
                div().w_full().h(tall).child(GraphPlot::new(SharedString::from(format!("blocks-plot:{id}")), chart.clone(), Inks::of(look)).still(self.selected.is_some())).into_any_element()
            }
            Some(Err(why)) => div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(why.clone())).into_any_element(),
            None => div().w_full().h(look.length(token::SPACE_12) * 4.5).rounded(shape.corner()).bg(look.color(token::FG_DEFAULT).opacity(0.05)).into_any_element(),
        };
        labelled(
            div()
                .id(SharedString::from(format!("blocks-chart:{id}")))
                .w_full()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .children((!title.is_empty()).then(|| div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(title.clone()))))
                .child(drawn),
            Role::Image,
            name,
        )
        .into_any_element()
    }
}
