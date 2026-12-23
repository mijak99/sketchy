//! The Axes tool (spec: axes.md): three clicks place the drawing axes.

use glam::{DAffine3, DMat3, DVec3};
use sketchy_core::mesh::TOLERANCE;

/// The clicks so far: the origin, then a point on the red axis.
#[derive(Default)]
pub struct AxesTool {
    clicks: Vec<DVec3>,
}

/// The part of `p` - `o` square to the red axis through `red`.
fn square(o: DVec3, red: DVec3, p: DVec3) -> DVec3 {
    (p - o).reject_from(red - o)
}

impl AxesTool {
    /// The new origin, once picked.
    pub fn origin(&self) -> Option<DVec3> {
        self.clicks.first().copied()
    }

    /// A click at `p`: the third gives the new axes. A click that gives no direction is refused,
    /// and the clicks before it stay (AXES-002).
    pub fn click(&mut self, p: DVec3) -> Result<Option<DAffine3>, &'static str> {
        match self.clicks[..] {
            [o] if p.distance(o) <= TOLERANCE => Err("Click away from the origin."),
            [o, red] => {
                let across = square(o, red, p);
                if across.length() <= TOLERANCE {
                    return Err("Click away from the red axis.");
                }
                self.clicks.clear();
                // Green comes from the cross products: far out and close to the red axis, `across`
                // is not square enough to it for a file to take (AXES-004).
                let x = (red - o).normalize();
                let z = x.cross(across).normalize();
                Ok(Some(DAffine3::from_mat3_translation(DMat3::from_cols(x, z.cross(x), z), o)))
            }
            _ => {
                self.clicks.push(p);
                Ok(None)
            }
        }
    }

    /// The red axis, then the green axis, as a click at `cursor` would place them.
    pub fn preview(&self, cursor: DVec3) -> Vec<[DVec3; 2]> {
        match self.clicks[..] {
            [o] => vec![[o, cursor]],
            [o, red] => vec![[o, red], [o, o + square(o, red, cursor)]],
            _ => Vec::new(),
        }
    }

    pub fn escape(&mut self) {
        self.clicks.clear();
    }

    pub fn hint(&self) -> &'static str {
        match self.clicks.len() {
            0 => "Select the new origin.",
            1 => "Select a point on the red axis.",
            _ => "Select a point in the green axis direction.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::dvec3;

    // AXES-002
    #[test]
    fn axes_002_three_clicks_give_a_right_handed_frame() {
        let mut t = AxesTool::default();
        let o = dvec3(100.0, 200.0, 0.0);
        assert_eq!(t.click(o), Ok(None));
        assert!(t.click(o).is_err());
        assert_eq!(t.click(o + dvec3(0.0, 500.0, 0.0)), Ok(None));
        assert!(t.click(o + dvec3(0.0, 900.0, 0.0)).is_err(), "on the red axis");
        assert_eq!(t.preview(o + dvec3(-300.0, 50.0, 0.0))[1], [o, o + dvec3(-300.0, 0.0, 0.0)]);
        let f = t.click(o + dvec3(-300.0, 50.0, 0.0)).unwrap().unwrap();
        assert_eq!((f.translation, f.matrix3), (o, DMat3::from_cols(DVec3::Y, DVec3::NEG_X, DVec3::Z)));
        assert_eq!(t.origin(), None, "ready for the next axes");
    }

    // AXES-002, AXES-004
    #[test]
    fn axes_002_a_click_far_out_beside_the_red_axis_is_still_square() {
        for far in [1e4, 1e7, 1e8] {
            let mut t = AxesTool::default();
            let o = dvec3(123.4, 567.8, 0.0);
            let red = dvec3(0.36, 0.93, 0.0).normalize();
            t.click(o).unwrap();
            t.click(o + red * 777.7).unwrap();
            let f = t.click(o + red * far + dvec3(-red.y, red.x, 0.0) * 2.0).unwrap().unwrap();
            let mut model = sketchy_core::model::Model::default();
            model.axes = f;
            assert_eq!(sketchy_core::file::decode(&sketchy_core::file::encode(&model)).unwrap().axes, f, "{far}");
        }
    }
}
