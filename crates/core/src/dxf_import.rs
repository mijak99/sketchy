//! DXF import (spec: dxf-import.md, ADR 0010): a DXF drawing's entities as layer sub-groups.

use std::collections::{BTreeMap, HashMap};

use glam::DVec3;
use std::f64::consts::TAU;

use dxf::entities::{Entity, EntityType};
use dxf::LwPolylineVertex;

use crate::mesh::{Curve, Mesh};
use crate::model::{Definition, Instance, Model, Tag, ROOT, UNTAGGED};
use crate::shapes::two_point_arc;

/// Segments per full turn for imported arcs and circles (DXF-005).
const SEGMENTS_PER_TURN: f64 = 24.0;

/// One layer's entities, ready to become a sub-group (DXF-002, DXF-007).
#[derive(Debug)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    pub mesh: Mesh,
}

/// What a file holds, ready to add to a model.
#[derive(Debug)]
pub struct Imported {
    /// The drawing group's name, the file's without its extension (DXF-002).
    pub name: String,
    /// One per layer that drew something, in the order the layers first drew (DXF-002).
    pub layers: Vec<Layer>,
    /// How many entities of each type were left out (DXF-008).
    pub skipped: BTreeMap<String, usize>,
    /// The header declared no units and the file was read as millimetres (DXF-003).
    pub unitless: bool,
}

impl Imported {
    /// Adds the drawing group with one tagged sub-group per layer to the model's top level
    /// (DXF-002, DXF-007).
    pub fn add_to(self, model: &mut Model) {
        let name = if self.name.is_empty() { model.unique_name("Drawing") } else { self.name };
        let mut instances = Vec::new();
        for layer in self.layers {
            let d = model.defs.len();
            let (name, mesh, visible) = (layer.name, layer.mesh, layer.visible);
            model.defs.push(Definition { name: name.clone(), group: true, mesh, ..Definition::default() });
            model.touch(d);
            // A layer whose name matches a tag reuses it and leaves its visibility alone.
            let tag = match model.tags.iter().position(|t| t.name == name) {
                Some(t) => t,
                None => {
                    model.tags.push(Tag { name, visible });
                    model.tags.len() - 1
                }
            };
            instances.push(Instance { def: d, transform: glam::DAffine3::IDENTITY, tag });
        }
        let d = model.defs.len();
        model.defs.push(Definition { name, group: true, instances, ..Definition::default() });
        model.touch(d);
        model.touch(ROOT);
        model.defs[ROOT].instances.push(Instance { def: d, transform: glam::DAffine3::IDENTITY, tag: UNTAGGED });
    }
}

/// A point of the file in model coordinates, scaled from the file's units to millimetres (DXF-003).
fn pt(p: &dxf::Point, scale: f64) -> DVec3 {
    DVec3::new(p.x * scale, p.y * scale, p.z * scale)
}

/// Whether an extrusion direction is +Z; anything else is skipped, no OCS conversion (DXF-005).
fn up(v: &dxf::Vector) -> bool {
    (DVec3::new(v.x, v.y, v.z) - DVec3::Z).length() < 1e-6
}

/// Segments for a curve sweeping `sweep` radians: 24 per full turn, at least 2 (DXF-005).
fn segments(sweep: f64) -> usize {
    (sweep.abs() / TAU * SEGMENTS_PER_TURN).ceil().max(2.0) as usize
}

/// Counts one entity of its type as skipped (DXF-008).
fn skip(skipped: &mut BTreeMap<String, usize>, entity: &Entity) {
    // ponytail: a Debug trick for the type name; replace with a match when it breaks.
    let name = format!("{:?}", entity.specific);
    let name = name.split('(').next().unwrap_or(&name).to_uppercase();
    *skipped.entry(name).or_default() += 1;
}

/// The layers in a DXF drawing, or why there are none (DXF-002, DXF-009).
pub fn import(bytes: &[u8], name: &str) -> Result<Imported, String> {
    let drawing = dxf::Drawing::load(&mut &bytes[..]).map_err(|e| format!("not a DXF drawing: {e}"))?;
    let (scale, unitless) = match drawing.header.default_drawing_units {
        dxf::enums::Units::Unitless => (1.0, true),
        dxf::enums::Units::Meters => (1000.0, false),
        dxf::enums::Units::Millimeters => (1.0, false),
        dxf::enums::Units::Centimeters => (10.0, false),
        dxf::enums::Units::Inches => (25.4, false),
        dxf::enums::Units::Feet => (304.8, false),
        u => return Err(format!("unsupported unit: {u:?}")),
    };
    let off: HashMap<String, bool> = drawing.layers().map(|l| (l.name.clone(), !l.is_layer_on)).collect();

    let mut layers: Vec<Layer> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut skipped: BTreeMap<String, usize> = BTreeMap::new();
    for entity in drawing.entities() {
        let mesh = {
            let i = *at.entry(entity.common.layer.clone()).or_insert_with(|| {
                let name = entity.common.layer.clone();
                layers.push(Layer { name: name.clone(), visible: !off.get(&name).copied().unwrap_or(false), mesh: Mesh::new() });
                layers.len() - 1
            });
            &mut layers[i].mesh
        };
        match &entity.specific {
            EntityType::Line(l) => {
                mesh.add_edge(pt(&l.p1, scale), pt(&l.p2, scale));
            }
            EntityType::Arc(a) if up(&a.normal) => {
                let start = a.start_angle.to_radians();
                let mut end = a.end_angle.to_radians();
                if end <= start {
                    end += TAU;
                }
                let curve = Curve {
                    centre: pt(&a.center, scale),
                    normal: DVec3::Z,
                    start: DVec3::new(a.radius * scale * start.cos(), a.radius * scale * start.sin(), 0.0),
                    sweep: end - start,
                    segments: segments(end - start),
                    polygon: false,
                };
                mesh.add_polyline(&curve.points(), Some(curve));
            }
            EntityType::Circle(c) if up(&c.normal) => {
                let curve = Curve {
                    centre: pt(&c.center, scale),
                    normal: DVec3::Z,
                    start: DVec3::new(c.radius * scale, 0.0, 0.0),
                    sweep: TAU,
                    segments: SEGMENTS_PER_TURN as usize,
                    polygon: false,
                };
                mesh.add_polyline(&curve.points(), Some(curve));
            }
            EntityType::LwPolyline(p) if up(&p.extrusion_direction) => {
                let z = entity.common.elevation * scale;
                let at = |v: &LwPolylineVertex| DVec3::new(v.x * scale, v.y * scale, z);
                let n = p.vertices.len();
                let closed = p.flags & 1 != 0;
                for i in 0..if closed { n } else { n.saturating_sub(1) } {
                    let (a, b) = (at(&p.vertices[i]), at(&p.vertices[(i + 1) % n]));
                    let k = p.vertices[i].bulge;
                    if k == 0.0 {
                        mesh.add_edge(a, b);
                    } else {
                        // The bulge's arc bulges to the right of the chord's direction.
                        let dir = (b - a).with_z(0.0).normalize_or_zero();
                        let p = (a + b) / 2.0 + DVec3::new(dir.y, -dir.x, 0.0) * (k * a.distance(b) / 2.0);
                        match two_point_arc(a, b, p, segments(4.0 * k.atan())) {
                            Some(curve) => {
                                mesh.add_polyline(&curve.points(), Some(curve));
                            }
                            None => {
                                mesh.add_edge(a, b);
                            }
                        }
                    }
                }
            }
            _ => skip(&mut skipped, entity),
        }
    }
    // A layer that drew nothing is left out, its entities not skipped (DXF-002).
    layers.retain(|l| !l.mesh.edges().is_empty());
    if layers.is_empty() {
        return Err("it holds no entity sketchy reads".into());
    }
    Ok(Imported { name: name.to_owned(), layers, skipped, unitless })
}