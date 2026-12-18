//! glTF import (docs/specs/gltf-import.md).

use glam::DVec3;
use sketchy_core::gltf_import::import;
use sketchy_core::mesh::Mesh;
use sketchy_core::model::{Model, ROOT};

/// One mesh node of a test file: triangles by index over `pos` in glTF's metres and Y up.
struct Node {
    name: Option<&'static str>,
    pos: Vec<[f32; 3]>,
    idx: Vec<u16>,
    /// glTF primitive mode; 4 is triangles.
    mode: u32,
    /// Extra members of the node's JSON, such as a translation.
    extra: &'static str,
    /// Members of a parent node holding this one; the parent, not this node, is in the scene when set.
    parent: &'static str,
}

fn node(name: Option<&'static str>, pos: &[[f32; 3]], idx: &[u16]) -> Node {
    Node { name, pos: pos.to_vec(), idx: idx.to_vec(), mode: 4, extra: "", parent: "" }
}

/// A glTF binary holding `nodes` as the default scene, then a node with no mesh.
fn glb(nodes: &[Node]) -> Vec<u8> {
    let (mut bin, mut views, mut accessors, mut meshes, mut json_nodes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (i, n) in nodes.iter().enumerate() {
        let start = bin.len();
        n.pos.iter().flatten().for_each(|x| bin.extend(x.to_le_bytes()));
        let split = bin.len();
        n.idx.iter().for_each(|x| bin.extend(x.to_le_bytes()));
        bin.resize(bin.len().next_multiple_of(4), 0);
        let min = (0..3).map(|k| n.pos.iter().map(|p| p[k]).fold(f32::MAX, f32::min)).collect::<Vec<_>>();
        let max = (0..3).map(|k| n.pos.iter().map(|p| p[k]).fold(f32::MIN, f32::max)).collect::<Vec<_>>();
        views.push(format!(r#"{{"buffer":0,"byteOffset":{start},"byteLength":{}}}"#, split - start));
        views.push(format!(r#"{{"buffer":0,"byteOffset":{split},"byteLength":{}}}"#, n.idx.len() * 2));
        accessors.push(format!(r#"{{"bufferView":{},"componentType":5126,"count":{},"type":"VEC3","min":{min:?},"max":{max:?}}}"#, 2 * i, n.pos.len()));
        accessors.push(format!(r#"{{"bufferView":{},"componentType":5123,"count":{},"type":"SCALAR"}}"#, 2 * i + 1, n.idx.len()));
        meshes.push(format!(r#"{{"primitives":[{{"attributes":{{"POSITION":{}}},"indices":{},"mode":{}}}]}}"#, 2 * i, 2 * i + 1, n.mode));
        let name = n.name.map_or(String::new(), |s| format!(r#""name":"{s}","#));
        json_nodes.push(format!(r#"{{{name}{}"mesh":{i}}}"#, n.extra.to_owned() + if n.extra.is_empty() { "" } else { "," }));
    }
    json_nodes.push(r#"{"name":"empty"}"#.into());
    let mut scene: Vec<String> = (0..json_nodes.len()).map(|i| i.to_string()).collect();
    for (i, n) in nodes.iter().enumerate().filter(|(_, n)| !n.parent.is_empty()) {
        json_nodes.push(format!(r#"{{"name":"parent",{},"children":[{i}]}}"#, n.parent));
        scene[i] = (json_nodes.len() - 1).to_string();
    }
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[{}]}}],"nodes":[{}],"meshes":[{}],"accessors":[{}],"bufferViews":[{}],"buffers":[{{"byteLength":{}}}]}}"#,
        scene.join(","), json_nodes.join(","), meshes.join(","), accessors.join(","), views.join(","), bin.len()
    )
    .into_bytes();
    json.resize(json.len().next_multiple_of(4), b' ');
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = [b"glTF".as_slice(), &2u32.to_le_bytes(), &(total as u32).to_le_bytes()].concat();
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(json);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(bin);
    out
}

/// Metres a side, a wall of two triangles standing in the file's XY plane, wound counter-clockwise seen from +Z.
fn wall(w: f32, h: f32) -> Node {
    node(Some("wall_00"), &[[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, h, 0.0], [0.0, h, 0.0]], &[0, 1, 2, 0, 2, 3])
}

fn mesh_of(bytes: &[u8]) -> Mesh {
    import(bytes).unwrap().groups.remove(0).1
}

fn bounds(m: &Mesh) -> (DVec3, DVec3) {
    m.bounds().unwrap()
}

// GLTF-001, GLTF-002, GLTF-006
#[test]
fn gltf_001_gltf_002_one_group_per_mesh_node_at_the_origin() {
    let nodes = [node(Some("floor"), &wall(1.0, 1.0).pos, &[0, 1, 2]), wall(4.0, 3.0), node(None, &wall(1.0, 1.0).pos, &[0, 1, 2])];
    let imported = import(&glb(&nodes)).unwrap();
    assert_eq!(imported.skipped, 0);
    let mut model = Model::default();
    imported.add_to(&mut model);
    let names: Vec<&str> = model.defs[ROOT].instances.iter().map(|i| model.defs[i.def].name.as_str()).collect();
    assert_eq!(names, ["floor", "wall_00", "Mesh#1"], "the node without a mesh adds none");
    assert!(model.defs[ROOT].instances.iter().all(|i| model.defs[i.def].group && i.transform == glam::DAffine3::IDENTITY));
    assert_eq!(model.placements().len(), 4);
}

// GLTF-002
#[test]
fn gltf_002_the_transforms_of_a_node_and_its_parents_apply() {
    let mut n = wall(1.0, 1.0);
    n.extra = r#""translation":[2,0,0]"#;
    let (lo, hi) = bounds(&mesh_of(&glb(&[n])));
    assert_eq!((lo.x, hi.x), (2000.0, 3000.0));
    // A parent scaled by 2 and moved, holding the node.
    let mut n = wall(1.0, 1.0);
    n.parent = r#""scale":[2,2,2],"translation":[0,0,5]"#;
    let (lo, hi) = bounds(&mesh_of(&glb(&[n])));
    assert_eq!((lo, hi), (DVec3::new(0.0, -5000.0, 0.0), DVec3::new(2000.0, -5000.0, 2000.0)));
}

// GLTF-003
#[test]
fn gltf_003_a_mirroring_node_keeps_faces_facing_out() {
    let mut n = wall(4.0, 3.0);
    n.extra = r#""scale":[-1,1,1]"#;
    let m = mesh_of(&glb(&[n]));
    assert_eq!(bounds(&m), (DVec3::new(-4000.0, 0.0, 0.0), DVec3::new(0.0, 0.0, 3000.0)));
    // Mirrored in X, the wall still faces the file's +Z, which is the model's -Y.
    assert!(m.faces()[0].normal.abs_diff_eq(-DVec3::Y, 1e-9), "{:?}", m.faces()[0].normal);
}

// GLTF-004
#[test]
fn gltf_004_a_turned_box_with_a_face_to_each_side_has_six_faces() {
    // Each side has its own four vertices, as meshar writes boxes; the box is turned off the axes
    // so every position is rounded to single precision.
    let (c, s) = (std::f32::consts::FRAC_PI_6.cos(), std::f32::consts::FRAC_PI_6.sin());
    let turn = |[x, y, z]: [f32; 3]| [c * x + s * z + 1.234, y + 0.567, -s * x + c * z + 2.345];
    let corner = |i: usize| [(i & 1) as f32 * 3.7, ((i >> 1) & 1) as f32 * 2.4, ((i >> 2) & 1) as f32 * 1.9];
    // Corner indices of each side, counter-clockwise seen from outside.
    let sides = [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
    let pos: Vec<[f32; 3]> = sides.iter().flatten().map(|&i| turn(corner(i))).collect();
    let idx: Vec<u16> = (0..6).flat_map(|k| [0, 1, 2, 0, 2, 3].map(|i| 4 * k + i)).collect();
    let m = mesh_of(&glb(&[node(Some("box_00_top"), &pos, &idx)]));
    assert_eq!((m.faces().len(), m.edges().len(), m.vertices().len()), (6, 12, 8));
    let centre = m.vertices().iter().map(|v| v.pos).sum::<DVec3>() / 8.0;
    for f in m.faces() {
        let on = m.pos(f.outer[0].from);
        assert!(f.normal.dot(on - centre) > 0.0, "every side faces out");
    }
}

// GLTF-004
#[test]
fn gltf_004_a_hole_in_a_face_turned_round_keeps_its_hole() {
    let p = |x: f32, y: f32| [x, y, 0.0];
    let pos = [p(0.0, 0.0), p(4.0, 0.0), p(4.0, 4.0), p(0.0, 4.0), p(1.0, 1.0), p(3.0, 1.0), p(3.0, 3.0), p(1.0, 3.0)];
    let idx = [0, 5, 1, 0, 4, 5, 1, 6, 2, 1, 5, 6, 2, 7, 3, 2, 6, 7, 3, 4, 0, 3, 7, 4];
    let m = mesh_of(&glb(&[node(None, &pos, &idx)]));
    assert_eq!((m.faces().len(), m.faces()[0].holes.len()), (1, 1));
    assert!(m.faces()[0].normal.abs_diff_eq(DVec3::Y, 1e-9));
}

// GLTF-005
#[test]
fn gltf_005_overlapping_triangles_and_looping_nodes_fail_or_import_without_crashing() {
    // A fan of coplanar triangles with a ninth laid over one of them.
    let mut pos = vec![[0.0, 0.0, 0.0]];
    pos.extend((0..8).map(|k| [(k as f32 * 0.785).cos(), (k as f32 * 0.785).sin(), 0.0]));
    let mut idx: Vec<u16> = (0..8).flat_map(|k| [0, 1 + k, 1 + (k + 1) % 8]).collect();
    idx.extend([0, 1, 5]);
    assert!(import(&glb(&[node(None, &pos, &idx)])).is_ok());
    // A node that is its own child.
    let mut n = wall(1.0, 1.0);
    n.extra = r#""children":[0]"#;
    assert!(import(&glb(&[n])).unwrap_err().contains("loop"));
    // A node listed as the child of two parents.
    let mut holder = wall(1.0, 1.0);
    holder.extra = r#""children":[0]"#;
    assert!(import(&glb(&[wall(1.0, 1.0), holder])).unwrap_err().contains("two parents"));
}

// GLTF-005
#[test]
fn gltf_005_indices_that_run_past_their_buffer_fail() {
    // The indices accessor claims more indices than its buffer view holds.
    let mut n = wall(1.0, 1.0);
    n.idx = vec![0, 1, 3];
    let mut bytes = glb(&[n]);
    let json_end = 20 + u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let json = String::from_utf8(bytes[20..json_end].to_vec()).unwrap();
    // Raise the indices accessor's count to one more than the view holds, keeping the JSON's length.
    let broken = json.replacen(r#""count":3,"type":"SCALAR""#, r#""count":9,"type":"SCALAR""#, 1);
    assert_ne!(json, broken);
    bytes.splice(20..json_end, broken.into_bytes());
    assert!(import(&bytes).unwrap_err().contains("binary chunk"));
}

// GLTF-005
#[test]
fn gltf_005_a_mesh_of_triangles_without_area_is_not_a_group() {
    let n = node(None, &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]], &[0, 1, 2]);
    assert!(import(&glb(&[n])).unwrap_err().contains("no triangle"));
}

// GLTF-003
#[test]
fn gltf_003_millimetres_with_z_up() {
    // A 4 m by 3 m wall standing in the file's XY plane faces +Z there: it lies in the model's XZ
    // plane, 3000 tall, facing -Y (the file's +Z is the model's -Y).
    let m = mesh_of(&glb(&[wall(4.0, 3.0)]));
    let (lo, hi) = bounds(&m);
    assert_eq!((lo, hi), (DVec3::ZERO, DVec3::new(4000.0, 0.0, 3000.0)));
    assert!(m.faces()[0].normal.abs_diff_eq(-DVec3::Y, 1e-9), "{:?}", m.faces()[0].normal);
    // A floor in the file's XZ plane, wound counter-clockwise seen from +Y, lies flat facing up.
    let floor = node(None, &[[0.0, 0.0, 0.0], [0.0, 0.0, 2.0], [3.0, 0.0, 2.0], [3.0, 0.0, 0.0]], &[0, 1, 2, 0, 2, 3]);
    let m = mesh_of(&glb(&[floor]));
    assert_eq!(bounds(&m), (DVec3::new(0.0, -2000.0, 0.0), DVec3::new(3000.0, 0.0, 0.0)));
    assert!(m.faces()[0].normal.abs_diff_eq(DVec3::Z, 1e-9));
}

// GLTF-004
#[test]
fn gltf_004_a_wall_of_two_triangles_is_one_face() {
    let m = mesh_of(&glb(&[wall(4.0, 3.0)]));
    assert_eq!((m.faces().len(), m.edges().len(), m.vertices().len()), (1, 4, 4));
    m.check().unwrap();
}

// GLTF-004
#[test]
fn gltf_004_vertices_on_a_straight_side_are_not_kept() {
    // The bottom side runs through a vertex at its middle.
    let n = node(None, &[[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 3.0, 0.0], [0.0, 3.0, 0.0]], &[0, 1, 4, 1, 2, 3, 1, 3, 4]);
    let m = mesh_of(&glb(&[n]));
    assert_eq!((m.faces().len(), m.edges().len()), (1, 4));
}

// GLTF-004
#[test]
fn gltf_004_a_hole_stays_a_hole() {
    // A 4 by 4 frame round a 2 by 2 opening: eight triangles.
    let p = |x: f32, y: f32| [x, y, 0.0];
    let pos = [p(0.0, 0.0), p(4.0, 0.0), p(4.0, 4.0), p(0.0, 4.0), p(1.0, 1.0), p(3.0, 1.0), p(3.0, 3.0), p(1.0, 3.0)];
    let idx = [0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7];
    let m = mesh_of(&glb(&[node(None, &pos, &idx)]));
    assert_eq!((m.faces().len(), m.edges().len()), (1, 8));
    assert_eq!(m.faces()[0].holes.len(), 1);
    assert!(!m.face_contains(sketchy_core::mesh::FaceId(0), DVec3::new(2000.0, 0.0, 2000.0)), "the opening is open");
    m.check().unwrap();
}

// GLTF-004
#[test]
fn gltf_004_faces_face_as_their_triangles_wind() {
    let mut n = wall(4.0, 3.0);
    n.idx = vec![0, 2, 1, 0, 3, 2];
    let m = mesh_of(&glb(&[n]));
    assert_eq!(m.faces().len(), 1);
    assert!(m.faces()[0].normal.abs_diff_eq(DVec3::Y, 1e-9), "{:?}", m.faces()[0].normal);
}

// GLTF-004
#[test]
fn gltf_004_triangles_at_an_angle_stay_apart() {
    // Two triangles sharing an edge, the second tilted up out of the first's plane.
    let n = node(None, &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 1.0]], &[0, 1, 2, 1, 3, 2]);
    let m = mesh_of(&glb(&[n]));
    assert_eq!((m.faces().len(), m.edges().len()), (2, 5));
}

// GLTF-004
#[test]
fn gltf_004_degenerate_triangles_are_left_out() {
    let mut n = wall(4.0, 3.0);
    // One repeats a vertex, one has its three on a line.
    n.pos.push([2.0, 0.0, 0.0]);
    n.idx.extend([4, 4, 1, 0, 1, 4]);
    let m = mesh_of(&glb(&[n]));
    assert_eq!((m.faces().len(), m.edges().len()), (1, 4));
}

// GLTF-005
#[test]
fn gltf_005_files_that_cannot_import() {
    let good = glb(&[wall(1.0, 1.0)]);
    assert!(import(b"{\"asset\":{\"version\":\"2.0\"}}").unwrap_err().contains("not a glTF binary"));
    assert!(import(&good[..good.len() - 10]).unwrap_err().contains("damaged"));
    let mut lines = wall(1.0, 1.0);
    lines.mode = 1;
    assert!(import(&glb(&[lines])).unwrap_err().contains("no triangle"));
}

// GLTF-005
#[test]
fn gltf_005_primitives_that_are_not_triangles_are_counted() {
    let mut points = wall(1.0, 1.0);
    points.mode = 0;
    let imported = import(&glb(&[wall(1.0, 1.0), points])).unwrap();
    assert_eq!((imported.groups.len(), imported.skipped), (1, 1));
}
