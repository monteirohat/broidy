//! Going back over the changes made to a design, and forward again.

use super::design::Design;

/// The designs a design has been, to go back to, and the ones it was
/// gone back from, to go forward to again.
#[derive(Clone, Debug, Default)]
pub struct History {
    /// As it was before each change, the latest last.
    past: Vec<Design>,
    /// As it was before each going back, the latest last.
    ahead: Vec<Design>,
    /// How many changes are remembered: 0, as many as are made.
    most: usize,
    /// How many of the oldest have been let go, to remember no more
    /// than that.
    let_go: usize,
}

impl History {
    /// A history that remembers the last `most` changes.
    pub fn new(most: usize) -> History {
        History {
            most,
            ..History::default()
        }
    }

    /// Remembers the design as it was before a change: what
    /// [`History::undo`] next goes back to. What had been gone back
    /// from can't be gone forward to any more.
    pub fn record(&mut self, before: Design) {
        self.past.push(before);
        if self.most > 0 && self.past.len() > self.most {
            let over = self.past.len() - self.most;
            self.past.drain(..over);
            self.let_go += over;
        }
        self.ahead.clear();
    }

    /// Where the changes have got to: to be given back to
    /// [`History::join_since`] or [`History::forget_since`], for the
    /// changes made from here on.
    pub fn mark(&self) -> usize {
        self.let_go + self.past.len()
    }

    /// Makes one change of all those recorded since a mark, however
    /// many: going back over it gives `before`, the design as it was
    /// at the mark. False, with nothing done, where none was recorded
    /// since (or they've been gone back over).
    pub fn join_since(&mut self, mark: usize, before: Design) -> bool {
        let from = mark.saturating_sub(self.let_go);
        if self.past.len() <= from {
            return false;
        }
        self.past.truncate(from);
        self.record(before);
        true
    }

    /// Lets go of the changes recorded since a mark, as if they hadn't
    /// been made: for whoever puts the design back as it was then.
    pub fn forget_since(&mut self, mark: usize) {
        self.past.truncate(mark.saturating_sub(self.let_go));
        self.ahead.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.ahead.is_empty()
    }

    /// Makes `design` what it was before the last change. False, with
    /// no change to go back over.
    pub fn undo(&mut self, design: &mut Design) -> bool {
        let Some(before) = self.past.pop() else {
            return false;
        };
        self.ahead.push(std::mem::replace(design, before));
        true
    }

    /// Makes `design` what it was before it was last gone back from.
    /// False, with nothing gone back from.
    pub fn redo(&mut self, design: &mut Design) -> bool {
        let Some(after) = self.ahead.pop() else {
            return false;
        };
        self.past.push(std::mem::replace(design, after));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Design {
        Design::new(name)
    }

    /// Changes the design's name, remembering it as it was.
    fn rename(history: &mut History, design: &mut Design, to: &str) {
        history.record(design.clone());
        design.name = to.to_string();
    }

    #[test]
    fn changes_are_gone_back_over_and_forward_again() {
        let mut history = History::new(0);
        let mut design = named("a");
        assert!(!history.undo(&mut design) && !history.redo(&mut design));
        rename(&mut history, &mut design, "b");
        rename(&mut history, &mut design, "c");
        assert!(history.undo(&mut design));
        assert_eq!(design.name, "b");
        assert!(history.undo(&mut design));
        assert_eq!(design.name, "a");
        assert!(!history.undo(&mut design));
        assert!(history.redo(&mut design) && history.redo(&mut design));
        assert_eq!(design.name, "c");
        assert!(!history.can_redo());
    }

    #[test]
    fn a_new_change_leaves_nothing_to_go_forward_to() {
        let mut history = History::new(0);
        let mut design = named("a");
        rename(&mut history, &mut design, "b");
        history.undo(&mut design);
        rename(&mut history, &mut design, "c");
        assert!(!history.redo(&mut design));
        history.undo(&mut design);
        assert_eq!(design.name, "a");
    }

    #[test]
    fn the_changes_since_a_mark_are_made_one_or_let_go() {
        let mut history = History::new(0);
        let mut design = named("a");
        rename(&mut history, &mut design, "b");
        // Three changes, one from then on: gone back over together.
        let (mark, before) = (history.mark(), design.clone());
        for name in ["c", "d", "e"] {
            rename(&mut history, &mut design, name);
        }
        assert!(history.join_since(mark, before));
        assert!(history.undo(&mut design));
        assert_eq!(design.name, "b");
        assert!(history.redo(&mut design));
        assert_eq!(design.name, "e");
        assert!(history.undo(&mut design) && history.undo(&mut design));
        assert_eq!(design.name, "a");
        // With none since the mark, there's nothing to make one of.
        let mark = history.mark();
        assert!(!history.join_since(mark, design.clone()) && !history.can_undo());
        // Let go, they're as if they hadn't been made.
        rename(&mut history, &mut design, "b");
        let (mark, before) = (history.mark(), design.clone());
        rename(&mut history, &mut design, "c");
        rename(&mut history, &mut design, "d");
        history.forget_since(mark);
        design = before;
        assert!(!history.can_redo());
        assert!(history.undo(&mut design) && !history.can_undo());
        assert_eq!(design.name, "a");

        // More of them than are remembered: still one, back to the mark.
        let mut history = History::new(3);
        let mut design = named("a");
        rename(&mut history, &mut design, "b");
        let (mark, before) = (history.mark(), design.clone());
        for name in ["c", "d", "e", "f", "g"] {
            rename(&mut history, &mut design, name);
        }
        assert!(history.join_since(mark, before));
        assert!(history.undo(&mut design) && !history.can_undo());
        assert_eq!(design.name, "b");
    }

    #[test]
    fn no_more_changes_are_remembered_than_its_told_to() {
        let mut history = History::new(2);
        let mut design = named("a");
        for name in ["b", "c", "d"] {
            rename(&mut history, &mut design, name);
        }
        assert!(history.undo(&mut design) && history.undo(&mut design));
        assert_eq!(design.name, "b");
        assert!(!history.undo(&mut design));
    }
}
