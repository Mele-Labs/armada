//! A tick on a Job's page: an `<armada-tick>` the kit draws as a checkbox. His press saves the page as his own revision, its
//! source as it was with `checked` set or cleared on that one tag (`editing::ticked`), through `save_artifact_edit`, and
//! **sends the Job nothing**: the Job reads the ticks from the page. Saves go one at a time, the ticks that came while one was
//! under way saved together after it, the last word on a box standing, so no tick is lost and none is saved on a revision
//! that has moved. A save Fleet refuses goes back to the kit, which puts the box as it was and says why where its label is.

use gpui::{Context, Entity, Window};
use ipc::{PageToHost, SaveArtifactEdit, SessionId};

use super::page_tab::PageTab;
use super::JobView;
use crate::web::{editing, kit};

/// The body of `save_artifact_edit` for `ticks` set on revision `revision` of the page `source`, and the page it sends. `None`
/// where every box already stands as he left it. Refused, in words for him, where the page holds no such tick.
fn saved(job: &str, artifact: &str, revision: u32, source: &str, ticks: &[(String, bool)]) -> Result<Option<(String, String)>, String> {
    let mut html = source.to_string();
    for (tick, checked) in ticks {
        html = editing::ticked(&html, tick, *checked)?;
    }
    if html == source {
        return Ok(None);
    }
    let body = ipc::encode(&SaveArtifactEdit { session_id: SessionId::carried(job.to_string()), artifact: artifact.to_string(), revision, text: html.clone() }).map_err(|why| format!("{why:?}"))?;
    Ok(Some((body, html)))
}

impl JobView {
    /// He ticked or cleared box `tick` on a page: it waits for its turn to be saved.
    pub(super) fn page_tick(&mut self, tab: Entity<PageTab>, tick: String, checked: bool, window: &mut Window, cx: &mut Context<Self>) {
        if tab.update(cx, |tab, _| tab.tick_waits(tick, checked)) {
            self.page_ticks_next(tab, window, cx);
        }
    }

    /// The ticks that wait, read against the page's newest source. With none left, the page may take a newer revision again.
    fn page_ticks_next(&mut self, tab: Entity<PageTab>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ticks) = tab.update(cx, |tab, _| tab.tick_batch()) else {
            let job = tab.read(cx).job().clone();
            self.sync_page_tabs(&job, window, cx);
            return;
        };
        let (job, page, revision) = {
            let held = tab.read(cx);
            (held.job().clone(), held.page().to_string(), held.tick_revision())
        };
        if self.fleet.is_none() {
            let his = self.row_tabs.get(&job).and_then(|tabs| tabs.mock_kept.get(&page)).map(|kept| kept.his.clone()).unwrap_or_default();
            match crate::data_source::get().tick_source(&page, &his) {
                Ok(source) => self.page_ticks_send(tab, ticks, revision, source, window, cx),
                Err(why) => self.page_ticks_refused(tab, &ticks, String::new(), why, window, cx),
            }
            return;
        }
        let path = format!("/sessions/artifacts/page/source?session_id={}&artifact={}&revision={revision}", super::wire::encoded(&job), super::wire::encoded(&page));
        self.get(
            path,
            window,
            cx,
            Box::new(move |this, answer, window, cx| match answer.and_then(|bytes| String::from_utf8(bytes).map_err(|_| "Fleet's page is not text".to_string())) {
                Ok(source) => this.page_ticks_send(tab, ticks, revision, source, window, cx),
                Err(why) => this.page_ticks_refused(tab, &ticks, String::new(), why, window, cx),
            }),
        );
    }

    /// His ticks go into the markup off the main thread, and the page is sent.
    fn page_ticks_send(&mut self, tab: Entity<PageTab>, ticks: Vec<(String, bool)>, revision: u32, source: String, window: &mut Window, cx: &mut Context<Self>) {
        let (job, page) = {
            let held = tab.read(cx);
            (held.job().to_string(), held.page().to_string())
        };
        let made = {
            let ticks = ticks.clone();
            cx.background_executor().spawn(async move { saved(&job, &page, revision, &source, &ticks) })
        };
        cx.spawn_in(window, async move |this, cx| {
            let made = made.await;
            let _ = this.update_in(cx, |this, window, cx| match made {
                Ok(Some((body, html))) => this.page_ticks_post(tab, ticks, body, html, window, cx),
                Ok(None) => this.page_ticks_next(tab, window, cx),
                Err(why) => this.page_ticks_refused(tab, &ticks, String::new(), why, window, cx),
            });
        })
        .detach();
    }

    fn page_ticks_post(&mut self, tab: Entity<PageTab>, ticks: Vec<(String, bool)>, body: String, html: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.fleet.is_none() {
            let (job, page) = {
                let held = tab.read(cx);
                (held.job().clone(), held.page().to_string())
            };
            self.edited_here(&job, &page);
            self.row_tabs.entry(job).or_default().mock_kept.entry(page).or_default().his.push(html);
            self.page_ticks_next(tab, window, cx);
            return;
        }
        self.post(
            "/sessions/artifacts/edit".to_string(),
            Ok(body),
            window,
            cx,
            Box::new(move |this, answer, window, cx| match answer {
                Ok(bytes) => {
                    if let Some(newest) = ipc::decode::<ipc::JobArtifact>("artifact", &bytes).ok().and_then(|kept| kept.revisions.last().map(|last| last.number)) {
                        tab.update(cx, |tab, _| tab.ticked_at(newest));
                    }
                    this.page_ticks_next(tab, window, cx);
                }
                Err(why) => {
                    let code = this.refused_code.clone().unwrap_or_default();
                    this.page_ticks_refused(tab, &ticks, code, why, window, cx);
                }
            }),
        );
    }

    /// Fleet did not keep these ticks: the kit puts each box as it was and says why on it. The next ticks to wait go on.
    fn page_ticks_refused(&mut self, tab: Entity<PageTab>, ticks: &[(String, bool)], code: String, why: String, window: &mut Window, cx: &mut Context<Self>) {
        let (page, revision) = {
            let held = tab.read(cx);
            (held.page().to_string(), held.tick_revision())
        };
        for (tick, checked) in ticks {
            let posted = PageToHost::Tick { artifact: page.clone(), revision, tick: tick.clone(), checked: *checked };
            let reply = kit::refused(&posted, code.clone(), why.clone());
            tab.update(cx, |tab, cx| tab.answer(&reply, cx));
        }
        self.page_ticks_next(tab, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = include_str!("../../fixtures/page-ticks-source.html");

    fn ticks(ticks: &[(&str, bool)]) -> Vec<(String, bool)> {
        ticks.iter().map(|(id, checked)| (id.to_string(), *checked)).collect()
    }

    #[test]
    fn ticks_save_the_pages_own_markup_with_checked_set_or_cleared_on_their_tags_and_nothing_else() {
        let (body, html) = saved("job-1", "keep", 1, PAGE, &ticks(&[("keep-memcached", true), ("keep-redis", false)])).expect("fits").expect("a change");
        assert_eq!(html, PAGE.replacen(" checked>", ">", 1).replacen("label=\"Keep Memcached\">", "label=\"Keep Memcached\" checked>", 1));
        let edit = ipc::decode::<SaveArtifactEdit>("SaveArtifactEdit", body.as_bytes()).expect("a save");
        assert_eq!((edit.session_id.as_str(), edit.artifact.as_str(), edit.revision, edit.text), ("job-1", "keep", 1, html));
    }

    #[test]
    fn boxes_already_as_he_left_them_save_nothing_and_a_box_the_page_lacks_is_refused() {
        assert_eq!(saved("job-1", "keep", 1, PAGE, &ticks(&[("keep-redis", true), ("keep-memcached", false)])), Ok(None));
        assert!(saved("job-1", "keep", 1, PAGE, &ticks(&[("keep-etcd", true)])).unwrap_err().contains("keep-etcd"));
    }
}
