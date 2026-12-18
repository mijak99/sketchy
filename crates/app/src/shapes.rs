//! The Rectangle, Rotated Rectangle, Circle, Polygon, Arc and 2 Point Arc tools
//! (spec: shape-tools.md): a few clicks place a shape, added to the mesh as one commit.

use std::f64::consts::TAU;

use glam::DVec3;
use sketchy_core::mesh::{Curve, Mesh, TOLERANCE};
use sketchy_core::shapes::{bulge_for_radius, least_axis, perpendicular, plane_axes, rectangle, signed_angle, two_point_arc};
use sketchy_core::units::{format_length, parse_length};

use crate::line::Commit;

/// The sign of `x`, positive for zero: a cursor exactly on a side or axis takes the positive side.
fn sign(x: f64) -> f64 {
    if x < 0.0 { -1.0 } else { 1.0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Rectangle,
    RotatedRectangle,
    Circle,
    Polygon,
    Arc,
    TwoPointArc,
}

impl Shape {
    pub fn name(self) -> &'static str {
        match self {
            Shape::Rectangle => "Rectangle",
            Shape::RotatedRectangle => "Rotated Rectangle",
            Shape::Circle => "Circle",
            Shape::Polygon => "Polygon",
            Shape::Arc => "Arc",
            Shape::TwoPointArc => "2 Point Arc",
        }
    }

    /// The clicks that place the shape.
    fn clicks(self) -> usize {
        match self {
            Shape::Rectangle | Shape::Circle | Shape::Polygon => 2,
            _ => 3,
        }
    }
}

/// What a typed value did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typed {
    /// Malformed, or nothing to apply it to (MEAS-003).
    Bad,
    /// Changed the tool without touching the model, such as a segment count.
    Set,
    Committed(Commit),
}

/// A shape's progress: what redrawing it needs (SHAPE-010).
#[derive(Clone)]
struct State {
    clicks: Vec<DVec3>,
    /// The normal of the face under the first click.
    face: Option<DVec3>,
    segments: usize,
    /// Arc: the angle swept so far about the normal, in radians.
    sweep: f64,
    alt: bool,
}

pub struct ShapeTool {
    pub shape: Shape,
    s: State,
    /// The cursor's point on the drawing plane, and whether the tool's Alt is held.
    cursor: DVec3,
    alt: bool,
    /// The last shape drawn: the mesh before it, and the state and point it was drawn with.
    last: Option<(Mesh, State, DVec3)>,
}

impl ShapeTool {
    pub fn new(shape: Shape) -> Self {
        let segments = match shape {
            Shape::Circle => 24,
            Shape::Polygon => 6,
            _ => 12,
        };
        let s = State { clicks: Vec::new(), face: None, segments, sweep: 0.0, alt: false };
        Self { shape, s, cursor: DVec3::ZERO, alt: false, last: None }
    }

    /// The points clicked for the shape in progress.
    pub fn clicks(&self) -> &[DVec3] {
        &self.s.clicks
    }

    /// The drawing plane's normal (SHAPE-002).
    fn normal(&self) -> DVec3 {
        self.s.face.unwrap_or(DVec3::Z)
    }

    /// The plane, as a point and a unit normal, that the next point lies in, if the shape fixes one
    /// (SHAPE-002); `alt` is the tool's Alt.
    pub fn plane(&self, alt: bool) -> Option<(DVec3, DVec3)> {
        let (&first, n) = (self.s.clicks.first()?, self.normal());
        match (self.shape, &self.s.clicks[..]) {
            (Shape::Rectangle, _) => self.s.face.map(|n| (first, n)),
            (Shape::Circle | Shape::Polygon | Shape::Arc, _) => Some((first, n)),
            (Shape::RotatedRectangle, _) => alt.then_some((first, n)),
            // The plane through the chord and the drawing plane's normal.
            (Shape::TwoPointArc, &[a, b]) => perpendicular(n, DVec3::ZERO, (b - a).normalize()).try_normalize().map(|m| (a, m)),
            _ => None,
        }
    }

    /// The cursor moved to `p`, on the drawing plane where there is one.
    pub fn hover(&mut self, p: DVec3, alt: bool) {
        (self.cursor, self.alt) = (p, alt);
        // The arc's sweep follows the cursor round, past a half turn (SHAPE-007).
        if let (Shape::Arc, &[c, s]) = (self.shape, &self.s.clicks[..]) {
            let a = signed_angle(s - c, p - c, self.normal());
            let k = ((self.s.sweep - a) / TAU).round();
            self.s.sweep = (a + k * TAU).clamp(-TAU, TAU);
        }
    }

    /// The shape's points with the next click at `p`, and the curve they make (SHAPE-008).
    fn outline(&self, p: DVec3, alt: bool) -> Option<(Vec<DVec3>, Option<Curve>)> {
        let closed = |c: &[DVec3]| Some((c.iter().chain(&c[..1]).copied().collect(), None));
        let curve = |c: Curve| Some((c.points(), Some(c)));
        let segments = self.s.segments;
        match (self.shape, &self.s.clicks[..]) {
            (Shape::Rectangle, &[c]) => closed(&rectangle(c, p, self.s.face.unwrap_or_else(|| least_axis(p - c)), alt)?),
            (Shape::Circle | Shape::Polygon, &[c]) => {
                let start = p - c;
                let polygon = self.shape == Shape::Polygon;
                (start.length() > TOLERANCE).then_some(())?;
                curve(Curve { centre: c, normal: self.normal(), start, sweep: TAU, segments, polygon })
            }
            (_, &[c]) => (c.distance(p) > TOLERANCE).then(|| (vec![c, p], None)),
            (Shape::RotatedRectangle, &[a, b]) => {
                let side = perpendicular(p, b, (b - a).normalize());
                (side.length() > TOLERANCE).then_some(())?;
                closed(&[a, b, b + side, a + side])
            }
            (Shape::TwoPointArc, &[a, b]) => curve(two_point_arc(a, b, p, segments)?),
            (Shape::Arc, &[c, s]) => {
                (self.s.sweep.abs() > 1e-9).then_some(())?;
                curve(Curve { centre: c, normal: self.normal(), start: s - c, sweep: self.s.sweep, segments, polygon: false })
            }
            _ => None,
        }
    }

    /// The preview's points, joined in order.
    pub fn preview(&self) -> Vec<DVec3> {
        self.outline(self.cursor, self.alt).map(|o| o.0).unwrap_or_default()
    }

    /// A click at the cursor; `face` is the normal of the face under it, if any. Returns what it
    /// committed, if the mesh changed.
    pub fn click(&mut self, mesh: &mut Mesh, face: Option<DVec3>) -> Option<Commit> {
        let p = self.cursor;
        if self.s.clicks.is_empty() {
            (self.s.face, self.s.sweep, self.last) = (face, 0.0, None);
            self.s.clicks.push(p);
            return None;
        }
        if self.s.clicks.len() + 1 < self.shape.clicks() {
            if self.outline(p, self.alt).is_some() {
                self.s.clicks.push(p);
            }
            return None;
        }
        let (points, curve) = self.outline(p, self.alt)?;
        let before = mesh.clone();
        if !mesh.add_polyline(&points, curve) {
            return None;
        }
        self.s.alt = self.alt;
        self.last = Some((before, self.s.clone(), p));
        self.s.clicks.clear();
        Some(Commit::New)
    }

    /// A value typed into the Measurements box: applied to the shape in progress, else to the last
    /// shape drawn, which it redraws (SHAPE-010).
    pub fn typed(&mut self, mesh: &mut Mesh, text: &str) -> Typed {
        if !self.s.clicks.is_empty() {
            let clicks = self.s.clicks.len();
            return match self.value(text) {
                None => Typed::Bad,
                Some(None) => Typed::Set,
                Some(Some(p)) => match self.click_at(mesh, p) {
                    Some(c) => Typed::Committed(c),
                    None if self.s.clicks.len() > clicks => Typed::Set,
                    None => Typed::Bad,
                },
            };
        }
        let Some((before, state, end)) = self.last.clone() else {
            // A count with no shape sets the next shape's (SHAPE-005).
            let Some(n) = self.count(text) else { return Typed::Bad };
            self.s.segments = n;
            return Typed::Set;
        };
        let (saved, cursor, alt) = (std::mem::replace(&mut self.s, state), self.cursor, self.alt);
        (self.cursor, self.alt) = (end, self.s.alt);
        let after = std::mem::replace(mesh, before);
        let committed = self.value(text).and_then(|p| self.click_at(mesh, p.unwrap_or(end)));
        (self.cursor, self.alt) = (cursor, alt);
        if committed.is_none() {
            *mesh = after;
            self.s = saved;
            return Typed::Bad;
        }
        Typed::Committed(Commit::Amend)
    }

    /// A click at `p` rather than at the cursor.
    fn click_at(&mut self, mesh: &mut Mesh, p: DVec3) -> Option<Commit> {
        let cursor = std::mem::replace(&mut self.cursor, p);
        let committed = self.click(mesh, None);
        self.cursor = cursor;
        committed
    }

    /// Rotated Rectangle with corners `a` and `b`: the drawing plane's direction perpendicular to the
    /// first side, on the cursor's side, and the plane's normal made perpendicular to the first side.
    fn side_axes(&self, a: DVec3, b: DVec3) -> Option<(DVec3, DVec3)> {
        let e = (b - a).normalize();
        let base = self.normal().cross(e).try_normalize()?;
        Some((base * sign((self.cursor - b).dot(base)), e.cross(base)))
    }

    /// A segment count such as `12s`, for the shapes that have one.
    fn count(&self, text: &str) -> Option<usize> {
        let n: usize = text.trim().strip_suffix(['s', 'S'])?.trim().parse().ok()?;
        let min = match self.shape {
            Shape::Rectangle | Shape::RotatedRectangle => return None,
            Shape::Circle | Shape::Polygon => 3,
            Shape::Arc | Shape::TwoPointArc => 1,
        };
        (min..=999).contains(&n).then_some(n)
    }

    /// Applies `text` to the shape in progress: a segment count is set, giving `Some(None)`; any
    /// other value gives the point it places the next click at.
    fn value(&mut self, text: &str) -> Option<Option<DVec3>> {
        if let Some(n) = self.count(text) {
            self.s.segments = n;
            return Some(None);
        }
        let (n, p) = (self.normal(), self.cursor);
        let at = match (self.shape, &self.s.clicks[..]) {
            (Shape::Rectangle, &[c]) => {
                let (l, w) = text.split_once(',')?;
                let (l, w) = (parse_length(l)?, parse_length(w)?);
                let (u, v) = plane_axes(self.s.face.unwrap_or_else(|| least_axis(p - c)));
                let half = if self.alt { 0.5 } else { 1.0 };
                c + (u * sign((p - c).dot(u)) * l + v * sign((p - c).dot(v)) * w) * half
            }
            (Shape::RotatedRectangle, &[a, b]) => {
                let (w, angle) = text.split_once(',')?;
                let (w, angle) = (parse_length(w)?, angle.trim().parse::<f64>().ok()?.to_radians());
                let (side, up) = self.side_axes(a, b)?;
                b + (side * angle.cos() + up * angle.sin()) * w
            }
            (Shape::TwoPointArc, &[a, b]) => {
                let (mid, chord) = ((a + b) / 2.0, b - a);
                let bulge = perpendicular(p, mid, chord.normalize());
                let dir = bulge.try_normalize().or_else(|| n.cross(chord).try_normalize())?;
                let h = match text.trim().strip_suffix(['r', 'R']) {
                    Some(r) => bulge_for_radius(chord.length(), parse_length(r)?, bulge.length() > chord.length() / 2.0)?,
                    None => parse_length(text)?,
                };
                mid + dir * h
            }
            (Shape::Arc, &[_, _]) => {
                let angle = text.trim().parse::<f64>().ok()?.to_radians();
                (angle.abs() > 1e-9 && angle.abs() <= TAU).then_some(())?;
                self.s.sweep = angle * sign(self.s.sweep);
                p
            }
            // A length from the first click towards the cursor: a side, a chord or a radius.
            (_, &[c]) => c + (p - c).try_normalize()? * parse_length(text)?,
            _ => return None,
        };
        Some(Some(at))
    }

    /// The mesh as it was before the last shape drawn.
    pub fn before(&self) -> Option<&Mesh> {
        self.last.as_ref().map(|l| &l.0)
    }

    /// Esc: discards the shape in progress (SHAPE-011).
    pub fn escape(&mut self) {
        self.s.clicks.clear();
    }

    /// Ends the shape in progress and forgets the last one, so no typed value changes it (UNDO-005).
    pub fn forget(&mut self) {
        self.escape();
        self.last = None;
    }

    /// The status bar hint for the next click (SHAPE-001).
    pub fn hint(&self) -> &'static str {
        let mac = cfg!(target_os = "macos");
        match (self.shape, self.s.clicks.len()) {
            (Shape::Rectangle, 0) if mac => "Select first corner. Option = Draw from center.",
            (Shape::Rectangle, 0) => "Select first corner. Alt = Draw from center.",
            (Shape::Rectangle, _) if mac => "Select opposite corner or enter value. Option = Draw from center.",
            (Shape::Rectangle, _) => "Select opposite corner or enter value. Alt = Draw from center.",
            (Shape::RotatedRectangle, 0) => "Select first corner. Shift = Lock direction and plane.",
            (Shape::RotatedRectangle, 1) if mac => {
                "Select second corner or enter value. Shift = Lock direction and plane, Command = Lock drawing plane."
            }
            (Shape::RotatedRectangle, 1) => "Select second corner or enter value. Shift = Lock direction and plane, Alt = Lock drawing plane.",
            (Shape::RotatedRectangle, _) if mac => {
                "Select third corner or enter value. Shift = Lock direction and plane, Command = Lock drawing plane."
            }
            (Shape::RotatedRectangle, _) => "Select third corner or enter value. Shift = Lock direction and plane, Alt = Lock drawing plane.",
            (Shape::Circle | Shape::Polygon, 0) => "Select center point. Shift = Lock inference.",
            (Shape::Circle, _) => "Select edge of circle or enter value. Shift = Lock inference.",
            (Shape::Polygon, _) => "Select edge of polygon or enter value. Shift = Lock inference.",
            (Shape::TwoPointArc, 0) => "Select start point. Arrows = Lock direction.",
            (Shape::TwoPointArc, 1) => "Select end point or enter value. Arrows = Lock direction.",
            (Shape::TwoPointArc, _) => "Select bulge amount or enter value.",
            (Shape::Arc, 0) => "Select center point. Arrows = Lock direction.",
            (Shape::Arc, 1) => "Select start of arc or enter value. Arrows = Lock direction.",
            (Shape::Arc, _) => "Select end of arc or enter value.",
        }
    }

    /// The Measurements box's label and the shape's current size (SHAPE-001, SHAPE-008).
    pub fn measurement(&self) -> (&'static str, String) {
        let p = self.cursor;
        let length = |a: DVec3, b: DVec3| format_length(a.distance(b));
        match (self.shape, &self.s.clicks[..]) {
            (Shape::Rectangle, &[c]) => {
                let size = rectangle(c, p, self.s.face.unwrap_or_else(|| least_axis(p - c)), self.alt)
                    .map_or(String::new(), |r| format!("{}, {}", length(r[0], r[1]), length(r[0], r[3])));
                ("Dimensions", size)
            }
            (Shape::Rectangle, _) => ("Dimensions", String::new()),
            (Shape::Circle | Shape::Polygon, []) => ("Sides", self.s.segments.to_string()),
            (Shape::Circle | Shape::Polygon | Shape::Arc, &[c]) => ("Radius", length(c, p)),
            (Shape::Arc, []) => ("Radius", String::new()),
            (Shape::Arc, _) => ("Angle", format!("{:.1}°", self.s.sweep.to_degrees().abs())),
            (Shape::RotatedRectangle | Shape::TwoPointArc, []) => ("Length", String::new()),
            (_, &[c]) => ("Length", length(c, p)),
            (Shape::RotatedRectangle, &[a, b]) => {
                let side = perpendicular(p, b, (b - a).normalize());
                let angle = self.side_axes(a, b).map_or(0.0, |(s, up)| side.dot(up).atan2(side.dot(s)));
                ("Width, Angle", format!("{}, {:.1}°", format_length(side.length()), angle.to_degrees()))
            }
            (_, &[a, b]) => ("Bulge", format_length(perpendicular(p, (a + b) / 2.0, (b - a).normalize()).length())),
            _ => ("", String::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::dvec3;

    /// Hovers and clicks each point in turn.
    fn draw(t: &mut ShapeTool, m: &mut Mesh, points: &[DVec3]) -> Option<Commit> {
        let mut last = None;
        for &p in points {
            t.hover(p, t.alt);
            last = t.click(m, None);
        }
        last
    }

    fn bounds(m: &Mesh) -> (DVec3, DVec3) {
        m.bounds().unwrap()
    }

    fn close(a: DVec3, b: DVec3) -> bool {
        a.distance(b) < 1e-6
    }

    // SHAPE-003, SHAPE-009
    #[test]
    fn shape_003_two_clicks_draw_a_rectangle_face() {
        let (mut t, mut m) = (ShapeTool::new(Shape::Rectangle), Mesh::new());
        assert_eq!(draw(&mut t, &mut m, &[DVec3::ZERO]), None);
        t.hover(dvec3(1000.0, 800.0, 0.0), false);
        assert_eq!(t.measurement(), ("Dimensions", "1000 mm, 800 mm".to_owned()));
        assert_eq!(t.preview().len(), 5);
        assert_eq!(m, Mesh::new(), "SHAPE-008: the preview leaves the model alone");
        assert_eq!(t.click(&mut m, None), Some(Commit::New));
        assert_eq!((m.faces().len(), m.edges().len()), (1, 4));
        assert!(t.clicks().is_empty());
        // Typed straight after the first click, or with the cursor on the red axis, it stays on the ground.
        let mut m = Mesh::new();
        draw(&mut t, &mut m, &[DVec3::ZERO]);
        assert_eq!(t.typed(&mut m, "3000,2000"), Typed::Committed(Commit::New));
        assert_eq!(bounds(&m), (DVec3::ZERO, dvec3(3000.0, 2000.0, 0.0)));
        let mut m = Mesh::new();
        draw(&mut t, &mut m, &[DVec3::ZERO]);
        t.hover(dvec3(800.0, 0.0, 0.0), false);
        assert_eq!(t.typed(&mut m, "3000,2000"), Typed::Committed(Commit::New));
        assert_eq!(bounds(&m), (DVec3::ZERO, dvec3(3000.0, 2000.0, 0.0)));
        // Drawn upright when the cursor leaves the ground along blue.
        let mut m = Mesh::new();
        draw(&mut t, &mut m, &[dvec3(0.0, 0.0, 0.0), dvec3(1000.0, 0.0, 800.0)]);
        assert_eq!(bounds(&m), (DVec3::ZERO, dvec3(1000.0, 0.0, 800.0)));
    }

    // SHAPE-003
    #[test]
    fn shape_003_alt_draws_from_the_centre_and_typed_sizes_follow_the_cursor() {
        let (mut t, mut m) = (ShapeTool::new(Shape::Rectangle), Mesh::new());
        draw(&mut t, &mut m, &[DVec3::ZERO]);
        t.hover(dvec3(300.0, 200.0, 0.0), true);
        assert_eq!(t.typed(&mut m, "2000,1000"), Typed::Committed(Commit::New));
        assert_eq!(bounds(&m), (dvec3(-1000.0, -500.0, 0.0), dvec3(1000.0, 500.0, 0.0)));
        // Towards the cursor's quadrant, and away from it for a negative value.
        let mut m = Mesh::new();
        draw(&mut t, &mut m, &[DVec3::ZERO]);
        t.hover(dvec3(-300.0, 200.0, 0.0), false);
        assert_eq!(t.typed(&mut m, "1m,-500"), Typed::Committed(Commit::New));
        assert_eq!(bounds(&m), (dvec3(-1000.0, -500.0, 0.0), dvec3(0.0, 0.0, 0.0)));
        draw(&mut t, &mut m, &[dvec3(5000.0, 0.0, 0.0)]);
        assert_eq!(t.typed(&mut m, "1000"), Typed::Bad, "a rectangle takes two lengths");
        assert_eq!(t.typed(&mut m, "1000,0"), Typed::Bad, "MEAS-003: no zero sides");
    }

    // SHAPE-010, UNDO-001
    #[test]
    fn shape_010_typing_after_a_shape_redraws_it() {
        let (mut t, mut m) = (ShapeTool::new(Shape::Rectangle), Mesh::new());
        draw(&mut t, &mut m, &[DVec3::ZERO, dvec3(1000.0, 800.0, 0.0)]);
        t.hover(dvec3(9000.0, -9000.0, 0.0), false);
        assert_eq!(t.typed(&mut m, "3000,2000"), Typed::Committed(Commit::Amend));
        assert_eq!((bounds(&m), m.faces().len()), ((DVec3::ZERO, dvec3(3000.0, 2000.0, 0.0)), 1));
        assert_eq!(t.typed(&mut m, "x"), Typed::Bad);
        assert_eq!(bounds(&m).1, dvec3(3000.0, 2000.0, 0.0), "a bad value changes nothing");
        t.forget();
        assert_eq!(t.typed(&mut m, "10,10"), Typed::Bad, "UNDO-005: nothing to change after undo");
    }

    // SHAPE-004
    #[test]
    fn shape_004_rotated_rectangle_from_a_length_and_a_width_and_angle() {
        let (mut t, mut m) = (ShapeTool::new(Shape::RotatedRectangle), Mesh::new());
        draw(&mut t, &mut m, &[DVec3::ZERO]);
        t.hover(dvec3(10.0, 0.0, 0.0), false);
        assert_eq!(t.measurement().0, "Length");
        assert_eq!(t.typed(&mut m, "3000"), Typed::Set);
        assert_eq!(t.clicks(), [DVec3::ZERO, dvec3(3000.0, 0.0, 0.0)]);
        t.hover(dvec3(1500.0, 700.0, 0.0), false);
        assert_eq!(t.measurement(), ("Width, Angle", "700 mm, 0.0°".to_owned()));
        assert_eq!(t.typed(&mut m, "2400,90"), Typed::Committed(Commit::New));
        assert_eq!(m.faces().len(), 1);
        let (lo, hi) = bounds(&m);
        assert!(close(lo, DVec3::ZERO) && close(hi, dvec3(3000.0, 0.0, 2400.0)), "{lo} {hi}");
        // On the negative side, 90° still turns up, towards the plane's normal.
        let mut m = Mesh::new();
        draw(&mut t, &mut m, &[DVec3::ZERO, dvec3(3000.0, 0.0, 0.0)]);
        t.hover(dvec3(1500.0, -700.0, 0.0), false);
        assert_eq!(t.measurement(), ("Width, Angle", "700 mm, 0.0°".to_owned()));
        t.hover(dvec3(1500.0, -700.0, 700.0), false);
        assert!(t.measurement().1.ends_with("45.0°"), "{:?}", t.measurement());
        assert_eq!(t.typed(&mut m, "2400,90"), Typed::Committed(Commit::New));
        let (lo, hi) = bounds(&m);
        assert!(close(lo, DVec3::ZERO) && close(hi, dvec3(3000.0, 0.0, 2400.0)), "{lo} {hi}");
        // Clicked: the far side is perpendicular to the first, at the cursor's distance.
        let mut m = Mesh::new();
        draw(&mut t, &mut m, &[DVec3::ZERO, dvec3(1000.0, 1000.0, 0.0), dvec3(500.0, 1500.0, 0.0)]);
        let far = m.vertices().iter().map(|v| v.pos).find(|p| close(*p, dvec3(500.0, 1500.0, 0.0)));
        assert!(far.is_some() && m.faces().len() == 1);
    }

    // SHAPE-004
    #[test]
    fn shape_004_alt_keeps_the_rectangle_in_the_drawing_plane() {
        let mut t = ShapeTool::new(Shape::RotatedRectangle);
        assert_eq!(t.plane(true), None);
        t.click(&mut Mesh::new(), None);
        assert_eq!(t.plane(false), None);
        assert_eq!(t.plane(true), Some((DVec3::ZERO, DVec3::Z)));
    }

    // SHAPE-005, SHAPE-010
    #[test]
    fn shape_005_circles_and_polygons_with_segment_counts() {
        let (mut t, mut m) = (ShapeTool::new(Shape::Circle), Mesh::new());
        assert_eq!(t.measurement(), ("Sides", "24".to_owned()));
        draw(&mut t, &mut m, &[DVec3::ZERO, dvec3(500.0, 0.0, 0.0)]);
        assert_eq!((m.edges().len(), m.faces().len()), (24, 1));
        assert!(!m.curves()[0].polygon);
        assert!(close(m.pos(m.edges()[0].ends[0]), dvec3(500.0, 0.0, 0.0)), "the first segment starts at the click");
        assert_eq!(t.typed(&mut m, "8s"), Typed::Committed(Commit::Amend));
        assert_eq!(m.edges().len(), 8);
        assert_eq!(t.typed(&mut m, "1000"), Typed::Committed(Commit::Amend));
        assert_eq!((m.edges().len(), bounds(&m).1.x.round()), (8, 1000.0));
        assert_eq!(t.typed(&mut m, "2s"), Typed::Bad);
        // Before the centre, a count sets the next circle's; during one, that circle's.
        let (mut t, mut m) = (ShapeTool::new(Shape::Polygon), Mesh::new());
        assert_eq!(t.typed(&mut m, "5s"), Typed::Set);
        draw(&mut t, &mut m, &[DVec3::ZERO]);
        t.hover(dvec3(0.0, 300.0, 0.0), false);
        assert_eq!(t.measurement(), ("Radius", "300 mm".to_owned()));
        assert_eq!(t.typed(&mut m, "7s"), Typed::Set);
        assert_eq!(t.typed(&mut m, "400"), Typed::Committed(Commit::New));
        assert_eq!(m.edges().len(), 7);
        assert!(m.curves()[0].polygon && (m.curves()[0].start.length() - 400.0).abs() < 1e-9);
    }

    // SHAPE-006
    #[test]
    fn shape_006_two_point_arc_by_bulge_radius_and_segments() {
        let (mut t, mut m) = (ShapeTool::new(Shape::TwoPointArc), Mesh::new());
        draw(&mut t, &mut m, &[DVec3::ZERO]);
        t.hover(dvec3(800.0, 0.0, 0.0), false);
        assert_eq!(t.typed(&mut m, "1000"), Typed::Set, "the chord's length");
        t.hover(dvec3(200.0, 100.0, 0.0), false);
        assert_eq!(t.measurement(), ("Bulge", "100 mm".to_owned()));
        assert_eq!(t.typed(&mut m, "500"), Typed::Committed(Commit::New));
        assert_eq!(m.edges().len(), 12);
        let c = &m.curves()[0];
        assert!(close(c.centre, dvec3(500.0, 0.0, 0.0)) && (c.sweep - std::f64::consts::PI).abs() < 1e-9);
        assert!(m.vertices().iter().any(|v| close(v.pos, dvec3(500.0, 500.0, 0.0))));
        assert_eq!(t.typed(&mut m, "6s"), Typed::Committed(Commit::Amend));
        assert_eq!(m.edges().len(), 6);
        assert_eq!(t.typed(&mut m, "1000r"), Typed::Committed(Commit::Amend));
        assert!((m.curves().last().unwrap().start.length() - 1000.0).abs() < 1e-9);
        assert!(bounds(&m).1.y < 500.0, "half a circle or less stays so");
        assert_eq!(t.typed(&mut m, "100r"), Typed::Bad, "shorter than half the chord");
    }

    // SHAPE-007
    #[test]
    fn shape_007_arc_sweep_follows_the_cursor_past_a_half_turn() {
        let (mut t, mut m) = (ShapeTool::new(Shape::Arc), Mesh::new());
        draw(&mut t, &mut m, &[DVec3::ZERO, dvec3(1000.0, 0.0, 0.0)]);
        for deg in (10..=270).step_by(20) {
            let a = (deg as f64).to_radians();
            t.hover(dvec3(a.cos(), a.sin(), 0.0) * 700.0, false);
        }
        assert_eq!(t.measurement(), ("Angle", "270.0°".to_owned()));
        assert_eq!(t.click(&mut m, None), Some(Commit::New));
        assert_eq!(m.edges().len(), 12);
        assert!(close(m.vertices().iter().map(|v| v.pos).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap(), dvec3(0.0, -1000.0, 0.0)));
        assert_eq!(t.typed(&mut m, "90"), Typed::Committed(Commit::Amend));
        assert!(close(bounds(&m).1, dvec3(1000.0, 1000.0, 0.0)) && bounds(&m).0.y.abs() < 1e-9);
    }

    // SHAPE-011
    #[test]
    fn shape_011_escape_discards_the_shape() {
        let (mut t, mut m) = (ShapeTool::new(Shape::Circle), Mesh::new());
        draw(&mut t, &mut m, &[DVec3::ZERO]);
        t.escape();
        assert!(t.clicks().is_empty() && t.preview().is_empty());
        assert_eq!(m, Mesh::new());
    }
}
