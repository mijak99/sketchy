//! Guides (spec: guides.md): construction lines and points that tools snap to and nothing else sees.

use glam::{DAffine3, DVec3};
use serde::{Deserialize, Serialize};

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
