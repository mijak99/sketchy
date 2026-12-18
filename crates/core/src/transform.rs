//! Move, Rotate and Scale (spec: move-rotate-scale.md): transforms vertices, edges and faces,
//! stretching the edges and faces joined to them.

use std::collections::{BTreeSet, HashSet};

use glam::{DAffine3, DMat3, DVec3};

use crate::mesh::{Curve, CurveId, EdgeId, FaceId, Mesh, TOLERANCE, VertexId};
use crate::model::{Definition, Instance};
use crate::pushpull::{Part, edges_along, on_segment};

/// What a transform moves: vertices, and edges and faces with their vertices, of a mesh, and
/// instances of the definition holding it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Items {
    pub vertices: Vec<VertexId>,
    pub edges: Vec<EdgeId>,
    pub faces: Vec<FaceId>,
    pub instances: Vec<usize>,
    /// Section planes of the definition holding the mesh, moved but never copied (SCN-008).
    pub sections: Vec<usize>,
}

/// A transform refused because a face would bend out of its plane (XFORM-003).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bent;

/// Edges to draw, with the curves they name by their ids in the mesh they came from.
type Drawn = (Vec<Segment>, Vec<(CurveId, Curve)>);

/// An edge to draw: its ends, hidden and soft states, and the curve it names.
struct Segment {
    ends: [DVec3; 2],
    hidden: bool,
    soft: bool,
    curve: Option<CurveId>,
}

/// The unit normal about which `l` runs counter-clockwise, if it bounds any area.
fn newell(l: &[DVec3]) -> Option<DVec3> {
    let o = l[0];
    (0..l.len()).map(|i| (l[i] - o).cross(l[(i + 1) % l.len()] - o)).sum::<DVec3>().try_normalize()
}

impl Mesh {
    /// The vertices `items` moves.
    fn moved(&self, items: &Items) -> HashSet<VertexId> {
        let faces = items.faces.iter().flat_map(|&f| {
            let face = &self.faces()[f.0];
            face.outer.iter().chain(face.holes.iter().flatten()).map(|h| h.from).collect::<Vec<_>>()
        });
        items.vertices.iter().copied().chain(items.edges.iter().flat_map(|e| self.edges()[e.0].ends)).chain(faces).collect()
    }

    /// The edges and faces a transform of `items` draws again: when copying, the items' own;
    /// otherwise every edge and face with a moved vertex (XFORM-002).
    fn touched(&self, items: &Items, moved: &HashSet<VertexId>, copy: bool) -> (Vec<EdgeId>, Vec<FaceId>) {
        let edges: BTreeSet<EdgeId> = if copy {
            let of_faces = items.faces.iter().flat_map(|&f| {
                let face = &self.faces()[f.0];
                face.outer.iter().chain(face.holes.iter().flatten()).map(|h| h.edge).collect::<Vec<_>>()
            });
            items.edges.iter().copied().chain(of_faces).collect()
        } else {
            (0..self.edges().len()).map(EdgeId).filter(|e| self.edges()[e.0].ends.iter().any(|v| moved.contains(v))).collect()
        };
        let faces = if copy {
            items.faces.iter().copied().collect::<BTreeSet<_>>().into_iter().collect()
        } else {
            edges.iter().flat_map(|e| self.edges()[e.0].faces.iter().copied()).collect::<BTreeSet<_>>().into_iter().collect()
        };
        (edges.into_iter().collect(), faces)
    }

    /// The smallest box holding the vertices `items` moves (XFORM-010).
    pub fn bounds_of(&self, items: &Items) -> Option<(DVec3, DVec3)> {
        let mut points = self.moved(items).into_iter().map(|v| self.pos(v));
        let first = points.next()?;
        Some(points.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p))))
    }

    /// The edges a transform of `items` by `t` would draw, for a preview (XFORM-004, XFORM-008).
    pub fn transformed_edges(&self, items: &Items, t: &DAffine3, copy: bool) -> Vec<[DVec3; 2]> {
        let moved = self.moved(items);
        let at = |v: VertexId| if moved.contains(&v) { t.transform_point3(self.pos(v)) } else { self.pos(v) };
        self.touched(items, &moved, copy).0.iter().map(|e| self.edges()[e.0].ends.map(at)).collect()
    }

    /// Transforms `items` by each of `ts`: moves them, or adds a copy for each when `copy`
    /// (XFORM-002, XFORM-006, XFORM-007). A face that would bend out of its plane is folded along
    /// new edges when `fold`, and otherwise refuses the transform, leaving the mesh as it was
    /// (XFORM-003). Returns whether the mesh changed.
    pub fn transform(&mut self, items: &Items, ts: &[DAffine3], copy: bool, fold: bool) -> Result<bool, Bent> {
        if ts.iter().all(|t| t.abs_diff_eq(DAffine3::IDENTITY, 1e-12)) {
            return Ok(false);
        }
        let moved = self.moved(items);
        let (edges, faces) = self.touched(items, &moved, copy);
        let mut parts = Vec::new();
        let mut segments = Vec::new();
        let mut folds = Vec::new();
        for t in ts {
            let at = |v: VertexId| if moved.contains(&v) { t.transform_point3(self.pos(v)) } else { self.pos(v) };
            // A mirror turns each loop the other way about the face's front.
            let flip = t.matrix3.determinant().signum();
            for &f in &faces {
                let face = &self.faces()[f.0];
                let loops: Vec<Vec<DVec3>> = std::iter::once(&face.outer).chain(&face.holes).map(|l| l.iter().map(|h| at(h.from)).collect()).collect();
                let Some(normal) = newell(&loops[0]) else { continue };
                if loops.iter().flatten().all(|&p| (p - loops[0][0]).dot(normal).abs() <= TOLERANCE) {
                    parts.push(Part { loops, normal: normal * flip, cuts: false });
                    continue;
                }
                if !fold {
                    return Err(Bent);
                }
                // Folded along the diagonals of the face's triangles, which stay flat (XFORM-003).
                for tri in self.triangles(f) {
                    let p = tri.map(at);
                    let Some(normal) = (p[1] - p[0]).cross(p[2] - p[0]).try_normalize() else { continue };
                    parts.push(Part { loops: vec![p.to_vec()], normal: normal * flip, cuts: false });
                    for i in 0..3 {
                        let (a, b) = (tri[i], tri[(i + 1) % 3]);
                        if !self.vertices()[a.0].edges.iter().any(|e| self.edges()[e.0].ends.contains(&b)) {
                            folds.push((at(a), at(b)));
                        }
                    }
                }
            }
            // A curve moved whole by a rigid or uniform transform stays a curve (MESH-015).
            let m = t.matrix3;
            let s2 = m.x_axis.length_squared();
            let similar = (m.transpose() * m).abs_diff_eq(DMat3::from_diagonal(DVec3::splat(s2)), 1e-9 * s2.max(1.0));
            let whole = |c: CurveId| {
                similar && self.edges().iter().enumerate().filter(|(_, e)| e.curve == Some(c)).all(|(i, e)| edges.contains(&EdgeId(i)) && e.ends.iter().all(|v| moved.contains(v)))
            };
            let curves: Vec<(CurveId, Curve)> = edges
                .iter()
                .filter_map(|e| self.edges()[e.0].curve)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .filter(|&c| whole(c))
                .map(|c| {
                    let old = &self.curves()[c.0];
                    (c, Curve { centre: t.transform_point3(old.centre), normal: (m * old.normal).normalize() * flip, start: m * old.start, ..old.clone() })
                })
                .collect();
            segments.push((edges.iter().map(|&e| {
                let edge = &self.edges()[e.0];
                Segment { ends: edge.ends.map(at), hidden: edge.hidden, soft: edge.soft, curve: edge.curve }
            }).collect::<Vec<_>>(), curves));
        }

        let before = self.clone();
        // Faces that lay where the result's faces lie, other than those moved away.
        let gone: HashSet<usize> = if copy { HashSet::new() } else { faces.iter().map(|f| f.0).collect() };
        if !copy {
            self.erase(&edges, &[]);
        }
        self.draw(&before, &segments, &parts, &folds, &gone);
        Ok(*self != before)
    }

    /// Adds `other`'s edges and faces, which stick to this mesh's as drawn edges do (GRP-008).
    pub fn merge(&mut self, other: &Mesh) {
        let used: BTreeSet<CurveId> = other.edges().iter().filter_map(|e| e.curve).collect();
        let curves = used.into_iter().map(|c| (c, other.curves()[c.0].clone())).collect();
        let segments = other.edges().iter().map(|e| Segment { ends: e.ends.map(|v| other.pos(v)), hidden: e.hidden, soft: e.soft, curve: e.curve }).collect();
        let parts: Vec<Part> = other
            .faces()
            .iter()
            .map(|f| Part { loops: std::iter::once(&f.outer).chain(&f.holes).map(|l| l.iter().map(|h| other.pos(h.from)).collect()).collect(), normal: f.normal, cuts: false })
            .collect();
        let before = self.clone();
        self.draw(&before, &[(segments, curves)], &parts, &[], &HashSet::new());
    }

    /// Draws `segments` with their curves and `folds`, then turns each face on them the way the
    /// part it lies in faces, and erases those in no part where no face lay `before`, other
    /// than the faces `gone`.
    fn draw(&mut self, before: &Mesh, segments: &[Drawn], parts: &[Part], folds: &[(DVec3, DVec3)], gone: &HashSet<usize>) {
        let mut drawn: Vec<(DVec3, DVec3)> = folds.to_vec();
        for (segs, curves) in segments {
            let ids: Vec<(CurveId, CurveId)> = curves.iter().map(|(old, c)| (*old, self.push_curve(c.clone()))).collect();
            for s in segs {
                let curve = s.curve.and_then(|c| ids.iter().find(|(old, _)| *old == c)).map(|x| x.1);
                for e in self.add_edge(s.ends[0], s.ends[1]) {
                    if let Some(c) = curve.filter(|_| self.edges()[e.0].curve.is_none()) {
                        self.name_curve(e, c);
                    }
                }
                drawn.push((s.ends[0], s.ends[1]));
            }
        }
        for &(a, b) in folds {
            self.add_edge(a, b);
        }

        // Each face on the drawn edges: turned the way its part faces where no face lay before,
        // or erased where it is no part and no face lay before.
        let near: HashSet<VertexId> =
            (0..self.vertices().len()).map(VertexId).filter(|&w| drawn.iter().any(|&(a, b)| on_segment(self.pos(w), a, b))).collect();
        let (mut cut, mut turn) = (Vec::new(), Vec::new());
        for g in (0..self.faces().len()).map(FaceId) {
            let face = &self.faces()[g.0];
            if !face.outer.iter().chain(face.holes.iter().flatten()).any(|h| near.contains(&h.from)) {
                continue;
            }
            let Some(t) = self.triangles(g).first().map(|t| t.map(|v| self.pos(v))) else { continue };
            let (p, normal) = ((t[0] + t[1] + t[2]) / 3.0, face.normal);
            let lay = before.faces().iter().enumerate().any(|(h, face)| {
                !gone.contains(&h)
                    && face.normal.cross(normal).length() <= 1e-9
                    && (p - before.pos(face.outer[0].from)).dot(face.normal).abs() <= TOLERANCE
                    && before.face_contains(FaceId(h), p)
            });
            match parts.iter().find(|part| part.contains(p, normal)) {
                Some(part) if !lay && normal.dot(part.normal) < 0.0 => turn.push(g),
                None if !lay => cut.push(g),
                _ => {}
            }
        }
        for g in turn {
            self.reverse(g);
        }
        self.erase(&[], &cut);
        for (segs, _) in segments {
            for s in segs.iter().filter(|s| s.hidden || s.soft) {
                for e in edges_along(self, &[(s.ends[0], s.ends[1])], |_| true) {
                    self.set_hidden(e, s.hidden);
                    self.set_soft(e, s.soft);
                }
            }
        }
        // Folds between two faces left in one plane are not needed.
        let flat = edges_along(self, folds, |e| match self.edges()[e.0].faces[..] {
            [a, b] => self.faces()[a.0].normal.dot(self.faces()[b.0].normal) >= 1.0 - 1e-9,
            _ => false,
        });
        self.erase(&flat, &[]);
    }
}

impl Definition {
    /// Transforms `items` by each of `ts` as `Mesh::transform` does; an instance is transformed by
    /// changing its transform, and copied as another instance of its definition (GRP-009).
    pub fn transform(&mut self, items: &Items, ts: &[DAffine3], copy: bool, fold: bool) -> Result<bool, Bent> {
        let geometry = !(items.vertices.is_empty() && items.edges.is_empty() && items.faces.is_empty());
        let changed = geometry && self.mesh.transform(items, ts, copy, fold)?;
        if items.instances.is_empty() && (copy || items.sections.is_empty()) || ts.iter().all(|t| t.abs_diff_eq(DAffine3::IDENTITY, 1e-12)) {
            return Ok(changed);
        }
        if !copy {
            for &i in &items.sections {
                self.sections[i] = self.sections[i].mapped(&ts[0]);
            }
        }
        if copy {
            for t in ts {
                let copies: Vec<Instance> = items.instances.iter().map(|&i| Instance { transform: *t * self.instances[i].transform, ..self.instances[i].clone() }).collect();
                self.instances.extend(copies);
            }
        } else {
            for &i in &items.instances {
                self.instances[i].transform = ts[0] * self.instances[i].transform;
            }
        }
        Ok(true)
    }
}
