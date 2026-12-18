//! The document (spec: groups-components.md): component definitions, each owning one mesh and
//! the instances of other definitions placed in it. Definition 0 is the top level; a group is a
//! definition marked as one.

use std::collections::HashSet;

use glam::DAffine3;
use serde::{Deserialize, Serialize};

use crate::mesh::{EdgeId, FaceId, Mesh};
use crate::transform::Items;

/// Indexes `Model::defs`. Definitions are never removed, so ids stay valid through undo.
pub type DefId = usize;

/// The top level's definition.
pub const ROOT: DefId = 0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    pub def: DefId,
    /// From the definition's coordinates to its parent's.
    pub transform: DAffine3,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Definition {
    pub name: String,
    pub group: bool,
    pub mesh: Mesh,
    pub instances: Vec<Instance>,
    /// Changes whenever `mesh` does, so its index and GPU buffers know to rebuild.
    pub version: u64,
}

impl Definition {
    /// The definition moved by `t`: its mesh mapped and its instances placed by `t` (GRP-005).
    pub fn mapped(&self, t: &DAffine3) -> Definition {
        if *t == DAffine3::IDENTITY {
            return self.clone();
        }
        let instances = self.instances.iter().map(|i| Instance { def: i.def, transform: *t * i.transform }).collect();
        Definition { name: self.name.clone(), group: self.group, mesh: self.mesh.mapped(t), instances, version: self.version }
    }
}

/// The definitions a step changed, as they were (GRP-013).
pub type Snapshot = Vec<(DefId, Definition)>;

/// A definition drawn in the model: the instance indexes leading to it from the top level, and
/// its transform to model coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub def: DefId,
    pub path: Vec<usize>,
    pub transform: DAffine3,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    pub defs: Vec<Definition>,
    /// The last version handed out.
    versions: u64,
}

impl Default for Model {
    fn default() -> Self {
        Self { defs: vec![Definition { name: "Model".into(), ..Default::default() }], versions: 0 }
    }
}

impl Model {
    /// Marks definition `d`'s mesh as changed.
    pub fn touch(&mut self, d: DefId) {
        self.versions += 1;
        self.defs[d].version = self.versions;
    }

    pub fn snapshot(&self, ids: &[DefId]) -> Snapshot {
        ids.iter().map(|&d| (d, self.defs[d].clone())).collect()
    }

    /// Puts the definitions of `s` in place, returning those they replace (GRP-013).
    pub fn swap(&mut self, s: Snapshot) -> Snapshot {
        s.into_iter().map(|(d, def)| (d, std::mem::replace(&mut self.defs[d], def))).collect()
    }

    /// Every definition drawn, from the top level down, parents before their children.
    pub fn placements(&self) -> Vec<Placement> {
        let mut out = vec![Placement { def: ROOT, path: Vec::new(), transform: DAffine3::IDENTITY }];
        let mut i = 0;
        while i < out.len() {
            let p = out[i].clone();
            for (k, inst) in self.defs[p.def].instances.iter().enumerate() {
                let path = p.path.iter().copied().chain([k]).collect();
                out.push(Placement { def: inst.def, path, transform: p.transform * inst.transform });
            }
            i += 1;
        }
        out
    }

    /// The definition `path` leads to and its transform to model coordinates; `None` when the
    /// path leads nowhere.
    pub fn at(&self, path: &[usize]) -> Option<(DefId, DAffine3)> {
        path.iter().try_fold((ROOT, DAffine3::IDENTITY), |(d, t), &k| {
            let inst = self.defs[d].instances.get(k)?;
            Some((inst.def, t * inst.transform))
        })
    }

    /// How many instances of `d` the definitions in the model hold (GRP-007, GRP-009).
    pub fn instances_of(&self, d: DefId) -> usize {
        let used: HashSet<DefId> = self.placements().iter().map(|p| p.def).collect();
        used.iter().flat_map(|&u| &self.defs[u].instances).filter(|i| i.def == d).count()
    }

    /// `base` followed by the first `#n` no definition in the model is named yet (GRP-001).
    pub fn unique_name(&self, base: &str) -> String {
        let used: HashSet<&str> = self.placements().iter().map(|p| self.defs[p.def].name.as_str()).collect();
        (1..).map(|n| format!("{base}#{n}")).find(|name| !used.contains(name.as_str())).expect("names run out")
    }

    /// Moves `items` of definition `parent` into a new definition named `name`, placed where
    /// they were, and returns the new instance's index in `parent` (GRP-001, GRP-002). Selected
    /// faces take their edges along; an edge that also bounds a face left behind stays there too.
    pub fn make(&mut self, parent: DefId, items: &Items, name: String, group: bool) -> usize {
        let p = &self.defs[parent].mesh;
        let faces: HashSet<FaceId> = items.faces.iter().copied().collect();
        let of_faces = items.faces.iter().flat_map(|f| {
            let face = &p.faces()[f.0];
            face.outer.iter().chain(face.holes.iter().flatten()).map(|h| h.edge).collect::<Vec<_>>()
        });
        let edges: HashSet<EdgeId> = items.edges.iter().copied().chain(of_faces).collect();
        let mut mesh = p.clone();
        let others: Vec<EdgeId> = (0..p.edges().len()).map(EdgeId).filter(|e| !edges.contains(e)).collect();
        let other_faces: Vec<FaceId> = (0..p.faces().len()).map(FaceId).filter(|f| !faces.contains(f)).collect();
        mesh.erase(&others, &other_faces);
        let gone: Vec<EdgeId> = edges.iter().copied().filter(|e| p.edges()[e.0].faces.iter().all(|f| faces.contains(f))).collect();
        let selected: Vec<FaceId> = faces.into_iter().collect();
        self.defs[parent].mesh.erase(&gone, &selected);

        let mut moved: Vec<usize> = items.instances.clone();
        moved.sort_unstable();
        moved.dedup();
        let instances = moved.iter().rev().map(|&i| self.defs[parent].instances.remove(i)).collect::<Vec<_>>().into_iter().rev().collect();
        self.defs.push(Definition { name, group, mesh, instances, version: 0 });
        let d = self.defs.len() - 1;
        self.touch(d);
        self.touch(parent);
        self.defs[parent].instances.push(Instance { def: d, transform: DAffine3::IDENTITY });
        self.defs[parent].instances.len() - 1
    }

    /// Gives instance `i` of `parent` a copy of its definition of its own (GRP-007).
    pub fn make_unique(&mut self, parent: DefId, i: usize) {
        let d = self.defs[parent].instances[i].def;
        let name = if self.defs[d].group { self.defs[d].name.clone() } else { self.unique_name(&self.defs[d].name) };
        self.defs.push(Definition { name, ..self.defs[d].clone() });
        let copy = self.defs.len() - 1;
        self.touch(copy);
        self.defs[parent].instances[i].def = copy;
    }

    /// Replaces instance `i` of `parent` with its definition's geometry, which joins the parent's,
    /// and its instances (GRP-008).
    pub fn explode(&mut self, parent: DefId, i: usize) {
        let inst = self.defs[parent].instances.remove(i);
        let def = &self.defs[inst.def];
        let mesh = def.mesh.mapped(&inst.transform);
        let kids: Vec<Instance> = def.instances.iter().map(|k| Instance { def: k.def, transform: inst.transform * k.transform }).collect();
        self.defs[parent].mesh.merge(&mesh);
        self.defs[parent].instances.extend(kids);
        self.touch(parent);
    }
}
