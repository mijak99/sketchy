//! The native document file (spec: document-files.md, ADR 0005): a magic header, the format
//! version, then the model in postcard. Writes are atomic, and a file read is checked before
//! the model is used.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use glam::{DAffine3, DMat3};
use serde::Deserialize;

use crate::camera::Camera;
use crate::mesh::Mesh;
use crate::model::{DefId, Definition, Instance, Model, Scene, SectionRef, Tag, UNTAGGED};
use crate::section::SectionPlane;

pub const MAGIC: &[u8; 8] = b"SKETCHY\0";
/// The format version this build writes, and the newest it reads (FILE-004). Version 1 files,
/// without tags, scenes, section planes and a saved camera, are read too (SCN-009), version 2
/// files, without guides (GUIDE-002), and version 3 files, without drawing axes (AXES-004).
pub const VERSION: u32 = 4;
pub const EXTENSION: &str = "sketchy";

/// The file's bytes for `model` (FILE-004).
pub fn encode(model: &Model) -> Vec<u8> {
    let header = [MAGIC.as_slice(), &VERSION.to_le_bytes()].concat();
    postcard::to_extend(model, header).expect("a model always serializes")
}

/// The model in a file's bytes, or why there is none (FILE-004, FILE-005).
pub fn decode(bytes: &[u8]) -> Result<Model, String> {
    let rest = bytes.strip_prefix(MAGIC.as_slice()).ok_or("not a sketchy document")?;
    let (version, body) = rest.split_first_chunk::<4>().ok_or("damaged: it ends in its header")?;
    let taken = match u32::from_le_bytes(*version) {
        VERSION => postcard::take_from_bytes::<Model>(body),
        3 => postcard::take_from_bytes::<ModelV3>(body).map(|(m, rest)| (m.into(), rest)),
        2 => postcard::take_from_bytes::<ModelV2>(body).map(|(m, rest)| (m.into(), rest)),
        1 => postcard::take_from_bytes::<ModelV1>(body).map(|(m, rest)| (m.into(), rest)),
        v if v > VERSION => {
            return Err(format!("saved in format version {v} by a newer sketchy; this one reads up to version {VERSION}, so open it with a newer sketchy"));
        }
        v => return Err(format!("damaged: unknown format version {v}")),
    };
    let (model, rest) = taken.map_err(|e| format!("damaged: {e}"))?;
    if !rest.is_empty() {
        return Err("damaged: it has bytes after the document".into());
    }
    check(&model).map_err(|e| format!("damaged: {e}"))?;
    Ok(model)
}

/// Every reference the model holds leads somewhere, and no definition is placed inside itself.
fn check(model: &Model) -> Result<(), String> {
    let n = model.defs.len();
    if n == 0 {
        return Err("it has no top level".into());
    }
    let m = model.axes.matrix3;
    if !model.axes.is_finite() || !(m.transpose() * m).abs_diff_eq(DMat3::IDENTITY, 1e-6) || m.determinant() < 0.0 {
        return Err("its axes are not orthonormal".into());
    }
    let tags = model.tags.len();
    if tags == 0 {
        return Err("it has no Untagged tag".into());
    }
    if model.scenes.iter().flat_map(|s| &s.hidden).any(|&t| t >= tags) {
        return Err("a scene hides a tag that is not there".into());
    }
    let mut parents = vec![0usize; n];
    for (d, def) in model.defs.iter().enumerate() {
        if def.instances.iter().any(|i| i.tag >= tags) {
            return Err(format!("definition {d} places an instance on a tag that is not there"));
        }
        for i in &def.instances {
            *parents.get_mut(i.def).ok_or(format!("definition {d} places definition {} that is not there", i.def))? += 1;
        }
        check_mesh(&def.mesh).map_err(|e| format!("definition {d}'s mesh {e}"))?;
    }
    // Kahn's algorithm: a definition left with a parent after the rest are taken is in a cycle.
    let mut free: Vec<usize> = (0..n).filter(|&d| parents[d] == 0).collect();
    let mut taken = 0;
    while let Some(d) = free.pop() {
        taken += 1;
        for i in &model.defs[d].instances {
            parents[i.def] -= 1;
            if parents[i.def] == 0 {
                free.push(i.def);
            }
        }
    }
    if taken < n { Err("a definition is placed inside itself".into()) } else { Ok(()) }
}

fn check_mesh(m: &Mesh) -> Result<(), String> {
    let (v, e, f, c) = (m.vertices().len(), m.edges().len(), m.faces().len(), m.curves().len());
    let bad = m.vertices().iter().any(|x| x.edges.iter().any(|i| i.0 >= e))
        || m.edges().iter().any(|x| x.ends.iter().any(|i| i.0 >= v) || x.faces.iter().any(|i| i.0 >= f) || x.curve.is_some_and(|i| i.0 >= c))
        || m.faces().iter().any(|x| x.outer.is_empty() || x.outer.iter().chain(x.holes.iter().flatten()).any(|h| h.edge.0 >= e || h.from.0 >= v));
    if bad { Err("refers to an element that is not there".into()) } else { Ok(()) }
}

/// The model as format version 1 wrote it.
#[derive(Deserialize)]
struct ModelV1 {
    defs: Vec<DefinitionV1>,
    versions: u64,
}

#[derive(Deserialize)]
struct DefinitionV1 {
    name: String,
    group: bool,
    mesh: Mesh,
    instances: Vec<InstanceV1>,
    version: u64,
}

#[derive(Deserialize)]
struct InstanceV1 {
    def: DefId,
    transform: DAffine3,
}

impl From<ModelV1> for Model {
    fn from(m: ModelV1) -> Model {
        let defs = m.defs.into_iter().map(|d| {
            let instances = d.instances.into_iter().map(|i| Instance { def: i.def, transform: i.transform, tag: UNTAGGED }).collect();
            Definition { name: d.name, group: d.group, mesh: d.mesh, instances, sections: Vec::new(), guides: Vec::new(), version: d.version }
        });
        Model { defs: defs.collect(), versions: m.versions, ..Model::default() }
    }
}

/// The model as format version 2 wrote it. The order of the fields is the file's.
#[derive(Deserialize)]
struct ModelV2 {
    defs: Vec<DefinitionV2>,
    versions: u64,
    tags: Vec<Tag>,
    scenes: Vec<Scene>,
    active_section: Option<SectionRef>,
    camera: Option<Camera>,
}

#[derive(Deserialize)]
struct DefinitionV2 {
    name: String,
    group: bool,
    mesh: Mesh,
    instances: Vec<Instance>,
    sections: Vec<SectionPlane>,
    version: u64,
}

impl From<ModelV2> for Model {
    fn from(m: ModelV2) -> Model {
        let defs = m.defs.into_iter().map(|d| {
            Definition { name: d.name, group: d.group, mesh: d.mesh, instances: d.instances, sections: d.sections, guides: Vec::new(), version: d.version }
        });
        Model { defs: defs.collect(), versions: m.versions, tags: m.tags, scenes: m.scenes, active_section: m.active_section, camera: m.camera, ..Model::default() }
    }
}

/// The model as format version 3 wrote it. The order of the fields is the file's.
#[derive(Deserialize)]
struct ModelV3 {
    defs: Vec<Definition>,
    versions: u64,
    tags: Vec<Tag>,
    scenes: Vec<Scene>,
    active_section: Option<SectionRef>,
    camera: Option<Camera>,
}

impl From<ModelV3> for Model {
    fn from(m: ModelV3) -> Model {
        Model { defs: m.defs, versions: m.versions, tags: m.tags, scenes: m.scenes, active_section: m.active_section, camera: m.camera, ..Model::default() }
    }
}

/// Writes `bytes` to `path` atomically: to a temporary file beside it, flushed to disk, then
/// renamed over it. On failure the file at `path` is as it was and the temporary file is gone (FILE-006).
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let written = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)?;
        // On Unix the rename itself lasts through a power cut only once its folder is flushed; some
        // filesystems refuse that, and the file is replaced either way.
        #[cfg(unix)]
        if let Ok(dir) = fs::File::open(path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."))) {
            let _ = dir.sync_all();
        }
        Ok(())
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

/// The model in the file at `path`, or why there is none.
pub fn read(path: &Path) -> Result<Model, String> {
    decode(&fs::read(path).map_err(|e| e.to_string())?)
}

/// Where autosave keeps the recovery copy of the document at `path`: `AutoSave_<file name>` beside it (FILE-008).
pub fn recovery(path: &Path) -> PathBuf {
    let mut name = OsString::from("AutoSave_");
    name.push(path.file_name().unwrap_or_default());
    path.with_file_name(name)
}
