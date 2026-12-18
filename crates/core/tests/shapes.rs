use std::f64::consts::{PI, TAU};

use glam::{DVec3, dvec3};
use sketchy_core::mesh::{Curve, EdgeId, Mesh};
use sketchy_core::shapes::{bulge_for_radius, least_axis, plane_axes, rectangle, signed_angle, two_point_arc};

fn circle(centre: DVec3, r: f64, segments: usize) -> Curve {
    Curve { centre, normal: DVec3::Z, start: dvec3(r, 0.0, 0.0), sweep: TAU, segments, polygon: false }
}

fn close(a: DVec3, b: DVec3) -> bool {
    a.distance(b) < 1e-9
}

// SHAPE-003
#[test]
fn shape_003_rectangle_corners_on_the_plane_axes() {
    assert_eq!(plane_axes(DVec3::Z), (DVec3::X, DVec3::Y));
    assert_eq!(plane_axes(DVec3::X).0, DVec3::Y, "a plane facing red runs along green");
    assert_eq!(least_axis(dvec3(1000.0, 0.0, 800.0)), DVec3::Y, "an upright rectangle");
    assert_eq!(least_axis(dvec3(0.0, 1000.0, 800.0)), DVec3::X);
    assert_eq!(least_axis(dvec3(1000.0, 0.0, 0.0)), DVec3::Z, "along the red axis it stays on the ground");
    assert_eq!(least_axis(DVec3::ZERO), DVec3::Z);
    let r = rectangle(DVec3::ZERO, dvec3(1000.0, 800.0, 5.0), DVec3::Z, false).unwrap();
    assert_eq!(r, [DVec3::ZERO, dvec3(1000.0, 0.0, 0.0), dvec3(1000.0, 800.0, 0.0), dvec3(0.0, 800.0, 0.0)]);
    let c = rectangle(DVec3::ZERO, dvec3(1000.0, 500.0, 0.0), DVec3::Z, true).unwrap();
    assert_eq!((c[0], c[2]), (dvec3(-1000.0, -500.0, 0.0), dvec3(1000.0, 500.0, 0.0)));
    assert!(rectangle(DVec3::ZERO, dvec3(1000.0, 0.0, 0.0), DVec3::Z, false).is_none(), "no zero sides");
}

// SHAPE-006
#[test]
fn shape_006_two_point_arc_bulge_and_radius() {
    let a = two_point_arc(DVec3::ZERO, dvec3(1000.0, 0.0, 0.0), dvec3(300.0, 500.0, 0.0), 12).unwrap();
    assert!(close(a.centre, dvec3(500.0, 0.0, 0.0)) && (a.start.length() - 500.0).abs() < 1e-9);
    assert!((a.sweep - PI).abs() < 1e-12);
    let p = a.points();
    assert_eq!(p.len(), 13);
    assert!(close(p[0], DVec3::ZERO) && close(p[6], dvec3(500.0, 500.0, 0.0)) && close(p[12], dvec3(1000.0, 0.0, 0.0)), "{p:?}");
    // A deep arc, more than a half circle, below the chord.
    let d = two_point_arc(DVec3::ZERO, dvec3(1000.0, 0.0, 0.0), dvec3(500.0, -800.0, 0.0), 12).unwrap();
    assert!(d.sweep > PI && close(d.points()[6], dvec3(500.0, -800.0, 0.0)));
    assert!(two_point_arc(DVec3::ZERO, dvec3(1000.0, 0.0, 0.0), dvec3(400.0, 0.0, 0.0), 12).is_none());
    assert!((bulge_for_radius(1000.0, 1000.0, false).unwrap() - (1000.0 - 750_000f64.sqrt())).abs() < 1e-9);
    assert!((bulge_for_radius(1000.0, 1000.0, true).unwrap() - (1000.0 + 750_000f64.sqrt())).abs() < 1e-9);
    assert_eq!(bulge_for_radius(1000.0, 400.0, false), None);
}

// SHAPE-007
#[test]
fn shape_007_signed_angles_turn_about_the_normal() {
    assert!((signed_angle(DVec3::X, DVec3::Y, DVec3::Z) - PI / 2.0).abs() < 1e-12);
    assert!((signed_angle(DVec3::X, -DVec3::Y, DVec3::Z) + PI / 2.0).abs() < 1e-12);
}

// MESH-015
#[test]
fn mesh_015_curve_edges_share_a_record_that_splits_keep() {
    let mut m = Mesh::new();
    let c = circle(DVec3::ZERO, 500.0, 24);
    let p = c.points();
    assert_eq!(p[24], p[0], "a full turn closes exactly");
    assert!(m.add_polyline(&p, Some(c.clone())));
    assert_eq!(m.curves(), [c]);
    assert_eq!(m.edges().len(), 24);
    assert!(m.edges().iter().all(|e| e.curve.is_some()));
    // A line across the circle splits two of its edges; their parts stay on the curve.
    m.add_edge(dvec3(-1000.0, 10.0, 0.0), dvec3(1000.0, 10.0, 0.0));
    assert_eq!(m.edges().iter().filter(|e| e.curve.is_some()).count(), 26);
    assert_eq!(m.edges().iter().filter(|e| e.curve.is_none()).count(), 3);
}

// MESH-015, MESH-013
#[test]
fn mesh_015_erasing_heals_only_edges_of_one_curve() {
    let mut m = Mesh::new();
    let arc = Curve { centre: DVec3::ZERO, normal: DVec3::Z, start: dvec3(1000.0, 0.0, 0.0), sweep: 0.0, segments: 1, polygon: false };
    m.add_polyline(&[DVec3::ZERO, dvec3(1000.0, 0.0, 0.0)], Some(arc));
    m.add_edge(dvec3(1000.0, 0.0, 0.0), dvec3(2000.0, 0.0, 0.0));
    m.add_edge(dvec3(1000.0, 0.0, 0.0), dvec3(1000.0, 500.0, 0.0));
    let spur = (0..3).map(EdgeId).find(|e| m.pos(m.edges()[e.0].ends[1]).y > 0.0).unwrap();
    m.erase(&[spur], &[]);
    assert_eq!(m.edges().len(), 2, "a curve edge and a plain edge stay apart");
}

// MESH-015
#[test]
fn mesh_015_a_shared_side_keeps_its_curve_and_nothing_added_names_nothing() {
    let diamond = |centre: DVec3, start: DVec3| Curve { centre, normal: DVec3::Z, start, sweep: TAU, segments: 4, polygon: true };
    let mut m = Mesh::new();
    let first = diamond(DVec3::ZERO, dvec3(500.0, 0.0, 0.0));
    m.add_polyline(&first.points(), Some(first));
    // Its side from (0, 500) to (500, 0) is shared with the first.
    let second = diamond(dvec3(500.0, 500.0, 0.0), dvec3(-500.0, 0.0, 0.0));
    assert!(m.add_polyline(&second.points(), Some(second)));
    assert_eq!((m.curves().len(), m.edges().len()), (2, 7));
    let on = |c: usize| m.edges().iter().filter(|e| e.curve.map(|id| id.0) == Some(c)).count();
    assert_eq!((on(0), on(1)), (4, 3), "the first keeps its shared side");
    let tiny = circle(dvec3(5000.0, 0.0, 0.0), 0.0001, 24);
    assert!(!m.add_polyline(&tiny.points(), Some(tiny)));
    assert_eq!(m.curves().len(), 2, "a curve that added nothing is not kept");
    assert!(!m.add_polyline(&[dvec3(0.0, 500.0, 0.0), dvec3(500.0, 0.0, 0.0)], None), "an edge drawn again changes nothing");
}

// SHAPE-009
#[test]
fn shape_009_a_circle_on_a_face_makes_a_hole_and_a_face() {
    let mut m = Mesh::new();
    let sq = [(-1000.0, -1000.0), (1000.0, -1000.0), (1000.0, 1000.0), (-1000.0, 1000.0), (-1000.0, -1000.0)].map(|(x, y)| dvec3(x, y, 0.0));
    m.add_polyline(&sq, None);
    let c = circle(DVec3::ZERO, 500.0, 24);
    m.add_polyline(&c.points(), Some(c));
    assert_eq!(m.faces().len(), 2);
    let outer = m.faces().iter().find(|f| f.outer.len() == 4).unwrap();
    assert_eq!(outer.holes.iter().map(Vec::len).collect::<Vec<_>>(), [24]);
}
