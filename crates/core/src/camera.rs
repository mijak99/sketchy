//! The viewport camera and the navigation that moves it (spec: viewport-navigation.md).

use glam::dcamera::rh::{proj::directx, view::look_to_mat4};
use glam::{DMat4, DQuat, DVec2, DVec3, DVec4};
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_2;

/// The Iso view looks from the front-right corner, above.
const ISO: DVec3 = DVec3::new(-1.0, 1.0, -1.0);
/// Radius of the sphere framed when the model is empty, in mm.
pub const EMPTY_EXTENTS_RADIUS: f64 = 2500.0;
/// Depth range either side of the eye in parallel projection, in mm.
const PARALLEL_DEPTH: f64 = 1e8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandardView {
    Top,
    Bottom,
    Front,
    Back,
    Left,
    Right,
    Iso,
}

impl StandardView {
    /// In Camera > Standard Views order.
    pub const ALL: [StandardView; 7] = [
        Self::Top,
        Self::Bottom,
        Self::Front,
        Self::Back,
        Self::Left,
        Self::Right,
        Self::Iso,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Top => "Top",
            Self::Bottom => "Bottom",
            Self::Front => "Front",
            Self::Back => "Back",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Iso => "Iso",
        }
    }

    /// The direction the camera looks along and the direction up on screen.
    fn axes(self) -> (DVec3, DVec3) {
        match self {
            Self::Top => (DVec3::NEG_Z, DVec3::Y),
            Self::Bottom => (DVec3::Z, DVec3::NEG_Y),
            Self::Front => (DVec3::Y, DVec3::Z),
            Self::Back => (DVec3::NEG_Y, DVec3::Z),
            Self::Left => (DVec3::X, DVec3::Z),
            Self::Right => (DVec3::NEG_X, DVec3::Z),
            Self::Iso => {
                let f = ISO.normalize();
                (f, gravity_up(f))
            }
        }
    }
}

/// The up vector closest to +Z that is perpendicular to `forward`.
fn gravity_up(forward: DVec3) -> DVec3 {
    (DVec3::Z - forward * forward.z).normalize()
}

/// Model coordinates in mm. The vertical field of view also sets the parallel
/// projection's view height at the target, so switching projection keeps the
/// target's size on screen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    pub eye: DVec3,
    pub target: DVec3,
    /// Unit vector, perpendicular to the view direction.
    pub up: DVec3,
    pub fov_deg: f64,
    pub perspective: bool,
}

impl Default for Camera {
    fn default() -> Self {
        let mut c = Camera {
            eye: -ISO,
            target: DVec3::ZERO,
            up: DVec3::Z,
            fov_deg: 35.0,
            perspective: true,
        };
        c.set_view(StandardView::Iso);
        c.zoom_extents(None, 1.0);
        c
    }
}

impl Camera {
    pub fn forward(&self) -> DVec3 {
        (self.target - self.eye).normalize()
    }

    pub fn right(&self) -> DVec3 {
        self.forward().cross(self.up).normalize()
    }

    pub fn distance(&self) -> f64 {
        self.eye.distance(self.target)
    }

    fn tan_half_fov(&self) -> f64 {
        (self.fov_deg.to_radians() / 2.0).tan()
    }

    /// Height of the view in model units at `depth` in front of the eye.
    pub fn view_height(&self, depth: f64) -> f64 {
        let d = if self.perspective { depth } else { self.distance() };
        2.0 * d * self.tan_half_fov()
    }

    /// The projection times a view at the origin: the renderer draws relative
    /// to the eye so f32 positions stay precise far from the model origin.
    pub fn view_proj(&self, aspect: f64) -> DMat4 {
        let view = look_to_mat4(DVec3::ZERO, self.forward(), self.up);
        let proj = if self.perspective {
            // Reverse Z with an infinite far plane.
            directx::perspective_infinite_reverse(self.fov_deg.to_radians(), aspect, 1.0)
        } else {
            let h = self.view_height(0.0) / 2.0;
            let w = h * aspect;
            // Near and far swapped: reverse Z, like the perspective projection.
            directx::orthographic(-w, w, -h, h, PARALLEL_DEPTH, -PARALLEL_DEPTH)
        };
        proj * view
    }

    /// Normalised device coordinates (x right, y up, -1..1) of a model point.
    pub fn project(&self, p: DVec3, aspect: f64) -> DVec2 {
        let c = self.view_proj(aspect) * DVec4::from((p - self.eye, 1.0));
        DVec2::new(c.x / c.w, c.y / c.w)
    }

    /// Origin and unit direction of the ray through `ndc`.
    pub fn ray(&self, ndc: DVec2, aspect: f64) -> (DVec3, DVec3) {
        let (f, r, u) = (self.forward(), self.right(), self.up);
        if self.perspective {
            let t = self.tan_half_fov();
            (self.eye, (f + r * (ndc.x * t * aspect) + u * (ndc.y * t)).normalize())
        } else {
            let h = self.view_height(0.0) / 2.0;
            (self.eye + r * (ndc.x * h * aspect) + u * (ndc.y * h), f)
        }
    }

    /// The point under `ndc` that navigation pivots on: the ground plane where the
    /// ray meets it within 20 target distances, else the ray's point at the target's depth.
    /// It does not see model geometry.
    pub fn point_under(&self, ndc: DVec2, aspect: f64) -> DVec3 {
        let (o, d) = self.ray(ndc, aspect);
        let f = self.forward();
        let t = -o.z / d.z;
        if t > 0.0 && t * d.dot(f) < 20.0 * self.distance() {
            return o + d * t;
        }
        o + d * (self.distance() / d.dot(f))
    }

    fn rotate_about(&mut self, pivot: DVec3, q: DQuat) {
        self.eye = pivot + q * (self.eye - pivot);
        self.up = (q * self.up).normalize();
    }

    /// Turns the camera about its target by `yaw` (positive moves the eye right)
    /// and `pitch` (positive moves the eye up), in radians. With gravity, yaw is
    /// about the vertical, any roll is levelled out, and pitch stops at straight down or up.
    pub fn orbit(&mut self, yaw: f64, pitch: f64, gravity: bool) {
        let target = self.target;
        if gravity {
            self.rotate_about(target, DQuat::from_rotation_z(yaw));
            let f = self.forward();
            if f.z.abs() < 1.0 - 1e-9 {
                self.up = gravity_up(f);
            }
            let elevation = f.z.clamp(-1.0, 1.0).asin();
            let pitch = elevation - (elevation - pitch).clamp(-FRAC_PI_2, FRAC_PI_2);
            self.rotate_about(target, DQuat::from_axis_angle(self.right(), -pitch));
        } else {
            self.rotate_about(target, DQuat::from_axis_angle(self.up, yaw));
            self.rotate_about(target, DQuat::from_axis_angle(self.right(), -pitch));
        }
    }

    /// Moves eye and target together without turning.
    pub fn pan(&mut self, delta: DVec3) {
        self.eye += delta;
        self.target += delta;
    }

    /// Pans so content at `depth` follows a drag of `pixels` (y down) in a
    /// viewport `viewport_height` pixels high.
    pub fn pan_pixels(&mut self, pixels: DVec2, viewport_height: f64, depth: f64) {
        let per_pixel = self.view_height(depth) / viewport_height;
        self.pan((self.up * pixels.y - self.right() * pixels.x) * per_pixel);
    }

    /// Scales the camera's distance from `p` by `factor` (below 1 zooms in);
    /// `p` keeps its place on screen.
    pub fn zoom_about(&mut self, p: DVec3, factor: f64) {
        self.eye = p + (self.eye - p) * factor;
        self.target = p + (self.target - p) * factor;
    }

    /// Pans so `p` is at the centre of the view and makes it the target.
    pub fn recentre(&mut self, p: DVec3) {
        let f = self.forward();
        let offset = p - self.target;
        self.eye += offset - f * offset.dot(f);
        self.target = p;
    }

    /// Fits the box `bounds` (min, max), or the empty model's extents, in the view.
    pub fn zoom_extents(&mut self, bounds: Option<(DVec3, DVec3)>, aspect: f64) {
        let (centre, radius) = match bounds {
            Some((lo, hi)) => ((lo + hi) / 2.0, (hi - lo).length().max(1.0) / 2.0),
            None => (DVec3::ZERO, EMPTY_EXTENTS_RADIUS),
        };
        let half_v = self.fov_deg.to_radians() / 2.0;
        let half_h = (half_v.tan() * aspect).atan();
        let distance = radius / half_v.min(half_h).sin();
        self.eye = centre - self.forward() * distance;
        self.target = centre;
    }

    pub fn set_view(&mut self, view: StandardView) {
        let (f, up) = view.axes();
        self.eye = self.target - f * self.distance();
        self.up = up;
    }

    /// The camera `t` of the way (0 to 1) from this one to `to`, as a scene transition moves it
    /// (SCN-005): eye, target, up and field of view in between, the projection switching at the end.
    pub fn lerp(&self, to: &Camera, t: f64) -> Camera {
        if t <= 0.0 {
            return *self;
        }
        if t >= 1.0 {
            return *to;
        }
        let (eye, target) = (self.eye.lerp(to.eye, t), self.target.lerp(to.target, t));
        let f = (target - eye).normalize_or(to.forward());
        let up = self.up.lerp(to.up, t);
        let up = (up - f * up.dot(f)).try_normalize().unwrap_or(to.up);
        Camera { eye, target, up, fov_deg: self.fov_deg + (to.fov_deg - self.fov_deg) * t, perspective: self.perspective }
    }

    pub fn set_fov(&mut self, deg: f64) {
        self.fov_deg = deg.clamp(1.0, 120.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASPECT: f64 = 1.6;

    fn close(a: DVec3, b: DVec3) -> bool {
        a.distance(b) < 1e-6 * (1.0 + a.length().max(b.length()))
    }

    fn close2(a: DVec2, b: DVec2) -> bool {
        a.distance(b) < 1e-6
    }

    fn front() -> Camera {
        let mut c = Camera::default();
        c.set_view(StandardView::Front);
        c
    }

    #[test]
    fn ray_and_project_agree() {
        for perspective in [true, false] {
            let c = Camera { perspective, ..Camera::default() };
            let ndc = DVec2::new(0.3, -0.4);
            let (o, d) = c.ray(ndc, ASPECT);
            assert!(close2(c.project(o + d * 5000.0, ASPECT), ndc));
        }
    }

    // NAV-002
    #[test]
    fn orbit_keeps_target_and_never_rolls() {
        let mut c = front();
        let target_ndc = c.project(c.target, ASPECT);
        for _ in 0..50 {
            c.orbit(0.13, 0.07, true);
            assert!(c.right().z.abs() < 1e-9, "camera rolled");
            assert!(c.up.z >= -1e-9, "tipped past vertical");
            assert!(close2(c.project(c.target, ASPECT), target_ndc));
        }
        c.orbit(0.0, 3.0, true);
        assert!(close(c.forward(), DVec3::NEG_Z), "a big step stops at straight down");
        c.orbit(0.0, -0.5, true);
        assert!(c.forward().z > -1.0);
    }

    // NAV-002
    #[test]
    fn gravity_orbit_levels_a_free_orbit_roll() {
        let mut c = Camera::default();
        c.orbit(0.5, 0.5, false);
        c.orbit(0.01, 0.0, true);
        assert!(c.right().z.abs() < 1e-9 && c.up.z > 0.0);
    }

    // NAV-002
    #[test]
    fn orbit_right_moves_eye_right_of_target() {
        let mut c = front();
        c.orbit(0.2, 0.0, true);
        assert!(c.eye.x > 0.0);
    }

    // NAV-006
    #[test]
    fn free_orbit_can_roll() {
        let mut c = Camera::default();
        c.orbit(0.5, 0.5, false);
        assert!(c.right().z.abs() > 1e-3);
    }

    // NAV-003
    #[test]
    fn pan_keeps_grabbed_point_under_cursor() {
        for perspective in [true, false] {
            let mut c = Camera { perspective, ..Camera::default() };
            let (h, w) = (800.0, 800.0 * ASPECT);
            let start = DVec2::new(0.2, -0.3);
            let p = c.point_under(start, ASPECT);
            let depth = (p - c.eye).dot(c.forward());
            let drag = DVec2::new(40.0, -25.0);
            let forward = c.forward();
            c.pan_pixels(drag, h, depth);
            assert!(close(c.forward(), forward));
            let moved = start + DVec2::new(drag.x / w * 2.0, -drag.y / h * 2.0);
            assert!(close2(c.project(p, ASPECT), moved));
        }
    }

    // NAV-004
    #[test]
    fn zoom_keeps_point_under_cursor() {
        for perspective in [true, false] {
            let mut c = Camera { perspective, ..Camera::default() };
            let ndc = DVec2::new(-0.5, 0.1);
            let p = c.point_under(ndc, ASPECT);
            let d = c.distance();
            c.zoom_about(p, 0.8);
            assert!(close2(c.project(p, ASPECT), ndc));
            assert!(c.distance() < d);
        }
    }

    // NAV-005
    #[test]
    fn recentre_centres_point_without_turning() {
        let mut c = Camera::default();
        let p = c.point_under(DVec2::new(0.6, -0.2), ASPECT);
        let f = c.forward();
        c.recentre(p);
        assert!(close(c.forward(), f));
        assert!(close(c.target, p));
        assert!(close2(c.project(p, ASPECT), DVec2::ZERO));
    }

    // NAV-008
    #[test]
    fn zoom_extents_fits_box_and_keeps_direction() {
        let mut c = Camera::default();
        c.orbit(0.4, 0.1, true);
        let f = c.forward();
        let (lo, hi) = (DVec3::new(1e5, 2e5, 0.0), DVec3::new(1.1e5, 2.3e5, 6000.0));
        c.zoom_extents(Some((lo, hi)), ASPECT);
        assert!(close(c.forward(), f));
        for i in 0..8 {
            let corner = DVec3::new(
                if i & 1 == 0 { lo.x } else { hi.x },
                if i & 2 == 0 { lo.y } else { hi.y },
                if i & 4 == 0 { lo.z } else { hi.z },
            );
            let ndc = c.project(corner, ASPECT);
            assert!(ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0, "{ndc}");
        }
    }

    // NAV-008
    #[test]
    fn zoom_extents_of_empty_model_frames_origin() {
        let mut c = Camera::default();
        c.pan(DVec3::new(1e6, 0.0, 0.0));
        c.zoom_extents(None, ASPECT);
        assert!(close(c.target, DVec3::ZERO));
        let edge = c.up * EMPTY_EXTENTS_RADIUS;
        assert!(c.project(edge, ASPECT).y <= 1.0);
    }

    // NAV-009
    #[test]
    fn standard_views_look_along_their_axes() {
        let cases = [
            (StandardView::Top, DVec3::NEG_Z, DVec3::Y),
            (StandardView::Bottom, DVec3::Z, DVec3::NEG_Y),
            (StandardView::Front, DVec3::Y, DVec3::Z),
            (StandardView::Back, DVec3::NEG_Y, DVec3::Z),
            (StandardView::Left, DVec3::X, DVec3::Z),
            (StandardView::Right, DVec3::NEG_X, DVec3::Z),
        ];
        let mut c = Camera::default();
        c.recentre(DVec3::new(500.0, 0.0, 0.0));
        let (t, d) = (c.target, c.distance());
        for (view, f, up) in cases {
            c.set_view(view);
            assert!(close(c.forward(), f) && close(c.up, up), "{}", view.name());
            assert!(close(c.target, t) && (c.distance() - d).abs() < 1e-6);
        }
        c.set_view(StandardView::Iso);
        assert!(close(c.forward(), ISO.normalize()));
        assert!(c.up.z > 0.0 && c.right().z.abs() < 1e-12);
    }

    // NAV-010
    #[test]
    fn projection_switch_keeps_target_size() {
        let mut c = Camera::default();
        let p = c.target + c.up * 1000.0;
        let before = c.project(p, ASPECT);
        c.perspective = false;
        assert!(close2(c.project(p, ASPECT), before));
    }

    // NAV-011
    #[test]
    fn field_of_view_defaults_to_35_and_is_clamped() {
        let mut c = Camera::default();
        assert_eq!(c.fov_deg, 35.0);
        c.set_fov(500.0);
        assert_eq!(c.fov_deg, 120.0);
        c.set_fov(0.0);
        assert_eq!(c.fov_deg, 1.0);
    }

    // NAV-014
    #[test]
    fn default_view_is_iso_perspective_on_empty_extents() {
        let c = Camera::default();
        assert!(c.perspective);
        assert!(close(c.forward(), ISO.normalize()));
        assert!(close(c.target, DVec3::ZERO));
    }
}
