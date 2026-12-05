//! What a tool-call row opens, as a tab of the right column's top pane: the Check run a call started. The tab draws
//! the body its panel draws, from an entity of its own, so a press on the same row brings the open tab forward and
//! opens no second one. The file a Read, Edit or Write named opens in the file viewer (`file_view`).

use gpui::{div, prelude::*, Context, SharedString, Task, WeakEntity, Window};
use ipc::CheckOutput;

use super::panes::CheckTab;
use super::view_tabs::ViewTab;
use super::JobView;
use crate::look::{token, ActiveLook};

/// A running Check's log is read again this often, as the panel does.
const EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// The id of the tab holding Check run `run`.
fn check_id(run: u64) -> String {
    format!("call-check:{run}")
}

/// Check run `run` of the Check `name` in a Job: its runs, and the run's log, read again while it runs.
struct CheckTabView {
    job: SharedString,
    name: String,
    run: u64,
    tab: CheckTab,
    output: Option<Result<CheckOutput, String>>,
    view: WeakEntity<JobView>,
    _poll: Option<Task<()>>,
}

impl CheckTabView {
    fn new(job: SharedString, name: String, run: u64, view: WeakEntity<JobView>, port: Option<u16>, cx: &mut Context<Self>) -> Self {
        let mut tab = CheckTabView { job, name, run, tab: CheckTab::Runs, output: None, view, _poll: None };
        let Some(port) = port else {
            tab.output = crate::mock::check_output(run).map(Ok);
            return tab;
        };
        let path = format!("/sessions/checks/{run}/output");
        tab._poll = Some(cx.spawn(async move |this, cx| loop {
            let path = path.clone();
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    let (status, bytes) = runtime.block_on(crate::transport::get(port, &path))?;
                    if !(200..300).contains(&status) {
                        return Err(super::wire::reason(status, &bytes));
                    }
                    ipc::decode::<CheckOutput>("CheckOutput", &bytes).map_err(|why| why.to_string())
                })
                .await;
            let running = this.update(cx, |this, cx| {
                this.output = Some(answer);
                cx.notify();
                this.running(cx)
            });
            if !running.unwrap_or(false) {
                return;
            }
            cx.background_executor().timer(EVERY).await;
        }));
        tab
    }

    /// Whether Fleet still has this run running.
    fn running(&self, cx: &gpui::App) -> bool {
        let Some(view) = self.view.upgrade() else { return false };
        view.read(cx).check_rows(&self.job, cx).iter().any(|row| matches!(row, ipc::SessionRow::Check { run, state: ipc::SessionCheckState::Running, .. } if *run == self.run))
    }
}

impl Render for CheckTabView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let look = &look;
        let rows = self.view.upgrade().map(|view| view.read(cx).check_rows(&self.job, cx)).unwrap_or_default();
        div()
            .size_full()
            .flex()
            .flex_col()
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .text_color(look.color(token::FG_DEFAULT))
            .child(JobView::check_body(&self.name, self.run, self.tab, self.output.as_ref(), &JobView::runs_of(rows, &self.name), look, |which| {
                cx.listener(move |this, _, _, cx| {
                    this.tab = which;
                    cx.notify();
                })
            }))
    }
}

impl JobView {
    /// The Check run a call started, in a tab of the top pane; one already open comes forward.
    pub(super) fn open_check_tab(&mut self, name: String, run: u64, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let id = check_id(run);
        if self.front_view_tab(&job, &id, cx) {
            return;
        }
        let port = self.port(cx);
        let title = SharedString::from(format!("Check {name}"));
        let me = cx.entity().downgrade();
        let view = cx.new(|cx| CheckTabView::new(job.clone(), name, run, me, port, cx));
        self.open_view_tab(&job, ViewTab { id, title, glyph: "shield-check", view: view.into(), menu: Vec::new(), closing: None, closed: None, renamed: None }, true, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_run_keeps_one_tab_by_its_own_id() {
        assert_eq!(check_id(7), "call-check:7");
    }
}
