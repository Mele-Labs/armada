//! What the open Job's head and message box ask of Fleet, and how the answer comes back to the view.
//!
//! Every act is asked off the main thread; `done` runs on it with Fleet's answer, so a view puts
//! right what it drew first (`optimistic`) with the reason Fleet gave. With no Fleet, as on mock
//! data, the act is answered at once, as a Fleet that took it would.

use gpui::{Context, SharedString, Window};

use super::JobView;
use crate::refusal::Failed;

pub(super) type Answer = Result<Vec<u8>, String>;

/// What `done` runs.
pub(super) type Done = Box<dyn FnOnce(&mut JobView, Answer, &mut Window, &mut Context<JobView>)>;

/// A path segment or a query value, percent-encoded (`encodeURIComponent`).
pub(crate) fn encoded(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Fleet's own reason for a refusal, as a sentence the person reads.
pub(super) fn reason(status: u16, bytes: &[u8]) -> String {
    refusal(status, bytes).0
}

/// Fleet's reason for a refusal, with its code where the body carries one.
pub(super) fn refusal(status: u16, bytes: &[u8]) -> (String, Option<String>) {
    ipc::decode::<ipc::WireError>("WireError", bytes).map_or_else(|_| (format!("Fleet answered {status}"), None), |error| (error.message, Some(error.code)))
}

#[derive(Clone, Copy)]
enum Verb {
    Get,
    Post,
    PostBare,
}

impl JobView {
    pub(super) fn port(&self, cx: &gpui::App) -> Option<u16> {
        self.fleet.as_ref().and_then(|fleet| fleet.read(cx).held().port())
    }

    /// Raise why an act did not take, from inside the `done` or `failed` that answers it: the failure toast under
    /// `what` where Fleet refused the call, else `why` alone, as before.
    pub(super) fn tell_failed(&mut self, what: impl Into<String>, why: impl Into<SharedString>, cx: &mut Context<Self>) {
        let (what, why) = (what.into(), why.into());
        match self.refused.take() {
            Some(refusal) => cx.defer(move |cx| crate::toasts::tell_refused(what, refusal, cx)),
            None => cx.defer(move |cx| crate::toasts::tell(why, cx)),
        }
    }

    /// POST a body to `path`.
    pub(super) fn post(&mut self, path: String, body: Result<String, ipc::Unencodable>, window: &mut Window, cx: &mut Context<Self>, done: Done) {
        match body {
            Ok(body) => self.ask(Verb::Post, path, Some(body), window, cx, done),
            Err(why) => {
                let said = format!("{why:?}");
                done(self, Err(said), window, cx);
            }
        }
    }

    /// POST with no body, as a route that takes none is asked.
    pub(super) fn post_bare(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>, done: Done) {
        self.ask(Verb::PostBare, path, None, window, cx, done);
    }

    pub(super) fn get(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>, done: Done) {
        self.ask(Verb::Get, path, None, window, cx, done);
    }

    fn ask(&mut self, verb: Verb, path: String, body: Option<String>, window: &mut Window, cx: &mut Context<Self>, done: Done) {
        self.refused_code = None;
        // An act on a Job on another Mac that Fleet does not carry there never leaves: it is answered here with the
        // same sentence every control on that Job wears.
        if !matches!(verb, Verb::Get) {
            if let Some(why) = self.off_shown_to(&path, cx) {
                done(self, Err(why.to_string()), window, cx);
                return;
            }
        }
        if self.fleet.is_none() {
            #[cfg(test)]
            self.mock_posted.push((path.clone(), body.clone().unwrap_or_default()));
            #[cfg(test)]
            if let Some((_, why)) = self.mock_refusing.iter().find(|(needle, _)| body.as_deref().is_some_and(|body| body.contains(needle.as_str()))) {
                let why = why.clone();
                done(self, Err(why), window, cx);
                return;
            }
            if let (Some(id), Some(body)) = (self.shown.clone(), body.as_deref()) {
                self.mock_keep(&id, &path, body, cx);
            }
            done(self, Ok(Vec::new()), window, cx);
            return;
        }
        let Some(port) = self.port(cx) else {
            done(self, Err("Fleet is not connected".into()), window, cx);
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let (method, sent) = match verb {
                        Verb::Get => ("GET", None),
                        Verb::Post => ("POST", Some(body.as_deref().map_or(0, str::len))),
                        Verb::PostBare => ("POST", None),
                    };
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| Failed::Unanswered(why.to_string()))?;
                    let (status, bytes) = runtime
                        .block_on(async {
                            match verb {
                                Verb::Get => crate::transport::get(port, &path).await,
                                Verb::Post => crate::transport::post(port, &path, body.unwrap_or_default()).await,
                                Verb::PostBare => crate::transport::post_bare(port, &path).await,
                            }
                        })
                        .map_err(Failed::Unanswered)?;
                    crate::refusal::answered(method, &path, sent, status, bytes).map_err(Failed::Refused)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let answer = answer.map_err(|failed| {
                    let why = failed.to_string();
                    if let Failed::Refused(refusal) = failed {
                        this.refused_code = refusal.code.clone();
                        this.refused = Some(refusal);
                    }
                    why
                });
                done(this, answer, window, cx);
                this.refused = None;
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_value_is_percent_encoded_as_electron_encodes_it() {
        assert_eq!(encoded("a query/with slashes"), "a%20query%2Fwith%20slashes");
        assert_eq!(encoded("sess-comp_1.rs"), "sess-comp_1.rs");
    }

    #[test]
    fn a_lead_picture_reads_as_the_ipc_type_and_anything_else_is_none() {
        let read = |bytes: &[u8]| ipc::decode::<ipc::LeadPicture>("LeadPicture", bytes).ok();
        assert_eq!(read(br#"{"kind":"sketch","title":"Flow"}"#), Some(ipc::LeadPicture::Sketch { title: "Flow".into() }));
        assert_eq!(read(br#"{"kind":"image","path":"/repo/shot.png"}"#), Some(ipc::LeadPicture::Image { path: "/repo/shot.png".into() }));
        assert_eq!(read(br#"{"kind":"video","path":"/repo/a.mov"}"#), None);
        assert_eq!(read(b"not json"), None);
    }
}
