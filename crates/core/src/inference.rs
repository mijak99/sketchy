//! The inference engine: turns the cursor into a precise point (spec: inference.md, design: interaction.md).

use glam::{DAffine3, DVec2, DVec3};

use crate::bvh::{Bvh, line_hits_box};
use crate::camera::Camera;
use crate::guide::GuideItem;
use crate::mesh::{Edge, EdgeId, FaceId, Mesh, TOLERANCE};
use crate::select::Entity;

/// How near the cursor, in pixels, an inference must be.
pub const RADIUS_PX: f64 = 10.0;
/// How long, in seconds, the cursor hovers an edge or a point to make it the reference.
pub const DWELL: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Endpoint,
    Midpoint,
    Intersection,
    GuidePoint,
    OnEdge,
    OnFace,
    /// Along axis 0, 1 or 2 (red, green, blue) from the reference point.
    Axis(usize),
    Parallel,
    Perpendicular,
    /// Along axis 0, 1 or 2 from the hovered point.
    FromPoint(usize),
    /// On a guide line.
    OnGuide,
    /// No inference: a point on the ground, or on a plane facing the camera.
    Free,
}

impl Kind {
    /// The tooltip shown at the cursor (modeler-ux.md, Inference).
    pub fn tooltip(self) -> &'static str {
        match self {
            Kind::Endpoint => "Endpoint",
            Kind::Midpoint => "Midpoint",
            Kind::Intersection => "Intersection",
            Kind::GuidePoint => "Guide Point",
            Kind::OnEdge => "On Edge",
            Kind::OnFace => "On Face",
            Kind::Axis(0) => "On Red Axis",
            Kind::Axis(1) => "On Green Axis",
            Kind::Axis(_) => "On Blue Axis",
            Kind::Parallel => "Parallel to Edge",
            Kind::Perpendicular => "Perpendicular to Edge",
            Kind::FromPoint(_) => "From Point",
            Kind::OnGuide => "On Guide",
            Kind::Free => "",
        }
    }
}

/// A line showing a linear inference, from where it starts to the inferred point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    pub from: DVec3,
    pub to: DVec3,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Inference {
    pub point: DVec3,
    pub kind: Kind,
    pub guides: Vec<Guide>,
    /// The unit direction of the edge or guide line the point is on: On Edge, Midpoint or On Guide.
    pub along: Option<DVec3>,
    /// Held by Shift, Alt or an arrow key.
    pub locked: bool,
    /// What holding Shift would lock.
    lockable: Option<Lock>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Line {
    origin: DVec3,
    /// Unit vector.
    dir: DVec3,
    kind: Kind,
}

impl Line {
    fn guide(&self, to: DVec3) -> Guide {
        Guide { from: self.origin, to, kind: self.kind }
    }

    fn along(&self) -> Option<DVec3> {
        matches!(self.kind, Kind::OnEdge | Kind::OnGuide).then_some(self.dir)
    }

    fn project(&self, p: DVec3) -> DVec3 {
        self.origin + self.dir * (p - self.origin).dot(self.dir)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Lock {
    Line(Line),
    Plane { origin: DVec3, normal: DVec3 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow {
    Right,
    Left,
    Up,
    Down,
}

/// The cursor in the viewport.
pub struct Probe<'a> {
    pub camera: &'a Camera,
    pub aspect: f64,
    /// The viewport's height in pixels.
    pub height_px: f64,
    /// The cursor in normalised device coordinates.
    pub ndc: DVec2,
}

impl Probe<'_> {
    /// Distance on screen from the cursor to `p`, in pixels; `None` behind the camera.
    fn px(&self, p: DVec3) -> Option<f64> {
        let c = self.camera;
        if c.perspective && (p - c.eye).dot(c.forward()) <= 0.0 {
            return None;
        }
        let d = (c.project(p, self.aspect) - self.ndc) * DVec2::new(self.aspect, 1.0) * (self.height_px / 2.0);
        Some(d.length())
    }

    /// The model length of `RADIUS_PX` at `depth` along the cursor's ray.
    fn radius(&self, depth: f64) -> f64 {
        RADIUS_PX * self.camera.view_height(depth.max(0.0)) / self.height_px
    }
}

/// Spatial index of one mesh's edges and faces, rebuilt when an edit to the mesh commits.
#[derive(Clone, Debug, Default)]
pub struct MeshIndex {
    edges: Bvh,
    faces: Bvh,
}

impl MeshIndex {
    pub fn new(mesh: &Mesh) -> Self {
        let bounds = |pts: &mut dyn Iterator<Item = DVec3>| {
            pts.fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(lo, hi), p| (lo.min(p), hi.max(p)))
        };
        let edges: Vec<_> = mesh.edges().iter().map(|e| bounds(&mut e.ends.iter().map(|&v| mesh.pos(v)))).collect();
        let faces: Vec<_> = mesh.faces().iter().map(|f| bounds(&mut f.outer.iter().map(|h| mesh.pos(h.from)))).collect();
        Self { edges: Bvh::new(&edges), faces: Bvh::new(&faces) }
    }
}

/// A mesh with its index, placed in the model by `transform` (GRP-010).
#[derive(Clone, Copy, Debug)]
pub struct Placed<'a> {
    pub mesh: &'a Mesh,
    pub index: &'a MeshIndex,
    pub transform: DAffine3,
}

impl<'a> Placed<'a> {
    /// A mesh at the model's origin.
    pub fn new(mesh: &'a Mesh, index: &'a MeshIndex) -> Self {
        Self { mesh, index, transform: DAffine3::IDENTITY }
    }

    fn pos(&self, v: crate::mesh::VertexId) -> DVec3 {
        self.transform.transform_point3(self.mesh.pos(v))
    }

    /// Face `f`'s normal in the model.
    fn normal(&self, f: FaceId) -> DVec3 {
        (self.transform.matrix3.inverse().transpose() * self.mesh.faces()[f.0].normal).normalize()
    }

    /// The model-aligned box holding the box `lo`..`hi` of the mesh.
    fn model_box(&self, lo: DVec3, hi: DVec3) -> (DVec3, DVec3) {
        let m = self.transform.matrix3;
        let half = DVec3::new(m.row(0).abs().dot((hi - lo) / 2.0), m.row(1).abs().dot((hi - lo) / 2.0), m.row(2).abs().dot((hi - lo) / 2.0));
        let c = self.transform.transform_point3((lo + hi) / 2.0);
        (c - half, c + half)
    }
}

/// An edge of one of the placed meshes: the mesh's position in the list, and the edge.
type PlacedEdge = (usize, EdgeId);

/// An edge hovered as the reference for parallel and perpendicular inferences.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RefEdge {
    a: DVec3,
    b: DVec3,
    /// The plane perpendiculars lie in: the edge's face, else the ground.
    normal: Option<DVec3>,
}

impl RefEdge {
    fn dir(&self) -> DVec3 {
        (self.b - self.a).normalize()
    }

    fn perpendicular(&self) -> Option<DVec3> {
        self.normal.map(|n| self.dir().cross(n).normalize())
    }
}

/// The inference state of one tool operation.
#[derive(Clone, Debug, Default)]
pub struct Engine {
    /// The tool's reference point, where the current line or move started.
    pub reference: Option<DVec3>,
    /// The guides shown, in model coordinates (GUIDE-003).
    pub guides: Vec<GuideItem>,
    /// The drawing axes, whose columns are the red, green and blue directions (AXES-003).
    pub axes: DAffine3,
    lock: Option<Lock>,
    arrow: Option<Arrow>,
    ref_edge: Option<RefEdge>,
    ref_point: Option<DVec3>,
    hover_edge: Option<(RefEdge, f64)>,
    hover_point: Option<(DVec3, f64)>,
}

/// What lies under the cursor.
struct Scene<'a> {
    parts: &'a [Placed<'a>],
    /// Each part's transform from the model back to its mesh.
    inverse: Vec<DAffine3>,
    probe: &'a Probe<'a>,
    o: DVec3,
    d: DVec3,
    /// Where the visible part of the ray starts: the eye in perspective, the far side of the view in parallel.
    t0: f64,
}

impl<'a> Scene<'a> {
    fn new(parts: &'a [Placed<'a>], probe: &'a Probe<'a>) -> Self {
        let (o, d) = probe.camera.ray(probe.ndc, probe.aspect);
        let t0 = if probe.camera.perspective { 0.0 } else { f64::NEG_INFINITY };
        let inverse = parts.iter().map(|p| p.transform.inverse()).collect();
        Scene { parts, inverse, probe, o, d, t0 }
    }

    fn ends(&self, (k, e): PlacedEdge) -> [DVec3; 2] {
        let p = &self.parts[k];
        p.mesh.edges()[e.0].ends.map(|v| p.pos(v))
    }

    /// The line o + t·d in part `k`'s coordinates, with the same parameter t.
    fn local(&self, k: usize, o: DVec3, d: DVec3) -> (DVec3, DVec3) {
        (self.inverse[k].transform_point3(o), self.inverse[k].transform_vector3(d))
    }

    /// The nearest face the ray hits, its part and where.
    fn face_hit(&self) -> Option<((usize, FaceId), DVec3)> {
        let t0 = self.t0;
        let mut best: Option<(f64, (usize, FaceId))> = None;
        let pad = DVec3::splat(TOLERANCE);
        for (k, part) in self.parts.iter().enumerate() {
            let (o, d) = self.local(k, self.o, self.d);
            part.index.faces.query(
                |lo, hi| line_hits_box(o, d, lo - pad, hi + pad, t0, f64::INFINITY),
                |f| {
                    if let Some(t) = ray_face(part.mesh, FaceId(f), o, d)
                        && t >= t0
                        && best.is_none_or(|(bt, _)| t < bt)
                    {
                        best = Some((t, (k, FaceId(f))));
                    }
                },
            );
        }
        best.map(|(t, f)| (f, self.o + self.d * t))
    }

    /// Whether a face hides `p` from the camera.
    fn occluded(&self, p: DVec3) -> bool {
        let c = self.probe.camera;
        let o = if c.perspective { c.eye } else { p - c.forward() * 2e8 };
        let v = p - o;
        let pad = DVec3::splat(TOLERANCE);
        let mut hidden = false;
        for (k, part) in self.parts.iter().enumerate() {
            let (lo_o, lo_v) = self.local(k, o, v);
            part.index.faces.query(
                |lo, hi| line_hits_box(lo_o, lo_v, lo - pad, hi + pad, 0.0, 1.0),
                |f| {
                    hidden |= ray_face(part.mesh, FaceId(f), lo_o, lo_v)
                        .is_some_and(|t| t > 0.0 && t < 1.0 && (o + v * t).distance(p) > TOLERANCE);
                },
            );
        }
        hidden
    }

    /// Edges whose boxes come within the cursor's radius.
    fn near_edges(&self) -> Vec<PlacedEdge> {
        let (o, d, t0) = (self.o, self.d, self.t0);
        let mut out = Vec::new();
        for (k, part) in self.parts.iter().enumerate() {
            part.index.edges.query(
                |lo, hi| {
                    let (lo, hi) = part.model_box(lo, hi);
                    let r = self.probe.radius((((lo + hi) / 2.0) - o).dot(d) + (hi - lo).length() / 2.0);
                    line_hits_box(o, d, lo - DVec3::splat(r), hi + DVec3::splat(r), t0, f64::INFINITY)
                },
                |e| {
                    if !part.mesh.edges()[e].hidden {
                        out.push((k, EdgeId(e)));
                    }
                },
            );
        }
        out
    }

    /// The parameter of the point of line p + s·u that shows nearest the cursor on screen:
    /// where the line meets the plane of rays through the screen perpendicular from the cursor
    /// to the line's image. `None` when the line shows as a point.
    fn screen_nearest(&self, p: DVec3, u: DVec3) -> Option<f64> {
        screen_nearest(self.probe, p, u)
    }

    /// The visible point on one of `edges` nearest the cursor within the radius.
    fn edge_point(&self, edges: &[PlacedEdge]) -> Option<(f64, DVec3, PlacedEdge)> {
        edges
            .iter()
            .filter_map(|&e| {
                let [a, b] = self.ends(e);
                let s = self.screen_nearest(a, b - a).map_or(0.0, |s| s.clamp(0.0, 1.0));
                let p = a + (b - a) * s;
                let px = self.probe.px(p)?;
                (px <= RADIUS_PX).then_some((px, p, e))
            })
            .filter(|c| !self.occluded(c.1))
            .min_by(|x, y| x.0.total_cmp(&y.0))
    }
}

/// The parameter of the point of line p + s·u that shows nearest the cursor on screen: where the
/// line meets the plane of rays through the screen perpendicular from the cursor to the line's
/// image. `None` when the line shows as a point.
pub fn screen_nearest(probe: &Probe, p: DVec3, u: DVec3) -> Option<f64> {
    let c = probe.camera;
    let (o, d) = c.ray(probe.ndc, probe.aspect);
    let f = c.forward();
    let image = if c.perspective { (p - c.eye).cross(u).cross(f) } else { u - f * u.dot(f) };
    let n = d.cross(f.cross(image));
    let den = u.dot(n);
    (den.abs() > 1e-12 * u.length() * n.length()).then(|| (o - p).dot(n) / den)
}

/// The parameters of the closest points of lines p + s·u and o + t·d; `None` when parallel.
fn closest(p: DVec3, u: DVec3, o: DVec3, d: DVec3) -> Option<(f64, f64)> {
    let w = p - o;
    let (a, b, c, e, f) = (u.dot(u), u.dot(d), d.dot(d), u.dot(w), d.dot(w));
    let den = a * c - b * b;
    (den > 1e-12 * a * c).then(|| ((b * f - c * e) / den, (a * f - b * e) / den))
}

/// Where a line meets segment a-b, within the tolerance.
fn meet_segment(l: &Line, a: DVec3, b: DVec3) -> Option<DVec3> {
    let (s, t) = closest(a, b - a, l.origin, l.dir)?;
    let p = a + (b - a) * s;
    ((0.0..=1.0).contains(&s) && p.distance(l.origin + l.dir * t) <= TOLERANCE).then_some(p)
}

/// Where two lines cross, within the tolerance.
fn meet_lines(l: &Line, m: &Line) -> Option<DVec3> {
    let (s, t) = closest(l.origin, l.dir, m.origin, m.dir)?;
    let (p, q) = (l.origin + l.dir * s, m.origin + m.dir * t);
    (p.distance(q) <= TOLERANCE).then_some(p)
}

/// The ray parameter where o + t·d meets face `f`.
pub(crate) fn ray_face(mesh: &Mesh, f: FaceId, o: DVec3, d: DVec3) -> Option<f64> {
    let face = &mesh.faces()[f.0];
    let den = d.dot(face.normal);
    if den.abs() <= 1e-12 * d.length() {
        return None;
    }
    let t = (mesh.pos(face.outer[0].from) - o).dot(face.normal) / den;
    mesh.face_contains(f, o + d * t).then_some(t)
}

fn nearest<T>(v: Vec<(f64, T)>) -> Option<T> {
    v.into_iter().min_by(|x, y| x.0.total_cmp(&y.0)).map(|x| x.1)
}

/// The point navigation pivots on: the nearest face the cursor's ray hits, else the nearest
/// visible point on an edge within the cursor's radius.
pub fn pick(parts: &[Placed], probe: &Probe) -> Option<DVec3> {
    let s = Scene::new(parts, probe);
    s.face_hit().map(|h| h.1).or_else(|| s.edge_point(&s.near_edges()).map(|c| c.1))
}

/// The entity under the cursor and the position of its mesh in `parts` (SEL-002): the nearest
/// visible edge within the radius for which `edge_ok` holds, else the nearest face the ray hits.
/// Hidden edges are never picked.
pub fn pick_entity(parts: &[Placed], probe: &Probe, edge_ok: impl Fn(&Edge) -> bool) -> Option<(usize, Entity)> {
    let s = Scene::new(parts, probe);
    let near: Vec<PlacedEdge> = s.near_edges().into_iter().filter(|&(k, e)| edge_ok(&parts[k].mesh.edges()[e.0])).collect();
    s.edge_point(&near).map(|c| (c.2.0, Entity::Edge(c.2.1))).or_else(|| s.face_hit().map(|h| (h.0.0, Entity::Face(h.0.1))))
}

impl Engine {
    /// The inference for the cursor. `time`, in seconds, times hovering for the references.
    pub fn infer(&mut self, parts: &[Placed], probe: &Probe, time: f64) -> Inference {
        let s = Scene::new(parts, probe);
        let near = s.near_edges();
        let points: Vec<(f64, _)> = near
            .iter()
            .flat_map(|&e| {
                let [a, b] = s.ends(e);
                [(a, Kind::Endpoint, None), (b, Kind::Endpoint, None), ((a + b) / 2.0, Kind::Midpoint, (b - a).try_normalize())]
            })
            .chain(self.guides.iter().filter_map(|g| if let GuideItem::Point(p) = *g { Some((p, Kind::GuidePoint, None)) } else { None }))
            .filter_map(|(p, k, along)| Some((probe.px(p)?, (p, k, along))))
            // Guides show through faces, so a guide point is never hidden.
            .filter(|&(px, (p, k, _))| px <= RADIUS_PX && (k == Kind::GuidePoint || !s.occluded(p)))
            .collect();
        let edge = s.edge_point(&near);
        let lines = self.lines();
        let linear: Vec<(f64, (DVec3, Line))> = lines
            .iter()
            .filter_map(|l| {
                let p = l.origin + l.dir * s.screen_nearest(l.origin, l.dir)?;
                Some((probe.px(p)?, (p, *l)))
            })
            .filter(|c| c.0 <= RADIUS_PX)
            .collect();
        let within = |p: DVec3| probe.px(p).filter(|&px| px <= RADIUS_PX);
        let crossings: Vec<(f64, (DVec3, Line))> = linear
            .iter()
            .flat_map(|(_, (_, l))| near.iter().filter_map(|&e| meet_segment(l, s.ends(e)[0], s.ends(e)[1]).map(|p| (p, *l))))
            .filter_map(|(p, l)| Some((within(p)?, (p, l))))
            .filter(|c| !s.occluded(c.1.0))
            .collect();
        let pairs: Vec<(f64, (DVec3, Line, Line))> = linear
            .iter()
            .enumerate()
            .flat_map(|(i, (_, (_, l)))| linear[i + 1..].iter().filter_map(move |(_, (_, m))| meet_lines(l, m).map(|p| (p, *l, *m))))
            .filter_map(|c| Some((within(c.0)?, c)))
            .collect();
        let point = nearest(points);
        let crossing = nearest(crossings);
        let snapped = point.map(|p| p.0).or(crossing.map(|c| c.0)).or(edge.map(|e| e.1));

        let mut inf = if let Some(lock) = self.lock {
            // A point under the cursor moves the locked point level with it.
            let (point, kind, guides, along) = match lock {
                Lock::Line(l) => {
                    let p = snapped.map(|q| l.project(q)).or_else(|| s.screen_nearest(l.origin, l.dir).map(|t| l.origin + l.dir * t));
                    let p = p.unwrap_or(l.origin);
                    // Off its point or edge, a direction locked from one is no inference of its own.
                    let kind = match l.kind {
                        Kind::Endpoint | Kind::Midpoint | Kind::Intersection | Kind::GuidePoint | Kind::OnEdge => Kind::Free,
                        k => k,
                    };
                    (p, kind, vec![Guide { from: l.origin, to: p, kind }], Line { kind, ..l }.along())
                }
                Lock::Plane { origin, normal } => {
                    let p = match snapped {
                        Some(q) => q - normal * (q - origin).dot(normal),
                        None if s.d.dot(normal).abs() > 1e-12 => s.o + s.d * ((origin - s.o).dot(normal) / s.d.dot(normal)),
                        None => origin,
                    };
                    (p, Kind::OnFace, Vec::new(), None)
                }
            };
            Inference { point, kind, guides, along, locked: true, lockable: None }
        } else if let Some((p, kind, along)) = point {
            Inference { along, ..self.point_inference(p, kind, &lines, None) }
        } else if let Some((p, l)) = crossing {
            self.point_inference(p, Kind::Intersection, &lines, Some(l))
        } else if let Some((_, p, e)) = edge {
            let [a, b] = s.ends(e);
            let l = Line { origin: a, dir: (b - a).normalize(), kind: Kind::OnEdge };
            Inference { point: p, kind: Kind::OnEdge, guides: Vec::new(), along: l.along(), locked: false, lockable: Some(Lock::Line(l)) }
        } else if let Some((p, l, m)) = nearest(pairs) {
            Inference { point: p, kind: l.kind, guides: vec![l.guide(p), m.guide(p)], along: l.along(), locked: false, lockable: Some(Lock::Line(l)) }
        } else if let Some((p, l)) = nearest(linear) {
            Inference { point: p, kind: l.kind, guides: vec![l.guide(p)], along: l.along(), locked: false, lockable: Some(Lock::Line(l)) }
        } else if let Some(((k, f), p)) = s.face_hit() {
            let lock = Lock::Plane { origin: p, normal: parts[k].normal(f) };
            Inference { point: p, kind: Kind::OnFace, guides: Vec::new(), along: None, locked: false, lockable: Some(lock) }
        } else {
            Inference { point: self.free(&s), kind: Kind::Free, guides: Vec::new(), along: None, locked: false, lockable: None }
        };
        if inf.locked && self.arrow.is_some() {
            inf.lockable = self.lock;
        }

        let hovered_edge = edge.map(|(_, _, e)| {
            let [a, b] = s.ends(e);
            let face = parts[e.0].mesh.edges()[e.1.0].faces.first().map(|&f| parts[e.0].normal(f));
            let vertical = (b - a).normalize().z.abs() > 1.0 - 1e-9;
            RefEdge { a, b, normal: face.or((!vertical).then_some(DVec3::Z)) }
        });
        let hovered_point = matches!(inf.kind, Kind::Endpoint | Kind::Midpoint | Kind::Intersection).then_some(inf.point);
        self.dwell(hovered_edge, hovered_point, time);
        inf
    }

    /// A point inference, with the linear inferences it also lies on.
    fn point_inference(&self, p: DVec3, kind: Kind, lines: &[Line], on: Option<Line>) -> Inference {
        let mut aligned: Vec<Line> = on.into_iter().collect();
        aligned.extend(lines.iter().filter(|l| l.project(p).distance(p) <= TOLERANCE && Some(**l) != on));
        let lock = aligned.first().copied().or_else(|| {
            let r = self.reference?;
            (r.distance(p) > TOLERANCE).then(|| Line { origin: r, dir: (p - r).normalize(), kind })
        });
        Inference {
            point: p,
            kind,
            guides: aligned.iter().map(|l| l.guide(p)).collect(),
            along: None,
            locked: false,
            lockable: lock.map(Lock::Line),
        }
    }

    /// The red, green and blue directions.
    fn directions(&self) -> [DVec3; 3] {
        let m = self.axes.matrix3;
        [m.x_axis, m.y_axis, m.z_axis]
    }

    /// Every linear inference: the axes and the reference edge's directions from the
    /// reference point, the axes from the hovered point, and the guide lines.
    fn lines(&self) -> Vec<Line> {
        let mut out = Vec::new();
        let axes = self.directions();
        let along_axis = |v: DVec3| axes.iter().any(|a| a.cross(v).length() < 1e-9);
        if let Some(r) = self.reference {
            out.extend((0..3).map(|k| Line { origin: r, dir: axes[k], kind: Kind::Axis(k) }));
            if let Some(e) = self.ref_edge {
                let (par, perp) = (e.dir(), e.perpendicular());
                if !along_axis(par) {
                    out.push(Line { origin: r, dir: par, kind: Kind::Parallel });
                }
                if let Some(p) = perp.filter(|&p| !along_axis(p)) {
                    out.push(Line { origin: r, dir: p, kind: Kind::Perpendicular });
                }
            }
        }
        if let Some(q) = self.ref_point
            && self.reference.is_none_or(|r| r.distance(q) > TOLERANCE)
        {
            out.extend((0..3).map(|k| Line { origin: q, dir: axes[k], kind: Kind::FromPoint(k) }));
        }
        for g in &self.guides {
            let GuideItem::Line { origin, dir } = *g else { continue };
            let guide = Line { origin, dir, kind: Kind::OnGuide };
            // Of two lines in one place the cursor is as near to both, so only one may stay: a line
            // through the reference point, else the guide.
            let same = |l: &Line| l.dir.cross(dir).length() < 1e-9 && guide.project(l.origin).distance(l.origin) <= TOLERANCE;
            out.retain(|l| !(matches!(l.kind, Kind::FromPoint(_)) && same(l)));
            if !out.iter().any(same) {
                out.push(guide);
            }
        }
        out
    }

    /// The ground where the ray meets it in front of the camera, else the plane through the
    /// reference point (or the camera's target) facing the camera.
    fn free(&self, s: &Scene) -> DVec3 {
        let c = s.probe.camera;
        let t = -s.o.z / s.d.z;
        if s.d.z != 0.0 && t > s.t0 {
            return s.o + s.d * t;
        }
        let (q, f) = (self.reference.unwrap_or(c.target), c.forward());
        s.o + s.d * ((q - s.o).dot(f) / s.d.dot(f))
    }

    fn dwell(&mut self, edge: Option<RefEdge>, point: Option<DVec3>, time: f64) {
        match (edge, self.hover_edge) {
            (Some(e), Some((h, since))) if h == e => {
                if time - since >= DWELL {
                    self.ref_edge = Some(e);
                }
            }
            (e, _) => self.hover_edge = e.map(|e| (e, time)),
        }
        match (point, self.hover_point) {
            (Some(p), Some((h, since))) if h.distance(p) <= TOLERANCE => {
                if time - since >= DWELL {
                    self.ref_point = Some(p);
                }
            }
            (p, _) => self.hover_point = p.map(|p| (p, time)),
        }
    }

    /// Shift (or Alt in Line) pressed: locks the inference the cursor has.
    pub fn hold(&mut self, inf: &Inference) {
        if self.arrow.is_none() {
            self.lock = inf.lockable;
        }
    }

    /// Shift (or Alt) released: frees a lock it made.
    pub fn release(&mut self) {
        if self.arrow.is_none() {
            self.lock = None;
        }
    }

    /// An arrow key: locks the red, green or blue axis, or (down) whichever of parallel and
    /// perpendicular to the reference edge is nearer the direction to `toward`.
    /// The same arrow again frees the lock.
    pub fn arrow(&mut self, arrow: Arrow, toward: DVec3) {
        if self.arrow == Some(arrow) {
            self.clear_locks();
            return;
        }
        let Some(r) = self.reference else { return };
        let axes = self.directions();
        let line = match arrow {
            Arrow::Right => Line { origin: r, dir: axes[0], kind: Kind::Axis(0) },
            Arrow::Left => Line { origin: r, dir: axes[1], kind: Kind::Axis(1) },
            Arrow::Up => Line { origin: r, dir: axes[2], kind: Kind::Axis(2) },
            Arrow::Down => {
                let Some(e) = self.ref_edge else { return };
                let v = toward - r;
                match e.perpendicular() {
                    Some(p) if p.dot(v).abs() > e.dir().dot(v).abs() => Line { origin: r, dir: p, kind: Kind::Perpendicular },
                    _ => Line { origin: r, dir: e.dir(), kind: Kind::Parallel },
                }
            }
        };
        // A direction along an axis shows as that axis (INF-005).
        let kind = (0..3).find(|&k| axes[k].cross(line.dir).length() < 1e-9).map_or(line.kind, Kind::Axis);
        self.lock = Some(Lock::Line(Line { kind, ..line }));
        self.arrow = Some(arrow);
    }

    pub fn clear_locks(&mut self) {
        self.lock = None;
        self.arrow = None;
    }
}
