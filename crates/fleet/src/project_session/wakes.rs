//! What Fleet wakes a project's first mate for by the clock, so it never polls, loops or sleeps: a reminder it set, its
//! retro at the end of each day, and, past its daily token cap, the one word that it has stopped. One tick calls
//! [`Fleet::first_mate_reminders_due`].
//!
//! **Each wake is kept once it was heard**: a first mate that is not running, or is paused, is woken when it is. Past its
//! cap a first mate is not woken at all, and its reminders wait for the next day. The cap is read once a tick and held in
//! memory (`Seat::capped`) with the instant it was first read past, so the ledger, which runs on every row, asks no store
//! of the sum.

use std::sync::Arc;
use std::time::Duration;

use crate::clock::{day_began, local_offset_secs, reading_at, rfc3339_utc};
use crate::daemon::Fleet;

use super::channel::running_in;
use super::reminders::{clock_of, next_daily};

/// How often the tick reads the clock's wakes and the cap. A cap crossed is seen this late.
pub const EVERY: Duration = Duration::from_secs(30);

/// The mark of the retro Fleet woke a first mate for, and of the word that it is past its cap.
const RETRO: &str = "retro";
const CAP_TOLD: &str = "cap_told";

/// The local hour its retro is asked for, and after.
const RETRO_HOUR: i64 = 18;

/// What the first mate is woken with for its retro.
const RETRO_WORDS: &str = "Time for today's retro. Read your record with list_first_mate_acts since this morning, \
    and if that act is absent, read your own thread. Write what you did, what he undid and what you would change, as a page \
    under .armada/documents/ in your folder. Keep it to a screen.";

/// The local date as the marks keep it: `2026-12-02`.
fn day_of(reading: &crate::clock::LocalReading) -> String {
    format!("{:04}-{:02}-{:02}", reading.year, reading.month, reading.day)
}

impl Fleet {
    /// Once a tick: the cap read, then each due reminder and today's retro told to the first mate that runs.
    pub async fn first_mate_reminders_due(self: &Arc<Self>) {
        let Some(now) = self.now().epoch_millis() else { return };
        let on = self.first_mates_on().await;
        // One question of the machine's time zone a call, and none where no first mate is on.
        let offset = match on.is_empty() {
            true => 0,
            false => local_offset_secs(now).await,
        };
        self.first_mate_caps_read(&on, now, offset).await;
        self.first_mate_reminders_told(now).await;
        self.first_mate_retros_told(&on, now, offset).await;
    }

    /// Whether `project`'s first mate is past today's cap as the last tick read it. **Never reads the store.**
    pub fn first_mate_past_cap(&self, project: &str) -> bool {
        self.project_session_seat().capped.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(project)
    }

    /// Since when `project`'s first mate is past today's cap, RFC 3339, as the ticks read it. **Never reads the store.**
    pub(super) fn first_mate_past_cap_since(&self, project: &str) -> Option<String> {
        self.project_session_seat().capped.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(project).cloned()
    }

    /// The session of `project`'s first mate to wake now: running, and not past its cap.
    pub(super) async fn first_mate_to_wake(&self, project: &str) -> Option<String> {
        if self.first_mate_past_cap(project) {
            return None;
        }
        running_in(&*self.store().lock().await, project).ok().flatten()
    }

    /// Each reminder whose time is now or past, told to the first mate of its project with its words. A once reminder is
    /// dropped when it was told and a daily one moves to its next time. **One that was not told stays due.**
    async fn first_mate_reminders_told(self: &Arc<Self>, now: i64) {
        let due = self.store().lock().await.first_mate_reminders_due(&rfc3339_utc(now)).unwrap_or_default();
        for reminder in due {
            let Some(mate) = self.first_mate_to_wake(&reminder.project).await else { continue };
            if !matches!(self.told_the_first_mate(&mate, &format!("Reminder you set: {}", reminder.words)).await, Ok(true)) {
                continue;
            }
            let kept = match reminder.at_time.as_deref().and_then(clock_of).filter(|_| reminder.daily) {
                Some((hour, minute)) => {
                    let next = rfc3339_utc(next_daily(now, hour, minute).await);
                    self.store().lock().await.move_first_mate_reminder(&reminder.id, &next).map(drop)
                }
                None => self.store().lock().await.drop_first_mate_reminder(&reminder.project, &reminder.id).map(drop),
            };
            if let Err(why) = kept {
                self.warned("a first mate's reminder was not moved on", format!("{}: {why:?}", reminder.project));
            }
        }
    }

    /// From [`RETRO_HOUR`] local on, the retro asked of each first mate that runs and has not been asked today.
    async fn first_mate_retros_told(self: &Arc<Self>, on: &[String], now: i64, offset: i64) {
        let reading = reading_at(now, offset);
        if reading.hour < RETRO_HOUR {
            return;
        }
        let day = day_of(&reading);
        for project in on {
            if self.store().lock().await.first_mate_day_marked(project, RETRO).ok().flatten().as_deref() == Some(day.as_str()) {
                continue;
            }
            let Some(mate) = self.first_mate_to_wake(project).await else { continue };
            if matches!(self.told_the_first_mate(&mate, RETRO_WORDS).await, Ok(true)) {
                let _ = self.store().lock().await.mark_first_mate_day(project, RETRO, &day);
            }
        }
    }

    /// Each first mate's spend since local midnight read against its contract's cap. **A project that crossed it, or
    /// came back under it, has its Jobs' rows drawn again**, since which asks wait on the first mate moved. The first time a
    /// day it is past, it is told once, and his thread says so.
    async fn first_mate_caps_read(self: &Arc<Self>, on: &[String], now: i64, offset: i64) {
        let since = rfc3339_utc(day_began(now, offset));
        let day = day_of(&reading_at(now, offset));
        let mut crossed = Vec::new();
        for project in on {
            let cap = self.first_mate_of(project).await.ok().and_then(|contract| contract.daily_tokens);
            let spent = match cap {
                Some(_) => self.store().lock().await.first_mate_tokens_since(project, &since).unwrap_or(0),
                None => 0,
            };
            let past = cap.is_some_and(|cap| spent >= cap);
            let was = {
                let mut capped = self.project_session_seat().capped.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                match past {
                    true => match capped.entry(project.clone()) {
                        std::collections::hash_map::Entry::Occupied(_) => true,
                        std::collections::hash_map::Entry::Vacant(first) => {
                            first.insert(rfc3339_utc(now));
                            false
                        }
                    },
                    false => capped.remove(project).is_some(),
                }
            };
            if past != was {
                crossed.push(project.clone());
            }
            let Some(cap) = cap.filter(|_| past) else { continue };
            if self.store().lock().await.first_mate_day_marked(project, CAP_TOLD).ok().flatten().as_deref() == Some(day.as_str()) {
                continue;
            }
            let running = running_in(&*self.store().lock().await, project).ok().flatten();
            let Some(mate) = running else { continue };
            let said = format!(
                "You are past his daily cap of {cap} tokens. His Jobs' asks go to him directly until midnight. Stop acting and wait for his words."
            );
            if matches!(self.told_the_first_mate(&mate, &said).await, Ok(true)) {
                let _ = self.store().lock().await.mark_first_mate_day(project, CAP_TOLD, &day);
                self.fleet_note(&mate, format!("Past the daily cap of {cap} tokens. Jobs' asks come to you directly until midnight.")).await;
            }
        }
        self.project_session_seat().capped.lock().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|project, _| on.contains(project));
        for project in crossed {
            let jobs = self.store().lock().await.live_hostings_of_project(&project).unwrap_or_default();
            for job in jobs {
                let _ = self.published_hosted(&job.session_id).await;
            }
        }
    }
}
