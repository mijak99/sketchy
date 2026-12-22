//! The Tape Measure (spec: guides.md): guide lines, guide points, and measuring, which can resize
//! the model. The Protractor: angled guide lines, and measuring angles.

use glam::DVec3;
use sketchy_core::guide::{GuideItem, angle_line, offset_end, tape_line};
use sketchy_core::mesh::TOLERANCE;
use sketchy_core::units::parse_length;

use crate::transform::{parse_angle, sign};

/// What the Tape Measure's clicks make; a tap of Ctrl goes to the next (GUIDE-006).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    GuideLine,
    GuidePoint,
    Measure,
}

impl Mode {
    pub fn next(self) -> Mode {
        match self {
            Mode::GuideLine => Mode::GuidePoint,
            Mode::GuidePoint => Mode::Measure,
            Mode::Measure => Mode::GuideLine,
        }
    }
}

/// What a click or a typed value completes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Guide(GuideItem),
    /// Scale what is being edited by this factor (GUIDE-009).
    Resize(f64),
}

const TOO_NEAR: &str = "Click away from the start point.";

#[derive(Default)]
pub struct TapeTool {
    pub mode: Mode,
    /// The start point, and the direction of the edge or guide line it is on.
    start: Option<(DVec3, Option<DVec3>)>,
    end: DVec3,
    /// The last distance measured, which a typed length resizes to.
    measured: Option<f64>,
}

impl TapeTool {
    pub fn start(&self) -> Option<DVec3> {
        self.start.map(|s| s.0)
    }

    /// Where the tape ends; it follows the cursor.
    pub fn end(&self) -> DVec3 {
        self.end
    }

    /// Whether Esc has something to clear.
    pub fn busy(&self) -> bool {
        self.start.is_some() || self.measured.is_some()
    }

    pub fn hover(&mut self, cursor: DVec3) {
        self.end = match self.start {
            Some((a, along)) if self.mode == Mode::GuideLine => offset_end(a, along, cursor),
            _ => cursor,
        };
    }

    /// A click at `p`, on an edge or guide line running `along` (GUIDE-007, GUIDE-008, GUIDE-009).
    /// Refused, the start point stays.
    pub fn click(&mut self, p: DVec3, along: Option<DVec3>) -> Result<Option<Outcome>, &'static str> {
        if self.mode == Mode::GuidePoint {
            return Ok(Some(Outcome::Guide(GuideItem::Point(p))));
        }
        self.hover(p);
        let Some((a, _)) = self.start else {
            (self.start, self.end, self.measured) = (Some((p, along)), p, None);
            return Ok(None);
        };
        if self.mode == Mode::GuideLine {
            return self.line().map(Some);
        }
        let d = a.distance(self.end);
        if d <= TOLERANCE {
            return Err("Nothing to measure.");
        }
        (self.start, self.measured) = (None, Some(d));
        Ok(None)
    }

    /// Finishes the guide line under way.
    fn line(&mut self) -> Result<Outcome, &'static str> {
        let g = self.preview().ok_or(TOO_NEAR)?;
        self.start = None;
        Ok(Outcome::Guide(g))
    }

    /// A typed length: how far the guide line under way goes, or the true length of the distance
    /// measured (GUIDE-007, GUIDE-009). `Ok(None)` for a value it cannot use.
    pub fn typed(&mut self, text: &str) -> Result<Option<Outcome>, &'static str> {
        let Some(length) = parse_length(text).filter(|l| l.is_finite() && *l > TOLERANCE) else { return Ok(None) };
        match (self.mode, self.start, self.measured) {
            (Mode::GuideLine, Some((a, _)), _) => {
                let v = self.end - a;
                if v.length() <= TOLERANCE {
                    return Err(TOO_NEAR);
                }
                self.end = a + v.normalize() * length;
                self.line().map(Some)
            }
            (Mode::Measure, None, Some(d)) => Ok(Some(Outcome::Resize(length / d))),
            _ => Ok(None),
        }
    }

    /// The distance the Measurements box shows.
    pub fn shown(&self) -> f64 {
        self.measured.or(self.start().map(|a| a.distance(self.end))).unwrap_or(0.0)
    }

    /// The guide line a click would place.
    pub fn preview(&self) -> Option<GuideItem> {
        let (a, along) = self.start.filter(|_| self.mode == Mode::GuideLine)?;
        tape_line(a, along, self.end)
    }

    pub fn escape(&mut self) {
        (self.start, self.measured) = (None, None);
    }

    pub fn hint(&self) -> &'static str {
        let mac = cfg!(target_os = "macos");
        match (self.mode, self.start.is_some()) {
            (Mode::GuideLine, false) if mac => "Click the start point of a guide line. Option = change mode.",
            (Mode::GuideLine, false) => "Click the start point of a guide line. Ctrl = change mode.",
            (Mode::GuideLine, true) => "Click to place the guide line or enter a distance.",
            (Mode::GuidePoint, _) if mac => "Click to place a guide point. Option = change mode.",
            (Mode::GuidePoint, _) => "Click to place a guide point. Ctrl = change mode.",
            (Mode::Measure, true) => "Click the end point.",
            (Mode::Measure, false) if self.measured.is_some() => "Enter a length to resize the model, or click to measure again.",
            (Mode::Measure, false) if mac => "Click the start point of the measurement. Option = change mode.",
            (Mode::Measure, false) => "Click the start point of the measurement. Ctrl = change mode.",
        }
    }
}

#[derive(Default)]
pub struct ProtractorTool {
    /// The normal locked by an arrow key.
    pub locked: Option<DVec3>,
    /// Clicks only measure the angle; toggled by tapping Ctrl.
    pub measure_only: bool,
    /// After the first click: the vertex and the plane's normal.
    centre: Option<(DVec3, DVec3)>,
    /// After the second click: a point in the zero-degree direction.
    start: Option<DVec3>,
    /// The angle under way, or else the last, in radians.
    angle: f64,
}

impl ProtractorTool {
    /// The vertex and the plane's normal, once placed.
    pub fn plane(&self) -> Option<(DVec3, DVec3)> {
        self.centre
    }

    /// A point in the zero-degree direction, once picked.
    pub fn start_point(&self) -> Option<DVec3> {
        self.start
    }

    /// The cursor at `p` on the protractor's plane sets the angle.
    pub fn hover(&mut self, p: DVec3) {
        let (Some((c, n)), Some(s)) = (self.centre, self.start) else { return };
        let (u, w) = (s - c, p - c);
        if w.length() > TOLERANCE {
            self.angle = u.cross(w).dot(n).atan2(u.dot(w));
        }
    }

    /// A click at `p` (on the protractor's plane after the first): places the vertex with
    /// `normal`, picks the zero-degree direction, then finishes at the angle (GUIDE-010).
    pub fn click(&mut self, p: DVec3, normal: DVec3) -> Option<GuideItem> {
        match (self.centre, self.start) {
            (None, _) => self.centre = Some((p, normal)),
            (Some((c, _)), None) if p.distance(c) > TOLERANCE => (self.start, self.angle) = (Some(p), 0.0),
            (Some(_), None) => {}
            (Some(_), Some(_)) => {
                self.hover(p);
                return self.finish();
            }
        }
        None
    }

    /// The guide at the angle under way, which ends; the angle stays in the Measurements box.
    fn finish(&mut self) -> Option<GuideItem> {
        let g = self.preview();
        (self.centre, self.start) = (None, None);
        g
    }

    /// A typed angle or slope finishes the angle under way, turning the way the cursor has.
    /// Returns whether it could be used, and the guide it makes.
    pub fn typed(&mut self, text: &str) -> (bool, Option<GuideItem>) {
        let (Some(_), Some(a)) = (self.start, parse_angle(text)) else { return (false, None) };
        self.angle = a * sign(self.angle);
        (true, self.finish())
    }

    /// The angle the Measurements box shows, in degrees.
    pub fn shown(&self) -> f64 {
        self.angle.to_degrees()
    }

    /// The guide line a click would place.
    pub fn preview(&self) -> Option<GuideItem> {
        let ((c, n), s) = self.centre.zip(self.start).filter(|_| !self.measure_only)?;
        Some(angle_line(c, n, s - c, self.angle))
    }

    pub fn escape(&mut self) {
        (self.centre, self.start, self.angle) = (None, None, 0.0);
    }

    pub fn hint(&self) -> &'static str {
        match (self.centre.is_some(), self.start.is_some()) {
            (false, _) if self.measure_only && cfg!(target_os = "macos") => "Measuring only: click the vertex of the angle. Option = toggle guide, Arrows = Lock plane.",
            (false, _) if self.measure_only => "Measuring only: click the vertex of the angle. Ctrl = toggle guide, Arrows = Lock plane.",
            (false, _) if cfg!(target_os = "macos") => "Click the vertex of the angle. Option = toggle guide, Arrows = Lock plane.",
            (false, _) => "Click the vertex of the angle. Ctrl = toggle guide, Arrows = Lock plane.",
            (true, false) => "Click to set the zero-degree direction.",
            (true, true) => "Click the angle or enter a value.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::dvec3;

    // GUIDE-006
    #[test]
    fn guide_006_modes_cycle() {
        assert_eq!(Mode::default(), Mode::GuideLine);
        assert_eq!(Mode::GuideLine.next(), Mode::GuidePoint);
        assert_eq!(Mode::GuidePoint.next(), Mode::Measure);
        assert_eq!(Mode::Measure.next(), Mode::GuideLine);
    }

    // GUIDE-007
    #[test]
    fn guide_007_two_clicks_make_a_guide_line() {
        let mut t = TapeTool::default();
        assert_eq!(t.click(DVec3::ZERO, Some(DVec3::X)), Ok(None));
        assert_eq!(t.click(dvec3(500.0, 0.0, 0.0), None), Err(TOO_NEAR), "along the edge is no offset");
        assert_eq!(t.start(), Some(DVec3::ZERO), "refused, the start stays");
        let g = GuideItem::Line { origin: dvec3(0.0, 300.0, 0.0), dir: DVec3::X };
        assert_eq!(t.click(dvec3(500.0, 300.0, 0.0), None), Ok(Some(Outcome::Guide(g))));
        assert!(!t.busy());
    }

    // GUIDE-009
    #[test]
    fn guide_009_a_typed_length_after_measuring_gives_the_factor() {
        let mut t = TapeTool { mode: Mode::Measure, ..Default::default() };
        assert_eq!(t.typed("2000"), Ok(None), "nothing measured yet");
        t.click(DVec3::ZERO, None).unwrap();
        assert_eq!(t.click(DVec3::ZERO, None), Err("Nothing to measure."));
        assert_eq!(t.click(dvec3(1000.0, 0.0, 0.0), None), Ok(None));
        t.hover(dvec3(5000.0, 0.0, 0.0));
        assert_eq!(t.shown(), 1000.0, "the distance stays as the cursor moves on");
        for bad in ["0", "-5", "x", &"9".repeat(400)] {
            assert_eq!(t.typed(bad), Ok(None), "{bad}");
        }
        assert_eq!(t.typed("2000"), Ok(Some(Outcome::Resize(2.0))));
    }

    // GUIDE-010
    #[test]
    fn guide_010_three_clicks_or_a_typed_angle() {
        let c = dvec3(200.0, 200.0, 0.0);
        let placed = |measure_only| {
            let mut t = ProtractorTool { measure_only, ..Default::default() };
            assert_eq!(t.click(c, DVec3::Z), None);
            assert_eq!(t.click(c, DVec3::Z), None);
            assert_eq!(t.start_point(), None, "the vertex gives no direction");
            assert_eq!(t.click(dvec3(700.0, 200.0, 0.0), DVec3::Z), None);
            t
        };
        let dir = |g| match g {
            Some(GuideItem::Line { origin, dir }) if origin == c => dir,
            g => panic!("{g:?}"),
        };
        let up = dvec3(200.0, 700.0, 0.0);
        assert!(dir(placed(false).click(up, DVec3::Z)).distance(DVec3::Y) < 1e-9);
        let (ok, g) = placed(false).typed("45");
        assert!(ok && dir(g).distance(dvec3(1.0, 1.0, 0.0).normalize()) < 1e-9);
        // A typed angle turns the way the cursor has.
        let mut t = placed(false);
        t.hover(dvec3(500.0, 100.0, 0.0));
        assert!(dir(t.typed("1:1").1).distance(dvec3(1.0, -1.0, 0.0).normalize()) < 1e-9);
        assert_eq!(t.typed("45"), (false, None), "with no angle under way");
        // A cursor drifting along a slanting zero direction has not turned, whatever the rounding.
        for k in 1..50 {
            let mut t = ProtractorTool::default();
            let along = dvec3(0.3, 0.7, 0.0).normalize();
            t.click(c, DVec3::Z);
            t.click(c + along * 311.7, DVec3::Z);
            t.hover(c + along * (40.0 + k as f64 * 13.3));
            let d = dir(t.typed("45").1);
            assert!(along.cross(d).z > 0.0, "step {k}: {d}");
        }

        let mut t = placed(true);
        assert_eq!(t.click(up, DVec3::Z), None);
        assert!(t.plane().is_none() && (t.shown() - 90.0).abs() < 1e-9);
        assert_eq!(placed(true).typed("30"), (true, None));
    }
}
