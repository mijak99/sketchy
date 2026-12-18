//! What the Select and Lasso tools pick, and how it changes the selection (spec: selection.md).

use std::collections::{BTreeSet, HashSet};
use std::iter::once;

use glam::{DAffine3, DVec2, DVec3};
use robust::{Coord, orient2d};

use crate::camera::Camera;
use crate::inference::ray_face;
use crate::mesh::{EdgeId, FaceId, Mesh, TOLERANCE, VertexId, inside};
use crate::model::Definition;
use crate::pushpull::edges_along;
use crate::transform::Items;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Entity {
    Edge(EdgeId),
    Face(FaceId),
    /// An instance in the definition being edited, by its index there (GRP-004).
    Instance(usize),
    /// A section plane in the definition being edited, by its index there (SCN-008).
    Section(usize),
}

pub type Selection = BTreeSet<Entity>;

/// How picked entities change the selection (SEL-003).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Replace,
    Add,
    Toggle,
    Remove,
}

pub fn apply(sel: &mut Selection, op: Op, picked: impl IntoIterator<Item = Entity>) {
    if op == Op::Replace {
        sel.clear();
    }
    for e in picked {
        match op {
            Op::Replace | Op::Add => {
                sel.insert(e);
            }
            Op::Remove => {
                sel.remove(&e);
            }
            Op::Toggle => {
                if !sel.remove(&e) {
                    sel.insert(e);
                }
            }
        }
    }
}

/// A double-click's pick: a face with its edges, or an edge with its faces (SEL-005).
pub fn with_neighbours(mesh: &Mesh, e: Entity) -> Vec<Entity> {
    match e {
        Entity::Face(f) => {
            let face = &mesh.faces()[f.0];
            once(e).chain(face.outer.iter().chain(face.holes.iter().flatten()).map(|h| Entity::Edge(h.edge))).collect()
        }
        Entity::Edge(x) => once(e).chain(mesh.edges()[x.0].faces.iter().map(|&f| Entity::Face(f))).collect(),
        Entity::Instance(_) | Entity::Section(_) => vec![e],
    }
}

/// A triple-click's pick: every edge and face connected to `e` through shared vertices (SEL-005).
pub fn connected(mesh: &Mesh, e: Entity) -> Vec<Entity> {
    let start = match e {
        Entity::Edge(x) => mesh.edges()[x.0].ends[0],
        Entity::Face(f) => mesh.faces()[f.0].outer[0].from,
        Entity::Instance(_) | Entity::Section(_) => return vec![e],
    };
    let (mut seen, mut stack, mut edges) = (HashSet::from([start]), vec![start], BTreeSet::new());
    while let Some(v) = stack.pop() {
        for &x in &mesh.vertices()[v.0].edges {
            if edges.insert(x) {
                stack.extend(mesh.edges()[x.0].ends.into_iter().filter(|&w| seen.insert(w)));
            }
        }
    }
    let faces: BTreeSet<FaceId> = edges.iter().flat_map(|x| mesh.edges()[x.0].faces.iter().copied()).collect();
    edges.into_iter().map(Entity::Edge).chain(faces.into_iter().map(Entity::Face)).collect()
}

/// What `items` of `before` became in `after` once transformed by `t`, or their last copies
/// when `copy` (SEL-009): the edges along where their edges went, the faces holding where their
/// faces' insides went, and the instances moved or copied.
pub fn transformed(before: &Definition, after: &Definition, items: &Items, t: &DAffine3, copy: bool) -> Selection {
    let (b, a) = (&before.mesh, &after.mesh);
    let segments: Vec<(DVec3, DVec3)> = items.edges.iter().map(|e| b.edges()[e.0].ends.map(|v| t.transform_point3(b.pos(v)))).map(|[p, q]| (p, q)).collect();
    let mut out: Selection = edges_along(a, &segments, |_| true).into_iter().map(Entity::Edge).collect();
    let normal_to = t.matrix3.inverse().transpose();
    for &f in &items.faces {
        let Some(tri) = b.triangles(f).first().map(|tri| tri.map(|v| b.pos(v))) else { continue };
        let (p, n) = (t.transform_point3((tri[0] + tri[1] + tri[2]) / 3.0), (normal_to * b.faces()[f.0].normal).normalize());
        let found = (0..a.faces().len()).map(FaceId).find(|&g| {
            let face = &a.faces()[g.0];
            face.normal.cross(n).length() <= 1e-9 && (p - a.pos(face.outer[0].from)).dot(face.normal).abs() <= TOLERANCE && a.face_contains(g, p)
        });
        out.extend(found.map(Entity::Face));
    }
    let n = after.instances.len();
    match copy {
        true => out.extend((n - items.instances.len()..n).map(Entity::Instance)),
        false => out.extend(items.instances.iter().map(|&i| Entity::Instance(i))),
    }
    if !copy {
        out.extend(items.sections.iter().map(|&i| Entity::Section(i)));
    }
    out
}

/// Every edge that is not hidden, and every face (SEL-007).
pub fn all(mesh: &Mesh) -> Selection {
    let edges = (0..mesh.edges().len()).filter(|&e| !mesh.edges()[e].hidden).map(|e| Entity::Edge(EdgeId(e)));
    edges.chain((0..mesh.faces().len()).map(|f| Entity::Face(FaceId(f)))).collect()
}

/// What a selection box or lasso picks (SEL-004, SEL-006): with `crossing` false the entities
/// wholly inside `polygon`, else those inside or crossing it. The polygon is in normalised device
/// coordinates, and `t` places the mesh in the model. Hidden edges are never picked.
pub fn within(mesh: &Mesh, t: &DAffine3, camera: &Camera, aspect: f64, polygon: &[DVec2], crossing: bool) -> Vec<Entity> {
    let pos = |v: VertexId| t.transform_point3(mesh.pos(v));
    let poly: Vec<Coord<f64>> = polygon.iter().map(|p| Coord { x: p.x, y: p.y }).collect();
    let coord = |p: DVec2| Coord { x: p.x, y: p.y };
    let near = camera.distance() * 1e-6;
    let depth = |p: DVec3| if camera.perspective { (p - camera.eye).dot(camera.forward()) } else { f64::INFINITY };
    let inside_poly = |p: DVec3| depth(p) > near && inside(coord(camera.project(p, aspect)), poly.clone());
    // The edge's part in front of the eye, on screen.
    let crosses = |a: DVec3, b: DVec3| -> bool {
        let (da, db) = (depth(a), depth(b));
        if da <= near && db <= near {
            return false;
        }
        let clip = |p: DVec3, q: DVec3, dp: f64, dq: f64| if dp > near { p } else { p + (q - p) * ((near - dp) / (dq - dp)) };
        let (a, b) = (clip(a, b, da, db), clip(b, a, db, da));
        let (a, b) = (coord(camera.project(a, aspect)), coord(camera.project(b, aspect)));
        inside(a, poly.clone()) || (0..poly.len()).any(|i| segments_cross(a, b, poly[i], poly[(i + 1) % poly.len()]))
    };
    let mut out = Vec::new();
    for (i, e) in mesh.edges().iter().enumerate().filter(|(_, e)| !e.hidden) {
        let [a, b] = e.ends.map(pos);
        if if crossing { crosses(a, b) } else { inside_poly(a) && inside_poly(b) } {
            out.push(Entity::Edge(EdgeId(i)));
        }
    }
    let (o, d) = camera.ray(polygon[0], aspect);
    let inv = t.inverse();
    let (o, d) = (inv.transform_point3(o), inv.transform_vector3(d));
    for (i, f) in mesh.faces().iter().enumerate() {
        let picked = if crossing {
            let mut loops = once(&f.outer).chain(&f.holes).flatten();
            loops.any(|h| crosses(pos(h.from), pos(mesh.to(*h))))
                || ray_face(mesh, FaceId(i), o, d).is_some_and(|t| !camera.perspective || t > 0.0)
        } else {
            f.outer.iter().all(|h| inside_poly(pos(h.from)))
        };
        if picked {
            out.push(Entity::Face(FaceId(i)));
        }
    }
    out
}

/// Whether segments a-b and c-d cross.
fn segments_cross(a: Coord<f64>, b: Coord<f64>, c: Coord<f64>, d: Coord<f64>) -> bool {
    let apart = |x: f64, y: f64| (x > 0.0 && y < 0.0) || (x < 0.0 && y > 0.0);
    apart(orient2d(a, b, c), orient2d(a, b, d)) && apart(orient2d(c, d, a), orient2d(c, d, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    // SEL-003
    #[test]
    fn sel_003_ops_replace_add_toggle_remove() {
        let [a, b, c] = [0, 1, 2].map(|i| Entity::Edge(EdgeId(i)));
        let mut s = Selection::from([a, b]);
        apply(&mut s, Op::Toggle, [b, c]);
        assert_eq!(s, Selection::from([a, c]));
        apply(&mut s, Op::Add, [b]);
        assert_eq!(s, Selection::from([a, b, c]));
        apply(&mut s, Op::Remove, [a, c]);
        assert_eq!(s, Selection::from([b]));
        apply(&mut s, Op::Replace, [c]);
        assert_eq!(s, Selection::from([c]));
        apply(&mut s, Op::Replace, []);
        assert!(s.is_empty());
    }
}
