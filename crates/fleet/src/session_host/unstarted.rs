//! The lines Fleet wrote to a Job's process whose turn it has not heard begin, kept so a process
//! gone before it took them is replaced and they are sent again.
//!
//! **A line the process folds into a turn already running starts no turn of its own**, so it is
//! never counted off by a start. Kept as it was, every notice told mid-turn stayed here all day, and
//! the next replacement was sent the whole backlog as new (armada-c9od). A line written before the
//! last turn began was read by then, folded in or as a turn of its own, so **the next start drops
//! it**: what is kept is at most the lines of the last turn and those written since.

#[derive(Default)]
pub struct Unstarted {
    lines: Vec<String>,
    /// How many of `lines` were written before the last turn began.
    before_last_start: usize,
}

impl Unstarted {
    pub fn push(&mut self, line: String) {
        self.lines.push(line);
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &String> {
        self.lines.iter()
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.before_last_start = 0;
    }

    /// Every line kept, for a replacement, leaving none.
    pub fn take(&mut self) -> Vec<String> {
        self.before_last_start = 0;
        std::mem::take(&mut self.lines)
    }

    /// A turn began: the lines written before the one before it are dropped, read by now.
    pub fn turn_began(&mut self) {
        let read = self.before_last_start.min(self.lines.len());
        self.lines.drain(..read);
        self.before_last_start = 0;
    }

    /// Codex starts one turn per prompted line and never folds in the rest of the queue.
    pub fn consume_one(&mut self) {
        if !self.lines.is_empty() {
            self.lines.remove(0);
        }
    }

    /// The turn that began was one of Fleet's lines: it is counted off, and what is left was written
    /// before this turn began.
    pub fn began_with_a_line(&mut self, counted: bool) {
        if counted && !self.lines.is_empty() {
            self.lines.remove(0);
        }
        self.before_last_start = self.lines.len();
    }
}

#[cfg(test)]
mod tests {
    use super::Unstarted;

    fn kept(of: &[&str]) -> Unstarted {
        let mut unstarted = Unstarted::default();
        for line in of {
            unstarted.push((*line).to_string());
        }
        unstarted
    }

    #[test]
    fn lines_folded_into_a_turn_are_dropped_by_the_start_after_it() {
        let mut unstarted = kept(&["fix the login"]);
        unstarted.turn_began();
        unstarted.began_with_a_line(true);
        // Told mid-turn and folded in: no start counts them off.
        unstarted.push("auto-merge on".into());
        unstarted.push("merged".into());
        unstarted.turn_began();
        unstarted.began_with_a_line(false);
        unstarted.push("check bay passed".into());
        unstarted.turn_began();
        unstarted.began_with_a_line(false);

        assert_eq!(unstarted.take(), vec![String::from("check bay passed")]);
    }

    #[test]
    fn a_line_written_after_a_take_is_kept_through_the_next_start() {
        let mut unstarted = kept(&["one", "two"]);
        unstarted.turn_began();
        unstarted.began_with_a_line(true);
        let _ = unstarted.take();
        unstarted.push("sent again".into());
        unstarted.turn_began();

        assert_eq!(unstarted.take(), vec![String::from("sent again")]);
    }
}
