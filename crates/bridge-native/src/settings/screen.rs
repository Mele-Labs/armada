//! The app with Settings over it. It stands in front of the title bar's sink: Settings from the bar's menu and
//! ⌘, open it on the project of the Job on screen, or every project where none is, and the project switcher's
//! Settings opens it on that project's first page.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyView, App, Context, Entity, FocusHandle, Window};

use super::overlay::SettingsOverlay;
use super::wire::Wire;
use crate::fleet::FleetConnection;
use crate::titlebar::{self, Asked, AskedSink};

pub struct SettingsScreen {
    under: AnyView,
    pub overlay: Entity<SettingsOverlay>,
    /// Holds the keys anywhere in the app or in Settings, so a walk's keys go where a person's would.
    pub within: FocusHandle,
}

impl SettingsScreen {
    pub fn live(under: AnyView, fleet: &Entity<FleetConnection>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new(under, Wire::Live(fleet.clone()), window, cx)
    }

    /// Over mock data, for a walk: the mock Fleet answers every read and save.
    pub fn mock(under: AnyView, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new(under, Wire::Mock(Box::new(super::mock::MockFleet::new())), window, cx)
    }

    /// For the walk of a refused save: the mock refuses this word as Fleet refuses one outside its set.
    pub fn refusing(&mut self, word: &str, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.refuses.push(word.to_string());
            }
        });
    }

    /// For the walk of choosing what to take from Armada: the copy of `feature` is what it began from, less what Armada changed.
    pub fn copied_from_base(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.copied_from_base();
            }
        });
    }

    /// For the walk of adding a lane: Fleet already holds a drafted lane for sample-web.
    pub fn with_drafted_lane(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.drafted_lane();
            }
        });
    }

    /// For the walk of deleting a project: Storefront holds four tasks, and Pricing is a copy of another Mac's.
    pub fn with_deletable_projects(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.deletable_projects();
            }
        });
    }

    /// For the walk of the review tools a rule runs: work-api, and its rule.
    pub fn with_review_rule(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.review_rule_project();
            }
        });
    }

    /// For the walk of the review checks: work-api, its four checks and its rule.
    pub fn with_review_checks(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.review_checks_project();
            }
        });
    }

    /// For the walk of the judges a rule runs: work-api, three judge types and the rule for System design.
    pub fn with_judge_rules(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.judge_rules_project();
            }
        });
    }

    /// For the walk of merging two projects of one name: this Mac's Pricing, and mac-air's copy of it.
    pub fn with_mergeable_projects(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.mergeable_projects();
            }
        });
    }

    /// For the walk of a workflow off in every repository Storefront keeps: sample-api has bug off from the start.
    pub fn with_api_bug_off(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.off_in_repository("sample-api", "bug");
            }
        });
    }

    /// For the walk of the sign-in app's press: Fleet takes a few seconds to answer it, so the press is drawn busy.
    pub fn registration_takes_a_while(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.sign_in_app.wait = Some(std::time::Duration::from_secs(30));
            }
        });
    }

    /// For the walks of the Account page: the sign-in app is registered, so a login can be added.
    pub fn sign_in_app_registered(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.sign_in_app_registered();
            }
        });
    }

    /// For the walk of a sign-in that ended: its code ran out.
    pub fn sign_in_ended(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.accounts.ended();
            }
        });
    }

    /// For the walk of a Mac nothing is set up on.
    pub fn fresh_mac(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.gateway = super::gateway::MockGateway::fresh();
            }
        });
    }

    /// For the walk of a claim from the other Mac that arrives with the page open.
    pub fn claim_later(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.gateway = super::gateway::MockGateway::claim_later();
            }
        });
    }

    /// For the walk of the Macs found on this network and on his account.
    pub fn nearby_macs(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.gateway = super::gateway::MockGateway::nearby();
            }
        });
    }

    /// For the walk of Macs on other builds: one older, one newer.
    pub fn builds_differ(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.gateway = super::gateway::MockGateway::builds_differ();
            }
        });
    }

    /// For the walk of names and an address too long for their cards.
    pub fn long_names(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.gateway = super::gateway::MockGateway::long_names();
            }
        });
    }

    /// For the walk of a Mac Tailscale Funnel does not serve.
    pub fn without_funnel(&mut self, cx: &mut Context<Self>) {
        self.overlay.update(cx, |overlay, _| {
            if let Wire::Mock(mock) = &mut overlay.wire {
                mock.gateway = super::gateway::MockGateway::without_funnel();
            }
        });
    }

    fn new(under: AnyView, wire: Wire, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let overlay = cx.new(|cx| SettingsOverlay::new(wire, window, cx));
        cx.set_global(super::catalogue::Here(overlay.downgrade()));
        let handle = window.window_handle();
        let me = overlay.downgrade();
        let told = me.clone();
        crate::screens::on_job_shown(
            move |job, _, cx| {
                if let Some(me) = told.upgrade() {
                    me.update(cx, |this, _| this.job_shown = job);
                }
            },
            cx,
        );
        let behind = cx.try_global::<AskedSink>().cloned();
        cx.set_global(AskedSink(Rc::new(move |asked: &Asked, cx: &mut App| {
            if let Asked::SettingsAt(at) = asked {
                let (me, at) = (me.clone(), at.clone());
                cx.defer(move |cx| {
                    let Some(me) = me.upgrade() else { return };
                    let _ = handle.update(cx, move |_, window, cx| me.update(cx, |this, cx| this.go_to(at, window, cx)));
                });
                return;
            }
            // Kit's links: Settings on that page, for every project. The title bar's Account row is Settings on Account.
            let page = match asked {
                Asked::SettingsPage(page) => Some(*page),
                Asked::Account => Some(super::entries::ACCOUNT),
                _ => None,
            };
            if let Some(page) = page {
                let me = me.clone();
                cx.defer(move |cx| {
                    let Some(me) = me.upgrade() else { return };
                    let _ = handle.update(cx, move |_, window, cx| {
                        me.update(cx, |this, cx| {
                            this.show(None, false, window, cx);
                            if let Some(entry) = super::entries::entry(page) {
                                this.pick(entry.id, cx);
                            }
                        })
                    });
                });
                return;
            }
            let project = match asked {
                Asked::Settings => Some(None),
                Asked::RepositorySettings(_) => None,
                Asked::ProjectSettings(at) => Some(Some(*at)),
                _ => {
                    if let Some(behind) = &behind {
                        (behind.0)(asked, cx);
                    }
                    return;
                }
            };
            // The bar asks from inside its own update, so its projects are read once it is done.
            let me = me.clone();
            cx.defer(move |cx| {
                let Some(me) = me.upgrade() else { return };
                let scope = match project {
                    None => None,
                    // ⌘, and the bar's menu: the project the Job on screen was started for.
                    Some(None) => {
                        let this = me.read(cx);
                        this.job_shown.as_deref().and_then(|job| this.wire.project_of_job(job, cx))
                    }
                    Some(Some(at)) => match titlebar::live(cx).and_then(|bar| bar.read(cx).face.project_at(at).map(|one| (one.id.to_string(), one.name.to_string()))) {
                        Some(project) => Some(project),
                        None => return,
                    },
                };
                let values = matches!(project, Some(Some(_)));
                let _ = handle.update(cx, move |_, window, cx| me.update(cx, |this, cx| this.show(scope, values, window, cx)));
            });
        })));
        SettingsScreen { under, overlay, within: cx.focus_handle() }
    }
}

impl Render for SettingsScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.within).relative().size_full().child(self.under.clone()).child(div().absolute().top_0().left_0().child(self.overlay.clone()))
    }
}

impl Render for SettingsOverlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_overlay(window, cx)
    }
}
