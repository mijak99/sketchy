//! The window's panels (modeler-ux.md, Screen) and the viewport's navigation input.

use egui::{Color32, Key, Modifiers, PointerButton, Pos2, Rect, Sense, Stroke, Vec2};
use glam::{DAffine3, DVec2, DVec3};
use sketchy_core::camera::{Camera, StandardView};
use std::collections::HashMap;
use std::path::PathBuf;

use sketchy_core::guide::GuideItem;
use sketchy_core::inference::{Arrow, DWELL, Engine, Inference, Kind, MeshIndex, Placed, Probe, RADIUS_PX, pick, pick_entity, screen_nearest};
use sketchy_core::mesh::{Edge, EdgeId, TOLERANCE, VertexId};
use sketchy_core::model::{DefId, Definition, Model, Placement, Scene, Snapshot, Tag, UNTAGGED};
use sketchy_core::section::SectionPlane;
use sketchy_core::select::{self, Entity, Op, Selection};
use sketchy_core::transform::{Bent, Items};
use sketchy_core::undo::History;
use sketchy_core::units::{format_length, parse_length};

mod document;

use document::{Ask, Job};
pub use document::Then;

use crate::axes::AxesTool;
use crate::guides::{Outcome, ProtractorTool, TapeTool};
use crate::line::{Commit, LineTool};
use crate::offset::OffsetTool;
use crate::pushpull::PushPullTool;
use crate::shapes::{Shape, ShapeTool, Typed};
use crate::transform::{MoveTool, RotateTool, ScaleTool, grips};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Lasso,
    Eraser,
    Line,
    Shape(Shape),
    PushPull,
    Offset,
    Move,
    Rotate,
    Scale,
    TapeMeasure,
    Protractor,
    Axes,
    Orbit,
    Pan,
    Zoom,
    ZoomWindow,
    SectionPlane,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Tool(Tool),
    ZoomExtents,
    Previous,
    MakeComponent,
}

/// A command the search box runs: a tool's action, or one of the fixed commands (SRCH-002).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Command {
    Run(Action),
    New,
    Open,
    Save,
    SaveAs,
    Import,
    Undo,
    Redo,
    SelectAll,
    SelectNone,
    Delete,
    DeleteGuides,
}

/// A toolbar button: icon name (icons.md), tool name, shortcut, and what it does
/// (`None` while the tool is not built yet).
type Button = (&'static str, &'static str, &'static str, Option<Action>);

/// The tool set, one row per pair, in SketchUp's Large Tool Set order.
pub const TOOLBAR: &[&[Button]] = &[
    &[("select", "Select", "Space", Some(Action::Tool(Tool::Select))), ("lasso", "Lasso", "Shift+Space", Some(Action::Tool(Tool::Lasso)))],
    &[("paint-bucket", "Paint Bucket", "B", None), ("eraser", "Eraser", "E", Some(Action::Tool(Tool::Eraser)))],
    &[("make-component", "Make Component", "G", Some(Action::MakeComponent))],
    &[("line", "Line", "L", Some(Action::Tool(Tool::Line)))],
    &[
        ("rectangle", "Rectangle", "R", Some(Action::Tool(Tool::Shape(Shape::Rectangle)))),
        ("rotated-rectangle", "Rotated Rectangle", "", Some(Action::Tool(Tool::Shape(Shape::RotatedRectangle)))),
    ],
    &[("circle", "Circle", "C", Some(Action::Tool(Tool::Shape(Shape::Circle)))), ("polygon", "Polygon", "", Some(Action::Tool(Tool::Shape(Shape::Polygon))))],
    &[("arc", "Arc", "", Some(Action::Tool(Tool::Shape(Shape::Arc)))), ("two-point-arc", "2 Point Arc", "A", Some(Action::Tool(Tool::Shape(Shape::TwoPointArc))))],
    &[("move", "Move", "M", Some(Action::Tool(Tool::Move))), ("push-pull", "Push/Pull", "P", Some(Action::Tool(Tool::PushPull)))],
    &[("rotate", "Rotate", "Q", Some(Action::Tool(Tool::Rotate))), ("follow-me", "Follow Me", "", None)],
    &[("scale", "Scale", "S", Some(Action::Tool(Tool::Scale))), ("offset", "Offset", "F", Some(Action::Tool(Tool::Offset)))],
    &[("tape-measure", "Tape Measure", "T", Some(Action::Tool(Tool::TapeMeasure))), ("dimensions", "Dimensions", "", None)],
    &[("protractor", "Protractor", "", Some(Action::Tool(Tool::Protractor))), ("text", "Text", "", None)],
    &[("axes", "Axes", "", Some(Action::Tool(Tool::Axes)))],
    &[("orbit", "Orbit", "O", Some(Action::Tool(Tool::Orbit))), ("pan", "Pan", "H", Some(Action::Tool(Tool::Pan)))],
    &[("zoom", "Zoom", "Z", Some(Action::Tool(Tool::Zoom))), ("zoom-window", "Zoom Window", "", Some(Action::Tool(Tool::ZoomWindow)))],
    &[("zoom-extents", "Zoom Extents", "Shift+Z", Some(Action::ZoomExtents)), ("previous", "Previous", "", Some(Action::Previous))],
    &[("section-plane", "Section Plane", "", Some(Action::Tool(Tool::SectionPlane)))],
];

pub const MENUS: [&str; 8] = ["File", "Edit", "View", "Camera", "Draw", "Tools", "Window", "Help"];
pub const TRAY: [&str; 6] = ["Entity Info", "Materials", "Components", "Tags", "Scenes", "Outliner"];
const DRAW_MENU: [&str; 7] = ["Line", "Arc", "2 Point Arc", "Rectangle", "Rotated Rectangle", "Circle", "Polygon"];
const TOOLS_MENU: [&str; 16] = [
    "Select", "Lasso", "Eraser", "Paint Bucket", "Move", "Rotate", "Scale", "Push/Pull", "Follow Me",
    "Offset", "Tape Measure", "Protractor", "Axes", "Dimensions", "Text", "Section Plane",
];
/// Seconds a scene transition takes, SketchUp's default (SCN-005).
const SCENE_SECS: f64 = 2.0;

/// Orbit speed, radians per point dragged.
const ORBIT_SPEED: f64 = 0.006;
/// Zoom per scroll line; below 1 zooms in.
const SCROLL_ZOOM: f64 = 0.8;
/// Scrolls closer together than this, in seconds, are one step for Previous.
const SCROLL_GAP: f64 = 0.5;

const RED_AXIS: Color32 = Color32::from_rgb(217, 26, 26);
const GREEN_AXIS: Color32 = Color32::from_rgb(26, 153, 26);
const BLUE_AXIS: Color32 = Color32::from_rgb(26, 26, 217);
const MAGENTA: Color32 = Color32::from_rgb(230, 0, 230);
/// Selected entities, the selection box and edges the Eraser has marked.
const SELECTED: Color32 = Color32::from_rgb(0, 0, 255);
/// Section planes: the active one, and the others (SCN-008).
const SECTION_ACTIVE: Color32 = Color32::from_rgb(255, 120, 0);
const SECTION: Color32 = Color32::from_rgb(120, 120, 120);
/// Guide lines and points (GUIDE-004).
const GUIDE: Color32 = Color32::from_rgb(90, 90, 90);

/// What the Eraser does to the edges it marks (ERASE-003).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EraserMode {
    Erase,
    Hide,
    Soften,
    Unsoften,
}

impl EraserMode {
    fn of(m: Modifiers) -> Self {
        // Ctrl is Option on macOS, and Alt's unsoften is Option+Shift there.
        let (soften, unsoften) = if cfg!(target_os = "macos") { (m.alt, m.alt && m.shift) } else { (m.ctrl, m.alt) };
        if unsoften {
            Self::Unsoften
        } else if soften {
            Self::Soften
        } else if m.shift {
            Self::Hide
        } else {
            Self::Erase
        }
    }
}

/// How the Select or Lasso tool's picks change the selection under the modifiers held (SEL-003).
fn select_op(m: Modifiers, lasso: bool) -> Op {
    let add = if lasso || cfg!(target_os = "macos") { m.alt } else { m.ctrl };
    match (add, m.shift) {
        (true, true) => Op::Remove,
        (true, false) => Op::Add,
        (false, true) => Op::Toggle,
        (false, false) => Op::Replace,
    }
}

/// A modifier key tapped on its own: pressed and released with no other key pressed in between,
/// as the copy and auto-fold toggles fire, so Ctrl+Z does not toggle copying (XFORM-006).
#[derive(Default)]
struct Tap {
    held: bool,
    alone: bool,
}

impl Tap {
    /// One frame's input: whether the modifier is down and whether another key was pressed.
    /// True when this frame ends a tap.
    fn update(&mut self, down: bool, other_key: bool) -> bool {
        if down && !self.held {
            self.alone = true;
        }
        self.alone &= !other_key;
        let tapped = self.held && !down && self.alone;
        self.held = down;
        tapped
    }
}

/// egui reports the modifier keys themselves as key events; pressing one is not "another key".
fn is_modifier(key: egui::Key) -> bool {
    use egui::Key::*;
    matches!(key, ShiftLeft | ShiftRight | ControlLeft | ControlRight | AltLeft | AltRight | SuperLeft | SuperRight)
}

/// Why a Move was refused (XFORM-003).
const BENT: &str = if cfg!(target_os = "macos") {
    "Moving this would bend a face out of its plane. Command = toggle Auto-fold."
} else {
    "Moving this would bend a face out of its plane. Alt = toggle Auto-fold."
};

/// Edges and faces as what a transform moves.
fn items_of<'a>(entities: impl IntoIterator<Item = &'a Entity>) -> Items {
    let mut items = Items::default();
    for e in entities {
        match *e {
            Entity::Edge(x) => items.edges.push(x),
            Entity::Face(f) => items.faces.push(f),
            Entity::Instance(i) => items.instances.push(i),
            Entity::Section(i) => items.sections.push(i),
        }
    }
    items
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    Dot,
    Cross,
    Square,
    Diamond,
}

/// How an inference shows at the cursor (modeler-ux.md, Inference): a marker for a point,
/// and the colour of its marker or line.
pub fn shown_as(kind: Kind) -> (Option<Marker>, Color32) {
    match kind {
        Kind::Endpoint => (Some(Marker::Dot), Color32::from_rgb(0, 170, 0)),
        Kind::Midpoint => (Some(Marker::Dot), Color32::from_rgb(0, 200, 210)),
        Kind::Intersection => (Some(Marker::Cross), Color32::BLACK),
        Kind::GuidePoint => (Some(Marker::Dot), Color32::BLACK),
        Kind::OnEdge => (Some(Marker::Square), Color32::from_rgb(220, 0, 0)),
        Kind::OnFace => (Some(Marker::Diamond), Color32::from_rgb(0, 0, 220)),
        Kind::Axis(0) | Kind::FromPoint(0) => (None, RED_AXIS),
        Kind::Axis(1) | Kind::FromPoint(1) => (None, GREEN_AXIS),
        Kind::Axis(_) | Kind::FromPoint(_) => (None, BLUE_AXIS),
        Kind::Parallel | Kind::Perpendicular => (None, MAGENTA),
        Kind::OnGuide => (None, GUIDE),
        Kind::Free => (None, Color32::BLACK),
    }
}

/// The Line tool's segment takes the colour of the inference it runs along, else black (LINE-003).
fn segment_colour(start: DVec3, inf: &Inference) -> Color32 {
    inf.guides.iter().find(|g| g.from == start).map_or(Color32::BLACK, |g| shown_as(g.kind).1)
}

fn ndc_in(viewport: Rect, p: Pos2) -> DVec2 {
    DVec2::new(
        ((p.x - viewport.left()) / viewport.width() * 2.0 - 1.0) as f64,
        (1.0 - (p.y - viewport.top()) / viewport.height() * 2.0) as f64,
    )
}

fn probe(camera: &Camera, viewport: Rect, p: Pos2) -> Probe<'_> {
    Probe {
        camera,
        aspect: (viewport.width() / viewport.height()) as f64,
        height_px: viewport.height() as f64,
        ndc: ndc_in(viewport, p),
    }
}

/// The search box under way (SRCH-001..SRCH-004).
#[derive(Default)]
struct Search {
    query: String,
    /// The highlighted row.
    selected: usize,
    /// The frame the box was opened, which focuses it once.
    fresh: bool,
}

pub struct App {
    pub camera: Camera,
    pub tool: Tool,
    pub show_axes: bool,
    pub show_tray: bool,
    /// The viewport's rectangle in points, from the last frame.
    pub viewport: Rect,
    history: Vec<Camera>,
    last_scroll: f64,
    /// Where the current drag started, and the model point under it.
    press: Pos2,
    grab: DVec3,
    /// The document.
    pub model: Model,
    /// The edit context: the instance indexes from the top level to the definition being edited (GRP-005).
    pub path: Vec<usize>,
    /// The edit context's definition in model coordinates, which the tools edit; put back in the
    /// model after each change.
    pub work: Definition,
    /// Every definition drawn, refreshed when the model changes.
    pub placements: Vec<Placement>,
    /// Each definition's spatial index, and the version of its mesh it was built for.
    indexes: HashMap<DefId, (u64, MeshIndex)>,
    /// The Create Component dialog's name while it is open (GRP-001).
    naming: Option<String>,
    engine: Engine,
    line: LineTool,
    shape: ShapeTool,
    push: PushPullTool,
    offset: OffsetTool,
    mover: MoveTool,
    rotate: RotateTool,
    scale: ScaleTool,
    tape: TapeTool,
    protractor: ProtractorTool,
    axes: AxesTool,
    /// The cursor's inference while a drawing tool is active.
    inference: Option<Inference>,
    /// Shift or Alt was down in the last frame.
    lock_held: bool,
    /// Taps of the copy and auto-fold modifiers (XFORM-006, XFORM-003).
    copy_tap: Tap,
    fold_tap: Tap,
    /// Why the last operation was refused, shown in the status bar until the next one.
    error: Option<&'static str>,
    /// Text typed into the Measurements box, and whether it failed to apply.
    typed: String,
    typed_bad: bool,
    pub selection: Selection,
    /// Undo and redo steps, each the definitions it changed.
    steps: History<Snapshot>,
    /// Edges the Eraser has marked in the click or drag under way; `None` with none under way.
    marked: Option<Vec<EdgeId>>,
    /// The selection box's or lasso's points from the press; `None` with no drag under way, or after Esc.
    outline: Option<Vec<Pos2>>,
    /// The document's file; `None` until it is first saved (FILE-001).
    pub file: Option<PathBuf>,
    /// Changes made to the document, and how many of them its file and its recovery copy hold (FILE-002, FILE-008).
    edits: u64,
    saved: u64,
    autosaved: u64,
    /// egui's time this frame, and at the last save, autosave or open, which autosave counts from.
    now: f64,
    autosave_clock: f64,
    /// The file being read or written (FILE-007).
    job: Option<Job>,
    /// The question or message over the window (FILE-003, FILE-009).
    ask: Option<Ask>,
    /// The status bar's "Saved 14:32", why an autosave failed, or what an import added (FILE-007, FILE-008, GLTF-005).
    saved_label: String,
    /// Changes when the document is replaced, so the renderer drops the old one's buffers.
    pub document: u64,
    /// The window may close.
    quit: bool,
    /// The scene last added or gone to, which Update, Delete and the moves act on (SCN-004).
    scene: Option<usize>,
    /// A scene transition under way: from, to, and when it started (SCN-005).
    transition: Option<(Camera, Camera, f64)>,
    /// Where the active section plane cuts the faces drawn (SCN-007).
    cut: Vec<[DVec3; 2]>,
    /// The search box, open with Shift+S (SRCH-001); `None` when closed.
    search: Option<Search>,
    /// What the next file dialog answers in tests.
    #[cfg(test)]
    picked: Option<PathBuf>,
}

impl Default for App {
    fn default() -> Self {
        let mut app = Self {
            camera: Camera::default(),
            tool: Tool::Select,
            show_axes: true,
            show_tray: true,
            viewport: Rect::NOTHING,
            history: Vec::new(),
            last_scroll: f64::NEG_INFINITY,
            press: Pos2::ZERO,
            grab: DVec3::ZERO,
            model: Model::default(),
            path: Vec::new(),
            work: Definition::default(),
            placements: Vec::new(),
            indexes: HashMap::new(),
            naming: None,
            engine: Engine::default(),
            line: LineTool::default(),
            shape: ShapeTool::new(Shape::Rectangle),
            push: PushPullTool::default(),
            offset: OffsetTool::default(),
            mover: MoveTool::default(),
            rotate: RotateTool::default(),
            scale: ScaleTool::default(),
            tape: TapeTool::default(),
            protractor: ProtractorTool::default(),
            axes: AxesTool::default(),
            inference: None,
            lock_held: false,
            copy_tap: Tap::default(),
            fold_tap: Tap::default(),
            error: None,
            typed: String::new(),
            typed_bad: false,
            selection: Selection::new(),
            steps: History::default(),
            marked: None,
            outline: None,
            file: None,
            edits: 0,
            saved: 0,
            autosaved: 0,
            now: 0.0,
            autosave_clock: 0.0,
            job: None,
            ask: None,
            saved_label: String::new(),
            document: 0,
            quit: false,
            scene: None,
            transition: None,
            cut: Vec::new(),
            search: None,
            #[cfg(test)]
            picked: None,
        };
        app.load();
        app
    }
}

/// Where a placement lies from the edit context (GRP-005).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owner {
    /// The definition being edited.
    Active,
    /// Inside its instance with this index.
    Child(usize),
    Outside,
}

/// The placed meshes inference and picking look at.
fn placed<'a>(model: &'a Model, indexes: &'a HashMap<DefId, (u64, MeshIndex)>, placements: &[Placement]) -> Vec<Placed<'a>> {
    placements.iter().map(|p| Placed { mesh: &model.defs[p.def].mesh, index: &indexes[&p.def].1, transform: p.transform }).collect()
}

/// The corners of the box `lo`..`hi`.
fn corners((lo, hi): (DVec3, DVec3)) -> [DVec3; 8] {
    std::array::from_fn(|i| DVec3::new([lo.x, hi.x][i & 1], [lo.y, hi.y][i >> 1 & 1], [lo.z, hi.z][i >> 2]))
}

/// The smallest box holding `points`.
fn bounds(points: impl IntoIterator<Item = DVec3>) -> Option<(DVec3, DVec3)> {
    points.into_iter().fold(None, |b, p| Some(b.map_or((p, p), |(lo, hi): (DVec3, DVec3)| (lo.min(p), hi.max(p)))))
}

/// The part of segment a-b inside `r`. In f64: the ends of a guide line project millions of pixels away.
fn clip_line(a: DVec2, b: DVec2, r: Rect) -> Option<[Pos2; 2]> {
    let (d, mut t0, mut t1) = (b - a, 0.0f64, 1.0f64);
    let [left, right, top, bottom] = [r.left(), r.right(), r.top(), r.bottom()].map(f64::from);
    for (p, q) in [(-d.x, a.x - left), (d.x, right - a.x), (-d.y, a.y - top), (d.y, bottom - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    (t0 <= t1).then(|| [t0, t1].map(|t| a + d * t).map(|p| Pos2::new(p.x as f32, p.y as f32)))
}

/// The status bar hint for a tool.
pub fn hint(tool: Tool) -> &'static str {
    match tool {
        Tool::Line => "Select start point.",
        Tool::Shape(s) => ShapeTool::new(s).hint(),
        Tool::PushPull => PushPullTool::default().hint(),
        Tool::Offset => OffsetTool::default().hint(),
        Tool::Move => MoveTool::default().hint(),
        Tool::Rotate => RotateTool::default().hint(),
        Tool::Scale => ScaleTool::default().hint(),
        Tool::TapeMeasure => TapeTool::default().hint(),
        Tool::Protractor => ProtractorTool::default().hint(),
        Tool::Axes => AxesTool::default().hint(),
        Tool::Select => "Select objects. Shift to extend select. Drag mouse to select multiple.",
        Tool::Lasso => {
            "Drag a loop around objects: clockwise selects what is inside, counter-clockwise what it touches. Shift = Toggle, Alt = Add, Shift+Alt = Subtract."
        }
        Tool::Eraser if cfg!(target_os = "macos") => {
            "Select objects to erase or drag mouse over multiple objects. Shift = Hide, Option = Soften, Option+Shift = Unsoften."
        }
        Tool::Eraser => {
            "Select objects to erase or drag mouse over multiple objects. Shift = Hide, Ctrl = Soften, Alt = Unsoften."
        }
        Tool::Orbit => "Drag in direction to orbit. Shift = Pan, Alt = suspend gravity.",
        Tool::Pan => "Drag in direction to pan.",
        Tool::Zoom => "Drag up or down to zoom. Shift = Change Field of View.",
        Tool::ZoomWindow => "Select corner of zoom window.",
        Tool::SectionPlane => "Place section plane on a face.",
    }
}

fn find(name: &str) -> Button {
    TOOLBAR.iter().flat_map(|row| row.iter()).copied().find(|b| b.1 == name).expect("tool in TOOLBAR")
}

/// The tools and commands search lists, in list order: every toolbar tool whose action exists,
/// then the fixed commands (SRCH-002). Exit and tools not built yet are not listed.
fn commands() -> Vec<(&'static str, Command)> {
    TOOLBAR
        .iter()
        .flat_map(|row| row.iter())
        .filter_map(|&(_, name, _, action)| action.map(|a| (name, Command::Run(a))))
        .chain([
            ("New", Command::New),
            ("Open...", Command::Open),
            ("Save", Command::Save),
            ("Save As...", Command::SaveAs),
            ("Import...", Command::Import),
            ("Undo", Command::Undo),
            ("Redo", Command::Redo),
            ("Select All", Command::SelectAll),
            ("Select None", Command::SelectNone),
            ("Delete", Command::Delete),
            ("Delete Guides", Command::DeleteGuides),
        ])
        .collect()
}

/// The rows search shows for `query`: names containing it, those starting with it first, at most
/// 8 rows (SRCH-002). An empty query lists nothing.
fn matches(query: &str) -> Vec<(&'static str, Command)> {
    if query.is_empty() {
        return Vec::new();
    }
    let q = query.to_lowercase();
    let mut out: Vec<(&'static str, Command)> = commands().into_iter().filter(|(name, _)| name.to_lowercase().contains(&q)).collect();
    out.sort_by_key(|(name, _)| !name.to_lowercase().starts_with(&q));
    out.truncate(8);
    out
}

impl App {
    fn aspect(&self) -> f64 {
        (self.viewport.width() / self.viewport.height()) as f64
    }

    fn ndc(&self, p: Pos2) -> DVec2 {
        ndc_in(self.viewport, p)
    }

    /// The point navigation pivots on (NAV-016): the model under the cursor, else the ground or the target's depth.
    fn point_under(&self, p: Pos2) -> DVec3 {
        pick(&placed(&self.model, &self.indexes, &self.placements), &probe(&self.camera, self.viewport, p))
            .unwrap_or_else(|| self.camera.point_under(self.ndc(p), self.aspect()))
    }

    /// Where a model point shows in the window, if it is in front of the camera.
    pub fn to_screen(&self, p: DVec3) -> Option<Pos2> {
        self.project(p).map(|p| Pos2::new(p.x as f32, p.y as f32))
    }

    /// `to_screen` in full precision, for points far outside the window.
    fn project(&self, p: DVec3) -> Option<DVec2> {
        let c = &self.camera;
        if c.perspective && (p - c.eye).dot(c.forward()) <= 0.0 {
            return None;
        }
        let n = c.project(p, self.aspect());
        let r = self.viewport;
        Some(DVec2::new(
            r.left() as f64 + (n.x + 1.0) / 2.0 * r.width() as f64,
            r.top() as f64 + (1.0 - n.y) / 2.0 * r.height() as f64,
        ))
    }

    /// The edit context's definition and its transform to model coordinates.
    fn context(&self) -> (DefId, DAffine3) {
        self.model.at(&self.path).expect("the edit context exists")
    }

    /// Call after every change to `work`: puts it back in the model. Entity ids may have changed,
    /// so the selection empties (SEL-009).
    pub fn mesh_changed(&mut self) {
        let (d, t) = self.context();
        let version = self.model.defs[d].version;
        self.model.defs[d] = Definition { version, ..self.work.mapped(&t.inverse()) };
        self.model.touch(d);
        self.edits += 1;
        self.refresh();
    }

    /// After the model or the edit context changes: loads the edit context's definition into
    /// `work`, leaving contexts an undo took away.
    fn load(&mut self) {
        while self.model.at(&self.path).is_none() {
            self.path.pop();
        }
        let (d, t) = self.context();
        self.work = self.model.defs[d].mapped(&t);
        self.refresh();
    }

    /// Rebuilds the placements of what the tags show (SCN-002), the indexes of the meshes that
    /// changed (GRP-010) and the section cut, and empties the selection.
    fn refresh(&mut self) {
        self.placements = self.model.visible(&self.path);
        for p in &self.placements {
            let def = &self.model.defs[p.def];
            match self.indexes.get(&p.def) {
                Some((v, _)) if *v == def.version => {}
                _ => {
                    self.indexes.insert(p.def, (def.version, MeshIndex::new(&def.mesh)));
                }
            }
        }
        self.selection.clear();
        self.recut();
    }

    /// Finds where the active section plane cuts the faces drawn (SCN-007).
    fn recut(&mut self) {
        self.cut = match self.model.active_plane(&self.placements) {
            Some(s) => self.placements.iter().flat_map(|p| s.cut(&self.model.defs[p.def].mesh, &p.transform)).collect(),
            None => Vec::new(),
        };
    }

    /// A section plane's outline in model coordinates: the model's box seen along the plane's
    /// normal, a little larger, or a 2 m square in an empty model (SCN-008).
    fn section_corners(&self, s: &SectionPlane) -> [DVec3; 4] {
        let u = s.normal.cross(DVec3::Z).try_normalize().unwrap_or_else(|| s.normal.cross(DVec3::X).normalize());
        let v = s.normal.cross(u);
        let at = |p: DVec3| DVec2::new((p - s.origin).dot(u), (p - s.origin).dot(v));
        let (lo, hi) = match self.model_bounds() {
            Some(b) => corners(b).iter().fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), &p| (lo.min(at(p)), hi.max(at(p)))),
            None => (DVec2::splat(-1000.0), DVec2::splat(1000.0)),
        };
        let m = DVec2::splat(((hi - lo).max_element() * 0.1).max(100.0));
        let (lo, hi) = (lo - m, hi + m);
        [(lo.x, lo.y), (hi.x, lo.y), (hi.x, hi.y), (lo.x, hi.y)].map(|(a, b)| s.origin + u * a + v * b)
    }

    /// Draws a section plane: its outline and an arrow at each corner the way its normal points (SCN-008).
    fn draw_section(&self, painter: &egui::Painter, s: &SectionPlane, colour: Color32) {
        let corners = self.section_corners(s);
        let stroke = Stroke::new(1.5, colour);
        let length = corners[0].distance(corners[1]) * 0.08;
        for (k, &c) in corners.iter().enumerate() {
            let (Some(a), Some(b)) = (self.to_screen(c), self.to_screen(corners[(k + 1) % 4])) else { continue };
            painter.line_segment([a, b], stroke);
            let Some(tip) = self.to_screen(c + s.normal * length) else { continue };
            painter.line_segment([a, tip], stroke);
            let back = (a - tip).normalized() * 7.0;
            for turn in [0.5f32, -0.5] {
                painter.line_segment([tip, tip + egui::emath::Rot2::from_angle(turn) * back], stroke);
            }
        }
    }

    /// The guides of every definition drawn, in model coordinates (GUIDE-003, GUIDE-004).
    fn guides(&self) -> Vec<GuideItem> {
        self.placements.iter().flat_map(|p| self.model.defs[p.def].guides.iter().map(|g| g.mapped(&p.transform))).collect()
    }

    /// Draws a guide: a line dashed across the viewport, a point as a small cross (GUIDE-004).
    fn draw_guide(&self, painter: &egui::Painter, g: &GuideItem) {
        match *g {
            GuideItem::Point(p) => {
                let Some(p) = self.to_screen(p) else { return };
                for d in [Vec2::new(4.0, 4.0), Vec2::new(4.0, -4.0)] {
                    painter.line_segment([p - d, p + d], Stroke::new(1.0, GUIDE));
                }
            }
            GuideItem::Line { origin, dir } => {
                // 100 km each way, cut to what is in front of the camera.
                let (mut lo, mut hi) = (-1e8f64, 1e8f64);
                if self.camera.perspective {
                    let f = self.camera.forward();
                    let (a, b) = (dir.dot(f), (origin - self.camera.eye).dot(f));
                    if a > 1e-9 {
                        lo = lo.max((1.0 - b) / a);
                    } else if a < -1e-9 {
                        hi = hi.min((1.0 - b) / a);
                    } else if b <= 1.0 {
                        return;
                    }
                }
                if lo >= hi {
                    return;
                }
                let (Some(a), Some(b)) = (self.project(origin + dir * lo), self.project(origin + dir * hi)) else { return };
                // Unclipped, a line millions of pixels long would make millions of dashes.
                if let Some(line) = clip_line(a, b, self.viewport) {
                    painter.extend(egui::Shape::dashed_line(&line, Stroke::new(1.0, GUIDE), 6.0, 4.0));
                }
            }
        }
    }

    /// The section plane of the edit context whose outline passes within the inference radius of `p` (SCN-008).
    fn section_at(&self, p: Pos2) -> Option<usize> {
        let near = |a: Pos2, b: Pos2| {
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
            p.distance(a + ab * t) <= RADIUS_PX as f32
        };
        (0..self.work.sections.len()).find(|&i| {
            let c = self.section_corners(&self.work.sections[i]).map(|q| self.to_screen(q));
            (0..4).any(|k| matches!((c[k], c[(k + 1) % 4]), (Some(a), Some(b)) if near(a, b)))
        })
    }

    /// The Section Plane tool: shows the plane on the face under the cursor, and a click places it
    /// there, facing into the face, as the active section plane (SCN-006).
    fn section_input(&mut self, ui: &egui::Ui, response: &egui::Response, pointer: Option<Pos2>) {
        let Some(pos) = pointer.filter(|p| self.viewport.contains(*p)) else { return };
        let Some((k, Entity::Face(f))) = self.pick_at(pos, |_| false) else { return };
        let Some(origin) = pick(&placed(&self.model, &self.indexes, &self.placements), &probe(&self.camera, self.viewport, pos)) else { return };
        let t = self.placements[k].transform;
        let normal = -(t.matrix3.inverse().transpose() * self.model.defs[self.placements[k].def].mesh.faces()[f.0].normal).normalize();
        let plane = SectionPlane { id: 0, origin, normal };
        self.draw_section(ui.painter(), &plane, SECTION_ACTIVE);
        if response.clicked_by(PointerButton::Primary) {
            let id = self.model.new_id();
            self.cancel();
            self.work.sections.push(SectionPlane { id, ..plane });
            self.model.active_section = Some((self.path.clone(), id));
            self.commit("Section Plane");
        }
    }

    /// Activate on section plane `i` of the edit context: makes it the one plane cutting the view,
    /// or, when it already is, cuts with none (SCN-008).
    pub fn activate(&mut self, i: usize) {
        let r = Some((self.path.clone(), self.work.sections[i].id));
        self.model.active_section = if self.model.active_section == r { None } else { r };
        self.edits += 1;
        self.recut();
    }

    /// Reverse on section plane `i` of the edit context: turns it to cut the other side, as one undo step (SCN-008).
    pub fn reverse(&mut self, i: usize) {
        self.cancel();
        self.work.sections[i].normal = -self.work.sections[i].normal;
        self.commit("Reverse");
        self.selection = Selection::from([Entity::Section(i)]);
    }

    /// The tags, active section plane and camera a scene stores (SCN-004).
    fn view_state(&self, name: String) -> Scene {
        let hidden = (0..self.model.tags.len()).filter(|&t| !self.model.tags[t].visible).collect();
        Scene { name, camera: self.camera, hidden, section: self.model.active_section.clone() }
    }

    /// Goes to scene `i`: its tags and section plane at once, its camera by a transition (SCN-005).
    pub fn go_to_scene(&mut self, i: usize) {
        let scene = self.model.scenes[i].clone();
        let tags: Vec<bool> = (0..self.model.tags.len()).map(|t| t == UNTAGGED || !scene.hidden.contains(&t)).collect();
        if tags != self.model.tags.iter().map(|t| t.visible).collect::<Vec<_>>() || self.model.active_section != scene.section {
            self.model.tags.iter_mut().zip(tags).for_each(|(t, v)| t.visible = v);
            self.model.active_section = scene.section;
            self.edits += 1;
            self.refresh();
        }
        self.remember();
        self.transition = Some((self.camera, scene.camera, self.now));
        self.scene = Some(i);
    }

    /// The Scenes panel's commands (SCN-004).
    pub fn scene_command(&mut self, command: &str) {
        let n = self.model.scenes.len();
        match (command, self.scene) {
            ("Add Scene", _) => {
                let name = (1..).map(|k| format!("Scene {k}")).find(|s| !self.model.scenes.iter().any(|x| x.name == *s)).expect("names run out");
                self.model.scenes.push(self.view_state(name));
                self.scene = Some(n);
            }
            ("Update Scene", Some(i)) => self.model.scenes[i] = self.view_state(self.model.scenes[i].name.clone()),
            ("Delete Scene", Some(i)) => {
                self.model.scenes.remove(i);
                self.scene = None;
            }
            ("Move Scene Up", Some(i)) if i > 0 => {
                self.model.scenes.swap(i, i - 1);
                self.scene = Some(i - 1);
            }
            ("Move Scene Down", Some(i)) if i + 1 < n => {
                self.model.scenes.swap(i, i + 1);
                self.scene = Some(i + 1);
            }
            _ => return,
        }
        self.edits += 1;
    }

    /// Shows or hides tag `t` (SCN-002).
    pub fn set_tag_visible(&mut self, t: usize, visible: bool) {
        if t != UNTAGGED && self.model.tags[t].visible != visible {
            self.model.tags[t].visible = visible;
            self.edits += 1;
            self.refresh();
        }
    }

    /// The Tags panel: Add Tag, then each tag's visibility and name, Untagged first (SCN-001).
    fn tags_panel(&mut self, ui: &mut egui::Ui) {
        if ui.button("Add Tag").clicked() {
            let name = self.model.new_tag_name("Tag");
            self.model.tags.push(Tag { name, visible: true });
            self.edits += 1;
        }
        let mut shown = None;
        let mut renamed = false;
        for (i, tag) in self.model.tags.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                let mut visible = tag.visible;
                if ui.add_enabled(i != UNTAGGED, egui::Checkbox::without_text(&mut visible)).on_hover_text("Visible").changed() {
                    shown = Some((i, visible));
                }
                if i == UNTAGGED {
                    ui.label(&tag.name);
                } else {
                    renamed |= ui.text_edit_singleline(&mut tag.name).changed();
                }
            });
        }
        if renamed {
            self.edits += 1;
        }
        if let Some((i, v)) = shown {
            self.set_tag_visible(i, v);
        }
    }

    /// The Scenes panel: its commands, then the scenes in order; a click goes to one (SCN-004).
    fn scenes_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (label, command) in [("+", "Add Scene"), ("-", "Delete Scene"), ("Update", "Update Scene"), ("Up", "Move Scene Up"), ("Down", "Move Scene Down")] {
                let enabled = command == "Add Scene" || self.scene.is_some();
                if ui.add_enabled(enabled, egui::Button::new(label)).on_hover_text(command).clicked() {
                    self.scene_command(command);
                }
            }
        });
        for i in 0..self.model.scenes.len() {
            if ui.selectable_label(self.scene == Some(i), &self.model.scenes[i].name).clicked() {
                self.go_to_scene(i);
            }
        }
    }

    /// Entity Info's Tag list for one selected group or component (SCN-003).
    fn tag_list(&mut self, ui: &mut egui::Ui) {
        let (1, Some(&Entity::Instance(i))) = (self.selection.len(), self.selection.first()) else { return };
        let tag = self.work.instances[i].tag;
        let mut chosen = tag;
        egui::ComboBox::from_label("Tag").selected_text(&self.model.tags[tag].name).show_ui(ui, |ui| {
            for (t, x) in self.model.tags.iter().enumerate() {
                ui.selectable_value(&mut chosen, t, &x.name);
            }
        });
        if chosen != tag {
            self.set_tag(i, chosen);
        }
    }

    /// Puts instance `i` of the edit context on tag `t`, as one undo step (SCN-003).
    pub fn set_tag(&mut self, i: usize, t: usize) {
        self.command("Tag", |m, d| m.defs[d].instances[i].tag = t);
        self.selection = Selection::from([Entity::Instance(i)]);
    }

    /// Records a tool commit as one undo step holding the edit context's definition before it (UNDO-001).
    fn commit(&mut self, name: &'static str) {
        self.error = None;
        let (d, _) = self.context();
        self.steps.commit(name, self.model.snapshot(&[d]));
        self.mesh_changed();
    }

    /// Runs a command on the model with the edit context's definition, as one undo step (GRP-013).
    fn command(&mut self, name: &'static str, f: impl FnOnce(&mut Model, DefId)) {
        self.cancel();
        let (d, _) = self.context();
        self.steps.commit(name, self.model.snapshot(&[d]));
        f(&mut self.model, d);
        self.edits += 1;
        self.load();
    }

    /// Where placement `k` lies from the edit context.
    fn owner(&self, k: usize) -> Owner {
        match self.placements[k].path.strip_prefix(&self.path[..]) {
            Some([]) => Owner::Active,
            Some([i, ..]) => Owner::Child(*i),
            None => Owner::Outside,
        }
    }

    /// The placements inside instance `i` of the edit context.
    fn inside(&self, i: usize) -> impl Iterator<Item = &Placement> {
        (0..self.placements.len()).filter(move |&k| self.owner(k) == Owner::Child(i)).map(|k| &self.placements[k])
    }

    /// The edges of instance `i` of the edit context in model coordinates, moved by `t`.
    fn instance_edges(&self, i: usize, t: &DAffine3) -> Vec<[DVec3; 2]> {
        let mut out = Vec::new();
        for p in self.inside(i) {
            let (m, to) = (&self.model.defs[p.def].mesh, *t * p.transform);
            out.extend(m.edges().iter().filter(|e| !e.hidden && !e.soft).map(|e| e.ends.map(|v| to.transform_point3(m.pos(v)))));
        }
        out
    }

    /// Instance `i`'s box along its own axes: its corners in model coordinates.
    fn instance_box(&self, i: usize) -> Option<[DVec3; 8]> {
        let to = self.work.instances[i].transform;
        let back = to.inverse();
        let points = self.inside(i).filter_map(|p| {
            self.model.defs[p.def].mesh.bounds().map(|b| corners(b).map(|c| back.transform_point3(p.transform.transform_point3(c))))
        });
        Some(corners(bounds(points.flatten())?).map(|c| to.transform_point3(c)))
    }

    /// The box, aligned with the axes, of what `items` transforms (XFORM-010).
    fn bounds_of(&self, items: &Items) -> Option<(DVec3, DVec3)> {
        let mesh = self.work.mesh.bounds_of(items).map(corners).into_iter().flatten();
        bounds(mesh.chain(items.instances.iter().filter_map(|&i| self.instance_box(i)).flatten()))
    }

    /// The whole model's box (NAV-008).
    fn model_bounds(&self) -> Option<(DVec3, DVec3)> {
        let placed = self.placements.iter().filter_map(|p| self.model.defs[p.def].mesh.bounds().map(|b| corners(b).map(|c| p.transform.transform_point3(c))));
        bounds(placed.flatten())
    }

    /// Opens instance `i` of the edit context for editing (GRP-005). A group whose definition
    /// other instances share is made unique first, so only it changes (GRP-009).
    pub fn enter(&mut self, i: usize) {
        self.cancel();
        let (d, _) = self.context();
        let def = self.model.defs[d].instances[i].def;
        if self.model.defs[def].group && self.model.instances_of(def) > 1 {
            self.model.make_unique(d, i);
        }
        self.path.push(i);
        self.load();
    }

    /// Closes edit contexts until `depth` are open (GRP-005).
    pub fn leave(&mut self, depth: usize) {
        self.cancel();
        self.path.truncate(depth);
        self.load();
    }

    /// Makes a group or a component named `name` of the selection, and selects it (GRP-001, GRP-002).
    pub fn make(&mut self, name: String, group: bool) {
        if self.selection.is_empty() {
            return;
        }
        let items = items_of(&self.selection);
        let mut made = 0;
        self.command(if group { "Make Group" } else { "Make Component" }, |m, d| made = m.make(d, &items, name, group));
        self.selection = Selection::from([Entity::Instance(made)]);
    }

    /// The selected instances, last first, so removing them in order keeps the rest's indexes.
    fn selected_instances(&self) -> Vec<usize> {
        self.selection.iter().rev().filter_map(|e| if let Entity::Instance(i) = e { Some(*i) } else { None }).collect()
    }

    /// Whether instance `i` of the edit context is a component sharing its definition with another instance (GRP-007).
    fn shared(&self, i: usize) -> bool {
        let d = self.work.instances[i].def;
        !self.model.defs[d].group && self.model.instances_of(d) > 1
    }

    /// Make Unique on the selected instances that share their definition (GRP-007).
    pub fn make_unique(&mut self) {
        let shared: Vec<usize> = self.selected_instances().into_iter().filter(|&i| self.shared(i)).collect();
        if !shared.is_empty() {
            self.command("Make Unique", |m, d| shared.iter().for_each(|&i| m.make_unique(d, i)));
        }
    }

    /// Explode on the selected instances (GRP-008).
    pub fn explode(&mut self) {
        let chosen = self.selected_instances();
        if !chosen.is_empty() {
            self.command("Explode", |m, d| chosen.iter().for_each(|&i| m.explode(d, i)));
        }
    }

    /// Whether the active tool has an operation under way.
    fn busy(&self) -> bool {
        self.line.start.is_some()
            || !self.shape.clicks().is_empty()
            || self.push.line().is_some()
            || self.offset.offsetting()
            || self.mover.from().is_some()
            || self.rotate.plane().is_some()
            || self.scale.line().is_some()
            || self.tape.busy()
            || self.protractor.plane().is_some()
            || self.axes.origin().is_some()
            || self.outline.is_some()
            || self.marked.is_some()
            || !self.typed.is_empty()
    }

    /// The Outliner's rows: each instance's path from the top level and its name, in nesting order (GRP-011).
    pub fn outline(&self) -> Vec<(Vec<usize>, String)> {
        let mut rows: Vec<(Vec<usize>, String)> = self.model.placements()[1..]
            .iter()
            .map(|p| {
                let def = &self.model.defs[p.def];
                (p.path.clone(), if def.group { def.name.clone() } else { format!("<{}>", def.name) })
            })
            .collect();
        rows.sort();
        rows
    }

    /// Selects the instance at `path` from the Outliner, opening the context holding it (GRP-011).
    pub fn outliner_select(&mut self, path: &[usize]) {
        let Some((&last, parent)) = path.split_last() else { return };
        let common = self.path.iter().zip(parent).take_while(|(a, b)| a == b).count();
        if common < self.path.len() {
            self.leave(common);
        }
        for &i in &parent[common..] {
            self.enter(i);
        }
        self.selection = Selection::from([Entity::Instance(last)]);
    }

    /// Opens the instance at `path` for editing, as a double-click does (GRP-011, GRP-005).
    pub fn outliner_enter(&mut self, path: &[usize]) {
        self.outliner_select(path);
        if let Some(&last) = path.last() {
            self.enter(last);
        }
    }

    /// After a Move, Rotate or Scale, what was selected stays selected where it went, or its copies do (SEL-009).
    fn keep_selection(&mut self, kept: bool) {
        let last = match self.tool {
            Tool::Move => self.mover.last_change(),
            Tool::Rotate => self.rotate.last_change(),
            Tool::Scale => self.scale.last_change(),
            _ => None,
        };
        if kept && let Some((before, items, t, copy)) = last {
            self.selection = select::transformed(before, &self.work, items, &t, copy);
        }
    }

    /// Ends the active tool's operation, forgetting what a typed value would amend (UNDO-005).
    fn cancel(&mut self) {
        self.escape();
        self.line = LineTool::default();
        self.shape.forget();
        self.push.forget();
        self.offset.forget();
        self.mover.forget();
        self.rotate.forget();
        self.scale.forget();
    }

    /// Undo (`redo` false) or Redo (UNDO-002).
    pub fn undo(&mut self, redo: bool) {
        // The definitions holding the open contexts, outermost first.
        let holders: Vec<DefId> = (0..self.path.len()).map(|k| self.model.at(&self.path[..k]).expect("the edit context exists").0).collect();
        let (model, mut swapped) = (&mut self.model, Vec::new());
        let swap = |s: Snapshot| {
            swapped = s.iter().map(|x| x.0).collect();
            model.swap(s)
        };
        let done = if redo { self.steps.redo(swap) } else { self.steps.undo(swap) };
        if done {
            // A step that changed a definition holding the open context closes it there, as its
            // instances may have moved (GRP-013).
            if let Some(k) = holders.iter().position(|d| swapped.contains(d)) {
                self.path.truncate(k);
            }
            self.cancel();
            self.edits += 1;
            self.load();
        }
    }

    /// Delete: erases the selected edges with their faces, and the selected faces (ERASE-005).
    pub fn erase_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        let items = items_of(&self.selection);
        for i in self.selected_instances() {
            self.work.instances.remove(i);
        }
        for &i in items.sections.iter().rev() {
            self.work.sections.remove(i);
        }
        self.work.mesh.erase(&items.edges, &items.faces);
        self.cancel();
        self.commit("Erase");
    }

    /// Edit > Delete Guides: every guide in the model, as one undo step (GUIDE-005).
    pub fn delete_guides(&mut self) {
        let mut ids: Vec<DefId> = self.model.placements().iter().map(|p| p.def).filter(|&d| !self.model.defs[d].guides.is_empty()).collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            return;
        }
        self.cancel();
        self.steps.commit("Delete Guides", self.model.snapshot(&ids));
        for d in ids {
            self.model.defs[d].guides.clear();
        }
        self.edits += 1;
        self.load();
    }

    /// Edit > Unhide > All (ERASE-006).
    fn unhide_all(&mut self) {
        let before = self.work.mesh.clone();
        for e in 0..self.work.mesh.edges().len() {
            self.work.mesh.set_hidden(EdgeId(e), false);
        }
        if self.work.mesh != before {
            self.cancel();
            self.commit("Unhide");
        }
    }

    /// Applies the Eraser to the edges it marked (ERASE-002, ERASE-003).
    fn erase_marked(&mut self, mode: EraserMode) {
        let edges = self.marked.take().unwrap_or_default();
        let before = self.work.mesh.clone();
        let name = match mode {
            EraserMode::Erase => {
                self.work.mesh.erase(&edges, &[]);
                "Erase"
            }
            EraserMode::Hide => {
                edges.iter().for_each(|&e| self.work.mesh.set_hidden(e, true));
                "Hide"
            }
            EraserMode::Soften | EraserMode::Unsoften => {
                edges.iter().for_each(|&e| self.work.mesh.set_soft(e, mode == EraserMode::Soften));
                if mode == EraserMode::Soften { "Soften Edges" } else { "Unsoften Edges" }
            }
        };
        if self.work.mesh != before {
            self.commit(name);
        }
    }

    /// What Entity Info shows for the selection (SEL-008).
    pub fn entity_info(&self) -> String {
        match (self.selection.len(), self.selection.first()) {
            (1, Some(Entity::Edge(e))) => {
                let [a, b] = self.work.mesh.edges()[e.0].ends.map(|v| self.work.mesh.pos(v));
                format!("Edge\nLength {}", format_length(a.distance(b)))
            }
            (1, Some(Entity::Face(_))) => "Face".to_owned(),
            (1, Some(Entity::Section(_))) => "Section Plane".to_owned(),
            // A group shows its name, a component its definition's name and how many instances it has (GRP-012).
            (1, Some(&Entity::Instance(i))) => {
                let d = self.work.instances[i].def;
                let def = &self.model.defs[d];
                if def.group { format!("Group\nName {}", def.name) } else { format!("Component ({} in model)\nDefinition {}", self.model.instances_of(d), def.name) }
            }
            (0, _) => "No Selection".to_owned(),
            (n, _) => format!("{n} Entities"),
        }
    }

    /// The status bar hint for the active tool in its current state.
    fn hint(&self) -> &'static str {
        if let Some(e) = self.error {
            return e;
        }
        match self.tool {
            Tool::Line if self.line.start.is_some() && cfg!(target_os = "macos") => {
                "Select end point or enter value. Shift = Lock inference, Arrows = Lock direction."
            }
            Tool::Line if self.line.start.is_some() => {
                "Select end point or enter value. Shift or Alt = Lock inference, Arrows = Lock direction."
            }
            Tool::Shape(_) => self.shape.hint(),
            Tool::PushPull => self.push.hint(),
            Tool::Offset => self.offset.hint(),
            Tool::Move => self.mover.hint(),
            Tool::Rotate => self.rotate.hint(),
            Tool::Scale => self.scale.hint(),
            Tool::TapeMeasure => self.tape.hint(),
            Tool::Protractor => self.protractor.hint(),
            Tool::Axes => self.axes.hint(),
            t => hint(t),
        }
    }

    /// The tool takes values typed into the Measurements box (MEAS-001).
    fn takes_values(&self) -> bool {
        matches!(self.tool, Tool::Line | Tool::Shape(_) | Tool::PushPull | Tool::Offset | Tool::Move | Tool::Rotate | Tool::Scale | Tool::TapeMeasure | Tool::Protractor)
    }

    /// The tool's next point starts from: the line's start, or the shape's last click.
    fn reference(&self) -> Option<DVec3> {
        match self.tool {
            Tool::Shape(_) => self.shape.clicks().last().copied(),
            Tool::Move => self.mover.from(),
            Tool::Rotate => self.rotate.plane().map(|p| p.0),
            Tool::TapeMeasure => self.tape.start(),
            Tool::Protractor => self.protractor.plane().map(|p| p.0),
            Tool::Axes => self.axes.origin(),
            _ => self.line.start,
        }
    }

    /// A shape tool's click at the cursor, `pos` on screen.
    fn shape_click(&mut self, pos: Pos2, p: DVec3) {
        let face = if self.shape.clicks().is_empty() { self.face_under(pos, p) } else { None };
        if self.shape.click(&mut self.work.mesh, face).is_some() {
            self.commit(self.shape.shape.name());
        }
        self.line_moved();
    }

    /// The normal of the face under `pos` on screen, when `p` lies in its plane (SHAPE-002).
    fn face_under(&self, pos: Pos2, p: DVec3) -> Option<DVec3> {
        let Some(Entity::Face(f)) = self.entity_at(pos, |_| false) else { return None };
        let face = &self.work.mesh.faces()[f.0];
        ((p - self.work.mesh.pos(face.outer[0].from)).dot(face.normal).abs() <= TOLERANCE).then_some(face.normal)
    }

    /// The inferred point on the shape's drawing plane, if it fixes one (SHAPE-002): an inferred point
    /// projected onto the plane, else where the cursor's ray meets the plane, unless the inference
    /// already lies in it.
    fn on_plane(&self, inf: &Inference, pos: Pos2, alt: bool) -> DVec3 {
        let Some((o, n)) = self.shape.plane(alt) else { return inf.point };
        self.onto_plane(inf, pos, o, n)
    }

    /// The inferred point on the plane through `o` with normal `n`, as `on_plane` gives it.
    fn onto_plane(&self, inf: &Inference, pos: Pos2, o: DVec3, n: DVec3) -> DVec3 {
        let point = matches!(inf.kind, Kind::Endpoint | Kind::Midpoint | Kind::Intersection | Kind::GuidePoint | Kind::OnEdge);
        if !point && (inf.point - o).dot(n).abs() > TOLERANCE {
            let (ro, rd) = self.camera.ray(self.ndc(pos), self.aspect());
            let t = (o - ro).dot(n) / rd.dot(n);
            if t.is_finite() && t > 0.0 {
                return ro + rd * t;
            }
        }
        inf.point - n * (inf.point - o).dot(n)
    }

    /// The Line tool's click at `p`.
    fn line_click(&mut self, p: DVec3) {
        if self.line.click(&mut self.work.mesh, p) {
            self.commit("Line");
        }
        self.line_moved();
    }

    /// After the line's start point moves: the inference follows it, freed of locks.
    fn line_moved(&mut self) {
        self.engine.reference = self.reference();
        self.engine.clear_locks();
    }

    /// Adds guide `g` to the edit context, as one undo step (GUIDE-001).
    fn place(&mut self, g: GuideItem) {
        self.work.guides.push(g);
        self.commit(g.name());
    }

    /// Scales everything in the edit context by `k` about its own origin, as one undo step (GUIDE-009).
    fn resize(&mut self, k: f64) {
        self.command("Resize", |m, d| {
            m.defs[d] = m.defs[d].mapped(&DAffine3::from_scale(DVec3::splat(k)));
            m.touch(d);
        });
    }

    /// Applies what the Tape Measure's click or typed value came to; returns whether it completed something.
    fn tape_result(&mut self, result: Result<Option<Outcome>, &'static str>) -> bool {
        self.error = result.err();
        match result {
            Ok(Some(Outcome::Guide(g))) => self.place(g),
            Ok(Some(Outcome::Resize(k))) => self.resize(k),
            _ => {}
        }
        matches!(result, Ok(Some(_)))
    }

    /// Enter in the Measurements box: applies the typed value to the active tool.
    fn apply_typed(&mut self) {
        if matches!(self.tool, Tool::Move | Tool::Rotate | Tool::Scale) {
            let (result, name) = match self.tool {
                Tool::Move => (self.mover.typed(&mut self.work, &self.typed), "Move"),
                Tool::Rotate => (Ok(self.rotate.typed(&mut self.work, &self.typed)), "Rotate"),
                _ => (Ok(self.scale.typed(&mut self.work, &self.typed)), "Scale"),
            };
            let kept = !self.selection.is_empty();
            match result {
                Ok(Some(Commit::New)) => self.commit(name),
                Ok(Some(Commit::Amend)) => self.mesh_changed(),
                Ok(None) => {}
                Err(Bent) => self.error = Some(BENT),
            }
            if matches!(result, Ok(Some(_))) {
                self.keep_selection(kept);
            }
            self.typed_bad = !matches!(result, Ok(Some(_)));
            if !self.typed_bad {
                self.typed.clear();
                self.line_moved();
            }
            return;
        }
        if self.tool == Tool::PushPull {
            let committed = self.push.typed(&mut self.work.mesh, &self.typed);
            match committed {
                Some(Commit::New) => self.commit("Push/Pull"),
                Some(Commit::Amend) => self.mesh_changed(),
                None => {}
            }
            self.typed_bad = committed.is_none();
            if !self.typed_bad {
                self.typed.clear();
            }
            return;
        }
        if self.tool == Tool::Offset {
            let result = self.offset.typed(&mut self.work.mesh, &self.typed);
            match result {
                Ok(Some(_)) => self.commit("Offset"),
                Ok(None) => {}
                Err(e) => self.error = Some(e),
            }
            self.typed_bad = !matches!(result, Ok(Some(_)));
            if !self.typed_bad {
                self.typed.clear();
            }
            return;
        }
        if self.tool == Tool::TapeMeasure {
            let result = self.tape.typed(&self.typed);
            self.typed_bad = !self.tape_result(result);
            if !self.typed_bad {
                self.line_moved();
                self.typed.clear();
            }
            return;
        }
        if self.tool == Tool::Protractor {
            let (used, guide) = self.protractor.typed(&self.typed);
            if let Some(g) = guide {
                self.place(g);
            }
            self.typed_bad = !used;
            if used {
                self.typed.clear();
                self.line_moved();
            }
            return;
        }
        if let Tool::Shape(s) = self.tool {
            let typed = self.shape.typed(&mut self.work.mesh, &self.typed);
            match typed {
                Typed::Committed(Commit::New) => {
                    self.commit(s.name());
                }
                Typed::Committed(Commit::Amend) => self.mesh_changed(),
                _ => {}
            }
            self.typed_bad = typed == Typed::Bad;
            if !self.typed_bad {
                self.line_moved();
                self.typed.clear();
            }
            return;
        }
        let toward = self.inference.as_ref().map(|i| i.point).or(self.line.start).unwrap_or_default();
        let committed = parse_length(&self.typed).and_then(|length| self.line.typed(&mut self.work.mesh, length, toward));
        // An amend changes the step its segment made (UNDO-001).
        match committed {
            Some(Commit::New) => self.commit("Line"),
            Some(Commit::Amend) => self.mesh_changed(),
            None => {}
        }
        let applied = committed.is_some();
        if applied {
            self.line_moved();
            self.typed.clear();
        }
        self.typed_bad = !applied;
    }

    /// Esc: cancels the operation in progress.
    fn escape(&mut self) {
        self.line.escape();
        self.shape.escape();
        self.push.escape();
        self.offset.escape();
        self.mover.escape();
        self.rotate.escape();
        self.scale.escape();
        self.tape.escape();
        self.protractor.escape();
        self.axes.escape();
        self.error = None;
        self.marked = None;
        self.outline = None;
        self.line_moved();
        self.typed.clear();
        self.typed_bad = false;
    }

    /// Records the camera for Previous before a navigation changes it.
    fn remember(&mut self) {
        // Navigating stops a scene transition where it is (SCN-005).
        self.transition = None;
        // Unbounded: a camera is 80 bytes, so even a long session stays small.
        self.history.push(self.camera);
    }

    pub fn run(&mut self, action: Action) {
        match action {
            Action::Tool(t) => {
                if t != self.tool {
                    self.line = LineTool::default();
                    self.push.forget();
                    self.push.copy = false;
                    self.offset.forget();
                    (self.mover, self.rotate, self.scale, self.tape, self.protractor, self.axes) = Default::default();
                    self.error = None;
                    if let Tool::Shape(s) = t {
                        self.shape = ShapeTool::new(s);
                    }
                    self.marked = None;
                    self.outline = None;
                    self.engine = Engine::default();
                    self.inference = None;
                    self.typed.clear();
                    self.typed_bad = false;
                }
                self.tool = t;
            }
            Action::ZoomExtents => {
                self.remember();
                self.camera.zoom_extents(self.model_bounds(), self.aspect());
            }
            Action::Previous => {
                self.transition = None;
                if let Some(c) = self.history.pop() {
                    self.camera = c;
                }
            }
            // G opens the Create Component dialog for the selection (GRP-001).
            Action::MakeComponent => {
                if !self.selection.is_empty() {
                    self.naming = Some(self.model.unique_name("Component"));
                }
            }
        }
    }

    /// Runs the command a search row names, as its menu item or shortcut does (SRCH-003).
    fn run_command(&mut self, c: Command) {
        match c {
            Command::Run(a) => self.run(a),
            Command::New => self.request(Then::New),
            Command::Open => self.open(),
            Command::Save => self.save(),
            Command::SaveAs => self.save_as(),
            Command::Import => self.import(),
            Command::Undo => self.undo(false),
            Command::Redo => self.undo(true),
            Command::SelectAll => self.select_all(),
            Command::SelectNone => self.selection.clear(),
            Command::Delete => self.erase_selection(),
            Command::DeleteGuides => self.delete_guides(),
        }
    }

    fn set_view(&mut self, view: StandardView) {
        self.remember();
        self.camera.set_view(view);
    }

    fn set_perspective(&mut self, on: bool) {
        if self.camera.perspective != on {
            self.remember();
            self.camera.perspective = on;
        }
    }

    /// Lays out the whole window for one frame and handles its input.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.files(ui.ctx());
        if let Some((from, to, start)) = self.transition {
            let t = ((self.now - start) / SCENE_SECS).clamp(0.0, 1.0);
            self.camera = from.lerp(&to, t * t * (3.0 - 2.0 * t));
            if t >= 1.0 {
                self.transition = None;
            } else {
                ui.ctx().request_repaint();
            }
        }
        self.shortcuts(ui.ctx());
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        // While a file is read, nothing may change the document it replaces (FILE-007).
        if self.opening() {
            ui.disable();
        }
        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::left("tools").resizable(false).show(ui, |ui| self.toolbar(ui));
        if self.show_tray {
            egui::Panel::right("tray").min_size(240.0).show(ui, |ui| {
                for name in TRAY {
                    egui::CollapsingHeader::new(name).default_open(matches!(name, "Entity Info" | "Tags" | "Scenes")).show(ui, |ui| match name {
                        "Entity Info" => {
                            ui.label(self.entity_info());
                            self.tag_list(ui);
                        }
                        "Tags" => self.tags_panel(ui),
                        "Scenes" => self.scenes_panel(ui),
                        "Outliner" => self.outliner(ui),
                        _ => {}
                    });
                }
            });
        }
        // Scene tabs above the viewport, one per scene in order (SCN-005).
        if !self.model.scenes.is_empty() {
            egui::Panel::top("scene tabs").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for i in 0..self.model.scenes.len() {
                        if ui.selectable_label(self.scene == Some(i), &self.model.scenes[i].name).clicked() {
                            self.go_to_scene(i);
                        }
                    }
                });
            });
        }
        egui::CentralPanel::no_frame().show(ui, |ui| self.viewport(ui));
        self.naming_dialog(ui.ctx());
        self.file_dialog(ui.ctx());
        self.search_box(ui.ctx());
    }

    /// The Outliner: each group and component indented under the one holding it; a click selects it,
    /// a double-click opens it for editing (GRP-011, GRP-005).
    fn outliner(&mut self, ui: &mut egui::Ui) {
        for (path, name) in self.outline() {
            let (&last, parent) = path.split_last().expect("an instance has a path");
            let selected = parent == self.path.as_slice() && self.selection.contains(&Entity::Instance(last));
            ui.horizontal(|ui| {
                ui.add_space(16.0 * parent.len() as f32);
                let r = ui.selectable_label(selected, name);
                if r.clicked() && !r.double_clicked() {
                    self.outliner_select(&path);
                } else if r.double_clicked() {
                    self.outliner_enter(&path);
                }
            });
        }
    }

    /// The Create Component dialog: the definition's name, then Create or Cancel (GRP-001).
    fn naming_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut name) = self.naming.take() else { return };
        let (mut create, mut open) = (false, true);
        let modal = egui::Modal::new(egui::Id::unique("Create Component")).show(ctx, |ui| {
            ui.heading("Create Component");
            ui.horizontal(|ui| {
                ui.label("Definition:");
                let field = ui.text_edit_singleline(&mut name);
                create |= field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                field.request_focus();
            });
            ui.horizontal(|ui| {
                create |= ui.button("Create").clicked();
                open &= !ui.button("Cancel").clicked();
            });
        });
        open &= !modal.should_close();
        if create {
            self.make(name, false);
        } else if open {
            self.naming = Some(name);
        }
    }

    /// The search box: type to list tools and commands, Enter or a click runs one, Esc closes
    /// (SRCH-001..SRCH-004). While it is open its keys stay in the box: egui wants keyboard input,
    /// so `shortcuts` takes no keys.
    fn search_box(&mut self, ctx: &egui::Context) {
        if self.search.is_none() || self.ask.is_some() {
            return;
        }
        let mut picked = None;
        let mut closed = false;
        egui::Window::new("search")
            .title_bar(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, [0.0, 48.0])
            .show(ctx, |ui| {
                let s = self.search.as_mut().expect("the box is open");
                let edit = ui.add(egui::TextEdit::singleline(&mut s.query).hint_text("Search tools and commands").desired_width(280.0));
                let opened = s.fresh;
                if s.fresh {
                    edit.request_focus();
                    s.fresh = false;
                }
                if edit.changed() {
                    s.selected = 0;
                }
                // Shift+S closes the box again (SRCH-001). The box holds the focus, so `shortcuts`
                // takes no keys while it is open; the frame it opened on does not close it.
                if !opened && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::S, pressed: true, repeat: false, modifiers: m, .. } if m.shift))) {
                    closed = true;
                }
                let rows = matches(&s.query);
                let (up, down, enter, esc) = ui.input(|i| (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown), i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
                if up && s.selected > 0 {
                    s.selected -= 1;
                }
                if down && !rows.is_empty() {
                    s.selected = (s.selected + 1).min(rows.len() - 1);
                }
                if rows.is_empty() && !s.query.is_empty() {
                    ui.add_enabled(false, egui::Button::new("No match"));
                }
                for (i, (name, cmd)) in rows.iter().enumerate() {
                    let key = match cmd {
                        Command::Run(_) => find(name).2,
                        _ => "",
                    };
                    let clicked = ui.horizontal(|ui| {
                        let clicked = ui.selectable_label(i == s.selected, *name).clicked();
                        if !key.is_empty() {
                            ui.label(egui::RichText::new(key).weak());
                        }
                        clicked
                    });
                    if clicked.inner {
                        picked = Some(*cmd);
                    }
                }
                if enter && !rows.is_empty() {
                    picked = Some(rows[s.selected.min(rows.len() - 1)].1);
                }
                closed |= esc;
            });
        if closed {
            self.search = None;
        }
        if let Some(c) = picked {
            self.search = None;
            self.run_command(c);
        }
    }

    /// The context menu's commands for the selection (modeler-ux.md, Context menu).
    fn context_menu(&mut self, ui: &mut egui::Ui) {
        let any = !self.selection.is_empty();
        let instances = self.selected_instances();
        if ui.add_enabled(any, egui::Button::new("Erase")).clicked() {
            self.erase_selection();
            ui.close();
        }
        if let (&[i], 1) = (instances.as_slice(), self.selection.len()) {
            let label = if self.model.defs[self.work.instances[i].def].group { "Edit Group" } else { "Edit Component" };
            if ui.button(label).clicked() {
                self.enter(i);
                ui.close();
            }
        }
        // A section plane's own commands (SCN-008).
        if let (1, Some(&Entity::Section(i))) = (self.selection.len(), self.selection.first()) {
            let active = self.model.active_section == Some((self.path.clone(), self.work.sections[i].id));
            if ui.add(egui::Button::selectable(active, "Activate")).clicked() {
                self.activate(i);
                ui.close();
            }
            if ui.button("Reverse").clicked() {
                self.reverse(i);
                ui.close();
            }
            if ui.button("Export Section as DXF").clicked() {
                self.export_section(&self.work.sections[i].clone());
                ui.close();
            }
        }
        if instances.iter().any(|&i| self.shared(i)) && ui.button("Make Unique").clicked() {
            self.make_unique();
            ui.close();
        }
        if !instances.is_empty() && ui.button("Explode").clicked() {
            self.explode();
            ui.close();
        }
        ui.separator();
        if ui.add_enabled(any, egui::Button::new("Make Group")).clicked() {
            self.make("Group".into(), true);
            ui.close();
        }
        if ui.add_enabled(any, egui::Button::new("Make Component...")).clicked() {
            self.run(Action::MakeComponent);
            ui.close();
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        // While the search box is open its keys stay in it, whether it holds the focus or not (SRCH-004).
        if ctx.egui_wants_keyboard_input() || self.ask.is_some() || self.opening() || self.search.is_some() {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            match event {
                // Values are typed straight away; once a value is started, letters go to it too (MEAS-001).
                egui::Event::Text(t) if self.takes_values() => {
                    if self.typed_bad {
                        self.typed.clear();
                        self.typed_bad = false;
                    }
                    // A copy count may start with `/` (XFORM-007).
                    let array = matches!(self.tool, Tool::Move | Tool::Rotate);
                    if !self.typed.is_empty() || t.starts_with(|c: char| c.is_ascii_digit() || c == '.' || c == '-' || c == '/' && array) {
                        self.typed.push_str(&t);
                    }
                }
                egui::Event::Key { key, pressed: true, repeat, modifiers: m, .. } => {
                    let typing = !self.typed.is_empty() && !self.typed_bad;
                    let arrow = match key {
                        Key::ArrowRight => Some(Arrow::Right),
                        Key::ArrowLeft => Some(Arrow::Left),
                        Key::ArrowUp => Some(Arrow::Up),
                        Key::ArrowDown => Some(Arrow::Down),
                        _ => None,
                    };
                    match key {
                        Key::Backspace if typing => {
                            self.typed.pop();
                        }
                        Key::Enter if typing => self.apply_typed(),
                        // Esc with nothing under way closes the group or component being edited (GRP-005).
                        Key::Escape if !self.busy() && !self.path.is_empty() => self.leave(self.path.len() - 1),
                        Key::Escape => self.escape(),
                        // Menu commands (modeler-ux.md, Commands); Redo is Shift+Command+Z on macOS.
                        // Held, Undo and Redo repeat.
                        Key::Z if m.command && !typing => self.undo(m.shift && cfg!(target_os = "macos")),
                        Key::Y if m.command && !typing && !cfg!(target_os = "macos") => self.undo(true),
                        Key::N if m.command && !m.shift && !m.alt && !repeat => self.request(Then::New),
                        Key::O if m.command && !m.shift && !m.alt && !repeat => self.open(),
                        Key::S if m.command && m.shift && !m.alt && !repeat => self.save_as(),
                        Key::S if m.command && !m.alt && !repeat => self.save(),
                        _ if typing || repeat => {}
                        Key::A if m.command => self.select_all(),
                        Key::T if m.command => self.selection.clear(),
                        Key::Delete => self.erase_selection(),
                        Key::Backspace if cfg!(target_os = "macos") => self.erase_selection(),
                        // Shift+S opens search (SRCH-001); search_box closes it again. The same
                        // press also delivers a Text event, which the new box would swallow.
                        Key::S if m.shift && !m.command && !m.alt && !repeat => {
                            self.search = Some(Search { fresh: true, ..Default::default() });
                            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
                        }
                        _ if m.ctrl || m.command || m.alt => {}
                        // Line, Move, Arc, 2 Point Arc, Tape Measure and Axes lock directions with the arrows (modeler-ux.md, Tools).
                        // Rotate's and Protractor's arrows lock the protractor's plane; again, they free it (XFORM-008, GUIDE-010).
                        _ if arrow.is_some() && matches!(self.tool, Tool::Rotate | Tool::Protractor) => {
                            let m = self.model.axes.matrix3;
                            let n = match key {
                                Key::ArrowRight => m.x_axis,
                                Key::ArrowLeft => m.y_axis,
                                Key::ArrowUp => m.z_axis,
                                _ => continue,
                            };
                            let locked = if self.tool == Tool::Rotate { &mut self.rotate.locked } else { &mut self.protractor.locked };
                            *locked = (*locked != Some(n)).then_some(n);
                        }
                        _ if arrow.is_some() && matches!(self.tool, Tool::Line | Tool::Move | Tool::TapeMeasure | Tool::Axes | Tool::Shape(Shape::Arc | Shape::TwoPointArc)) => {
                            let toward = self.inference.as_ref().map_or(DVec3::ZERO, |i| i.point);
                            self.engine.arrow(arrow.expect("matched"), toward);
                        }
                        _ => {
                            let action = match (key, m.shift) {
                                (Key::Space, false) => Action::Tool(Tool::Select),
                                (Key::Space, true) => Action::Tool(Tool::Lasso),
                                (Key::E, false) => Action::Tool(Tool::Eraser),
                                (Key::G, false) => Action::MakeComponent,
                                (Key::L, false) => Action::Tool(Tool::Line),
                                (Key::R, false) => Action::Tool(Tool::Shape(Shape::Rectangle)),
                                (Key::C, false) => Action::Tool(Tool::Shape(Shape::Circle)),
                                (Key::A, false) => Action::Tool(Tool::Shape(Shape::TwoPointArc)),
                                (Key::P, false) => Action::Tool(Tool::PushPull),
                                (Key::F, false) => Action::Tool(Tool::Offset),
                                (Key::M, false) => Action::Tool(Tool::Move),
                                (Key::Q, false) => Action::Tool(Tool::Rotate),
                                (Key::S, false) => Action::Tool(Tool::Scale),
                                (Key::T, false) => Action::Tool(Tool::TapeMeasure),
                                (Key::O, false) => Action::Tool(Tool::Orbit),
                                (Key::H, false) => Action::Tool(Tool::Pan),
                                (Key::Z, false) => Action::Tool(Tool::Zoom),
                                (Key::Z, true) => Action::ZoomExtents,
                                _ => continue,
                            };
                            self.run(action);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            for menu in MENUS {
                ui.menu_button(menu, |ui| match menu {
                    "File" => self.file_menu(ui),
                    "Edit" => self.edit_menu(ui),
                    "View" => {
                        ui.checkbox(&mut self.show_axes, "Axes");
                    }
                    "Camera" => self.camera_menu(ui),
                    "Draw" => DRAW_MENU.iter().for_each(|n| self.tool_item(ui, n)),
                    "Tools" => TOOLS_MENU.iter().for_each(|n| self.tool_item(ui, n)),
                    "Window" => {
                        ui.checkbox(&mut self.show_tray, "Default Tray");
                    }
                    _ => {
                        ui.add_enabled(false, egui::Button::new("About sketchy"));
                    }
                });
            }
        });
    }

    /// File: New, Open..., Save, Save As..., Import..., Exit (FILE-001, GLTF-001).
    fn file_menu(&mut self, ui: &mut egui::Ui) {
        let key = |k: &str| if cfg!(target_os = "macos") { k.replace("Ctrl", "Cmd").replace("Cmd+Shift", "Shift+Cmd") } else { k.to_owned() };
        if ui.add(egui::Button::new("New").shortcut_text(key("Ctrl+N"))).clicked() {
            self.request(Then::New);
        }
        if ui.add(egui::Button::new("Open...").shortcut_text(key("Ctrl+O"))).clicked() {
            self.open();
        }
        ui.separator();
        if ui.add(egui::Button::new("Save").shortcut_text(key("Ctrl+S"))).clicked() {
            self.save();
        }
        if ui.add(egui::Button::new("Save As...").shortcut_text(key("Ctrl+Shift+S"))).clicked() {
            self.save_as();
        }
        if ui.button("Import...").clicked() {
            self.import();
        }
        ui.separator();
        if ui.button("Exit").clicked() {
            self.request(Then::Exit);
        }
    }

    fn edit_menu(&mut self, ui: &mut egui::Ui) {
        let (undo, redo) = self.steps.names();
        let named = |verb: &str, step: Option<&str>| step.map_or(verb.to_owned(), |s| format!("{verb} {s}"));
        let redo_key = if cfg!(target_os = "macos") { "Shift+Cmd+Z" } else { "Ctrl+Y" };
        let undo_key = if cfg!(target_os = "macos") { "Cmd+Z" } else { "Ctrl+Z" };
        if ui.add_enabled(undo.is_some(), egui::Button::new(named("Undo", undo)).shortcut_text(undo_key)).clicked() {
            self.undo(false);
        }
        if ui.add_enabled(redo.is_some(), egui::Button::new(named("Redo", redo)).shortcut_text(redo_key)).clicked() {
            self.undo(true);
        }
        ui.separator();
        let any = !self.selection.is_empty();
        if ui.add_enabled(any, egui::Button::new("Delete").shortcut_text("Delete")).clicked() {
            self.erase_selection();
        }
        if ui.button("Delete Guides").clicked() {
            self.delete_guides();
        }
        ui.separator();
        if ui.add(egui::Button::new("Select All").shortcut_text("Ctrl+A")).clicked() {
            self.select_all();
        }
        if ui.add_enabled(any, egui::Button::new("Select None").shortcut_text("Ctrl+T")).clicked() {
            self.selection.clear();
        }
        ui.separator();
        ui.menu_button("Unhide", |ui| {
            if ui.button("All").clicked() {
                self.unhide_all();
            }
        });
        ui.separator();
        if ui.add_enabled(any, egui::Button::new("Make Component...").shortcut_text("G")).clicked() {
            self.run(Action::MakeComponent);
        }
        if ui.add_enabled(any, egui::Button::new("Make Group")).clicked() {
            self.make("Group".into(), true);
        }
        if ui.add_enabled(!self.path.is_empty(), egui::Button::new("Close Group/Component")).clicked() {
            self.leave(self.path.len() - 1);
        }
    }

    fn tool_item(&mut self, ui: &mut egui::Ui, name: &str) {
        let (_, name, key, action) = find(name);
        let button = egui::Button::new(name).shortcut_text(key);
        if ui.add_enabled(action.is_some(), button).clicked()
            && let Some(a) = action
        {
            self.run(a);
        }
    }

    fn camera_menu(&mut self, ui: &mut egui::Ui) {
        self.tool_item(ui, "Previous");
        ui.menu_button("Standard Views", |ui| {
            for view in StandardView::ALL {
                if ui.button(view.name()).clicked() {
                    self.set_view(view);
                }
            }
        });
        ui.separator();
        if ui.radio(!self.camera.perspective, "Parallel Projection").clicked() {
            self.set_perspective(false);
        }
        if ui.radio(self.camera.perspective, "Perspective").clicked() {
            self.set_perspective(true);
        }
        ui.separator();
        for name in ["Orbit", "Pan", "Zoom", "Zoom Window", "Zoom Extents"] {
            self.tool_item(ui, name);
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let size = Vec2::splat(28.0);
        for row in TOOLBAR {
            ui.horizontal(|ui| {
                for &(icon, name, key, action) in row.iter() {
                    let selected = action == Some(Action::Tool(self.tool));
                    let tip = if key.is_empty() { name.to_owned() } else { format!("{name} ({key})") };
                    // The icon shows at 20 pt inside the 28 pt button; egui greys it out with the
                    // button when the tool is not built yet (ADR 0008).
                    let texture = crate::icons::texture(ui.ctx(), icon);
                    let image = egui::Image::from_texture(&texture).fit_to_exact_size(Vec2::splat(20.0)).alt_text(name);
                    let button = egui::Button::selectable(selected, image).min_size(size);
                    let response = ui.add_enabled(action.is_some(), button).on_hover_text(&tip).on_disabled_hover_text(&tip);
                    if response.clicked()
                        && let Some(a) = action
                    {
                        self.run(a);
                    }
                }
            });
        }
    }

    /// The Measurements box: label and value.
    pub fn measurement(&self) -> (&'static str, String) {
        match self.tool {
            Tool::Zoom => ("Field of View", format!("{:.2} deg", self.camera.fov_deg)),
            Tool::Line if !self.typed.is_empty() => ("Length", self.typed.clone()),
            Tool::PushPull if !self.typed.is_empty() => ("Distance", self.typed.clone()),
            Tool::PushPull => ("Distance", format_length(self.push.shown().abs())),
            Tool::TapeMeasure if !self.typed.is_empty() => ("Length", self.typed.clone()),
            Tool::TapeMeasure => ("Length", format_length(self.tape.shown())),
            Tool::Offset if !self.typed.is_empty() => ("Distance", self.typed.clone()),
            Tool::Offset => ("Distance", format_length(self.offset.shown())),
            Tool::Move | Tool::Rotate | Tool::Scale | Tool::Protractor => {
                let (label, value) = match self.tool {
                    Tool::Protractor => ("Angle", format!("{:.1}", self.protractor.shown())),
                    Tool::Move => ("Distance", format_length(self.mover.shown())),
                    Tool::Rotate => ("Angle", format!("{:.1}", self.rotate.shown())),
                    _ => ("Scale", format!("{:.2}", self.scale.shown())),
                };
                (label, if self.typed.is_empty() { value } else { self.typed.clone() })
            }
            Tool::Shape(_) => {
                let (label, value) = self.shape.measurement();
                (label, if self.typed.is_empty() { value } else { self.typed.clone() })
            }
            Tool::Line => match (self.line.start, &self.inference) {
                (Some(s), Some(i)) => ("Length", format_length(s.distance(i.point))),
                _ => ("Length", String::new()),
            },
            _ => ("", String::new()),
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.hint());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (label, value) = self.measurement();
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    let text = egui::RichText::new(value);
                    let text = if self.typed_bad { text.color(Color32::RED) } else { text };
                    ui.add_sized([110.0, 16.0], egui::Label::new(text));
                });
                ui.label(label);
                ui.separator();
                self.file_status(ui);
            });
        });
    }

    fn viewport(&mut self, ui: &mut egui::Ui) {
        self.viewport = ui.max_rect();
        let response = ui.allocate_rect(self.viewport, Sense::click_and_drag());
        if self.opening() {
            return;
        }
        let (mods, press, latest, time) =
            ui.input(|i| (i.modifiers, i.pointer.press_origin(), i.pointer.latest_pos(), i.time));

        let middle = response.dragged_by(PointerButton::Middle);
        let navigating = matches!(self.tool, Tool::Orbit | Tool::Pan | Tool::Zoom | Tool::ZoomWindow);
        let primary = response.dragged_by(PointerButton::Primary) && navigating;
        let started = response.drag_started_by(PointerButton::Middle)
            || response.drag_started_by(PointerButton::Primary) && navigating;
        if started && let Some(p) = press {
            if self.tool != Tool::ZoomWindow || response.drag_started_by(PointerButton::Middle) {
                self.remember();
            }
            self.press = p;
            self.grab = self.point_under(p);
        }
        let delta = response.drag_delta();
        let d = DVec2::new(delta.x as f64, delta.y as f64);
        if middle || primary && self.tool == Tool::Orbit {
            if mods.shift {
                self.pan(d);
            } else {
                self.camera.orbit(-d.x * ORBIT_SPEED, d.y * ORBIT_SPEED, !mods.alt);
            }
        } else if primary && self.tool == Tool::Pan {
            self.pan(d);
        } else if primary && self.tool == Tool::Zoom {
            if mods.shift {
                self.camera.set_fov(self.camera.fov_deg + d.y * 0.2);
            } else {
                self.camera.zoom_about(self.grab, (d.y * 0.01).exp());
            }
        }

        if self.tool == Tool::ZoomWindow
            && let Some(end) = latest
        {
            let rect = Rect::from_two_pos(self.press, end);
            if primary {
                let stroke = egui::Stroke::new(1.0, egui::Color32::BLACK);
                ui.painter().rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Middle);
            }
            if response.drag_stopped_by(PointerButton::Primary) {
                self.zoom_window(rect);
            }
        }

        if response.double_clicked_by(PointerButton::Middle)
            && let Some(p) = response.interact_pointer_pos()
        {
            self.remember();
            self.camera.recentre(self.point_under(p));
        }

        if let Some(pos) = response.hover_pos() {
            let lines: f64 = ui.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::MouseWheel { unit, delta, .. } => Some(match unit {
                            egui::MouseWheelUnit::Point => delta.y as f64 / 50.0,
                            egui::MouseWheelUnit::Line => delta.y as f64,
                            egui::MouseWheelUnit::Page => delta.y as f64 * 10.0,
                        }),
                        _ => None,
                    })
                    .sum()
            });
            if lines != 0.0 {
                if time - self.last_scroll > SCROLL_GAP {
                    self.remember();
                }
                self.last_scroll = time;
                self.camera.zoom_about(self.point_under(pos), SCROLL_ZOOM.powf(lines));
            }
        }
        // A right-click on what is not selected selects it, then the context menu opens (modeler-ux.md, Context menu).
        if response.secondary_clicked()
            && let Some(p) = response.interact_pointer_pos()
            && let Some(e) = self.section_at(p).map(Entity::Section).or_else(|| self.entity_at(p, |e| !e.soft))
            && !self.selection.contains(&e)
        {
            self.selection = Selection::from([e]);
        }
        response.context_menu(|ui| self.context_menu(ui));
        // The section cut, then the section planes drawn (SCN-007, SCN-008).
        for [a, b] in &self.cut {
            if let (Some(a), Some(b)) = (self.to_screen(*a), self.to_screen(*b)) {
                ui.painter().line_segment([a, b], Stroke::new(3.0, Color32::BLACK));
            }
        }
        let active = self.model.active_plane(&self.placements);
        for p in &self.placements {
            for (i, s) in self.model.defs[p.def].sections.iter().enumerate() {
                let s = s.mapped(&p.transform);
                let colour = if p.path == self.path && self.selection.contains(&Entity::Section(i)) {
                    SELECTED
                } else if active == Some(s) {
                    SECTION_ACTIVE
                } else {
                    SECTION
                };
                self.draw_section(ui.painter(), &s, colour);
            }
        }
        // A selected instance shows its box in blue (GRP-004).
        for i in self.selected_instances() {
            let Some(c) = self.instance_box(i) else { continue };
            for (a, bit) in (0..8).flat_map(|a| [1, 2, 4].map(|bit| (a, bit))).filter(|(a, bit)| a & bit == 0) {
                if let (Some(p), Some(q)) = (self.to_screen(c[a]), self.to_screen(c[a | bit])) {
                    ui.painter().line_segment([p, q], Stroke::new(1.0, SELECTED));
                }
            }
        }
        let guides = self.guides();
        for g in &guides {
            self.draw_guide(ui.painter(), g);
        }
        self.engine.guides = guides;
        self.engine.axes = self.model.axes;
        self.taps(ui, mods);
        match self.tool {
            Tool::Line | Tool::Shape(_) => self.line_input(ui, &response, latest, mods, time),
            Tool::Select | Tool::Lasso => self.select_input(ui, &response, press, latest, mods),
            Tool::Eraser => self.eraser_input(ui, &response, latest, mods),
            Tool::PushPull => self.pushpull_input(ui, &response, latest, time),
            Tool::Offset => self.offset_input(ui, &response, latest, time),
            Tool::Move => self.move_input(ui, &response, latest, mods, time),
            Tool::Rotate => self.rotate_input(ui, &response, latest, time),
            Tool::Scale => self.scale_input(ui, &response, latest, mods, time),
            Tool::TapeMeasure => self.tape_input(ui, &response, latest, time),
            Tool::Protractor => self.protractor_input(ui, &response, latest, time),
            Tool::Axes => self.axes_input(ui, &response, latest, time),
            Tool::SectionPlane => self.section_input(ui, &response, latest),
            _ => {}
        }
    }

    /// Taps of the copy and auto-fold modifiers toggle them for the active tool (XFORM-006, XFORM-003).
    fn taps(&mut self, ui: &egui::Ui, mods: Modifiers) {
        let (copy, fold) = if cfg!(target_os = "macos") { (mods.alt, mods.mac_cmd) } else { (mods.ctrl, mods.alt) };
        let other = ui.input(|i| {
            i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, key, .. } if !is_modifier(*key)) || matches!(e, egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_) | egui::Event::WindowFocused(_)))
        });
        if self.copy_tap.update(copy, other) {
            match self.tool {
                Tool::PushPull => self.push.copy = !self.push.copy,
                Tool::Move => self.mover.copy = !self.mover.copy,
                Tool::Rotate => self.rotate.copy = !self.rotate.copy,
                Tool::Protractor => self.protractor.measure_only = !self.protractor.measure_only,
                // The Tape Measure's next mode (GUIDE-006).
                Tool::TapeMeasure => {
                    self.escape();
                    self.tape.mode = self.tape.mode.next();
                }
                _ => {}
            }
        }
        if self.fold_tap.update(fold, other) && self.tool == Tool::Move {
            self.mover.fold = !self.mover.fold;
        }
    }

    /// The inference at `pos`, the current one locked while `held` (INF-010).
    fn infer(&mut self, pos: Pos2, time: f64, held: bool) -> Inference {
        let mut inf = self.engine.infer(&placed(&self.model, &self.indexes, &self.placements), &probe(&self.camera, self.viewport, pos), time);
        if held != self.lock_held {
            if held {
                self.engine.hold(&inf);
            } else {
                self.engine.release();
            }
            inf = self.engine.infer(&placed(&self.model, &self.indexes, &self.placements), &probe(&self.camera, self.viewport, pos), time);
        }
        self.lock_held = held;
        inf
    }

    /// What Move or Rotate acts on: the selection, else the vertex (when `vertex`), edge or face
    /// under the cursor (move-rotate-scale.md).
    fn target(&self, pos: Pos2, inf: &Inference, vertex: bool) -> Option<Items> {
        if !self.selection.is_empty() {
            return Some(items_of(&self.selection));
        }
        if vertex
            && inf.kind == Kind::Endpoint
            && let Some(v) = self.work.mesh.vertices().iter().position(|v| v.pos.distance(inf.point) <= TOLERANCE)
        {
            return Some(Items { vertices: vec![VertexId(v)], ..Default::default() });
        }
        self.section_at(pos).map(Entity::Section).or_else(|| self.entity_at(pos, |e| !e.soft)).map(|e| items_of(&[e]))
    }

    /// Draws `items` as selected, to show what a click would act on.
    fn highlight(&self, painter: &egui::Painter, items: &Items) {
        let instances = items.instances.iter().flat_map(|&i| self.instance_edges(i, &DAffine3::IDENTITY));
        for [a, b] in self.work.mesh.transformed_edges(items, &DAffine3::IDENTITY, true).into_iter().chain(instances) {
            if let (Some(a), Some(b)) = (self.to_screen(a), self.to_screen(b)) {
                painter.line_segment([a, b], Stroke::new(2.0, SELECTED));
            }
        }
        for p in items.vertices.iter().filter_map(|&v| self.to_screen(self.work.mesh.pos(v))) {
            painter.circle_filled(p, 4.0, SELECTED);
        }
    }

    /// The + at the cursor while copying (PUSH-006, XFORM-006).
    fn copy_mark(painter: &egui::Painter, pos: Pos2) {
        painter.text(pos + Vec2::new(10.0, -14.0), egui::Align2::LEFT_BOTTOM, "+", egui::FontId::proportional(16.0), Color32::BLACK);
    }

    /// The Move tool: a press picks what moves and where from, a click or release where to (XFORM-004).
    fn move_input(&mut self, ui: &egui::Ui, response: &egui::Response, pointer: Option<Pos2>, mods: Modifiers, time: f64) {
        let Some(pos) = pointer.filter(|p| self.viewport.contains(*p)) else { return };
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(DWELL));
        let inf = self.infer(pos, time, mods.shift);
        let pressed = response.hovered() && ui.input(|i| i.pointer.primary_pressed());
        let painter = ui.painter();
        if self.mover.from().is_some() {
            self.mover.hover(inf.point);
            if pressed || response.drag_stopped_by(PointerButton::Primary) {
                let kept = !self.selection.is_empty();
                match self.mover.click(&mut self.work) {
                    Ok(Some(_)) => {
                        self.commit("Move");
                        self.keep_selection(kept);
                    }
                    Ok(None) => {}
                    Err(Bent) => self.error = Some(BENT),
                }
                self.line_moved();
            }
        } else if let Some(items) = self.target(pos, &inf, true) {
            if pressed {
                self.mover.start(items, inf.point);
                self.line_moved();
            } else {
                self.highlight(painter, &items);
            }
        }
        self.draw_inference(painter, &inf, pos);
        if self.mover.copy {
            Self::copy_mark(painter, pos);
        }
        if self.inference.as_ref() != Some(&inf) {
            ui.ctx().request_repaint();
        }
        self.inference = Some(inf);
    }

    /// The Rotate tool: the protractor's centre, the start of the angle and its end (XFORM-008).
    fn rotate_input(&mut self, ui: &egui::Ui, response: &egui::Response, pointer: Option<Pos2>, time: f64) {
        let Some(pos) = pointer.filter(|p| self.viewport.contains(*p)) else { return };
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(DWELL));
        let mut inf = self.infer(pos, time, false);
        let pressed = response.hovered() && ui.input(|i| i.pointer.primary_pressed());
        let (p, normal) = self.on_protractor(self.rotate.plane(), self.rotate.locked, &inf, pos);
        inf.point = p;
        self.rotate.hover(p);
        let painter = ui.painter();
        let target = self.rotate.plane().is_none().then(|| self.target(pos, &inf, false)).flatten();
        if pressed || response.drag_stopped_by(PointerButton::Primary) && self.rotate.plane().is_some() {
            let kept = !self.selection.is_empty();
            if self.rotate.click(&mut self.work, target, p, normal).is_some() {
                self.commit("Rotate");
                self.keep_selection(kept);
            }
            self.line_moved();
        } else if let Some(items) = &target {
            self.highlight(painter, items);
        }
        let (centre, n) = self.rotate.plane().unwrap_or((p, normal));
        self.draw_protractor(painter, centre, n, self.rotate.start_point(), p);
        self.draw_inference(painter, &inf, pos);
        if self.rotate.copy {
            Self::copy_mark(painter, pos);
        }
        if self.inference.as_ref() != Some(&inf) {
            ui.ctx().request_repaint();
        }
        self.inference = Some(inf);
    }

    /// The Tape Measure's pointer input: clicks place guides or measure (GUIDE-007..GUIDE-009).
    fn tape_input(&mut self, ui: &egui::Ui, response: &egui::Response, pointer: Option<Pos2>, time: f64) {
        let Some(pos) = pointer.filter(|p| self.viewport.contains(*p)) else { return };
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(DWELL));
        let inf = self.infer(pos, time, false);
        self.tape.hover(inf.point);
        if response.hovered() && ui.input(|i| i.pointer.primary_pressed()) {
            let result = self.tape.click(inf.point, inf.along);
            self.tape_result(result);
            // Refused, the start point and a lock on it stay (INF-011).
            if result.is_ok() {
                self.line_moved();
            }
        }
        let painter = ui.painter();
        if let Some(g) = self.tape.preview() {
            self.draw_guide(painter, &g);
        }
        if let Some(a) = self.tape.start()
            && let (Some(a), Some(b)) = (self.to_screen(a), self.to_screen(self.tape.end()))
        {
            painter.line_segment([a, b], Stroke::new(1.5, Color32::BLACK));
        }
        self.draw_inference(painter, &inf, pos);
        if self.inference.as_ref() != Some(&inf) {
            ui.ctx().request_repaint();
        }
        self.inference = Some(inf);
    }

    /// The cursor's point on a protractor and its normal: on the plane `placed`, or before that
    /// on the axis `locked`, the face under the cursor or the ground (XFORM-008, GUIDE-010).
    fn on_protractor(&self, placed: Option<(DVec3, DVec3)>, locked: Option<DVec3>, inf: &Inference, pos: Pos2) -> (DVec3, DVec3) {
        if let Some((c, n)) = placed {
            return (self.onto_plane(inf, pos, c, n), n);
        }
        let n = locked.or_else(|| self.face_under(pos, inf.point)).unwrap_or(DVec3::Z);
        // Facing the camera, so a counter-clockwise turn on screen is a positive angle.
        (inf.point, if n.dot(self.camera.forward()) > 0.0 { -n } else { n })
    }

    /// The Protractor's pointer input: the vertex, the zero-degree direction, then the angle (GUIDE-010).
    fn protractor_input(&mut self, ui: &egui::Ui, response: &egui::Response, pointer: Option<Pos2>, time: f64) {
        let Some(pos) = pointer.filter(|p| self.viewport.contains(*p)) else { return };
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(DWELL));
        let mut inf = self.infer(pos, time, false);
        let (p, normal) = self.on_protractor(self.protractor.plane(), self.protractor.locked, &inf, pos);
        inf.point = p;
        self.protractor.hover(p);
        if response.hovered() && ui.input(|i| i.pointer.primary_pressed()) {
            if let Some(g) = self.protractor.click(p, normal) {
                self.place(g);
            }
            self.line_moved();
        }
        let painter = ui.painter();
        if let Some(g) = self.protractor.preview() {
            self.draw_guide(painter, &g);
        }
        let (centre, n) = self.protractor.plane().unwrap_or((p, normal));
        self.draw_protractor(painter, centre, n, self.protractor.start_point(), p);
        self.draw_inference(painter, &inf, pos);
        if self.inference.as_ref() != Some(&inf) {
            ui.ctx().request_repaint();
        }
        self.inference = Some(inf);
    }

    /// The Axes tool's pointer input: the origin, a point on the red axis, then one towards the
    /// green axis (AXES-002). Like tags and scenes, the axes are no undo step.
    fn axes_input(&mut self, ui: &egui::Ui, response: &egui::Response, pointer: Option<Pos2>, time: f64) {
        let Some(pos) = pointer.filter(|p| self.viewport.contains(*p)) else { return };
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(DWELL));
        let inf = self.infer(pos, time, false);
        if response.hovered() && ui.input(|i| i.pointer.primary_pressed()) {
            let result = self.axes.click(inf.point);
            self.error = result.err();
            if let Ok(Some(axes)) = result {
                self.model.axes = axes;
                self.edits += 1;
            }
            if result.is_ok() {
                self.line_moved();
            }
        }
        let painter = ui.painter();
        for (line, colour) in self.axes.preview(inf.point).into_iter().zip([RED_AXIS, GREEN_AXIS]) {
            if let [Some(a), Some(b)] = line.map(|p| self.to_screen(p)) {
                painter.line_segment([a, b], Stroke::new(2.0, colour));
            }
        }
        self.draw_inference(painter, &inf, pos);
        if self.inference.as_ref() != Some(&inf) {
            ui.ctx().request_repaint();
        }
        self.inference = Some(inf);
    }

    /// The protractor: a circle about `c` on the plane with normal `n`, in the colour of the axis
    /// it is perpendicular to, and lines to the start and end of the angle.
    fn draw_protractor(&self, painter: &egui::Painter, c: DVec3, n: DVec3, start: Option<DVec3>, end: DVec3) {
        let depth = if self.camera.perspective { (c - self.camera.eye).dot(self.camera.forward()).max(1.0) } else { 1.0 };
        let r = 40.0 * self.camera.view_height(depth) / self.viewport.height() as f64;
        let axis = (0..3).find(|&k| self.model.axes.matrix3.col(k).cross(n).length() < 1e-9);
        let colour = axis.map_or(Color32::BLACK, |k| [RED_AXIS, GREEN_AXIS, BLUE_AXIS][k]);
        let (u, v) = n.any_orthonormal_pair();
        let circle: Option<Vec<Pos2>> = (0..=48).map(|i| {
            let a = std::f64::consts::TAU * i as f64 / 48.0;
            self.to_screen(c + (u * a.cos() + v * a.sin()) * r)
        }).collect();
        if let Some(circle) = circle {
            painter.add(egui::Shape::line(circle, Stroke::new(1.5, colour)));
        }
        if let Some(s) = start {
            for p in [s, end] {
                if let (Some(a), Some(b)) = (self.to_screen(c), self.to_screen(p)) {
                    painter.line_segment([a, b], Stroke::new(1.0, colour));
                }
            }
        }
    }

    /// The Scale tool: a click selects, a press on a grip starts scaling, a click or release commits (XFORM-010).
    fn scale_input(&mut self, ui: &egui::Ui, response: &egui::Response, pointer: Option<Pos2>, mods: Modifiers, time: f64) {
        let Some(pos) = pointer.filter(|p| self.viewport.contains(*p)) else { return };
        (self.scale.about_centre, self.scale.swap) = (if cfg!(target_os = "macos") { mods.alt } else { mods.ctrl }, mods.shift);
        let pressed = response.hovered() && ui.input(|i| i.pointer.primary_pressed());
        let painter = ui.painter();
        if let Some((f, d)) = self.scale.line() {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(DWELL));
            let probe = probe(&self.camera, self.viewport, pos);
            let mut inf = self.engine.infer(&placed(&self.model, &self.indexes, &self.placements), &probe, time);
            // A point sets the factor level with it; otherwise the point of the line nearest the cursor.
            if !matches!(inf.kind, Kind::Endpoint | Kind::Midpoint | Kind::Intersection | Kind::GuidePoint | Kind::OnEdge) {
                inf.point = f + d * screen_nearest(&probe, f, d).unwrap_or(1.0);
                (inf.kind, inf.guides) = (Kind::Free, Vec::new());
            }
            self.scale.hover(inf.point);
            if pressed || response.drag_stopped_by(PointerButton::Primary) {
                let kept = !self.selection.is_empty();
                if self.scale.click(&mut self.work).is_some() {
                    self.commit("Scale");
                    self.keep_selection(kept);
                }
            }
            self.draw_inference(painter, &inf, pos);
            if self.inference.as_ref() != Some(&inf) {
                ui.ctx().request_repaint();
            }
            self.inference = Some(inf);
            return;
        }
        let items = items_of(&self.selection);
        let Some((lo, hi)) = self.bounds_of(&items) else {
            if pressed {
                self.selection = self.entity_at(pos, |e| !e.soft).into_iter().collect();
            }
            return;
        };
        let at = |g: DVec3| (lo + hi) / 2.0 + (hi - lo) / 2.0 * g;
        let grip = grips(lo, hi)
            .into_iter()
            .filter_map(|g| Some((self.to_screen(at(g))?.distance(pos), g)))
            .filter(|(d, _)| *d <= RADIUS_PX as f32)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1);
        if pressed {
            match grip {
                Some(g) => self.scale.start(items, lo, hi, g),
                None => self.selection = self.entity_at(pos, |e| !e.soft).into_iter().collect(),
            }
            ui.ctx().request_repaint();
        }
        // The box, and its grips with the one under the cursor in red.
        let box_colour = Color32::from_rgb(220, 170, 0);
        for a in 0..3 {
            for g in grips(DVec3::ZERO, DVec3::ONE).into_iter().filter(|g| g[a] == -1.0 && (0..3).all(|k| k == a || g[k] != 0.0)) {
                let mut h = g;
                h[a] = 1.0;
                if let (Some(p), Some(q)) = (self.to_screen(at(g)), self.to_screen(at(h))) {
                    painter.line_segment([p, q], Stroke::new(1.0, box_colour));
                }
            }
        }
        for g in grips(lo, hi) {
            let Some(p) = self.to_screen(at(g)) else { continue };
            let colour = if Some(g) == grip { Color32::from_rgb(220, 0, 0) } else { Color32::from_rgb(0, 170, 0) };
            painter.rect(Rect::from_center_size(p, Vec2::splat(7.0)), 0.0, colour, Stroke::new(1.0, Color32::BLACK), egui::StrokeKind::Middle);
        }
    }

    /// What is under `p`, for which `edge_ok` holds of an edge: its placement and entity.
    fn pick_at(&self, p: Pos2, edge_ok: impl Fn(&Edge) -> bool) -> Option<(usize, Entity)> {
        pick_entity(&placed(&self.model, &self.indexes, &self.placements), &probe(&self.camera, self.viewport, p), edge_ok)
    }

    /// The entity of the edit context under `p`, for which `edge_ok` holds of an edge: an edge or
    /// face of its mesh, or the instance holding what is there (GRP-004); none outside it.
    fn entity_at(&self, p: Pos2, edge_ok: impl Fn(&Edge) -> bool) -> Option<Entity> {
        let (k, e) = self.pick_at(p, edge_ok)?;
        match self.owner(k) {
            Owner::Active => Some(e),
            Owner::Child(i) => Some(Entity::Instance(i)),
            Owner::Outside => None,
        }
    }

    /// The Select and Lasso tools' clicks, boxes and loops (SEL-002..SEL-006).
    fn select_input(&mut self, ui: &egui::Ui, response: &egui::Response, press: Option<Pos2>, pointer: Option<Pos2>, mods: Modifiers) {
        if response.drag_started_by(PointerButton::Primary)
            && let Some(p) = press
        {
            self.outline = Some(vec![p]);
        }
        let lasso = self.tool == Tool::Lasso;
        let op = select_op(mods, lasso);
        // Double and triple clicks add rather than toggle (SEL-005).
        let many = if op == Op::Toggle { Op::Add } else { op };
        if let Some(p) = response.interact_pointer_pos()
            && response.clicked_by(PointerButton::Primary)
        {
            let hit = self.pick_at(p, |e| !e.soft);
            let picked = self.entity_at(p, |e| !e.soft);
            if let Some(s) = self.section_at(p) {
                select::apply(&mut self.selection, op, [Entity::Section(s)]);
            } else if !self.path.is_empty() && hit.is_none_or(|(k, _)| self.owner(k) == Owner::Outside) {
                // A click outside the edit context closes it, back to the context holding what was clicked (GRP-005).
                let depth = hit.map_or(0, |(k, _)| self.placements[k].path.iter().zip(&self.path).take_while(|(a, b)| a == b).count());
                self.leave(depth);
            } else if response.triple_clicked_by(PointerButton::Primary) {
                let all = picked.map(|e| select::connected(&self.work.mesh, e)).unwrap_or_default();
                select::apply(&mut self.selection, many, all);
            } else if response.double_clicked_by(PointerButton::Primary)
                && let Some(Entity::Instance(i)) = picked
            {
                self.enter(i);
            } else if response.double_clicked_by(PointerButton::Primary) {
                let both = picked.map(|e| select::with_neighbours(&self.work.mesh, e)).unwrap_or_default();
                select::apply(&mut self.selection, many, both);
            } else {
                select::apply(&mut self.selection, op, picked);
            }
        }
        let Some(end) = pointer else { return };
        let stopped = response.drag_stopped_by(PointerButton::Primary);
        if !response.dragged_by(PointerButton::Primary) && !stopped {
            self.outline = None;
            return;
        }
        let Some(outline) = self.outline.as_mut() else { return };
        if lasso && outline.last() != Some(&end) {
            outline.push(end);
        }
        let start = outline[0];
        let polygon: Vec<Pos2> = if lasso {
            outline.clone()
        } else {
            let r = Rect::from_two_pos(start, end);
            vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
        };
        // A window runs left to right, or a lasso clockwise on screen; the rest cross.
        let twice_area: f32 = (0..polygon.len())
            .map(|i| {
                let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
                a.x * b.y - b.x * a.y
            })
            .sum();
        // Screen y runs down, so a positive area is clockwise.
        let crossing = if lasso { twice_area < 0.0 } else { end.x < start.x };
        let stroke = Stroke::new(1.0, Color32::BLACK);
        let mut closed = polygon.clone();
        closed.push(polygon[0]);
        if crossing {
            ui.painter().extend(egui::Shape::dashed_line(&closed, stroke, 6.0, 4.0));
        } else {
            ui.painter().add(egui::Shape::line(closed, stroke));
        }
        if stopped {
            self.outline = None;
            if polygon.len() >= 3 {
                let ndc: Vec<DVec2> = polygon.iter().map(|&p| self.ndc(p)).collect();
                let mut picked = select::within(&self.work.mesh, &DAffine3::IDENTITY, &self.camera, self.aspect(), &ndc, crossing);
                picked.extend((0..self.work.instances.len()).filter(|&i| self.boxed(i, &ndc, crossing)).map(Entity::Instance));
                select::apply(&mut self.selection, op, picked);
            }
        }
    }

    /// Whether a selection box or lasso, `polygon` in normalised device coordinates, picks instance
    /// `i` of the edit context: wholly inside it, or with `crossing` inside or crossing it (GRP-004).
    fn boxed(&self, i: usize, polygon: &[DVec2], crossing: bool) -> bool {
        let counts: Vec<(usize, usize)> = self
            .inside(i)
            .map(|p| {
                let m = &self.model.defs[p.def].mesh;
                (select::within(m, &p.transform, &self.camera, self.aspect(), polygon, crossing).len(), select::all(m).len())
            })
            .collect();
        if crossing { counts.iter().any(|c| c.0 > 0) } else { counts.iter().any(|c| c.1 > 0) && counts.iter().all(|c| c.0 == c.1) }
    }

    /// Select All: every edge that is not hidden, every face and every instance (SEL-007).
    fn select_all(&mut self) {
        self.selection = select::all(&self.work.mesh);
        let shown = (0..self.work.instances.len()).filter(|&i| self.model.tags[self.work.instances[i].tag].visible);
        self.selection.extend(shown.map(Entity::Instance));
    }

    /// The Eraser: marks the edges the cursor passes while the button is down, then applies (ERASE-002).
    fn eraser_input(&mut self, ui: &egui::Ui, response: &egui::Response, pointer: Option<Pos2>, mods: Modifiers) {
        let mode = EraserMode::of(mods);
        if response.hovered() && ui.input(|i| i.pointer.primary_pressed()) {
            self.marked = Some(Vec::new());
        }
        if response.is_pointer_button_down_on()
            && let Some(p) = pointer
            && self.marked.is_some()
        {
            // Every few points along the path since the last frame, so a fast drag misses no edge.
            let (pressed, delta) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.delta()));
            let delta = if pressed { Vec2::ZERO } else { delta };
            let steps = (delta.length() / 4.0).ceil().max(1.0) as usize;
            for i in 0..steps {
                let q = p - delta * (i as f32 / steps as f32);
                // Unsoftening picks the softened edges nothing else sees (ERASE-004).
                if let Some(Entity::Edge(e)) = self.entity_at(q, |e| e.soft == (mode == EraserMode::Unsoften))
                    && let Some(marked) = &mut self.marked
                    && !marked.contains(&e)
                {
                    marked.push(e);
                }
            }
        }
        if response.clicked_by(PointerButton::Primary) || response.drag_stopped_by(PointerButton::Primary) {
            self.erase_marked(mode);
        }
        for &e in self.marked.iter().flatten() {
            let [a, b] = self.work.mesh.edges()[e.0].ends.map(|v| self.work.mesh.pos(v));
            if let (Some(a), Some(b)) = (self.to_screen(a), self.to_screen(b)) {
                ui.painter().line_segment([a, b], Stroke::new(3.0, SELECTED));
            }
        }
    }

    /// The Line tool's pointer input, and its inference drawn at the cursor.
    fn line_input(&mut self, ui: &egui::Ui, response: &egui::Response, pointer: Option<Pos2>, mods: Modifiers, time: f64) {
        // Off the viewport the last inference stays, for a value typed in the meantime.
        let Some(pos) = pointer.filter(|p| self.viewport.contains(*p)) else { return };
        // Hovering still for a moment sets the references (INF-005, INF-006).
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(DWELL));
        // Shift, or Alt in the Line tool except on macOS, locks the inference while held (INF-010);
        // Rectangle, Arc and 2 Point Arc have no lock (modeler-ux.md, Tools).
        let mac = cfg!(target_os = "macos");
        let held = match self.tool {
            Tool::Line => mods.shift || mods.alt && !mac,
            Tool::Shape(Shape::RotatedRectangle | Shape::Circle | Shape::Polygon) => mods.shift,
            _ => false,
        };
        // The shape's Alt: Rectangle's draw-from-centre is Option on macOS, Rotated Rectangle's plane lock Command.
        let alt = if mac && self.tool == Tool::Shape(Shape::RotatedRectangle) { mods.mac_cmd } else { mods.alt };
        let mut inf = self.infer(pos, time, held);
        // A click, or the release ending a drag, places a point (LINE-002).
        let pressed = response.hovered() && ui.input(|i| i.pointer.primary_pressed());
        let shape = matches!(self.tool, Tool::Shape(_));
        if shape {
            self.shape.hover(self.on_plane(&inf, pos, alt), alt);
        }
        if pressed || response.drag_stopped_by(PointerButton::Primary) && self.reference().is_some() {
            if shape {
                self.shape_click(pos, inf.point);
            } else {
                self.line_click(inf.point);
            }
            inf = self.engine.infer(&placed(&self.model, &self.indexes, &self.placements), &probe(&self.camera, self.viewport, pos), time);
            if shape {
                self.shape.hover(self.on_plane(&inf, pos, alt), alt);
            }
        }
        self.draw_inference(ui.painter(), &inf, pos);
        // The status bar is laid out before the viewport: show it the new length.
        if self.inference.as_ref() != Some(&inf) {
            ui.ctx().request_repaint();
        }
        self.inference = Some(inf);
    }

    /// The Push/Pull tool's pointer input: a press on a face starts, the cursor sets the distance,
    /// and a click or the release ending a drag commits (PUSH-002, PUSH-003, PUSH-006, PUSH-009).
    fn pushpull_input(&mut self, ui: &egui::Ui, response: &egui::Response, pointer: Option<Pos2>, time: f64) {
        let Some(pos) = pointer.filter(|p| self.viewport.contains(*p)) else { return };
        let face = match self.entity_at(pos, |_| false) {
            Some(Entity::Face(f)) => Some(f),
            _ => None,
        };
        let pressed = response.hovered() && ui.input(|i| i.pointer.primary_pressed());
        if response.double_clicked_by(PointerButton::Primary)
            && let Some(f) = face
            && self.push.double_click(&mut self.work.mesh, f).is_some()
        {
            self.commit("Push/Pull");
        }
        let painter = ui.painter();
        if let Some((from, dir)) = self.push.line() {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(DWELL));
            let probe = probe(&self.camera, self.viewport, pos);
            let mut inf = self.engine.infer(&placed(&self.model, &self.indexes, &self.placements), &probe, time);
            // A point, or a face out of the pushed face's plane, sets the distance level with it (PUSH-003).
            let level = (inf.point - from).dot(dir);
            let point = matches!(inf.kind, Kind::Endpoint | Kind::Midpoint | Kind::Intersection | Kind::GuidePoint | Kind::OnEdge);
            if !point && !(inf.kind == Kind::OnFace && level.abs() > TOLERANCE) {
                inf.point = from + dir * screen_nearest(&probe, from, dir).unwrap_or(0.0);
                inf.kind = Kind::Free;
                inf.guides.clear();
            }
            self.push.hover(inf.point);
            if (pressed || response.drag_stopped_by(PointerButton::Primary)) && self.push.click(&mut self.work.mesh).is_some() {
                self.commit("Push/Pull");
            }
            self.draw_inference(painter, &inf, pos);
            if self.inference.as_ref() != Some(&inf) {
                ui.ctx().request_repaint();
            }
            self.inference = Some(inf);
        } else if let Some(f) = face {
            if pressed {
                self.push.start(&self.work.mesh, f, self.point_under(pos));
                ui.ctx().request_repaint();
            }
            // The face under the cursor is highlighted (PUSH-002).
            for l in self.work.mesh.face_loops(f) {
                let points: Option<Vec<Pos2>> = l.iter().chain(&l[..1]).map(|p| self.to_screen(p.0)).collect();
                if let Some(points) = points {
                    painter.add(egui::Shape::line(points, Stroke::new(2.0, SELECTED)));
                }
            }
        }
        if self.push.copy {
            Self::copy_mark(painter, pos);
        }
    }

    /// The Offset tool's pointer input: a press on a face starts, the cursor sets the distance,
    /// and a click commits (OFFS-002).
    fn offset_input(&mut self, ui: &egui::Ui, response: &egui::Response, pointer: Option<Pos2>, time: f64) {
        let Some(pos) = pointer.filter(|p| self.viewport.contains(*p)) else { return };
        let face = match self.entity_at(pos, |_| false) {
            Some(Entity::Face(f)) => Some(f),
            _ => None,
        };
        let pressed = response.hovered() && ui.input(|i| i.pointer.primary_pressed());
        let painter = ui.painter();
        if self.offset.offsetting() {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(DWELL));
            let probe = probe(&self.camera, self.viewport, pos);
            let inf = self.engine.infer(&placed(&self.model, &self.indexes, &self.placements), &probe, time);
            // The cursor's point on the face's plane sets the distance (OFFS-002).
            if let Some((o, n)) = self.offset.plane() {
                self.offset.hover(self.onto_plane(&inf, pos, o, n));
            }
            if pressed || response.drag_stopped_by(PointerButton::Primary) {
                match self.offset.click(&mut self.work.mesh) {
                    Ok(Some(_)) => self.commit("Offset"),
                    Ok(None) => {}
                    Err(e) => self.error = Some(e),
                }
            }
            self.draw_inference(painter, &inf, pos);
            if self.inference.as_ref() != Some(&inf) {
                ui.ctx().request_repaint();
            }
            self.inference = Some(inf);
        } else if let Some(f) = face {
            if pressed {
                self.offset.start(&self.work.mesh, f, self.point_under(pos));
                ui.ctx().request_repaint();
            }
            // The face under the cursor is highlighted (OFFS-002).
            for l in self.work.mesh.face_loops(f) {
                let points: Option<Vec<Pos2>> = l.iter().chain(&l[..1]).map(|p| self.to_screen(p.0)).collect();
                if let Some(points) = points {
                    painter.add(egui::Shape::line(points, Stroke::new(2.0, SELECTED)));
                }
            }
        }
    }

    /// The inference's lines, the segment being drawn, the marker and the tooltip (INF-012).
    fn draw_inference(&self, painter: &egui::Painter, inf: &Inference, cursor: Pos2) {
        let width = if inf.locked { 3.0 } else { 1.5 };
        // A guide line is drawn already, and needs a line of its own only to show it locked (INF-010, INF-012).
        for g in inf.guides.iter().filter(|g| g.kind != Kind::OnGuide || inf.locked) {
            let (Some(a), Some(b)) = (self.to_screen(g.from), self.to_screen(g.to)) else { continue };
            let stroke = Stroke::new(width, shown_as(g.kind).1);
            if matches!(g.kind, Kind::FromPoint(_)) {
                painter.extend(egui::Shape::dashed_line(&[a, b], stroke, 4.0, 4.0));
            } else {
                painter.line_segment([a, b], stroke);
            }
        }
        // The segment, shape or push being drawn (LINE-003, SHAPE-008, PUSH-002); a segment takes its inference's colour.
        let (pending, copy) = match self.tool {
            Tool::Move => (self.mover.pending(), self.mover.copy),
            Tool::Rotate => (self.rotate.pending(), self.rotate.copy),
            Tool::Scale => (self.scale.pending(), false),
            _ => (None, false),
        };
        // Instances moving show their edges where they go (GRP-009).
        let segments = match (self.tool, pending) {
            (Tool::PushPull, _) => self.push.preview(&self.work.mesh),
            (Tool::Offset, _) => self.offset.preview(&self.work.mesh),
            (_, Some((items, t))) => {
                let mut s = self.work.mesh.transformed_edges(items, &t, copy);
                s.extend(items.instances.iter().flat_map(|&i| self.instance_edges(i, &t)));
                if !copy {
                    for &i in &items.sections {
                        let c = self.section_corners(&self.work.sections[i].mapped(&t));
                        s.extend((0..4).map(|k| [c[k], c[(k + 1) % 4]]));
                    }
                }
                s
            }
            _ => Vec::new(),
        };
        let previews = match self.tool {
            Tool::Shape(_) => vec![self.shape.preview()],
            Tool::Line => vec![self.line.start.map(|s| vec![s, inf.point]).unwrap_or_default()],
            _ => segments.iter().map(|s| s.to_vec()).collect(),
        };
        for preview in previews {
            let colour = if preview.len() == 2 && self.tool == Tool::Line { segment_colour(preview[0], inf) } else { Color32::BLACK };
            if let Some(points) = preview.iter().map(|&p| self.to_screen(p)).collect::<Option<Vec<Pos2>>>() {
                painter.add(egui::Shape::line(points, Stroke::new(width, colour)));
            }
        }
        let Some(p) = self.to_screen(inf.point) else { return };
        let (marker, colour) = shown_as(inf.kind);
        let outline = Stroke::new(1.0, Color32::BLACK);
        match marker {
            Some(Marker::Dot) => {
                painter.circle(p, 5.0, colour, outline);
            }
            Some(Marker::Cross) => {
                for d in [Vec2::new(5.0, 5.0), Vec2::new(5.0, -5.0)] {
                    painter.line_segment([p - d, p + d], Stroke::new(2.0, colour));
                }
            }
            Some(Marker::Square) => {
                let square = Rect::from_center_size(p, Vec2::splat(9.0));
                painter.rect(square, 0.0, colour, outline, egui::StrokeKind::Middle);
            }
            Some(Marker::Diamond) => {
                let corners = [(0.0, -6.0), (6.0, 0.0), (0.0, 6.0), (-6.0, 0.0)].map(|(x, y)| p + Vec2::new(x, y));
                painter.add(egui::Shape::convex_polygon(corners.to_vec(), colour, outline));
            }
            None => {}
        }
        let tip = inf.kind.tooltip();
        if !tip.is_empty() {
            let galley = painter.layout_no_wrap(tip.to_owned(), egui::FontId::proportional(12.0), Color32::BLACK);
            let mut at = cursor + Vec2::new(14.0, 16.0);
            if at.x + galley.size().x + 4.0 > self.viewport.right() {
                at.x = cursor.x - 14.0 - galley.size().x;
            }
            painter.rect_filled(Rect::from_min_size(at, galley.size()).expand(3.0), 2.0, Color32::from_rgb(255, 255, 225));
            painter.galley(at, galley, Color32::BLACK);
        }
    }

    fn pan(&mut self, pixels: DVec2) {
        let depth = (self.grab - self.camera.eye).dot(self.camera.forward());
        self.camera.pan_pixels(pixels, self.viewport.height() as f64, depth);
    }

    fn zoom_window(&mut self, r: Rect) {
        if r.width() < 4.0 || r.height() < 4.0 {
            return;
        }
        self.remember();
        let p = self.point_under(r.center());
        self.camera.recentre(p);
        let factor = (r.width() / self.viewport.width()).max(r.height() / self.viewport.height());
        self.camera.zoom_about(p, factor as f64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, RawInput, pos2, vec2};
    use sketchy_core::mesh::{FaceId, Mesh};
    use sketchy_core::model::ROOT;

    struct Harness {
        ctx: egui::Context,
        app: App,
        time: f64,
        modifiers: Modifiers,
    }

    impl Harness {
        fn new() -> Self {
            let mut h = Harness { ctx: egui::Context::default(), app: App::default(), time: 0.0, modifiers: Modifiers::NONE };
            h.frame(vec![]);
            h.frame(vec![]);
            h
        }

        fn frame(&mut self, mut events: Vec<Event>) {
            self.time += 0.1;
            events.insert(0, Event::ModifiersChanged(self.modifiers));
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0))),
                events,
                time: Some(self.time),
                ..Default::default()
            };
            let mut out = self.ctx.run_ui(input, |ui| self.app.ui(ui));
            out.textures_delta.clear();
        }

        fn button(&mut self, button: PointerButton, pos: Pos2, pressed: bool) {
            let m = self.modifiers;
            self.frame(vec![Event::PointerMoved(pos), Event::PointerButton { pos, button, pressed, modifiers: m }]);
        }

        fn drag(&mut self, button: PointerButton, from: Pos2, to: Pos2) {
            self.button(button, from, true);
            for i in 1..=4 {
                self.frame(vec![Event::PointerMoved(from + (to - from) * (i as f32 / 4.0))]);
            }
            self.button(button, to, false);
        }

        fn key(&mut self, key: Key, modifiers: Modifiers) {
            let event = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
            self.frame(vec![event(true), event(false)]);
        }

        fn centre(&self) -> Pos2 {
            self.app.viewport.center()
        }

        fn front() -> Self {
            let mut h = Harness::new();
            h.app.camera.set_view(StandardView::Front);
            h
        }
    }

    impl Harness {
        /// Clicks at the model point `p`.
        fn click_at(&mut self, p: DVec3) {
            let pos = self.app.to_screen(p).expect("in view");
            self.frame(vec![Event::PointerMoved(pos)]);
            self.button(PointerButton::Primary, pos, true);
            self.button(PointerButton::Primary, pos, false);
        }

        fn hover(&mut self, p: DVec3) {
            let pos = self.app.to_screen(p).expect("in view");
            self.frame(vec![Event::PointerMoved(pos)]);
        }

        fn type_text(&mut self, text: &str) {
            for c in text.chars() {
                let key = Key::from_name(&c.to_uppercase().to_string());
                let mut events: Vec<Event> = key
                    .map(|key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE })
                    .into_iter()
                    .collect();
                events.push(Event::Text(c.to_string()));
                self.frame(events);
            }
        }

        fn line(&mut self) {
            self.app.camera.set_view(StandardView::Top);
            self.key(Key::L, Modifiers::NONE);
        }
    }

    fn close(a: DVec2, b: DVec2) -> bool {
        a.distance(b) < 1e-3
    }

    #[test]
    fn layout_follows_modeler_ux() {
        let names: Vec<&str> = TOOLBAR.iter().flat_map(|r| r.iter().map(|b| b.1)).collect();
        assert_eq!(
            names,
            [
                "Select", "Lasso", "Paint Bucket", "Eraser", "Make Component", "Line", "Rectangle",
                "Rotated Rectangle", "Circle", "Polygon", "Arc", "2 Point Arc", "Move", "Push/Pull", "Rotate",
                "Follow Me", "Scale", "Offset", "Tape Measure", "Dimensions", "Protractor", "Text", "Axes",
                "Orbit", "Pan", "Zoom", "Zoom Window", "Zoom Extents", "Previous", "Section Plane",
            ]
        );
        // Every toolbar button names an embedded icon, and no embedded icon goes unused (ADR 0008).
        let icons: Vec<&str> = TOOLBAR.iter().flat_map(|r| r.iter().map(|b| b.0)).collect();
        for name in &icons {
            assert!(crate::icons::ICONS.iter().any(|(n, _)| n == name), "no icon for {name:?}");
        }
        for (name, _) in crate::icons::ICONS {
            assert!(icons.contains(name), "the icon {name:?} is not on the toolbar");
        }
        assert_eq!(MENUS, ["File", "Edit", "View", "Camera", "Draw", "Tools", "Window", "Help"]);
        assert_eq!(TRAY, ["Entity Info", "Materials", "Components", "Tags", "Scenes", "Outliner"]);
        let h = Harness::new();
        let vp = h.app.viewport;
        assert!(vp.left() > 40.0 && vp.right() < 1200.0 && vp.top() > 10.0 && vp.bottom() < 890.0, "{vp:?}");
    }

    // NAV-002, NAV-007
    #[test]
    fn middle_drag_orbits_with_the_mouse_and_keeps_the_tool() {
        let mut h = Harness::front();
        h.app.tool = Tool::Pan;
        let c = h.centre();
        h.drag(PointerButton::Middle, c, c + vec2(100.0, 0.0));
        assert!(h.app.camera.eye.x < -100.0, "eye should move left: {}", h.app.camera.eye);
        h.drag(PointerButton::Middle, c, c + vec2(0.0, 60.0));
        assert!(h.app.camera.eye.z > 100.0, "dragging down looks from above");
        assert_eq!(h.app.tool, Tool::Pan);
    }

    // NAV-003
    #[test]
    fn shift_middle_drag_pans_keeping_the_grabbed_point() {
        let mut h = Harness::new();
        let (from, to) = (h.centre() + vec2(-50.0, 80.0), h.centre() + vec2(70.0, 120.0));
        let grabbed = h.app.point_under(from);
        let forward = h.app.camera.forward();
        h.modifiers = Modifiers::SHIFT;
        h.drag(PointerButton::Middle, from, to);
        assert!(h.app.camera.forward().distance(forward) < 1e-9);
        assert!(close(h.app.camera.project(grabbed, h.app.aspect()), h.app.ndc(to)));
    }

    // NAV-004, NAV-007
    #[test]
    fn scroll_zooms_towards_the_cursor() {
        let mut h = Harness::new();
        h.app.tool = Tool::Orbit;
        let at = h.centre() + vec2(-120.0, 90.0);
        let p = h.app.point_under(at);
        let d = h.app.camera.distance();
        let wheel = |y| Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, y),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        };
        h.frame(vec![Event::PointerMoved(at), wheel(1.0)]);
        assert!(h.app.camera.distance() < d);
        assert!(close(h.app.camera.project(p, h.app.aspect()), h.app.ndc(at)));
        h.frame(vec![wheel(-2.0)]);
        assert!(h.app.camera.distance() > d);
        assert_eq!(h.app.tool, Tool::Orbit);
    }

    // NAV-006
    #[test]
    fn space_selects_after_clicking_a_toolbar_button() {
        let mut h = Harness::new();
        let orbit = pos2(22.0, 457.0);
        h.button(PointerButton::Primary, orbit, true);
        h.button(PointerButton::Primary, orbit, false);
        assert_eq!(h.app.tool, Tool::Orbit);
        h.key(Key::Space, Modifiers::NONE);
        h.frame(vec![]);
        assert_eq!(h.app.tool, Tool::Select);
    }

    // NAV-005
    #[test]
    fn double_middle_click_recentres() {
        let mut h = Harness::new();
        let at = h.centre() + vec2(150.0, 100.0);
        let p = h.app.point_under(at);
        for _ in 0..2 {
            h.button(PointerButton::Middle, at, true);
            h.button(PointerButton::Middle, at, false);
        }
        assert!(h.app.camera.target.distance(p) < 1e-6);
        assert!(close(h.app.camera.project(p, h.app.aspect()), DVec2::ZERO));
    }

    // NAV-006
    #[test]
    fn keys_pick_navigation_tools() {
        let mut h = Harness::new();
        for (key, tool) in [(Key::O, Tool::Orbit), (Key::H, Tool::Pan), (Key::Z, Tool::Zoom), (Key::Space, Tool::Select)] {
            h.key(key, Modifiers::NONE);
            assert_eq!(h.app.tool, tool);
        }
    }

    // NAV-006
    #[test]
    fn orbit_tool_drags_orbit_pan_and_free_orbit() {
        let mut h = Harness::front();
        h.key(Key::O, Modifiers::NONE);
        let c = h.centre();
        h.drag(PointerButton::Primary, c, c + vec2(100.0, 0.0));
        assert!(h.app.camera.eye.x < -100.0);
        let forward = h.app.camera.forward();
        h.modifiers = Modifiers::SHIFT;
        h.drag(PointerButton::Primary, c, c + vec2(50.0, 50.0));
        assert!(h.app.camera.forward().distance(forward) < 1e-9, "Shift pans");
        h.modifiers = Modifiers::ALT;
        h.drag(PointerButton::Primary, c, c + vec2(80.0, 80.0));
        assert!(h.app.camera.right().z.abs() > 1e-3, "Alt orbits without gravity");
    }

    // NAV-006, NAV-011
    #[test]
    fn zoom_tool_zooms_and_changes_field_of_view() {
        let mut h = Harness::new();
        h.key(Key::Z, Modifiers::NONE);
        assert_eq!(h.app.measurement(), ("Field of View", "35.00 deg".to_owned()));
        let c = h.centre();
        let d = h.app.camera.distance();
        h.drag(PointerButton::Primary, c, c - vec2(0.0, 50.0));
        assert!(h.app.camera.distance() < d);
        h.modifiers = Modifiers::SHIFT;
        h.drag(PointerButton::Primary, c, c + vec2(0.0, 50.0));
        assert!(h.app.camera.fov_deg > 35.0);
    }

    // NAV-008
    #[test]
    fn shift_z_zooms_extents() {
        let mut h = Harness::new();
        h.app.camera.pan(DVec3::new(5e4, 0.0, 0.0));
        h.key(Key::Z, Modifiers::SHIFT);
        assert!(h.app.camera.target.length() < 1e-6);
        assert_eq!(h.app.tool, Tool::Select);
    }

    // NAV-012
    #[test]
    fn zoom_window_fills_the_view_with_the_rectangle() {
        let mut h = Harness::new();
        h.app.tool = Tool::ZoomWindow;
        let (a, b) = (h.centre() + vec2(40.0, 60.0), h.centre() + vec2(240.0, 160.0));
        let p = h.app.point_under(Rect::from_two_pos(a, b).center());
        let d = h.app.camera.distance();
        h.drag(PointerButton::Primary, a, b);
        assert!(close(h.app.camera.project(p, h.app.aspect()), DVec2::ZERO));
        assert!(h.app.camera.distance() < d * 0.5);
    }

    // NAV-013
    #[test]
    fn previous_steps_back_through_views() {
        let mut h = Harness::new();
        let start = h.app.camera;
        h.app.set_view(StandardView::Top);
        let top = h.app.camera;
        let c = h.centre();
        h.drag(PointerButton::Middle, c, c + vec2(60.0, 0.0));
        h.app.run(Action::Previous);
        assert_eq!(h.app.camera, top);
        h.app.run(Action::Previous);
        assert_eq!(h.app.camera, start);
    }

    fn edges(m: &Mesh) -> Vec<(DVec3, DVec3)> {
        m.edges().iter().map(|e| (m.pos(e.ends[0]), m.pos(e.ends[1]))).collect()
    }

    // LINE-001
    #[test]
    fn line_001_l_starts_the_line_tool() {
        let mut h = Harness::new();
        h.key(Key::L, Modifiers::NONE);
        assert_eq!(h.app.tool, Tool::Line);
        assert_eq!(h.app.hint(), "Select start point.");
        assert_eq!(find("Line").3, Some(Action::Tool(Tool::Line)));
    }

    // LINE-002, LINE-003
    #[test]
    fn line_002_clicks_draw_and_the_preview_leaves_the_model_alone() {
        let mut h = Harness::new();
        h.line();
        h.click_at(DVec3::ZERO);
        h.hover(DVec3::new(1000.0, 3.0, 0.0));
        assert_eq!(h.app.work.mesh.edges().len(), 0);
        assert_eq!(h.app.measurement().0, "Length");
        assert!(h.app.measurement().1.ends_with("1000 mm"), "{:?}", h.app.measurement());
        assert!(h.app.hint().starts_with("Select end point"));
        h.click_at(DVec3::new(1000.0, 3.0, 0.0));
        let (a, b) = edges(&h.app.work.mesh)[0];
        assert!(a.length() < 1.0 && (b - a).y == 0.0 && (b.x - 1000.0).abs() < 1.0, "snapped to the red axis: {a} {b}");
        // Pressing, dragging and releasing draws one segment.
        let (a, b) = (h.app.to_screen(DVec3::new(0.0, 2000.0, 0.0)).unwrap(), h.app.to_screen(DVec3::new(800.0, 2600.0, 0.0)).unwrap());
        h.key(Key::Escape, Modifiers::NONE);
        h.drag(PointerButton::Primary, a, b);
        assert_eq!(h.app.work.mesh.edges().len(), 2);
        assert_eq!(h.app.line.start.map(|s| s.distance(DVec3::new(800.0, 2600.0, 0.0)) < 10.0), Some(true));
    }

    // LINE-004, MEAS-001
    #[test]
    fn line_004_typed_length_draws_exactly() {
        let mut h = Harness::new();
        h.line();
        h.click_at(DVec3::ZERO);
        h.hover(DVec3::new(500.0, 2.0, 0.0));
        h.type_text("3m");
        assert_eq!(h.app.tool, Tool::Line, "letters after a digit go to the box");
        assert_eq!(h.app.measurement().1, "3m");
        h.key(Key::Enter, Modifiers::NONE);
        let (a, b) = edges(&h.app.work.mesh)[0];
        assert!((a.distance(b) - 3000.0).abs() < 1e-9 && (b - a).y == 0.0, "{a} {b}");
        h.type_text("25z");
        h.key(Key::Backspace, Modifiers::NONE);
        assert_eq!(h.app.tool, Tool::Line);
        assert_eq!(h.app.measurement().1, "25");
    }

    // LINE-004
    #[test]
    fn line_004_typed_length_after_leaving_the_viewport_draws_a_new_edge() {
        let mut h = Harness::new();
        h.line();
        h.click_at(DVec3::ZERO);
        h.click_at(DVec3::new(1000.0, 3.0, 0.0));
        h.hover(DVec3::new(1000.0, 800.0, 0.0));
        h.frame(vec![Event::PointerMoved(pos2(300.0, 885.0))]);
        h.type_text("500");
        h.key(Key::Enter, Modifiers::NONE);
        let lengths: Vec<f64> = edges(&h.app.work.mesh).iter().map(|(a, b)| (a.distance(*b) * 1e6).round() / 1e6).collect();
        assert_eq!(lengths.len(), 2, "{lengths:?}");
        assert_eq!(lengths[1], 500.0);
    }

    // MEAS-003
    #[test]
    fn meas_003_a_malformed_value_shows_red_and_changes_nothing() {
        let mut h = Harness::new();
        h.line();
        h.click_at(DVec3::ZERO);
        h.hover(DVec3::new(500.0, 2.0, 0.0));
        h.type_text("12x");
        h.key(Key::Enter, Modifiers::NONE);
        assert!(h.app.typed_bad && h.app.work.mesh.edges().is_empty());
        assert_eq!(h.app.measurement().1, "12x");
        h.type_text("4");
        assert!(!h.app.typed_bad);
        assert_eq!(h.app.measurement().1, "4");
    }

    // LINE-005, MESH-005
    #[test]
    fn line_005_closing_a_rectangle_makes_a_face() {
        let mut h = Harness::new();
        h.line();
        for p in [(0.0, 0.0), (1000.0, 0.0), (1000.0, 800.0), (0.0, 800.0), (0.0, 0.0)] {
            h.click_at(DVec3::new(p.0, p.1, 0.0));
        }
        assert_eq!(h.app.work.mesh.faces().len(), 1);
        assert_eq!(h.app.line.start, None);
        assert_eq!(h.app.model.defs[0].version, 4, "four commits");
    }

    // LINE-003
    #[test]
    fn line_003_segment_takes_the_colour_of_its_inference() {
        let mut h = Harness::new();
        h.line();
        h.click_at(DVec3::ZERO);
        h.hover(DVec3::new(800.0, 5.0, 0.0));
        let start = h.app.line.start.unwrap();
        assert_eq!(segment_colour(start, h.app.inference.as_ref().unwrap()), RED_AXIS);
        h.hover(DVec3::new(800.0, 600.0, 0.0));
        assert_eq!(segment_colour(start, h.app.inference.as_ref().unwrap()), Color32::BLACK);
    }

    // INF-010
    #[test]
    #[cfg_attr(target_os = "macos", ignore = "Option does not lock on macOS")]
    fn inf_010_alt_locks_in_the_line_tool() {
        let mut h = Harness::new();
        h.line();
        h.click_at(DVec3::ZERO);
        h.hover(DVec3::new(800.0, 5.0, 0.0));
        h.modifiers = Modifiers::ALT;
        h.hover(DVec3::new(800.0, 5.0, 0.0));
        h.hover(DVec3::new(600.0, 900.0, 0.0));
        let inf = h.app.inference.clone().unwrap();
        assert!(inf.locked && inf.kind == Kind::Axis(0), "{inf:?}");
        h.modifiers = Modifiers::NONE;
        h.hover(DVec3::new(600.0, 900.0, 0.0));
        assert!(!h.app.inference.clone().unwrap().locked);
    }

    // INF-011
    #[test]
    fn inf_011_arrow_keys_lock_axes_in_the_line_tool() {
        let mut h = Harness::new();
        h.line();
        h.click_at(DVec3::ZERO);
        h.key(Key::ArrowLeft, Modifiers::NONE);
        h.hover(DVec3::new(700.0, 900.0, 0.0));
        let inf = h.app.inference.clone().unwrap();
        assert!(inf.locked && inf.kind == Kind::Axis(1));
        assert!(inf.point.x.abs() < 1e-6);
    }

    // INF-012
    #[test]
    fn inf_012_inferences_show_as_modeler_ux_says() {
        let (green, cyan, black, red, blue, magenta) = (
            Color32::from_rgb(0, 170, 0),
            Color32::from_rgb(0, 200, 210),
            Color32::BLACK,
            Color32::from_rgb(220, 0, 0),
            Color32::from_rgb(0, 0, 220),
            MAGENTA,
        );
        let table = [
            (Kind::Endpoint, Some(Marker::Dot), green),
            (Kind::Midpoint, Some(Marker::Dot), cyan),
            (Kind::Intersection, Some(Marker::Cross), black),
            (Kind::OnEdge, Some(Marker::Square), red),
            (Kind::OnFace, Some(Marker::Diamond), blue),
            (Kind::Axis(0), None, RED_AXIS),
            (Kind::Axis(1), None, GREEN_AXIS),
            (Kind::Axis(2), None, BLUE_AXIS),
            (Kind::Parallel, None, magenta),
            (Kind::Perpendicular, None, magenta),
            (Kind::FromPoint(0), None, RED_AXIS),
            (Kind::FromPoint(2), None, BLUE_AXIS),
            (Kind::GuidePoint, Some(Marker::Dot), black),
            (Kind::OnGuide, None, GUIDE),
        ];
        for (kind, marker, colour) in table {
            assert_eq!(shown_as(kind), (marker, colour), "{kind:?}");
        }
    }

    // NAV-003, NAV-004, NAV-005, NAV-016
    #[test]
    fn navigation_pivots_on_the_geometry_under_the_cursor() {
        let mut h = Harness::new();
        let p = [(-2000.0, -2000.0), (2000.0, -2000.0), (2000.0, 2000.0), (-2000.0, 2000.0)].map(|(x, y)| DVec3::new(x, y, 1500.0));
        for i in 0..4 {
            h.app.work.mesh.add_edge(p[i], p[(i + 1) % 4]);
        }
        h.app.mesh_changed();
        let at = h.centre() + vec2(60.0, 40.0);
        let under = h.app.point_under(at);
        assert!((under.z - 1500.0).abs() < 1e-6, "the face, not the ground: {under}");
        let wheel = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, 1.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        };
        h.frame(vec![Event::PointerMoved(at), wheel]);
        assert!(close(h.app.camera.project(under, h.app.aspect()), h.app.ndc(at)));
        for _ in 0..2 {
            h.button(PointerButton::Middle, at, true);
            h.button(PointerButton::Middle, at, false);
        }
        assert!(h.app.camera.target.distance(under) < 1e-6, "recentred on the face");
    }

    // NAV-008
    #[test]
    fn zoom_extents_frames_the_geometry() {
        let mut h = Harness::new();
        h.app.work.mesh.add_edge(DVec3::new(1e5, 0.0, 0.0), DVec3::new(1.2e5, 3e4, 9000.0));
        h.app.mesh_changed();
        h.key(Key::Z, Modifiers::SHIFT);
        assert!(h.app.camera.target.distance(DVec3::new(1.1e5, 1.5e4, 4500.0)) < 1e-6);
    }

    /// A 1000 x 800 face on the ground, seen from above, split into parts at each of `splits` along x.
    fn ground_rect(h: &mut Harness, splits: &[f64]) {
        h.app.camera.set_view(StandardView::Top);
        let p = [(0.0, 0.0), (1000.0, 0.0), (1000.0, 800.0), (0.0, 800.0)].map(|(x, y)| DVec3::new(x, y, 0.0));
        for i in 0..4 {
            h.app.work.mesh.add_edge(p[i], p[(i + 1) % 4]);
        }
        for &x in splits {
            h.app.work.mesh.add_edge(DVec3::new(x, 0.0, 0.0), DVec3::new(x, 800.0, 0.0));
        }
        h.app.mesh_changed();
        h.frame(vec![]);
    }

    impl Harness {
        /// Clicks `n` times in quick succession at the model point `p`.
        fn clicks(&mut self, p: DVec3, n: usize) {
            // Long enough after any earlier click not to join it.
            self.time += 1.0;
            let pos = self.app.to_screen(p).expect("in view");
            self.frame(vec![Event::PointerMoved(pos)]);
            for _ in 0..n {
                for pressed in [true, false] {
                    let m = self.modifiers;
                    self.frame(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: m }]);
                }
            }
        }

        /// Presses at the first model point, drags through the rest and releases at the last.
        fn path(&mut self, points: &[(f64, f64)]) {
            let pos: Vec<Pos2> = points.iter().map(|&(x, y)| self.app.to_screen(DVec3::new(x, y, 0.0)).expect("in view")).collect();
            self.button(PointerButton::Primary, pos[0], true);
            for &p in &pos[1..] {
                self.frame(vec![Event::PointerMoved(p)]);
            }
            self.button(PointerButton::Primary, pos[pos.len() - 1], false);
        }

        fn edge(&self, a: (f64, f64), b: (f64, f64)) -> Entity {
            let (a, b) = (DVec3::new(a.0, a.1, 0.0), DVec3::new(b.0, b.1, 0.0));
            let m = &self.app.work.mesh;
            let i = m.edges().iter().position(|e| {
                let [p, q] = e.ends.map(|v| m.pos(v));
                (p == a && q == b) || (p == b && q == a)
            });
            Entity::Edge(EdgeId(i.expect("edge")))
        }

        fn sorted_selection(&self) -> Vec<Entity> {
            self.app.selection.iter().copied().collect()
        }
    }

    const FACE: Entity = Entity::Face(sketchy_core::mesh::FaceId(0));

    // SEL-001, ERASE-001
    #[test]
    fn sel_001_erase_001_keys_and_buttons_start_the_tools() {
        let mut h = Harness::new();
        h.key(Key::Space, Modifiers::SHIFT);
        assert_eq!(h.app.tool, Tool::Lasso);
        assert!(h.app.hint().starts_with("Drag a loop"));
        h.key(Key::E, Modifiers::NONE);
        assert_eq!(h.app.tool, Tool::Eraser);
        assert!(h.app.hint().contains("Shift = Hide"));
        h.key(Key::Space, Modifiers::NONE);
        assert_eq!(h.app.tool, Tool::Select);
        assert_eq!(find("Lasso").3, Some(Action::Tool(Tool::Lasso)));
        assert_eq!(find("Eraser").3, Some(Action::Tool(Tool::Eraser)));
    }

    // SEL-002, SEL-003, SEL-008
    #[test]
    #[cfg_attr(target_os = "macos", ignore = "Option adds on macOS")]
    fn sel_002_sel_003_clicks_and_modifiers() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        let bottom = h.edge((0.0, 0.0), (1000.0, 0.0));
        h.clicks(DVec3::new(500.0, 400.0, 0.0), 1);
        assert_eq!(h.sorted_selection(), [FACE]);
        assert_eq!(h.app.entity_info(), "Face");
        h.clicks(DVec3::new(500.0, 1.0, 0.0), 1);
        assert_eq!(h.sorted_selection(), [bottom], "the edge near the cursor before the face under it");
        assert_eq!(h.app.entity_info(), "Edge\nLength 1000 mm");
        h.modifiers = Modifiers::CTRL;
        h.clicks(DVec3::new(500.0, 400.0, 0.0), 1);
        assert_eq!(h.app.selection.len(), 2, "Ctrl adds");
        assert_eq!(h.app.entity_info(), "2 Entities");
        h.modifiers = Modifiers::SHIFT;
        h.clicks(DVec3::new(500.0, 1.0, 0.0), 1);
        assert_eq!(h.sorted_selection(), [FACE], "Shift toggles");
        h.modifiers = Modifiers::CTRL | Modifiers::SHIFT;
        h.clicks(DVec3::new(500.0, 400.0, 0.0), 1);
        assert!(h.app.selection.is_empty(), "Ctrl+Shift removes");
        h.modifiers = Modifiers::NONE;
        h.clicks(DVec3::new(500.0, 400.0, 0.0), 1);
        h.clicks(DVec3::new(1400.0, 1100.0, 0.0), 1);
        assert!(h.app.selection.is_empty(), "a click on nothing empties the selection");
        assert_eq!(h.app.entity_info(), "No Selection");
    }

    // SEL-004
    #[test]
    fn sel_004_window_and_crossing_drags() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        let left = h.edge((0.0, 0.0), (0.0, 800.0));
        h.path(&[(-100.0, -100.0), (200.0, 400.0), (500.0, 900.0)]);
        assert_eq!(h.sorted_selection(), [left], "left to right: only what is wholly inside");
        h.path(&[(500.0, 900.0), (200.0, 400.0), (-100.0, -100.0)]);
        assert_eq!(h.app.selection.len(), 4, "right to left: the face and three edges it crosses");
        assert!(h.app.selection.contains(&FACE) && h.app.selection.contains(&left));
    }

    // SEL-005
    #[test]
    fn sel_005_double_and_triple_clicks() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        h.app.work.mesh.add_edge(DVec3::new(3000.0, 0.0, 0.0), DVec3::new(3000.0, 800.0, 0.0));
        h.app.mesh_changed();
        h.clicks(DVec3::new(500.0, 400.0, 0.0), 2);
        assert_eq!(h.app.selection.len(), 5, "the face and its four edges");
        let bottom = h.edge((0.0, 0.0), (1000.0, 0.0));
        h.clicks(DVec3::new(500.0, 1.0, 0.0), 2);
        assert_eq!(h.sorted_selection(), [bottom, FACE], "the edge and its face");
        h.clicks(DVec3::new(500.0, 1.0, 0.0), 3);
        assert_eq!(h.app.selection.len(), 5, "everything connected, not the separate edge");
    }

    // SEL-006
    #[test]
    fn sel_006_lasso_clockwise_and_counter_clockwise() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        h.key(Key::Space, Modifiers::SHIFT);
        let left = h.edge((0.0, 0.0), (0.0, 800.0));
        let clockwise = [(-100.0, -100.0), (-100.0, 900.0), (500.0, 900.0), (500.0, -100.0), (-100.0, -100.0)];
        h.path(&clockwise);
        assert_eq!(h.sorted_selection(), [left]);
        let mut anticlockwise = clockwise;
        anticlockwise.reverse();
        h.path(&anticlockwise);
        assert_eq!(h.app.selection.len(), 4);
        // Shift toggles, Alt adds and Shift+Alt removes in the Lasso.
        h.modifiers = Modifiers::SHIFT | Modifiers::ALT;
        h.path(&clockwise);
        assert_eq!(h.app.selection.len(), 3);
        h.modifiers = Modifiers::ALT;
        h.path(&clockwise);
        assert_eq!(h.app.selection.len(), 4);
    }

    // SEL-007, SEL-009, ERASE-005
    #[test]
    fn sel_007_select_all_none_and_delete() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        h.key(Key::A, Modifiers::COMMAND);
        assert_eq!(h.app.selection.len(), 5);
        h.key(Key::T, Modifiers::COMMAND);
        assert!(h.app.selection.is_empty());
        h.clicks(DVec3::new(500.0, 400.0, 0.0), 1);
        h.key(Key::Delete, Modifiers::NONE);
        assert_eq!((h.app.work.mesh.edges().len(), h.app.work.mesh.faces().len()), (4, 0), "a face goes alone");
        h.key(Key::Z, Modifiers::COMMAND);
        h.clicks(DVec3::new(500.0, 1.0, 0.0), 1);
        h.key(Key::Delete, Modifiers::NONE);
        assert_eq!((h.app.work.mesh.edges().len(), h.app.work.mesh.faces().len()), (3, 0), "an edge takes its face");
        assert!(h.app.selection.is_empty(), "SEL-009");
    }

    // ERASE-002, ERASE-003, UNDO-002
    #[test]
    #[cfg_attr(target_os = "macos", ignore = "Option softens on macOS")]
    fn erase_002_erase_003_eraser_clicks_drags_and_modifiers() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[300.0, 600.0]);
        h.key(Key::E, Modifiers::NONE);
        let before = h.app.work.mesh.clone();
        h.path(&[(100.0, 400.0), (300.0, 400.0), (450.0, 400.0), (600.0, 400.0), (900.0, 400.0)]);
        assert_eq!(h.app.work.mesh.faces().len(), 1, "both edges erased in one go, the faces merged");
        assert_eq!(h.app.work.mesh.edges().len(), 4);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.work.mesh, before, "one undo step restores the exact mesh");
        h.key(Key::Y, Modifiers::COMMAND);
        assert_eq!(h.app.work.mesh.faces().len(), 1);
        h.key(Key::Z, Modifiers::COMMAND);
        // A click on a face erases nothing.
        h.clicks(DVec3::new(150.0, 400.0, 0.0), 1);
        assert_eq!(h.app.work.mesh, before);
        let Entity::Edge(split) = h.edge((300.0, 0.0), (300.0, 800.0)) else { unreachable!() };
        h.modifiers = Modifiers::SHIFT;
        h.clicks(DVec3::new(300.0, 400.0, 0.0), 1);
        assert!(h.app.work.mesh.edges()[split.0].hidden && h.app.work.mesh.faces().len() == 3, "Shift hides");
        h.modifiers = Modifiers::NONE;
        h.clicks(DVec3::new(300.0, 400.0, 0.0), 1);
        assert_eq!(h.app.work.mesh.edges().len(), 10, "a hidden edge is not picked (ERASE-004)");
        h.app.unhide_all();
        assert!(!h.app.work.mesh.edges()[split.0].hidden, "ERASE-006");
        assert_eq!(h.app.steps.names().0, Some("Unhide"));
        h.modifiers = Modifiers::CTRL;
        h.clicks(DVec3::new(300.0, 400.0, 0.0), 1);
        assert!(h.app.work.mesh.edges()[split.0].soft, "Ctrl softens");
        h.modifiers = Modifiers::NONE;
        h.clicks(DVec3::new(300.0, 400.0, 0.0), 1);
        assert!(h.app.work.mesh.edges()[split.0].soft, "the plain Eraser does not see softened edges (ERASE-004)");
        h.modifiers = Modifiers::ALT;
        h.clicks(DVec3::new(300.0, 400.0, 0.0), 1);
        assert!(!h.app.work.mesh.edges()[split.0].soft, "Alt unsoftens");
        // Esc drops marked edges.
        h.modifiers = Modifiers::NONE;
        let pos = h.app.to_screen(DVec3::new(600.0, 400.0, 0.0)).unwrap();
        h.button(PointerButton::Primary, pos, true);
        h.key(Key::Escape, Modifiers::NONE);
        h.button(PointerButton::Primary, pos, false);
        assert_eq!(h.app.work.mesh.faces().len(), 3);
    }

    // UNDO-001, UNDO-003, UNDO-005
    #[test]
    fn undo_001_line_segments_are_steps_and_amends_change_them() {
        let mut h = Harness::new();
        h.line();
        h.click_at(DVec3::ZERO);
        h.click_at(DVec3::new(1000.0, 3.0, 0.0));
        let one = h.app.work.mesh.clone();
        h.click_at(DVec3::new(1000.0, 800.0, 0.0));
        assert_eq!(h.app.steps.names(), (Some("Line"), None));
        h.type_text("500");
        h.key(Key::Enter, Modifiers::NONE);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.work.mesh, one, "the amended segment was one step");
        assert_eq!(h.app.line.start, None, "undo ends the line");
        assert_eq!(h.app.steps.names(), (Some("Line"), Some("Line")));
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.work.mesh, Mesh::new());
        assert_eq!(h.app.steps.names().0, None);
        // SEL-009: undo empties the selection.
        h.key(Key::Y, Modifiers::COMMAND);
        h.key(Key::A, Modifiers::COMMAND);
        assert_eq!(h.app.selection.len(), 1);
        h.key(Key::Z, Modifiers::COMMAND);
        assert!(h.app.selection.is_empty());
    }

    // SEL-004, SEL-006
    #[test]
    fn sel_006_lasso_click_selects_and_esc_cancels_a_box() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        h.key(Key::Space, Modifiers::SHIFT);
        h.clicks(DVec3::new(500.0, 400.0, 0.0), 1);
        assert_eq!(h.sorted_selection(), [FACE]);
        h.key(Key::Space, Modifiers::NONE);
        let (a, b) = (h.app.to_screen(DVec3::new(-100.0, -100.0, 0.0)).unwrap(), h.app.to_screen(DVec3::new(500.0, 900.0, 0.0)).unwrap());
        h.button(PointerButton::Primary, a, true);
        h.frame(vec![Event::PointerMoved(a.lerp(b, 0.5))]);
        h.key(Key::Escape, Modifiers::NONE);
        h.frame(vec![Event::PointerMoved(b)]);
        h.button(PointerButton::Primary, b, false);
        assert_eq!(h.sorted_selection(), [FACE], "Esc dropped the box");
    }

    // ERASE-002
    #[test]
    fn erase_002_a_fast_drag_marks_every_edge_it_crosses() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[300.0, 600.0]);
        h.key(Key::E, Modifiers::NONE);
        h.path(&[(100.0, 400.0), (900.0, 400.0)]);
        assert_eq!(h.app.work.mesh.faces().len(), 1);
    }

    // SHAPE-001
    #[test]
    fn shape_001_keys_buttons_hints_and_labels() {
        let mut h = Harness::new();
        for (key, shape, label) in
            [(Key::R, Shape::Rectangle, "Dimensions"), (Key::C, Shape::Circle, "Sides"), (Key::A, Shape::TwoPointArc, "Length")]
        {
            h.key(key, Modifiers::NONE);
            assert_eq!(h.app.tool, Tool::Shape(shape));
            assert_eq!(h.app.measurement().0, label);
        }
        for shape in [Shape::Rectangle, Shape::RotatedRectangle, Shape::Circle, Shape::Polygon, Shape::Arc, Shape::TwoPointArc] {
            assert_eq!(find(shape.name()).3, Some(Action::Tool(Tool::Shape(shape))));
            assert!(DRAW_MENU.contains(&shape.name()));
        }
        h.key(Key::R, Modifiers::NONE);
        assert!(h.app.hint().starts_with("Select first corner."));
        h.app.camera.set_view(StandardView::Top);
        h.click_at(DVec3::ZERO);
        assert!(h.app.hint().starts_with("Select opposite corner or enter value."));
    }

    // SHAPE-003, SHAPE-010, MEAS-001, UNDO-001
    #[test]
    fn shape_003_typed_size_from_the_centre_is_one_undo_step() {
        let mut h = Harness::new();
        h.app.camera.set_view(StandardView::Top);
        h.key(Key::R, Modifiers::NONE);
        h.click_at(DVec3::ZERO);
        h.modifiers = Modifiers::ALT;
        h.hover(DVec3::new(700.0, 300.0, 0.0));
        h.type_text("2000,1000");
        assert_eq!(h.app.measurement(), ("Dimensions", "2000,1000".to_owned()));
        h.key(Key::Enter, Modifiers::ALT);
        h.modifiers = Modifiers::NONE;
        let (lo, hi) = h.app.work.mesh.bounds().unwrap();
        assert!(lo.distance(DVec3::new(-1000.0, -500.0, 0.0)) < 1e-6 && hi.distance(DVec3::new(1000.0, 500.0, 0.0)) < 1e-6, "{lo} {hi}");
        assert_eq!(h.app.work.mesh.faces().len(), 1);
        h.type_text("500,500");
        h.key(Key::Enter, Modifiers::NONE);
        assert_eq!(h.app.steps.names(), (Some("Rectangle"), None));
        assert!(h.app.work.mesh.bounds().unwrap().1.distance(DVec3::new(250.0, 250.0, 0.0)) < 1e-6);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.work.mesh, Mesh::new(), "the amended rectangle was one step");
    }

    // SHAPE-002, SHAPE-009
    #[test]
    fn shape_009_shapes_drawn_on_faces_split_them_in_their_plane() {
        let mut h = Harness::new();
        h.app.camera.set_view(StandardView::Top);
        h.key(Key::R, Modifiers::NONE);
        h.click_at(DVec3::new(-1000.0, -1000.0, 0.0));
        h.click_at(DVec3::new(1000.0, 1000.0, 0.0));
        assert_eq!(h.app.work.mesh.faces().len(), 1);
        h.key(Key::C, Modifiers::NONE);
        h.click_at(DVec3::new(30.0, 40.0, 0.0));
        h.click_at(DVec3::new(530.0, 40.0, 0.0));
        assert_eq!(h.app.work.mesh.faces().len(), 2);
        assert!(h.app.work.mesh.faces().iter().any(|f| f.holes.len() == 1 && f.holes[0].len() == 24));
        assert_eq!(h.app.steps.names().0, Some("Circle"));
        // A circle started on an upright face lies in its plane.
        let mut h = Harness::front();
        let wall = [(-1000.0, -1000.0), (1000.0, -1000.0), (1000.0, 1000.0), (-1000.0, 1000.0), (-1000.0, -1000.0)];
        h.app.work.mesh.add_polyline(&wall.map(|(x, z)| DVec3::new(x, 0.0, z)), None);
        h.app.mesh_changed();
        h.key(Key::C, Modifiers::NONE);
        h.click_at(DVec3::new(30.0, 0.0, 40.0));
        h.click_at(DVec3::new(330.0, 0.0, 40.0));
        let curve = &h.app.work.mesh.curves()[0];
        assert!(curve.normal.cross(DVec3::Y).length() < 1e-9, "{curve:?}");
        assert!(h.app.work.mesh.vertices().iter().all(|v| v.pos.y.abs() < 1e-6));
        assert_eq!(h.app.work.mesh.faces().len(), 2);
    }

    // SHAPE-006, INF-011
    #[test]
    fn shape_006_arrows_lock_the_chord_of_a_two_point_arc() {
        let mut h = Harness::new();
        h.app.camera.set_view(StandardView::Top);
        h.key(Key::A, Modifiers::NONE);
        h.click_at(DVec3::ZERO);
        h.key(Key::ArrowLeft, Modifiers::NONE);
        h.hover(DVec3::new(700.0, 900.0, 0.0));
        let inf = h.app.inference.clone().unwrap();
        assert!(inf.locked && inf.kind == Kind::Axis(1));
        h.key(Key::Escape, Modifiers::NONE);
        assert!(h.app.shape.clicks().is_empty(), "SHAPE-011");
    }

    // SHAPE-002, SHAPE-006
    #[test]
    fn shape_002_an_inferred_line_leaving_the_plane_gives_way_to_the_cursor() {
        let mut h = Harness::new();
        h.key(Key::A, Modifiers::NONE);
        h.click_at(DVec3::new(-1500.0, 0.0, 0.0));
        h.click_at(DVec3::new(-500.0, 0.0, 0.0));
        // The blue axis through the end is inferred here; the bulge stays on the ground.
        h.hover(DVec3::new(-1000.0, 400.0, 0.0));
        assert_eq!(h.app.inference.as_ref().unwrap().kind, Kind::Axis(2));
        h.click_at(DVec3::new(-1000.0, 400.0, 0.0));
        let c = &h.app.work.mesh.curves()[0];
        assert!(c.normal.cross(DVec3::Z).length() < 1e-9 && (c.sweep - 4.0 * (400.0f64 / 500.0).atan()).abs() < 1e-3, "{c:?}");
        assert!(h.app.work.mesh.vertices().iter().all(|v| v.pos.z.abs() < 1e-6));
    }

    /// A 1000 × 800 mm rectangle at the origin and a 1000 mm high box beside it, seen from the iso view.
    fn pushpull_scene(h: &mut Harness) -> Mesh {
        for x in [0.0, 2000.0] {
            let p = [(0.0, 0.0), (1000.0, 0.0), (1000.0, 800.0), (0.0, 800.0), (0.0, 0.0)];
            h.app.work.mesh.add_polyline(&p.map(|(a, b)| DVec3::new(x + a, b, 0.0)), None);
        }
        assert!(h.app.work.mesh.push_pull(sketchy_core::mesh::FaceId(1), 1000.0, false));
        h.app.mesh_changed();
        h.app.run(Action::ZoomExtents);
        h.frame(vec![]);
        h.key(Key::P, Modifiers::NONE);
        h.app.work.mesh.clone()
    }

    fn has_vertex(h: &Harness, p: DVec3) -> bool {
        h.app.work.mesh.vertices().iter().any(|v| v.pos.distance(p) < 1e-6)
    }

    // PUSH-001
    #[test]
    fn push_001_p_key_button_menu_hint_and_label() {
        let mut h = Harness::new();
        h.key(Key::P, Modifiers::NONE);
        assert_eq!(h.app.tool, Tool::PushPull);
        assert_eq!(find("Push/Pull").3, Some(Action::Tool(Tool::PushPull)));
        assert!(TOOLS_MENU.contains(&"Push/Pull"));
        if !cfg!(target_os = "macos") {
            assert_eq!(h.app.hint(), "Select a face to push or pull. Ctrl = copy face.");
        }
        assert_eq!(h.app.measurement(), ("Distance", "0 mm".to_owned()));
    }

    // PUSH-002, PUSH-003, PUSH-008, PUSH-010, UNDO-001
    #[test]
    fn push_002_click_move_click_pulls_level_with_an_inferred_corner() {
        let mut h = Harness::new();
        let before = pushpull_scene(&mut h);
        h.click_at(DVec3::new(500.0, 400.0, 0.0));
        assert!(h.app.hint().starts_with("Move to push or pull"));
        h.key(Key::Escape, Modifiers::NONE);
        assert_eq!(h.app.work.mesh, before, "PUSH-010");
        h.click_at(DVec3::new(500.0, 400.0, 0.0));
        // On the box's front face, level with the point under the cursor.
        h.hover(DVec3::new(2500.0, 0.0, 600.0));
        assert_eq!(h.app.inference.as_ref().unwrap().kind, Kind::OnFace);
        assert!(h.app.measurement().1.ends_with("600 mm"), "{:?}", h.app.measurement());
        h.hover(DVec3::new(2000.0, 0.0, 1000.0));
        assert_eq!(h.app.inference.as_ref().unwrap().kind, Kind::Endpoint);
        assert_eq!(h.app.measurement(), ("Distance", "1000 mm".to_owned()));
        assert_eq!(h.app.work.mesh, before, "the preview leaves the model alone");
        h.click_at(DVec3::new(2000.0, 0.0, 1000.0));
        assert!(has_vertex(&h, DVec3::new(0.0, 0.0, 1000.0)) && h.app.work.mesh.faces().len() == 12);
        h.type_text("1500");
        h.key(Key::Enter, Modifiers::NONE);
        assert!(has_vertex(&h, DVec3::new(0.0, 0.0, 1500.0)) && !has_vertex(&h, DVec3::new(0.0, 0.0, 1000.0)));
        assert_eq!(h.app.steps.names(), (Some("Push/Pull"), None));
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.work.mesh, before, "the amended push was one step");
    }

    // PUSH-002, PUSH-006
    #[test]
    fn push_006_ctrl_toggles_copying() {
        let mut h = Harness::new();
        let before = pushpull_scene(&mut h);
        h.modifiers = Modifiers::CTRL;
        h.frame(vec![]);
        h.modifiers = Modifiers::NONE;
        h.frame(vec![]);
        assert!(h.app.push.copy, "a tap turns copying on");
        // Dragged up from the box's top, released level with nothing in particular.
        let (from, to) = (h.app.to_screen(DVec3::new(2500.0, 400.0, 1000.0)).unwrap(), h.app.to_screen(DVec3::new(2500.0, 400.0, 1400.0)).unwrap());
        h.drag(PointerButton::Primary, from, to);
        assert_eq!(h.app.work.mesh.faces().len(), before.faces().len() + 5, "the top stays, with a new top and four sides");
        assert!((h.app.work.mesh.bounds().unwrap().1.z - 1400.0).abs() < 1.0);
        h.modifiers = Modifiers::CTRL;
        h.frame(vec![]);
        h.modifiers = Modifiers::NONE;
        h.frame(vec![]);
        assert!(!h.app.push.copy, "another tap turns it off");
    }

    // PUSH-009
    #[test]
    fn push_009_double_click_repeats_the_last_distance() {
        let mut h = Harness::new();
        pushpull_scene(&mut h);
        h.click_at(DVec3::new(2500.0, 400.0, 1000.0));
        h.type_text("300");
        h.key(Key::Enter, Modifiers::NONE);
        assert_eq!(h.app.work.mesh.bounds().unwrap().1.z, 1300.0);
        h.clicks(DVec3::new(500.0, 400.0, 0.0), 2);
        assert!(has_vertex(&h, DVec3::new(0.0, 0.0, 300.0)), "the rectangle is pulled 300 mm too");
        assert_eq!(h.app.work.mesh.faces().len(), 12);
        h.key(Key::Z, Modifiers::COMMAND);
        assert!(!has_vertex(&h, DVec3::new(0.0, 0.0, 300.0)) && h.app.work.mesh.bounds().unwrap().1.z == 1300.0, "one step");
    }

    // OFFS-001
    #[test]
    fn offs_001_f_key_button_menu_hint_and_label() {
        let mut h = Harness::new();
        h.key(Key::F, Modifiers::NONE);
        assert_eq!(h.app.tool, Tool::Offset);
        assert_eq!(find("Offset").3, Some(Action::Tool(Tool::Offset)));
        assert!(TOOLS_MENU.contains(&"Offset"));
        assert_eq!(h.app.hint(), "Select a face to offset.");
        assert_eq!(h.app.measurement(), ("Distance", "0 mm".to_owned()));
    }

    // OFFS-002, OFFS-003, UNDO-001
    #[test]
    fn offs_002_press_move_click_offsets_inward_as_one_undo_step() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        let before = h.app.work.mesh.clone();
        h.key(Key::F, Modifiers::NONE);
        // Press near the bottom edge, move the cursor in, and the preview shows without changing the model.
        let (from, to) = (
            h.app.to_screen(DVec3::new(500.0, 100.0, 0.0)).unwrap(),
            h.app.to_screen(DVec3::new(450.0, 300.0, 0.0)).unwrap(),
        );
        h.button(PointerButton::Primary, from, true);
        h.frame(vec![Event::PointerMoved(to)]);
        assert_eq!(h.app.work.mesh, before, "the preview leaves the model alone");
        assert!(!h.app.offset.preview(&h.app.work.mesh).is_empty());
        assert!(h.app.measurement().1.contains("-300"), "{}", h.app.measurement().1);
        // The release commits.
        h.button(PointerButton::Primary, to, false);
        assert_eq!(h.app.steps.names(), (Some("Offset"), None));
        assert_eq!(h.app.work.mesh.faces().len(), 2, "an inner face and a ring");
        let inner = (0..h.app.work.mesh.faces().len())
            .map(FaceId)
            .find(|&f| (area(&h.app.work.mesh, f) - 80_000.0).abs() < 1.0)
            .expect("the inner face");
        let face = &h.app.work.mesh.faces()[inner.0];
        let pos = |e: &sketchy_core::mesh::HalfEdge| h.app.work.mesh.pos(e.from);
        let lo = face.outer.iter().map(pos).fold(DVec3::splat(f64::MAX), |a, p| a.min(p));
        let hi = face.outer.iter().map(pos).fold(DVec3::splat(f64::MIN), |a, p| a.max(p));
        // The cursor's point carries a sub-millimetre float error from the screen round-trip.
        let close = |a: DVec3, b: DVec3| (a - b).length() < 0.01;
        assert!(close(lo, DVec3::new(300.0, 300.0, 0.0)) && close(hi, DVec3::new(700.0, 500.0, 0.0)), "offset 300 in from the 1000 x 800 face: {:?} {:?}", lo, hi);
        // One undo step removes it.
        h.app.undo(false);
        assert_eq!(h.app.work.mesh, before, "one step");
    }

    // OFFS-005
    #[test]
    fn offs_005_a_typed_distance_offsets_at_once() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        let before = h.app.work.mesh.clone();
        h.key(Key::F, Modifiers::NONE);
        h.click_at(DVec3::new(500.0, 400.0, 0.0));
        h.type_text("200");
        h.key(Key::Enter, Modifiers::NONE);
        assert_eq!(h.app.steps.names(), (Some("Offset"), None));
        // Positive is outward: a face with a hole around the original.
        assert_eq!(h.app.work.mesh.faces().len(), 2);
        assert!(h.app.work.mesh.faces().iter().any(|f| !f.holes.is_empty()));
        h.app.undo(false);
        assert_eq!(h.app.work.mesh, before);
    }

    // OFFS-004
    #[test]
    fn offs_004_a_refused_offset_shows_the_message() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        let before = h.app.work.mesh.clone();
        h.key(Key::F, Modifiers::NONE);
        // Press near the top edge and drag the cursor onto the edge's line: the distance is within the tolerance.
        let (from, to) = (
            h.app.to_screen(DVec3::new(500.0, 700.0, 0.0)).unwrap(),
            h.app.to_screen(DVec3::new(500.0, 800.0, 0.0)).unwrap(),
        );
        h.button(PointerButton::Primary, from, true);
        h.frame(vec![Event::PointerMoved(to)]);
        h.button(PointerButton::Primary, to, false);
        assert_eq!(h.app.hint(), "Nothing to offset");
        assert_eq!(h.app.work.mesh, before);
        h.key(Key::Escape, Modifiers::NONE);
        assert_eq!(h.app.hint(), "Select a face to offset.");
    }

    fn near(h: &Harness, p: DVec3) -> bool {
        h.app.work.mesh.vertices().iter().any(|v| v.pos.distance(p) < 1e-6)
    }

    fn area(m: &Mesh, f: FaceId) -> f64 {
        m.triangles(f)
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|v| m.pos(v));
                (b - a).cross(c - a).length() / 2.0
            })
            .sum()
    }

    /// Taps the copy modifier: pressed and released alone.
    fn tap_copy(h: &mut Harness) {
        // As egui-winit does, the modifier key itself arrives as a key event.
        let (key, mods) = if cfg!(target_os = "macos") { (Key::AltLeft, Modifiers::ALT) } else { (Key::ControlLeft, Modifiers::CTRL) };
        let event = |pressed, modifiers| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
        h.modifiers = mods;
        h.frame(vec![event(true, mods)]);
        h.modifiers = Modifiers::NONE;
        h.frame(vec![event(false, Modifiers::NONE)]);
    }

    // XFORM-001
    #[test]
    fn xform_001_keys_buttons_hints_and_labels() {
        let mut h = Harness::new();
        for (key, tool, name, label, value) in [
            (Key::M, Tool::Move, "Move", "Distance", "0 mm"),
            (Key::Q, Tool::Rotate, "Rotate", "Angle", "0.0"),
            (Key::S, Tool::Scale, "Scale", "Scale", "1.00"),
        ] {
            h.key(key, Modifiers::NONE);
            assert_eq!(h.app.tool, tool);
            assert_eq!(find(name).3, Some(Action::Tool(tool)));
            assert!(TOOLS_MENU.contains(&name));
            assert_eq!(h.app.measurement(), (label, value.to_owned()));
        }
        if !cfg!(target_os = "macos") {
            h.key(Key::M, Modifiers::NONE);
            assert_eq!(h.app.hint(), "Select objects to move, then pick two points. Ctrl = toggle Copy, Alt = toggle Auto-fold, hold Shift = Lock inference.");
        }
    }

    // XFORM-002, XFORM-004, XFORM-005, XFORM-012, UNDO-001
    #[test]
    fn xform_004_moving_an_edge_or_vertex_stretches_the_face() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        let before = h.app.work.mesh.clone();
        h.key(Key::M, Modifiers::NONE);
        // The right edge, picked at its midpoint, moved along the red axis.
        h.click_at(DVec3::new(1000.0, 400.0, 0.0));
        assert!(h.app.hint().starts_with("Pick destination"));
        h.hover(DVec3::new(1500.0, 400.0, 0.0));
        assert!(h.app.mover.pending().is_some() && h.app.work.mesh == before, "a preview only");
        h.key(Key::Escape, Modifiers::NONE);
        assert_eq!(h.app.work.mesh, before, "XFORM-012");
        h.click_at(DVec3::new(1000.0, 400.0, 0.0));
        h.click_at(DVec3::new(1500.0, 400.0, 0.0));
        assert_eq!(h.app.work.mesh.faces().len(), 1);
        assert!((h.app.work.mesh.bounds().unwrap().1.x - 1500.0).abs() < 0.01, "a cursor position is only so exact");
        h.type_text("300");
        h.key(Key::Enter, Modifiers::NONE);
        assert!((h.app.work.mesh.bounds().unwrap().1.x - 1300.0).abs() < 1e-6, "the typed distance redoes the move");
        assert_eq!(h.app.steps.names(), (Some("Move"), None));
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.work.mesh, before, "one step");
        // A corner, picked at its endpoint, moved 200 mm along the green axis by a typed distance.
        h.click_at(DVec3::new(1000.0, 800.0, 0.0));
        h.hover(DVec3::new(1000.0, 1000.0, 0.0));
        h.type_text("200");
        h.key(Key::Enter, Modifiers::NONE);
        assert!(near(&h, DVec3::new(1000.0, 1000.0, 0.0)) && near(&h, DVec3::new(1000.0, 0.0, 0.0)));
        assert_eq!(h.app.work.mesh.faces().len(), 1);
    }

    // XFORM-003
    #[test]
    fn xform_003_a_bending_move_is_refused_until_auto_fold() {
        let mut h = Harness::new();
        pushpull_scene(&mut h);
        let before = h.app.work.mesh.clone();
        h.key(Key::M, Modifiers::NONE);
        h.click_at(DVec3::new(3000.0, 800.0, 1000.0));
        h.key(Key::ArrowUp, Modifiers::NONE);
        h.hover(DVec3::new(3000.0, 800.0, 1300.0));
        h.type_text("300");
        h.key(Key::Enter, Modifiers::NONE);
        assert_eq!(h.app.work.mesh, before);
        assert_eq!(h.app.hint(), BENT);
        assert!(h.app.mover.from().is_some(), "the move goes on");
        h.modifiers = if cfg!(target_os = "macos") { Modifiers::MAC_CMD } else { Modifiers::ALT };
        h.frame(vec![]);
        h.modifiers = Modifiers::NONE;
        h.frame(vec![]);
        assert!(h.app.mover.fold, "a tap turns auto-fold on");
        h.type_text("300");
        h.key(Key::Enter, Modifiers::NONE);
        assert!(near(&h, DVec3::new(3000.0, 800.0, 1300.0)));
        assert_eq!(h.app.work.mesh.faces().len(), before.faces().len() + 1, "the top folds in two");
        assert_ne!(h.app.hint(), BENT);
    }

    // XFORM-006, PUSH-006
    #[test]
    fn xform_006_a_ctrl_tap_toggles_copy_and_ctrl_z_does_not() {
        let mut t = Tap::default();
        assert!(!t.update(true, false) && t.update(false, false), "pressed and released alone");
        assert!(!t.update(true, false) && !t.update(true, true) && !t.update(false, false), "with a key between");
        assert!(!t.update(true, true) && !t.update(false, false), "with a key in the same frame");
        let mut h = Harness::new();
        pushpull_scene(&mut h);
        for (key, copy) in [(Key::P, (|a: &App| a.push.copy) as fn(&App) -> bool), (Key::M, |a| a.mover.copy), (Key::Q, |a| a.rotate.copy)] {
            h.key(key, Modifiers::NONE);
            tap_copy(&mut h);
            assert!(copy(&h.app), "{key:?}: a tap turns copying on");
            let ctrl = if cfg!(target_os = "macos") { Modifiers::ALT } else { Modifiers::CTRL };
            h.modifiers = ctrl;
            h.frame(vec![]);
            h.key(Key::Z, ctrl | Modifiers::COMMAND);
            h.modifiers = Modifiers::NONE;
            h.frame(vec![]);
            assert!(copy(&h.app), "{key:?}: Ctrl+Z leaves copying alone");
            tap_copy(&mut h);
            assert!(!copy(&h.app), "{key:?}: another tap turns it off");
        }
    }

    // XFORM-006, XFORM-007, UNDO-001
    #[test]
    fn xform_007_a_copy_then_5x_and_slash_5() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        let before = h.app.work.mesh.clone();
        h.key(Key::M, Modifiers::NONE);
        h.key(Key::A, Modifiers::COMMAND);
        tap_copy(&mut h);
        h.click_at(DVec3::ZERO);
        h.hover(DVec3::new(1500.0, 0.0, 0.0));
        h.type_text("1500");
        h.key(Key::Enter, Modifiers::NONE);
        assert_eq!(h.app.work.mesh.faces().len(), 2, "the copy leaves the original");
        h.type_text("5x");
        h.key(Key::Enter, Modifiers::NONE);
        assert_eq!(h.app.work.mesh.faces().len(), 6);
        assert!(near(&h, DVec3::new(7500.0, 0.0, 0.0)));
        h.type_text("/5");
        h.key(Key::Enter, Modifiers::NONE);
        assert!([300.0, 600.0, 900.0, 1200.0, 1500.0].iter().all(|&x| near(&h, DVec3::new(x, 0.0, 0.0))) && !near(&h, DVec3::new(7500.0, 0.0, 0.0)));
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.work.mesh, before, "the copy and its arrays are one step");
        assert!(h.app.mover.copy, "copying stays on");
    }

    // XFORM-008, XFORM-009
    #[test]
    fn xform_009_rotate_by_clicks_typed_angle_and_slope() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        h.key(Key::Q, Modifiers::NONE);
        h.key(Key::ArrowRight, Modifiers::NONE);
        assert_eq!(h.app.rotate.locked, Some(DVec3::X));
        h.key(Key::ArrowRight, Modifiers::NONE);
        assert_eq!(h.app.rotate.locked, None, "the same arrow frees it");
        h.key(Key::A, Modifiers::COMMAND);
        h.click_at(DVec3::ZERO);
        h.click_at(DVec3::new(1000.0, 0.0, 0.0));
        h.hover(DVec3::new(0.0, 1000.0, 0.0));
        assert!(h.app.measurement().1.starts_with("90.0"), "{:?}", h.app.measurement());
        h.type_text("90");
        h.key(Key::Enter, Modifiers::NONE);
        assert!(near(&h, DVec3::new(-800.0, 1000.0, 0.0)), "turned a quarter counter-clockwise");
        h.type_text("3:12");
        h.key(Key::Enter, Modifiers::NONE);
        let a = 3f64.atan2(12.0);
        assert!(near(&h, DVec3::new(1000.0 * a.cos(), 1000.0 * a.sin(), 0.0)));
        assert_eq!(h.app.steps.names(), (Some("Rotate"), None));
    }

    // XFORM-010, XFORM-011
    #[test]
    fn xform_011_scale_from_a_grip_by_a_typed_factor() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        h.key(Key::S, Modifiers::NONE);
        h.click_at(DVec3::new(500.0, 400.0, 0.0));
        assert_eq!(h.app.selection.len(), 1, "a click selects");
        h.click_at(DVec3::new(1000.0, 800.0, 0.0));
        assert!(h.app.hint().starts_with("Move to scale"));
        h.type_text("2");
        h.key(Key::Enter, Modifiers::NONE);
        assert_eq!(h.app.work.mesh.bounds().unwrap(), (DVec3::ZERO, DVec3::new(2000.0, 1600.0, 0.0)), "about the opposite corner");
        h.type_text("1.5m");
        h.key(Key::Enter, Modifiers::NONE);
        assert!((h.app.work.mesh.bounds().unwrap().1.length() - 1500.0).abs() < 1e-6, "the diagonal is 1.5 m");
        assert_eq!(h.app.steps.names(), (Some("Scale"), None));
        // A click on the fixed corner, a factor of zero, changes nothing.
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        let before = h.app.work.mesh.clone();
        h.key(Key::S, Modifiers::NONE);
        h.click_at(DVec3::new(500.0, 400.0, 0.0));
        h.click_at(DVec3::new(1000.0, 800.0, 0.0));
        h.click_at(DVec3::ZERO);
        assert_eq!(h.app.work.mesh, before);
        h.key(Key::Escape, Modifiers::NONE);
        // Ctrl held scales about the centre; Shift held makes an edge grip scale uniformly.
        h.modifiers = if cfg!(target_os = "macos") { Modifiers::ALT } else { Modifiers::CTRL } | Modifiers::SHIFT;
        h.click_at(DVec3::new(1000.0, 400.0, 0.0));
        h.type_text("2");
        h.key(Key::Enter, Modifiers::NONE);
        assert_eq!(h.app.work.mesh.bounds().unwrap(), (DVec3::new(-500.0, -400.0, 0.0), DVec3::new(1500.0, 1200.0, 0.0)));
    }

    /// A 1000 x 800 face on the ground, seen from above, made into a group or a component.
    fn grouped(h: &mut Harness, group: bool) {
        ground_rect(h, &[]);
        h.app.select_all();
        h.app.make(if group { "Group".into() } else { "Component#1".into() }, group);
        h.frame(vec![]);
    }

    /// Taps Ctrl on its own (XFORM-006).
    fn tap_ctrl(h: &mut Harness) {
        h.modifiers = Modifiers::CTRL;
        h.frame(vec![]);
        h.modifiers = Modifiers::NONE;
        h.frame(vec![]);
    }

    // GRP-001, GRP-012
    #[test]
    fn grp_001_g_names_a_component_made_of_the_selection() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        assert_eq!(find("Make Component").3, Some(Action::MakeComponent));
        h.key(Key::G, Modifiers::NONE);
        assert_eq!(h.app.naming, None, "nothing selected, nothing to make");
        h.key(Key::A, Modifiers::COMMAND);
        h.key(Key::G, Modifiers::NONE);
        assert_eq!(h.app.naming.as_deref(), Some("Component#1"));
        h.frame(vec![]);
        h.key(Key::Enter, Modifiers::NONE);
        h.frame(vec![]);
        assert_eq!(h.app.naming, None);
        assert_eq!(h.app.work.instances.len(), 1);
        assert!(h.app.work.mesh.edges().is_empty(), "the selection moved into the component");
        assert_eq!(h.app.selection, Selection::from([Entity::Instance(0)]));
        assert_eq!(h.app.entity_info(), "Component (1 in model)\nDefinition Component#1");
        assert_eq!(h.app.steps.names().0, Some("Make Component"));
        h.key(Key::Z, Modifiers::COMMAND);
        h.key(Key::A, Modifiers::COMMAND);
        h.key(Key::G, Modifiers::NONE);
        assert_eq!(h.app.naming.as_deref(), Some("Component#1"), "the name an undo took away is free again");
        h.frame(vec![]);
        h.key(Key::Escape, Modifiers::NONE);
        assert_eq!((h.app.naming.clone(), h.app.work.instances.len()), (None, 0), "Esc cancels");
    }

    // GRP-003
    #[test]
    fn grp_003_a_line_across_a_group_leaves_it_whole() {
        let mut h = Harness::new();
        grouped(&mut h, true);
        let d = h.app.work.instances[0].def;
        let mesh = h.app.model.defs[d].mesh.clone();
        h.key(Key::L, Modifiers::NONE);
        h.click_at(DVec3::new(-200.0, 400.0, 0.0));
        h.click_at(DVec3::new(1200.0, 300.0, 0.0));
        h.key(Key::Escape, Modifiers::NONE);
        assert_eq!(h.app.work.mesh.edges().len(), 1);
        assert_eq!(h.app.model.defs[d].mesh, mesh);
    }

    // GRP-013
    #[test]
    fn grp_013_an_undo_outside_the_open_group_closes_it() {
        let mut h = Harness::new();
        grouped(&mut h, true);
        h.key(Key::M, Modifiers::NONE);
        tap_ctrl(&mut h);
        h.click_at(DVec3::ZERO);
        h.click_at(DVec3::new(2000.0, 0.0, 0.0));
        h.app.selection = Selection::from([Entity::Instance(0)]);
        h.key(Key::Delete, Modifiers::NONE);
        h.app.enter(0);
        let copy = h.app.work.clone();
        h.key(Key::L, Modifiers::NONE);
        h.click_at(DVec3::new(2500.0, -200.0, 0.0));
        h.click_at(DVec3::new(2500.0, 1000.0, 0.0));
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!((h.app.path.clone(), h.app.work.mesh.faces().len()), (vec![0], copy.mesh.faces().len()), "an edit inside it stays inside");
        h.key(Key::Z, Modifiers::COMMAND);
        assert!(h.app.path.is_empty(), "the erase put the first group back at the open group's index");
        assert_eq!(h.app.work.instances.len(), 2);
    }

    // GRP-002, GRP-012, GRP-013
    #[test]
    fn grp_002_make_group_from_what_a_right_click_selects_and_undo_it() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        let before = h.app.work.mesh.clone();
        let pos = h.app.to_screen(DVec3::new(500.0, 400.0, 0.0)).expect("in view");
        h.button(PointerButton::Secondary, pos, true);
        h.button(PointerButton::Secondary, pos, false);
        assert_eq!(h.app.selection, Selection::from([FACE]), "a right-click selects what is under it");
        h.app.select_all();
        h.app.make("Group".into(), true);
        assert_eq!(h.app.entity_info(), "Group\nName Group");
        assert_eq!(h.app.outline(), [(vec![0], "Group".to_owned())]);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!((&h.app.work.mesh, h.app.work.instances.len()), (&before, 0), "one step");
        h.app.undo(true);
        assert_eq!(h.app.work.instances.len(), 1);
    }

    // GRP-004
    #[test]
    fn grp_004_clicks_and_boxes_pick_whole_instances() {
        let mut h = Harness::new();
        grouped(&mut h, true);
        let one = Selection::from([Entity::Instance(0)]);
        h.key(Key::T, Modifiers::COMMAND);
        h.clicks(DVec3::new(500.0, 1.0, 0.0), 1);
        assert_eq!(h.app.selection, one, "an edge in the group picks the group");
        h.key(Key::T, Modifiers::COMMAND);
        h.path(&[(-100.0, -100.0), (1100.0, 900.0)]);
        assert_eq!(h.app.selection, one, "a window around it");
        h.path(&[(-100.0, -100.0), (500.0, 900.0)]);
        assert!(h.app.selection.is_empty(), "a window around half of it");
        h.path(&[(500.0, 900.0), (-100.0, -100.0)]);
        assert_eq!(h.app.selection, one, "a crossing box over half of it");
        h.key(Key::T, Modifiers::COMMAND);
        h.key(Key::A, Modifiers::COMMAND);
        assert_eq!(h.app.selection, one);
        h.key(Key::Delete, Modifiers::NONE);
        assert!(h.app.work.instances.is_empty());
    }

    // GRP-003, GRP-005
    #[test]
    fn grp_005_double_click_opens_a_group_and_esc_or_a_click_outside_closes_it() {
        let mut h = Harness::new();
        grouped(&mut h, true);
        let d = h.app.work.instances[0].def;
        h.clicks(DVec3::new(500.0, 400.0, 0.0), 2);
        assert_eq!(h.app.path, [0]);
        assert_eq!(h.app.work.mesh.faces().len(), 1, "the group's geometry is being edited");
        h.key(Key::L, Modifiers::NONE);
        h.click_at(DVec3::new(500.0, -200.0, 0.0));
        h.click_at(DVec3::new(500.0, 1000.0, 0.0));
        assert_eq!(h.app.model.defs[d].mesh.faces().len(), 2, "the line split the group's face");
        assert!(h.app.model.defs[ROOT].mesh.edges().is_empty(), "and nothing outside it");
        h.click_at(DVec3::new(2000.0, 2000.0, 0.0));
        h.key(Key::Escape, Modifiers::NONE);
        assert_eq!(h.app.path, [0], "Esc first ends the line under way");
        h.key(Key::Escape, Modifiers::NONE);
        assert!(h.app.path.is_empty());
        h.key(Key::Space, Modifiers::NONE);
        h.clicks(DVec3::new(200.0, 400.0, 0.0), 2);
        assert_eq!(h.app.path, [0]);
        h.clicks(DVec3::new(1500.0, 1200.0, 0.0), 1);
        assert!(h.app.path.is_empty(), "a click outside closes it");
    }

    // GRP-006, GRP-009, SEL-009
    #[test]
    fn grp_006_editing_one_component_changes_all_but_a_copied_group_goes_its_own_way() {
        for group in [false, true] {
            let mut h = Harness::new();
            grouped(&mut h, group);
            h.key(Key::M, Modifiers::NONE);
            tap_ctrl(&mut h);
            h.click_at(DVec3::ZERO);
            h.click_at(DVec3::new(2000.0, 0.0, 0.0));
            assert_eq!(h.app.work.instances.len(), 2);
            assert_eq!(h.app.work.instances[0].def, h.app.work.instances[1].def);
            assert_eq!(h.app.selection, Selection::from([Entity::Instance(1)]), "the copy is selected");
            h.app.enter(1);
            h.key(Key::L, Modifiers::NONE);
            h.click_at(DVec3::new(2500.0, -200.0, 0.0));
            h.click_at(DVec3::new(2500.0, 1000.0, 0.0));
            h.key(Key::Escape, Modifiers::NONE);
            h.key(Key::Escape, Modifiers::NONE);
            let m = &h.app.model;
            let faces: Vec<usize> = m.defs[ROOT].instances.iter().map(|i| m.defs[i.def].mesh.faces().len()).collect();
            assert_eq!(faces, if group { [1, 2] } else { [2, 2] }, "group: {group}");
        }
    }

    // GRP-009, SEL-009, UNDO-002
    #[test]
    fn grp_009_move_and_scale_change_a_selected_instance_and_keep_it_selected() {
        let mut h = Harness::new();
        grouped(&mut h, true);
        let d = h.app.work.instances[0].def;
        let mesh = h.app.model.defs[d].mesh.clone();
        let one = Selection::from([Entity::Instance(0)]);
        h.key(Key::M, Modifiers::NONE);
        h.click_at(DVec3::ZERO);
        h.hover(DVec3::new(800.0, 0.0, 0.0));
        h.type_text("700");
        h.key(Key::Enter, Modifiers::NONE);
        assert!(h.app.work.instances[0].transform.abs_diff_eq(DAffine3::from_translation(DVec3::new(700.0, 0.0, 0.0)), 1e-9));
        assert_eq!(h.app.selection, one);
        h.key(Key::S, Modifiers::NONE);
        h.click_at(DVec3::new(1700.0, 800.0, 0.0));
        h.type_text("2");
        h.key(Key::Enter, Modifiers::NONE);
        let scaled = DAffine3::from_translation(DVec3::new(700.0, 0.0, 0.0)) * DAffine3::from_scale(DVec3::splat(2.0));
        assert!(h.app.work.instances[0].transform.abs_diff_eq(scaled, 1e-9), "{:?}", h.app.work.instances[0].transform);
        assert_eq!(h.app.model.defs[d].mesh, mesh, "the mesh is untouched");
        assert_eq!(h.app.selection, one);
        h.key(Key::Z, Modifiers::COMMAND);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.work.instances[0].transform, DAffine3::IDENTITY);
    }

    // SEL-009
    #[test]
    fn sel_009_a_transform_keeps_the_selection_where_it_went() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        h.key(Key::A, Modifiers::COMMAND);
        h.key(Key::M, Modifiers::NONE);
        h.click_at(DVec3::ZERO);
        h.hover(DVec3::new(500.0, 0.0, 0.0));
        h.type_text("2000");
        h.key(Key::Enter, Modifiers::NONE);
        let m = &h.app.work.mesh;
        assert_eq!(h.app.selection.len(), 5);
        assert!(h.app.selection.iter().all(|e| match *e {
            Entity::Edge(x) => m.edges()[x.0].ends.iter().all(|&v| m.pos(v).x >= 2000.0),
            _ => true,
        }));
    }

    // GRP-007, GRP-008
    #[test]
    fn grp_008_make_unique_and_explode_the_selected_instances() {
        let mut h = Harness::new();
        grouped(&mut h, false);
        let up = DAffine3::from_translation(DVec3::new(0.0, 0.0, 1000.0));
        h.app.work.transform(&Items { instances: vec![0], ..Default::default() }, &[up], true, false).unwrap();
        h.app.mesh_changed();
        h.app.selection = Selection::from([Entity::Instance(1)]);
        h.app.make_unique();
        assert_eq!(h.app.steps.names().0, Some("Make Unique"));
        assert_ne!(h.app.work.instances[0].def, h.app.work.instances[1].def);
        h.app.selection = Selection::from([Entity::Instance(0), Entity::Instance(1)]);
        h.app.explode();
        assert!(h.app.work.instances.is_empty());
        assert_eq!(h.app.work.mesh.faces().len(), 2);
    }

    // GRP-010
    #[test]
    fn grp_010_tools_snap_to_points_in_groups() {
        let mut h = Harness::new();
        grouped(&mut h, true);
        h.app.work.instances[0].transform = DAffine3::from_translation(DVec3::new(3000.0, 0.0, 0.0));
        h.app.mesh_changed();
        h.key(Key::L, Modifiers::NONE);
        h.hover(DVec3::new(3003.0, 2.0, 0.0));
        let inf = h.app.inference.clone().expect("inferred");
        assert_eq!((inf.kind, inf.point), (Kind::Endpoint, DVec3::new(3000.0, 0.0, 0.0)));
    }

    // GRP-011
    #[test]
    fn grp_011_the_outliner_shows_nesting_and_selects() {
        let mut h = Harness::new();
        grouped(&mut h, false);
        h.app.make("Group".into(), true);
        assert_eq!(h.app.outline(), [(vec![0], "Group".to_owned()), (vec![0, 0], "<Component#1>".to_owned())]);
        h.app.outliner_select(&[0, 0]);
        assert_eq!((h.app.path.clone(), h.app.selection.clone()), (vec![0], Selection::from([Entity::Instance(0)])));
        h.app.outliner_select(&[0]);
        assert_eq!((h.app.path.clone(), h.app.selection.clone()), (vec![], Selection::from([Entity::Instance(0)])));
    }

    // GRP-011, GRP-005
    #[test]
    fn grp_011_double_click_opens_the_row_for_editing() {
        let mut h = Harness::new();
        grouped(&mut h, false);
        h.app.make("Group".into(), true);
        h.app.outliner_enter(&[0, 0]);
        assert_eq!(h.app.path, [0, 0], "double-clicking the nested row opens both contexts");
        assert_eq!(h.app.work.mesh.faces().len(), 1, "the edit context is the component, ready to edit");
    }

    /// The model in the file at `path`, without the view saved with it (SCN-009).
    fn read(path: &std::path::Path) -> Result<Model, String> {
        sketchy_core::file::read(path).map(|mut m| {
            m.camera = None;
            m
        })
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sketchy-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Runs frames until the file being read or written is taken in.
    fn settle(h: &mut Harness) {
        while h.app.job.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(1));
            h.frame(vec![]);
        }
    }

    // FILE-001, FILE-002, FILE-005, FILE-007
    #[test]
    fn file_001_file_002_save_new_open_and_save_as() {
        let dir = temp_dir("commands");
        let mut h = Harness::new();
        assert_eq!(h.app.title(), "Untitled - sketchy");
        ground_rect(&mut h, &[500.0]);
        assert_eq!(h.app.title(), "Untitled* - sketchy");
        let drawn = h.app.model.clone();
        // Save on a document never saved is Save As, which adds the extension.
        h.app.picked = Some(dir.join("house"));
        h.key(Key::S, Modifiers::COMMAND);
        settle(&mut h);
        let path = dir.join("house.sketchy");
        assert_eq!(h.app.file.as_deref(), Some(path.as_path()));
        assert_eq!(h.app.title(), "house.sketchy - sketchy");
        assert!(h.app.saved_label.starts_with("Saved "), "{}", h.app.saved_label);
        assert_eq!(read(&path).unwrap(), drawn);

        h.key(Key::N, Modifiers::COMMAND);
        assert_eq!((h.app.title(), &h.app.model), ("Untitled - sketchy".to_owned(), &Model::default()));

        h.app.picked = Some(path.clone());
        h.key(Key::O, Modifiers::COMMAND);
        assert_eq!(h.app.title(), "house.sketchy - sketchy", "the name shows at once");
        settle(&mut h);
        assert_eq!(h.app.model, drawn);
        assert!(!h.app.modified() && h.app.steps.names() == (None, None), "opened unchanged, nothing to undo");

        h.app.picked = Some(dir.join("copy.sketchy"));
        h.key(Key::S, Modifiers::COMMAND | Modifiers::SHIFT);
        settle(&mut h);
        assert_eq!(h.app.title(), "copy.sketchy - sketchy");
        assert_eq!(read(&dir.join("copy.sketchy")).unwrap(), drawn);

        // A cancelled dialog changes nothing.
        h.key(Key::O, Modifiers::COMMAND);
        h.key(Key::S, Modifiers::COMMAND | Modifiers::SHIFT);
        assert!(h.app.job.is_none() && h.app.ask.is_none());
        assert_eq!(h.app.title(), "copy.sketchy - sketchy");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A glTF binary with one node, `wall`, holding a 4 m by 3 m wall of two triangles.
    fn wall_glb() -> Vec<u8> {
        let mut bin: Vec<u8> = [0.0f32, 0.0, 0.0, 4.0, 0.0, 0.0, 4.0, 3.0, 0.0, 0.0, 3.0, 0.0].iter().flat_map(|x| x.to_le_bytes()).collect();
        bin.extend([0u16, 1, 2, 0, 2, 3].iter().flat_map(|x| x.to_le_bytes()));
        let mut json = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"name":"wall","mesh":0}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[0,0,0],"max":[4,3,0]}},{{"bufferView":1,"componentType":5123,"count":6,"type":"SCALAR"}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":48}},{{"buffer":0,"byteOffset":48,"byteLength":12}}],"buffers":[{{"byteLength":{}}}]}}"#,
            bin.len()
        )
        .into_bytes();
        json.resize(json.len().next_multiple_of(4), b' ');
        let total = (12 + 8 + json.len() + 8 + bin.len()) as u32;
        [b"glTF".as_slice(), &2u32.to_le_bytes(), &total.to_le_bytes(), &(json.len() as u32).to_le_bytes(), b"JSON", &json, &(bin.len() as u32).to_le_bytes(), b"BIN\0", &bin].concat()
    }

    // GLTF-001, GLTF-005, GLTF-006
    #[test]
    fn gltf_001_gltf_005_gltf_006_import_adds_groups_as_one_undo_step() {
        let dir = temp_dir("import");
        let path = dir.join("walls.glb");
        std::fs::write(&path, wall_glb()).unwrap();
        let mut h = Harness::new();
        // A cancelled dialog changes nothing.
        h.app.import();
        assert!(h.app.job.is_none() && !h.app.modified());

        h.app.picked = Some(path.clone());
        h.app.import();
        assert!(matches!(h.app.job, Some(Job::Import { .. })), "read on another thread");
        settle(&mut h);
        let root = &h.app.model.defs[ROOT];
        assert_eq!(root.instances.len(), 1);
        let def = &h.app.model.defs[root.instances[0].def];
        assert!(def.group && def.name == "wall" && root.instances[0].transform == glam::DAffine3::IDENTITY);
        assert_eq!((def.mesh.faces().len(), def.mesh.bounds().unwrap().1), (1, DVec3::new(4000.0, 0.0, 3000.0)));
        assert!(h.app.modified() && h.app.saved_label == "Imported 1 group", "{}", h.app.saved_label);
        assert_eq!(h.app.steps.names(), (Some("Import"), None));
        assert_eq!(h.app.model.placements().len(), 2);

        // One undo step removes the groups, and redo brings them back.
        h.app.undo(false);
        assert!(h.app.model.defs[ROOT].instances.is_empty());
        h.app.undo(true);
        assert_eq!(h.app.model.defs[ROOT].instances.len(), 1);

        // A file that cannot import changes nothing and says why.
        let before = h.app.model.clone();
        std::fs::write(&path, b"not a model").unwrap();
        h.app.picked = Some(path.clone());
        h.app.import();
        settle(&mut h);
        assert_eq!(h.app.ask, Some(Ask::Failed("Could not import \"walls.glb\": not a glTF binary".into())));
        assert_eq!((h.app.model.clone(), h.app.steps.names()), (before, (Some("Import"), None)));
        let _ = std::fs::remove_dir_all(dir);
    }

    // GLTF-001, GLTF-006
    #[test]
    fn gltf_001_gltf_006_an_import_lands_at_the_top_level_whatever_is_open() {
        let dir = temp_dir("import-open");
        let path = dir.join("walls.glb");
        std::fs::write(&path, wall_glb()).unwrap();
        let mut h = Harness::new();
        h.app.picked = Some(path.clone());
        h.app.import();
        settle(&mut h);
        h.app.enter(0);
        assert_eq!(h.app.path, [0]);
        h.app.picked = Some(path);
        h.app.import();
        settle(&mut h);
        assert_eq!(h.app.model.defs[ROOT].instances.len(), 2, "both at the top level");
        assert_eq!(h.app.model.defs[h.app.model.defs[ROOT].instances[0].def].instances.len(), 0, "none inside the open group");
        assert_eq!(h.app.path, [0], "the group stays open");
        // Undoing the import closes contexts back to the definition it changed.
        h.app.undo(false);
        assert!(h.app.path.is_empty());
        assert_eq!(h.app.model.defs[ROOT].instances.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A DXF drawing in millimetres: one LINE from (0, 0) to (1000, 0) on layer WALLS.
    fn walls_dxf() -> &'static str {
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1024\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nWALLS\n10\n0.0\n20\n0.0\n11\n1000.0\n21\n0.0\n0\nENDSEC\n0\nEOF\n"
    }

    /// A unitless DXF drawing: one LINE on WALLS and one skipped TEXT on LABELS.
    fn unitless_dxf() -> &'static str {
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1024\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nWALLS\n10\n0.0\n20\n0.0\n11\n1000.0\n21\n0.0\n0\nTEXT\n8\nLABELS\n100\nAcDbText\n10\n0.0\n20\n0.0\n40\n100.0\n1\nNOT TO SCALE\n0\nENDSEC\n0\nEOF\n"
    }

    /// A DXF in millimetres: four LINEs on layer CUT closing a 1000 x 800 rectangle.
    fn cut_rect_dxf() -> &'static str {
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1024\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nCUT\n10\n0.0\n20\n0.0\n11\n1000.0\n21\n0.0\n0\nLINE\n8\nCUT\n10\n1000.0\n20\n0.0\n11\n1000.0\n21\n800.0\n0\nLINE\n8\nCUT\n10\n1000.0\n20\n800.0\n11\n0.0\n21\n800.0\n0\nLINE\n8\nCUT\n10\n0.0\n20\n800.0\n11\n0.0\n21\n0.0\n0\nENDSEC\n0\nEOF\n"
    }

    // DXF-001, DXF-010
    #[test]
    fn dxf_001_dxf_010_import_adds_the_drawing_as_one_undo_step() {
        let dir = temp_dir("import-dxf");
        let path = dir.join("plan.dxf");
        std::fs::write(&path, walls_dxf()).unwrap();
        let mut h = Harness::new();
        h.app.picked = Some(path.clone());
        h.app.import();
        assert!(matches!(h.app.job, Some(Job::Import { .. })), "read on another thread");
        settle(&mut h);
        let root = &h.app.model.defs[ROOT];
        assert_eq!(root.instances.len(), 1);
        let def = &h.app.model.defs[root.instances[0].def];
        assert!(def.group && def.name == "plan", "{}", def.name);
        assert_eq!(def.instances.len(), 1);
        let layer = &h.app.model.defs[def.instances[0].def];
        assert!(layer.group && layer.name == "WALLS" && layer.mesh.edges().len() == 1);
        let tag = h.app.model.tags.iter().find(|t| t.name == "WALLS").expect("a tag per layer");
        assert!(tag.visible);
        assert!(h.app.modified() && h.app.saved_label == "Imported plan.dxf: 1 layer", "{}", h.app.saved_label);
        assert_eq!(h.app.steps.names(), (Some("Import"), None));

        // One undo step removes the drawing, and redo brings it back; the tags stay.
        h.app.undo(false);
        assert!(h.app.model.defs[ROOT].instances.is_empty());
        assert!(h.app.model.tags.iter().any(|t| t.name == "WALLS"), "the tag stays after an undo");
        h.app.undo(true);
        assert_eq!(h.app.model.defs[ROOT].instances.len(), 1);

        // A file that cannot import changes nothing and says why.
        let before = h.app.model.clone();
        std::fs::write(&path, b"not a drawing").unwrap();
        h.app.picked = Some(path.clone());
        h.app.import();
        settle(&mut h);
        match &h.app.ask {
            Some(Ask::Failed(m)) => assert!(m.starts_with("Could not import \"plan.dxf\": not a DXF drawing"), "{m}"),
            _ => panic!("{:?}", h.app.ask),
        }
        assert_eq!((h.app.model.clone(), h.app.steps.names()), (before, (Some("Import"), None)));
        let _ = std::fs::remove_dir_all(dir);
    }

    // DXFX-001, DXFX-005
    #[test]
    fn dxfx_001_dxfx_005_a_section_plane_exports_its_cut() {
        use sketchy_core::section::SectionPlane;
        let dir = temp_dir("export-dxf");
        let mut h = Harness::new();
        boxed_scene(&mut h);
        h.app.work.sections.push(SectionPlane { id: 1, origin: DVec3::new(0.0, 400.0, 0.0), normal: DVec3::Y });
        h.app.commit("Section Plane");
        h.app.saved = h.app.edits;
        let s = h.app.work.sections[0];

        // A cancelled dialog writes nothing.
        h.app.export_section(&s);
        assert!(h.app.job.is_none() && h.app.ask.is_none());

        // The plane need not be the active one.
        assert_eq!(h.app.model.active_section, None);
        h.app.picked = Some(dir.join("front"));
        h.app.export_section(&s);
        settle(&mut h);
        assert_eq!((h.app.saved_label.as_str(), h.app.ask.clone()), ("Exported front.dxf", None));
        assert!(!h.app.modified(), "the document is as it was");
        let back = sketchy_core::dxf_import::import(&std::fs::read(dir.join("front.dxf")).unwrap(), "front").unwrap();
        let cut = back.layers.iter().find(|l| l.name == "CUT").unwrap();
        assert_eq!(cut.mesh.bounds(), Some((DVec3::ZERO, DVec3::new(1000.0, 1000.0, 0.0))));

        // Nothing to draw, and a file that cannot be written, say why.
        h.app.export_section(&SectionPlane { origin: DVec3::new(0.0, 9000.0, 0.0), ..s });
        assert_eq!(h.app.ask.take(), Some(Ask::Failed("Could not export the section: the section plane leaves nothing to draw".into())));
        h.app.picked = Some(dir.join("missing").join("front.dxf"));
        h.app.export_section(&s);
        settle(&mut h);
        assert!(matches!(&h.app.ask, Some(Ask::Failed(m)) if m.starts_with("Could not export \"front.dxf\": ")), "{:?}", h.app.ask);
        let _ = std::fs::remove_dir_all(dir);
    }

    // DXF-003, DXF-008
    #[test]
    fn dxf_003_dxf_008_the_label_names_the_file_and_counts_skips() {
        let dir = temp_dir("import-label");
        let path = dir.join("plan.dxf");
        std::fs::write(&path, unitless_dxf()).unwrap();
        let mut h = Harness::new();
        h.app.picked = Some(path.clone());
        h.app.import();
        settle(&mut h);
        assert_eq!(h.app.saved_label, "Imported plan.dxf: 1 layer, unitless, read as millimetres, skipped 1 TEXT", "{}", h.app.saved_label);
        let _ = std::fs::remove_dir_all(dir);
    }

    // DXF-006
    #[test]
    fn dxf_006_an_imported_outline_can_be_pushed_up() {
        let dir = temp_dir("import-push");
        let path = dir.join("plan.dxf");
        std::fs::write(&path, cut_rect_dxf()).unwrap();
        let mut h = Harness::new();
        h.app.picked = Some(path.clone());
        h.app.import();
        settle(&mut h);
        // Reach the CUT layer's faces by opening the drawing group, then the layer group (GRP-011).
        h.app.outliner_enter(&[0, 0]);
        assert_eq!(h.app.path, [0, 0]);
        assert_eq!(h.app.work.mesh.faces().len(), 1, "the closed outline is one face");
        // Push/Pull the face into a solid by a typed distance (PUSH-002, PUSH-008).
        h.app.camera.set_view(StandardView::Top);
        h.key(Key::P, Modifiers::NONE);
        h.click_at(DVec3::new(500.0, 400.0, 0.0));
        h.type_text("3000");
        h.key(Key::Enter, Modifiers::NONE);
        assert_eq!(h.app.work.mesh.faces().len(), 6, "a pulled face is a six-face solid");
        let (lo, hi) = h.app.work.mesh.bounds().unwrap();
        assert_eq!(hi.z - lo.z, 3000.0, "pulled 3000 mm");
        let _ = std::fs::remove_dir_all(dir);
    }

    // SRCH-002
    #[test]
    fn srch_002_matching() {
        let rows = matches("pu");
        assert_eq!(rows[0].0, "Push/Pull");
        assert_eq!(matches("PUSH"), rows, "matching is case-insensitive");
        assert!(matches("").is_empty(), "an empty query lists nothing");
        assert!(matches("zzz").is_empty());
        assert!(matches("exit").is_empty(), "Exit is not listed");
        // Every toolbar tool is listed exactly when its action exists.
        for &(_, name, _, action) in TOOLBAR.iter().flat_map(|r| r.iter()) {
            assert_eq!(action.is_some(), commands().iter().any(|(n, _)| *n == name), "{name}");
        }
    }

    // SRCH-001, SRCH-003
    #[test]
    fn srch_001_srch_003_shift_s_opens_and_enter_runs() {
        let mut h = Harness::new();
        h.key(Key::S, Modifiers::SHIFT);
        assert!(h.app.search.is_some());
        h.frame(vec![]);
        h.frame(vec![Event::Text("push".into())]);
        assert_eq!(h.app.search.as_ref().unwrap().query, "push");
        h.key(Key::Enter, Modifiers::NONE);
        assert_eq!(h.app.tool, Tool::PushPull);
        assert!(h.app.search.is_none());
        // Shift+S again opens, and again closes.
        h.key(Key::S, Modifiers::SHIFT);
        assert!(h.app.search.is_some());
        h.key(Key::S, Modifiers::SHIFT);
        assert!(h.app.search.is_none());
    }

    // SRCH-001
    #[test]
    fn srch_001_esc_closes_and_changes_nothing() {
        let mut h = Harness::new();
        h.key(Key::S, Modifiers::SHIFT);
        h.frame(vec![]);
        assert!(h.app.search.is_some());
        h.key(Key::Escape, Modifiers::NONE);
        assert!(h.app.search.is_none());
        assert_eq!(h.app.tool, Tool::Select, "Esc changes nothing");
    }

    // SRCH-003
    #[test]
    fn srch_003_undo_runs_undo() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        h.key(Key::L, Modifiers::NONE);
        h.click_at(DVec3::new(200.0, 400.0, 0.0));
        h.click_at(DVec3::new(600.0, 400.0, 0.0));
        assert_eq!(h.app.steps.names(), (Some("Line"), None));
        h.key(Key::S, Modifiers::SHIFT);
        h.frame(vec![]);
        h.frame(vec![Event::Text("undo".into())]);
        h.key(Key::Enter, Modifiers::NONE);
        assert!(h.app.search.is_none());
        assert_eq!(h.app.steps.names(), (None, Some("Line")));
        assert!(!near(&h, DVec3::new(600.0, 400.0, 0.0)), "the edge is undone");
    }

    // SRCH-003
    #[test]
    fn srch_003_a_click_runs_the_row() {
        let mut h = Harness::new();
        h.key(Key::S, Modifiers::SHIFT);
        h.frame(vec![]);
        h.frame(vec![Event::Text("push".into())]);
        // The first row, "Push/Pull", under the box anchored at the top centre.
        let pos = Pos2::new(587.0, 96.0);
        h.button(PointerButton::Primary, pos, true);
        h.button(PointerButton::Primary, pos, false);
        assert_eq!(h.app.tool, Tool::PushPull);
        assert!(h.app.search.is_none());
    }

    // SRCH-004
    #[test]
    fn srch_004_keys_stay_in_the_box() {
        let mut h = Harness::new();
        h.key(Key::S, Modifiers::SHIFT);
        h.frame(vec![]);
        assert!(h.app.search.is_some());
        h.key(Key::L, Modifiers::NONE);
        assert_eq!(h.app.tool, Tool::Select, "the box keeps the keys");
        assert!(h.app.search.is_some());
    }

    // FILE-003
    #[test]
    fn file_003_unsaved_changes_ask_first() {
        let dir = temp_dir("unsaved");
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        let drawn = h.app.model.clone();
        h.key(Key::N, Modifiers::COMMAND);
        assert_eq!(h.app.ask, Some(Ask::Save(Then::New)));
        h.key(Key::L, Modifiers::NONE);
        assert_eq!(h.app.tool, Tool::Select, "keys wait for the answer");
        h.app.answer_save(None);
        assert_eq!((&h.app.ask, &h.app.model), (&None, &drawn), "Cancel keeps the document");

        h.key(Key::N, Modifiers::COMMAND);
        h.app.answer_save(Some(true));
        assert!(h.app.modified() && h.app.model == drawn, "cancelling Save's dialog keeps it too");

        h.key(Key::N, Modifiers::COMMAND);
        h.app.picked = Some(dir.join("a.sketchy"));
        h.app.answer_save(Some(true));
        assert_eq!(read(&dir.join("a.sketchy")).unwrap(), drawn, "Save writes the file");
        assert_eq!((h.app.title(), &h.app.model), ("Untitled - sketchy".to_owned(), &Model::default()), "and goes on");

        ground_rect(&mut h, &[]);
        h.key(Key::N, Modifiers::COMMAND);
        h.app.answer_save(Some(false));
        assert_eq!((h.app.title(), &h.app.model), ("Untitled - sketchy".to_owned(), &Model::default()), "Don't Save goes on");

        // Closing the window asks too, and closes once answered.
        ground_rect(&mut h, &[]);
        h.app.request(Then::Exit);
        assert!(!h.app.quit && h.app.ask == Some(Ask::Save(Then::Exit)));
        h.app.answer_save(Some(false));
        assert!(h.app.quit);
        let mut h = Harness::new();
        h.app.request(Then::Exit);
        assert!(h.app.quit && h.app.ask.is_none(), "nothing to save, nothing asked");
        let _ = std::fs::remove_dir_all(dir);
    }

    // FILE-004, FILE-006
    #[test]
    fn file_004_file_006_failures_name_the_file_and_keep_the_document() {
        let dir = temp_dir("failures");
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        let drawn = h.app.model.clone();
        std::fs::write(dir.join("notes.sketchy"), "hello").unwrap();
        h.app.picked = Some(dir.join("notes.sketchy"));
        h.key(Key::O, Modifiers::COMMAND);
        h.app.answer_save(Some(false));
        settle(&mut h);
        assert_eq!(h.app.ask, Some(Ask::Failed("Could not open \"notes.sketchy\": not a sketchy document".into())));
        assert_eq!((&h.app.model, h.app.title()), (&drawn, "Untitled* - sketchy".to_owned()));

        h.app.ask = None;
        h.app.picked = Some(dir.join("missing").join("x.sketchy"));
        h.key(Key::S, Modifiers::COMMAND);
        settle(&mut h);
        assert!(matches!(&h.app.ask, Some(Ask::Failed(m)) if m.starts_with("Could not save \"x.sketchy\": ")), "{:?}", h.app.ask);
        assert!(h.app.modified() && h.app.file.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    // FILE-008
    #[test]
    fn file_008_autosave_writes_a_recovery_copy_that_saving_and_closing_delete() {
        use sketchy_core::file::recovery;
        let dir = temp_dir("autosave");
        let path = dir.join("house.sketchy");
        let copy = recovery(&path);
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        h.time += document::AUTOSAVE_SECS;
        h.frame(vec![]);
        assert!(h.app.job.is_none(), "a document never saved has no recovery copy");

        h.app.picked = Some(path.clone());
        h.key(Key::S, Modifiers::COMMAND);
        settle(&mut h);
        ground_rect(&mut h, &[500.0]);
        settle(&mut h);
        assert!(!copy.exists(), "not before the interval");
        h.time += document::AUTOSAVE_SECS;
        h.frame(vec![]);
        settle(&mut h);
        assert_eq!(read(&copy).unwrap(), h.app.model);
        assert_ne!(read(&path).unwrap(), h.app.model, "the file is untouched");
        assert!(h.app.modified());

        h.key(Key::S, Modifiers::COMMAND);
        settle(&mut h);
        assert!(!copy.exists(), "saving deletes it");

        ground_rect(&mut h, &[250.0]);
        h.time += document::AUTOSAVE_SECS;
        h.frame(vec![]);
        settle(&mut h);
        assert!(copy.exists());
        // A file that fails to open leaves the document open, and its copy with it.
        std::fs::write(dir.join("notes.sketchy"), "hello").unwrap();
        h.app.picked = Some(dir.join("notes.sketchy"));
        h.key(Key::O, Modifiers::COMMAND);
        h.app.answer_save(Some(false));
        settle(&mut h);
        assert!(matches!(h.app.ask, Some(Ask::Failed(_))) && copy.exists());
        h.app.ask = None;
        h.key(Key::N, Modifiers::COMMAND);
        h.app.answer_save(Some(false));
        assert!(!copy.exists(), "closing deletes it");

        // An autosave that fails says why, leaves the document as it was and waits for the next interval.
        h.app.picked = Some(dir.join("gone").join("x.sketchy"));
        std::fs::create_dir(dir.join("gone")).unwrap();
        h.key(Key::S, Modifiers::COMMAND);
        settle(&mut h);
        std::fs::remove_dir_all(dir.join("gone")).unwrap();
        ground_rect(&mut h, &[]);
        let model = h.app.model.clone();
        h.time += document::AUTOSAVE_SECS;
        h.frame(vec![]);
        settle(&mut h);
        assert!(h.app.saved_label.starts_with("Autosave failed: "), "{}", h.app.saved_label);
        assert!(h.app.ask.is_none() && h.app.modified() && h.app.model == model);
        for _ in 0..5 {
            h.frame(vec![]);
            assert!(h.app.job.is_none(), "no retry before the interval");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    // FILE-009
    #[test]
    fn file_009_recovery_copy_offered_after_a_crash() {
        use sketchy_core::file::recovery;
        let dir = temp_dir("recovery");
        let path = dir.join("house.sketchy");
        let copy = recovery(&path);
        let mut h = Harness::new();
        h.app.picked = Some(path.clone());
        h.key(Key::S, Modifiers::COMMAND);
        settle(&mut h);
        let saved = h.app.model.clone();
        ground_rect(&mut h, &[]);
        h.time += document::AUTOSAVE_SECS;
        h.frame(vec![]);
        settle(&mut h);
        let recovered = h.app.model.clone();
        // The app ends without closing the document, as in a crash.
        drop(h);

        let mut h = Harness::new();
        h.app.picked = Some(path.clone());
        h.key(Key::O, Modifiers::COMMAND);
        // The question names the local time the copy was written, as 14:32.
        assert!(matches!(&h.app.ask, Some(Ask::Recover(p, t)) if *p == path && t.len() == 5 && t.as_bytes()[2] == b':'), "{:?}", h.app.ask);
        h.app.answer_recover(false);
        settle(&mut h);
        assert_eq!((&h.app.model, h.app.title()), (&saved, "house.sketchy - sketchy".to_owned()));
        assert!(copy.exists(), "the copy stays until the document is saved or closed");
        drop(h);

        let mut h = Harness::new();
        h.app.picked = Some(path.clone());
        h.key(Key::O, Modifiers::COMMAND);
        h.app.answer_recover(true);
        assert_eq!(h.app.title(), "house.sketchy* - sketchy");
        settle(&mut h);
        assert_eq!((&h.app.model, h.app.title()), (&recovered, "house.sketchy* - sketchy".to_owned()));
        assert_eq!(h.app.file.as_deref(), Some(path.as_path()));
        assert!(copy.exists());
        h.key(Key::S, Modifiers::COMMAND);
        settle(&mut h);
        assert!(!copy.exists(), "saving deletes the copy");
        assert_eq!(read(&path).unwrap(), recovered);
        let _ = std::fs::remove_dir_all(dir);
    }

    // FILE-007
    #[test]
    fn file_007_nothing_changes_the_document_while_a_file_is_read() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        let drawn = h.app.model.clone();
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let thread = std::thread::spawn(move || {
            wait.recv().ok();
            Err("not there".to_owned())
        });
        h.app.job = Some(Job::Open { thread, path: PathBuf::from("house.sketchy"), recovered: false });
        assert_eq!(h.app.title(), "house.sketchy - sketchy");
        h.key(Key::L, Modifiers::NONE);
        h.key(Key::Z, Modifiers::COMMAND);
        h.key(Key::A, Modifiers::COMMAND);
        h.drag(PointerButton::Primary, h.centre(), h.centre() + vec2(100.0, 50.0));
        assert_eq!((h.app.tool, &h.app.model, h.app.selection.len()), (Tool::Select, &drawn, 0));
        go.send(()).unwrap();
        settle(&mut h);
        assert!(matches!(&h.app.ask, Some(Ask::Failed(m)) if m == "Could not open \"house.sketchy\": not there"));
        assert_eq!((h.app.title(), &h.app.model), ("Untitled* - sketchy".to_owned(), &drawn));
    }

    /// A 1000 x 800 x 1000 box at the origin, seen from the Iso view.
    fn boxed_scene(h: &mut Harness) {
        use sketchy_core::mesh::FaceId;
        h.app.camera = Camera::default();
        let p = [(0.0, 0.0), (1000.0, 0.0), (1000.0, 800.0), (0.0, 800.0), (0.0, 0.0)];
        h.app.work.mesh.add_polyline(&p.map(|(x, y)| DVec3::new(x, y, 0.0)), None);
        h.app.work.mesh.push_pull(FaceId(0), 1000.0, false);
        h.app.mesh_changed();
        assert_eq!(h.app.work.mesh.bounds(), Some((DVec3::ZERO, DVec3::new(1000.0, 800.0, 1000.0))));
        h.frame(vec![]);
    }

    // SCN-001, SCN-002, SCN-003
    #[test]
    fn scn_002_scn_003_a_hidden_tag_hides_its_groups_from_view_picks_and_snaps() {
        let mut h = Harness::new();
        grouped(&mut h, true);
        let name = h.app.model.new_tag_name("Tag");
        h.app.model.tags.push(Tag { name, visible: true });
        assert_eq!(h.app.work.instances[0].tag, UNTAGGED, "a new group is Untagged");
        h.app.selection = Selection::from([Entity::Instance(0)]);
        h.app.set_tag(0, 1);
        assert_eq!((h.app.work.instances[0].tag, h.app.steps.names().0), (1, Some("Tag")));
        assert_eq!(h.app.selection, Selection::from([Entity::Instance(0)]), "it stays selected");
        h.app.set_tag_visible(UNTAGGED, false);
        assert!(h.app.model.tags[UNTAGGED].visible, "Untagged is always shown");

        h.app.set_tag_visible(1, false);
        assert!(h.app.modified());
        assert_eq!(h.app.placements.len(), 1, "the group is not drawn");
        assert_eq!(h.app.outline().len(), 1, "the Outliner still lists it");
        h.clicks(DVec3::new(500.0, 400.0, 0.0), 1);
        assert!(h.app.selection.is_empty(), "it is not picked");
        h.app.select_all();
        assert!(h.app.selection.is_empty(), "nor selected by Select All");
        h.key(Key::L, Modifiers::NONE);
        h.hover(DVec3::new(1003.0, 802.0, 0.0));
        assert_ne!(h.app.inference.clone().expect("inferred").kind, Kind::Endpoint, "nor snapped to");

        h.app.set_tag_visible(1, true);
        h.hover(DVec3::new(1003.0, 802.0, 0.0));
        assert_eq!(h.app.inference.clone().expect("inferred").kind, Kind::Endpoint);
        h.key(Key::Escape, Modifiers::NONE);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.work.instances[0].tag, UNTAGGED, "undo takes the tag back");
    }

    // SCN-004, SCN-005
    #[test]
    fn scn_004_scn_005_scenes_store_views_and_tabs_animate_the_camera() {
        let mut h = Harness::new();
        grouped(&mut h, true);
        let without_tabs = h.app.viewport;
        let name = h.app.model.new_tag_name("Tag");
        h.app.model.tags.push(Tag { name, visible: true });
        h.app.set_tag(0, 1);
        h.app.scene_command("Add Scene");
        let top = h.app.camera;
        h.app.set_tag_visible(1, false);
        h.app.camera.set_view(StandardView::Front);
        h.app.scene_command("Add Scene");
        let front = h.app.camera;
        let names = |h: &Harness| h.app.model.scenes.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        assert_eq!((names(&h), h.app.scene), (vec!["Scene 1".to_owned(), "Scene 2".to_owned()], Some(1)));
        assert_eq!((h.app.model.scenes[0].hidden.clone(), h.app.model.scenes[1].hidden.clone()), (vec![], vec![1]));
        h.frame(vec![]);
        assert!(h.app.viewport.top() > without_tabs.top() + 10.0, "scene tabs sit above the viewport");

        h.app.go_to_scene(0);
        assert_eq!(h.app.placements.len(), 2, "its tags show at once");
        assert_eq!(h.app.camera, front, "the camera starts where it was");
        for _ in 0..10 {
            h.frame(vec![]);
        }
        assert!(h.app.camera != front && h.app.camera != top, "and moves over the transition");
        for _ in 0..12 {
            h.frame(vec![]);
        }
        assert_eq!((h.app.camera, h.app.transition), (top, None), "ending at the scene's camera");

        h.app.go_to_scene(1);
        h.frame(vec![]);
        h.drag(PointerButton::Middle, h.centre(), h.centre() + vec2(30.0, 0.0));
        assert_eq!(h.app.transition, None, "navigating stops a transition");
        h.app.go_to_scene(1);
        h.frame(vec![]);
        h.app.run(Action::Previous);
        let back = h.app.camera;
        h.frame(vec![]);
        assert_eq!((h.app.transition, h.app.camera), (None, back), "so does Previous");
        assert_eq!(h.app.placements.len(), 1);

        h.app.scene_command("Move Scene Up");
        assert_eq!((names(&h), h.app.scene), (vec!["Scene 2".to_owned(), "Scene 1".to_owned()], Some(0)));
        h.app.camera.set_view(StandardView::Right);
        h.app.set_tag_visible(1, true);
        h.app.scene_command("Update Scene");
        assert_eq!(h.app.model.scenes[0], Scene { name: "Scene 2".into(), camera: h.app.camera, hidden: vec![], section: None });
        h.app.scene_command("Delete Scene");
        assert_eq!((names(&h), h.app.scene), (vec!["Scene 1".to_owned()], None));
    }

    // SCN-006, SCN-007, SCN-008
    #[test]
    fn scn_006_scn_007_scn_008_a_section_plane_placed_on_a_face_cuts_the_view() {
        let mut h = Harness::new();
        boxed_scene(&mut h);
        assert_eq!(find("Section Plane").3, Some(Action::Tool(Tool::SectionPlane)));
        h.app.run(Action::Tool(Tool::SectionPlane));
        assert_eq!(h.app.hint(), "Place section plane on a face.");
        h.clicks(DVec3::new(0.0, 0.0, 4000.0), 1);
        assert!(h.app.work.sections.is_empty(), "nothing is placed off the model");
        h.clicks(DVec3::new(500.0, 0.0, 500.0), 1);
        let s = h.app.work.sections[0];
        assert!(s.origin.y.abs() < 1e-6 && s.normal.distance(DVec3::Y) < 1e-9, "on the front face, facing into it: {s:?}");
        assert_eq!((h.app.model.active_section.clone(), h.app.steps.names().0), (Some((vec![], s.id)), Some("Section Plane")));
        assert!(h.app.cut.is_empty(), "lying on the face it cuts nothing");

        // Its outline picks it.
        h.app.run(Action::Tool(Tool::Select));
        h.clicks(DVec3::new(500.0, 0.0, 1100.0), 1);
        assert_eq!(h.app.selection, Selection::from([Entity::Section(0)]));
        assert_eq!(h.app.entity_info(), "Section Plane");
        h.app.work.transform(&Items { sections: vec![0], ..Default::default() }, &[DAffine3::from_translation(DVec3::new(0.0, 400.0, 0.0))], false, false).unwrap();
        h.app.commit("Move");
        let length: f64 = h.app.cut.iter().map(|[a, b]| a.distance(*b)).sum();
        assert!(h.app.cut.iter().flatten().all(|p| (p.y - 400.0).abs() < 1e-6) && (length - 4000.0).abs() < 1e-6, "cut edges: {length}");

        h.app.activate(0);
        assert_eq!((h.app.model.active_section.clone(), h.app.cut.len()), (None, 0));
        h.app.activate(0);
        assert_eq!(h.app.model.active_section, Some((vec![], s.id)));
        h.app.reverse(0);
        assert_eq!((h.app.work.sections[0].normal, h.app.steps.names().0), (-DVec3::Y, Some("Reverse")));
        assert_eq!(h.app.selection, Selection::from([Entity::Section(0)]));
        h.key(Key::Delete, Modifiers::NONE);
        assert!(h.app.work.sections.is_empty() && h.app.cut.is_empty(), "Delete erases it");
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.work.sections[0].normal, -DVec3::Y, "undo brings it back");
        assert!(!h.app.cut.is_empty(), "still the active one");
    }

    // SCN-009
    #[test]
    fn scn_009_the_view_tags_and_scenes_open_as_saved() {
        let dir = temp_dir("scenes");
        let mut h = Harness::new();
        grouped(&mut h, true);
        let name = h.app.model.new_tag_name("Tag");
        h.app.model.tags.push(Tag { name, visible: false });
        h.app.scene_command("Add Scene");
        h.app.camera.set_view(StandardView::Front);
        let (camera, model) = (h.app.camera, h.app.model.clone());
        h.app.picked = Some(dir.join("scenes.sketchy"));
        h.key(Key::S, Modifiers::COMMAND);
        settle(&mut h);
        h.key(Key::N, Modifiers::COMMAND);
        assert_ne!(h.app.camera, camera);
        h.app.picked = Some(dir.join("scenes.sketchy"));
        h.key(Key::O, Modifiers::COMMAND);
        settle(&mut h);
        assert_eq!((h.app.camera, &h.app.model), (camera, &model));
        let _ = std::fs::remove_dir_all(dir);
    }

    // GUIDE-003
    #[test]
    fn guide_003_the_line_tool_snaps_to_guides() {
        let mut h = Harness::new();
        h.line();
        h.app.work.guides.push(GuideItem::Point(DVec3::new(500.0, 500.0, 0.0)));
        h.app.work.guides.push(GuideItem::Line { origin: DVec3::new(0.0, -300.0, 0.0), dir: DVec3::X });
        h.app.mesh_changed();
        h.hover(DVec3::new(505.0, 495.0, 0.0));
        let inf = h.app.inference.clone().unwrap();
        assert_eq!((inf.kind, inf.point), (Kind::GuidePoint, DVec3::new(500.0, 500.0, 0.0)));
        h.hover(DVec3::new(700.0, -305.0, 0.0));
        assert_eq!(h.app.inference.as_ref().unwrap().kind, Kind::OnGuide);
    }

    // GUIDE-004
    #[test]
    fn guide_004_guides_of_placed_groups_show_where_the_group_is() {
        let mut h = Harness::new();
        grouped(&mut h, true);
        let d = h.app.work.instances[0].def;
        h.app.model.defs[d].guides.push(GuideItem::Point(DVec3::new(1.0, 2.0, 3.0)));
        h.app.work.instances[0].transform = DAffine3::from_translation(DVec3::new(100.0, 0.0, 0.0));
        h.app.mesh_changed();
        assert_eq!(h.app.guides(), [GuideItem::Point(DVec3::new(101.0, 2.0, 3.0))]);
    }

    // GUIDE-004
    #[test]
    fn guide_004_a_guide_line_is_clipped_to_the_viewport() {
        let r = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 100.0));
        let [a, b] = clip_line(DVec2::new(-1e8, 50.0), DVec2::new(1e8, 50.0), r).unwrap();
        assert!(a.distance(pos2(0.0, 50.0)) < 0.2 && b.distance(pos2(200.0, 50.0)) < 0.2, "{a} {b}");
        assert_eq!(clip_line(DVec2::new(-1e6, 150.0), DVec2::new(1e6, 150.0), r), None);
        assert_eq!(clip_line(DVec2::new(-50.0, 0.0), DVec2::new(-10.0, 90.0), r), None);
    }

    // GUIDE-005
    #[test]
    fn guide_005_delete_guides_is_one_undo_step() {
        let mut h = Harness::new();
        h.line();
        h.click_at(DVec3::ZERO);
        h.app.delete_guides();
        assert!(h.app.steps.names() == (None, None) && h.app.line.start.is_some(), "with no guides it does nothing");
        h.key(Key::Escape, Modifiers::NONE);
        h.app.work.guides = vec![GuideItem::Line { origin: DVec3::ZERO, dir: DVec3::X }, GuideItem::Point(DVec3::ONE)];
        h.app.mesh_changed();
        let rows = matches("delete g");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, "Delete Guides");
        h.app.run_command(rows[0].1);
        assert!(h.app.work.guides.is_empty() && h.app.guides().is_empty());
        assert_eq!(h.app.steps.names(), (Some("Delete Guides"), None));
        h.app.undo(false);
        assert_eq!(h.app.work.guides.len(), 2);
    }

    // GUIDE-006
    #[test]
    fn guide_006_t_key_button_menu_modes_and_hints() {
        let mut h = Harness::new();
        h.key(Key::T, Modifiers::NONE);
        assert_eq!(h.app.tool, Tool::TapeMeasure);
        assert_eq!(find("Tape Measure").3, Some(Action::Tool(Tool::TapeMeasure)));
        assert!(TOOLS_MENU.contains(&"Tape Measure"));
        assert_eq!(h.app.measurement(), ("Length", "0 mm".to_owned()));
        assert!(h.app.hint().contains("guide line"), "{}", h.app.hint());
        for mode in ["guide point", "measurement", "guide line"] {
            tap_copy(&mut h);
            assert!(h.app.hint().contains(mode), "{}", h.app.hint());
        }
        h.click_at(DVec3::ZERO);
        assert!(h.app.tape.start().is_some());
        h.key(Key::Escape, Modifiers::NONE);
        assert!(h.app.tape.start().is_none() && h.app.tool == Tool::TapeMeasure);
    }

    /// The one guide line in the edit context runs along X through `p`.
    fn one_line_along_x(h: &Harness, p: DVec3) -> bool {
        matches!(h.app.work.guides[..], [GuideItem::Line { origin, dir }] if origin.distance(p) < 1.0 && dir.cross(DVec3::X).length() < 1e-9)
    }

    // GUIDE-007
    #[test]
    fn guide_007_a_guide_line_parallel_to_an_edge() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        h.key(Key::T, Modifiers::NONE);
        let (on_edge, up) = (DVec3::new(300.0, 0.0, 0.0), DVec3::new(300.0, 250.0, 0.0));
        h.click_at(on_edge);
        h.hover(DVec3::new(300.0, 100.0, 0.0));
        h.type_text("250");
        assert_eq!(h.app.measurement(), ("Length", "250".to_owned()));
        h.key(Key::Enter, Modifiers::NONE);
        assert!(one_line_along_x(&h, up), "{:?}", h.app.work.guides);
        assert_eq!(h.app.steps.names(), (Some("Guide Line"), None));
        h.app.undo(false);
        assert!(h.app.work.guides.is_empty());

        h.click_at(on_edge);
        h.click_at(up);
        assert!(one_line_along_x(&h, up), "{:?}", h.app.work.guides);
        h.app.undo(false);

        h.click_at(on_edge);
        h.click_at(on_edge);
        assert_eq!(h.app.hint(), "Click away from the start point.");
        assert!(h.app.work.guides.is_empty());
    }

    // GUIDE-006, INF-011
    #[test]
    fn guide_006_arrows_lock_the_tape_to_an_axis() {
        let mut h = Harness::new();
        h.app.camera.set_view(StandardView::Top);
        h.key(Key::T, Modifiers::NONE);
        h.click_at(DVec3::ZERO);
        h.key(Key::ArrowRight, Modifiers::NONE);
        h.type_text("0");
        h.key(Key::Enter, Modifiers::NONE);
        assert!(h.app.typed_bad, "refused, which keeps the lock");
        h.click_at(DVec3::new(600.0, 300.0, 0.0));
        assert!(one_line_along_x(&h, DVec3::new(600.0, 0.0, 0.0)), "{:?}", h.app.work.guides);
    }

    // GUIDE-008
    #[test]
    fn guide_008_one_click_makes_a_guide_point() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        h.key(Key::T, Modifiers::NONE);
        tap_copy(&mut h);
        h.click_at(DVec3::new(300.0, 300.0, 0.0));
        assert!(matches!(h.app.work.guides[..], [GuideItem::Point(p)] if p.distance(DVec3::new(300.0, 300.0, 0.0)) < 1.0));
        assert_eq!(h.app.steps.names(), (Some("Guide Point"), None));
    }

    fn measure_bottom_edge(h: &mut Harness) {
        h.key(Key::T, Modifiers::NONE);
        tap_copy(h);
        tap_copy(h);
        h.click_at(DVec3::ZERO);
        h.click_at(DVec3::new(1000.0, 0.0, 0.0));
        assert_eq!(h.app.measurement().1, "1000 mm");
    }

    // GUIDE-009
    #[test]
    fn guide_009_a_typed_length_resizes_the_model() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[]);
        let before = h.app.work.mesh.clone();
        h.key(Key::T, Modifiers::NONE);
        tap_copy(&mut h);
        tap_copy(&mut h);
        h.type_text("5");
        h.key(Key::Enter, Modifiers::NONE);
        assert!(h.app.typed_bad && h.app.work.mesh == before, "nothing is measured yet");
        h.key(Key::Escape, Modifiers::NONE);
        h.key(Key::Space, Modifiers::NONE);

        measure_bottom_edge(&mut h);
        h.type_text("2m");
        h.key(Key::Enter, Modifiers::NONE);
        assert!(has_vertex(&h, DVec3::new(2000.0, 1600.0, 0.0)) && has_vertex(&h, DVec3::new(2000.0, 0.0, 0.0)));
        assert_eq!(h.app.steps.names(), (Some("Resize"), None));
        h.app.undo(false);
        assert_eq!(h.app.work.mesh, before);
    }

    // GUIDE-009
    #[test]
    fn guide_009_inside_a_group_only_the_group_is_resized() {
        let mut h = Harness::new();
        grouped(&mut h, true);
        h.app.work.mesh.add_edge(DVec3::new(0.0, -300.0, 0.0), DVec3::new(1000.0, -300.0, 0.0));
        h.app.mesh_changed();
        let outside = h.app.model.defs[ROOT].mesh.clone();
        h.app.enter(0);
        measure_bottom_edge(&mut h);
        h.type_text("500");
        h.key(Key::Enter, Modifiers::NONE);
        assert!(has_vertex(&h, DVec3::new(500.0, 400.0, 0.0)));
        assert_eq!(h.app.path, [0], "the group stays open");
        assert_eq!(h.app.model.defs[ROOT].mesh, outside);
        h.app.undo(false);
        assert!(has_vertex(&h, DVec3::new(1000.0, 800.0, 0.0)) && h.app.path == [0]);
        h.app.run(Action::Tool(Tool::Select));
        measure_bottom_edge(&mut h);
        h.key(Key::Escape, Modifiers::NONE);
        assert_eq!((h.app.measurement().1.as_str(), h.app.path.len()), ("0 mm", 1), "Esc forgets the distance before it closes the group");
    }

    // GUIDE-010
    #[test]
    fn guide_010_the_protractor_makes_angled_guide_lines() {
        let mut h = Harness::new();
        h.app.camera.set_view(StandardView::Top);
        assert_eq!(find("Protractor").3, Some(Action::Tool(Tool::Protractor)));
        assert!(TOOLS_MENU.contains(&"Protractor"));
        h.app.run(Action::Tool(Tool::Protractor));
        assert_eq!(h.app.measurement(), ("Angle", "0.0".to_owned()));
        assert!(h.app.hint().starts_with("Click the vertex"), "{}", h.app.hint());
        h.key(Key::ArrowUp, Modifiers::NONE);
        assert_eq!(h.app.protractor.locked, Some(DVec3::Z));
        h.key(Key::ArrowUp, Modifiers::NONE);
        assert_eq!(h.app.protractor.locked, None, "the same arrow frees it");

        let (c, zero) = (DVec3::new(200.0, 200.0, 0.0), DVec3::new(700.0, 200.0, 0.0));
        let runs = |h: &Harness, d: DVec3, within: f64| matches!(h.app.work.guides[..], [GuideItem::Line { origin, dir }] if origin.distance(c) < 1.0 && dir.distance(d.normalize()) < within);
        h.click_at(c);
        h.click_at(zero);
        h.type_text("45");
        h.key(Key::Enter, Modifiers::NONE);
        assert!(runs(&h, DVec3::new(1.0, 1.0, 0.0), 1e-3), "{:?}", h.app.work.guides);
        assert_eq!(h.app.steps.names(), (Some("Guide Line"), None));
        h.app.undo(false);
        assert!(h.app.work.guides.is_empty());

        let up = DVec3::new(200.0, 700.0, 0.0);
        for p in [c, zero, up] {
            h.click_at(p);
        }
        assert!(runs(&h, DVec3::Y, 1e-2), "{:?}", h.app.work.guides);
        assert!(h.app.measurement().1.starts_with("90."), "{:?}", h.app.measurement());
        h.app.undo(false);

        tap_copy(&mut h);
        assert!(h.app.hint().starts_with("Measuring only"), "{}", h.app.hint());
        for p in [c, zero, up] {
            h.click_at(p);
        }
        assert!(h.app.work.guides.is_empty(), "it only measures");
        assert!(h.app.measurement().1.starts_with("90."), "{:?}", h.app.measurement());
        h.click_at(c);
        h.key(Key::Escape, Modifiers::NONE);
        assert!(h.app.protractor.plane().is_none() && h.app.tool == Tool::Protractor);
    }

    // GUIDE-010
    #[test]
    fn guide_010_a_locked_plane_stands_upright() {
        let mut h = Harness::front();
        h.app.run(Action::Tool(Tool::Protractor));
        h.key(Key::ArrowLeft, Modifiers::NONE);
        h.click_at(DVec3::ZERO);
        h.click_at(DVec3::new(500.0, 0.0, 0.0));
        h.type_text("90");
        h.key(Key::Enter, Modifiers::NONE);
        assert!(matches!(h.app.work.guides[..], [GuideItem::Line { dir, .. }] if dir.distance(DVec3::Z) < 1e-3), "{:?}", h.app.work.guides);
    }

    // AXES-001
    #[test]
    fn axes_001_button_menu_hints_and_esc() {
        let mut h = Harness::new();
        h.app.camera.set_view(StandardView::Top);
        assert_eq!(find("Axes").3, Some(Action::Tool(Tool::Axes)));
        assert!(TOOLS_MENU.contains(&"Axes"));
        h.app.run(Action::Tool(Tool::Axes));
        assert_eq!(h.app.hint(), "Select the new origin.");
        assert_eq!(h.app.measurement(), ("", String::new()));
        h.click_at(DVec3::new(300.0, 0.0, 0.0));
        assert_eq!(h.app.hint(), "Select a point on the red axis.");
        h.key(Key::Escape, Modifiers::NONE);
        assert_eq!(h.app.hint(), "Select the new origin.");
        assert_eq!(h.app.model.axes, DAffine3::IDENTITY);
    }

    // AXES-002, AXES-003
    #[test]
    fn axes_002_axes_003_three_clicks_place_the_axes_tools_follow() {
        let mut h = Harness::new();
        h.app.camera.set_view(StandardView::Top);
        h.app.run(Action::Tool(Tool::Axes));
        let o = DVec3::new(300.0, 100.0, 0.0);
        h.click_at(o);
        let edits = h.app.edits;
        h.click_at(o);
        assert_eq!(h.app.hint(), "Click away from the origin.");
        assert!(h.app.model.axes == DAffine3::IDENTITY && h.app.edits == edits);
        h.click_at(o + DVec3::new(500.0, 500.0, 0.0));
        assert_eq!(h.app.hint(), "Select a point in the green axis direction.");
        h.click_at(o + DVec3::new(0.0, 700.0, 0.0));
        let f = h.app.model.axes;
        let red = DVec3::new(1.0, 1.0, 0.0).normalize();
        assert!(f.translation.distance(o) < 1.0 && f.matrix3.x_axis.distance(red) < 1e-2 && f.matrix3.z_axis.distance(DVec3::Z) < 1e-9, "{f:?}");
        assert_eq!((h.app.edits, h.app.steps.names()), (edits + 1, (None, None)), "a change to save, but no undo step");

        // The Line tool's axis inference and arrow lock run along the new red axis.
        h.line();
        let start = DVec3::new(-400.0, -400.0, 0.0);
        h.click_at(start);
        h.hover(start + f.matrix3.x_axis * 700.0 + DVec3::new(4.0, -4.0, 0.0));
        assert_eq!(h.app.inference.as_ref().unwrap().kind, Kind::Axis(0));
        h.key(Key::ArrowRight, Modifiers::NONE);
        h.hover(start + DVec3::new(900.0, 100.0, 0.0));
        let at = h.app.inference.as_ref().unwrap().point - start;
        // The start lies a hair off the point clicked, by the screen's rounding.
        assert!(at.cross(f.matrix3.x_axis).length() < 0.01 && at.length() > 100.0, "{at}");
        // Rotate's and the Protractor's planes lock to the new axes.
        h.key(Key::Q, Modifiers::NONE);
        h.key(Key::ArrowRight, Modifiers::NONE);
        assert_eq!(h.app.rotate.locked, Some(f.matrix3.x_axis));
        h.app.run(Action::Tool(Tool::Protractor));
        h.key(Key::ArrowLeft, Modifiers::NONE);
        assert_eq!(h.app.protractor.locked, Some(f.matrix3.y_axis));
    }
}
