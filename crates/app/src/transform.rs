//! The Move, Rotate and Scale tools (spec: move-rotate-scale.md): one commit per operation,
//! amended by a value typed after it.

use glam::{DAffine3, DVec3};
use sketchy_core::mesh::TOLERANCE;
use sketchy_core::model::Definition;
use sketchy_core::transform::{Bent, Items};
use sketchy_core::units::parse_length;

use crate::line::Commit;

/// The last Move, Rotate or Scale, so a typed value can redo it.
struct Done {
    /// The edit context's definition before it, in model coordinates.
    before: Definition,
    items: Items,
    copy: bool,
    fold: bool,
    /// The copy count and whether the copies divide the way (XFORM-007).
    array: (usize, bool),
}

impl Done {
    /// Redoes it from the mesh before it with `ts`; leaves `mesh` alone when refused or unchanged.
    fn redo(&self, mesh: &mut Definition, ts: &[DAffine3]) -> Result<Option<Commit>, Bent> {
        let mut m = self.before.clone();
        Ok(m.transform(&self.items, ts, self.copy, self.fold)?.then(|| {
            *mesh = m;
            Commit::Amend
        }))
    }

    /// The multiples of the transform its copies are placed at.
    fn multiples(&self) -> Vec<f64> {
        let (n, divide) = self.array;
        (1..=n).map(|k| if divide { k as f64 / n as f64 } else { k as f64 }).collect()
    }
}

/// A copy count: `5x` for copies in a row, `/5` for copies in between (XFORM-007).
fn parse_array(s: &str) -> Option<(usize, bool)> {
    let s = s.trim();
    let (n, divide) = match s.strip_prefix('/') {
        Some(n) => (n, true),
        None => (s.strip_suffix(['x', 'X'])?, false),
    };
    n.trim().parse::<usize>().ok().filter(|&n| n >= 1).map(|n| (n, divide))
}

/// Commits `items` transformed by `t`, keeping what a typed value needs to redo it.
fn commit(mesh: &mut Definition, items: &Items, t: DAffine3, copy: bool, fold: bool) -> Result<Option<Done>, Bent> {
    let before = mesh.clone();
    let changed = mesh.transform(items, &[t], copy, fold)?;
    Ok(changed.then(|| Done { before, items: items.clone(), copy, fold, array: (1, false) }))
}

/// A sign for a typed value: the way moved or turned so far, else positive. Rounding leaves an
/// angle that did not turn a hair either side of zero.
pub(crate) fn sign(x: f64) -> f64 {
    if x < -1e-9 { -1.0 } else { 1.0 }
}

#[derive(Default)]
pub struct MoveTool {
    /// What is moving and the point it moves from.
    moving: Option<(Items, DVec3)>,
    /// The point it moves to.
    to: DVec3,
    /// Copying, toggled by tapping Ctrl (XFORM-006).
    pub copy: bool,
    /// Auto-fold, toggled by tapping Alt (XFORM-003).
    pub fold: bool,
    /// The last move and its vector.
    last: Option<(Done, DVec3)>,
}

impl MoveTool {
    /// The point moved from, while moving.
    pub fn from(&self) -> Option<DVec3> {
        self.moving.as_ref().map(|m| m.1)
    }

    fn vector(&self) -> DVec3 {
        self.from().map_or(DVec3::ZERO, |f| self.to - f)
    }

    /// A press at `from` starts moving `items` (XFORM-004).
    pub fn start(&mut self, items: Items, from: DVec3) {
        (self.moving, self.to, self.last) = (Some((items, from)), from, None);
    }

    pub fn hover(&mut self, p: DVec3) {
        self.to = p;
    }

    /// The distance the Measurements box shows: the one under way, or else the last (XFORM-001).
    pub fn shown(&self) -> f64 {
        if self.moving.is_some() { self.vector().length() } else { self.last.as_ref().map_or(0.0, |l| l.1.length()) }
    }

    /// What is moving and how, for a preview.
    pub fn pending(&self) -> Option<(&Items, DAffine3)> {
        self.moving.as_ref().map(|(items, _)| (items, DAffine3::from_translation(self.vector())))
    }

    /// The last move: the context before it, what moved, where the last copy went, and whether it copied.
    pub fn last_change(&self) -> Option<(&Definition, &Items, DAffine3, bool)> {
        let (done, v) = self.last.as_ref()?;
        let k = done.multiples().last().copied().unwrap_or(1.0);
        Some((&done.before, &done.items, DAffine3::from_translation(*v * k), done.copy))
    }

    /// A click, or the release ending a drag: moves by the vector under way. Refused, the move goes on.
    pub fn click(&mut self, mesh: &mut Definition) -> Result<Option<Commit>, Bent> {
        self.commit(mesh, self.vector())
    }

    fn commit(&mut self, mesh: &mut Definition, v: DVec3) -> Result<Option<Commit>, Bent> {
        let Some((items, from)) = self.moving.take() else { return Ok(None) };
        match commit(mesh, &items, DAffine3::from_translation(v), self.copy, self.fold) {
            Err(b) => {
                self.moving = Some((items, from));
                Err(b)
            }
            Ok(done) => {
                self.last = done.map(|d| (d, v));
                Ok(self.last.as_ref().map(|_| Commit::New))
            }
        }
    }

    /// A typed distance commits the move under way that far, or redoes the last one; after a copy,
    /// `5x` and `/5` make an array (XFORM-005, XFORM-007). `Ok(None)` for a value it cannot use.
    pub fn typed(&mut self, mesh: &mut Definition, text: &str) -> Result<Option<Commit>, Bent> {
        if self.moving.is_some() {
            let (Some(d), Some(dir)) = (parse_length(text), self.vector().try_normalize()) else { return Ok(None) };
            return self.commit(mesh, dir * d);
        }
        let Some((done, v)) = &mut self.last else { return Ok(None) };
        match (parse_array(text), parse_length(text)) {
            (Some(a), _) if done.copy => done.array = a,
            (_, Some(d)) if d.abs() > TOLERANCE => *v = v.normalize() * d,
            _ => return Ok(None),
        }
        let ts: Vec<DAffine3> = done.multiples().iter().map(|&k| DAffine3::from_translation(*v * k)).collect();
        done.redo(mesh, &ts)
    }

    pub fn escape(&mut self) {
        self.moving = None;
    }

    pub fn forget(&mut self) {
        self.escape();
        self.last = None;
    }

    pub fn hint(&self) -> &'static str {
        match (self.moving.is_some(), cfg!(target_os = "macos")) {
            (false, true) => "Select objects to move, then pick two points. Option = toggle Copy, Command = toggle Auto-fold, hold Shift = Lock inference.",
            (false, false) => "Select objects to move, then pick two points. Ctrl = toggle Copy, Alt = toggle Auto-fold, hold Shift = Lock inference.",
            (true, true) => "Pick destination or enter value. Option = toggle Copy, Command = toggle Auto-fold, hold Shift = Lock inference, Arrows = Lock direction.",
            (true, false) => "Pick destination or enter value. Ctrl = toggle Copy, Alt = toggle Auto-fold, hold Shift = Lock inference, Arrows = Lock direction.",
        }
    }
}

/// A rotation by `angle` radians about the axis through `centre` along `normal`.
fn rotation(centre: DVec3, normal: DVec3, angle: f64) -> DAffine3 {
    DAffine3::from_translation(centre) * DAffine3::from_axis_angle(normal, angle) * DAffine3::from_translation(-centre)
}

/// A typed angle in radians: degrees, or a slope `rise:run` (XFORM-009).
pub(crate) fn parse_angle(s: &str) -> Option<f64> {
    let num = |t: &str| t.trim().parse::<f64>().ok().filter(|x| x.is_finite());
    match s.split_once(':') {
        Some((rise, run)) => Some(num(rise)?.atan2(num(run)?)),
        None => Some(num(s)?.to_radians()),
    }
}

#[derive(Default)]
pub struct RotateTool {
    /// The protractor's normal locked by an arrow key (XFORM-008).
    pub locked: Option<DVec3>,
    /// After the first click: what turns, the centre and the protractor's normal.
    centre: Option<(Items, DVec3, DVec3)>,
    /// After the second click: where the angle starts.
    start: Option<DVec3>,
    /// The angle turned so far, in radians.
    angle: f64,
    /// Copying, toggled by tapping Ctrl (XFORM-006).
    pub copy: bool,
    /// The last rotation, its centre, normal and angle.
    last: Option<(Done, DVec3, DVec3, f64)>,
}

impl RotateTool {
    /// The protractor's centre and normal, once placed.
    pub fn plane(&self) -> Option<(DVec3, DVec3)> {
        self.centre.as_ref().map(|c| (c.1, c.2))
    }

    /// Where the angle starts, once picked.
    pub fn start_point(&self) -> Option<DVec3> {
        self.start
    }

    /// A click at `p` (on the protractor's plane after the first): places the protractor with
    /// `normal` for `items`, picks the start of the angle, then commits (XFORM-008).
    pub fn click(&mut self, mesh: &mut Definition, items: Option<Items>, p: DVec3, normal: DVec3) -> Option<Commit> {
        match (&self.centre, self.start) {
            (None, _) => {
                self.centre = items.map(|items| (items, p, normal));
                self.last = self.last.take().filter(|_| self.centre.is_none());
                None
            }
            (Some((_, c, _)), None) => {
                self.start = (p.distance(*c) > TOLERANCE).then_some(p);
                None
            }
            (Some(_), Some(_)) => self.commit(mesh, self.angle),
        }
    }

    fn commit(&mut self, mesh: &mut Definition, angle: f64) -> Option<Commit> {
        let (items, c, n) = self.centre.take()?;
        self.start = None;
        let done = commit(mesh, &items, rotation(c, n, angle), self.copy, true).ok().flatten()?;
        self.last = Some((done, c, n, angle));
        Some(Commit::New)
    }

    /// The cursor at `p` on the protractor's plane turns by the angle from the start to it.
    pub fn hover(&mut self, p: DVec3) {
        let (Some((_, c, n)), Some(s)) = (&self.centre, self.start) else { return };
        let (u, w) = (s - c, p - c);
        if w.length() > TOLERANCE {
            self.angle = u.cross(w).dot(*n).atan2(u.dot(w));
        }
    }

    /// The angle the Measurements box shows, in degrees: the one under way, or else the last (XFORM-001).
    pub fn shown(&self) -> f64 {
        if self.start.is_some() { self.angle } else { self.last.as_ref().map_or(0.0, |l| l.3) }.to_degrees()
    }

    /// What is turning and how, for a preview.
    pub fn pending(&self) -> Option<(&Items, DAffine3)> {
        let (Some((items, c, n)), Some(_)) = (&self.centre, self.start) else { return None };
        Some((items, rotation(*c, *n, self.angle)))
    }

    /// The last rotation: the context before it, what turned, how the last copy turned, and whether it copied.
    pub fn last_change(&self) -> Option<(&Definition, &Items, DAffine3, bool)> {
        let (done, c, n, angle) = self.last.as_ref()?;
        let k = done.multiples().last().copied().unwrap_or(1.0);
        Some((&done.before, &done.items, rotation(*c, *n, *angle * k), done.copy))
    }

    /// A typed angle or slope commits the rotation under way, or redoes the last one; after a copy,
    /// `5x` and `/5` make an array (XFORM-007, XFORM-009).
    pub fn typed(&mut self, mesh: &mut Definition, text: &str) -> Option<Commit> {
        if self.start.is_some() {
            let a = parse_angle(text)?;
            return self.commit(mesh, a * sign(self.angle));
        }
        let (done, c, n, angle) = self.last.as_mut()?;
        match (parse_array(text), parse_angle(text)) {
            (Some(a), _) if done.copy => done.array = a,
            (_, Some(a)) if a != 0.0 => *angle = a * sign(*angle),
            _ => return None,
        }
        let ts: Vec<DAffine3> = done.multiples().iter().map(|&k| rotation(*c, *n, *angle * k)).collect();
        done.redo(mesh, &ts).ok().flatten()
    }

    pub fn escape(&mut self) {
        (self.centre, self.start, self.angle) = (None, None, 0.0);
    }

    pub fn forget(&mut self) {
        self.escape();
        self.last = None;
    }

    pub fn hint(&self) -> &'static str {
        let mac = cfg!(target_os = "macos");
        match (self.centre.is_some(), self.start.is_some()) {
            (false, _) if mac => "Select objects to rotate, then place the protractor. Option = toggle Copy, Arrows = Lock plane.",
            (false, _) => "Select objects to rotate, then place the protractor. Ctrl = toggle Copy, Arrows = Lock plane.",
            (true, false) => "Pick start of the angle.",
            (true, true) if mac => "Pick end of the angle or enter value. Option = toggle Copy.",
            (true, true) => "Pick end of the angle or enter value. Ctrl = toggle Copy.",
        }
    }
}

/// The grips of the box from `lo` to `hi`, each as its direction from the centre: -1, 0 or 1
/// along each axis, leaving out those that coincide on a flat box (XFORM-010).
pub fn grips(lo: DVec3, hi: DVec3) -> Vec<DVec3> {
    let flat = (hi - lo).cmple(DVec3::splat(TOLERANCE));
    (0..27)
        .map(|i| DVec3::new((i / 9) as f64 - 1.0, (i / 3 % 3) as f64 - 1.0, (i % 3) as f64 - 1.0))
        .filter(|g| *g != DVec3::ZERO && (0..3).all(|a| !flat.test(a) || g[a] == 0.0))
        .collect()
}

/// A scale under way: what scales, its box and the grip pressed.
#[derive(Clone)]
struct Scaling {
    items: Items,
    lo: DVec3,
    hi: DVec3,
    grip: DVec3,
}

impl Scaling {
    /// The point that stays put: the opposite grip, or the centre (XFORM-010).
    /// Whether `factor` leaves the grip's span longer than the tolerance (XFORM-011).
    fn usable(&self, factor: f64) -> bool {
        factor.is_finite() && (factor * ((self.hi - self.lo) * self.grip).length()).abs() > TOLERANCE
    }

    fn fixed(&self, about_centre: bool) -> DVec3 {
        let (c, half) = ((self.lo + self.hi) / 2.0, (self.hi - self.lo) / 2.0);
        if about_centre { c } else { c - half * self.grip }
    }

    fn affine(&self, factor: f64, about_centre: bool, swap: bool) -> DAffine3 {
        let flat = (self.hi - self.lo).cmple(DVec3::splat(TOLERANCE));
        let corner = (0..3).all(|a| flat.test(a) || self.grip[a] != 0.0);
        let along = DVec3::select(self.grip.cmpne(DVec3::ZERO), DVec3::splat(factor), DVec3::ONE);
        let scale = if corner != swap { DVec3::splat(factor) } else { along };
        let f = self.fixed(about_centre);
        DAffine3::from_translation(f) * DAffine3::from_scale(scale) * DAffine3::from_translation(-f)
    }
}

#[derive(Default)]
pub struct ScaleTool {
    scaling: Option<Scaling>,
    factor: f64,
    /// Ctrl (Option on macOS) and Shift held: about the centre, and uniform swapped (XFORM-010).
    pub about_centre: bool,
    pub swap: bool,
    /// The last scale, its grip and modifiers, and its factor.
    last: Option<(Done, Scaling, bool, bool, f64)>,
}

impl ScaleTool {
    /// A press on grip `grip` of the box `lo`..`hi` around `items` starts scaling (XFORM-010).
    pub fn start(&mut self, items: Items, lo: DVec3, hi: DVec3, grip: DVec3) {
        (self.scaling, self.factor, self.last) = (Some(Scaling { items, lo, hi, grip }), 1.0, None);
    }

    /// The line the factor is measured along: the fixed point, and from it to the grip.
    pub fn line(&self) -> Option<(DVec3, DVec3)> {
        let s = self.scaling.as_ref()?;
        let f = s.fixed(self.about_centre);
        let grip = (s.lo + s.hi) / 2.0 + (s.hi - s.lo) / 2.0 * s.grip;
        Some((f, grip - f))
    }

    /// The cursor's point `p` on the line sets the factor.
    pub fn hover(&mut self, p: DVec3) {
        if let Some((f, d)) = self.line().filter(|(_, d)| d.length_squared() > 0.0) {
            self.factor = (p - f).dot(d) / d.length_squared();
        }
    }

    /// The factor the Measurements box shows: the one under way, or else the last (XFORM-001).
    pub fn shown(&self) -> f64 {
        if self.scaling.is_some() { self.factor } else { self.last.as_ref().map_or(1.0, |l| l.4) }
    }

    /// What is scaling and how, for a preview.
    pub fn pending(&self) -> Option<(&Items, DAffine3)> {
        let s = self.scaling.as_ref()?;
        Some((&s.items, s.affine(self.factor, self.about_centre, self.swap)))
    }

    /// The last scale: the context before it, what scaled, how, and that it did not copy.
    pub fn last_change(&self) -> Option<(&Definition, &Items, DAffine3, bool)> {
        let (done, s, centre, swap, factor) = self.last.as_ref()?;
        Some((&done.before, &done.items, s.affine(*factor, *centre, *swap), false))
    }

    pub fn click(&mut self, mesh: &mut Definition) -> Option<Commit> {
        self.commit(mesh, self.factor)
    }

    /// Commits a scale by `factor`; one that would shrink the box to a point changes nothing (XFORM-011).
    fn commit(&mut self, mesh: &mut Definition, factor: f64) -> Option<Commit> {
        if !self.scaling.as_ref()?.usable(factor) {
            return None;
        }
        let s = self.scaling.take()?;
        let (centre, swap) = (self.about_centre, self.swap);
        let done = commit(mesh, &s.items, s.affine(factor, centre, swap), false, true).ok().flatten()?;
        self.last = Some((done, s, centre, swap, factor));
        Some(Commit::New)
    }

    /// A typed factor, or a length with a unit for the size from the grip to its opposite, scales
    /// the scale under way or redoes the last one (XFORM-011).
    pub fn typed(&mut self, mesh: &mut Definition, text: &str) -> Option<Commit> {
        let text = text.trim();
        let size = |s: &Scaling| ((s.hi - s.lo) * s.grip).length();
        let unit = text.ends_with(|c: char| c.is_ascii_alphabetic() || c == '\'' || c == '"');
        let factor = |s: &Scaling| if unit { parse_length(text).map(|l| l / size(s)) } else { text.parse::<f64>().ok() };
        if let Some(s) = &self.scaling {
            return self.commit(mesh, factor(s)?);
        }
        let (done, s, centre, swap, last) = self.last.as_mut()?;
        *last = factor(s).filter(|&f| s.usable(f))?;
        done.redo(mesh, &[s.affine(*last, *centre, *swap)]).ok().flatten()
    }

    pub fn escape(&mut self) {
        self.scaling = None;
    }

    pub fn forget(&mut self) {
        self.escape();
        self.last = None;
    }

    pub fn hint(&self) -> &'static str {
        match (self.scaling.is_some(), cfg!(target_os = "macos")) {
            (false, true) => "Select objects, then pick a grip to scale. Option = Scale about center, Shift = toggle Uniform.",
            (false, false) => "Select objects, then pick a grip to scale. Ctrl = Scale about center, Shift = toggle Uniform.",
            (true, true) => "Move to scale, then click or enter value. Option = Scale about center, Shift = toggle Uniform.",
            (true, false) => "Move to scale, then click or enter value. Ctrl = Scale about center, Shift = toggle Uniform.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::dvec3;
    use sketchy_core::mesh::FaceId;

    fn square() -> Definition {
        let mut m = Definition::default();
        let p = [(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0), (0.0, 0.0)];
        m.mesh.add_polyline(&p.map(|(x, y)| dvec3(x, y, 0.0)), None);
        m
    }

    fn face() -> Items {
        Items { faces: vec![FaceId(0)], ..Default::default() }
    }

    fn starts(m: &sketchy_core::mesh::Mesh) -> Vec<f64> {
        let mut xs: Vec<f64> = m.vertices().iter().filter(|v| v.pos.y == 0.0 && (v.pos.x / 100.0).fract() == 0.0).map(|v| v.pos.x).collect();
        xs.sort_by(f64::total_cmp);
        xs.dedup();
        xs
    }

    // XFORM-005, XFORM-007
    #[test]
    fn xform_007_arrays_follow_a_copy_and_keep_their_count() {
        let (mut t, mut m) = (MoveTool { copy: true, ..Default::default() }, square());
        t.start(face(), DVec3::ZERO);
        t.hover(dvec3(10.0, 0.0, 0.0));
        assert_eq!(t.typed(&mut m, "1500"), Ok(Some(Commit::New)));
        assert_eq!(m.mesh.faces().len(), 2);
        assert_eq!(t.typed(&mut m, "5x"), Ok(Some(Commit::Amend)));
        assert_eq!(m.mesh.faces().len(), 6);
        assert!(m.mesh.vertices().iter().any(|v| v.pos == dvec3(7500.0, 0.0, 0.0)));
        assert_eq!(t.typed(&mut m, "/5"), Ok(Some(Commit::Amend)));
        assert_eq!(starts(&m.mesh), [0.0, 300.0, 600.0, 900.0, 1000.0, 1200.0, 1300.0, 1500.0, 1600.0, 1900.0, 2200.0, 2500.0]);
        assert_eq!(t.typed(&mut m, "200"), Ok(Some(Commit::Amend)), "a distance changes the spacing");
        assert!(m.mesh.vertices().iter().any(|v| v.pos == dvec3(200.0, 0.0, 0.0)) && !m.mesh.vertices().iter().any(|v| v.pos.x > 1200.0));
        // Without a copy there is no array.
        let (mut t, mut m) = (MoveTool::default(), square());
        t.start(face(), DVec3::ZERO);
        t.hover(dvec3(10.0, 0.0, 0.0));
        assert_eq!(t.typed(&mut m, "1500"), Ok(Some(Commit::New)));
        assert_eq!(t.typed(&mut m, "5x"), Ok(None));
        assert_eq!(m.mesh.faces().len(), 1);
    }

    // XFORM-009
    #[test]
    fn xform_009_typed_angles_and_slopes() {
        assert_eq!(parse_angle("90"), Some(90f64.to_radians()));
        assert!((parse_angle("3:12").unwrap().to_degrees() - 14.036).abs() < 1e-3);
        assert_eq!(parse_angle("x"), None);
        let (mut t, mut m) = (RotateTool::default(), square());
        t.click(&mut m, Some(face()), DVec3::ZERO, DVec3::Z);
        t.click(&mut m, None, dvec3(1000.0, 0.0, 0.0), DVec3::Z);
        t.hover(dvec3(0.0, 1000.0, 0.0));
        assert!((t.shown() - 90.0).abs() < 1e-9);
        assert_eq!(t.typed(&mut m, "180"), Some(Commit::New));
        assert!(m.mesh.vertices().iter().any(|v| v.pos.distance(dvec3(-1000.0, -1000.0, 0.0)) < 1e-6));
        assert_eq!(t.typed(&mut m, "3:12"), Some(Commit::Amend));
        assert!((t.shown() - 14.036).abs() < 1e-3);
    }

    // XFORM-010, XFORM-011
    #[test]
    fn xform_011_grips_factors_and_lengths() {
        assert_eq!(grips(DVec3::ZERO, dvec3(1.0, 1.0, 1.0)).len(), 26);
        assert_eq!(grips(DVec3::ZERO, dvec3(1.0, 1.0, 0.0)).len(), 8, "a flat box has corners and edge middles");
        let (mut t, mut m) = (ScaleTool::default(), square());
        let corner = dvec3(1.0, 1.0, 0.0);
        t.start(face(), DVec3::ZERO, dvec3(1000.0, 1000.0, 0.0), corner);
        t.hover(dvec3(2000.0, 2000.0, 0.0));
        assert_eq!(t.shown(), 2.0);
        assert_eq!(t.typed(&mut m, "0"), None, "zero changes nothing");
        assert_eq!(t.typed(&mut m, "1.5"), Some(Commit::New));
        assert_eq!(m.mesh.bounds().unwrap().1, dvec3(1500.0, 1500.0, 0.0));
        assert_eq!(t.typed(&mut m, "0.0000001"), None, "too small to keep a size");
        assert_eq!(t.typed(&mut m, "2m"), Some(Commit::Amend), "the diagonal becomes 2 m");
        assert!((m.mesh.bounds().unwrap().1.x - 2000.0 / 2f64.sqrt()).abs() < 1e-6);
        // An edge grip scales along its axis only, or uniformly with Shift; Ctrl scales about the centre.
        let (mut t, mut m) = (ScaleTool::default(), square());
        t.start(face(), DVec3::ZERO, dvec3(1000.0, 1000.0, 0.0), dvec3(1.0, 0.0, 0.0));
        assert_eq!(t.typed(&mut m, "2"), Some(Commit::New));
        assert_eq!(m.mesh.bounds().unwrap(), (DVec3::ZERO, dvec3(2000.0, 1000.0, 0.0)));
        let mut m = square();
        (t.about_centre, t.swap) = (true, true);
        t.start(face(), DVec3::ZERO, dvec3(1000.0, 1000.0, 0.0), dvec3(1.0, 0.0, 0.0));
        assert_eq!(t.typed(&mut m, "2"), Some(Commit::New));
        assert_eq!(m.mesh.bounds().unwrap(), (dvec3(-500.0, -500.0, 0.0), dvec3(1500.0, 1500.0, 0.0)));
    }
}
