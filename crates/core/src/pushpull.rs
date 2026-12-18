//! Push/Pull (spec: push-pull.md): moves a face along its normal, adding side faces.

use std::collections::HashSet;

use glam::DVec3;

use crate::mesh::{Curve, CurveId, EdgeId, FaceId, Mesh, TOLERANCE, VertexId, dominant_axis, inside, proj};

/// A face the push or pull makes: its loops, outer first, the way it should face, and whether
/// it cuts away an existing face it comes to lie on (PUSH-005).
pub(crate) struct Part {
    pub(crate) loops: Vec<Vec<DVec3>>,
    pub(crate) normal: DVec3,
    pub(crate) cuts: bool,
}

impl Part {
    /// Whether `p` lies inside the part, in its plane.
    pub(crate) fn contains(&self, p: DVec3, normal: DVec3) -> bool {
        let k = dominant_axis(self.normal);
        let poly = |l: &Vec<DVec3>| l.iter().map(|&q| proj(q, k)).collect();
        normal.cross(self.normal).length() <= 1e-9
            && (p - self.loops[0][0]).dot(self.normal).abs() <= TOLERANCE
            && inside(proj(p, k), poly(&self.loops[0]))
            && !self.loops[1..].iter().any(|h| inside(proj(p, k), poly(h)))
    }
}

/// Whether `p` lies on segment a-b within the tolerance.
pub(crate) fn on_segment(p: DVec3, a: DVec3, b: DVec3) -> bool {
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    p.distance(a + (b - a) * t) <= TOLERANCE
}

/// Whether both ends of edge `e` lie on one of `segments`.
fn along(m: &Mesh, e: EdgeId, segments: &[(DVec3, DVec3)]) -> bool {
    let ends = m.edges()[e.0].ends.map(|v| m.pos(v));
    segments.iter().any(|&(a, b)| ends.iter().all(|&p| on_segment(p, a, b)))
}

/// The edges of `m` lying along `segments` for which `keep` holds.
pub(crate) fn edges_along(m: &Mesh, segments: &[(DVec3, DVec3)], keep: impl Fn(EdgeId) -> bool) -> Vec<EdgeId> {
    (0..m.edges().len()).map(EdgeId).filter(|&e| keep(e) && along(m, e, segments)).collect()
}

impl Mesh {
    /// Whether face `f` has empty space behind it: going back from it, the first face met, if
    /// any, faces towards it (PUSH-004).
    fn free(&self, f: FaceId) -> bool {
        let Some(t) = self.triangles(f).first().map(|t| t.map(|v| self.pos(v))) else { return true };
        let (o, r) = ((t[0] + t[1] + t[2]) / 3.0, -self.faces()[f.0].normal);
        let hit = (0..self.faces().len()).map(FaceId).filter(|&g| g != f).filter_map(|g| {
            let face = &self.faces()[g.0];
            let t = (self.pos(face.outer[0].from) - o).dot(face.normal) / r.dot(face.normal);
            (t.is_finite() && t > TOLERANCE && self.face_contains(g, o + r * t)).then_some((t, face.normal))
        });
        hit.min_by(|a, b| a.0.total_cmp(&b.0)).is_none_or(|(_, g)| g.dot(r) < 0.0)
    }

    /// The unit direction a positive distance moves face `f`: its normal, or up for a face with
    /// empty space behind it facing down (PUSH-004).
    pub fn pull_direction(&self, f: FaceId) -> DVec3 {
        let n = self.faces()[f.0].normal;
        if n.z < 0.0 && self.free(f) { -n } else { n }
    }

    /// The loops of face `f`, outer first, each as its points and the curve of the edge from each.
    pub fn face_loops(&self, f: FaceId) -> Vec<Vec<(DVec3, Option<CurveId>)>> {
        let face = &self.faces()[f.0];
        std::iter::once(&face.outer)
            .chain(&face.holes)
            .map(|l| l.iter().map(|h| (self.pos(h.from), self.edges()[h.edge.0].curve)).collect())
            .collect()
    }

    /// Pushes or pulls face `f` `distance` along `pull_direction` (PUSH-004..PUSH-007), leaving
    /// the face in place when `copy` (PUSH-006). Returns whether the mesh changed.
    pub fn push_pull(&mut self, f: FaceId, distance: f64, copy: bool) -> bool {
        if distance.abs() <= TOLERANCE {
            return false;
        }
        let n = self.faces()[f.0].normal;
        let free = self.free(f);
        let v = self.pull_direction(f) * distance;
        let dir = v.normalize();
        // Pulling out adds material and pushing in removes it; a face on a free surface always makes a volume.
        let solid = free || v.dot(n) > 0.0;
        let out = if solid { 1.0 } else { -1.0 };
        let loops = self.face_loops(f);
        let points: Vec<Vec<DVec3>> = loops.iter().map(|l| l.iter().map(|p| p.0).collect()).collect();
        let sides: Vec<(DVec3, DVec3)> = points.iter().flat_map(|l| (0..l.len()).map(|i| (l[i], l[(i + 1) % l.len()]))).collect();

        let mut parts = vec![Part { loops: points.iter().map(|l| l.iter().map(|&p| p + v).collect()).collect(), normal: dir * out, cuts: !copy }];
        // Each loop runs with the face on its left, so (b - a) × n points away from the face.
        parts.extend(sides.iter().map(|&(a, b)| Part {
            loops: vec![vec![a, b, b + v, a + v]],
            normal: (b - a).cross(n).normalize() * out,
            cuts: !copy,
        }));
        if free {
            parts.push(Part { loops: points.clone(), normal: -dir, cuts: false });
        }
        let mut segments: Vec<(DVec3, DVec3)> = sides.clone();
        segments.extend(sides.iter().map(|&(a, b)| (a + v, b + v)));
        segments.extend(points.iter().flatten().map(|&p| (p, p + v)));
        // Joins between two segments of one curve are soft (PUSH-007).
        let soft: Vec<(DVec3, DVec3)> = loops
            .iter()
            .flat_map(|l| (0..l.len()).filter(|&i| l[i].1.is_some() && l[i].1 == l[(i + l.len() - 1) % l.len()].1).map(|i| (l[i].0, l[i].0 + v)))
            .collect();

        let before = self.clone();
        if !free && !copy {
            self.erase(&[], &[f]);
        }
        for l in &loops {
            // The moved loop in runs of one curve each, so each run names one moved curve.
            let start = (0..l.len()).find(|&i| l[i].1 != l[(i + l.len() - 1) % l.len()].1).unwrap_or(0);
            let mut i = 0;
            while i < l.len() {
                let curve = l[(start + i) % l.len()].1;
                let mut run = vec![l[(start + i) % l.len()].0 + v];
                while i < l.len() && l[(start + i) % l.len()].1 == curve {
                    i += 1;
                    run.push(l[(start + i) % l.len()].0 + v);
                }
                let moved = curve.map(|c| Curve { centre: self.curves()[c.0].centre + v, ..self.curves()[c.0].clone() });
                self.add_polyline(&run, moved);
            }
        }
        for &p in points.iter().flatten() {
            self.add_edge(p, p + v);
        }

        // Each face of the push or pull, which has a vertex on its segments: turned the way it
        // should face, or cut away with the face it lies on (PUSH-005).
        let near: HashSet<VertexId> = (0..self.vertices().len())
            .map(VertexId)
            .filter(|&w| segments.iter().any(|&(a, b)| on_segment(self.pos(w), a, b)))
            .collect();
        let (mut cut, mut turn) = (Vec::new(), Vec::new());
        for g in (0..self.faces().len()).map(FaceId) {
            let face = &self.faces()[g.0];
            if !face.outer.iter().chain(face.holes.iter().flatten()).any(|h| near.contains(&h.from)) {
                continue;
            }
            let Some(t) = self.triangles(g).first().map(|t| t.map(|v| self.pos(v))) else { continue };
            let (p, normal) = ((t[0] + t[1] + t[2]) / 3.0, self.faces()[g.0].normal);
            // The face that lay at p before, other than face f when `skip`.
            let on = |skip: bool| {
                before.faces().iter().enumerate().find(|&(h, face)| {
                    !(skip && h == f.0)
                        && face.normal.cross(normal).length() <= 1e-9
                        && (p - before.pos(face.outer[0].from)).dot(face.normal).abs() <= TOLERANCE
                        && before.face_contains(FaceId(h), p)
                })
            };
            let Some(part) = parts.iter().find(|part| part.contains(p, normal)) else {
                // A face of no part where there was none, such as one filling a hole of the moved face.
                if on(false).is_none() {
                    cut.push(g);
                }
                continue;
            };
            match on(true) {
                Some((_, face)) if part.cuts && face.normal.dot(part.normal) < 0.0 => cut.push(g),
                Some(_) => {}
                None if normal.dot(part.normal) < 0.0 => turn.push(g),
                None => {}
            }
        }
        for g in turn {
            self.reverse(g);
        }
        self.erase(&[], &cut);
        let bare = edges_along(self, &segments, |e| self.edges()[e.0].faces.is_empty());
        self.erase(&bare, &[]);
        for e in edges_along(self, &soft, |_| true) {
            self.set_soft(e, true);
        }
        // A side face and a face beyond it in its plane become one (PUSH-004).
        let flat = edges_along(self, &segments, |e| match self.edges()[e.0].faces[..] {
            [a, b] => self.faces()[a.0].normal.dot(self.faces()[b.0].normal) >= 1.0 - 1e-9,
            _ => false,
        });
        self.erase(&flat, &[]);
        *self != before
    }
}
