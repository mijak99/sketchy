//! Offset (spec: offset.md): a face's boundary copied parallel to it, splitting or surrounding it.

use glam::DVec3;

use crate::mesh::{FaceId, Mesh, TOLERANCE, crossing};

/// A mitre joins two offset edges at their vertex.
fn mitre(v: DVec3, l1: DVec3, l2: DVec3, e: f64) -> Option<DVec3> {
    let den = 1.0 + l1.dot(l2);
    if den < 1e-6 {
        return None;
    }
    Some(v + (l1 + l2) * (e / den))
}

impl Mesh {
    /// The loops face `f` gets when offset by `distance`, positive outward, each edge moved to its
    /// left, into the face (OFFS-002, OFFS-003). Curved edges offset as straight segments.
    pub fn offset_loops(&self, f: FaceId, distance: f64) -> Result<Vec<Vec<DVec3>>, &'static str> {
        if distance.abs() <= TOLERANCE {
            return Err("Nothing to offset");
        }
        let n = self.faces()[f.0].normal;
        let e = -distance;
        let old: Vec<Vec<DVec3>> = self.face_loops(f).iter().map(|l| l.iter().map(|p| p.0).collect()).collect();
        let mut out: Vec<Vec<DVec3>> = Vec::with_capacity(old.len());
        for pts in &old {
            let m = pts.len();
            // Each edge's left direction, into the face for outer and hole loops alike.
            let left: Vec<DVec3> = (0..m).map(|i| n.cross((pts[(i + 1) % m] - pts[i]).normalize())).collect();
            let mut new = Vec::with_capacity(m);
            for i in 0..m {
                let (l1, l2) = (left[(i + m - 1) % m], left[i]);
                new.push(mitre(pts[i], l1, l2, e).ok_or("Offset too large")?);
            }
            // Every new edge keeps its old edge's direction; one that collapsed or flipped refuses.
            for i in 0..m {
                if (new[(i + 1) % m] - new[i]).dot(pts[(i + 1) % m] - pts[i]) <= 0.0 {
                    return Err("Offset too large");
                }
            }
            out.push(new);
        }
        // ponytail: an O(n^2) scan of every pair of new edges; per-loop scans if drawings grow.
        let flat: Vec<(usize, usize, DVec3, DVec3)> = out
            .iter()
            .enumerate()
            .flat_map(|(li, l)| (0..l.len()).map(move |i| (li, i, l[i], l[(i + 1) % l.len()])))
            .collect();
        for a in 0..flat.len() {
            for b in (a + 1)..flat.len() {
                let (la, ia, a0, a1) = flat[a];
                let (lb, ib, b0, b1) = flat[b];
                if la == lb && (ia == ib || (ia + 1) % out[la].len() == ib || (ib + 1) % out[lb].len() == ia) {
                    continue;
                }
                if crossing(a0, a1, b0, b1).is_some() {
                    return Err("Offset too large");
                }
            }
        }
        Ok(out)
    }

    /// Offsets face `f` by `distance`, drawing the new loops, which split or surround the face
    /// (OFFS-003).
    pub fn offset(&mut self, f: FaceId, distance: f64) -> Result<(), &'static str> {
        for l in self.offset_loops(f, distance)? {
            let closed: Vec<DVec3> = l.iter().chain(std::iter::once(&l[0])).copied().collect();
            self.add_polyline(&closed, None);
        }
        Ok(())
    }
}