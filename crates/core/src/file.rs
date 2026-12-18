//! The native document file (spec: document-files.md, ADR 0005): a magic header, the format
//! version, then the model in postcard. Writes are atomic, and a file read is checked before
//! the model is used.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::mesh::Mesh;
use crate::model::Model;

pub const MAGIC: &[u8; 8] = b"SKETCHY\0";
/// The format version this build writes, and the newest it reads (FILE-004).
pub const VERSION: u32 = 1;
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
    match u32::from_le_bytes(*version) {
        VERSION => {}
        v if v > VERSION => {
            return Err(format!("saved in format version {v} by a newer sketchy; this one reads up to version {VERSION}, so open it with a newer sketchy"));
        }
        v => return Err(format!("damaged: unknown format version {v}")),
    }
    let (model, rest): (Model, _) = postcard::take_from_bytes(body).map_err(|e| format!("damaged: {e}"))?;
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
    let mut parents = vec![0usize; n];
    for (d, def) in model.defs.iter().enumerate() {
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
