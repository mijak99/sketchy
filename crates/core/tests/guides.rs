//! Guides in the model (docs/specs/guides.md).

use glam::{DAffine3, DVec3, dvec3};
use sketchy_core::guide::{GuideItem, angle_line, offset_end, tape_line};
use sketchy_core::model::{Definition, Instance, Model, ROOT};
use sketchy_core::section::SectionPlane;

// GUIDE-001
#[test]
fn guide_001_guides_move_and_scale_with_their_definition() {
    let line = GuideItem::Line { origin: dvec3(1.0, 2.0, 3.0), dir: DVec3::X };
    let moved = line.mapped(&DAffine3::from_translation(dvec3(10.0, 20.0, 30.0)));
    assert_eq!(moved, GuideItem::Line { origin: dvec3(11.0, 22.0, 33.0), dir: DVec3::X });
    let double = DAffine3::from_scale(DVec3::splat(2.0));
    assert_eq!(line.mapped(&double), GuideItem::Line { origin: dvec3(2.0, 4.0, 6.0), dir: DVec3::X }, "the direction stays a unit vector");

    let mut def = Definition::default();
    def.mesh.add_edge(DVec3::ZERO, dvec3(1000.0, 0.0, 0.0));
    def.sections.push(SectionPlane { id: 1, origin: dvec3(0.0, 100.0, 0.0), normal: DVec3::Y });
    def.guides.push(GuideItem::Point(dvec3(5.0, 6.0, 7.0)));
    let def = def.mapped(&double);
    assert!(def.mesh.vertices().iter().any(|v| v.pos == dvec3(2000.0, 0.0, 0.0)));
    assert_eq!(def.sections[0].origin, dvec3(0.0, 200.0, 0.0));
    assert_eq!(def.guides, [GuideItem::Point(dvec3(10.0, 12.0, 14.0))]);
}

// GUIDE-001
#[test]
fn guide_001_explode_moves_guides_into_the_parent() {
    let mut model = Model::default();
    model.defs.push(Definition { name: "Group".into(), group: true, guides: vec![GuideItem::Point(dvec3(1.0, 0.0, 0.0))], ..Default::default() });
    model.defs[ROOT].instances.push(Instance { def: 1, transform: DAffine3::from_translation(dvec3(0.0, 50.0, 0.0)), tag: 0 });
    model.explode(ROOT, 0);
    assert_eq!(model.defs[ROOT].guides, [GuideItem::Point(dvec3(1.0, 50.0, 0.0))]);
}

// GUIDE-007
#[test]
fn guide_007_a_guide_line_parallel_to_an_edge_or_through_two_points() {
    let end = offset_end(DVec3::ZERO, Some(DVec3::X), dvec3(700.0, 300.0, 50.0));
    assert_eq!(end, dvec3(0.0, 300.0, 50.0));
    assert_eq!(offset_end(DVec3::ZERO, None, dvec3(700.0, 300.0, 50.0)), dvec3(700.0, 300.0, 50.0));
    let up = dvec3(0.0, 300.0, 0.0);
    assert_eq!(tape_line(DVec3::ZERO, Some(DVec3::X), up), Some(GuideItem::Line { origin: up, dir: DVec3::X }));
    let top = dvec3(0.0, 0.0, 1000.0);
    assert_eq!(tape_line(DVec3::ZERO, None, top), Some(GuideItem::Line { origin: top, dir: DVec3::Z }));
    assert_eq!(tape_line(top, Some(DVec3::X), top), None);
}

// GUIDE-010
#[test]
fn guide_010_a_guide_line_at_an_angle() {
    let dir = |normal, degrees: f64| match angle_line(DVec3::ONE, normal, DVec3::X * 700.0, degrees.to_radians()) {
        GuideItem::Line { origin: DVec3::ONE, dir } => dir,
        g => panic!("{g:?}"),
    };
    assert!(dir(DVec3::Z, 90.0).distance(DVec3::Y) < 1e-9);
    assert!(dir(DVec3::NEG_Z, 45.0).distance(dvec3(1.0, -1.0, 0.0).normalize()) < 1e-9);
}
