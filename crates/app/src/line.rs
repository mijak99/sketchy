//! The Line tool (spec: line-tool.md): draws one edge into the mesh per click.

use glam::DVec3;
use sketchy_core::mesh::{Mesh, TOLERANCE};

/// What a typed value committed: a new segment, or a change to the last one (UNDO-001).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Commit {
    New,
    Amend,
}

/// The last segment drawn, so a typed length can redraw it.
struct Drawn {
    /// The mesh before it was drawn, restored to redraw it (interaction.md, Measurements box).
    before: Mesh,
    start: DVec3,
    end: DVec3,
}

#[derive(Default)]
pub struct LineTool {
    /// Where the segment being drawn starts; `None` before the first click.
    pub start: Option<DVec3>,
    last: Option<Drawn>,
}

impl LineTool {
    /// A click at `p`: starts a line there, or draws the segment to it. Returns whether the mesh changed.
    pub fn click(&mut self, mesh: &mut Mesh, p: DVec3) -> bool {
        match self.start {
            None => {
                self.start = Some(p);
                self.last = None;
                false
            }
            Some(s) => self.draw(mesh, s, p),
        }
    }

    fn draw(&mut self, mesh: &mut Mesh, start: DVec3, end: DVec3) -> bool {
        let before = mesh.clone();
        let faces = mesh.faces().len();
        if mesh.add_edge(start, end).is_empty() {
            return false;
        }
        // A segment that forms a face ends the line (LINE-005).
        self.start = (mesh.faces().len() == faces).then_some(end);
        self.last = Some(Drawn { before, start, end });
        true
    }

    /// A typed length: draws a segment that long from the start point towards `toward` or, with
    /// no direction to go in (no line in progress, or the cursor on the start point), redraws the
    /// last segment that long. Returns what it committed, if the mesh changed.
    pub fn typed(&mut self, mesh: &mut Mesh, length: f64, toward: DVec3) -> Option<Commit> {
        if length.abs() <= TOLERANCE {
            return None;
        }
        if let Some(s) = self.start
            && let Some(dir) = (toward - s).try_normalize()
        {
            return self.draw(mesh, s, s + dir * length).then_some(Commit::New);
        }
        let last = self.last.take()?;
        let continuing = self.start.is_some();
        let after = std::mem::replace(mesh, last.before.clone());
        let dir = (last.end - last.start).normalize();
        if !self.draw(mesh, last.start, last.start + dir * length) {
            *mesh = after;
            self.last = Some(last);
            return None;
        }
        if !continuing {
            self.start = None;
        }
        Some(Commit::Amend)
    }

    /// Esc: ends the line, keeping what is drawn.
    pub fn escape(&mut self) {
        self.start = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::dvec3;

    fn edge_lengths(m: &Mesh) -> Vec<f64> {
        m.edges().iter().map(|e| m.pos(e.ends[0]).distance(m.pos(e.ends[1]))).collect()
    }

    // LINE-002
    #[test]
    fn line_002_clicks_draw_a_chain_of_segments() {
        let (mut m, mut t) = (Mesh::new(), LineTool::default());
        assert!(!t.click(&mut m, DVec3::ZERO));
        assert!(t.click(&mut m, dvec3(1000.0, 0.0, 0.0)));
        assert!(t.click(&mut m, dvec3(1000.0, 500.0, 0.0)));
        assert_eq!(m.edges().len(), 2);
        assert_eq!(t.start, Some(dvec3(1000.0, 500.0, 0.0)));
        assert!(!t.click(&mut m, dvec3(1000.0, 500.0, 0.0)), "a click on the start point draws nothing");
    }

    // LINE-004
    #[test]
    fn line_004_typed_length_draws_towards_the_cursor() {
        let (mut m, mut t) = (Mesh::new(), LineTool::default());
        t.click(&mut m, DVec3::ZERO);
        assert_eq!(t.typed(&mut m, 1500.0, dvec3(3.0, 4.0, 0.0)), Some(Commit::New));
        assert_eq!(m.edges().len(), 1);
        assert!(t.start.unwrap().distance(dvec3(900.0, 1200.0, 0.0)) < 1e-9);
        assert!(t.typed(&mut m, -200.0, dvec3(2000.0, 1200.0, 0.0)).is_some(), "negative goes the other way");
        assert!(t.start.unwrap().distance(dvec3(700.0, 1200.0, 0.0)) < 1e-9);
    }

    // LINE-005, MESH-005
    #[test]
    fn line_005_closing_a_loop_makes_a_face_and_ends_the_line() {
        let (mut m, mut t) = (Mesh::new(), LineTool::default());
        for p in [DVec3::ZERO, dvec3(1000.0, 0.0, 0.0), dvec3(1000.0, 1000.0, 0.0), dvec3(0.0, 1000.0, 0.0)] {
            t.click(&mut m, p);
        }
        assert!(t.start.is_some());
        t.click(&mut m, DVec3::ZERO);
        assert_eq!(m.faces().len(), 1);
        assert_eq!(t.start, None);
    }

    // LINE-006, UNDO-001
    #[test]
    fn line_006_typing_after_a_segment_changes_its_length() {
        let (mut m, mut t) = (Mesh::new(), LineTool::default());
        t.click(&mut m, DVec3::ZERO);
        t.click(&mut m, dvec3(1000.0, 0.0, 0.0));
        // The cursor is still on the new start point: the value applies to the segment drawn.
        assert_eq!(t.typed(&mut m, 2500.0, dvec3(1000.0, 0.0, 0.0)), Some(Commit::Amend), "UNDO-001");
        assert_eq!(edge_lengths(&m), [2500.0]);
        assert_eq!(t.start, Some(dvec3(2500.0, 0.0, 0.0)), "the line goes on from the new end");
        t.escape();
        assert_eq!(t.typed(&mut m, 400.0, dvec3(9.0, 9.0, 9.0)), Some(Commit::Amend));
        assert_eq!(edge_lengths(&m), [400.0]);
        assert_eq!(t.start, None);
        assert_eq!(t.typed(&mut m, 0.0, DVec3::ZERO), None);
    }

    // LINE-007
    #[test]
    fn line_007_escape_ends_the_line_and_keeps_its_segments() {
        let (mut m, mut t) = (Mesh::new(), LineTool::default());
        t.click(&mut m, DVec3::ZERO);
        t.click(&mut m, dvec3(1000.0, 0.0, 0.0));
        t.escape();
        assert_eq!((t.start, m.edges().len()), (None, 1));
        assert!(!t.click(&mut m, dvec3(0.0, 500.0, 0.0)), "the next click starts a new line");
    }
}
