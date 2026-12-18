//! Undo history (spec: undo.md): what each commit changed, as it was before.

/// Steps kept for undo (UNDO-004).
const DEPTH: usize = 100;

/// Undo and redo stacks of named steps, each holding the state to restore.
pub struct History<T> {
    undo: Vec<(&'static str, T)>,
    redo: Vec<(&'static str, T)>,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        Self { undo: Vec::new(), redo: Vec::new() }
    }
}

impl<T> History<T> {
    /// Records a commit named `name` that changed the state from `before` (UNDO-001).
    pub fn commit(&mut self, name: &'static str, before: T) {
        if self.undo.len() == DEPTH {
            self.undo.remove(0);
        }
        self.undo.push((name, before));
        self.redo.clear();
    }

    /// The names of the steps Undo and Redo would apply (UNDO-003).
    pub fn names(&self) -> (Option<&'static str>, Option<&'static str>) {
        (self.undo.last().map(|s| s.0), self.redo.last().map(|s| s.0))
    }

    /// Restores the state before the last step; `swap` puts a state in place and returns the one
    /// it replaced. False when there is no step (UNDO-002).
    pub fn undo(&mut self, swap: impl FnOnce(T) -> T) -> bool {
        step(&mut self.undo, &mut self.redo, swap)
    }

    /// Restores the state after the step last undone; false when there is none (UNDO-002).
    pub fn redo(&mut self, swap: impl FnOnce(T) -> T) -> bool {
        step(&mut self.redo, &mut self.undo, swap)
    }
}

fn step<T>(from: &mut Vec<(&'static str, T)>, to: &mut Vec<(&'static str, T)>, swap: impl FnOnce(T) -> T) -> bool {
    let Some((name, s)) = from.pop() else { return false };
    to.push((name, swap(s)));
    true
}
