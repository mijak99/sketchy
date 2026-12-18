//! Groups and components in the document (docs/specs/groups-components.md).

use glam::{DAffine3, dvec3};
use sketchy_core::camera::{Camera, StandardView};
use sketchy_core::inference::{Engine, Kind, MeshIndex, Placed, Probe};
use sketchy_core::mesh::{FaceId, Mesh};
use sketchy_core::model::{Model, ROOT};
use sketchy_core::transform::Items;

fn rect(m: &mut Mesh, x0: f64, x1: f64) {
    let p = [(x0, 0.0), (x1, 0.0), (x1, 800.0), (x0, 800.0), (x0, 0.0)];
    m.add_polyline(&p.map(|(x, y)| dvec3(x, y, 0.0)), None);
}

/// Two rectangles side by side sharing an edge, the left one made into a definition.
fn grouped(group: bool) -> (Model, usize) {
    let mut model = Model::default();
    let m = &mut model.defs[ROOT].mesh;
    rect(m, 0.0, 1000.0);
    rect(m, 1000.0, 2000.0);
    let left = (0..2).map(FaceId).find(|&f| m.faces()[f.0].outer.iter().all(|h| m.pos(h.from).x <= 1000.0)).unwrap();
    let i = model.make(ROOT, &Items { faces: vec![left], ..Default::default() }, "Component#1".into(), group);
    (model, i)
}

fn face_at_x(m: &Mesh, x: f64) -> bool {
    m.faces().iter().any(|f| f.outer.iter().all(|h| (m.pos(h.from).x - x).abs() <= 1000.0) && f.outer.iter().any(|h| m.pos(h.from).x == x))
}

// GRP-001, GRP-002
#[test]
fn grp_001_make_moves_the_selection_into_a_new_definition() {
    let (model, i) = grouped(true);
    let root = &model.defs[ROOT];
    let d = root.instances[i].def;
    assert_eq!(root.instances[i].transform, DAffine3::IDENTITY);
    assert!(model.defs[d].group && model.defs[d].name == "Component#1");
    assert_eq!((model.defs[d].mesh.faces().len(), model.defs[d].mesh.edges().len()), (1, 4));
    assert!(face_at_x(&model.defs[d].mesh, 0.0));
    // The shared edge stays with the face left behind.
    assert_eq!((root.mesh.faces().len(), root.mesh.edges().len()), (1, 4));
    assert!(face_at_x(&root.mesh, 2000.0));
    assert_eq!(model.placements().len(), 2);
}

// GRP-003
#[test]
fn grp_003_geometry_in_different_definitions_never_merges() {
    let (mut model, i) = grouped(true);
    let d = model.defs[ROOT].instances[i].def;
    let group = model.defs[d].mesh.clone();
    // An edge across both rectangles splits only the top level's.
    model.defs[ROOT].mesh.add_edge(dvec3(500.0, -100.0, 0.0), dvec3(500.0, 900.0, 0.0));
    model.defs[ROOT].mesh.add_edge(dvec3(-100.0, 400.0, 0.0), dvec3(2100.0, 400.0, 0.0));
    assert_eq!(model.defs[d].mesh, group);
    assert_eq!(model.defs[ROOT].mesh.faces().len(), 2, "the right rectangle is split in two");
}

// GRP-006, GRP-009
#[test]
fn grp_006_editing_a_definition_changes_every_instance() {
    let (mut model, i) = grouped(false);
    let up = DAffine3::from_translation(dvec3(0.0, 0.0, 3000.0));
    let root = &mut model.defs[ROOT];
    assert_eq!(root.transform(&Items { instances: vec![i], ..Default::default() }, &[up], true, false), Ok(true));
    assert_eq!(root.instances.len(), 2);
    assert_eq!(root.instances[0].def, root.instances[1].def, "a copy is another instance of the definition");
    let d = root.instances[0].def;
    assert_eq!(model.instances_of(d), 2);
    model.defs[d].mesh.add_edge(dvec3(0.0, 400.0, 0.0), dvec3(1000.0, 400.0, 0.0));
    let tops: Vec<f64> = model.placements().iter().filter(|p| p.def == d).map(|p| p.transform.transform_point3(dvec3(0.0, 400.0, 0.0)).z).collect();
    assert_eq!(tops, [0.0, 3000.0]);
    assert_eq!(model.defs[d].mesh.faces().len(), 2, "both instances show the split face");
}

// GRP-009
#[test]
fn grp_009_moving_an_instance_changes_its_transform_not_its_mesh() {
    let (mut model, i) = grouped(true);
    let d = model.defs[ROOT].instances[i].def;
    let mesh = model.defs[d].mesh.clone();
    let t = DAffine3::from_translation(dvec3(500.0, 0.0, 0.0));
    model.defs[ROOT].transform(&Items { instances: vec![i], ..Default::default() }, &[t], false, false).unwrap();
    assert_eq!(model.defs[ROOT].instances[i].transform, t);
    assert_eq!(model.defs[d].mesh, mesh);
}

// GRP-007
#[test]
fn grp_007_make_unique_gives_an_instance_its_own_definition() {
    let (mut model, i) = grouped(false);
    let up = DAffine3::from_translation(dvec3(0.0, 0.0, 3000.0));
    model.defs[ROOT].transform(&Items { instances: vec![i], ..Default::default() }, &[up], true, false).unwrap();
    let d = model.defs[ROOT].instances[1].def;
    model.make_unique(ROOT, 1);
    let u = model.defs[ROOT].instances[1].def;
    assert_ne!(u, d);
    assert_eq!(model.defs[u].name, "Component#1#1");
    assert_eq!((model.instances_of(d), model.instances_of(u)), (1, 1));
    model.defs[u].mesh.add_edge(dvec3(0.0, 400.0, 0.0), dvec3(1000.0, 400.0, 0.0));
    assert_eq!(model.defs[d].mesh.faces().len(), 1, "the other instance is unchanged");
}

// GRP-008
#[test]
fn grp_008_explode_puts_the_geometry_and_instances_back_in_the_parent() {
    let (mut model, i) = grouped(true);
    let d = model.defs[ROOT].instances[i].def;
    // A nested group inside, then the outer one lifted up.
    let small = { let m = &mut model.defs[d].mesh; m.add_edge(dvec3(100.0, 100.0, 0.0), dvec3(200.0, 100.0, 0.0)); m.edges().len() - 1 };
    model.make(d, &Items { edges: vec![sketchy_core::mesh::EdgeId(small)], ..Default::default() }, "Group".into(), true);
    let up = DAffine3::from_translation(dvec3(0.0, 0.0, 500.0));
    model.defs[ROOT].instances[i].transform = up;
    let facing = model.defs[d].mesh.faces()[0].normal;
    model.explode(ROOT, i);
    let root = &model.defs[ROOT];
    assert_eq!(root.instances.len(), 1);
    assert_eq!(root.instances[0].transform, up, "the nested group keeps its place");
    let raised: Vec<_> = root.mesh.faces().iter().filter(|f| f.outer.iter().all(|h| root.mesh.pos(h.from).z == 500.0)).collect();
    assert_eq!(raised.len(), 1);
    assert_eq!(raised[0].normal, facing, "the face keeps the way it faces");
    assert_eq!(root.mesh.faces().len(), 2);
}

// GRP-005: a mirrored mesh keeps its fronts, and maps back exactly enough.
#[test]
fn grp_005_mapping_a_mesh_keeps_its_fronts() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 1000.0);
    let n = m.faces()[0].normal;
    let mirror = DAffine3::from_scale(dvec3(-1.0, 1.0, 1.0));
    let mm = m.mapped(&mirror);
    assert_eq!(mm.faces()[0].normal, n);
    assert!(mm.check().is_ok());
    let t = DAffine3::from_scale_rotation_translation(dvec3(2.0, 2.0, 2.0), glam::DQuat::from_rotation_z(0.3), dvec3(10.0, 20.0, 30.0));
    let back = m.mapped(&t).mapped(&t.inverse());
    assert!(m.vertices().iter().zip(back.vertices()).all(|(a, b)| a.pos.distance(b.pos) < 1e-9));
}

// GRP-010
#[test]
fn grp_010_inference_snaps_to_points_of_placed_instances() {
    let mut m = Mesh::new();
    rect(&mut m, 0.0, 1000.0);
    let index = MeshIndex::new(&m);
    let empty = (Mesh::new(), MeshIndex::default());
    let t = DAffine3::from_translation(dvec3(5000.0, 0.0, 0.0)) * DAffine3::from_rotation_z(std::f64::consts::FRAC_PI_2);
    let parts = [Placed::new(&empty.0, &empty.1), Placed { mesh: &m, index: &index, transform: t }];
    let mut c = Camera::default();
    c.set_view(StandardView::Top);
    let corner = t.transform_point3(dvec3(1000.0, 800.0, 0.0));
    let probe = Probe { camera: &c, aspect: 1.5, height_px: 900.0, ndc: c.project(corner + dvec3(3.0, 2.0, 0.0), 1.5) };
    let inf = Engine::default().infer(&parts, &probe, 0.0);
    assert_eq!(inf.kind, Kind::Endpoint);
    assert!(inf.point.distance(corner) < 1e-9, "{}", inf.point);
    let inside = t.transform_point3(dvec3(500.0, 400.0, 0.0));
    let probe = Probe { ndc: c.project(inside, 1.5), ..probe };
    let inf = Engine::default().infer(&parts, &probe, 0.0);
    assert_eq!(inf.kind, Kind::OnFace);
}

// GRP-013
#[test]
fn grp_013_a_snapshot_swaps_definitions_back() {
    let (mut model, _) = grouped(true);
    let before = model.clone();
    let snap = model.snapshot(&[ROOT]);
    model.explode(ROOT, 0);
    let after = model.defs[ROOT].clone();
    let redo = model.swap(snap);
    assert_eq!(model.defs[ROOT], before.defs[ROOT]);
    model.swap(redo);
    assert_eq!(model.defs[ROOT], after);
}
