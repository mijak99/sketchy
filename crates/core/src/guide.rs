//! Guides (spec: guides.md): construction lines and points that tools snap to and nothing else sees.

use glam::{DAffine3, DQuat, DVec3};
use serde::{Deserialize, Serialize};

use crate::mesh::TOLERANCE;

/// A guide placed in a definition. `inference::Guide` is another thing: a line drawn for an inference.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum GuideItem {
    /// An infinite line; `dir` is a unit vector.
    Line { origin: DVec3, dir: DVec3 },
    Point(DVec3),
}

impl GuideItem {
    /// The guide moved by `t` (GUIDE-001).
    pub fn mapped(&self, t: &DAffine3) -> GuideItem {
        match *self {
            GuideItem::Line { origin, dir } => GuideItem::Line { origin: t.transform_point3(origin), dir: t.transform_vector3(dir).normalize() },
            GuideItem::Point(p) => GuideItem::Point(t.transform_point3(p)),
        }
    }

    /// Names the undo step that makes the guide.
    pub fn name(&self) -> &'static str {
        match self {
            GuideItem::Line { .. } => "Guide Line",
            GuideItem::Point(_) => "Guide Point",
        }
    }
}

/// Where a guide line measured from `start` goes: the cursor, or with the line `along` that
/// `start` is on, straight out from that line to level with the cursor (GUIDE-007).
pub fn offset_end(start: DVec3, along: Option<DVec3>, cursor: DVec3) -> DVec3 {
    along.map_or(cursor, |d| cursor - d * (cursor - start).dot(d))
}

/// The guide line through `end`, parallel to `along` or else running from `start` (GUIDE-007);
/// `None` when the two points are one.
pub fn tape_line(start: DVec3, along: Option<DVec3>, end: DVec3) -> Option<GuideItem> {
    let v = end - start;
    (v.length() > TOLERANCE).then(|| GuideItem::Line { origin: end, dir: along.unwrap_or_else(|| v.normalize()) })
}

/// The guide line through `centre` at `angle` radians from the direction `zero`, turned
/// counter-clockwise about the unit vector `normal` (GUIDE-010).
pub fn angle_line(centre: DVec3, normal: DVec3, zero: DVec3, angle: f64) -> GuideItem {
    GuideItem::Line { origin: centre, dir: DQuat::from_axis_angle(normal, angle) * zero.normalize() }
}
