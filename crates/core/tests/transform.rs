use std::f64::consts::FRAC_PI_2;

use glam::{DAffine3, DVec3, dvec3};
use sketchy_core::mesh::{Curve, EdgeId, FaceId, Mesh, VertexId};
use sketchy_core::transform::{Bent, Items};

fn ground(m: &mut Mesh, pts: &[(f64, f64)]) {
    let mut p: Vec<DVec3> = pts.iter().map(|&(x, y)| dvec3(x, y, 0.0)).collect();
    p.push(p[0]);
    m.add_polyline(&p, None);
}

fn rect() -> Mesh {
    let mut m = Mesh::new();
    ground(&mut m, &[(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (0.0, 1000.0)]);
    m
}

/// A 2000 x 1000 x 1000 box on the ground.
fn boxed() -> Mesh {
    let mut m = rect();
    assert!(m.push_pull(FaceId(0), 1000.0, false));
    m
}

fn centroid(m: &Mesh, f: FaceId) -> DVec3 {
    let l = &m.faces()[f.0].outer;
    l.iter().map(|h| m.pos(h.from)).sum::<DVec3>() / l.len() as f64
}

/// Every edge joins two faces and every face faces away from `centre`.
fn closed_and_outward(m: &Mesh, centre: DVec3) -> bool {
    m.edges().iter().all(|e| e.faces.len() == 2)
        && (0..m.faces().len()).map(FaceId).all(|f| (centroid(m, f) - centre).dot(m.faces()[f.0].normal) > 0.0)
}

fn face_where(m: &Mesh, at: impl Fn(DVec3) -> bool) -> FaceId {
    FaceId(m.faces().iter().position(|f| f.outer.iter().all(|h| at(m.pos(h.from)))).expect("face"))
}

fn edge_where(m: &Mesh, at: impl Fn(DVec3) -> bool) -> EdgeId {
    EdgeId(m.edges().iter().position(|e| e.ends.iter().all(|&v| at(m.pos(v)))).expect("edge"))
}

fn shift(x: f64, y: f64, z: f64) -> DAffine3 {
    DAffine3::from_translation(dvec3(x, y, z))
}

// XFORM-002
#[test]
fn xform_002_moving_a_box_top_up_makes_it_taller() {
    let mut m = boxed();
    let top = face_where(&m, |p| p.z == 1000.0);
    let items = Items { faces: vec![top], ..Default::default() };
    assert_eq!(m.transform(&items, &[DAffine3::IDENTITY], false, false), Ok(false), "moved nowhere, nothing changes");
    assert_eq!(m.transform(&items, &[shift(0.0, 0.0, 500.0)], false, false), Ok(true));
    assert_eq!(m.bounds().unwrap(), (DVec3::ZERO, dvec3(2000.0, 1000.0, 1500.0)));
    assert_eq!((m.faces().len(), m.edges().len()), (6, 12));
    assert!(closed_and_outward(&m, dvec3(1000.0, 500.0, 750.0)));
}

// XFORM-002
#[test]
fn xform_002_moving_an_edge_or_a_vertex_stretches_the_faces_on_it() {
    let mut m = rect();
    let right = edge_where(&m, |p| p.x == 2000.0);
    let normal = m.faces()[0].normal;
    assert_eq!(m.transform(&Items { edges: vec![right], ..Default::default() }, &[shift(500.0, 0.0, 0.0)], false, false), Ok(true));
    assert_eq!((m.faces().len(), m.edges().len()), (1, 4));
    assert_eq!(m.bounds().unwrap().1, dvec3(2500.0, 1000.0, 0.0));
    assert_eq!(m.faces()[0].normal, normal, "it faces as it did");
    // A box's top right edge moved out: the top and the right side lean, and it stays closed.
    let mut m = boxed();
    let edge = edge_where(&m, |p| p.x == 2000.0 && p.z == 1000.0);
    assert_eq!(m.transform(&Items { edges: vec![edge], ..Default::default() }, &[shift(500.0, 0.0, 0.0)], false, false), Ok(true));
    assert_eq!((m.faces().len(), m.edges().len()), (6, 12));
    assert!(closed_and_outward(&m, dvec3(1000.0, 500.0, 500.0)));
    // A rectangle's corner moved inward on its plane.
    let mut m = rect();
    let v = VertexId(m.vertices().iter().position(|v| v.pos == dvec3(2000.0, 1000.0, 0.0)).unwrap());
    assert_eq!(m.transform(&Items { vertices: vec![v], ..Default::default() }, &[shift(-500.0, 0.0, 0.0)], false, false), Ok(true));
    assert_eq!(m.faces().len(), 1);
    assert!(m.vertices().iter().any(|v| v.pos == dvec3(1500.0, 1000.0, 0.0)));
}

// XFORM-003
#[test]
fn xform_003_a_bent_face_is_refused_or_folded() {
    let mut m = boxed();
    let before = m.clone();
    let v = VertexId(m.vertices().iter().position(|v| v.pos == dvec3(2000.0, 1000.0, 1000.0)).unwrap());
    let items = Items { vertices: vec![v], ..Default::default() };
    assert_eq!(m.transform(&items, &[shift(0.0, 0.0, 300.0)], false, false), Err(Bent));
    assert_eq!(m, before, "refused, it changes nothing");
    assert_eq!(m.transform(&items, &[shift(0.0, 0.0, 300.0)], false, true), Ok(true));
    assert_eq!(m.faces().len(), 7, "the top folds in two; the sides stretch in their planes");
    assert!(m.check().is_ok());
    assert!(closed_and_outward(&m, dvec3(1000.0, 500.0, 500.0)));
}

// XFORM-006, XFORM-007
#[test]
fn xform_007_copies_leave_the_original_and_repeat() {
    let mut m = Mesh::new();
    ground(&mut m, &[(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)]);
    let normal = m.faces()[0].normal;
    let items = Items { faces: vec![FaceId(0)], ..Default::default() };
    let ts: Vec<DAffine3> = (1..=5).map(|k| shift(1500.0 * k as f64, 0.0, 0.0)).collect();
    assert_eq!(m.transform(&items, &ts, true, false), Ok(true));
    assert_eq!(m.faces().len(), 6);
    assert!(m.faces().iter().all(|f| f.normal == normal));
    for k in 0..6 {
        assert!(m.vertices().iter().any(|v| v.pos == dvec3(1500.0 * k as f64, 0.0, 0.0)));
    }
    // A copy of the edges alone makes no face.
    let mut m = rect();
    let edges = (0..4).map(EdgeId).collect();
    assert_eq!(m.transform(&Items { edges, ..Default::default() }, &[shift(0.0, 0.0, 500.0)], true, false), Ok(true));
    assert_eq!((m.faces().len(), m.edges().len()), (1, 8));
}

// XFORM-008
#[test]
fn xform_008_rotating_a_box_turns_it_whole() {
    let mut m = boxed();
    let all = Items { faces: (0..6).map(FaceId).collect(), ..Default::default() };
    let quarter = DAffine3::from_axis_angle(DVec3::Z, FRAC_PI_2);
    assert_eq!(m.transform(&all, &[quarter], false, false), Ok(true));
    let (lo, hi) = m.bounds().unwrap();
    assert!(lo.distance(dvec3(-1000.0, 0.0, 0.0)) < 1e-6 && hi.distance(dvec3(0.0, 2000.0, 1000.0)) < 1e-6, "{lo} {hi}");
    assert_eq!((m.faces().len(), m.edges().len()), (6, 12));
    assert!(closed_and_outward(&m, dvec3(-500.0, 1000.0, 500.0)));
}

// XFORM-010, XFORM-011
#[test]
fn xform_011_scaling_and_mirroring_keep_faces_outward() {
    let mut m = boxed();
    let all = Items { faces: (0..6).map(FaceId).collect(), ..Default::default() };
    assert_eq!(m.transform(&all, &[DAffine3::from_scale(DVec3::splat(2.0))], false, true), Ok(true));
    assert_eq!(m.bounds().unwrap().1, dvec3(4000.0, 2000.0, 2000.0));
    assert!(closed_and_outward(&m, dvec3(2000.0, 1000.0, 1000.0)));
    let all = Items { faces: (0..6).map(FaceId).collect(), ..Default::default() };
    assert_eq!(m.transform(&all, &[DAffine3::from_scale(dvec3(-1.0, 1.0, 1.0))], false, true), Ok(true));
    assert_eq!(m.bounds().unwrap().0, dvec3(-4000.0, 0.0, 0.0));
    assert!(closed_and_outward(&m, dvec3(-2000.0, 1000.0, 1000.0)), "mirrored, it still faces out");
}

// XFORM-002, MESH-015
#[test]
fn xform_002_a_circle_moved_whole_stays_one_curve() {
    let mut m = Mesh::new();
    let c = Curve { centre: DVec3::ZERO, normal: DVec3::Z, start: dvec3(500.0, 0.0, 0.0), sweep: std::f64::consts::TAU, segments: 24, polygon: false };
    m.add_polyline(&c.points(), Some(c));
    let items = Items { faces: vec![FaceId(0)], ..Default::default() };
    assert_eq!(m.transform(&items, &[shift(1000.0, 0.0, 0.0)], false, false), Ok(true));
    let id = m.edges()[0].curve.expect("on a curve");
    assert!(m.edges().iter().all(|e| e.curve == Some(id)));
    assert_eq!(m.curves()[id.0].centre, dvec3(1000.0, 0.0, 0.0));
}
