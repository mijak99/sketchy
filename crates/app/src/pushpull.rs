//! The Push/Pull tool (spec: push-pull.md): moves a face along its normal, one commit per push.

use glam::DVec3;
use sketchy_core::mesh::{FaceId, Mesh, TOLERANCE};
use sketchy_core::units::parse_length;

use crate::line::Commit;

/// A push or pull under way.
struct Pushing {
    face: FaceId,
    /// Where the face was pressed, and the unit direction a positive distance moves it.
    from: DVec3,
    dir: DVec3,
}

/// The last push or pull, so a typed distance can redo it (PUSH-008).
struct Pushed {
    before: Mesh,
    face: FaceId,
    distance: f64,
    copy: bool,
}

#[derive(Default)]
pub struct PushPullTool {
    pushing: Option<Pushing>,
    /// The distance under way.
    distance: f64,
    /// Copying, toggled by Ctrl (PUSH-006).
    pub copy: bool,
    last: Option<Pushed>,
    /// The distance a double-click applies (PUSH-009).
    repeat: Option<f64>,
    /// The last click ended a push or pull that went nowhere, as a double-click's second click does.
    idle_click: bool,
}

impl PushPullTool {
    pub fn pushing(&self) -> bool {
        self.pushing.is_some()
    }

    /// The distance the Measurements box shows: the one under way, or else the last one (PUSH-001).
    pub fn shown(&self) -> f64 {
        if self.pushing() { self.distance } else { self.repeat.unwrap_or(0.0) }
    }

    /// A press at `p` on face `face` starts pushing it (PUSH-002).
    pub fn start(&mut self, mesh: &Mesh, face: FaceId, p: DVec3) {
        self.pushing = Some(Pushing { face, from: p, dir: mesh.pull_direction(face) });
        (self.distance, self.last, self.idle_click) = (0.0, None, false);
    }

    /// The line the distance is measured along: the pressed point and the direction.
    pub fn line(&self) -> Option<(DVec3, DVec3)> {
        self.pushing.as_ref().map(|p| (p.from, p.dir))
    }

    /// The cursor's point, on the line or level with an inferred point (PUSH-003).
    pub fn hover(&mut self, p: DVec3) {
        if let Some(s) = &self.pushing {
            self.distance = (p - s.from).dot(s.dir);
        }
    }

    /// The moved face's edges and the side edges joining it to the face, as segments (PUSH-002).
    pub fn preview(&self, mesh: &Mesh) -> Vec<[DVec3; 2]> {
        let Some(s) = &self.pushing else { return Vec::new() };
        let v = s.dir * self.distance;
        mesh.face_loops(s.face)
            .iter()
            .flat_map(|l| (0..l.len()).flat_map(move |i| [[l[i].0 + v, l[(i + 1) % l.len()].0 + v], [l[i].0, l[i].0 + v]]))
            .collect()
    }

    /// A click, or the release ending a drag, commits the push or pull under way.
    pub fn click(&mut self, mesh: &mut Mesh) -> Option<Commit> {
        let s = self.pushing.take()?;
        let committed = self.push(mesh, s.face, self.distance);
        self.idle_click = committed.is_none();
        committed
    }

    fn push(&mut self, mesh: &mut Mesh, face: FaceId, distance: f64) -> Option<Commit> {
        let before = mesh.clone();
        mesh.push_pull(face, distance, self.copy).then_some(())?;
        self.last = Some(Pushed { before, face, distance, copy: self.copy });
        self.repeat = Some(distance);
        Some(Commit::New)
    }

    /// A double-click on `face`: pushes or pulls it by the last distance (PUSH-009).
    pub fn double_click(&mut self, mesh: &mut Mesh, face: FaceId) -> Option<Commit> {
        let distance = self.repeat.filter(|_| self.idle_click && self.pushing.is_none())?;
        self.idle_click = false;
        self.push(mesh, face, distance)
    }

    /// A typed distance: commits the push or pull under way that far, or redoes the last one (PUSH-008).
    pub fn typed(&mut self, mesh: &mut Mesh, text: &str) -> Option<Commit> {
        let value = parse_length(text).filter(|v| v.abs() > TOLERANCE)?;
        let sign = |d: f64| if d < 0.0 { -1.0 } else { 1.0 };
        if let Some(s) = self.pushing.take() {
            let committed = self.push(mesh, s.face, value * sign(self.distance));
            if committed.is_none() {
                self.pushing = Some(s);
            }
            return committed;
        }
        let last = self.last.take()?;
        let after = std::mem::replace(mesh, last.before.clone());
        let copy = std::mem::replace(&mut self.copy, last.copy);
        let committed = self.push(mesh, last.face, value * sign(last.distance));
        self.copy = copy;
        if committed.is_none() {
            *mesh = after;
            self.last = Some(last);
            return None;
        }
        Some(Commit::Amend)
    }

    /// Esc: ends the push or pull under way (PUSH-010).
    pub fn escape(&mut self) {
        self.pushing = None;
    }

    /// Ends the push or pull under way and forgets the last one, so no typed value changes it (UNDO-005).
    pub fn forget(&mut self) {
        self.escape();
        self.last = None;
    }

    /// The status bar hint (PUSH-001).
    pub fn hint(&self) -> &'static str {
        match (self.pushing(), cfg!(target_os = "macos")) {
            (false, true) => "Select a face to push or pull. Option = copy face.",
            (false, false) => "Select a face to push or pull. Ctrl = copy face.",
            (true, true) => "Move to push or pull, then click or enter value. Option = copy face.",
            (true, false) => "Move to push or pull, then click or enter value. Ctrl = copy face.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::dvec3;

    fn ground_rect() -> Mesh {
        let mut m = Mesh::new();
        let p = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (0.0, 1000.0), (0.0, 0.0)];
        m.add_polyline(&p.map(|(x, y)| dvec3(x, y, 0.0)), None);
        m
    }

    fn height(m: &Mesh) -> f64 {
        m.bounds().unwrap().1.z
    }

    // PUSH-002, PUSH-010
    #[test]
    fn push_002_the_preview_follows_and_a_click_commits() {
        let (mut t, mut m) = (PushPullTool::default(), ground_rect());
        t.start(&m, FaceId(0), dvec3(500.0, 500.0, 0.0));
        t.hover(dvec3(500.0, 500.0, 700.0));
        assert_eq!(t.shown(), 700.0);
        assert_eq!(t.preview(&m).len(), 8);
        assert!(t.preview(&m).iter().any(|s| s[0] == dvec3(0.0, 0.0, 700.0)));
        assert_eq!(m, ground_rect(), "the preview leaves the model alone");
        t.escape();
        assert!(!t.pushing() && t.click(&mut m).is_none() && m == ground_rect(), "PUSH-010");
        assert_eq!(t.shown(), 0.0, "PUSH-001: no push yet");
        t.start(&m, FaceId(0), dvec3(500.0, 500.0, 0.0));
        t.hover(dvec3(500.0, 500.0, 700.0));
        assert_eq!(t.click(&mut m), Some(Commit::New));
        assert_eq!((height(&m), m.faces().len(), t.shown()), (700.0, 6, 700.0));
    }

    // PUSH-008, UNDO-001
    #[test]
    fn push_008_typed_distances_follow_the_drag_and_amend() {
        let (mut t, mut m) = (PushPullTool::default(), ground_rect());
        t.start(&m, FaceId(0), DVec3::ZERO);
        assert_eq!(t.typed(&mut m, "x"), None, "MEAS-003");
        assert!(t.pushing());
        assert_eq!(t.typed(&mut m, "1.2m"), Some(Commit::New), "towards the front when not moved");
        assert_eq!(height(&m), 1200.0);
        assert_eq!(t.typed(&mut m, "500"), Some(Commit::Amend));
        assert_eq!((height(&m), m.faces().len()), (500.0, 6));
        // Moved down, the value goes down; negative goes the other way.
        let mut m = ground_rect();
        t.start(&m, FaceId(0), DVec3::ZERO);
        t.hover(dvec3(0.0, 0.0, -10.0));
        assert_eq!(t.typed(&mut m, "300"), Some(Commit::New));
        assert_eq!(m.bounds().unwrap().0.z, -300.0);
        assert_eq!(t.typed(&mut m, "-300"), Some(Commit::Amend));
        assert_eq!((m.bounds().unwrap().0.z, height(&m)), (0.0, 300.0));
        t.forget();
        assert_eq!(t.typed(&mut m, "100"), None, "UNDO-005: nothing to change after undo");
    }

    // PUSH-009
    #[test]
    fn push_009_double_click_repeats_the_last_distance() {
        let (mut t, mut m) = (PushPullTool::default(), ground_rect());
        assert_eq!(t.double_click(&mut m, FaceId(0)), None, "no distance yet");
        t.start(&m, FaceId(0), DVec3::ZERO);
        t.typed(&mut m, "400");
        // A second box, double-clicked: its first click starts a push, its second ends it unmoved.
        let p = [(3000.0, 0.0), (4000.0, 0.0), (4000.0, 1000.0), (3000.0, 1000.0), (3000.0, 0.0)];
        m.add_polyline(&p.map(|(x, y)| dvec3(x, y, 0.0)), None);
        let f = FaceId(m.faces().len() - 1);
        t.start(&m, f, dvec3(3500.0, 500.0, 0.0));
        assert_eq!(t.click(&mut m), None);
        assert_eq!(t.double_click(&mut m, f), Some(Commit::New));
        assert_eq!((m.faces().len(), height(&m)), (12, 400.0));
        assert_eq!(t.double_click(&mut m, f), None, "only once per double-click");
    }
}
