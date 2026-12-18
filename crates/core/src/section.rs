//! Section planes (spec: tags-scenes-sections.md): a plane that cuts the view, and where it cuts
//! the model's faces.

use glam::{DAffine3, DVec3};
use serde::{Deserialize, Serialize};

use crate::mesh::{FaceId, Mesh};

/// Points closer to the plane than this, in mm, are on it: neither cut away nor cut (SCN-007).
pub const ON_PLANE: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionPlane {
    /// Stays with the plane through moves and undo, so scenes can name it (SCN-004).
    pub id: u64,
    pub origin: DVec3,
    /// Unit normal, the way its arrows point: towards what stays drawn (SCN-007).
    pub normal: DVec3,
}

impl SectionPlane {
    /// The plane moved by `t`.
    pub fn mapped(&self, t: &DAffine3) -> SectionPlane {
        let normal = (t.matrix3.inverse().transpose() * self.normal).normalize();
        SectionPlane { id: self.id, origin: t.transform_point3(self.origin), normal }
    }

    /// Signed distance of `p` from the plane; negative is cut away.
    pub fn side(&self, p: DVec3) -> f64 {
        (p - self.origin).dot(self.normal)
    }

    /// The segments where the plane cuts `mesh`'s faces placed by `t`, in model coordinates
    /// (SCN-007). Faces lying in the plane are not cut.
    pub fn cut(&self, mesh: &Mesh, t: &DAffine3) -> Vec<[DVec3; 2]> {
        let mut out = Vec::new();
        for f in 0..mesh.faces().len() {
            for tri in mesh.triangles(FaceId(f)) {
                let p = tri.map(|v| t.transform_point3(mesh.pos(v)));
                let d = p.map(|q| self.side(q));
                let mut hits = (0..3).filter_map(|i| {
                    let j = (i + 1) % 3;
                    ((d[i] < -ON_PLANE) != (d[j] < -ON_PLANE)).then(|| p[i] + (p[j] - p[i]) * (d[i] / (d[i] - d[j])).clamp(0.0, 1.0))
                });
                if let (Some(a), Some(b)) = (hits.next(), hits.next()) {
                    out.push([a, b]);
                }
            }
        }
        out
    }
}
