//! Offset (docs/specs/offset.md).

use glam::{dvec3, DVec3};
use sketchy_core::mesh::{FaceId, Mesh};

fn ground() -> Mesh {
    let mut m = Mesh::new();
    let p = [(0.0, 0.0), (4000.0, 0.0), (4000.0, 4000.0), (0.0, 4000.0), (0.0, 0.0)];
    m.add_polyline(&p.map(|(x, y)| dvec3(x, y, 0.0)), None);
    m
}

fn area(m: &Mesh, f: FaceId) -> f64 {
    m.triangles(f)
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|v| m.pos(v));
            (b - a).cross(c - a).length() / 2.0
        })
        .sum()
}

/// The smallest box holding the outer loop of `f`, or its first hole when `hole`.
fn loop_bounds(m: &Mesh, f: FaceId, hole: bool) -> (DVec3, DVec3) {
    let face = &m.faces()[f.0];
    let l: &Vec<_> = if hole { &face.holes[0] } else { &face.outer };
    l.iter().fold(
        (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
        |(lo, hi), h| (lo.min(m.pos(h.from)), hi.max(m.pos(h.from))),
    )
}

// OFFS-003
#[test]
fn offs_003_an_inward_offset_splits_the_face() {
    let mut m = ground();
    m.offset(FaceId(0), -1000.0).unwrap();
    m.check().unwrap();
    assert_eq!(m.faces().len(), 2, "an inner face and a ring");
    let mut areas: Vec<f64> = (0..m.faces().len()).map(|i| area(&m, FaceId(i))).collect();
    areas.sort_by(|a, b| a.total_cmp(b));
    assert!((areas[0] - 4_000_000.0).abs() < 1.0 && (areas[1] - 12_000_000.0).abs() < 1.0, "{areas:?}");
}

// OFFS-003
#[test]
fn offs_003_an_outward_offset_surrounds_the_face() {
    let mut m = ground();
    m.offset(FaceId(0), 500.0).unwrap();
    m.check().unwrap();
    assert_eq!(m.faces().len(), 2);
    assert_eq!(m.bounds().unwrap(), (DVec3::new(-500.0, -500.0, 0.0), DVec3::new(4500.0, 4500.0, 0.0)));
    let ring = (0..2).map(FaceId).find(|&f| !m.faces()[f.0].holes.is_empty()).expect("a face with a hole");
    assert_eq!(loop_bounds(&m, ring, true), (DVec3::new(0.0, 0.0, 0.0), DVec3::new(4000.0, 4000.0, 0.0)), "the hole is where the face was");
    assert!((area(&m, ring) - 9_000_000.0).abs() < 1.0, "{}", area(&m, ring));
    let whole = (0..2).map(FaceId).find(|&f| m.faces()[f.0].holes.is_empty()).expect("the face stays");
    assert!((area(&m, whole) - 16_000_000.0).abs() < 1.0, "{}", area(&m, whole));
}

// OFFS-003
#[test]
fn offs_003_a_face_with_holes_offsets_every_loop() {
    let mut m = Mesh::new();
    let outer = [(0.0, 0.0), (4000.0, 0.0), (4000.0, 4000.0), (0.0, 4000.0), (0.0, 0.0)];
    m.add_polyline(&outer.map(|(x, y)| dvec3(x, y, 0.0)), None);
    let hole = [(1500.0, 1500.0), (2500.0, 1500.0), (2500.0, 2500.0), (1500.0, 2500.0), (1500.0, 1500.0)];
    m.add_polyline(&hole.map(|(x, y)| dvec3(x, y, 0.0)), None);
    // The loop inside a face leaves the face with a hole and a face in it (MESH-007).
    assert_eq!(m.faces().len(), 2);
    assert_eq!(m.faces().iter().filter(|f| !f.holes.is_empty()).count(), 1);
    m.offset(FaceId(m.faces().iter().position(|f| !f.holes.is_empty()).expect("the face with a hole")), -500.0).unwrap();
    m.check().unwrap();
    // The offset face keeps its shape: outer grown in to 500..3500, hole grown out to 1000..3000.
    let ring = (0..m.faces().len())
        .map(FaceId)
        .find(|&f| !m.faces()[f.0].holes.is_empty() && (area(&m, f) - 5_000_000.0).abs() < 1.0)
        .expect("the offset face");
    assert_eq!(loop_bounds(&m, ring, false), (DVec3::new(500.0, 500.0, 0.0), DVec3::new(3500.0, 3500.0, 0.0)));
    assert_eq!(loop_bounds(&m, ring, true), (DVec3::new(1000.0, 1000.0, 0.0), DVec3::new(3000.0, 3000.0, 0.0)));
}

// OFFS-003, OFFS-004
#[test]
fn offs_003_an_l_shape_offsets_inward_and_a_large_one_is_refused() {
    let l = [(0.0, 0.0), (4000.0, 0.0), (4000.0, 2000.0), (2000.0, 2000.0), (2000.0, 4000.0), (0.0, 4000.0), (0.0, 0.0)];
    let mut m = Mesh::new();
    m.add_polyline(&l.map(|(x, y)| dvec3(x, y, 0.0)), None);
    assert_eq!(m.faces().len(), 1);
    m.offset(FaceId(0), -500.0).unwrap();
    m.check().unwrap();
    assert_eq!(m.faces().len(), 2, "the inner loop splits the L");

    let mut big = Mesh::new();
    big.add_polyline(&l.map(|(x, y)| dvec3(x, y, 0.0)), None);
    let before = big.clone();
    assert_eq!(big.offset(FaceId(0), -3000.0).unwrap_err(), "Offset too large");
    assert_eq!(big, before, "the refused offset changes nothing");
}

// OFFS-002
#[test]
fn offs_002_a_vertical_face_offsets_in_its_own_plane() {
    let mut m = Mesh::new();
    let wall = [(0.0, 0.0, 0.0), (4000.0, 0.0, 0.0), (4000.0, 0.0, 4000.0), (0.0, 0.0, 4000.0), (0.0, 0.0, 0.0)];
    m.add_polyline(&wall.map(|(x, y, z)| dvec3(x, y, z)), None);
    assert_eq!(m.faces().len(), 1);
    m.offset(FaceId(0), -1000.0).unwrap();
    m.check().unwrap();
    assert_eq!(m.faces().len(), 2);
    assert!(m.vertices().iter().all(|v| v.pos.y == 0.0), "the offset stays in the wall's plane");
    let inner = (0..2).map(FaceId).find(|&f| (area(&m, f) - 4_000_000.0).abs() < 1.0).expect("the inner face");
    assert_eq!(loop_bounds(&m, inner, false), (DVec3::new(1000.0, 0.0, 1000.0), DVec3::new(3000.0, 0.0, 3000.0)));
}

// OFFS-004
#[test]
fn offs_004_refusals_leave_the_mesh_alone() {
    let mut m = ground();
    let before = m.clone();
    assert_eq!(m.offset(FaceId(0), 0.0001).unwrap_err(), "Nothing to offset");
    assert_eq!(m, before);

    // A spike: the loop goes out and back along nearly the same line.
    let spike = [(0.0, 0.0), (1000.0, 0.0), (2000.0, 0.0), (1000.0, 1.0), (0.0, 1.0), (0.0, 0.0)];
    let mut s = Mesh::new();
    s.add_polyline(&spike.map(|(x, y)| dvec3(x, y, 0.0)), None);
    assert_eq!(s.faces().len(), 1);
    let s_before = s.clone();
    assert_eq!(s.offset(FaceId(0), -10.0).unwrap_err(), "Offset too large");
    assert_eq!(s, s_before);

    // A collapse: a 100-wide strip offset 100 inward flips its edges.
    let strip = [(0.0, 0.0), (100.0, 0.0), (100.0, 1000.0), (0.0, 1000.0), (0.0, 0.0)];
    let mut t = Mesh::new();
    t.add_polyline(&strip.map(|(x, y)| dvec3(x, y, 0.0)), None);
    let t_before = t.clone();
    assert_eq!(t.offset(FaceId(0), -100.0).unwrap_err(), "Offset too large");
    assert_eq!(t, t_before);

    // A crossing: an off-centre hole's grown loop crosses the shrunk outer loop.
    let mut c = Mesh::new();
    let outer = [(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0), (0.0, 0.0)];
    c.add_polyline(&outer.map(|(x, y)| dvec3(x, y, 0.0)), None);
    let hole = [(600.0, 400.0), (800.0, 400.0), (800.0, 600.0), (600.0, 600.0), (600.0, 400.0)];
    c.add_polyline(&hole.map(|(x, y)| dvec3(x, y, 0.0)), None);
    assert_eq!(c.faces().len(), 2);
    let ring = FaceId(c.faces().iter().position(|f| !f.holes.is_empty()).expect("the face with a hole"));
    let c_before = c.clone();
    assert_eq!(c.offset(ring, -250.0).unwrap_err(), "Offset too large");
    assert_eq!(c, c_before);
}
