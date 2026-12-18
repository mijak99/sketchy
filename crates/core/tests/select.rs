//! What the Select and Lasso tools pick (docs/specs/selection.md).

use glam::{DAffine3, DVec2, dvec3};
use sketchy_core::camera::{Camera, StandardView};
use sketchy_core::mesh::{EdgeId, FaceId, Mesh};
use sketchy_core::select::{Entity, all, connected, with_neighbours, within};

fn rect(m: &mut Mesh, x0: f64, y0: f64, x1: f64, y1: f64) {
    let p = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| dvec3(x, y, 0.0));
    for i in 0..4 {
        m.add_edge(p[i], p[(i + 1) % 4]);
    }
}

/// The vertical edge at `x`.
fn edge_at_x(m: &Mesh, x: f64) -> Entity {
    let i = m.edges().iter().position(|e| e.ends.iter().all(|&v| m.pos(v).x == x)).expect("vertical edge");
    Entity::Edge(EdgeId(i))
}

#[test]
fn sel_004_window_and_crossing_boxes() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 1000.0, 800.0);
    let mut cam = Camera::default();
    cam.set_view(StandardView::Top);
    let aspect = 1.5;
    let corners = [(-100.0, -100.0), (500.0, -100.0), (500.0, 900.0), (-100.0, 900.0)];
    let poly: Vec<DVec2> = corners.iter().map(|&(x, y)| cam.project(dvec3(x, y, 0.0), aspect)).collect();
    assert_eq!(within(&m, &DAffine3::IDENTITY, &cam, aspect, &poly, false), [edge_at_x(&m, 0.0)]);
    let mut crossing = within(&m, &DAffine3::IDENTITY, &cam, aspect, &poly, true);
    crossing.sort();
    assert_eq!(crossing.len(), 4);
    assert!(crossing.contains(&Entity::Face(FaceId(0))) && !crossing.contains(&edge_at_x(&m, 1000.0)));
    // A crossing box inside the face picks the face alone.
    let small: Vec<DVec2> = [(400.0, 300.0), (600.0, 300.0), (600.0, 500.0), (400.0, 500.0)]
        .iter()
        .map(|&(x, y)| cam.project(dvec3(x, y, 0.0), aspect))
        .collect();
    assert_eq!(within(&m, &DAffine3::IDENTITY, &cam, aspect, &small, true), [Entity::Face(FaceId(0))]);
    assert!(within(&m, &DAffine3::IDENTITY, &cam, aspect, &small, false).is_empty());
    // Hidden edges are never picked.
    let Entity::Edge(left) = edge_at_x(&m, 0.0) else { unreachable!() };
    m.set_hidden(left, true);
    assert!(within(&m, &DAffine3::IDENTITY, &cam, aspect, &poly, false).is_empty());
}

#[test]
fn sel_004_crossing_clips_edges_behind_the_eye() {
    let mut m = Mesh::new();
    let cam = Camera::default();
    let behind = cam.eye - cam.forward() * 1000.0;
    m.add_edge(behind, cam.target);
    let whole: Vec<DVec2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| DVec2::new(x, y)).to_vec();
    assert_eq!(within(&m, &DAffine3::IDENTITY, &cam, 1.5, &whole, true).len(), 1);
    assert!(within(&m, &DAffine3::IDENTITY, &cam, 1.5, &whole, false).is_empty());
}

#[test]
fn sel_005_double_and_triple_click_picks() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 1000.0, 800.0);
    rect(&mut m, 2000.0, 0.0, 3000.0, 800.0);
    let face = Entity::Face(FaceId(0));
    let picked = with_neighbours(&m, face);
    assert_eq!(picked.len(), 5);
    assert!(picked.iter().all(|e| *e == face || matches!(e, Entity::Edge(x) if m.edges()[x.0].faces == [FaceId(0)])));
    let edge = edge_at_x(&m, 0.0);
    assert_eq!(with_neighbours(&m, edge), [edge, face]);
    let mut c = connected(&m, edge);
    c.sort();
    let mut expected = with_neighbours(&m, face);
    expected.sort();
    assert_eq!(c, expected, "only the rectangle connected to the edge");
}

#[test]
fn sel_007_select_all_skips_hidden_edges() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 0.0, 1000.0, 800.0);
    assert_eq!(all(&m).len(), 5);
    m.set_hidden(EdgeId(0), true);
    assert_eq!(all(&m).len(), 4);
}
