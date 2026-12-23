//! Inference engine behaviour (docs/specs/inference.md).

use glam::{DAffine3, DVec3, dvec3};
use sketchy_core::camera::{Camera, StandardView};
use sketchy_core::guide::GuideItem;
use sketchy_core::inference::{Arrow, Engine, Inference, Kind, MeshIndex, Placed, Probe, pick};
use sketchy_core::mesh::Mesh;

const ASPECT: f64 = 1.5;
const HEIGHT: f64 = 900.0;

fn camera(view: StandardView) -> Camera {
    let mut c = Camera::default();
    c.set_view(view);
    c
}

fn probe(c: &Camera, at: DVec3) -> Probe<'_> {
    Probe { camera: c, aspect: ASPECT, height_px: HEIGHT, ndc: c.project(at, ASPECT) }
}

/// The inference with the cursor over model point `at`.
fn infer_at(e: &mut Engine, m: &Mesh, c: &Camera, at: DVec3, time: f64) -> Inference {
    e.infer(&[Placed::new(m, &MeshIndex::new(m))], &probe(c, at), time)
}

fn top(e: &mut Engine, m: &Mesh, at: DVec3) -> Inference {
    infer_at(e, m, &camera(StandardView::Top), at, 0.0)
}

fn from(reference: DVec3) -> Engine {
    let mut e = Engine::default();
    e.reference = Some(reference);
    e
}

fn polygon(m: &mut Mesh, pts: &[DVec3]) {
    for i in 0..pts.len() {
        m.add_edge(pts[i], pts[(i + 1) % pts.len()]);
    }
}

fn square(m: &mut Mesh, size: f64, z: f64) {
    polygon(m, &[dvec3(0.0, 0.0, z), dvec3(size, 0.0, z), dvec3(size, size, z), dvec3(0.0, size, z)]);
}

fn close(a: DVec3, b: DVec3) -> bool {
    a.distance(b) < 1e-6
}

fn line(a: DVec3, b: DVec3) -> Mesh {
    let mut m = Mesh::new();
    m.add_edge(a, b);
    m
}

// INF-001
#[test]
fn inf_001_snaps_to_endpoints_midpoints_and_edges() {
    let m = line(DVec3::ZERO, dvec3(1000.0, 0.0, 0.0));
    let mut e = Engine::default();
    let i = top(&mut e, &m, dvec3(20.0, 15.0, 0.0));
    assert_eq!((i.kind, i.point), (Kind::Endpoint, DVec3::ZERO));
    let i = top(&mut e, &m, dvec3(510.0, 20.0, 0.0));
    assert_eq!((i.kind, i.point), (Kind::Midpoint, dvec3(500.0, 0.0, 0.0)));
    let i = top(&mut e, &m, dvec3(300.0, 20.0, 0.0));
    assert_eq!(i.kind, Kind::OnEdge);
    assert!(i.point.distance(dvec3(300.0, 0.0, 0.0)) < 1.0 && i.point.y.abs() < 1e-9, "{}", i.point);
    // About 35 px away: nothing.
    assert_eq!(top(&mut e, &m, dvec3(300.0, 200.0, 0.0)).kind, Kind::Free);
}

// INF-002
#[test]
fn inf_002_snaps_onto_the_face_under_the_cursor() {
    let mut m = Mesh::new();
    square(&mut m, 1000.0, 500.0);
    let i = top(&mut Engine::default(), &m, dvec3(400.0, 400.0, 500.0));
    assert_eq!(i.kind, Kind::OnFace);
    assert!(close(i.point, dvec3(400.0, 400.0, 500.0)), "{}", i.point);
}

// INF-003
#[test]
fn inf_003_hidden_geometry_is_not_inferred() {
    let mut m = Mesh::new();
    square(&mut m, 1000.0, 500.0);
    m.add_edge(dvec3(200.0, 200.0, 0.0), dvec3(800.0, 200.0, 0.0));
    let i = top(&mut Engine::default(), &m, dvec3(200.0, 200.0, 0.0));
    assert_eq!(i.kind, Kind::OnFace);
    assert_eq!(i.point.z, 500.0);
    // Seen from below, the edge is in front of the face.
    let i = infer_at(&mut Engine::default(), &m, &camera(StandardView::Bottom), dvec3(200.0, 200.0, 0.0), 0.0);
    assert_eq!((i.kind, i.point), (Kind::Endpoint, dvec3(200.0, 200.0, 0.0)));
}

// INF-004
#[test]
fn inf_004_axes_from_the_reference_point() {
    let m = Mesh::new();
    let mut e = from(DVec3::ZERO);
    let i = top(&mut e, &m, dvec3(800.0, 20.0, 0.0));
    assert_eq!(i.kind, Kind::Axis(0));
    assert!(close(i.point, dvec3(800.0, 0.0, 0.0)));
    assert_eq!(i.guides.len(), 1);
    assert_eq!((i.guides[0].from, i.guides[0].kind), (DVec3::ZERO, Kind::Axis(0)));
    assert_eq!(top(&mut e, &m, dvec3(-20.0, -800.0, 0.0)).kind, Kind::Axis(1));
    let i = infer_at(&mut e, &m, &camera(StandardView::Front), dvec3(15.0, 0.0, 800.0), 0.0);
    assert_eq!(i.kind, Kind::Axis(2));
    assert!(close(i.point, dvec3(0.0, 0.0, 800.0)));
}

// INF-005
#[test]
fn inf_005_parallel_and_perpendicular_to_a_hovered_edge() {
    let m = line(DVec3::ZERO, dvec3(1000.0, 1000.0, 0.0));
    let r = dvec3(2000.0, 0.0, 0.0);
    let mut e = Engine::default();
    let c = camera(StandardView::Top);
    infer_at(&mut e, &m, &c, dvec3(300.0, 310.0, 0.0), 0.0);
    e.reference = Some(r);
    assert_eq!(infer_at(&mut e, &m, &c, r + dvec3(700.0, 705.0, 0.0), 0.0).kind, Kind::Free, "a passing cursor sets no reference");
    infer_at(&mut e, &m, &c, dvec3(300.0, 310.0, 0.0), 1.0);
    infer_at(&mut e, &m, &c, dvec3(300.0, 305.0, 0.0), 1.3);
    let i = infer_at(&mut e, &m, &c, r + dvec3(700.0, 705.0, 0.0), 1.4);
    assert_eq!(i.kind, Kind::Parallel);
    assert!(close(i.point, r + dvec3(702.5, 702.5, 0.0)), "{}", i.point);
    let i = infer_at(&mut e, &m, &c, r + dvec3(700.0, -705.0, 0.0), 1.5);
    assert_eq!(i.kind, Kind::Perpendicular);
}

// INF-006
#[test]
fn inf_006_from_a_hovered_point() {
    let m = line(DVec3::ZERO, dvec3(1000.0, 0.0, 0.0));
    let mut e = Engine::default();
    let c = camera(StandardView::Top);
    infer_at(&mut e, &m, &c, dvec3(1005.0, 5.0, 0.0), 0.0);
    infer_at(&mut e, &m, &c, dvec3(1003.0, 5.0, 0.0), 0.3);
    let i = infer_at(&mut e, &m, &c, dvec3(1004.0, 600.0, 0.0), 0.4);
    assert_eq!(i.kind, Kind::FromPoint(1));
    assert!(close(i.point, dvec3(1000.0, 600.0, 0.0)));
    assert_eq!(i.guides[0].from, dvec3(1000.0, 0.0, 0.0));
}

// INF-007
#[test]
fn inf_007_where_inferences_cross_edges_and_each_other() {
    let m = line(dvec3(1000.0, -500.0, 0.0), dvec3(1000.0, 500.0, 0.0));
    let mut e = from(dvec3(0.0, 100.0, 0.0));
    let i = top(&mut e, &m, dvec3(1004.0, 104.0, 0.0));
    assert_eq!(i.kind, Kind::Intersection);
    assert!(close(i.point, dvec3(1000.0, 100.0, 0.0)), "{}", i.point);
    assert_eq!(i.guides[0].kind, Kind::Axis(0));

    // The red axis from the reference meets the green line from a hovered point.
    let m = line(DVec3::ZERO, dvec3(0.0, -1000.0, 0.0));
    let c = camera(StandardView::Top);
    let mut e = Engine::default();
    infer_at(&mut e, &m, &c, dvec3(3.0, -3.0, 0.0), 0.0);
    infer_at(&mut e, &m, &c, dvec3(3.0, -3.0, 0.0), 0.3);
    e.reference = Some(dvec3(-800.0, 600.0, 0.0));
    let i = infer_at(&mut e, &m, &c, dvec3(4.0, 604.0, 0.0), 0.4);
    assert!(close(i.point, dvec3(0.0, 600.0, 0.0)), "{}", i.point);
    let mut kinds: Vec<Kind> = i.guides.iter().map(|g| g.kind).collect();
    kinds.sort_by_key(|k| format!("{k:?}"));
    assert_eq!(kinds, [Kind::Axis(0), Kind::FromPoint(1)]);
}

// INF-008
#[test]
fn inf_008_points_rank_before_edges_lines_and_faces() {
    let m = line(DVec3::ZERO, dvec3(1000.0, 0.0, 0.0));
    let mut e = from(dvec3(-1000.0, 0.0, 0.0));
    // The endpoint lies on the red axis from the reference: both show.
    let i = top(&mut e, &m, dvec3(8.0, 8.0, 0.0));
    assert_eq!((i.kind, i.point), (Kind::Endpoint, DVec3::ZERO));
    assert_eq!(i.guides.iter().map(|g| g.kind).collect::<Vec<_>>(), [Kind::Axis(0)]);
    // On the edge beats along the axis it lies on.
    assert_eq!(top(&mut e, &m, dvec3(300.0, 5.0, 0.0)).kind, Kind::OnEdge);
    // Along an axis beats on a face.
    let mut m = Mesh::new();
    square(&mut m, 1000.0, 0.0);
    let mut e = from(dvec3(0.0, 300.0, 0.0));
    assert_eq!(top(&mut e, &m, dvec3(500.0, 305.0, 0.0)).kind, Kind::Axis(0));
    assert_eq!(top(&mut e, &m, dvec3(500.0, 500.0, 0.0)).kind, Kind::OnFace);
    // Of two endpoints in reach, the nearer wins.
    let m = line(DVec3::ZERO, dvec3(40.0, 0.0, 0.0));
    let i = top(&mut Engine::default(), &m, dvec3(30.0, 5.0, 0.0));
    assert_eq!(i.point, dvec3(40.0, 0.0, 0.0));
}

// INF-009
#[test]
fn inf_009_without_inference_the_ground_or_a_plane_facing_the_camera() {
    let m = Mesh::new();
    let i = top(&mut Engine::default(), &m, dvec3(1234.0, -567.0, 0.0));
    assert_eq!(i.kind, Kind::Free);
    assert!(close(i.point, dvec3(1234.0, -567.0, 0.0)));
    // Looking level, above the horizon: the plane through the reference point facing the camera.
    let c = camera(StandardView::Front);
    let mut e = from(dvec3(0.0, 3000.0, 1000.0));
    let i = e.infer(&[Placed::new(&m, &MeshIndex::default())], &Probe { camera: &c, aspect: ASPECT, height_px: HEIGHT, ndc: glam::dvec2(0.3, 0.5) }, 0.0);
    assert_eq!(i.kind, Kind::Free);
    assert!((i.point.y - 3000.0).abs() < 1e-6 && i.point.z > 0.0, "{}", i.point);
}

// INF-010
#[test]
fn inf_010_shift_locks_the_current_inference() {
    let mut m = line(dvec3(700.0, 600.0, 0.0), dvec3(700.0, 900.0, 0.0));
    let mut e = from(DVec3::ZERO);
    let i = top(&mut e, &m, dvec3(400.0, 10.0, 0.0));
    assert_eq!(i.kind, Kind::Axis(0));
    e.hold(&i);
    let i = top(&mut e, &m, dvec3(500.0, 400.0, 0.0));
    assert!(i.locked && i.kind == Kind::Axis(0));
    assert!(close(i.point, dvec3(500.0, 0.0, 0.0)), "{}", i.point);
    // A point under the cursor moves the locked point level with it.
    let i = top(&mut e, &m, dvec3(702.0, 603.0, 0.0));
    assert!(close(i.point, dvec3(700.0, 0.0, 0.0)), "{}", i.point);
    e.release();
    assert!(!top(&mut e, &m, dvec3(500.0, 400.0, 0.0)).locked);

    // Locking the direction to an endpoint: off the endpoint it is no inference of its own.
    let i = top(&mut e, &m, dvec3(702.0, 603.0, 0.0));
    assert_eq!(i.kind, Kind::Endpoint);
    e.hold(&i);
    let i = top(&mut e, &m, dvec3(1400.0, 1100.0, 0.0));
    assert!(i.locked && i.kind == Kind::Free && i.guides[0].kind == Kind::Free, "{i:?}");
    assert!(i.point.normalize().distance(dvec3(700.0, 600.0, 0.0).normalize()) < 1e-9);
    e.release();

    // Locking a face keeps the point in its plane off the face.
    square(&mut m, 500.0, 300.0);
    let mut e = Engine::default();
    let i = top(&mut e, &m, dvec3(250.0, 250.0, 300.0));
    assert_eq!(i.kind, Kind::OnFace);
    e.hold(&i);
    let i = top(&mut e, &m, dvec3(-1500.0, -1500.0, 300.0));
    assert!(i.locked && (i.point.z - 300.0).abs() < 1e-6, "{}", i.point);
}

// INF-011
#[test]
fn inf_011_arrow_keys_lock_directions() {
    let m = line(dvec3(-3000.0, 0.0, 0.0), dvec3(-2000.0, 1000.0, 0.0));
    let mut e = from(DVec3::ZERO);
    let front = camera(StandardView::Front);
    e.arrow(Arrow::Up, DVec3::ZERO);
    let i = infer_at(&mut e, &m, &front, dvec3(400.0, 0.0, 700.0), 0.0);
    assert!(i.locked && i.kind == Kind::Axis(2) && close(i.point, dvec3(0.0, 0.0, 700.0)), "{i:?}");
    e.arrow(Arrow::Up, DVec3::ZERO);
    assert!(!infer_at(&mut e, &m, &front, dvec3(400.0, 0.0, 700.0), 0.0).locked, "the same arrow frees it");
    e.arrow(Arrow::Right, DVec3::ZERO);
    assert_eq!(top(&mut e, &m, dvec3(300.0, 300.0, 0.0)).kind, Kind::Axis(0));
    e.arrow(Arrow::Left, DVec3::ZERO);
    assert_eq!(top(&mut e, &m, dvec3(300.0, 300.0, 0.0)).kind, Kind::Axis(1));
    // Down: parallel or perpendicular to the reference edge, whichever is nearer the cursor's direction.
    let c = camera(StandardView::Top);
    infer_at(&mut e, &m, &c, dvec3(-2500.0, 505.0, 0.0), 1.0);
    infer_at(&mut e, &m, &c, dvec3(-2500.0, 505.0, 0.0), 1.5);
    e.arrow(Arrow::Down, dvec3(100.0, 90.0, 0.0));
    assert_eq!(top(&mut e, &m, dvec3(300.0, 0.0, 0.0)).kind, Kind::Parallel);
    e.arrow(Arrow::Down, DVec3::ZERO);
    e.arrow(Arrow::Down, dvec3(100.0, -90.0, 0.0));
    assert_eq!(top(&mut e, &m, dvec3(300.0, 0.0, 0.0)).kind, Kind::Perpendicular);

    // Parallel to an edge along the red axis shows as the red axis.
    let m = line(dvec3(0.0, -2000.0, 0.0), dvec3(1000.0, -2000.0, 0.0));
    let mut e = from(DVec3::ZERO);
    infer_at(&mut e, &m, &c, dvec3(500.0, -1997.0, 0.0), 0.0);
    infer_at(&mut e, &m, &c, dvec3(500.0, -1997.0, 0.0), 0.3);
    e.arrow(Arrow::Down, dvec3(100.0, 0.0, 0.0));
    assert_eq!(top(&mut e, &m, dvec3(300.0, 300.0, 0.0)).kind, Kind::Axis(0));
}

// INF-012
#[test]
fn inf_012_tooltips_name_each_inference() {
    let names: Vec<&str> = [
        Kind::Endpoint,
        Kind::Midpoint,
        Kind::Intersection,
        Kind::OnEdge,
        Kind::OnFace,
        Kind::Axis(0),
        Kind::Axis(1),
        Kind::Axis(2),
        Kind::Parallel,
        Kind::Perpendicular,
        Kind::FromPoint(0),
        Kind::GuidePoint,
        Kind::OnGuide,
    ]
    .map(Kind::tooltip)
    .into();
    assert_eq!(
        names,
        [
            "Endpoint", "Midpoint", "Intersection", "On Edge", "On Face", "On Red Axis", "On Green Axis",
            "On Blue Axis", "Parallel to Edge", "Perpendicular to Edge", "From Point", "Guide Point", "On Guide",
        ]
    );
}

/// A grid of `n` by `n` cells of 100 mm in the plane through `origin` spanned by `u` and `v`.
fn grid(m: &mut Mesh, origin: DVec3, u: DVec3, v: DVec3, n: usize) {
    let len = n as f64 * 100.0;
    for i in 0..=n {
        let s = i as f64 * 100.0;
        m.add_edge(origin + u * s, origin + u * s + v * len);
        m.add_edge(origin + v * s, origin + v * s + u * len);
    }
}

// INF-013: timed in release builds only; debug builds check the mesh after every edit.
#[test]
#[cfg_attr(debug_assertions, ignore = "timing needs a release build")]
fn inf_013_answers_within_a_frame_on_a_large_mesh() {
    let mut m = Mesh::new();
    grid(&mut m, DVec3::ZERO, DVec3::X, DVec3::Y, 100);
    grid(&mut m, dvec3(0.0, 0.0, 3000.0), DVec3::X, DVec3::Y, 100);
    grid(&mut m, dvec3(0.0, -500.0, 0.0), DVec3::X, DVec3::Z, 100);
    assert!(m.edges().len() >= 60_000, "{} edges", m.edges().len());
    let start = std::time::Instant::now();
    let index = MeshIndex::new(&m);
    let build = start.elapsed();
    let mut c = Camera::default();
    c.zoom_extents(m.bounds(), ASPECT);
    let mut e = from(dvec3(5000.0, 5000.0, 0.0));
    let (mut worst, mut total) = (0.0_f64, 0.0);
    let n = 40;
    for i in 0..n * n {
        let ndc = glam::dvec2((i % n) as f64 / n as f64 * 2.0 - 1.0, (i / n) as f64 / n as f64 * 2.0 - 1.0);
        let t = std::time::Instant::now();
        e.infer(&[Placed::new(&m, &index)], &Probe { camera: &c, aspect: ASPECT, height_px: HEIGHT, ndc }, i as f64 * 0.01);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        worst = worst.max(ms);
        total += ms;
    }
    eprintln!(
        "{} edges, {} faces: index built in {:.1} ms; inference mean {:.3} ms, worst {:.3} ms",
        m.edges().len(),
        m.faces().len(),
        build.as_secs_f64() * 1000.0,
        total / (n * n) as f64,
        worst
    );
    assert!(worst < 16.0, "worst inference {worst} ms");
}

// NAV-016
#[test]
fn nav_016_navigation_picks_faces_then_edges() {
    let mut m = Mesh::new();
    square(&mut m, 1000.0, 500.0);
    m.add_edge(dvec3(2000.0, 0.0, 200.0), dvec3(2000.0, 1000.0, 200.0));
    let c = camera(StandardView::Top);
    let index = MeshIndex::new(&m);
    let at = |p| pick(&[Placed::new(&m, &index)], &probe(&c, p));
    assert!(close(at(dvec3(300.0, 300.0, 500.0)).unwrap(), dvec3(300.0, 300.0, 500.0)));
    assert!((at(dvec3(2003.0, 400.0, 200.0)).unwrap().z - 200.0).abs() < 1e-9);
    assert_eq!(at(dvec3(3000.0, 400.0, 0.0)), None);
}

// ERASE-004
#[test]
fn erase_004_hidden_edges_are_not_inferred() {
    let mut m = line(DVec3::ZERO, dvec3(1000.0, 0.0, 0.0));
    assert_eq!(top(&mut Engine::default(), &m, dvec3(20.0, 15.0, 0.0)).kind, Kind::Endpoint);
    m.set_hidden(sketchy_core::mesh::EdgeId(0), true);
    assert_eq!(top(&mut Engine::default(), &m, dvec3(20.0, 15.0, 0.0)).kind, Kind::Free);
}

// GUIDE-003
#[test]
fn guide_003_snaps_to_guide_points_and_lines() {
    let mut e = Engine::default();
    e.guides = vec![GuideItem::Point(dvec3(500.0, 500.0, 0.0))];
    let i = top(&mut e, &Mesh::new(), dvec3(510.0, 495.0, 0.0));
    assert_eq!((i.kind, i.point), (Kind::GuidePoint, dvec3(500.0, 500.0, 0.0)));
    assert_eq!(top(&mut e, &Mesh::new(), dvec3(300.0, 300.0, 0.0)).kind, Kind::Free);

    // A guide line needs no reference point.
    e.guides = vec![GuideItem::Line { origin: dvec3(0.0, 300.0, 0.0), dir: DVec3::X }];
    let i = top(&mut e, &Mesh::new(), dvec3(700.0, 310.0, 0.0));
    assert_eq!(i.kind, Kind::OnGuide);
    assert!((i.point.y - 300.0).abs() < 1.0, "{}", i.point);
    assert!(i.along.unwrap().cross(DVec3::X).length() < 1e-9);
    // Held, it stays the inference.
    e.hold(&i);
    let i = top(&mut e, &Mesh::new(), dvec3(700.0, 600.0, 0.0));
    assert!(i.locked && i.kind == Kind::OnGuide && (i.point.y - 300.0).abs() < 1e-6 && i.along == Some(DVec3::X));
    e.release();

    let m = line(dvec3(400.0, 0.0, 0.0), dvec3(400.0, 800.0, 0.0));
    let i = top(&mut e, &m, dvec3(400.0, 300.0, 0.0));
    assert_eq!(i.kind, Kind::Intersection);
    assert!(i.point.distance(dvec3(400.0, 300.0, 0.0)) < 1.0, "{}", i.point);
}

// GUIDE-003
#[test]
fn guide_003_guide_points_show_through_faces() {
    let mut m = Mesh::new();
    square(&mut m, 1000.0, 500.0);
    let mut e = Engine::default();
    e.guides = vec![GuideItem::Point(dvec3(300.0, 300.0, 0.0))];
    assert_eq!(top(&mut e, &m, dvec3(300.0, 300.0, 0.0)).kind, Kind::GuidePoint);
}

// GUIDE-003
#[test]
fn guide_003_along_is_the_direction_of_the_edge_under_the_cursor() {
    let m = line(DVec3::ZERO, dvec3(1000.0, 0.0, 0.0));
    let mut e = Engine::default();
    let i = top(&mut e, &m, dvec3(300.0, 20.0, 0.0));
    assert_eq!(i.kind, Kind::OnEdge);
    assert!(i.along.unwrap().cross(DVec3::X).length() < 1e-9);
    let i = top(&mut e, &m, dvec3(500.0, 0.0, 0.0));
    assert_eq!((i.kind, i.along), (Kind::Midpoint, Some(DVec3::X)));
    assert_eq!(top(&mut e, &m, DVec3::ZERO).along, None, "an endpoint has no direction");
}

// GUIDE-003
#[test]
fn guide_003_a_guide_along_an_axis_line_does_not_flicker() {
    let mut e = from(dvec3(100.0, 300.0, 0.0));
    e.guides = vec![GuideItem::Line { origin: dvec3(-40.0, 300.0, 0.0), dir: DVec3::X }];
    let c = camera(StandardView::Iso);
    for k in 0..200 {
        let i = infer_at(&mut e, &Mesh::new(), &c, dvec3(400.0 + k as f64 * 3.7, 301.0, 0.0), 0.0);
        assert_eq!(i.kind, Kind::Axis(0), "step {k}");
    }
}

// AXES-003
#[test]
fn axes_003_axis_lines_and_locks_follow_the_drawing_axes() {
    let turned = DAffine3::from_translation(dvec3(50.0, 60.0, 0.0)) * DAffine3::from_rotation_z(std::f64::consts::FRAC_PI_4);
    let red = turned.matrix3.x_axis;
    let mut e = from(DVec3::ZERO);
    e.axes = turned;
    let i = top(&mut e, &Mesh::new(), red * 800.0 + dvec3(8.0, -8.0, 0.0));
    assert_eq!(i.kind, Kind::Axis(0));
    assert!(i.point.cross(red).length() < 1e-6, "{}", i.point);
    assert_ne!(top(&mut e, &Mesh::new(), dvec3(800.0, 5.0, 0.0)).kind, Kind::Axis(0));
    // From a hovered point too.
    let m = line(dvec3(-900.0, 0.0, 0.0), dvec3(-900.0, -700.0, 0.0));
    let c = camera(StandardView::Top);
    infer_at(&mut e, &m, &c, dvec3(-900.0, 0.0, 0.0), 0.0);
    infer_at(&mut e, &m, &c, dvec3(-900.0, 0.0, 0.0), 0.3);
    let i = infer_at(&mut e, &m, &c, dvec3(-900.0, 0.0, 0.0) + turned.matrix3.y_axis * 600.0, 0.4);
    assert_eq!(i.kind, Kind::FromPoint(1));
    e.arrow(Arrow::Left, DVec3::ZERO);
    let i = top(&mut e, &Mesh::new(), dvec3(100.0, 700.0, 0.0));
    assert!(i.locked && i.kind == Kind::Axis(1) && i.point.cross(turned.matrix3.y_axis).length() < 1e-6, "{}", i.point);
    // The ground the cursor falls on is the same.
    e.clear_locks();
    assert!(infer_at(&mut e, &Mesh::new(), &camera(StandardView::Iso), dvec3(900.0, 200.0, 0.0), 0.0).point.z.abs() < 1e-6);
}
