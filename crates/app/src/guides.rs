//! The Tape Measure tool (spec: guides.md): guide lines, guide points, and measuring, which can
//! resize the model.

use glam::DVec3;
use sketchy_core::guide::{GuideItem, offset_end, tape_line};
use sketchy_core::mesh::TOLERANCE;
use sketchy_core::units::parse_length;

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
}
