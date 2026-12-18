//! Undo history (spec: undo.md): the mesh as it was before each commit.

use crate::mesh::Mesh;

/// Steps kept for undo (UNDO-004).
const DEPTH: usize = 100;

/// Undo and redo stacks of named steps, each holding the mesh to restore.
#[derive(Default)]
pub struct History {
    undo: Vec<(&'static str, Mesh)>,
    redo: Vec<(&'static str, Mesh)>,
}

impl History {
    /// Records a commit named `name` that changed the mesh from `before` (UNDO-001).
    pub fn commit(&mut self, name: &'static str, before: Mesh) {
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

    /// Restores the mesh as it was before the last step; false when there is none (UNDO-002).
    pub fn undo(&mut self, mesh: &mut Mesh) -> bool {
        step(&mut self.undo, &mut self.redo, mesh)
    }

    /// Restores the mesh as it was after the step last undone; false when there is none (UNDO-002).
    pub fn redo(&mut self, mesh: &mut Mesh) -> bool {
        step(&mut self.redo, &mut self.undo, mesh)
    }
}

fn step(from: &mut Vec<(&'static str, Mesh)>, to: &mut Vec<(&'static str, Mesh)>, mesh: &mut Mesh) -> bool {
    let Some((name, m)) = from.pop() else { return false };
    to.push((name, std::mem::replace(mesh, m)));
    true
}
