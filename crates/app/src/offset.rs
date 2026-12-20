//! The Offset tool (spec: offset.md): copies a face's boundary parallel to it, one commit per offset.

use glam::DVec3;
use sketchy_core::mesh::{FaceId, Mesh, TOLERANCE};
use sketchy_core::units::parse_length;

use crate::line::Commit;

/// A press on a face under way: the face, the loop edge nearest the pressed point and the
/// face's normal, from which the cursor's distance is read (OFFS-002).
struct Offsetting {
    face: FaceId,
    from: DVec3,
    dir: DVec3,
    normal: DVec3,
}

/// How far `p` lies from the segment a-b.
fn segment_distance(p: DVec3, a: DVec3, b: DVec3) -> f64 {
    let d = b - a;
    let len = d.length_squared();
    if len <= TOLERANCE * TOLERANCE {
        return p.distance(a);
    }
    let t = ((p - a).dot(d) / len).clamp(0.0, 1.0);
    p.distance(a + d * t)
}

#[derive(Default)]
pub struct OffsetTool {
    offsetting: Option<Offsetting>,
    /// The distance under way.
    distance: f64,
    /// The last offset: the mesh before it and its face, so a typed distance can redo it.
    last: Option<(Mesh, FaceId)>,
    last_distance: f64,
}

impl OffsetTool {
    pub fn offsetting(&self) -> bool {
        self.offsetting.is_some()
    }

    /// A point on the face's plane and its normal, under way.
    pub fn plane(&self) -> Option<(DVec3, DVec3)> {
        self.offsetting.as_ref().map(|s| (s.from, s.normal))
    }

    /// The distance the Measurements box shows: the one under way, or else the last (OFFS-001).
    pub fn shown(&self) -> f64 {
        if self.offsetting() { self.distance } else { self.last_distance }
    }

    /// A press at `p` on face `face` starts offsetting it, remembering the loop edge nearest
    /// the pressed point (OFFS-002).
    pub fn start(&mut self, mesh: &Mesh, face: FaceId, p: DVec3) {
        let normal = mesh.faces()[face.0].normal;
        let mut best = (f64::MAX, DVec3::ZERO, DVec3::X);
        for l in mesh.face_loops(face) {
            for i in 0..l.len() {
                let (a, b) = (l[i].0, l[(i + 1) % l.len()].0);
                let d = segment_distance(p, a, b);
                if d < best.0 {
                    best = (d, a, b);
                }
            }
        }
        let (_, from, to) = best;
        self.offsetting = Some(Offsetting { face, from, dir: (to - from).normalize(), normal });
        self.distance = 0.0;
    }

    /// The cursor's point sets the distance: minus its component along the edge's left
    /// direction, into the face, so moving in offsets inward (OFFS-002).
    pub fn hover(&mut self, p: DVec3) {
        if let Some(s) = &self.offsetting {
            let q = p - s.normal * (p - s.from).dot(s.normal);
            self.distance = -((q - s.from).dot(s.normal.cross(s.dir)));
        }
    }

    /// The new loops as segments, empty when the distance is refused (OFFS-002).
    pub fn preview(&self, mesh: &Mesh) -> Vec<[DVec3; 2]> {
        let Some(s) = &self.offsetting else { return Vec::new() };
        mesh.offset_loops(s.face, self.distance)
            .unwrap_or_default()
            .iter()
            .flat_map(|l| (0..l.len()).map(move |i| [l[i], l[(i + 1) % l.len()]]))
            .collect()
    }

    /// A click commits the offset under way (OFFS-002).
    pub fn click(&mut self, mesh: &mut Mesh) -> Result<Option<Commit>, &'static str> {
        let Some(s) = self.offsetting.take() else { return Ok(None) };
        let before = mesh.clone();
        match mesh.offset(s.face, self.distance) {
            Ok(()) => {
                self.last = Some((before, s.face));
                self.last_distance = self.distance;
                Ok(Some(Commit::New))
            }
            Err(e) => {
                self.offsetting = Some(s);
                Err(e)
            }
        }
    }

    /// A typed distance commits at once, positive outward, negative inward (OFFS-005).
    pub fn typed(&mut self, mesh: &mut Mesh, text: &str) -> Result<Option<Commit>, &'static str> {
        let Some(value) = parse_length(text).filter(|v| v.abs() > TOLERANCE) else { return Ok(None) };
        if let Some(s) = self.offsetting.take() {
            let before = mesh.clone();
            match mesh.offset(s.face, value) {
                Ok(()) => {
                    self.last = Some((before, s.face));
                    self.last_distance = value;
                    Ok(Some(Commit::New))
                }
                Err(e) => {
                    self.offsetting = Some(s);
                    Err(e)
                }
            }
        } else {
            let Some((before, face)) = self.last.clone() else { return Ok(None) };
            let after = std::mem::replace(mesh, before);
            match mesh.offset(face, value) {
                Ok(()) => {
                    self.last_distance = value;
                    Ok(Some(Commit::New))
                }
                Err(e) => {
                    *mesh = after;
                    Err(e)
                }
            }
        }
    }

    /// Esc: ends the offset under way.
    pub fn escape(&mut self) {
        self.offsetting = None;
    }

    /// Ends the offset under way and forgets the last one, so no typed value changes it (UNDO-005).
    pub fn forget(&mut self) {
        self.escape();
        self.last = None;
        self.last_distance = 0.0;
    }

    /// The status bar hint (OFFS-001).
    pub fn hint(&self) -> &'static str {
        "Select a face to offset."
    }
}