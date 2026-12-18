//! Geometry of the shapes the drawing tools draw (spec: shape-tools.md).

use glam::DVec3;

use crate::mesh::{Curve, TOLERANCE};

/// Unit directions (u, v) spanning the plane with unit normal `n`: the red axis projected onto
/// the plane, or the green axis on a plane facing red, and `n × u` (SHAPE-003).
pub fn plane_axes(n: DVec3) -> (DVec3, DVec3) {
    let r = if n.x.abs() > 0.999 { DVec3::Y } else { DVec3::X };
    let u = (r - n * r.dot(n)).normalize();
    (u, n.cross(u))
}

/// The axis along which `d` has the least extent: the normal of the axis plane it lies nearest,
/// the ground's unless `d` clearly leaves it, as along the red axis or with no extent at all.
pub fn least_axis(d: DVec3) -> DVec3 {
    let a = d.abs();
    if a.z <= a.x.min(a.y) + TOLERANCE {
        DVec3::Z
    } else if a.y <= a.x {
        DVec3::Y
    } else {
        DVec3::X
    }
}

/// The corners of the rectangle in the plane through `first` with normal `n`, its sides along
/// `plane_axes(n)`, from corner `first` to the corner nearest `p`, or centred on `first`
/// with a corner there. `None` when a side would be shorter than the tolerance.
pub fn rectangle(first: DVec3, p: DVec3, n: DVec3, centred: bool) -> Option<[DVec3; 4]> {
    let (u, v) = plane_axes(n);
    let d = p - first;
    let (a, b) = (u * d.dot(u), v * d.dot(v));
    if a.length() <= TOLERANCE || b.length() <= TOLERANCE {
        return None;
    }
    let (o, a, b) = if centred { (first - a - b, a * 2.0, b * 2.0) } else { (first, a, b) };
    Some([o, o + a, o + a + b, o + b])
}

/// The component of `p - mid` perpendicular to the unit direction `dir`.
pub fn perpendicular(p: DVec3, mid: DVec3, dir: DVec3) -> DVec3 {
    let d = p - mid;
    d - dir * d.dot(dir)
}

/// The arc from `a` to `b` bulging towards `p`, its middle as far from the chord as `p` is
/// (SHAPE-006). `None` when the chord or the bulge is shorter than the tolerance.
pub fn two_point_arc(a: DVec3, b: DVec3, p: DVec3, segments: usize) -> Option<Curve> {
    let half = (b - a) / 2.0;
    let c = half.length();
    if c <= TOLERANCE {
        return None;
    }
    let cd = half / c;
    let bulge = perpendicular(p, a + half, cd);
    let h = bulge.length();
    if h <= TOLERANCE {
        return None;
    }
    let hd = bulge / h;
    let r = (c * c + h * h) / (2.0 * h);
    let centre = a + half + hd * (h - r);
    // Seen from hd × cd, a runs clockwise over the bulge to b.
    Some(Curve { centre, normal: hd.cross(cd), start: a - centre, sweep: 2.0 * c.atan2(r - h), segments, polygon: false })
}

/// The bulge of an arc of radius `r` on a chord of length `chord`: the shallower of the two, or
/// the deeper one, more than a half circle. `None` when the radius is shorter than half the chord.
pub fn bulge_for_radius(chord: f64, r: f64, deeper: bool) -> Option<f64> {
    let c = chord / 2.0;
    if r < c - TOLERANCE {
        return None;
    }
    let s = (r * r - c * c).max(0.0).sqrt();
    Some(if deeper { r + s } else { r - s })
}

/// The angle from `from` to `to` about the unit normal `n`, in (-π, π].
pub fn signed_angle(from: DVec3, to: DVec3, n: DVec3) -> f64 {
    n.dot(from.cross(to)).atan2(from.dot(to))
}
