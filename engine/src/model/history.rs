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
        }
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
