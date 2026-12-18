//! glTF import (spec: gltf-import.md, ADR 0009): a glTF binary's mesh nodes as groups.

use std::collections::{HashMap, HashSet};

use glam::{DMat4, DVec3, dvec3, dvec4};
use gltf::buffer::Source;
use gltf::mesh::Mode;
use gltf::{Gltf, Node};

use crate::mesh::{Mesh, TOLERANCE, dominant_axis, inside, proj};
use crate::model::{Definition, Instance, Model, ROOT, UNTAGGED};

/// Triangles are coplanar, and vertices one vertex, within this many mm. It is wider than the
/// mesh tolerance because glTF positions are single precision, which at a few metres is
/// already about a thousandth of a millimetre.
const FLAT: f64 = 0.01;

/// From glTF's metres, Y up, to millimetres, Z up: (x, y, z) becomes (1000x, -1000z, 1000y),
/// a rotation, so winding is kept (GLTF-003).
fn units() -> DMat4 {
    DMat4::from_cols(dvec4(1000.0, 0.0, 0.0, 0.0), dvec4(0.0, 0.0, 1000.0, 0.0), dvec4(0.0, -1000.0, 0.0, 0.0), dvec4(0.0, 0.0, 0.0, 1.0))
}

/// What a file holds, ready to add to a model.
#[derive(Debug)]
pub struct Imported {
    /// One per mesh node: its name, if any, and its geometry in model coordinates.
    pub groups: Vec<(Option<String>, Mesh)>,
    /// Mesh primitives that were not lists of triangles (GLTF-005).
    pub skipped: usize,
}

impl Imported {
    /// Adds the groups to the model's top level, each placed at the origin, named after its node or
    /// `Mesh#n` (GLTF-001, GLTF-002).
    pub fn add_to(self, model: &mut Model) {
        for (name, mesh) in self.groups {
            let name = name.unwrap_or_else(|| model.unique_name("Mesh"));
            model.defs.push(Definition { name, group: true, mesh, ..Definition::default() });
            let d = model.defs.len() - 1;
            model.touch(d);
            model.touch(ROOT);
            model.defs[ROOT].instances.push(Instance { def: d, transform: glam::DAffine3::IDENTITY, tag: UNTAGGED });
        }
    }
}

/// The groups in a glTF binary, or why there are none (GLTF-002, GLTF-005).
pub fn import(bytes: &[u8]) -> Result<Imported, String> {
    if !bytes.starts_with(b"glTF") {
        return Err("not a glTF binary".into());
    }
    let Gltf { document, blob } = Gltf::from_slice(bytes).map_err(|e| format!("damaged: {e}"))?;
    let scene = document.default_scene().or_else(|| document.scenes().next()).ok_or("it has no scene")?;
    let mut out = Imported { groups: Vec::new(), skipped: 0 };
    let mut seen = HashSet::new();
    for node in scene.nodes() {
        visit(node, units(), blob.as_deref(), 0, &mut seen, &mut out)?;
    }
    if out.groups.is_empty() {
        return Err("it holds no triangle".into());
    }
    Ok(out)
}

/// Nodes nested deeper than this, a node reached twice (glTF nodes form a tree) or a loop of nodes make the file damaged.
const DEPTH: usize = 256;

fn visit(node: Node, parent: DMat4, blob: Option<&[u8]>, depth: usize, seen: &mut HashSet<usize>, out: &mut Imported) -> Result<(), String> {
    if depth >= DEPTH || !seen.insert(node.index()) {
        return Err("damaged: its nodes loop, have two parents or nest too deep".into());
    }
    let m = parent * DMat4::from_cols_array_2d(&node.transform().matrix().map(|c| c.map(f64::from)));
    if let Some(mesh) = node.mesh() {
        let mut tris = Vec::new();
        for p in mesh.primitives() {
            if p.mode() != Mode::Triangles {
                out.skipped += 1;
                continue;
            }
            let r = p.reader(|b| match b.source() {
                Source::Bin => blob,
                _ => None,
            });
            let pos: Vec<DVec3> = r
                .read_positions()
                .ok_or("a mesh's data is missing from the binary chunk or runs past its end")?
                .map(|[x, y, z]| m.transform_point3(dvec3(x.into(), y.into(), z.into())))
                .collect();
            let idx: Vec<u32> = match r.read_indices() {
                Some(i) => i.into_u32().collect(),
                None if p.indices().is_some() => return Err("a mesh's data is missing from the binary chunk or runs past its end".into()),
                None => (0..pos.len() as u32).collect(),
            };
            for &[i, j, k] in idx.as_chunks::<3>().0 {
                let at = |i: u32| pos.get(i as usize).copied().ok_or("damaged: an index is out of range");
                let (a, b, c) = (at(i)?, at(j)?, at(k)?);
                // A mirroring transform turns the winding round.
                tris.push(if m.determinant() < 0.0 { [a, c, b] } else { [a, b, c] });
            }
        }
        // Triangles with no area leave nothing to import.
        let built = build(&tris);
        if !built.faces().is_empty() {
            out.groups.push((node.name().filter(|n| !n.is_empty()).map(str::to_owned), built));
        }
    }
    node.children().try_for_each(|c| visit(c, m, blob, depth + 1, seen, out))
}

/// A flat patch of triangles: its unit normal and the triangles in it.
struct Region {
    n: DVec3,
    tris: Vec<usize>,
}

/// The mesh of `tris`, with coplanar neighbours merged into faces (GLTF-004).
fn build(tris: &[[DVec3; 3]]) -> Mesh {
    // Weld, and drop triangles with no area.
    let (mut cells, mut pts): (HashMap<[i64; 3], usize>, Vec<DVec3>) = (HashMap::new(), Vec::new());
    let mut weld = |p: DVec3| *cells.entry((p / FLAT).round().to_array().map(|x| x as i64)).or_insert_with(|| {
        pts.push(p);
        pts.len() - 1
    });
    let welded: Vec<[usize; 3]> = tris.iter().map(|t| t.map(&mut weld)).collect();
    let tri: Vec<([usize; 3], DVec3)> = welded
        .into_iter()
        .filter_map(|v| {
            let [a, b, c] = v.map(|i| pts[i]);
            let n = (b - a).cross(c - a);
            let longest = (b - a).length().max((c - b).length()).max((a - c).length());
            (v[0] != v[1] && v[1] != v[2] && v[0] != v[2] && n.length() > longest * TOLERANCE).then(|| (v, n.normalize()))
        })
        .collect();
    let side = |t: usize, k: usize| (tri[t].0[k], tri[t].0[(k + 1) % 3]);
    let mut across: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for t in 0..tri.len() {
        for k in 0..3 {
            let (a, b) = side(t, k);
            across.entry((a.min(b), a.max(b))).or_default().push(t);
        }
    }

    // Grow regions across shared edges while the neighbour stays in the seed's plane and faces its way.
    let mut taken = vec![false; tri.len()];
    let mut regions: Vec<Region> = Vec::new();
    for seed in 0..tri.len() {
        if taken[seed] {
            continue;
        }
        let n = tri[seed].1;
        let d = n.dot(pts[tri[seed].0[0]]);
        taken[seed] = true;
        let mut tris = vec![seed];
        let mut next = 0;
        while next < tris.len() {
            let t = tris[next];
            next += 1;
            for k in 0..3 {
                let (a, b) = side(t, k);
                for &u in &across[&(a.min(b), a.max(b))] {
                    if !taken[u] && tri[u].1.dot(n) > 0.0 && tri[u].0.iter().all(|&i| (n.dot(pts[i]) - d).abs() <= FLAT) {
                        taken[u] = true;
                        tris.push(u);
                    }
                }
            }
        }
        regions.push(Region { n, tris });
    }

    // Each region's boundary loops become faces of the mesh directly (GLTF-004): the loop running
    // counter-clockwise about the region's normal is the outside, and the loops inside it holes.
    // ponytail: faces keep the welded points' raw positions, so a merged region can lie up to
    // FLAT off its plane; project them per face if an edit ever needs tighter planarity.
    let mut faces: Vec<(DVec3, Vec<Vec<usize>>)> = Vec::new();
    for r in &regions {
        let directed: HashSet<(usize, usize)> = r.tris.iter().flat_map(|&t| (0..3).map(move |k| (t, k))).map(|(t, k)| side(t, k)).collect();
        let mut boundary: Vec<(usize, usize)> = directed.iter().copied().filter(|&(a, b)| !directed.contains(&(b, a))).collect();
        boundary.sort_unstable();
        let mut leaving: HashMap<usize, Vec<usize>> = HashMap::new();
        for &(a, b) in &boundary {
            leaving.entry(a).or_default().push(b);
        }
        let mut used: HashSet<(usize, usize)> = HashSet::new();
        let mut loops: Vec<Vec<usize>> = Vec::new();
        for &(a, b) in &boundary {
            if !used.insert((a, b)) {
                continue;
            }
            // Boundary edges leave a vertex as often as they arrive unless triangles overlap, so a walk mostly comes back to `a`.
            let (mut walk, mut at) = (vec![a], b);
            while at != a {
                walk.push(at);
                let Some(&to) = leaving.get(&at).and_then(|l| l.iter().find(|&&to| !used.contains(&(at, to)))) else { break };
                used.insert((at, to));
                at = to;
            }
            // A point where the loop runs straight on is dropped, and the loop is closed.
            let mut keep: Vec<usize> = (0..walk.len())
                .filter(|&i| {
                    let (prev, next, p) = (pts[walk[(i + walk.len() - 1) % walk.len()]], pts[walk[(i + 1) % walk.len()]], pts[walk[i]]);
                    let line = next - prev;
                    !(line.length() > 0.0 && line.cross(p - prev).length() <= TOLERANCE * line.length() && (p - prev).dot(next - p) > 0.0)
                })
                .map(|i| walk[i])
                .collect();
            if keep.len() >= 3 {
                keep.push(keep[0]);
                loops.push(keep);
            }
        }
        // The outside runs counter-clockwise about the normal, a hole the other way; a region
        // pinched at a point can hold more than one outside, and each hole goes in the smallest
        // outside that holds it.
        let area = |l: &[usize]| l.windows(2).map(|w| (pts[w[0]] - pts[l[0]]).cross(pts[w[1]] - pts[l[0]]).dot(r.n)).sum::<f64>();
        let k = dominant_axis(r.n);
        let poly = |l: &[usize]| l.iter().map(|&v| proj(pts[v], k)).collect::<Vec<_>>();
        let mut outsides: Vec<usize> = Vec::new();
        let mut holes: Vec<usize> = Vec::new();
        for (i, l) in loops.iter().enumerate() {
            match area(l).total_cmp(&0.0) {
                std::cmp::Ordering::Greater => outsides.push(i),
                std::cmp::Ordering::Less => holes.push(i),
                std::cmp::Ordering::Equal => {}
            }
        }
        let mut by_outside: Vec<Vec<usize>> = vec![Vec::new(); outsides.len()];
        for &h in &holes {
            let probe = proj(pts[loops[h][0]], k);
            let best = outsides
                .iter()
                .enumerate()
                .filter(|&(_, &o)| inside(probe, poly(&loops[o])))
                .min_by(|&(_, &x), &(_, &y)| area(&loops[x]).total_cmp(&area(&loops[y])));
            if let Some((j, _)) = best {
                by_outside[j].push(h);
            }
        }
        for (j, &o) in outsides.iter().enumerate() {
            let mut face = vec![loops[o].clone()];
            face.extend(by_outside[j].iter().map(|&h| loops[h].clone()));
            faces.push((r.n, face));
        }
    }
    Mesh::from_loops(&pts, &faces)
}
