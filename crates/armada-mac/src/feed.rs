//! The playground's fake live data, pushed the way Fleet's events reach Classic: a background task sends events
//! down a channel at a steady rate with a burst now and then, and one model entity folds whatever is waiting as one
//! batch and notifies once. A card observes the model and never asks it for anything.

use std::time::Duration;

use gpui::{BackgroundExecutor, Context, Task};
use smol::channel::Sender;

use crate::prefs;

/// The steps the fake build goes through, by word id.
pub const STEPS: [&str; 4] = ["feed.compiling", "feed.testing", "feed.linking", "feed.checking"];

/// One pushed event: its number in the stream, and the step it says the build is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub seq: u64,
    pub step: usize,
}

/// What the stream has said so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stream {
    /// The number of the last event folded in.
    pub last: u64,
    /// Events that came out of order, or after a missing one.
    pub gaps: u64,
    pub step: usize,
}

impl Stream {
    /// Each event of `batch` folded in, in order. One whose number is not the next counts as a gap.
    pub fn apply(&mut self, batch: impl IntoIterator<Item = Event>) {
        for event in batch {
            if Some(event.seq) != self.last.checked_add(1) {
                self.gaps += 1;
            }
            self.last = event.seq;
            self.step = event.step;
        }
    }
}

pub struct Feed {
    pub stream: Stream,
    _source: Task<()>,
    _drain: Task<()>,
}

impl Feed {
    pub fn new(cx: &mut Context<Self>) -> Feed {
        let (send, receive) = smol::channel::unbounded();
        let executor = cx.background_executor().clone();
        let source = cx.background_executor().spawn(push(send, executor));
        let drain = cx.spawn(async move |this, cx| {
            while let Ok(first) = receive.recv().await {
                let mut batch = vec![first];
                while let Ok(more) = receive.try_recv() {
                    batch.push(more);
                }
                let folded = this.update(cx, |feed, cx| {
                    feed.stream.apply(batch);
                    cx.notify();
                });
                if folded.is_err() {
                    return;
                }
            }
        });
        Feed { stream: Stream::default(), _source: source, _drain: drain }
    }
}

/// One event each `every_ms`, and after each `burst_after` of those, `burst` events spread over `burst_ms`, until
/// the model is gone.
async fn push(send: Sender<Event>, executor: BackgroundExecutor) {
    let prefs = &prefs::get().feed;
    let every = Duration::from_millis(prefs.every_ms);
    let burst_gap = Duration::from_millis(prefs.burst_ms) / prefs.burst.max(1);
    let mut seq: u64 = 0;
    for tick in 1u64.. {
        let (wait, count) = if tick % prefs.burst_after.max(1) == 0 { (burst_gap, prefs.burst) } else { (every, 1) };
        for _ in 0..count {
            executor.timer(wait).await;
            seq += 1;
            let step = (seq / prefs.per_step.max(1)) as usize % STEPS.len();
            if send.send(Event { seq, step }).await.is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feed_a_burst_is_applied_in_order_and_a_missing_event_is_a_gap() {
        let mut stream = Stream::default();
        stream.apply((1..=20).map(|seq| Event { seq, step: seq as usize % STEPS.len() }));
        assert_eq!(stream, Stream { last: 20, gaps: 0, step: 0 });
        stream.apply([Event { seq: 21, step: 1 }, Event { seq: 23, step: 2 }, Event { seq: 22, step: 3 }]);
        assert_eq!(stream.last, 22);
        assert_eq!(stream.gaps, 2, "23 skipped one, and 22 came after it");
        assert_eq!(stream.step, 3, "the last event's step stands");
    }
}
