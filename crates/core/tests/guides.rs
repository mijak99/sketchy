//! Guides in the model (docs/specs/guides.md).

use glam::{DAffine3, DVec3, dvec3};
use sketchy_core::guide::GuideItem;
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
