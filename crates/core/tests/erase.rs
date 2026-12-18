//! Erasing, hiding and softening in the surface mesh (docs/specs/surface-mesh.md), and undo (docs/specs/undo.md).

use glam::{DVec3, dvec3};
use sketchy_core::mesh::{EdgeId, FaceId, Mesh, TOLERANCE};
use sketchy_core::undo::History;

fn polygon(m: &mut Mesh, pts: &[DVec3]) {
    for i in 0..pts.len() {
        m.add_edge(pts[i], pts[(i + 1) % pts.len()]);
    }
}

fn rect(m: &mut Mesh, x0: f64, y0: f64, x1: f64, y1: f64) {
    polygon(m, &[dvec3(x0, y0, 0.0), dvec3(x1, y0, 0.0), dvec3(x1, y1, 0.0), dvec3(x0, y1, 0.0)]);
}

fn edge(m: &Mesh, a: DVec3, b: DVec3) -> EdgeId {
    let i = m.edges().iter().position(|e| {
        let (p, q) = (m.pos(e.ends[0]), m.pos(e.ends[1]));
        (p.distance(a) <= TOLERANCE && q.distance(b) <= TOLERANCE) || (p.distance(b) <= TOLERANCE && q.distance(a) <= TOLERANCE)
    });
    EdgeId(i.unwrap_or_else(|| panic!("no edge {a} {b}")))
}

/// Area of each face, net of holes, sorted.
fn areas(m: &Mesh) -> Vec<f64> {
    let mut a: Vec<f64> = m
        .faces()
        .iter()
        .map(|f| {
            let area = |l: &[sketchy_core::mesh::HalfEdge]| l.iter().map(|&h| m.pos(h.from).cross(m.pos(m.to(h)))).sum::<DVec3>().dot(f.normal) / 2.0;
            (area(&f.outer) + f.holes.iter().map(|h| area(h)).sum::<f64>()).round()
        })
        .collect();
    a.sort_by(f64::total_cmp);
    a
}

/// A 1000 x 800 rectangle split by an edge at x = 500 into two faces.
fn split_rect() -> Mesh {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 1000.0, 800.0);
    m.add_edge(dvec3(500.0, 0.0, 0.0), dvec3(500.0, 800.0, 0.0));
    assert_eq!(areas(&m), [400000.0, 400000.0]);
    m
}

#[test]
fn mesh_011_erasing_an_edge_removes_its_faces_and_lone_vertices() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 1000.0, 800.0);
    let mut faces_only = m.clone();
    m.erase(&[edge(&m, dvec3(0.0, 0.0, 0.0), dvec3(1000.0, 0.0, 0.0))], &[]);
    assert_eq!((m.vertices().len(), m.edges().len(), m.faces().len()), (4, 3, 0), "MESH-011");
    faces_only.erase(&[], &[FaceId(0)]);
    assert_eq!((faces_only.edges().len(), faces_only.faces().len()), (4, 0), "erasing a face keeps its edges");
    let mut lone = Mesh::new();
    lone.add_edge(DVec3::ZERO, dvec3(100.0, 0.0, 0.0));
    lone.erase(&[EdgeId(0)], &[]);
    assert_eq!(lone, Mesh::new());
}

#[test]
fn mesh_011_erasing_a_shared_edge_of_faces_at_an_angle_removes_both() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 1000.0, 800.0);
    polygon(&mut m, &[dvec3(0.0, 0.0, 0.0), dvec3(1000.0, 0.0, 0.0), dvec3(1000.0, 0.0, 500.0), dvec3(0.0, 0.0, 500.0)]);
    assert_eq!(m.faces().len(), 2);
    m.erase(&[edge(&m, dvec3(0.0, 0.0, 0.0), dvec3(1000.0, 0.0, 0.0))], &[]);
    assert_eq!((m.edges().len(), m.faces().len()), (6, 0));
}

#[test]
fn mesh_012_mesh_013_erasing_the_edge_between_coplanar_faces_merges_them() {
    let mut m = split_rect();
    let normal = m.faces()[0].normal;
    m.erase(&[edge(&m, dvec3(500.0, 0.0, 0.0), dvec3(500.0, 800.0, 0.0))], &[]);
    assert_eq!(areas(&m), [800000.0], "MESH-012");
    assert_eq!(m.faces()[0].normal, normal);
    assert_eq!((m.vertices().len(), m.edges().len()), (4, 4), "MESH-013: the split sides heal");
    edge(&m, dvec3(0.0, 0.0, 0.0), dvec3(1000.0, 0.0, 0.0));
}

#[test]
fn mesh_012_merged_face_keeps_its_hole_and_leaves_empty_regions_empty() {
    let mut m = split_rect();
    // A hole in the left face whose own face is deleted.
    rect(&mut m, 100.0, 100.0, 300.0, 300.0);
    let inner = m.faces().iter().position(|f| f.holes.is_empty() && m.pos(f.outer[0].from).x < 400.0 && m.pos(f.outer[0].from).x > 50.0);
    m.erase(&[], &[FaceId(inner.expect("the face in the hole"))]);
    assert_eq!(areas(&m), [360000.0, 400000.0]);
    m.erase(&[edge(&m, dvec3(500.0, 0.0, 0.0), dvec3(500.0, 800.0, 0.0))], &[]);
    assert_eq!(areas(&m), [760000.0], "one face with the hole still empty");
}

#[test]
fn mesh_012_a_face_beside_an_empty_region_is_not_extended() {
    let mut m = split_rect();
    let right = m.faces().iter().position(|f| m.pos(f.outer[0].from).x > 400.0 && f.outer.iter().all(|h| m.pos(h.from).x >= 500.0));
    m.erase(&[], &[FaceId(right.expect("the right face"))]);
    m.erase(&[edge(&m, dvec3(500.0, 0.0, 0.0), dvec3(500.0, 800.0, 0.0))], &[]);
    assert!(m.faces().is_empty());
}

#[test]
fn mesh_013_edges_with_different_states_do_not_heal() {
    let mut m = split_rect();
    m.set_hidden(edge(&m, dvec3(0.0, 0.0, 0.0), dvec3(500.0, 0.0, 0.0)), true);
    m.erase(&[edge(&m, dvec3(500.0, 0.0, 0.0), dvec3(500.0, 800.0, 0.0))], &[]);
    assert_eq!((m.edges().len(), m.faces().len()), (5, 1));
}

#[test]
fn mesh_014_states_leave_geometry_alone_and_follow_splits() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 1000.0, 800.0);
    let before = m.clone();
    let bottom = edge(&m, dvec3(0.0, 0.0, 0.0), dvec3(1000.0, 0.0, 0.0));
    m.set_soft(bottom, true);
    m.set_hidden(edge(&m, dvec3(0.0, 0.0, 0.0), dvec3(0.0, 800.0, 0.0)), true);
    assert_eq!((m.vertices(), m.faces()), (before.vertices(), before.faces()));
    m.add_edge(dvec3(400.0, 0.0, 0.0), dvec3(400.0, 800.0, 0.0));
    assert!(m.edges()[edge(&m, dvec3(0.0, 0.0, 0.0), dvec3(400.0, 0.0, 0.0)).0].soft);
    assert!(m.edges()[edge(&m, dvec3(400.0, 0.0, 0.0), dvec3(1000.0, 0.0, 0.0)).0].soft);
    assert!(!m.edges()[edge(&m, dvec3(400.0, 0.0, 0.0), dvec3(400.0, 800.0, 0.0)).0].soft);
}

#[test]
fn undo_002_undo_and_redo_restore_exact_meshes() {
    let mut m = split_rect();
    let (mut h, before) = (History::default(), m.clone());
    m.erase(&[edge(&m, dvec3(500.0, 0.0, 0.0), dvec3(500.0, 800.0, 0.0))], &[]);
    let after = m.clone();
    h.commit("Erase", before.clone());
    assert_eq!(h.names(), (Some("Erase"), None), "UNDO-003");
    assert!(h.undo(|s| std::mem::replace(&mut m, s)));
    assert_eq!(m, before);
    assert!(!h.undo(|s| std::mem::replace(&mut m, s)));
    assert!(h.redo(|s| std::mem::replace(&mut m, s)));
    assert_eq!(m, after);
    assert!(h.undo(|s| std::mem::replace(&mut m, s)));
    h.commit("Line", m.clone());
    assert!(!h.redo(|s| std::mem::replace(&mut m, s)), "a new step discards redo");
}

#[test]
fn undo_004_keeps_the_last_hundred_steps() {
    let (mut h, mut m) = (History::default(), Mesh::new());
    for i in 0..150 {
        let before = m.clone();
        m.add_edge(dvec3(0.0, i as f64 * 10.0, 0.0), dvec3(100.0, i as f64 * 10.0, 0.0));
        h.commit("Line", before);
    }
    let steps = std::iter::from_fn(|| h.undo(|s| std::mem::replace(&mut m, s)).then_some(())).count();
    assert_eq!(steps, 100);
    assert_eq!(m.edges().len(), 50);
}
