//! Surface mesh of vertices, edges and planar faces with holes (docs/design/surface-mesh.md).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::iter::once;

use std::f64::consts::TAU;

use glam::{DAffine3, DQuat, DVec3};
use robust::{Coord, orient2d};

/// Points closer than this, in millimetres, are the same point.
pub const TOLERANCE: f64 = 0.001;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct VertexId(pub usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EdgeId(pub usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FaceId(pub usize);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vertex {
    pub pos: DVec3,
    pub edges: Vec<EdgeId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub ends: [VertexId; 2],
    pub faces: Vec<FaceId>,
    /// Not drawn, picked or inferred (MESH-014).
    pub hidden: bool,
    /// Softened: not drawn, and not picked except to unsoften it.
    pub soft: bool,
    /// The arc, circle or polygon the edge is a segment of (MESH-015).
    pub curve: Option<CurveId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CurveId(pub usize);

/// An arc, circle or polygon drawn as one, kept so it can be edited as one (MESH-015).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Curve {
    pub centre: DVec3,
    /// Unit vector; the curve turns counter-clockwise about it.
    pub normal: DVec3,
    /// From the centre to the first point: its length is the radius.
    pub start: DVec3,
    /// Angle swept from `start`, in radians about `normal`; a full turn for a circle or polygon.
    pub sweep: f64,
    pub segments: usize,
    pub polygon: bool,
}

impl Curve {
    /// Its `segments + 1` points in order, the last equal to the first for a full turn.
    pub fn points(&self) -> Vec<DVec3> {
        let n = self.segments as f64;
        let mut points: Vec<DVec3> =
            (0..=self.segments).map(|i| self.centre + DQuat::from_axis_angle(self.normal, self.sweep * i as f64 / n) * self.start).collect();
        if (self.sweep.abs() - TAU).abs() < 1e-9 {
            points[self.segments] = points[0];
        }
        points
    }
}

/// One use of an edge by a face loop, running from `from` to the edge's other end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HalfEdge {
    pub edge: EdgeId,
    pub from: VertexId,
}

/// A planar face: the outer loop runs counter-clockwise about `normal`, the holes clockwise.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Face {
    pub normal: DVec3,
    pub outer: Vec<HalfEdge>,
    pub holes: Vec<Vec<HalfEdge>>,
}

/// Ids index the slices returned by `vertices`, `edges` and `faces`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    vertices: Vec<Vertex>,
    edges: Vec<Edge>,
    faces: Vec<Face>,
    /// Indexed by `CurveId`; a curve whose edges are all erased stays.
    curves: Vec<Curve>,
}

/// A cycle of directed edges, as vertex pairs, with the region it bounds on its left.
type Cycle = Vec<(VertexId, VertexId)>;

/// Directed edges, as vertex pairs, each with the normal of a face that lay on its left.
type Covered = Vec<((VertexId, VertexId), DVec3)>;

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    /// A mesh built at once from points and planar faces, as the glTF importer does (GLTF-004):
    /// each face is its normal with its loops as closed vertex ids, the first the outside and the
    /// rest holes in it. A pair met by more than one loop becomes one edge every face lists.
    pub(crate) fn from_loops(points: &[DVec3], faces: &[(DVec3, Vec<Vec<usize>>)]) -> Self {
        let mut mesh = Mesh { vertices: points.iter().map(|&p| Vertex { pos: p, edges: Vec::new() }).collect(), edges: Vec::new(), faces: Vec::new(), curves: Vec::new() };
        let mut edge_of: HashMap<(VertexId, VertexId), EdgeId> = HashMap::new();
        for (normal, loops) in faces {
            let f = FaceId(mesh.faces.len());
            let mut face = Face { normal: *normal, outer: Vec::new(), holes: loops.iter().skip(1).map(|_| Vec::new()).collect() };
            for (n, ring) in loops.iter().enumerate() {
                for w in ring.windows(2) {
                    let (a, b) = (VertexId(w[0]), VertexId(w[1]));
                    if a == b {
                        continue;
                    }
                    let e = *edge_of.entry((a.min(b), a.max(b))).or_insert_with(|| {
                        let e = EdgeId(mesh.edges.len());
                        mesh.edges.push(Edge { ends: [a, b], faces: Vec::new(), hidden: false, soft: false, curve: None });
                        mesh.vertices[a.0].edges.push(e);
                        mesh.vertices[b.0].edges.push(e);
                        e
                    });
                    mesh.edges[e.0].faces.push(f);
                    if n == 0 {
                        face.outer.push(HalfEdge { edge: e, from: a });
                    } else {
                        face.holes[n - 1].push(HalfEdge { edge: e, from: a });
                    }
                }
            }
            mesh.faces.push(face);
        }
        mesh
    }

    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }

    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    pub fn faces(&self) -> &[Face] {
        &self.faces
    }

    pub fn curves(&self) -> &[Curve] {
        &self.curves
    }

    pub fn pos(&self, v: VertexId) -> DVec3 {
        self.vertices[v.0].pos
    }

    /// The smallest box (min, max) holding every vertex, or `None` for an empty mesh.
    pub fn bounds(&self) -> Option<(DVec3, DVec3)> {
        let first = self.vertices.first()?.pos;
        Some(self.vertices.iter().fold((first, first), |(lo, hi), v| (lo.min(v.pos), hi.max(v.pos))))
    }

    /// Whether `p`, a point in face `f`'s plane, lies inside the face and outside its holes.
    pub fn face_contains(&self, f: FaceId, p: DVec3) -> bool {
        let k = dominant_axis(self.faces[f.0].normal);
        let poly = |l: &Vec<HalfEdge>| l.iter().map(|h| proj(self.pos(h.from), k)).collect();
        let q = proj(p, k);
        let face = &self.faces[f.0];
        inside(q, poly(&face.outer)) && !face.holes.iter().any(|h| inside(q, poly(h)))
    }

    /// Face `f` as triangles, each counter-clockwise about the face's normal.
    pub fn triangles(&self, f: FaceId) -> Vec<[VertexId; 3]> {
        let face = &self.faces[f.0];
        let k = dominant_axis(face.normal);
        let verts: Vec<VertexId> = self.loops(f).flatten().map(|h| h.from).collect();
        let holes: Vec<usize> = face
            .holes
            .iter()
            .scan(face.outer.len(), |start, h| {
                let s = *start;
                *start += h.len();
                Some(s)
            })
            .collect();
        let mut out: Vec<usize> = Vec::new();
        let pts = verts.iter().map(|&v| {
            let c = proj(self.pos(v), k);
            [c.x, c.y]
        });
        earcut::Earcut::new().earcut(pts, &holes, &mut out);
        out.chunks(3)
            .map(|t| {
                let [a, b, c] = [verts[t[0]], verts[t[1]], verts[t[2]]];
                let n = (self.pos(b) - self.pos(a)).cross(self.pos(c) - self.pos(a));
                if n.dot(face.normal) >= 0.0 { [a, b, c] } else { [a, c, b] }
            })
            .collect()
    }

    /// The vertex a half-edge runs to.
    pub fn to(&self, h: HalfEdge) -> VertexId {
        let [a, b] = self.edges[h.edge.0].ends;
        if h.from == a { b } else { a }
    }

    /// Adds an edge from `a` to `b`, split where it meets the mesh, and forms the faces
    /// it closes. Returns the edges lying along it, in order from `a`.
    pub fn add_edge(&mut self, a: DVec3, b: DVec3) -> Vec<EdgeId> {
        let snap = |p| self.find_vertex(p).map_or(p, |v| self.pos(v));
        if snap(a).distance(snap(b)) <= TOLERANCE {
            return Vec::new();
        }
        let va = self.insert_vertex(a);
        let vb = self.insert_vertex(b);
        let (pa, pb) = (self.pos(va), self.pos(vb));
        let crossings: Vec<DVec3> = self
            .edges
            .iter()
            .filter_map(|e| crossing(pa, pb, self.pos(e.ends[0]), self.pos(e.ends[1])))
            .collect();
        for p in crossings {
            self.insert_vertex(p);
        }
        let mut inner: Vec<(f64, VertexId)> = (0..self.vertices.len())
            .map(VertexId)
            .filter(|&v| v != va && v != vb)
            .filter_map(|v| interior_param(self.pos(v), pa, pb).map(|t| (t, v)))
            .collect();
        inner.sort_by(|x, y| x.0.total_cmp(&y.0));
        let path: Vec<VertexId> = once(va).chain(inner.into_iter().map(|(_, v)| v)).chain(once(vb)).collect();
        let mut drawn = Vec::new();
        for w in path.windows(2) {
            match self.find_edge(w[0], w[1]) {
                Some(e) => drawn.push(e),
                None => {
                    let e = self.new_edge(w[0], w[1]);
                    drawn.extend(self.split_at_vertices(e));
                }
            }
        }
        self.merge_duplicate_edges(&mut drawn);
        drawn.dedup();
        self.find_faces(&drawn);
        self.debug_check();
        drawn
    }

    /// Adds edges joining `points` in order, as `add_edge` does, naming `curve` on those of them
    /// that are on no curve yet. Returns whether the mesh changed.
    pub fn add_polyline(&mut self, points: &[DVec3], curve: Option<Curve>) -> bool {
        let id = CurveId(self.curves.len());
        let (edges, mut named) = (self.edges.len(), false);
        for w in points.windows(2) {
            for e in self.add_edge(w[0], w[1]) {
                let edge = &mut self.edges[e.0];
                if curve.is_some() && edge.curve.is_none() {
                    (edge.curve, named) = (Some(id), true);
                }
            }
        }
        if let Some(c) = curve.filter(|_| named) {
            self.curves.push(c);
        }
        named || self.edges.len() != edges
    }

    /// Erases `edges` with the faces they bound, and `faces` (MESH-011). Coplanar faces the erased
    /// edges divided merge (MESH-012), and collinear edges they leave heal (MESH-013).
    pub fn erase(&mut self, edges: &[EdgeId], faces: &[FaceId]) {
        let gone_edges: HashSet<EdgeId> = edges.iter().copied().collect();
        let mut gone_faces: HashSet<FaceId> = faces.iter().copied().collect();
        let lost: BTreeSet<FaceId> =
            edges.iter().flat_map(|e| self.edges[e.0].faces.iter().copied()).filter(|f| !gone_faces.contains(f)).collect();
        // What each lost face covered, by plane: its half-edges as vertex pairs with the face on
        // their left seen from the plane's dominant axis, and its normal.
        let mut planes: Vec<((DVec3, DVec3), Covered)> = Vec::new();
        for &f in &lost {
            let (n, p) = self.plane_of(f);
            let normal = self.faces[f.0].normal;
            let up = normal[dominant_axis(normal)] > 0.0;
            let pairs = self.loops(f).flatten().map(|&h| {
                let (a, b) = (h.from, self.to(h));
                (if up { (a, b) } else { (b, a) }, normal)
            });
            let same = |(n2, p2): &(DVec3, DVec3)| n.cross(*n2).length() <= 1e-9 && (p - *p2).dot(n).abs() <= TOLERANCE;
            match planes.iter_mut().find(|(plane, _)| same(plane)) {
                Some((_, covered)) => covered.extend(pairs),
                None => planes.push(((n, p), pairs.collect())),
            }
        }
        let ends: Vec<VertexId> = edges.iter().flat_map(|e| self.edges[e.0].ends).collect();
        gone_faces.extend(lost);
        let renumbered = self.retain(|e| !gone_edges.contains(&e), |f| !gone_faces.contains(&f));
        for ((n, p), covered) in planes {
            let fill: HashMap<(VertexId, VertexId), DVec3> = covered
                .into_iter()
                .filter_map(|((a, b), normal)| Some(((renumbered[a.0]?, renumbered[b.0]?), normal)))
                .collect();
            let drawn = fill.keys().filter_map(|&(a, b)| self.find_edge(a, b)).collect();
            self.faces_in_plane(n, p, &drawn, Some(&fill));
        }
        self.heal(ends.into_iter().filter_map(|v| renumbered[v.0]));
        self.debug_check();
    }

    /// The mesh moved by `t`, keeping its ids; under a mirror each face keeps its front (GRP-005).
    /// A curve stays exact under a rigid or uniform `t`; under any other its record is only approximate.
    pub fn mapped(&self, t: &DAffine3) -> Mesh {
        let mut m = self.clone();
        let det = t.matrix3.determinant();
        // The cofactor matrix keeps each loop counter-clockwise about its mapped normal.
        let cof = t.matrix3.inverse().transpose() * det;
        for v in &mut m.vertices {
            v.pos = t.transform_point3(v.pos);
        }
        for f in &mut m.faces {
            f.normal = (cof * f.normal).normalize();
        }
        for c in &mut m.curves {
            (c.centre, c.start, c.normal) = (t.transform_point3(c.centre), t.matrix3 * c.start, (cof * c.normal).normalize());
        }
        if det < 0.0 {
            (0..m.faces.len()).for_each(|f| m.reverse(FaceId(f)));
        }
        m
    }

    /// Turns face `f` to face the other way.
    pub fn reverse(&mut self, f: FaceId) {
        let flip = |l: &Vec<HalfEdge>| -> Vec<HalfEdge> { l.iter().rev().map(|&h| HalfEdge { edge: h.edge, from: self.to(h) }).collect() };
        let face = &self.faces[f.0];
        let reversed = Face { normal: -face.normal, outer: flip(&face.outer), holes: face.holes.iter().map(flip).collect() };
        self.faces[f.0] = reversed;
    }

    /// Adds a curve record for edges to name with `name_curve`.
    pub(crate) fn push_curve(&mut self, c: Curve) -> CurveId {
        self.curves.push(c);
        CurveId(self.curves.len() - 1)
    }

    /// Names curve `c` on edge `e`.
    pub(crate) fn name_curve(&mut self, e: EdgeId, c: CurveId) {
        self.edges[e.0].curve = Some(c);
    }

    /// Hides or shows edge `e` (MESH-014).
    pub fn set_hidden(&mut self, e: EdgeId, hidden: bool) {
        self.edges[e.0].hidden = hidden;
    }

    /// Softens or unsoftens edge `e` (MESH-014).
    pub fn set_soft(&mut self, e: EdgeId, soft: bool) {
        self.edges[e.0].soft = soft;
    }

    fn debug_check(&self) {
        if cfg!(debug_assertions)
            && let Err(e) = self.check()
        {
            panic!("mesh invariant broken: {e}");
        }
    }

    /// Drops the edges and faces not kept, and the vertices left with no edge, renumbering the
    /// rest in order. Kept faces must use only kept edges. Returns each old vertex's new id.
    fn retain(&mut self, keep_edge: impl Fn(EdgeId) -> bool, keep_face: impl Fn(FaceId) -> bool) -> Vec<Option<VertexId>> {
        fn renumber(keep: impl Iterator<Item = bool>) -> Vec<Option<usize>> {
            let mut next = 0;
            keep.map(|k| {
                next += k as usize;
                k.then(|| next - 1)
            })
            .collect()
        }
        let faces = renumber((0..self.faces.len()).map(|f| keep_face(FaceId(f))));
        let edges = renumber((0..self.edges.len()).map(|e| keep_edge(EdgeId(e))));
        let verts = renumber(self.vertices.iter().map(|v| v.edges.iter().any(|e| edges[e.0].is_some())));
        let (mut fi, mut ei, mut vi) = (faces.iter(), edges.iter(), verts.iter());
        self.faces.retain(|_| fi.next().is_some_and(|f| f.is_some()));
        self.edges.retain(|_| ei.next().is_some_and(|e| e.is_some()));
        self.vertices.retain(|_| vi.next().is_some_and(|v| v.is_some()));
        for v in &mut self.vertices {
            v.edges = v.edges.iter().filter_map(|e| edges[e.0].map(EdgeId)).collect();
        }
        for e in &mut self.edges {
            e.ends = e.ends.map(|v| VertexId(verts[v.0].expect("an edge's ends are kept")));
            e.faces = e.faces.iter().filter_map(|f| faces[f.0].map(FaceId)).collect();
        }
        for f in &mut self.faces {
            for h in once(&mut f.outer).chain(&mut f.holes).flatten() {
                h.edge = EdgeId(edges[h.edge.0].expect("a kept face uses kept edges"));
                h.from = VertexId(verts[h.from.0].expect("a kept face's vertices are kept"));
            }
        }
        verts.into_iter().map(|v| v.map(VertexId)).collect()
    }

    /// Joins the two edges at each of `vertices` that has exactly two, collinear and with the
    /// same hidden and soft states and curve, into one edge (MESH-013, MESH-015).
    fn heal(&mut self, vertices: impl IntoIterator<Item = VertexId>) {
        let mut dead = HashSet::new();
        for v in vertices {
            let [e1, e2] = self.vertices[v.0].edges[..] else { continue };
            let other = |e: EdgeId| self.edges[e.0].ends.into_iter().find(|&w| w != v).expect("an edge has two ends");
            let (a, b) = (other(e1), other(e2));
            let flags = |e: EdgeId| (self.edges[e.0].hidden, self.edges[e.0].soft, self.edges[e.0].curve);
            if flags(e1) != flags(e2) || interior_param(self.pos(v), self.pos(a), self.pos(b)).is_none() {
                continue;
            }
            // e1 runs a-b; in each loop the half-edge leaving v goes and e2's becomes e1's.
            self.edges[e1.0].ends = [a, b];
            self.vertices[v.0].edges.clear();
            self.vertices[b.0].edges.iter_mut().filter(|e| **e == e2).for_each(|e| *e = e1);
            for f in self.edges[e1.0].faces.clone() {
                let face = &mut self.faces[f.0];
                for l in once(&mut face.outer).chain(&mut face.holes) {
                    l.retain(|h| h.from != v);
                    l.iter_mut().filter(|h| h.edge == e2).for_each(|h| h.edge = e1);
                }
            }
            dead.insert(e2);
        }
        if !dead.is_empty() {
            self.retain(|e| !dead.contains(&e), |_| true);
        }
    }

    /// Checks the invariants every edit keeps; the error names the first one broken.
    pub fn check(&self) -> Result<(), String> {
        for (i, v) in self.vertices.iter().enumerate() {
            if let Some(e) = v.edges.iter().find(|e| !self.edges[e.0].ends.contains(&VertexId(i))) {
                return Err(format!("vertex {i} lists edge {} that does not end at it", e.0));
            }
            for (j, w) in self.vertices.iter().enumerate().skip(i + 1) {
                if v.pos.distance(w.pos) <= TOLERANCE {
                    return Err(format!("vertices {i} and {j} are within the tolerance"));
                }
            }
        }
        for (i, e) in self.edges.iter().enumerate() {
            let [a, b] = e.ends;
            if a == b || [a, b].iter().any(|v| !self.vertices[v.0].edges.contains(&EdgeId(i))) {
                return Err(format!("edge {i} has bad ends {a:?} {b:?}"));
            }
            if let Some(f) = e.faces.iter().find(|f| !self.loops(**f).flatten().any(|h| h.edge.0 == i)) {
                return Err(format!("edge {i} lists face {} that does not use it", f.0));
            }
            let (pa, pb) = (self.pos(a), self.pos(b));
            for (j, o) in self.edges.iter().enumerate().skip(i + 1) {
                let [c, d] = o.ends;
                if (a == c && b == d) || (a == d && b == c) {
                    return Err(format!("edges {i} and {j} join the same vertices"));
                }
                if crossing(pa, pb, self.pos(c), self.pos(d)).is_some() {
                    return Err(format!("edges {i} and {j} cross"));
                }
            }
            if let Some(v) = (0..self.vertices.len())
                .find(|&v| VertexId(v) != a && VertexId(v) != b && interior_param(self.vertices[v].pos, pa, pb).is_some())
            {
                return Err(format!("vertex {v} lies on edge {i}"));
            }
        }
        for (i, f) in self.faces.iter().enumerate() {
            if (f.normal.length() - 1.0).abs() > 1e-9 || f.outer.is_empty() {
                return Err(format!("face {i} has a bad normal or no outer loop"));
            }
            let (normal, origin) = self.plane_of(FaceId(i));
            for (n, l) in self.loops(FaceId(i)).enumerate() {
                for (k, &h) in l.iter().enumerate() {
                    let e = &self.edges[h.edge.0];
                    if !e.ends.contains(&h.from) || !e.faces.contains(&FaceId(i)) {
                        return Err(format!("face {i} uses edge {} that does not list it", h.edge.0));
                    }
                    if self.to(h) != l[(k + 1) % l.len()].from {
                        return Err(format!("face {i} loop {n} is not closed"));
                    }
                    if (self.pos(h.from) - origin).dot(normal).abs() > TOLERANCE {
                        return Err(format!("face {i} is not planar"));
                    }
                }
                let area = l
                    .iter()
                    .map(|&h| (self.pos(h.from) - origin).cross(self.pos(self.to(h)) - origin))
                    .sum::<DVec3>()
                    .dot(f.normal);
                if (n == 0) != (area > 0.0) {
                    return Err(format!("face {i} loop {n} runs the wrong way"));
                }
            }
        }
        Ok(())
    }

    fn loops(&self, f: FaceId) -> impl Iterator<Item = &Vec<HalfEdge>> {
        let f = &self.faces[f.0];
        once(&f.outer).chain(&f.holes)
    }

    fn find_vertex(&self, p: DVec3) -> Option<VertexId> {
        (0..self.vertices.len())
            .map(|v| (self.vertices[v].pos.distance(p), VertexId(v)))
            .filter(|(d, _)| *d <= TOLERANCE)
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|(_, v)| v)
    }

    fn find_edge(&self, a: VertexId, b: VertexId) -> Option<EdgeId> {
        self.vertices[a.0].edges.iter().copied().find(|e| self.edges[e.0].ends.contains(&b))
    }

    fn new_edge(&mut self, a: VertexId, b: VertexId) -> EdgeId {
        let e = EdgeId(self.edges.len());
        self.edges.push(Edge { ends: [a, b], faces: Vec::new(), hidden: false, soft: false, curve: None });
        self.vertices[a.0].edges.push(e);
        self.vertices[b.0].edges.push(e);
        e
    }

    /// The vertex at `p`: an existing one within the tolerance, or a new one splitting the edges it lies on.
    fn insert_vertex(&mut self, p: DVec3) -> VertexId {
        if let Some(v) = self.find_vertex(p) {
            return v;
        }
        let v = VertexId(self.vertices.len());
        self.vertices.push(Vertex { pos: p, edges: Vec::new() });
        for e in 0..self.edges.len() {
            let [a, b] = self.edges[e].ends;
            if interior_param(p, self.pos(a), self.pos(b)).is_some() {
                let e2 = self.split_edge(EdgeId(e), v);
                self.split_at_vertices(EdgeId(e));
                self.split_at_vertices(e2);
            }
        }
        v
    }

    /// Splits edge `e` at every vertex lying on it, returning its parts in order along it.
    /// Splitting bends an edge by up to the tolerance, which can bring it onto further vertices.
    fn split_at_vertices(&mut self, e: EdgeId) -> Vec<EdgeId> {
        let [a, b] = self.edges[e.0].ends;
        let (pa, pb) = (self.pos(a), self.pos(b));
        let on = (0..self.vertices.len())
            .map(VertexId)
            .find(|&w| w != a && w != b && interior_param(self.pos(w), pa, pb).is_some());
        match on {
            None => vec![e],
            Some(w) => {
                let e2 = self.split_edge(e, w);
                let mut parts = self.split_at_vertices(e);
                parts.extend(self.split_at_vertices(e2));
                parts
            }
        }
    }

    /// Splits edge a-b at v into a-v (keeping the id) and v-b, in every face loop that uses it.
    /// Returns the v-b part.
    fn split_edge(&mut self, e: EdgeId, v: VertexId) -> EdgeId {
        let [a, b] = self.edges[e.0].ends;
        let e2 = EdgeId(self.edges.len());
        let faces = self.edges[e.0].faces.clone();
        let Edge { hidden, soft, curve, .. } = self.edges[e.0];
        self.edges.push(Edge { ends: [v, b], faces: faces.clone(), hidden, soft, curve });
        self.edges[e.0].ends = [a, v];
        let b_edges = &mut self.vertices[b.0].edges;
        let i = b_edges.iter().position(|&x| x == e).expect("edge listed at its end");
        b_edges[i] = e2;
        self.vertices[v.0].edges.extend([e, e2]);
        for f in faces {
            let face = &mut self.faces[f.0];
            for l in once(&mut face.outer).chain(&mut face.holes) {
                *l = l
                    .iter()
                    .flat_map(|&h| match h {
                        HalfEdge { edge, from } if edge == e && from == a => vec![h, HalfEdge { edge: e2, from: v }],
                        HalfEdge { edge, .. } if edge == e => vec![HalfEdge { edge: e2, from: b }, HalfEdge { edge: e, from: v }],
                        _ => vec![h],
                    })
                    .collect();
            }
        }
        e2
    }

    /// Merges edges that join the same two vertices, which bending an edge within the tolerance
    /// can make, keeping `drawn` naming the surviving edges.
    fn merge_duplicate_edges(&mut self, drawn: &mut [EdgeId]) {
        let mut i = 0;
        while i < self.edges.len() {
            let d = EdgeId(i);
            let [a, b] = self.edges[i].ends;
            let keep = self.vertices[a.0].edges.iter().copied().find(|&x| x != d && self.edges[x.0].ends.contains(&b));
            let Some(keep) = keep else {
                i += 1;
                continue;
            };
            let faces = std::mem::take(&mut self.edges[i].faces);
            self.repoint_loops(&faces, d, keep);
            self.edges[keep.0].faces.extend(faces);
            for v in [a, b] {
                self.vertices[v.0].edges.retain(|&x| x != d);
            }
            drawn.iter_mut().filter(|x| **x == d).for_each(|x| *x = keep);
            // The last edge moves into the freed slot.
            let last = EdgeId(self.edges.len() - 1);
            self.edges.swap_remove(i);
            if last != d {
                for v in self.edges[i].ends {
                    self.vertices[v.0].edges.iter_mut().filter(|x| **x == last).for_each(|x| *x = d);
                }
                let faces = self.edges[i].faces.clone();
                self.repoint_loops(&faces, last, d);
                drawn.iter_mut().filter(|x| **x == last).for_each(|x| *x = d);
            }
        }
    }

    /// Points the loops of `faces` that use edge `from` at edge `to`.
    fn repoint_loops(&mut self, faces: &[FaceId], from: EdgeId, to: EdgeId) {
        for &f in faces {
            let face = &mut self.faces[f.0];
            for h in once(&mut face.outer).chain(&mut face.holes).flatten() {
                if h.edge == from {
                    h.edge = to;
                }
            }
        }
    }

    /// The face's normal and a point on the plane midway between its farthest-apart vertices.
    fn plane_of(&self, f: FaceId) -> (DVec3, DVec3) {
        let n = self.faces[f.0].normal;
        let o = self.pos(self.faces[f.0].outer[0].from);
        let (lo, hi) = self
            .loops(f)
            .flatten()
            .map(|h| (self.pos(h.from) - o).dot(n))
            .fold((0.0_f64, 0.0_f64), |(lo, hi), d| (lo.min(d), hi.max(d)));
        (n, o + n * ((lo + hi) / 2.0))
    }

    /// Runs face finding in every plane holding one of `drawn` and an edge leaving its line.
    fn find_faces(&mut self, drawn: &[EdgeId]) {
        let mut planes: Vec<(DVec3, DVec3)> = Vec::new();
        for &e in drawn {
            let [a, b] = self.edges[e.0].ends;
            let (pa, pb) = (self.pos(a), self.pos(b));
            // Follow collinear edges along the line to the edges that leave it.
            let mut stack = vec![a, b];
            let mut seen = HashSet::from([a, b]);
            while let Some(end) = stack.pop() {
                for &e2 in &self.vertices[end.0].edges {
                    let [c0, c1] = self.edges[e2.0].ends;
                    let cv = if c0 == end { c1 } else { c0 };
                    let c = self.pos(cv);
                    // Existing faces' planes first, so loops on a face use its plane.
                    let mut candidates: Vec<(DVec3, DVec3)> =
                        self.edges[e2.0].faces.iter().map(|&f| self.plane_of(f)).collect();
                    let n = (pb - pa).cross(c - pa);
                    if n.length() > TOLERANCE * (pb - pa).length() {
                        candidates.push((n.normalize(), pa));
                    } else if seen.insert(cv) {
                        stack.push(cv);
                    }
                    let on = |n: DVec3, p: DVec3| [pa, pb, c].iter().all(|q| (q - p).dot(n).abs() <= TOLERANCE);
                    for (n, p) in candidates {
                        if on(n, p) && !planes.iter().any(|&(n2, p2)| on(n2, p2)) {
                            planes.push((n, p));
                        }
                    }
                }
            }
        }
        let drawn: HashSet<EdgeId> = drawn.iter().copied().collect();
        for (n, p) in planes {
            self.faces_in_plane(n, p, &drawn, None);
        }
    }

    /// Updates the faces of the regions in the plane with a `drawn` edge on their boundary.
    /// With `fill`, a region without a face becomes one only when every half-edge of its cycles,
    /// as a vertex pair with the region on its left seen from the plane's dominant axis, is a key
    /// of `fill`, and faces the way the value for its first half-edge says.
    fn faces_in_plane(
        &mut self,
        n: DVec3,
        p: DVec3,
        drawn: &HashSet<EdgeId>,
        fill: Option<&HashMap<(VertexId, VertexId), DVec3>>,
    ) {
        let on = |v: VertexId| (self.pos(v) - p).dot(n).abs() <= TOLERANCE;
        let k = dominant_axis(n);
        let pt = |v: VertexId| proj(self.pos(v), k);
        let mut edge_of = HashMap::new();
        let mut graph: BTreeMap<VertexId, Vec<VertexId>> = BTreeMap::new();
        for (i, e) in self.edges.iter().enumerate() {
            let [a, b] = e.ends;
            if on(a) && on(b) {
                edge_of.insert((a, b), EdgeId(i));
                edge_of.insert((b, a), EdgeId(i));
                graph.entry(a).or_default().push(b);
                graph.entry(b).or_default().push(a);
            }
        }
        for (&v, around) in graph.iter_mut() {
            let o = pt(v);
            around.sort_by(|&a, &b| ccw_order(o, pt(a), pt(b)));
        }
        // Spurs and bridges have one cycle on both sides; they bound nothing.
        let cycles = trace(&graph);
        let cycle_of: HashMap<(VertexId, VertexId), usize> =
            cycles.iter().enumerate().flat_map(|(i, c)| c.iter().map(move |&h| (h, i))).collect();
        for (&v, around) in graph.iter_mut() {
            around.retain(|&w| cycle_of[&(v, w)] != cycle_of[&(w, v)]);
        }
        graph.retain(|_, around| !around.is_empty());
        let cycles = trace(&graph);
        let areas: Vec<f64> = cycles
            .iter()
            .map(|c| {
                let o = pt(c[0].0);
                c.iter()
                    .map(|&(a, b)| {
                        let (a, b) = (pt(a), pt(b));
                        (a.x - o.x) * (b.y - o.y) - (b.x - o.x) * (a.y - o.y)
                    })
                    .sum::<f64>()
                    / 2.0
            })
            .collect();
        // Each clockwise cycle is a hole in the smallest region around it.
        let mut holes: Vec<Vec<usize>> = vec![Vec::new(); cycles.len()];
        for (h, hc) in cycles.iter().enumerate().filter(|(i, _)| areas[*i] < 0.0) {
            let verts: HashSet<VertexId> = hc.iter().map(|e| e.0).collect();
            let probe = pt(hc[0].0);
            let around = (0..cycles.len())
                .filter(|&r| areas[r] > 0.0 && !cycles[r].iter().any(|e| verts.contains(&e.0)))
                .filter(|&r| inside(probe, cycles[r].iter().map(|e| pt(e.0)).collect()))
                .min_by(|&x, &y| areas[x].total_cmp(&areas[y]));
            if let Some(r) = around {
                holes[r].push(h);
            }
        }
        // The face in this plane on the left of u→v, as seen from the projection's +k side.
        let face_left_of = |u: VertexId, v: VertexId| -> Option<FaceId> {
            let e = edge_of[&(u, v)];
            self.edges[e.0].faces.iter().copied().find(|&f| {
                let face = &self.faces[f.0];
                let h = self.loops(f).flatten().find(|h| h.edge == e).expect("face uses the edge");
                (h.from == u) == (face.normal[k] > 0.0) && self.loops(f).flatten().all(|h| on(h.from))
            })
        };
        // The face each region lies in now, and the region each cycle bounds.
        let halves = |r: usize| once(r).chain(holes[r].iter().copied()).flat_map(|c| cycles[c].iter());
        let regions: Vec<usize> = (0..cycles.len()).filter(|&r| areas[r] > 0.0).collect();
        let mut owner: Vec<Option<FaceId>> = vec![None; cycles.len()];
        let mut region_of: Vec<Option<usize>> = vec![None; cycles.len()];
        for &r in &regions {
            owner[r] = halves(r).find_map(|&(u, v)| face_left_of(u, v));
            for c in once(r).chain(holes[r].iter().copied()) {
                region_of[c] = Some(r);
            }
        }
        let cycle_of: HashMap<(VertexId, VertexId), usize> =
            cycles.iter().enumerate().flat_map(|(i, c)| c.iter().map(move |&h| (h, i))).collect();
        let mut by_face: BTreeMap<FaceId, Vec<usize>> = BTreeMap::new();
        let mut new_faces = Vec::new();
        for &r in &regions {
            if !halves(r).any(|h| drawn.contains(&edge_of[h])) {
                continue;
            }
            match owner[r] {
                Some(f) => by_face.entry(f).or_default().push(r),
                None if let Some(fill) = fill => {
                    if halves(r).all(|h| fill.contains_key(h)) {
                        new_faces.push((r, fill[&cycles[r][0]]));
                    }
                }
                None if cycles[r].iter().any(|h| drawn.contains(&edge_of[h])) => {
                    let neighbour = cycles[r].iter().find_map(|&(u, v)| region_of[cycle_of[&(v, u)]].and_then(|g| owner[g]));
                    // New faces face like a coplanar neighbour, else the negative side of the dominant axis (MESH-009).
                    let default = if n[k] > 0.0 { -n } else { n };
                    new_faces.push((r, neighbour.map_or(default, |f| self.faces[f.0].normal)));
                }
                None => {}
            }
        }
        let loops_of = |r: usize, normal: DVec3| -> (Vec<HalfEdge>, Vec<Vec<HalfEdge>>) {
            let to_loop = |c: &Cycle| -> Vec<HalfEdge> {
                if normal[k] > 0.0 {
                    c.iter().map(|&(u, v)| HalfEdge { edge: edge_of[&(u, v)], from: u }).collect()
                } else {
                    c.iter().rev().map(|&(u, v)| HalfEdge { edge: edge_of[&(u, v)], from: v }).collect()
                }
            };
            (to_loop(&cycles[r]), holes[r].iter().map(|&h| to_loop(&cycles[h])).collect())
        };
        let mut updates = Vec::new();
        for (f, mut regions) in by_face {
            let net = |r: usize| areas[r] + holes[r].iter().map(|&h| areas[h]).sum::<f64>();
            regions.sort_by(|&x, &y| net(y).total_cmp(&net(x)));
            let normal = self.faces[f.0].normal;
            updates.push((Some(f), normal, loops_of(regions[0], normal)));
            updates.extend(regions[1..].iter().map(|&r| (None, normal, loops_of(r, normal))));
        }
        for (r, normal) in new_faces {
            updates.push((None, normal, loops_of(r, normal)));
        }
        for (f, normal, (outer, holes)) in updates {
            self.set_face(f, Face { normal, outer, holes });
        }
    }

    /// Replaces face `f` (or adds a face when `None`), keeping the edges' face lists current.
    fn set_face(&mut self, f: Option<FaceId>, face: Face) {
        let f = f.unwrap_or_else(|| {
            self.faces.push(Face { normal: face.normal, outer: Vec::new(), holes: Vec::new() });
            FaceId(self.faces.len() - 1)
        });
        let old: Vec<EdgeId> = self.loops(f).flatten().map(|h| h.edge).collect();
        for e in old {
            self.edges[e.0].faces.retain(|&x| x != f);
        }
        self.faces[f.0] = face;
        let new: Vec<EdgeId> = self.loops(f).flatten().map(|h| h.edge).collect();
        for e in new {
            self.edges[e.0].faces.push(f);
        }
    }
}

/// Traces every cycle of a planar graph whose neighbour lists are in counter-clockwise order,
/// turning to the next edge clockwise at each vertex, so each cycle has its region on its left.
fn trace(graph: &BTreeMap<VertexId, Vec<VertexId>>) -> Vec<Cycle> {
    let mut seen = HashSet::new();
    let mut cycles = Vec::new();
    for (&u, around) in graph {
        for &v in around {
            let mut cycle = Vec::new();
            let (mut a, mut b) = (u, v);
            while seen.insert((a, b)) {
                cycle.push((a, b));
                let next = &graph[&b];
                let i = next.iter().position(|&x| x == a).expect("edge listed at both ends");
                (a, b) = (b, next[(i + next.len() - 1) % next.len()]);
            }
            if !cycle.is_empty() {
                cycles.push(cycle);
            }
        }
    }
    cycles
}

/// Exact counter-clockwise angular order of directions o→a and o→b, starting from +x.
fn ccw_order(o: Coord<f64>, a: Coord<f64>, b: Coord<f64>) -> std::cmp::Ordering {
    let upper = |p: Coord<f64>| p.y > o.y || (p.y == o.y && p.x > o.x);
    match (upper(a), upper(b)) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => 0.0_f64.partial_cmp(&orient2d(o, a, b)).unwrap_or(std::cmp::Ordering::Equal),
    }
}

/// Exact winding-number test of a point against a polygon it does not lie on.
pub(crate) fn inside(p: Coord<f64>, poly: Vec<Coord<f64>>) -> bool {
    let mut winding = 0;
    for (i, &a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        if a.y <= p.y {
            if b.y > p.y && orient2d(a, b, p) > 0.0 {
                winding += 1;
            }
        } else if b.y <= p.y && orient2d(a, b, p) < 0.0 {
            winding -= 1;
        }
    }
    winding != 0
}

/// Where segments p and q cross at a point inside both, when their lines are within the tolerance.
/// The crossing itself is decided exactly, in the coordinate plane most nearly parallel to both.
pub(crate) fn crossing(p0: DVec3, p1: DVec3, q0: DVec3, q1: DVec3) -> Option<DVec3> {
    let n = (p1 - p0).cross(q1 - q0);
    if n == DVec3::ZERO || (q0 - p0).dot(n.normalize()).abs() > TOLERANCE {
        return None;
    }
    let k = dominant_axis(n);
    let [a, b, c, d] = [p0, p1, q0, q1].map(|p| proj(p, k));
    let (o1, o2, o3, o4) = (orient2d(a, b, c), orient2d(a, b, d), orient2d(c, d, a), orient2d(c, d, b));
    let opposite = |x: f64, y: f64| (x > 0.0 && y < 0.0) || (x < 0.0 && y > 0.0);
    if !opposite(o1, o2) || !opposite(o3, o4) {
        return None;
    }
    let on_p = p0 + (p1 - p0) * (o3 / (o3 - o4));
    let on_q = q0 + (q1 - q0) * (o1 / (o1 - o2));
    Some((on_p + on_q) / 2.0)
}

/// The parameter along a→b of the point nearest p, when p lies on the segment's interior within the tolerance.
fn interior_param(p: DVec3, a: DVec3, b: DVec3) -> Option<f64> {
    let d = b - a;
    let t = (p - a).dot(d) / d.length_squared();
    (t > 0.0 && t < 1.0 && p.distance(a + d * t) <= TOLERANCE).then_some(t)
}

pub(crate) fn dominant_axis(n: DVec3) -> usize {
    let a = n.abs();
    if a.x >= a.y && a.x >= a.z {
        0
    } else if a.y >= a.z {
        1
    } else {
        2
    }
}

/// Drops axis k, keeping the other two in cyclic order so counter-clockwise means about +k.
pub(crate) fn proj(p: DVec3, k: usize) -> Coord<f64> {
    Coord { x: p[(k + 1) % 3], y: p[(k + 2) % 3] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::dvec3;

    fn polygon(m: &mut Mesh, pts: &[DVec3]) {
        for i in 0..pts.len() {
            m.add_edge(pts[i], pts[(i + 1) % pts.len()]);
        }
    }

    #[test]
    fn mesh_009_new_face_faces_like_its_coplanar_neighbour() {
        let mut m = Mesh::new();
        polygon(&mut m, &[dvec3(0.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0), dvec3(10.0, 10.0, 0.0), dvec3(0.0, 10.0, 0.0)]);
        // Turn the face up, as reversing it will.
        let normal = -m.faces[0].normal;
        let outer = m.faces[0].outer.iter().rev().map(|&h| HalfEdge { edge: h.edge, from: m.to(h) }).collect();
        m.faces[0] = Face { normal, outer, holes: Vec::new() };
        m.check().unwrap();
        // A hole drawn in it, and a face drawn against it, face up too.
        polygon(&mut m, &[dvec3(2.0, 2.0, 0.0), dvec3(5.0, 2.0, 0.0), dvec3(5.0, 5.0, 0.0), dvec3(2.0, 5.0, 0.0)]);
        polygon(&mut m, &[dvec3(10.0, 0.0, 0.0), dvec3(20.0, 0.0, 0.0), dvec3(20.0, 10.0, 0.0), dvec3(10.0, 10.0, 0.0)]);
        assert_eq!(m.faces.len(), 3);
        assert!(m.faces.iter().all(|f| f.normal == DVec3::Z), "MESH-009");
    }
}
