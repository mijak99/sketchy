//! Tags, scenes and section planes in the model (docs/specs/tags-scenes-sections.md).

use glam::{DAffine3, DVec3, dvec3};
use sketchy_core::camera::{Camera, StandardView};
use sketchy_core::mesh::FaceId;
use sketchy_core::model::{Instance, Model, ROOT, Tag};
use sketchy_core::section::SectionPlane;
use sketchy_core::select::{Entity, transformed};
use sketchy_core::transform::Items;

/// A 1000 mm cube at the origin made into a group, with a group nested inside it.
fn cube() -> Model {
    let mut model = Model::default();
    let m = &mut model.defs[ROOT].mesh;
    let p = [(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0), (0.0, 0.0)];
    m.add_polyline(&p.map(|(x, y)| dvec3(x, y, 0.0)), None);
    m.push_pull(FaceId(0), 1000.0, false);
    let items = Items { faces: (0..6).map(FaceId).collect(), ..Default::default() };
    let k = model.make(ROOT, &items, "Group".into(), true);
    let d = model.defs[ROOT].instances[k].def;
    model.make(d, &Items::default(), "Inner".into(), true);
    model
}

// SCN-002
#[test]
fn scn_002_an_instance_on_a_hidden_tag_is_left_out_with_all_it_holds() {
    let mut model = cube();
    assert_eq!(model.visible(&[]).len(), 3);
    model.tags.push(Tag { name: model.new_tag_name("Tag"), visible: false });
    model.defs[ROOT].instances[0].tag = 1;
    assert_eq!(model.visible(&[]).len(), 1, "the group and the group inside it are hidden");
    assert_eq!(model.placements().len(), 3, "the Outliner still lists them");
    assert_eq!(model.visible(&[0]).len(), 3, "the group open for editing stays");
    assert_eq!(model.visible(&[0, 0]).len(), 3);
}

// SCN-001
#[test]
fn scn_001_untagged_comes_first_and_new_tags_take_free_names() {
    let mut model = Model::default();
    assert_eq!(model.tags, [Tag { name: "Untagged".into(), visible: true }]);
    for _ in 0..3 {
        let name = model.new_tag_name("Tag");
        model.tags.push(Tag { name, visible: true });
    }
    let names: Vec<&str> = model.tags.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Untagged", "Tag", "Tag1", "Tag2"]);
}

// SCN-007
#[test]
fn scn_007_the_active_plane_cuts_the_faces_it_crosses() {
    let mut model = cube();
    let id = model.new_id();
    let g = model.defs[ROOT].instances[0].def;
    model.defs[g].sections.push(SectionPlane { id, origin: dvec3(0.0, 400.0, 0.0), normal: DVec3::Y });
    model.defs[ROOT].instances[0].transform = DAffine3::from_translation(dvec3(5000.0, 0.0, 0.0));
    assert_eq!(model.active_plane(&model.visible(&[])), None, "no plane is active");
    model.active_section = Some((vec![0], id));
    let plane = model.active_plane(&model.visible(&[])).unwrap();
    assert_eq!((plane.origin, plane.normal), (dvec3(5000.0, 400.0, 0.0), DVec3::Y), "where its group places it");
    // A copy shares the plane's id; the path picks the copy activated.
    let copy = Instance { transform: DAffine3::from_translation(dvec3(9000.0, 0.0, 0.0)), ..model.defs[ROOT].instances[0].clone() };
    model.defs[ROOT].instances.push(copy);
    model.active_section = Some((vec![1], id));
    assert_eq!(model.active_plane(&model.visible(&[])).unwrap().origin, dvec3(9000.0, 400.0, 0.0));
    model.active_section = Some((vec![7], id));
    assert_eq!(model.active_plane(&model.visible(&[])).unwrap().origin, dvec3(5000.0, 400.0, 0.0), "a stale path falls back to the id");
    model.active_section = Some((vec![1], id));
    model.tags.push(Tag { name: "Option B".into(), visible: false });
    model.defs[ROOT].instances[1].tag = 1;
    assert_eq!(model.active_plane(&model.visible(&[])), None, "a hidden plane cuts nothing");
    model.defs[ROOT].instances.pop();
    model.active_section = Some((vec![0], id));
    let plane = model.active_plane(&model.visible(&[])).unwrap();
    assert!(plane.side(dvec3(0.0, 900.0, 0.0)) > 0.0 && plane.side(dvec3(0.0, 100.0, 0.0)) < 0.0, "the arrows' side stays");

    let cut = plane.cut(&model.defs[g].mesh, &model.defs[ROOT].instances[0].transform);
    assert!(cut.iter().flatten().all(|p| (p.y - 400.0).abs() < 1e-9), "cut edges lie in the plane");
    // The four side faces crossed make a square 1000 mm a side; a face's triangles may split its line.
    let length: f64 = cut.iter().map(|[a, b]| a.distance(*b)).sum();
    assert!((length - 4000.0).abs() < 1e-6, "{length}");
    let flat = SectionPlane { id, origin: DVec3::ZERO, normal: DVec3::Z };
    assert!(flat.cut(&model.defs[g].mesh, &DAffine3::IDENTITY).is_empty(), "a face in the plane is not cut");
    let tilted = SectionPlane { id, origin: dvec3(0.0, 0.0, 0.045), normal: dvec3(0.0, 1e-7, 1.0).normalize() };
    let cut = tilted.cut(&model.defs[g].mesh, &DAffine3::IDENTITY);
    assert!(cut.iter().flatten().all(|p| p.x >= -1e-9 && p.x <= 1000.0 + 1e-9 && p.y >= -1e-9 && p.y <= 1000.0 + 1e-9), "cut points stay on their edges: {cut:?}");
}

// SCN-008
#[test]
fn scn_008_move_and_reverse_a_section_plane() {
    let mut model = cube();
    let id = model.new_id();
    let root = &mut model.defs[ROOT];
    root.sections.push(SectionPlane { id, origin: DVec3::ZERO, normal: DVec3::X });
    let before = root.clone();
    let items = Items { sections: vec![0], ..Default::default() };
    let t = DAffine3::from_translation(dvec3(300.0, 0.0, 0.0)) * DAffine3::from_rotation_z(std::f64::consts::FRAC_PI_2);
    assert_eq!(root.transform(&items, &[t], false, false), Ok(true));
    let s = root.sections[0];
    assert!(s.origin.distance(dvec3(300.0, 0.0, 0.0)) < 1e-9 && s.normal.distance(DVec3::Y) < 1e-9 && s.id == id);
    assert!(transformed(&before, root, &items, &t, false).contains(&Entity::Section(0)), "it stays selected");
    assert_eq!(root.transform(&items, &[t], true, false), Ok(false), "a section plane is not copied");
    assert_eq!(root.sections.len(), 1);
}

// SCN-005
#[test]
fn scn_005_a_transition_moves_the_camera_between_views() {
    let from = Camera::default();
    let mut to = from;
    to.set_view(StandardView::Top);
    to.pan(dvec3(2000.0, 0.0, 0.0));
    to.perspective = false;
    assert_eq!(from.lerp(&to, 0.0), from);
    assert_eq!(from.lerp(&to, 1.0), to);
    let mid = from.lerp(&to, 0.5);
    assert!(mid.target.distance(dvec3(1000.0, 0.0, 0.0)) < 1e-9, "halfway");
    assert!(mid.up.dot(mid.forward()).abs() < 1e-9 && (mid.up.length() - 1.0).abs() < 1e-9);
    assert!(mid.perspective, "the projection switches at the end");
}
