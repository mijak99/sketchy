//! DXF export of section cuts (docs/specs/dxf-export.md).

use std::io::Cursor;

use dxf::Drawing;
use dxf::entities::EntityType;
use dxf::enums::{AcadVersion, Units};
use glam::{DAffine3, DVec3, dvec3};
use sketchy_core::dxf_export::export;
use sketchy_core::dxf_import::import;
use sketchy_core::mesh::{EdgeId, FaceId, Mesh};
use sketchy_core::model::{Definition, Instance, Model, ROOT, Tag};
use sketchy_core::section::SectionPlane;

/// A box from `lo`, `w` by `d` by `h`.
fn block(m: &mut Mesh, lo: DVec3, w: f64, d: f64, h: f64) {
    let p = [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d), (0.0, 0.0)];
    m.add_polyline(&p.map(|(x, y)| lo + dvec3(x, y, 0.0)), None);
    let f = FaceId(m.faces().len() - 1);
    m.push_pull(f, h, false);
    let (_, hi) = m.bounds().unwrap();
    assert!((hi.z - (lo.z + h)).abs() < 1e-9, "the box stands up: {hi}");
}

fn plane(origin: DVec3, normal: DVec3) -> SectionPlane {
    SectionPlane { id: 1, origin, normal }
}

fn read(bytes: &[u8]) -> Drawing {
    Drawing::load(&mut Cursor::new(bytes)).unwrap()
}

/// The lines on `layer`, in mm, each from its lower left end, in order.
fn lines(d: &Drawing, layer: &str) -> Vec<[i64; 4]> {
    let mm = |x: f64| (x * 1000.0).round() as i64;
    let mut out: Vec<[i64; 4]> = d
        .entities()
        .filter(|e| e.common.layer == layer)
        .map(|e| {
            let EntityType::Line(l) = &e.specific else { panic!("only lines") };
            let (a, b) = ((mm(l.p1.x), mm(l.p1.y)), (mm(l.p2.x), mm(l.p2.y)));
            let (a, b) = (a.min(b), a.max(b));
            [a.0, a.1, b.0, b.1]
        })
        .collect();
    out.sort();
    out
}

/// A room 4000 by 3000 mm and 2400 high at (1000, 2000), cut 1000 mm up, looking down.
fn plan() -> (Model, SectionPlane) {
    let mut model = Model::default();
    block(&mut model.defs[ROOT].mesh, dvec3(1000.0, 2000.0, 0.0), 4000.0, 3000.0, 2400.0);
    (model, plane(dvec3(0.0, 0.0, 1000.0), DVec3::NEG_Z))
}

const ROOM: [[i64; 4]; 4] = [[1000, 2000, 1000, 5000], [1000, 2000, 5000, 2000], [1000, 5000, 5000, 5000], [5000, 2000, 5000, 5000]];

// DXFX-002, DXFX-003, DXFX-004
#[test]
fn dxfx_002_a_plan_in_metres_on_meshar_layers() {
    let (model, s) = plan();
    let d = read(&export(&model, &model.placements(), &s).unwrap());
    assert_eq!((d.header.version, d.header.default_drawing_units), (AcadVersion::R2010, Units::Meters));
    for name in ["CUT", "VISIBLE"] {
        assert_eq!(d.layers().filter(|l| l.name == name && l.is_layer_on).count(), 1, "{name}");
    }
    // Where the model is, seen from above, and each line in one piece though the walls are cut per triangle.
    assert_eq!(lines(&d, "CUT"), ROOM);
    // The floor's outline; the uprights show as points and are left out, and what is above the cut is gone.
    assert_eq!(lines(&d, "VISIBLE"), ROOM);
    assert_eq!(d.entities().count(), 8);
}

// DXFX-002
#[test]
fn dxfx_002_the_file_says_metres_and_reads_back_with_the_import() {
    let (model, s) = plan();
    let bytes = export(&model, &model.placements(), &s).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap().replace("\r\n", "\n");
    let after = |name: &str| text.split_once(name).unwrap().1.lines().nth(2).unwrap().trim().to_owned();
    assert_eq!((after("$INSUNITS").as_str(), after("$ACADVER").as_str()), ("6", "AC1024"));
    let back = import(&bytes, "plan").unwrap();
    assert!(!back.unitless && back.skipped.is_empty());
    let cut = &back.layers.iter().find(|l| l.name == "CUT").unwrap().mesh;
    assert_eq!(cut.bounds(), Some((dvec3(1000.0, 2000.0, 0.0), dvec3(5000.0, 5000.0, 0.0))));
    assert_eq!(cut.faces().len(), 1, "the cut closes into a face");
}

// DXFX-002
#[test]
fn dxfx_002_an_elevation_has_up_up_and_is_not_mirrored() {
    // Looking along +Y, x runs to the right; looking along -Y, to the left.
    for (normal, x) in [(DVec3::Y, [1000, 5000]), (DVec3::NEG_Y, [-5000, -1000])] {
        let (model, _) = plan();
        let d = read(&export(&model, &model.placements(), &plane(dvec3(0.0, 3000.0, 0.0), normal)).unwrap());
        assert_eq!(lines(&d, "CUT"), [[x[0], 0, x[0], 2400], [x[0], 0, x[1], 0], [x[0], 2400, x[1], 2400], [x[1], 0, x[1], 2400]]);
    }
}

// DXFX-003
#[test]
fn dxfx_003_visible_tags_are_layers_and_hidden_ones_are_left_out() {
    let (mut model, s) = plan();
    for (name, visible) in [("Möbler^J: sängar", true), ("Hidden", false), ("cut", true)] {
        model.tags.push(Tag { name: name.into(), visible });
    }
    let mut table = Definition { name: "Table".into(), group: true, ..Default::default() };
    block(&mut table.mesh, DVec3::ZERO, 800.0, 600.0, 700.0);
    model.defs.push(table);
    // The table inside an untagged group inside a tagged one takes the tag, and mirrored in y,
    // lies the other way.
    model.defs.push(Definition { name: "Set".into(), group: true, instances: vec![Instance { def: 1, transform: DAffine3::IDENTITY, tag: 0 }], ..Default::default() });
    model.defs[ROOT].instances.push(Instance { def: 2, transform: DAffine3::from_translation(dvec3(1500.0, 3100.0, 0.0)) * DAffine3::from_scale(dvec3(1.0, -1.0, 1.0)), tag: 1 });
    model.defs[ROOT].instances.push(Instance { def: 1, transform: DAffine3::from_translation(dvec3(3000.0, 2500.0, 0.0)), tag: 2 });
    model.defs[ROOT].instances.push(Instance { def: 1, transform: DAffine3::from_translation(dvec3(9000.0, 2500.0, 500.0)), tag: 3 });
    let d = read(&export(&model, &model.visible(&[]), &s).unwrap());
    let table = [[1500, 2500, 1500, 3100], [1500, 2500, 2300, 2500], [1500, 3100, 2300, 3100], [2300, 2500, 2300, 3100]];
    assert_eq!(lines(&d, "Möbler_J_ sängar"), table, "top and bottom edges draw once");
    assert_eq!(lines(&d, "VISIBLE"), ROOM);
    assert!(d.layers().all(|l| l.name != "Hidden" && l.name != "cut"));
    // A layer name is the same in upper and lower case: the third table, cut and beyond, is all on CUT.
    assert_eq!(lines(&d, "CUT").len(), 4 + 4 + 4);
}

// DXFX-003
#[test]
fn dxfx_003_the_innermost_tag_names_the_layer() {
    let mut model = Model::default();
    model.tags.extend(["Outer", "Inner"].map(|n| Tag { name: n.into(), visible: true }));
    let mut leaf = Definition { group: true, ..Default::default() };
    leaf.mesh.add_edge(DVec3::ZERO, dvec3(500.0, 0.0, 0.0));
    model.defs.push(leaf);
    model.defs.push(Definition { group: true, instances: vec![Instance { def: 1, transform: DAffine3::IDENTITY, tag: 2 }], ..Default::default() });
    model.defs[ROOT].instances.push(Instance { def: 2, transform: DAffine3::from_rotation_z(std::f64::consts::FRAC_PI_2), tag: 1 });
    let d = read(&export(&model, &model.placements(), &plane(dvec3(0.0, 0.0, 9.0), DVec3::NEG_Z)).unwrap());
    assert_eq!((lines(&d, "Inner"), d.entities().count()), (vec![[0, 0, 0, 500]], 1));
}

// DXFX-002
#[test]
fn dxfx_002_a_plane_a_little_off_level_still_makes_a_plan() {
    let (model, s) = plan();
    let d = read(&export(&model, &model.placements(), &plane(s.origin, dvec3(2e-6, -1e-6, -1.0).normalize())).unwrap());
    assert_eq!(lines(&d, "CUT"), ROOM);
    // Leaning along X, up is Y within a degree, which leaves the 4 m side across, and Z beyond it.
    for (degrees, across) in [(0.9_f64, 4.0), (1.1, 3.0)] {
        let (x, z) = degrees.to_radians().sin_cos();
        let d = read(&export(&model, &model.placements(), &plane(s.origin, dvec3(x, 0.0, -z))).unwrap());
        let width = d.header.maximum_drawing_extents.x - d.header.minimum_drawing_extents.x;
        assert!((width - across).abs() < 0.1, "{degrees}: {width}");
    }
}

// DXFX-002
#[test]
fn dxfx_002_every_handle_is_used_once_and_every_owner_exists() {
    let (model, s) = plan();
    let text = String::from_utf8(export(&model, &model.placements(), &s).unwrap()).unwrap();
    let all: Vec<&str> = text.lines().collect();
    assert_eq!(all.len() % 2, 0);
    let pairs: Vec<(&str, &str)> = all.chunks(2).map(|p| (p[0], p[1])).collect();
    let seed = pairs.iter().position(|p| p.1 == "$HANDSEED").unwrap() + 1;
    let number = |h: &str| u32::from_str_radix(h, 16).unwrap();
    let handles: Vec<u32> = pairs.iter().enumerate().filter(|(i, p)| *i != seed && matches!(p.0, "5" | "105")).map(|(_, p)| number(p.1)).collect();
    assert_eq!(handles.iter().collect::<std::collections::HashSet<_>>().len(), handles.len());
    assert!(handles.iter().all(|&h| h < number(pairs[seed].1)));
    for (code, value) in &pairs {
        if matches!(*code, "330" | "340" | "350") {
            assert!(*value == "0" || handles.contains(&number(value)), "{code} {value}");
        }
    }
    let sections: Vec<&str> = pairs.windows(2).filter(|p| p[0] == ("0", "SECTION")).map(|p| p[1].1).collect();
    assert_eq!(sections, ["HEADER", "CLASSES", "TABLES", "BLOCKS", "ENTITIES", "OBJECTS"]);
    let d = read(text.as_bytes());
    assert_eq!((d.header.minimum_drawing_extents.x, d.header.maximum_drawing_extents.y), (1.0, 5.0));
    let v = d.view_ports().find(|v| v.name.eq_ignore_ascii_case("*active")).unwrap();
    assert_eq!((v.view_center.x, v.view_center.y, v.view_height), (3.0, 3.5, 3.3), "the drawing with a margin");
    assert_eq!(d.header.drawing_units, dxf::enums::DrawingUnits::Metric);
}

// DXFX-003
#[test]
fn dxfx_003_hidden_and_softened_edges_are_left_out_and_edges_end_at_the_plane() {
    let mut model = Model::default();
    let m = &mut model.defs[ROOT].mesh;
    for x in [0.0, 100.0, 200.0] {
        m.add_edge(dvec3(x, -500.0, 0.0), dvec3(x, 700.0, 0.0));
    }
    m.set_hidden(EdgeId(1), true);
    m.set_soft(EdgeId(2), true);
    // From straight above, tilted: looking along +Y and down at 45 degrees.
    let n = dvec3(0.0, 1.0, -1.0).normalize();
    let d = read(&export(&model, &model.placements(), &plane(DVec3::ZERO, n)).unwrap());
    let end = (700.0 * std::f64::consts::FRAC_1_SQRT_2).round() as i64;
    assert_eq!(lines(&d, "VISIBLE"), [[0, 0, 0, end]]);
}

// DXFX-005
#[test]
fn dxfx_005_nothing_to_draw_is_refused() {
    let (model, _) = plan();
    let e = export(&model, &model.placements(), &plane(dvec3(0.0, 0.0, 9000.0), DVec3::Z)).unwrap_err();
    assert_eq!(e, "the section plane leaves nothing to draw");
}
