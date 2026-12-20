//! DXF import (docs/specs/dxf-import.md).

use dxf::enums::Units;
use dxf::entities::{Entity, EntityType, LwPolyline};
use dxf::tables::Layer;
use dxf::{Drawing, LwPolylineVertex, Point};
use glam::DVec3;
use sketchy_core::dxf_import::import;
use sketchy_core::model::{Model, ROOT};

fn point(x: f64, y: f64) -> Point {
    Point { x, y, z: 0.0 }
}

fn entity(specific: EntityType, layer: &str) -> Entity {
    let mut e = Entity::new(specific);
    e.common.layer = layer.to_owned();
    e
}

/// A drawing in `units` with `layers` (name, on) drawing `entities`, saved to bytes.
fn dxf(units: Units, layers: &[(&str, bool)], entities: Vec<Entity>) -> Vec<u8> {
    let mut drawing = Drawing::new();
    // R12, Drawing::new()'s default, writes no LWPOLYLINE and no $INSUNITS; meshar writes R2010.
    drawing.header.version = dxf::enums::AcadVersion::R2010;
    drawing.header.default_drawing_units = units;
    for &(name, on) in layers {
        let mut layer = Layer { name: name.to_owned(), ..Default::default() };
        layer.is_layer_on = on;
        drawing.add_layer(layer);
    }
    for e in entities {
        drawing.add_entity(e);
    }
    let mut bytes = Vec::new();
    drawing.save(&mut bytes).unwrap();
    bytes
}

fn rectangle(layer: &str, w: f64, h: f64) -> Entity {
    let mut poly = LwPolyline { flags: 1, ..Default::default() };
    for (x, y) in [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)] {
        poly.vertices.push(LwPolylineVertex { x, y, ..Default::default() });
    }
    entity(EntityType::LwPolyline(poly), layer)
}

// DXF-002, DXF-003, DXF-006
#[test]
fn dxf_002_dxf_003_a_metres_file_makes_one_face_from_a_closed_polyline() {
    let imported = import(&dxf(Units::Meters, &[("CUT", true)], vec![rectangle("CUT", 4.0, 3.0)]), "plan").unwrap();
    assert_eq!(imported.name, "plan");
    assert!(!imported.unitless);
    assert_eq!(imported.layers.len(), 1);
    let mesh = &imported.layers[0].mesh;
    let (lo, hi) = mesh.bounds().unwrap();
    assert_eq!((lo, hi), (DVec3::ZERO, DVec3::new(4000.0, 3000.0, 0.0)), "metres scale by 1000");
    assert_eq!(mesh.faces().len(), 1, "the closed loop forms one face");
    assert_eq!(mesh.edges().len(), 4);
    mesh.check().unwrap();

    let mut model = Model::default();
    imported.add_to(&mut model);
    let root = &model.defs[ROOT];
    assert_eq!(root.instances.len(), 1);
    let drawing = &model.defs[root.instances[0].def];
    assert!(drawing.group && drawing.name == "plan");
    assert_eq!(drawing.instances.len(), 1);
    let layer = &model.defs[drawing.instances[0].def];
    assert!(layer.group && layer.name == "CUT" && layer.mesh.faces().len() == 1);
}

// DXF-003
#[test]
fn dxf_003_units_scale_and_a_unitless_header_reads_as_millimetres() {
    let line = |units: Units, expect: f64| {
        let e = entity(EntityType::Line(dxf::entities::Line { p1: point(0.0, 0.0), p2: point(1.0, 0.0), ..Default::default() }), "0");
        let imported = import(&dxf(units, &[("0", true)], vec![e]), "x").unwrap();
        let (lo, hi) = imported.layers[0].mesh.bounds().unwrap();
        assert_eq!((hi - lo).x, expect, "{:?}", units);
        imported.unitless
    };
    assert!(!line(Units::Millimeters, 1.0));
    assert!(!line(Units::Centimeters, 10.0));
    assert!(!line(Units::Inches, 25.4));
    assert!(!line(Units::Feet, 304.8));
    assert!(line(Units::Unitless, 1.0), "unitless reads as millimetres");
    let miles = entity(EntityType::Line(dxf::entities::Line { p1: point(0.0, 0.0), p2: point(1.0, 0.0), ..Default::default() }), "0");
    assert!(import(&dxf(Units::Miles, &[("0", true)], vec![miles]), "x").unwrap_err().contains("unsupported unit"));
}

// DXF-004
#[test]
fn dxf_004_a_bulge_makes_an_arc_and_a_closed_polyline_closes() {
    // One vertex with a bulge of 1 is a half circle over a 2-long chord.
    let mut poly = LwPolyline { ..Default::default() };
    poly.vertices.push(LwPolylineVertex { x: 0.0, y: 0.0, bulge: 1.0, ..Default::default() });
    poly.vertices.push(LwPolylineVertex { x: 2.0, y: 0.0, ..Default::default() });
    let m = &import(&dxf(Units::Millimeters, &[("0", true)], vec![entity(EntityType::LwPolyline(poly), "0")]), "x").unwrap().layers[0].mesh;
    assert_eq!(m.curves().len(), 1, "the bulge segment is a curve");
    // A positive bulge is counter-clockwise: the arc turns about +Z, sweeping half a turn.
    assert!(m.curves()[0].sweep > 3.0, "{}", m.curves()[0].sweep);
    assert!(m.curves()[0].normal.abs_diff_eq(DVec3::Z, 1e-9), "{:?}", m.curves()[0].normal);
    assert_eq!(m.edges().len(), m.curves()[0].segments);

    // A closed polyline of three vertices draws the third edge back to the first.
    let mut poly = LwPolyline { flags: 1, ..Default::default() };
    for (x, y) in [(0.0, 0.0), (10.0, 0.0), (0.0, 10.0)] {
        poly.vertices.push(LwPolylineVertex { x, y, ..Default::default() });
    }
    let m = &import(&dxf(Units::Millimeters, &[("0", true)], vec![entity(EntityType::LwPolyline(poly), "0")]), "x").unwrap().layers[0].mesh;
    assert_eq!(m.faces().len(), 1, "the closed triangle is one face");
    assert_eq!(m.edges().len(), 3);
    m.check().unwrap();
}

// DXF-005
#[test]
fn dxf_005_arcs_wrap_and_circles_turn_fully() {
    // An end angle before the start adds 360: 350 to 10 sweeps 20 degrees.
    let e = entity(EntityType::Arc(dxf::entities::Arc::new(point(0.0, 0.0), 100.0, 350.0, 10.0)), "0");
    let m = &import(&dxf(Units::Millimeters, &[("0", true)], vec![e]), "x").unwrap().layers[0].mesh;
    let c = &m.curves()[0];
    assert!((c.sweep - 20.0f64.to_radians()).abs() < 1e-9, "{}", c.sweep.to_degrees());
    assert_eq!(c.segments, 2, "20 degrees is under one segment per turn, so at least 2");

    let e = entity(EntityType::Circle(dxf::entities::Circle::new(point(0.0, 0.0), 50.0)), "0");
    let m = &import(&dxf(Units::Millimeters, &[("0", true)], vec![e]), "x").unwrap().layers[0].mesh;
    let c = &m.curves()[0];
    assert!((c.sweep - std::f64::consts::TAU).abs() < 1e-9);
    assert_eq!(c.segments, 24);
    assert_eq!(m.edges().len(), 24);

    // An extruded arc is skipped under its type, next to a line that draws.
    let mut arc = dxf::entities::Arc::new(point(0.0, 0.0), 50.0, 0.0, 90.0);
    arc.normal = dxf::Vector { x: 1.0, y: 0.0, z: 0.0 };
    let imported = import(
        &dxf(
            Units::Millimeters,
            &[("0", true)],
            vec![entity(EntityType::Arc(arc), "0"), entity(EntityType::Line(dxf::entities::Line { p1: point(0.0, 0.0), p2: point(10.0, 0.0), ..Default::default() }), "0")],
        ),
        "x",
    )
    .unwrap();
    assert_eq!(imported.skipped.get("ARC").copied(), Some(1));
    assert!(imported.layers[0].mesh.curves().is_empty(), "only the line drew");
}

// DXF-005, DXF-008
#[test]
fn dxf_005_dxf_008_other_entities_are_skipped_and_counted() {
    let mut extruded = dxf::entities::Arc::new(point(0.0, 0.0), 50.0, 0.0, 90.0);
    extruded.normal = dxf::Vector { x: 0.0, y: 1.0, z: 0.0 };
    let entities = vec![
        entity(EntityType::Spline(dxf::entities::Spline::default()), "0"),
        entity(EntityType::Text(dxf::entities::Text::default()), "0"),
        entity(EntityType::Arc(extruded), "0"),
        // A line keeps the layer in the model, so the file does not fail as empty.
        entity(EntityType::Line(dxf::entities::Line { p1: point(0.0, 0.0), p2: point(10.0, 0.0), ..Default::default() }), "0"),
    ];
    let imported = import(&dxf(Units::Millimeters, &[("0", true)], entities), "x").unwrap();
    let skipped: Vec<(&str, usize)> = imported.skipped.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    assert_eq!(skipped, [("ARC", 1), ("SPLINE", 1), ("TEXT", 1)], "{:?}", imported.skipped);
}

// DXF-006
#[test]
fn dxf_006_four_lines_make_one_face_and_layers_do_not_merge() {
    // Four lines closing a 100 by 100 square on one layer.
    let corners = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];
    let line = |a: (f64, f64), b: (f64, f64), layer: &str| {
        entity(EntityType::Line(dxf::entities::Line { p1: point(a.0, a.1), p2: point(b.0, b.1), ..Default::default() }), layer)
    };
    let entities: Vec<Entity> = (0..4).map(|i| line(corners[i], corners[(i + 1) % 4], "0")).collect();
    let one = &import(&dxf(Units::Millimeters, &[("0", true)], entities), "x").unwrap().layers[0].mesh;
    assert_eq!(one.faces().len(), 1, "a closed loop of lines is one face");
    assert_eq!(one.edges().len(), 4);
    one.check().unwrap();

    // The same square on two layers stays two meshes.
    let entities: Vec<Entity> = ["0", "1"]
        .iter()
        .flat_map(|name| (0..4).map(move |i| line(corners[i], corners[(i + 1) % 4], name)))
        .collect();
    let imported = import(&dxf(Units::Millimeters, &[("0", true), ("1", true)], entities), "x").unwrap();
    assert_eq!(imported.layers.len(), 2);
    assert!(imported.layers.iter().all(|l| l.mesh.faces().len() == 1), "each layer keeps its own face");
}

// DXF-007
#[test]
fn dxf_007_layers_become_tags_in_the_file_order_and_an_off_layer_arrives_hidden() {
    // The layer table lists PHOTO_LINES first, but CUT draws first: tags follow the draw order.
    let imported = import(
        &dxf(
            Units::Millimeters,
            &[("PHOTO_LINES", false), ("CUT", true)],
            vec![rectangle("CUT", 10.0, 10.0), entity(EntityType::Line(dxf::entities::Line { p1: point(0.0, 0.0), p2: point(5.0, 5.0), ..Default::default() }), "PHOTO_LINES")],
        ),
        "plan",
    )
    .unwrap();
    let mut model = Model::default();
    imported.add_to(&mut model);
    assert_eq!(model.tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Untagged", "CUT", "PHOTO_LINES"], "the order the layers first drew");
    assert!(!model.tags[2].visible, "an off layer's tag is hidden");
    assert!(model.tags[1].visible);
    let root = &model.defs[ROOT];
    let drawing = &model.defs[root.instances[0].def];
    let names: Vec<&str> = drawing.instances.iter().map(|i| model.defs[i.def].name.as_str()).collect();
    assert_eq!(names, ["CUT", "PHOTO_LINES"], "sub-groups follow the draw order");

    // A second import reuses the tags and leaves their visibility alone.
    let mut hidden = model.clone();
    hidden.tags[1].visible = false;
    let again = import(
        &dxf(Units::Millimeters, &[("PHOTO_LINES", true), ("CUT", true)], vec![rectangle("CUT", 10.0, 10.0), entity(EntityType::Line(dxf::entities::Line { p1: point(0.0, 0.0), p2: point(5.0, 5.0), ..Default::default() }), "PHOTO_LINES")]),
        "plan2",
    )
    .unwrap();
    again.add_to(&mut hidden);
    assert_eq!(hidden.tags.len(), 3, "no new tags");
    assert!(!hidden.tags[1].visible && !hidden.tags[2].visible, "visibility stays as the user set it");
}

// DXF-009
#[test]
fn dxf_009_files_that_cannot_import() {
    assert!(import(b"not a drawing at all", "x.dxf").unwrap_err().contains("not a DXF drawing"));
    let empty = dxf(Units::Millimeters, &[("0", true)], Vec::new());
    assert!(import(&empty, "x.dxf").unwrap_err().contains("no entity sketchy reads"));
    // Only skipped entities: nothing drawn.
    let only = dxf(Units::Millimeters, &[("0", true)], vec![entity(EntityType::Text(dxf::entities::Text::default()), "0")]);
    assert!(import(&only, "x.dxf").unwrap_err().contains("no entity sketchy reads"));
}

