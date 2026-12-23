//! The document (spec: groups-components.md): component definitions, each owning one mesh and
//! the instances of other definitions placed in it. Definition 0 is the top level; a group is a
//! definition marked as one.

use std::collections::HashSet;

use glam::DAffine3;
use serde::{Deserialize, Serialize};

use crate::camera::Camera;
use crate::guide::GuideItem;
use crate::mesh::{EdgeId, FaceId, Mesh};
use crate::section::SectionPlane;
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
    /// Its index in `Model::tags`; 0 is Untagged (SCN-003).
    pub tag: usize,
}

/// The tag every instance has until given another; it is always shown (SCN-001).
pub const UNTAGGED: usize = 0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tag {
    pub name: String,
    pub visible: bool,
}

/// A section plane named by the path of the placement drawing it and its id: copies of a
/// definition share their planes' ids, and the path tells them apart (SCN-008).
pub type SectionRef = (Vec<usize>, u64);

/// A saved view: the camera, the tags hidden and the active section plane (SCN-004).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    pub camera: Camera,
    pub hidden: Vec<usize>,
    pub section: Option<SectionRef>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Definition {
    pub name: String,
    pub group: bool,
    pub mesh: Mesh,
    pub instances: Vec<Instance>,
    /// Section planes placed in it (SCN-006).
    pub sections: Vec<SectionPlane>,
    /// Guide lines and points placed in it (GUIDE-001).
    pub guides: Vec<GuideItem>,
    /// Changes whenever `mesh` does, so its index and GPU buffers know to rebuild.
    pub version: u64,
}

impl Definition {
    /// The definition moved by `t`: its mesh mapped and its instances placed by `t` (GRP-005).
    pub fn mapped(&self, t: &DAffine3) -> Definition {
        if *t == DAffine3::IDENTITY {
            return self.clone();
        }
        let instances = self.instances.iter().map(|i| Instance { transform: *t * i.transform, ..i.clone() }).collect();
        let sections = self.sections.iter().map(|s| s.mapped(t)).collect();
        let guides = self.guides.iter().map(|g| g.mapped(t)).collect();
        Definition { name: self.name.clone(), group: self.group, mesh: self.mesh.mapped(t), instances, sections, guides, version: self.version }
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
    /// The last version or id handed out.
    pub(crate) versions: u64,
    /// Untagged first (SCN-001).
    pub tags: Vec<Tag>,
    pub scenes: Vec<Scene>,
    /// The section plane cutting the view (SCN-007).
    pub active_section: Option<SectionRef>,
    /// The view when the document was saved; `None` in a format version 1 file (SCN-009).
    pub camera: Option<Camera>,
    /// The drawing axes: a right-handed orthonormal frame, whose columns are the red, green and
    /// blue directions (AXES-002).
    pub axes: DAffine3,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            defs: vec![Definition { name: "Model".into(), ..Default::default() }],
            versions: 0,
            tags: vec![Tag { name: "Untagged".into(), visible: true }],
            scenes: Vec::new(),
            active_section: None,
            camera: None,
            axes: DAffine3::IDENTITY,
        }
    }
}

impl Model {
    /// Marks definition `d`'s mesh as changed.
    pub fn touch(&mut self, d: DefId) {
        self.versions += 1;
        self.defs[d].version = self.versions;
    }

    /// A number no section plane in the model has (SCN-006).
    pub fn new_id(&mut self) -> u64 {
        self.versions += 1;
        self.versions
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
        self.placed(|_, _| true)
    }

    /// The definitions drawn with the tags shown: an instance on a hidden tag, and all it holds,
    /// is left out unless it holds the edit context at `open` (SCN-002).
    pub fn visible(&self, open: &[usize]) -> Vec<Placement> {
        self.placed(|path, inst| self.tags[inst.tag].visible || open.starts_with(path))
    }

    fn placed(&self, keep: impl Fn(&[usize], &Instance) -> bool) -> Vec<Placement> {
        let mut out = vec![Placement { def: ROOT, path: Vec::new(), transform: DAffine3::IDENTITY }];
        let mut i = 0;
        while i < out.len() {
            let p = out[i].clone();
            for (k, inst) in self.defs[p.def].instances.iter().enumerate() {
                let path: Vec<usize> = p.path.iter().copied().chain([k]).collect();
                if keep(&path, inst) {
                    out.push(Placement { def: inst.def, path, transform: p.transform * inst.transform });
                }
            }
            i += 1;
        }
        out
    }

    /// The active section plane in model coordinates (SCN-007): at its path, cutting nothing when
    /// `placements` leave it out as hidden, or, once an edit has moved the instances on the way,
    /// wherever `placements` draw a plane with its id.
    pub fn active_plane(&self, placements: &[Placement]) -> Option<SectionPlane> {
        let (path, id) = self.active_section.as_ref()?;
        let find = |d: DefId, t: &DAffine3| self.defs[d].sections.iter().find(|s| s.id == *id).map(|s| s.mapped(t));
        match self.at(path).and_then(|(d, t)| find(d, &t)) {
            Some(s) => placements.iter().any(|p| p.path == *path).then_some(s),
            None => placements.iter().find_map(|p| find(p.def, &p.transform)),
        }
    }

    /// The first of `base`, `base1`, `base2`... that no tag is named (SCN-001).
    pub fn new_tag_name(&self, base: &str) -> String {
        let taken = |n: &String| self.tags.iter().any(|t| t.name == *n);
        std::iter::once(base.to_owned()).chain((1..).map(|n| format!("{base}{n}"))).find(|n| !taken(n)).expect("names run out")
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
        self.defs.push(Definition { name, group, mesh, instances, sections: Vec::new(), guides: Vec::new(), version: 0 });
        let d = self.defs.len() - 1;
        self.touch(d);
        self.touch(parent);
        self.defs[parent].instances.push(Instance { def: d, transform: DAffine3::IDENTITY, tag: UNTAGGED });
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
        let kids: Vec<Instance> = def.instances.iter().map(|k| Instance { transform: inst.transform * k.transform, ..k.clone() }).collect();
        let sections: Vec<SectionPlane> = def.sections.iter().map(|s| s.mapped(&inst.transform)).collect();
        let guides: Vec<GuideItem> = def.guides.iter().map(|g| g.mapped(&inst.transform)).collect();
        self.defs[parent].mesh.merge(&mesh);
        self.defs[parent].instances.extend(kids);
        self.defs[parent].sections.extend(sections);
        self.defs[parent].guides.extend(guides);
        self.touch(parent);
    }
}
