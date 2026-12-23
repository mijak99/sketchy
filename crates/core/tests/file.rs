//! The native document file (docs/specs/document-files.md).

use std::f64::consts::TAU;
use std::fs;
use std::path::PathBuf;

use glam::{DAffine3, DMat3, DVec3, dvec3};
use sketchy_core::guide::GuideItem;
use sketchy_core::file::{self, MAGIC, VERSION, decode, encode, read, recovery};
use sketchy_core::mesh::{Curve, EdgeId, FaceId, Mesh};
use sketchy_core::camera::Camera;
use sketchy_core::model::{Definition, Instance, Model, ROOT, Scene, SectionRef, Tag};
use sketchy_core::section::SectionPlane;
use sketchy_core::transform::Items;

/// A box with a hidden and a softened edge and a cylinder's circle on top, made into a component
/// placed twice, one turned and scaled, and a group nested inside the component.
fn model() -> Model {
    let mut model = Model::default();
    let m = &mut model.defs[ROOT].mesh;
    let p = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (0.0, 1000.0), (0.0, 0.0)];
    m.add_polyline(&p.map(|(x, y)| dvec3(x, y, 0.0)), None);
    m.push_pull(FaceId(0), 1000.0, false);
    let circle = Curve { centre: dvec3(1000.0, 500.0, 1000.0), normal: DVec3::Z, start: dvec3(300.0, 0.0, 0.0), sweep: TAU, segments: 24, polygon: false };
    m.add_polyline(&circle.points(), Some(circle));
    m.set_hidden(EdgeId(0), true);
    m.set_soft(EdgeId(1), true);
    let items = Items { edges: (0..m.edges().len()).map(EdgeId).collect(), faces: (0..m.faces().len()).map(FaceId).collect(), instances: vec![], ..Default::default() };
    let k = model.make(ROOT, &items, "Box#1".into(), false);
    let d = model.defs[ROOT].instances[k].def;
    let turned = DAffine3::from_translation(dvec3(3500.0, 0.1, -2.5)) * DAffine3::from_rotation_z(0.3) * DAffine3::from_scale(dvec3(1.5, 1.0, 0.7));
    model.defs[ROOT].instances.push(Instance { def: d, transform: turned, tag: 0 });
    let leg = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0), (0.0, 0.0)];
    model.defs[d].mesh.add_polyline(&leg.map(|(x, y)| dvec3(x, y, -300.0)), None);
    let leg_items = Items { faces: vec![FaceId(model.defs[d].mesh.faces().len() - 1)], ..Default::default() };
    model.make(d, &leg_items, "Group".into(), true);
    model
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sketchy-file-test-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

// FILE-005
#[test]
fn file_005_round_trip_preserves_the_model_exactly() {
    let model = model();
    let m = &model.defs[1].mesh;
    assert!(m.curves().len() == 1 && m.edges().iter().any(|e| e.hidden) && m.edges().iter().any(|e| e.soft) && m.edges().iter().any(|e| e.curve.is_some()));
    assert!(model.defs.len() == 3 && model.defs[2].group && model.defs[ROOT].instances.len() == 2);
    let back = decode(&encode(&model)).unwrap();
    assert_eq!(back, model);
    // Bit for bit, which PartialEq on f64 alone would not show for -0.0.
    assert_eq!(encode(&back), encode(&model));

    let path = temp("round-trip.sketchy");
    file::write(&path, &encode(&model)).unwrap();
    assert_eq!(read(&path).unwrap(), model);
    fs::remove_file(path).unwrap();
    assert_eq!(decode(&encode(&Model::default())).unwrap(), Model::default());
}

// FILE-005, SCN-009
#[test]
fn scn_009_tags_scenes_section_planes_and_the_camera_are_saved() {
    let mut model = model();
    model.tags.push(Tag { name: "Walls".into(), visible: false });
    model.defs[ROOT].instances[1].tag = 1;
    let id = model.new_id();
    model.defs[1].sections.push(SectionPlane { id, origin: dvec3(10.0, 0.5, -3.0), normal: DVec3::NEG_Y });
    model.active_section = Some((vec![0], id));
    let mut camera = Camera::default();
    camera.orbit(0.4, 0.2, true);
    model.scenes.push(Scene { name: "Scene 1".into(), camera, hidden: vec![1], section: Some((vec![0], id)) });
    model.camera = Some(camera);
    let back = decode(&encode(&model)).unwrap();
    assert_eq!(back, model);
    assert_eq!(encode(&back), encode(&model));
}

// GUIDE-002, FILE-005
#[test]
fn guide_002_guides_are_saved() {
    let mut model = model();
    model.defs[ROOT].guides = vec![GuideItem::Line { origin: dvec3(1.0, 2.0, -0.0), dir: DVec3::Y }, GuideItem::Point(dvec3(0.1, 0.2, 0.3))];
    model.defs[1].guides.push(GuideItem::Point(dvec3(4.0, 5.0, 6.0)));
    let back = decode(&encode(&model)).unwrap();
    assert_eq!(back, model);
    assert_eq!(encode(&back), encode(&model));
}

/// The model as format version 2 wrote it.
#[derive(serde::Serialize)]
struct ModelV2 {
    defs: Vec<DefV2>,
    versions: u64,
    tags: Vec<Tag>,
    scenes: Vec<Scene>,
    active_section: Option<SectionRef>,
    camera: Option<Camera>,
}
#[derive(serde::Serialize)]
struct DefV2 {
    name: String,
    group: bool,
    mesh: Mesh,
    instances: Vec<Instance>,
    sections: Vec<SectionPlane>,
    version: u64,
}

// GUIDE-002, FILE-004
#[test]
fn guide_002_version_2_files_still_open() {
    let mut model = Model::default();
    model.defs[ROOT].mesh.add_edge(DVec3::ZERO, dvec3(1000.0, 0.0, 0.0));
    model.defs[ROOT].sections.push(SectionPlane { id: 1, origin: DVec3::ZERO, normal: DVec3::Y });
    model.tags.push(Tag { name: "Walls".into(), visible: false });
    model.active_section = Some((vec![], 1));
    model.camera = Some(Camera::default());
    let root = model.defs[ROOT].clone();
    let old = ModelV2 {
        defs: vec![DefV2 { name: root.name, group: root.group, mesh: root.mesh, instances: root.instances, sections: root.sections, version: 0 }],
        versions: 0,
        tags: model.tags.clone(),
        scenes: vec![],
        active_section: model.active_section.clone(),
        camera: model.camera,
    };
    let header = [MAGIC.as_slice(), &2u32.to_le_bytes()].concat();
    let back = decode(&postcard::to_extend(&old, header).unwrap()).unwrap();
    assert_eq!(back, model);
    assert!(back.defs[ROOT].guides.is_empty());
}

/// The model as format version 3 wrote it.
#[derive(serde::Serialize)]
struct ModelV3 {
    defs: Vec<Definition>,
    versions: u64,
    tags: Vec<Tag>,
    scenes: Vec<Scene>,
    active_section: Option<SectionRef>,
    camera: Option<Camera>,
}

// AXES-004, FILE-004
#[test]
fn axes_004_version_3_files_still_open() {
    let mut model = Model::default();
    model.defs[ROOT].mesh.add_edge(DVec3::ZERO, dvec3(1000.0, 0.0, 0.0));
    model.defs[ROOT].guides.push(GuideItem::Point(dvec3(1.0, 2.0, 3.0)));
    model.camera = Some(Camera::default());
    let old = ModelV3 { defs: model.defs.clone(), versions: 0, tags: model.tags.clone(), scenes: vec![], active_section: None, camera: model.camera };
    let header = [MAGIC.as_slice(), &3u32.to_le_bytes()].concat();
    let back = decode(&postcard::to_extend(&old, header).unwrap()).unwrap();
    assert_eq!(back, model);
    assert_eq!(back.axes, DAffine3::IDENTITY);
}

// AXES-004, FILE-005
#[test]
fn axes_004_axes_are_saved_and_checked() {
    let mut model = model();
    model.axes = DAffine3::from_translation(dvec3(10.0, -20.0, 0.5)) * DAffine3::from_rotation_z(0.3) * DAffine3::from_rotation_x(0.7);
    let back = decode(&encode(&model)).unwrap();
    assert_eq!(back, model);
    assert_eq!(encode(&back), encode(&model));

    let mirrored = DMat3::from_cols(DVec3::Y, DVec3::X, DVec3::Z);
    let skewed = DMat3::from_cols(DVec3::X, dvec3(0.6, 0.8, 0.0), DVec3::Z);
    for m in [DMat3::from_diagonal(DVec3::splat(2.0)), skewed, mirrored, DMat3::ZERO, DMat3::from_diagonal(DVec3::splat(f64::NAN))] {
        model.axes = DAffine3::from_mat3(m);
        assert_eq!(decode(&encode(&model)).unwrap_err(), "damaged: its axes are not orthonormal", "{m}");
    }
    model.axes = DAffine3::from_translation(DVec3::splat(f64::INFINITY));
    assert!(decode(&encode(&model)).is_err());
}

// FILE-004
#[test]
fn file_004_header_and_versions() {
    let bytes = encode(&model());
    assert_eq!(&bytes[..8], b"SKETCHY\0");
    assert_eq!(bytes[8..12], 4u32.to_le_bytes());
    assert_eq!((MAGIC, VERSION), (b"SKETCHY\0", 4));

    let mut newer = bytes.clone();
    newer[8..12].copy_from_slice(&(VERSION + 1).to_le_bytes());
    let e = decode(&newer).unwrap_err();
    assert!(e.contains("version 5") && e.contains("up to version 4") && e.contains("newer sketchy"), "{e}");

    assert_eq!(decode(b"PK\x03\x04 a zip file").unwrap_err(), "not a sketchy document");
    assert!(decode(&bytes[..10]).unwrap_err().starts_with("damaged"));
    assert!(decode(&bytes[..bytes.len() - 1]).unwrap_err().starts_with("damaged"), "truncated");
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(decode(&longer).unwrap_err().contains("bytes after"));
    let mut zero = bytes.clone();
    zero[8..12].copy_from_slice(&0u32.to_le_bytes());
    assert!(decode(&zero).unwrap_err().starts_with("damaged"));
}

// FILE-004
#[test]
fn file_004_references_that_lead_nowhere_are_refused() {
    let mut missing = model();
    missing.defs[ROOT].instances.push(Instance { def: 99, transform: DAffine3::IDENTITY, tag: 0 });
    assert!(decode(&encode(&missing)).unwrap_err().contains("definition 99"));

    let mut cycle = model();
    cycle.defs[2].instances.push(Instance { def: 1, transform: DAffine3::IDENTITY, tag: 0 });
    assert!(decode(&encode(&cycle)).unwrap_err().contains("inside itself"));

    let mut untagged = model();
    untagged.defs[ROOT].instances[0].tag = 7;
    assert!(decode(&encode(&untagged)).unwrap_err().contains("tag that is not there"));
    let mut scene = model();
    scene.scenes.push(Scene { name: "Scene 1".into(), camera: Camera::default(), hidden: vec![3], section: None });
    assert!(decode(&encode(&scene)).unwrap_err().contains("hides a tag"));

    // A mesh whose edge ends at a vertex that is not there, written through mirrors of format version 1's types.
    let doc = |end: usize| {
        let v = |x: f64, e: Vec<usize>| V { pos: [x, 0.0, 0.0], edges: e };
        let edge = E { ends: [0, end], faces: vec![], hidden: false, soft: false, curve: None };
        let mesh = M { vertices: vec![v(0.0, vec![0]), v(1000.0, vec![0])], edges: vec![edge], faces: vec![], curves: vec![] };
        let def = D { name: "Model".into(), group: false, mesh, instances: vec![], version: 0 };
        let mut bytes = [MAGIC.as_slice(), &1u32.to_le_bytes()].concat();
        bytes.extend(postcard::to_allocvec(&Doc { defs: vec![def], versions: 0 }).unwrap());
        decode(&bytes)
    };
    assert_eq!(doc(1).unwrap().defs[ROOT].mesh.edges().len(), 1, "the mirrors match format version 1");
    let v1 = doc(1).unwrap();
    assert!(v1.tags.len() == 1 && v1.scenes.is_empty() && v1.camera.is_none(), "a version 1 file opens with Untagged only");
    assert_eq!(doc(5).unwrap_err(), "damaged: definition 0's mesh refers to an element that is not there");
}

#[derive(serde::Serialize)]
struct V {
    pos: [f64; 3],
    edges: Vec<usize>,
}
#[derive(serde::Serialize)]
struct E {
    ends: [usize; 2],
    faces: Vec<usize>,
    hidden: bool,
    soft: bool,
    curve: Option<usize>,
}
#[derive(serde::Serialize)]
struct M {
    vertices: Vec<V>,
    edges: Vec<E>,
    faces: Vec<()>,
    curves: Vec<()>,
}
#[derive(serde::Serialize)]
struct D {
    name: String,
    group: bool,
    mesh: M,
    instances: Vec<()>,
    version: u64,
}
#[derive(serde::Serialize)]
struct Doc {
    defs: Vec<D>,
    versions: u64,
}

// FILE-006
#[test]
fn file_006_save_is_atomic() {
    let path = temp("atomic.sketchy");
    file::write(&path, b"first").unwrap();
    file::write(&path, &encode(&model())).unwrap();
    assert_eq!(read(&path).unwrap(), model(), "a save replaces the file");
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    assert!(!PathBuf::from(&tmp).exists(), "no temporary file is left");

    // A save that cannot write its temporary file leaves the previous file as it was.
    fs::create_dir_all(&tmp).unwrap();
    assert!(file::write(&path, b"second").is_err());
    assert_eq!(read(&path).unwrap(), model());
    fs::remove_dir(&tmp).unwrap();

    // A save whose rename fails, here over a folder, removes its temporary file.
    let folder = temp("folder.sketchy");
    fs::create_dir_all(folder.join("inside")).unwrap();
    assert!(file::write(&folder, b"x").is_err());
    let mut folder_tmp = folder.as_os_str().to_owned();
    folder_tmp.push(".tmp");
    assert!(!PathBuf::from(folder_tmp).exists() && folder.join("inside").is_dir());

    // A save into a folder that is not there fails and creates nothing.
    let nowhere = temp("missing").join("folder").join("x.sketchy");
    assert!(file::write(&nowhere, b"x").is_err());
    assert!(!temp("missing").join("folder").exists());
    fs::remove_dir_all(folder).unwrap();
    fs::remove_file(path).unwrap();
}

// FILE-008
#[test]
fn file_008_recovery_copy_beside_the_document() {
    let path = PathBuf::from("projects").join("house.sketchy");
    assert_eq!(recovery(&path), PathBuf::from("projects").join("AutoSave_house.sketchy"));
}
