//! Surface mesh behaviour (docs/specs/surface-mesh.md).

use glam::{DVec3, dvec3};
use sketchy_core::mesh::{Face, Mesh, TOLERANCE};

/// Adds a closed polyline through the points.
fn polygon(m: &mut Mesh, pts: &[DVec3]) {
    for i in 0..pts.len() {
        m.add_edge(pts[i], pts[(i + 1) % pts.len()]);
    }
}

fn rect(m: &mut Mesh, x0: f64, y0: f64, x1: f64, y1: f64) {
    polygon(m, &[dvec3(x0, y0, 0.0), dvec3(x1, y0, 0.0), dvec3(x1, y1, 0.0), dvec3(x0, y1, 0.0)]);
}

/// Area of a face: its outer loop less its holes.
fn area(m: &Mesh, f: &Face) -> f64 {
    let loop_area = |l: &[sketchy_core::mesh::HalfEdge]| {
        l.iter().map(|&h| m.pos(h.from).cross(m.pos(m.to(h)))).sum::<DVec3>().dot(f.normal) / 2.0
    };
    loop_area(&f.outer) + f.holes.iter().map(|h| loop_area(h)).sum::<f64>()
}

fn areas(m: &Mesh) -> Vec<f64> {
    let mut a: Vec<f64> = m.faces().iter().map(|f| (area(m, f) * 1e6).round() / 1e6).collect();
    a.sort_by(f64::total_cmp);
    a
}

fn has_vertex(m: &Mesh, p: DVec3) -> bool {
    m.vertices().iter().any(|v| v.pos.distance(p) <= TOLERANCE)
}

fn has_edge(m: &Mesh, a: DVec3, b: DVec3) -> bool {
    m.edges().iter().any(|e| {
        let (p, q) = (m.pos(e.ends[0]), m.pos(e.ends[1]));
        (p.distance(a) <= TOLERANCE && q.distance(b) <= TOLERANCE) || (p.distance(b) <= TOLERANCE && q.distance(a) <= TOLERANCE)
    })
}

#[test]
fn mesh_001_points_within_tolerance_are_one_vertex() {
    let mut m = Mesh::new();
    m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0));
    m.add_edge(dvec3(10.0005, 0.0, 0.0), dvec3(10.0, 10.0, 0.0));
    assert_eq!(m.vertices().len(), 3, "MESH-001");
    assert_eq!(m.edges().len(), 2);
    // Ends that are one vertex add nothing.
    assert!(m.add_edge(dvec3(5.0, 5.0, 0.0), dvec3(5.0, 5.0005, 0.0)).is_empty());
    assert!(m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(0.0006, 0.0, 0.0)).is_empty());
    assert_eq!((m.vertices().len(), m.edges().len()), (3, 2));
    // Just outside the tolerance is a separate vertex.
    m.add_edge(dvec3(0.0, 20.0, 0.0), dvec3(0.0, 20.002, 0.0));
    assert_eq!(m.vertices().len(), 5);
}

#[test]
fn mesh_002_crossing_edges_split() {
    let mut m = Mesh::new();
    m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(10.0, 10.0, 0.0));
    let added = m.add_edge(dvec3(0.0, 10.0, 0.0), dvec3(10.0, 0.0, 0.0));
    assert_eq!(added.len(), 2, "MESH-002: the added edge is split");
    assert_eq!(m.edges().len(), 4);
    assert!(has_vertex(&m, dvec3(5.0, 5.0, 0.0)));
    // Three edges through one point meet at one vertex.
    m.add_edge(dvec3(5.0, 0.0, 0.0), dvec3(5.0, 10.0, 0.0));
    assert_eq!((m.vertices().len(), m.edges().len()), (7, 6));
    assert!(m.faces().is_empty());
}

#[test]
fn mesh_002_crossing_in_3d_and_skew_edges() {
    let mut m = Mesh::new();
    m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(10.0, 10.0, 10.0));
    // Passes the first within the tolerance: split.
    m.add_edge(dvec3(0.0, 10.0, 5.0), dvec3(10.0, 0.0, 5.0004));
    assert_eq!(m.edges().len(), 4, "MESH-002");
    // Passes 0.01 mm away: no split.
    let mut m = Mesh::new();
    m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(10.0, 10.0, 0.0));
    m.add_edge(dvec3(0.0, 10.0, 0.01), dvec3(10.0, 0.0, 0.01));
    assert_eq!(m.edges().len(), 2, "MESH-002: skew edges stay whole");
}

#[test]
fn mesh_002_shallow_crossing_is_exact() {
    // Nearly parallel long edges crossing at a tiny angle still split exactly once.
    let mut m = Mesh::new();
    m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(100_000.0, 1.0, 0.0));
    m.add_edge(dvec3(0.0, 1.0, 0.0), dvec3(100_000.0, 0.0, 0.0));
    assert_eq!(m.edges().len(), 4, "MESH-002");
    assert!(has_vertex(&m, dvec3(50_000.0, 0.5, 0.0)));
}

#[test]
fn mesh_003_t_junction_splits_the_edge() {
    let mut m = Mesh::new();
    m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0));
    m.add_edge(dvec3(5.0, 5.0, 0.0), dvec3(5.0, 0.0, 0.0));
    assert_eq!(m.edges().len(), 3, "MESH-003");
    assert!(has_edge(&m, dvec3(0.0, 0.0, 0.0), dvec3(5.0, 0.0, 0.0)));
    assert!(has_edge(&m, dvec3(5.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0)));
    // An edge ending within the tolerance of an edge splits it too.
    m.add_edge(dvec3(2.0, -5.0, 0.0), dvec3(2.0, -0.0004, 0.0));
    assert_eq!(m.edges().len(), 5);
}

#[test]
fn mesh_003_edge_through_a_vertex_is_split() {
    let mut m = Mesh::new();
    m.add_edge(dvec3(5.0, 0.0, 0.0), dvec3(5.0, 5.0, 0.0));
    let added = m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0));
    assert_eq!(added.len(), 2, "MESH-003");
    assert_eq!((m.vertices().len(), m.edges().len()), (4, 3));
}

#[test]
fn mesh_003_edges_touching_at_ends_share_a_vertex() {
    let mut m = Mesh::new();
    m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0));
    m.add_edge(dvec3(10.0, 0.0, 0.0), dvec3(10.0, 0.0, 10.0));
    m.add_edge(dvec3(10.0, 0.0, 0.0), dvec3(20.0, 5.0, 0.0));
    assert_eq!((m.vertices().len(), m.edges().len()), (4, 3), "MESH-003");
    assert_eq!(m.vertices().iter().map(|v| v.edges.len()).max(), Some(3));
}

#[test]
fn mesh_004_collinear_overlaps_share_edges() {
    let x = |x: f64| dvec3(x, 0.0, 0.0);
    let mut m = Mesh::new();
    m.add_edge(x(0.0), x(10.0));
    m.add_edge(x(5.0), x(15.0));
    assert_eq!(m.edges().len(), 3, "MESH-004: partial overlap");
    for (a, b) in [(0.0, 5.0), (5.0, 10.0), (10.0, 15.0)] {
        assert!(has_edge(&m, x(a), x(b)));
    }
    // Contained, containing and repeated edges add no duplicates.
    m.add_edge(x(6.0), x(8.0));
    assert_eq!(m.edges().len(), 5);
    let added = m.add_edge(x(-5.0), x(20.0));
    assert_eq!(added.len(), 7);
    assert_eq!(m.edges().len(), 7);
    m.add_edge(x(20.0), x(-5.0));
    assert_eq!(m.edges().len(), 7);
    m.check().unwrap();
    // A loop whose side overlaps the line closes into a face.
    rect(&mut m, 1.0, 0.0, 12.0, 4.0);
    assert_eq!(areas(&m), vec![44.0], "MESH-004, MESH-005");
}

#[test]
fn mesh_005_closed_loop_forms_a_face() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 10.0, 20.0);
    assert_eq!(areas(&m), vec![200.0], "MESH-005");
    assert_eq!(m.faces()[0].outer.len(), 4);
    // Drawn in another order and direction: same result.
    let mut m = Mesh::new();
    m.add_edge(dvec3(0.0, 20.0, 0.0), dvec3(0.0, 0.0, 0.0));
    m.add_edge(dvec3(10.0, 0.0, 0.0), dvec3(10.0, 20.0, 0.0));
    m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0));
    assert!(m.faces().is_empty());
    m.add_edge(dvec3(0.0, 20.0, 0.0), dvec3(10.0, 20.0, 0.0));
    assert_eq!(areas(&m), vec![200.0], "MESH-005");
}

#[test]
fn mesh_005_loop_closed_by_a_collinear_segment() {
    let mut m = Mesh::new();
    m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(3.0, 0.0, 0.0));
    m.add_edge(dvec3(7.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0));
    m.add_edge(dvec3(10.0, 0.0, 0.0), dvec3(10.0, 10.0, 0.0));
    m.add_edge(dvec3(10.0, 10.0, 0.0), dvec3(0.0, 10.0, 0.0));
    m.add_edge(dvec3(0.0, 10.0, 0.0), dvec3(0.0, 0.0, 0.0));
    assert!(m.faces().is_empty());
    m.add_edge(dvec3(3.0, 0.0, 0.0), dvec3(7.0, 0.0, 0.0));
    assert_eq!(areas(&m), vec![100.0], "MESH-005");
}

#[test]
fn mesh_005_loop_in_a_tilted_plane() {
    let mut m = Mesh::new();
    polygon(&mut m, &[dvec3(0.0, 0.0, 0.0), dvec3(10.0, 0.0, 10.0), dvec3(10.0, 10.0, 10.0), dvec3(0.0, 10.0, 0.0)]);
    assert_eq!(m.faces().len(), 1, "MESH-005");
    assert!((area(&m, &m.faces()[0]) - 100.0 * 2f64.sqrt()).abs() < 1e-9);
}

#[test]
fn mesh_005_non_planar_loop_forms_no_face() {
    let mut m = Mesh::new();
    polygon(&mut m, &[dvec3(0.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0), dvec3(10.0, 10.0, 1.0), dvec3(0.0, 10.0, 0.0)]);
    assert!(m.faces().is_empty(), "MESH-005");
    // Out of plane by less than the tolerance still forms a face.
    let mut m = Mesh::new();
    polygon(&mut m, &[dvec3(0.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0), dvec3(10.0, 10.0, 0.0005), dvec3(0.0, 10.0, 0.0)]);
    assert_eq!(m.faces().len(), 1, "MESH-005");
}

#[test]
fn mesh_005_box_edges_close_six_faces() {
    let mut m = Mesh::new();
    let c = |i: usize| dvec3((i & 1) as f64 * 10.0, (i >> 1 & 1) as f64 * 10.0, (i >> 2) as f64 * 10.0);
    for (a, b) in [(0, 1), (1, 3), (3, 2), (2, 0), (4, 5), (5, 7), (7, 6), (6, 4), (0, 4), (1, 5), (2, 6), (3, 7)] {
        m.add_edge(c(a), c(b));
    }
    assert_eq!(areas(&m), vec![100.0; 6], "MESH-005");
    assert!(m.edges().iter().all(|e| e.faces.len() == 2));
}

#[test]
fn mesh_006_edge_across_a_face_splits_it() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 10.0, 10.0);
    m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(10.0, 10.0, 0.0));
    assert_eq!(areas(&m), vec![50.0, 50.0], "MESH-006");
    assert!(m.faces().iter().all(|f| f.normal == dvec3(0.0, 0.0, -1.0)));
    // Midpoint to midpoint: T-junctions on both sides, larger part keeps face 0.
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 10.0, 10.0);
    m.add_edge(dvec3(3.0, 0.0, 0.0), dvec3(3.0, 10.0, 0.0));
    assert_eq!(areas(&m), vec![30.0, 70.0], "MESH-006");
    assert_eq!(area(&m, &m.faces()[0]), 70.0);
    // An edge ending inside the face is loose.
    m.add_edge(dvec3(5.0, 0.0, 0.0), dvec3(5.0, 5.0, 0.0));
    assert_eq!(areas(&m), vec![30.0, 70.0], "MESH-008");
}

#[test]
fn mesh_006_larger_part_by_area_net_of_holes_keeps_the_face() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 10.0, 10.0);
    rect(&mut m, 0.5, 0.5, 5.5, 9.5);
    m.add_edge(dvec3(6.0, 0.0, 0.0), dvec3(6.0, 10.0, 0.0));
    assert_eq!(areas(&m), vec![15.0, 40.0, 45.0], "MESH-006");
    assert_eq!(area(&m, &m.faces()[0]), 40.0);
}

#[test]
fn mesh_006_grid_of_crossing_lines() {
    let mut m = Mesh::new();
    for i in 0..5 {
        let v = i as f64 * 10.0;
        m.add_edge(dvec3(v, 0.0, 0.0), dvec3(v, 40.0, 0.0));
    }
    for i in 0..5 {
        let v = i as f64 * 10.0;
        m.add_edge(dvec3(-5.0, v, 0.0), dvec3(45.0, v, 0.0));
    }
    assert_eq!(areas(&m), vec![100.0; 16], "MESH-002, MESH-006");
    assert_eq!(m.vertices().len(), 25 + 10);
}

#[test]
fn mesh_006_split_vertical_face_keeps_its_normal() {
    let mut m = Mesh::new();
    polygon(&mut m, &[dvec3(0.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0), dvec3(10.0, 0.0, 10.0), dvec3(0.0, 0.0, 10.0)]);
    m.add_edge(dvec3(0.0, 0.0, 4.0), dvec3(10.0, 0.0, 4.0));
    assert_eq!(areas(&m), vec![40.0, 60.0], "MESH-006");
    assert!(m.faces().iter().all(|f| f.normal == dvec3(0.0, -1.0, 0.0)), "MESH-009");
}

#[test]
fn mesh_007_loop_inside_a_face_makes_a_hole() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 10.0, 10.0);
    rect(&mut m, 2.0, 2.0, 5.0, 5.0);
    assert_eq!(areas(&m), vec![9.0, 91.0], "MESH-007");
    let outer = &m.faces()[0];
    assert_eq!((outer.holes.len(), m.faces()[1].holes.len()), (1, 0));
    // A second hole.
    rect(&mut m, 6.0, 6.0, 8.0, 8.0);
    assert_eq!(areas(&m), vec![4.0, 9.0, 87.0], "MESH-007");
    assert_eq!(m.faces()[0].holes.len(), 2);
    // An edge across the face from boundary to hole leaves it whole; a second one splits it.
    m.add_edge(dvec3(3.0, 0.0, 0.0), dvec3(3.0, 2.0, 0.0));
    assert_eq!(m.faces().len(), 3, "MESH-008");
    m.add_edge(dvec3(3.0, 5.0, 0.0), dvec3(3.0, 10.0, 0.0));
    assert_eq!(areas(&m), vec![4.0, 9.0, 27.0, 60.0], "MESH-006");
}

#[test]
fn mesh_007_loop_around_a_face_makes_a_face_with_a_hole() {
    let mut m = Mesh::new();
    rect(&mut m, 2.0, 2.0, 5.0, 5.0);
    rect(&mut m, 0.0, 0.0, 10.0, 10.0);
    assert_eq!(areas(&m), vec![9.0, 91.0], "MESH-007");
    assert_eq!(m.faces()[1].holes.len(), 1);
}

#[test]
fn mesh_007_hole_touching_the_boundary_at_a_vertex() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 10.0, 10.0);
    polygon(&mut m, &[dvec3(0.0, 0.0, 0.0), dvec3(4.0, 2.0, 0.0), dvec3(2.0, 4.0, 0.0)]);
    assert_eq!(areas(&m), vec![6.0, 94.0], "MESH-007");
    let outer = &m.faces()[0];
    assert!(outer.holes.is_empty());
    assert_eq!(outer.outer.len(), 7, "the boundary passes the shared vertex twice");
}

#[test]
fn mesh_007_squares_touching_at_a_corner() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 10.0, 10.0);
    rect(&mut m, 10.0, 10.0, 20.0, 20.0);
    assert_eq!(areas(&m), vec![100.0, 100.0], "MESH-003, MESH-005");
    assert_eq!(m.vertices().len(), 7);
}

#[test]
fn mesh_008_bridge_between_loops_forms_no_face() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 10.0, 10.0);
    rect(&mut m, 20.0, 0.0, 30.0, 10.0);
    m.add_edge(dvec3(10.0, 5.0, 0.0), dvec3(20.0, 5.0, 0.0));
    assert_eq!(areas(&m), vec![100.0, 100.0], "MESH-008");
    // A second bridge closes the area between them.
    m.add_edge(dvec3(10.0, 10.0, 0.0), dvec3(20.0, 10.0, 0.0));
    assert_eq!(areas(&m), vec![50.0, 100.0, 100.0], "MESH-005");
}

#[test]
fn mesh_009_new_faces_face_the_negative_dominant_axis() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 10.0, 10.0);
    assert_eq!(m.faces()[0].normal, dvec3(0.0, 0.0, -1.0), "MESH-009: ground faces down");
    let mut m = Mesh::new();
    polygon(&mut m, &[dvec3(0.0, 0.0, 0.0), dvec3(0.0, 10.0, 0.0), dvec3(0.0, 10.0, 10.0)]);
    assert_eq!(m.faces()[0].normal, dvec3(-1.0, 0.0, 0.0), "MESH-009");
    let mut m = Mesh::new();
    polygon(&mut m, &[dvec3(0.0, 0.0, 5.0), dvec3(10.0, 0.0, 5.0), dvec3(0.0, 10.0, 5.0)]);
    assert_eq!(m.faces()[0].normal, dvec3(0.0, 0.0, -1.0), "MESH-009");
}

#[test]
fn mesh_010_split_within_tolerance_reaches_nearby_vertices() {
    // Splitting at a point 0.0009 mm off the edge bends it onto a vertex that was 0.0015 mm away.
    let mut m = Mesh::new();
    m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0));
    m.add_edge(dvec3(5.0, 0.0015, 0.0), dvec3(5.0, 10.0, 0.0));
    m.add_edge(dvec3(4.0, 0.0009, 0.0), dvec3(4.0, -10.0, 0.0));
    m.check().expect("MESH-010");
    assert_eq!(m.edges().len(), 5);
    // The same for a new edge drawn past a vertex just outside the tolerance of its line.
    m.add_edge(dvec3(0.0, 20.0, 0.0), dvec3(10.0, 20.0, 0.0));
    m.add_edge(dvec3(5.0, 20.0015, 0.0), dvec3(5.0, 30.0, 0.0));
    m.add_edge(dvec3(4.0, 15.0, 0.0), dvec3(4.0, 20.0009, 0.0));
    m.check().expect("MESH-010");
    // Bending a new edge onto a vertex already joined to its end merges the two edges.
    let mut m = Mesh::new();
    m.add_edge(dvec3(0.0, 0.0009, 0.0), dvec3(2.0, 0.0015, 0.0));
    m.add_edge(dvec3(-10.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0));
    m.check().expect("MESH-004, MESH-010");
    assert_eq!(m.edges().len(), 3);
    // The same when splitting an existing edge bends it.
    let mut m = Mesh::new();
    m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0));
    m.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(5.0, 0.0015, 0.0));
    m.add_edge(dvec3(6.0, 0.0009, 0.0), dvec3(6.0, -10.0, 0.0));
    m.check().expect("MESH-004, MESH-010");
    assert_eq!(m.edges().len(), 4);
    // And when the merged edge bounds a face.
    let mut m = Mesh::new();
    polygon(&mut m, &[dvec3(0.0, 0.0, 0.0), dvec3(5.0, 0.0015, 0.0), dvec3(5.0, 5.0, 0.0)]);
    m.add_edge(dvec3(-10.0, 0.0, 0.0), dvec3(10.0, 0.0, 0.0));
    m.add_edge(dvec3(6.0, 0.0009, 0.0), dvec3(6.0, -10.0, 0.0));
    m.check().expect("MESH-004, MESH-010");
    assert_eq!(m.faces().len(), 1);
}

#[test]
fn mesh_010_invariants_hold_after_every_edit() {
    // Overlapping rectangles, diagonals and a shared plane, checked after each edge.
    let mut m = Mesh::new();
    let pts = [
        (dvec3(0.0, 0.0, 0.0), dvec3(20.0, 0.0, 0.0)),
        (dvec3(20.0, 0.0, 0.0), dvec3(20.0, 20.0, 0.0)),
        (dvec3(20.0, 20.0, 0.0), dvec3(0.0, 20.0, 0.0)),
        (dvec3(0.0, 20.0, 0.0), dvec3(0.0, 0.0, 0.0)),
        (dvec3(10.0, -5.0, 0.0), dvec3(10.0, 25.0, 0.0)),
        (dvec3(-5.0, 10.0, 0.0), dvec3(25.0, 10.0, 0.0)),
        (dvec3(0.0, 0.0, 0.0), dvec3(20.0, 20.0, 0.0)),
        (dvec3(5.0, 5.0, 0.0), dvec3(15.0, 5.0, 0.0)),
        (dvec3(15.0, 5.0, 0.0), dvec3(15.0, 15.0, 0.0)),
        (dvec3(0.0, 0.0, 0.0), dvec3(0.0, 0.0, 20.0)),
        (dvec3(0.0, 0.0, 20.0), dvec3(20.0, 0.0, 20.0)),
        (dvec3(20.0, 0.0, 20.0), dvec3(20.0, 0.0, 0.0)),
        (dvec3(10.0, 0.0, 0.0), dvec3(10.0, 0.0, 20.0)),
    ];
    for (a, b) in pts {
        m.add_edge(a, b);
        m.check().expect("MESH-010");
    }
    let total: f64 = m.faces().iter().filter(|f| f.normal.z != 0.0).map(|f| area(&m, f)).sum();
    assert!((total - 400.0).abs() < 1e-9);
    assert_eq!(m.faces().iter().filter(|f| f.normal.y != 0.0).count(), 2);
}
