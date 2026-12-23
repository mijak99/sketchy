//! The document's file: New, Open, Save, Save As, the unsaved-changes question, autosave and
//! recovery (spec: document-files.md).

use std::fs;
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime};

use sketchy_core::section::SectionPlane;
use sketchy_core::{dxf_export, dxf_import};
use sketchy_core::file::{self, EXTENSION};
use sketchy_core::gltf_import::{self, Imported};
use sketchy_core::model::{Model, ROOT};

use super::{Action, App};

// The file dialogs are answered in code in tests.
#[cfg(test)]
use rfd as _;

/// Seconds between autosaves: 5 minutes (FILE-008).
pub const AUTOSAVE_SECS: f64 = 300.0;

/// What waits on the answer to "Save changes?" (FILE-003).
#[derive(Clone, Debug, PartialEq)]
pub enum Then {
    New,
    Open(PathBuf),
    Exit,
}

/// A question or message over the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Save changes before going on? (FILE-003)
    Save(Then),
    /// Open the recovery copy of this document, written at this time, or its file? (FILE-009)
    Recover(PathBuf, String),
    /// A file that could not be opened or saved, and why (FILE-004, FILE-006).
    Failed(String),
}

/// A file being read or written on another thread (FILE-007). `path` is the document's file,
/// also for an autosave, which writes its recovery copy, and for an open of the recovery copy.
pub enum Job {
    Save { thread: JoinHandle<std::io::Result<()>>, path: PathBuf, edits: u64, autosave: bool },
    Open { thread: JoinHandle<Result<Model, String>>, path: PathBuf, recovered: bool },
    /// A glTF binary or DXF drawing being read for File > Import... (GLTF-001, DXF-001).
    Import { thread: JoinHandle<Result<Loaded, String>>, path: PathBuf },
    /// A section cut being written as DXF (DXFX-001).
    Export { thread: JoinHandle<std::io::Result<()>>, path: PathBuf },
}

/// What an import file read holds, by the file's extension (DXF-001).
pub(super) enum Loaded {
    Gltf(Imported),
    Dxf(dxf_import::Imported),
}

fn name_of(path: Option<&Path>) -> String {
    path.and_then(Path::file_name).map_or("Untitled".into(), |n| n.to_string_lossy().into_owned())
}

/// The local time of `t`, as the status bar and the recovery question show it.
fn clock(t: SystemTime) -> String {
    chrono::DateTime::<chrono::Local>::from(t).format("%H:%M").to_string()
}

impl App {
    /// The document has changes its file does not hold (FILE-002).
    pub fn modified(&self) -> bool {
        self.edits != self.saved
    }

    /// A file is being read to replace the document (FILE-007).
    pub fn opening(&self) -> bool {
        matches!(self.job, Some(Job::Open { .. }))
    }

    /// The document's file name, or Untitled.
    pub fn name(&self) -> String {
        name_of(self.file.as_deref())
    }

    /// The window's title; while a file is being opened, that file's (FILE-002).
    pub fn title(&self) -> String {
        let (name, star) = match &self.job {
            Some(Job::Open { path, recovered, .. }) => (name_of(Some(path)), *recovered),
            _ => (self.name(), self.modified()),
        };
        format!("{name}{} - sketchy", if star { "*" } else { "" })
    }

    /// New, Open... or Exit, asking first to save changes (FILE-003).
    pub fn request(&mut self, then: Then) {
        self.wait();
        // A save that just failed says why first.
        if self.ask.is_some() {
            return;
        }
        if self.modified() {
            self.ask = Some(Ask::Save(then));
        } else {
            self.proceed(then);
        }
    }

    /// The answer to "Save changes?": Save, Don't Save, or `None` for Cancel (FILE-003). Going
    /// on after Save waits for the file to be written, and does not go on if it was not.
    pub fn answer_save(&mut self, save: Option<bool>) {
        let Some(Ask::Save(then)) = self.ask.take() else { return };
        match save {
            Some(true) => {
                self.save();
                self.wait();
                if !self.modified() {
                    self.proceed(then);
                }
            }
            Some(false) => self.proceed(then),
            None => {}
        }
    }

    /// The answer to the recovery question: the recovery copy (`true`) or the file (FILE-009).
    pub fn answer_recover(&mut self, copy: bool) {
        if let Some(Ask::Recover(path, _)) = self.ask.take() {
            self.start_open(path, copy);
        }
    }

    /// Closes the document cleanly, deleting its recovery copy (FILE-008), and does `then`. An
    /// open closes it only once the other file is read, unless it is the same file.
    fn proceed(&mut self, then: Then) {
        if let Some(p) = &self.file
            && !matches!(&then, Then::Open(path) if path != p)
        {
            let _ = fs::remove_file(file::recovery(p));
        }
        match then {
            Then::New => self.replace(Model::default(), None),
            Then::Open(path) => match fs::metadata(file::recovery(&path)).and_then(|m| m.modified()) {
                Ok(written) => self.ask = Some(Ask::Recover(path, clock(written))),
                Err(_) => self.start_open(path, false),
            },
            Then::Exit => self.quit = true,
        }
    }

    /// Puts `model` in place of the document, as the document at `file`, with nothing to undo.
    fn replace(&mut self, model: Model, file: Option<PathBuf>) {
        let opened = file.is_some();
        *self = App {
            model,
            file,
            viewport: self.viewport,
            show_axes: self.show_axes,
            show_tray: self.show_tray,
            document: self.document + 1,
            now: self.now,
            autosave_clock: self.now,
            #[cfg(test)]
            picked: self.picked.take(),
            ..App::default()
        };
        self.load();
        // A document opens at the view it was saved with; one without, at its extents (SCN-009).
        match self.model.camera.take() {
            Some(camera) => self.camera = camera,
            None if opened => self.run(Action::ZoomExtents),
            None => {}
        }
    }

    /// File > Open...: picks a file, then opens it (FILE-001).
    pub fn open(&mut self) {
        if let Some(path) = self.pick(false) {
            self.request(Then::Open(path));
        }
    }

    /// File > Save: to the document's file, or as Save As... for a document never saved (FILE-001).
    pub fn save(&mut self) {
        match self.file.clone() {
            Some(path) => self.start_save(path, false),
            None => self.save_as(),
        }
    }

    /// File > Save As... (FILE-001).
    pub fn save_as(&mut self) {
        if let Some(mut path) = self.pick(true) {
            if path.extension().is_none() {
                path.set_extension(EXTENSION);
            }
            self.start_save(path, false);
        }
    }

    /// File > Import...: picks a glTF binary or a DXF drawing and reads it on another thread (GLTF-001, DXF-001).
    pub fn import(&mut self) {
        let Some(path) = self.pick_import() else { return };
        self.wait();
        let from = path.clone();
        let dxf = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("dxf"));
        let thread = thread::spawn(move || {
            let bytes = fs::read(&from).map_err(|e| e.to_string())?;
            if dxf {
                let name = Path::new(&from).file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
                dxf_import::import(&bytes, &name).map(Loaded::Dxf)
            } else {
                gltf_import::import(&bytes).map(Loaded::Gltf)
            }
        });
        self.job = Some(Job::Import { thread, path });
    }

    /// Export Section as DXF: writes the cut of `plane`, in model coordinates, through what the
    /// viewport draws to a file picked (DXFX-001).
    pub fn export_section(&mut self, plane: &SectionPlane) {
        self.wait();
        // A save that just failed says why first.
        if self.ask.is_some() {
            return;
        }
        let bytes = match dxf_export::export(&self.model, &self.placements, plane) {
            Ok(bytes) => bytes,
            Err(e) => {
                self.ask = Some(Ask::Failed(format!("Could not export the section: {e}")));
                return;
            }
        };
        let Some(mut path) = self.pick_export() else { return };
        if path.extension().is_none() {
            path.set_extension("dxf");
        }
        let to = path.clone();
        self.job = Some(Job::Export { thread: thread::spawn(move || file::write(&to, &bytes)), path });
    }

    /// Adds what a file read holds to the top level, as one undo step (GLTF-001, GLTF-006, DXF-010).
    fn add_imported(&mut self, loaded: Loaded, path: &Path) {
        self.cancel();
        self.steps.commit("Import", self.model.snapshot(&[ROOT]));
        match loaded {
            Loaded::Gltf(imported) => {
                let (groups, skipped) = (imported.groups.len(), imported.skipped);
                imported.add_to(&mut self.model);
                self.edits += 1;
                self.load();
                self.saved_label = format!("Imported {groups} group{}", if groups == 1 { "" } else { "s" });
                if skipped > 0 {
                    self.saved_label += &format!(", skipped {skipped} mesh primitive{} that {} not triangles", if skipped == 1 { "" } else { "s" }, if skipped == 1 { "is" } else { "are" });
                }
            }
            Loaded::Dxf(imported) => {
                let (layers, unitless) = (imported.layers.len(), imported.unitless);
                let skipped: Vec<(String, usize)> = imported.skipped.iter().map(|(k, v)| (k.clone(), *v)).collect();
                let name = name_of(Some(path));
                imported.add_to(&mut self.model);
                self.edits += 1;
                self.load();
                self.saved_label = format!("Imported {name}: {layers} layer{}", if layers == 1 { "" } else { "s" });
                if unitless {
                    self.saved_label += ", unitless, read as millimetres";
                }
                for (kind, count) in skipped {
                    self.saved_label += &format!(", skipped {count} {kind}");
                }
            }
        }
    }

    /// The file the Open (`save` false) or Save As dialog returns (ADR 0006); tests answer in `picked`.
    #[cfg(not(test))]
    fn pick(&mut self, save: bool) -> Option<PathBuf> {
        let mut dialog = rfd::FileDialog::new().add_filter("sketchy document", &[EXTENSION]);
        if let Some(dir) = self.file.as_deref().and_then(Path::parent) {
            dialog = dialog.set_directory(dir);
        }
        if save {
            let name = self.file.as_deref().and_then(Path::file_name).map_or(format!("Untitled.{EXTENSION}"), |n| n.to_string_lossy().into_owned());
            dialog.set_file_name(name).save_file()
        } else {
            dialog.pick_file()
        }
    }

    #[cfg(test)]
    fn pick(&mut self, _save: bool) -> Option<PathBuf> {
        self.picked.take()
    }

    /// The glTF binary or DXF drawing the Import dialog returns (ADR 0006, DXF-001); tests answer in `picked`.
    #[cfg(not(test))]
    fn pick_import(&mut self) -> Option<PathBuf> {
        let mut dialog = rfd::FileDialog::new().add_filter("glTF binary", &["glb"]).add_filter("DXF drawing", &["dxf"]);
        if let Some(dir) = self.file.as_deref().and_then(Path::parent) {
            dialog = dialog.set_directory(dir);
        }
        dialog.pick_file()
    }

    #[cfg(test)]
    fn pick_import(&mut self) -> Option<PathBuf> {
        self.picked.take()
    }

    /// The DXF file the Export dialog returns (ADR 0006, DXFX-001); tests answer in `picked`.
    #[cfg(not(test))]
    fn pick_export(&mut self) -> Option<PathBuf> {
        let mut dialog = rfd::FileDialog::new().add_filter("DXF drawing", &["dxf"]);
        if let Some(dir) = self.file.as_deref().and_then(Path::parent) {
            dialog = dialog.set_directory(dir);
        }
        let name = self.file.as_deref().and_then(Path::file_stem).map_or("Untitled".into(), |n| n.to_string_lossy());
        dialog.set_file_name(format!("{name}.dxf")).save_file()
    }

    #[cfg(test)]
    fn pick_export(&mut self) -> Option<PathBuf> {
        self.picked.take()
    }

    fn start_open(&mut self, path: PathBuf, recovered: bool) {
        let from = if recovered { file::recovery(&path) } else { path.clone() };
        self.job = Some(Job::Open { thread: thread::spawn(move || file::read(&from)), path, recovered });
    }

    /// Writes the document to `path`, or for an autosave its recovery copy, on another thread (FILE-006, FILE-007).
    fn start_save(&mut self, path: PathBuf, autosave: bool) {
        self.wait();
        // The file keeps the view it was saved with (SCN-009); the document holds only the model.
        self.model.camera = Some(self.camera);
        let bytes = file::encode(&self.model);
        self.model.camera = None;
        let to = if autosave { file::recovery(&path) } else { path.clone() };
        let thread = thread::spawn(move || file::write(&to, &bytes));
        self.job = Some(Job::Save { thread, path, edits: self.edits, autosave });
    }

    /// Waits for the file being read or written, and takes it in (FILE-007).
    pub fn wait(&mut self) {
        let Some(job) = self.job.take() else { return };
        match job {
            Job::Save { thread, path, edits, autosave } => match thread.join().expect("writing a file does not panic") {
                Ok(()) if autosave => {
                    if self.saved_label.starts_with("Autosave failed") {
                        self.saved_label.clear();
                    }
                    self.autosaved = edits;
                    self.autosave_clock = self.now;
                }
                Ok(()) => {
                    // After Save As, the old file's recovery copy goes too.
                    for p in self.file.iter().chain([&path]) {
                        let _ = fs::remove_file(file::recovery(p));
                    }
                    self.file = Some(path);
                    (self.saved, self.autosaved, self.autosave_clock) = (edits, edits, self.now);
                    self.saved_label = format!("Saved {}", clock(SystemTime::now()));
                }
                Err(e) if autosave => {
                    self.saved_label = format!("Autosave failed: {e}");
                    self.autosave_clock = self.now;
                }
                Err(e) => self.ask = Some(Ask::Failed(format!("Could not save \"{}\": {e}", name_of(Some(&path))))),
            },
            Job::Import { thread, path } => match thread.join().expect("reading a file does not panic") {
                Ok(loaded) => self.add_imported(loaded, &path),
                Err(e) => self.ask = Some(Ask::Failed(format!("Could not import \"{}\": {e}", name_of(Some(&path))))),
            },
            Job::Export { thread, path } => match thread.join().expect("writing a file does not panic") {
                Ok(()) => self.saved_label = format!("Exported {}", name_of(Some(&path))),
                Err(e) => self.ask = Some(Ask::Failed(format!("Could not export \"{}\": {e}", name_of(Some(&path))))),
            },
            Job::Open { thread, path, recovered } => match thread.join().expect("reading a file does not panic") {
                Ok(model) => {
                    if let Some(old) = &self.file
                        && *old != path
                    {
                        let _ = fs::remove_file(file::recovery(old));
                    }
                    self.replace(model, Some(path));
                    if recovered {
                        // Unsaved changes the recovery copy already holds.
                        (self.edits, self.autosaved) = (1, 1);
                    }
                }
                Err(e) => self.ask = Some(Ask::Failed(format!("Could not open \"{}\": {e}", name_of(Some(&path))))),
            },
        }
    }

    /// Each frame: takes in a finished file, closes the window once allowed, and autosaves when due (FILE-007, FILE-008).
    pub(super) fn files(&mut self, ctx: &egui::Context) {
        self.now = ctx.input(|i| i.time);
        if let Some(job) = &self.job {
            let done = match job {
                Job::Save { thread, .. } | Job::Export { thread, .. } => thread.is_finished(),
                Job::Open { thread, .. } => thread.is_finished(),
                Job::Import { thread, .. } => thread.is_finished(),
            };
            if done {
                self.wait();
            } else {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }
        if self.quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if let Some(path) = self.file.clone()
            && self.job.is_none()
            && self.modified()
            && self.edits != self.autosaved
        {
            let left = self.autosave_clock + AUTOSAVE_SECS - self.now;
            if left <= 0.0 {
                self.start_save(path, true);
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(left));
            }
        }
    }

    /// The question or message showing, if any (FILE-003, FILE-009, FILE-004).
    pub(super) fn file_dialog(&mut self, ctx: &egui::Context) {
        let Some(ask) = self.ask.clone() else { return };
        let (text, buttons): (String, &[&str]) = match &ask {
            Ask::Save(_) => (format!("Save changes to \"{}\"?", self.name()), &["Save", "Don't Save", "Cancel"]),
            Ask::Recover(path, time) => (
                format!("\"{}\" was not closed properly. Open the recovery copy written at {time}?", name_of(Some(path))),
                &["Open Recovery Copy", "Open Saved File"],
            ),
            Ask::Failed(message) => (message.clone(), &["OK"]),
        };
        let mut chosen = None;
        let modal = egui::Modal::new(egui::Id::unique("file question")).show(ctx, |ui| {
            ui.label(text);
            ui.horizontal(|ui| {
                for (i, b) in buttons.iter().enumerate() {
                    if ui.button(*b).clicked() {
                        chosen = Some(i);
                    }
                }
            });
        });
        match (ask, chosen) {
            (Ask::Save(_), Some(i @ (0 | 1))) => self.answer_save(Some(i == 0)),
            (Ask::Recover(..), Some(i)) => self.answer_recover(i == 0),
            // Cancel, OK, Esc or a click outside.
            (_, Some(_)) => self.ask = None,
            _ if modal.should_close() => self.ask = None,
            _ => {}
        }
    }

    /// The status bar's file part: the file being opened, or the last save (FILE-007).
    pub(super) fn file_status(&self, ui: &mut egui::Ui) {
        if let Some(Job::Import { path, .. }) = &self.job {
            ui.add(egui::ProgressBar::new(0.0).animate(true).desired_width(220.0).text(format!("Importing {}", name_of(Some(path)))));
        } else if let Some(Job::Open { path, .. }) = &self.job {
            // file::read reads the file in one call, so the bar is indeterminate.
            ui.add(egui::ProgressBar::new(0.0).animate(true).desired_width(220.0).text(format!("Opening {}", name_of(Some(path)))));
        } else {
            ui.label(&self.saved_label);
        }
    }
}
