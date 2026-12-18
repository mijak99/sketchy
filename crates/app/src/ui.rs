//! The window's panels (modeler-ux.md, Screen) and the viewport's navigation input.

use egui::{Color32, Key, Modifiers, PointerButton, Pos2, Rect, Sense, Stroke, Vec2};
use glam::{DVec2, DVec3};
use sketchy_core::camera::{Camera, StandardView};
use sketchy_core::inference::{Arrow, DWELL, Engine, Inference, Kind, MeshIndex, Probe, pick, pick_entity, screen_nearest};
use sketchy_core::mesh::{Edge, EdgeId, Mesh, TOLERANCE};
use sketchy_core::select::{self, Entity, Op, Selection};
use sketchy_core::undo::History;
use sketchy_core::units::{format_length, parse_length};

use crate::line::{Commit, LineTool};
use crate::pushpull::PushPullTool;
use crate::shapes::{Shape, ShapeTool, Typed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Lasso,
    Eraser,
    Line,
    Shape(Shape),
    PushPull,
    Orbit,
    Pan,
    Zoom,
    ZoomWindow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Tool(Tool),
    ZoomExtents,
    Previous,
}

/// A toolbar button: code shown, tool name, shortcut, and what it does
/// (`None` while the tool is not built yet).
type Button = (&'static str, &'static str, &'static str, Option<Action>);

/// The tool set, one row per pair, in SketchUp's Large Tool Set order.
pub const TOOLBAR: &[&[Button]] = &[
    &[("S", "Select", "Space", Some(Action::Tool(Tool::Select))), ("La", "Lasso", "Shift+Space", Some(Action::Tool(Tool::Lasso)))],
    &[("B", "Paint Bucket", "B", None), ("E", "Eraser", "E", Some(Action::Tool(Tool::Eraser)))],
    &[("G", "Make Component", "G", None)],
    &[("L", "Line", "L", Some(Action::Tool(Tool::Line)))],
    &[
        ("R", "Rectangle", "R", Some(Action::Tool(Tool::Shape(Shape::Rectangle)))),
        ("RR", "Rotated Rectangle", "", Some(Action::Tool(Tool::Shape(Shape::RotatedRectangle)))),
    ],
    &[("C", "Circle", "C", Some(Action::Tool(Tool::Shape(Shape::Circle)))), ("Po", "Polygon", "", Some(Action::Tool(Tool::Shape(Shape::Polygon))))],
    &[("A", "Arc", "", Some(Action::Tool(Tool::Shape(Shape::Arc)))), ("2A", "2 Point Arc", "A", Some(Action::Tool(Tool::Shape(Shape::TwoPointArc))))],
    &[("M", "Move", "M", None), ("P", "Push/Pull", "P", Some(Action::Tool(Tool::PushPull)))],
    &[("Q", "Rotate", "Q", None), ("FM", "Follow Me", "", None)],
    &[("Sc", "Scale", "S", None), ("F", "Offset", "F", None)],
    &[("T", "Tape Measure", "T", None), ("D", "Dimensions", "", None)],
    &[("Pr", "Protractor", "", None), ("Tx", "Text", "", None)],
    &[("Ax", "Axes", "", None)],
    &[("O", "Orbit", "O", Some(Action::Tool(Tool::Orbit))), ("H", "Pan", "H", Some(Action::Tool(Tool::Pan)))],
    &[("Z", "Zoom", "Z", Some(Action::Tool(Tool::Zoom))), ("ZW", "Zoom Window", "", Some(Action::Tool(Tool::ZoomWindow)))],
    &[("ZE", "Zoom Extents", "Shift+Z", Some(Action::ZoomExtents)), ("Pv", "Previous", "", Some(Action::Previous))],
    &[("SP", "Section Plane", "", None)],
];

pub const MENUS: [&str; 8] = ["File", "Edit", "View", "Camera", "Draw", "Tools", "Window", "Help"];
pub const TRAY: [&str; 6] = ["Entity Info", "Materials", "Components", "Tags", "Scenes", "Outliner"];
const DRAW_MENU: [&str; 7] = ["Line", "Arc", "2 Point Arc", "Rectangle", "Rotated Rectangle", "Circle", "Polygon"];
const TOOLS_MENU: [&str; 15] = [
    "Select", "Lasso", "Eraser", "Paint Bucket", "Move", "Rotate", "Scale", "Push/Pull", "Follow Me",
    "Offset", "Tape Measure", "Protractor", "Axes", "Dimensions", "Text",
];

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
        Kind::OnEdge => (Some(Marker::Square), Color32::from_rgb(220, 0, 0)),
        Kind::OnFace => (Some(Marker::Diamond), Color32::from_rgb(0, 0, 220)),
        Kind::Axis(0) | Kind::FromPoint(0) => (None, RED_AXIS),
        Kind::Axis(1) | Kind::FromPoint(1) => (None, GREEN_AXIS),
        Kind::Axis(_) | Kind::FromPoint(_) => (None, BLUE_AXIS),
        Kind::Parallel | Kind::Perpendicular => (None, MAGENTA),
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
    pub mesh: Mesh,
    /// Counts changes to `mesh`, so the renderer knows when to upload it again.
    pub mesh_version: u64,
    index: MeshIndex,
    engine: Engine,
    line: LineTool,
    shape: ShapeTool,
    push: PushPullTool,
    /// The cursor's inference while a drawing tool is active.
    inference: Option<Inference>,
    /// Shift or Alt was down in the last frame.
    lock_held: bool,
    /// Push/Pull's copy modifier was down in the last frame.
    copy_held: bool,
    /// Text typed into the Measurements box, and whether it failed to apply.
    typed: String,
    typed_bad: bool,
    pub selection: Selection,
    /// Undo and redo steps for the mesh.
    steps: History,
    /// Edges the Eraser has marked in the click or drag under way; `None` with none under way.
    marked: Option<Vec<EdgeId>>,
    /// The selection box's or lasso's points from the press; `None` with no drag under way, or after Esc.
    outline: Option<Vec<Pos2>>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            camera: Camera::default(),
            tool: Tool::Select,
            show_axes: true,
            show_tray: true,
            viewport: Rect::NOTHING,
            history: Vec::new(),
            last_scroll: f64::NEG_INFINITY,
            press: Pos2::ZERO,
            grab: DVec3::ZERO,
            mesh: Mesh::new(),
            mesh_version: 0,
            index: MeshIndex::default(),
            engine: Engine::default(),
            line: LineTool::default(),
            shape: ShapeTool::new(Shape::Rectangle),
            push: PushPullTool::default(),
            inference: None,
            lock_held: false,
            copy_held: false,
            typed: String::new(),
            typed_bad: false,
            selection: Selection::new(),
            steps: History::default(),
            marked: None,
            outline: None,
        }
    }
}

/// The status bar hint for a tool.
pub fn hint(tool: Tool) -> &'static str {
    match tool {
        Tool::Line => "Select start point.",
        Tool::Shape(s) => ShapeTool::new(s).hint(),
        Tool::PushPull => PushPullTool::default().hint(),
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
    }
}

fn find(name: &str) -> Button {
    TOOLBAR.iter().flat_map(|row| row.iter()).copied().find(|b| b.1 == name).expect("tool in TOOLBAR")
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
        pick(&self.mesh, &self.index, &probe(&self.camera, self.viewport, p))
            .unwrap_or_else(|| self.camera.point_under(self.ndc(p), self.aspect()))
    }

    /// Where a model point shows in the window, if it is in front of the camera.
    pub fn to_screen(&self, p: DVec3) -> Option<Pos2> {
        let c = &self.camera;
        if c.perspective && (p - c.eye).dot(c.forward()) <= 0.0 {
            return None;
        }
        let n = c.project(p, self.aspect());
        let r = self.viewport;
        Some(Pos2::new(
            r.left() + (n.x as f32 + 1.0) / 2.0 * r.width(),
            r.top() + (1.0 - n.y as f32) / 2.0 * r.height(),
        ))
    }

    /// Call after every change to `mesh`. Entity ids may have changed, so the selection empties (SEL-009).
    pub fn mesh_changed(&mut self) {
        self.index = MeshIndex::new(&self.mesh);
        self.mesh_version += 1;
        self.selection.clear();
    }

    /// Records a tool commit that changed the mesh from `before` as one undo step (UNDO-001).
    fn commit(&mut self, name: &'static str, before: Mesh) {
        self.steps.commit(name, before);
        self.mesh_changed();
    }

    /// Ends the active tool's operation, forgetting what a typed value would amend (UNDO-005).
    fn cancel(&mut self) {
        self.escape();
        self.line = LineTool::default();
        self.shape.forget();
        self.push.forget();
    }

    /// Undo (`redo` false) or Redo (UNDO-002).
    pub fn undo(&mut self, redo: bool) {
        let done = if redo { self.steps.redo(&mut self.mesh) } else { self.steps.undo(&mut self.mesh) };
        if done {
            self.cancel();
            self.mesh_changed();
        }
    }

    /// Delete: erases the selected edges with their faces, and the selected faces (ERASE-005).
    pub fn erase_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        let edges: Vec<EdgeId> = self.selection.iter().filter_map(|e| if let Entity::Edge(x) = e { Some(*x) } else { None }).collect();
        let faces: Vec<_> = self.selection.iter().filter_map(|e| if let Entity::Face(f) = e { Some(*f) } else { None }).collect();
        let before = self.mesh.clone();
        self.mesh.erase(&edges, &faces);
        self.cancel();
        self.commit("Erase", before);
    }

    /// Edit > Unhide > All (ERASE-006).
    fn unhide_all(&mut self) {
        let before = self.mesh.clone();
        for e in 0..self.mesh.edges().len() {
            self.mesh.set_hidden(EdgeId(e), false);
        }
        if self.mesh != before {
            self.cancel();
            self.commit("Unhide", before);
        }
    }

    /// Applies the Eraser to the edges it marked (ERASE-002, ERASE-003).
    fn erase_marked(&mut self, mode: EraserMode) {
        let edges = self.marked.take().unwrap_or_default();
        let before = self.mesh.clone();
        let name = match mode {
            EraserMode::Erase => {
                self.mesh.erase(&edges, &[]);
                "Erase"
            }
            EraserMode::Hide => {
                edges.iter().for_each(|&e| self.mesh.set_hidden(e, true));
                "Hide"
            }
            EraserMode::Soften | EraserMode::Unsoften => {
                edges.iter().for_each(|&e| self.mesh.set_soft(e, mode == EraserMode::Soften));
                if mode == EraserMode::Soften { "Soften Edges" } else { "Unsoften Edges" }
            }
        };
        if self.mesh != before {
            self.commit(name, before);
        }
    }

    /// What Entity Info shows for the selection (SEL-008).
    pub fn entity_info(&self) -> String {
        match (self.selection.len(), self.selection.first()) {
            (1, Some(Entity::Edge(e))) => {
                let [a, b] = self.mesh.edges()[e.0].ends.map(|v| self.mesh.pos(v));
                format!("Edge\nLength {}", format_length(a.distance(b)))
            }
            (1, Some(Entity::Face(_))) => "Face".to_owned(),
            (0, _) => "No Selection".to_owned(),
            (n, _) => format!("{n} Entities"),
        }
    }

    /// The status bar hint for the active tool in its current state.
    fn hint(&self) -> &'static str {
        match self.tool {
            Tool::Line if self.line.start.is_some() && cfg!(target_os = "macos") => {
                "Select end point or enter value. Shift = Lock inference, Arrows = Lock direction."
            }
            Tool::Line if self.line.start.is_some() => {
                "Select end point or enter value. Shift or Alt = Lock inference, Arrows = Lock direction."
            }
            Tool::Shape(_) => self.shape.hint(),
            Tool::PushPull => self.push.hint(),
            t => hint(t),
        }
    }

    /// The tool takes values typed into the Measurements box (MEAS-001).
    fn takes_values(&self) -> bool {
        matches!(self.tool, Tool::Line | Tool::Shape(_) | Tool::PushPull)
    }

    /// The tool's next point starts from: the line's start, or the shape's last click.
    fn reference(&self) -> Option<DVec3> {
        match self.tool {
            Tool::Shape(_) => self.shape.clicks().last().copied(),
            _ => self.line.start,
        }
    }

    /// A shape tool's click at the cursor, `pos` on screen.
    fn shape_click(&mut self, pos: Pos2, p: DVec3) {
        let face = if self.shape.clicks().is_empty() { self.face_under(pos, p) } else { None };
        if self.shape.click(&mut self.mesh, face).is_some() {
            let before = self.shape.before().expect("a commit keeps the mesh before it").clone();
            self.commit(self.shape.shape.name(), before);
        }
        self.line_moved();
    }

    /// The normal of the face under `pos` on screen, when `p` lies in its plane (SHAPE-002).
    fn face_under(&self, pos: Pos2, p: DVec3) -> Option<DVec3> {
        let Some(Entity::Face(f)) = self.entity_at(pos, |_| false) else { return None };
        let face = &self.mesh.faces()[f.0];
        ((p - self.mesh.pos(face.outer[0].from)).dot(face.normal).abs() <= TOLERANCE).then_some(face.normal)
    }

    /// The inferred point on the shape's drawing plane, if it fixes one (SHAPE-002): an inferred point
    /// projected onto the plane, else where the cursor's ray meets the plane, unless the inference
    /// already lies in it.
    fn on_plane(&self, inf: &Inference, pos: Pos2, alt: bool) -> DVec3 {
        let Some((o, n)) = self.shape.plane(alt) else { return inf.point };
        let point = matches!(inf.kind, Kind::Endpoint | Kind::Midpoint | Kind::Intersection | Kind::OnEdge);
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
        let before = self.mesh.clone();
        if self.line.click(&mut self.mesh, p) {
            self.commit("Line", before);
        }
        self.line_moved();
    }

    /// After the line's start point moves: the inference follows it, freed of locks.
    fn line_moved(&mut self) {
        self.engine.reference = self.reference();
        self.engine.clear_locks();
    }

    /// Enter in the Measurements box: applies the typed value to the active tool.
    fn apply_typed(&mut self) {
        if self.tool == Tool::PushPull {
            let before = self.mesh.clone();
            let committed = self.push.typed(&mut self.mesh, &self.typed);
            match committed {
                Some(Commit::New) => self.commit("Push/Pull", before),
                Some(Commit::Amend) => self.mesh_changed(),
                None => {}
            }
            self.typed_bad = committed.is_none();
            if !self.typed_bad {
                self.typed.clear();
            }
            return;
        }
        if let Tool::Shape(s) = self.tool {
            let typed = self.shape.typed(&mut self.mesh, &self.typed);
            match typed {
                Typed::Committed(Commit::New) => {
                    let before = self.shape.before().expect("a commit keeps the mesh before it").clone();
                    self.commit(s.name(), before);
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
        let before = self.mesh.clone();
        let committed = parse_length(&self.typed).and_then(|length| self.line.typed(&mut self.mesh, length, toward));
        // An amend changes the step its segment made (UNDO-001).
        match committed {
            Some(Commit::New) => self.commit("Line", before),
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
        self.marked = None;
        self.outline = None;
        self.line_moved();
        self.typed.clear();
        self.typed_bad = false;
    }

    /// Records the camera for Previous before a navigation changes it.
    fn remember(&mut self) {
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
                self.camera.zoom_extents(self.mesh.bounds(), self.aspect());
            }
            Action::Previous => {
                if let Some(c) = self.history.pop() {
                    self.camera = c;
                }
            }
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
        self.shortcuts(ui.ctx());
        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("tools").resizable(false).show(ui, |ui| self.toolbar(ui));
        if self.show_tray {
            egui::Panel::right("tray").min_size(240.0).show(ui, |ui| {
                for name in TRAY {
                    egui::CollapsingHeader::new(name).default_open(name == "Entity Info").show(ui, |ui| {
                        if name == "Entity Info" {
                            ui.label(self.entity_info());
                        }
                    });
                }
            });
        }
        egui::CentralPanel::no_frame().show(ui, |ui| self.viewport(ui));
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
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
                    if !self.typed.is_empty() || t.starts_with(|c: char| c.is_ascii_digit() || c == '.' || c == '-') {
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
                        Key::Escape => self.escape(),
                        // Menu commands (modeler-ux.md, Commands); Redo is Shift+Command+Z on macOS.
                        // Held, Undo and Redo repeat.
                        Key::Z if m.command && !typing => self.undo(m.shift && cfg!(target_os = "macos")),
                        Key::Y if m.command && !typing && !cfg!(target_os = "macos") => self.undo(true),
                        _ if typing || repeat => {}
                        Key::A if m.command => self.selection = select::all(&self.mesh),
                        Key::T if m.command => self.selection.clear(),
                        Key::Delete => self.erase_selection(),
                        Key::Backspace if cfg!(target_os = "macos") => self.erase_selection(),
                        _ if m.ctrl || m.command || m.alt => {}
                        // Line, Arc and 2 Point Arc lock directions with the arrows (modeler-ux.md, Tools).
                        _ if arrow.is_some() && matches!(self.tool, Tool::Line | Tool::Shape(Shape::Arc | Shape::TwoPointArc)) => {
                            let toward = self.inference.as_ref().map_or(DVec3::ZERO, |i| i.point);
                            self.engine.arrow(arrow.expect("matched"), toward);
                        }
                        _ => {
                            let action = match (key, m.shift) {
                                (Key::Space, false) => Action::Tool(Tool::Select),
                                (Key::Space, true) => Action::Tool(Tool::Lasso),
                                (Key::E, false) => Action::Tool(Tool::Eraser),
                                (Key::L, false) => Action::Tool(Tool::Line),
                                (Key::R, false) => Action::Tool(Tool::Shape(Shape::Rectangle)),
                                (Key::C, false) => Action::Tool(Tool::Shape(Shape::Circle)),
                                (Key::A, false) => Action::Tool(Tool::Shape(Shape::TwoPointArc)),
                                (Key::P, false) => Action::Tool(Tool::PushPull),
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
                    "File" => {
                        if ui.button("Exit").clicked() {
                            ui.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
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
        ui.separator();
        if ui.add(egui::Button::new("Select All").shortcut_text("Ctrl+A")).clicked() {
            self.selection = select::all(&self.mesh);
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
                for &(code, name, key, action) in row.iter() {
                    let selected = action == Some(Action::Tool(self.tool));
                    let tip = if key.is_empty() { name.to_owned() } else { format!("{name} ({key})") };
                    let button = egui::Button::selectable(selected, code).min_size(size);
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
            });
        });
    }

    fn viewport(&mut self, ui: &mut egui::Ui) {
        self.viewport = ui.max_rect();
        let response = ui.allocate_rect(self.viewport, Sense::click_and_drag());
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
        match self.tool {
            Tool::Line | Tool::Shape(_) => self.line_input(ui, &response, latest, mods, time),
            Tool::Select | Tool::Lasso => self.select_input(ui, &response, press, latest, mods),
            Tool::Eraser => self.eraser_input(ui, &response, latest, mods),
            Tool::PushPull => self.pushpull_input(ui, &response, latest, mods, time),
            _ => {}
        }
    }

    /// The entity under `p` for which `edge_ok` holds of an edge.
    fn entity_at(&self, p: Pos2, edge_ok: impl Fn(&Edge) -> bool) -> Option<Entity> {
        pick_entity(&self.mesh, &self.index, &probe(&self.camera, self.viewport, p), edge_ok)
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
            let picked = self.entity_at(p, |e| !e.soft);
            if response.triple_clicked_by(PointerButton::Primary) {
                let all = picked.map(|e| select::connected(&self.mesh, e)).unwrap_or_default();
                select::apply(&mut self.selection, many, all);
            } else if response.double_clicked_by(PointerButton::Primary) {
                let both = picked.map(|e| select::with_neighbours(&self.mesh, e)).unwrap_or_default();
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
                let picked = select::within(&self.mesh, &self.camera, self.aspect(), &ndc, crossing);
                select::apply(&mut self.selection, op, picked);
            }
        }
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
            let [a, b] = self.mesh.edges()[e.0].ends.map(|v| self.mesh.pos(v));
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
        let mut inf = self.engine.infer(&self.mesh, &self.index, &probe(&self.camera, self.viewport, pos), time);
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
        if held != self.lock_held {
            if held {
                self.engine.hold(&inf);
            } else {
                self.engine.release();
            }
            inf = self.engine.infer(&self.mesh, &self.index, &probe(&self.camera, self.viewport, pos), time);
        }
        self.lock_held = held;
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
            inf = self.engine.infer(&self.mesh, &self.index, &probe(&self.camera, self.viewport, pos), time);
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
    fn pushpull_input(&mut self, ui: &egui::Ui, response: &egui::Response, pointer: Option<Pos2>, mods: Modifiers, time: f64) {
        let copy = if cfg!(target_os = "macos") { mods.alt } else { mods.ctrl };
        if copy && !self.copy_held {
            self.push.copy = !self.push.copy;
        }
        self.copy_held = copy;
        let Some(pos) = pointer.filter(|p| self.viewport.contains(*p)) else { return };
        let face = match self.entity_at(pos, |_| false) {
            Some(Entity::Face(f)) => Some(f),
            _ => None,
        };
        let pressed = response.hovered() && ui.input(|i| i.pointer.primary_pressed());
        if response.double_clicked_by(PointerButton::Primary)
            && let Some(f) = face
        {
            let before = self.mesh.clone();
            if self.push.double_click(&mut self.mesh, f).is_some() {
                self.commit("Push/Pull", before);
            }
        }
        let painter = ui.painter();
        if let Some((from, dir)) = self.push.line() {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(DWELL));
            let probe = probe(&self.camera, self.viewport, pos);
            let mut inf = self.engine.infer(&self.mesh, &self.index, &probe, time);
            // A point, or a face out of the pushed face's plane, sets the distance level with it (PUSH-003).
            let level = (inf.point - from).dot(dir);
            let point = matches!(inf.kind, Kind::Endpoint | Kind::Midpoint | Kind::Intersection | Kind::OnEdge);
            if !point && !(inf.kind == Kind::OnFace && level.abs() > TOLERANCE) {
                inf.point = from + dir * screen_nearest(&probe, from, dir).unwrap_or(0.0);
                inf.kind = Kind::Free;
                inf.guides.clear();
            }
            self.push.hover(inf.point);
            if pressed || response.drag_stopped_by(PointerButton::Primary) {
                let before = self.mesh.clone();
                if self.push.click(&mut self.mesh).is_some() {
                    self.commit("Push/Pull", before);
                }
            }
            self.draw_inference(painter, &inf, pos);
            if self.inference.as_ref() != Some(&inf) {
                ui.ctx().request_repaint();
            }
            self.inference = Some(inf);
        } else if let Some(f) = face {
            if pressed {
                self.push.start(&self.mesh, f, self.point_under(pos));
                ui.ctx().request_repaint();
            }
            // The face under the cursor is highlighted (PUSH-002).
            for l in self.mesh.face_loops(f) {
                let points: Option<Vec<Pos2>> = l.iter().chain(&l[..1]).map(|p| self.to_screen(p.0)).collect();
                if let Some(points) = points {
                    painter.add(egui::Shape::line(points, Stroke::new(2.0, SELECTED)));
                }
            }
        }
        if self.push.copy {
            painter.text(pos + Vec2::new(10.0, -14.0), egui::Align2::LEFT_BOTTOM, "+", egui::FontId::proportional(16.0), Color32::BLACK);
        }
    }

    /// The inference's lines, the segment being drawn, the marker and the tooltip (INF-012).
    fn draw_inference(&self, painter: &egui::Painter, inf: &Inference, cursor: Pos2) {
        let width = if inf.locked { 3.0 } else { 1.5 };
        for g in &inf.guides {
            let (Some(a), Some(b)) = (self.to_screen(g.from), self.to_screen(g.to)) else { continue };
            let stroke = Stroke::new(width, shown_as(g.kind).1);
            if matches!(g.kind, Kind::FromPoint(_)) {
                painter.extend(egui::Shape::dashed_line(&[a, b], stroke, 4.0, 4.0));
            } else {
                painter.line_segment([a, b], stroke);
            }
        }
        // The segment, shape or push being drawn (LINE-003, SHAPE-008, PUSH-002); a segment takes its inference's colour.
        let previews = match self.tool {
            Tool::Shape(_) => vec![self.shape.preview()],
            Tool::PushPull => self.push.preview(&self.mesh).iter().map(|s| s.to_vec()).collect(),
            _ => vec![self.line.start.map(|s| vec![s, inf.point]).unwrap_or_default()],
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
        assert_eq!(h.app.mesh.edges().len(), 0);
        assert_eq!(h.app.measurement().0, "Length");
        assert!(h.app.measurement().1.ends_with("1000 mm"), "{:?}", h.app.measurement());
        assert!(h.app.hint().starts_with("Select end point"));
        h.click_at(DVec3::new(1000.0, 3.0, 0.0));
        let (a, b) = edges(&h.app.mesh)[0];
        assert!(a.length() < 1.0 && (b - a).y == 0.0 && (b.x - 1000.0).abs() < 1.0, "snapped to the red axis: {a} {b}");
        // Pressing, dragging and releasing draws one segment.
        let (a, b) = (h.app.to_screen(DVec3::new(0.0, 2000.0, 0.0)).unwrap(), h.app.to_screen(DVec3::new(800.0, 2600.0, 0.0)).unwrap());
        h.key(Key::Escape, Modifiers::NONE);
        h.drag(PointerButton::Primary, a, b);
        assert_eq!(h.app.mesh.edges().len(), 2);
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
        let (a, b) = edges(&h.app.mesh)[0];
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
        let lengths: Vec<f64> = edges(&h.app.mesh).iter().map(|(a, b)| (a.distance(*b) * 1e6).round() / 1e6).collect();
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
        assert!(h.app.typed_bad && h.app.mesh.edges().is_empty());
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
        assert_eq!(h.app.mesh.faces().len(), 1);
        assert_eq!(h.app.line.start, None);
        assert_eq!(h.app.mesh_version, 4);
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
            h.app.mesh.add_edge(p[i], p[(i + 1) % 4]);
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
        h.app.mesh.add_edge(DVec3::new(1e5, 0.0, 0.0), DVec3::new(1.2e5, 3e4, 9000.0));
        h.app.mesh_changed();
        h.key(Key::Z, Modifiers::SHIFT);
        assert!(h.app.camera.target.distance(DVec3::new(1.1e5, 1.5e4, 4500.0)) < 1e-6);
    }

    /// A 1000 x 800 face on the ground, seen from above, split into parts at each of `splits` along x.
    fn ground_rect(h: &mut Harness, splits: &[f64]) {
        h.app.camera.set_view(StandardView::Top);
        let p = [(0.0, 0.0), (1000.0, 0.0), (1000.0, 800.0), (0.0, 800.0)].map(|(x, y)| DVec3::new(x, y, 0.0));
        for i in 0..4 {
            h.app.mesh.add_edge(p[i], p[(i + 1) % 4]);
        }
        for &x in splits {
            h.app.mesh.add_edge(DVec3::new(x, 0.0, 0.0), DVec3::new(x, 800.0, 0.0));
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
            let m = &self.app.mesh;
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
        h.app.mesh.add_edge(DVec3::new(3000.0, 0.0, 0.0), DVec3::new(3000.0, 800.0, 0.0));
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
        assert_eq!((h.app.mesh.edges().len(), h.app.mesh.faces().len()), (4, 0), "a face goes alone");
        h.key(Key::Z, Modifiers::COMMAND);
        h.clicks(DVec3::new(500.0, 1.0, 0.0), 1);
        h.key(Key::Delete, Modifiers::NONE);
        assert_eq!((h.app.mesh.edges().len(), h.app.mesh.faces().len()), (3, 0), "an edge takes its face");
        assert!(h.app.selection.is_empty(), "SEL-009");
    }

    // ERASE-002, ERASE-003, UNDO-002
    #[test]
    #[cfg_attr(target_os = "macos", ignore = "Option softens on macOS")]
    fn erase_002_erase_003_eraser_clicks_drags_and_modifiers() {
        let mut h = Harness::new();
        ground_rect(&mut h, &[300.0, 600.0]);
        h.key(Key::E, Modifiers::NONE);
        let before = h.app.mesh.clone();
        h.path(&[(100.0, 400.0), (300.0, 400.0), (450.0, 400.0), (600.0, 400.0), (900.0, 400.0)]);
        assert_eq!(h.app.mesh.faces().len(), 1, "both edges erased in one go, the faces merged");
        assert_eq!(h.app.mesh.edges().len(), 4);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.mesh, before, "one undo step restores the exact mesh");
        h.key(Key::Y, Modifiers::COMMAND);
        assert_eq!(h.app.mesh.faces().len(), 1);
        h.key(Key::Z, Modifiers::COMMAND);
        // A click on a face erases nothing.
        h.clicks(DVec3::new(150.0, 400.0, 0.0), 1);
        assert_eq!(h.app.mesh, before);
        let Entity::Edge(split) = h.edge((300.0, 0.0), (300.0, 800.0)) else { unreachable!() };
        h.modifiers = Modifiers::SHIFT;
        h.clicks(DVec3::new(300.0, 400.0, 0.0), 1);
        assert!(h.app.mesh.edges()[split.0].hidden && h.app.mesh.faces().len() == 3, "Shift hides");
        h.modifiers = Modifiers::NONE;
        h.clicks(DVec3::new(300.0, 400.0, 0.0), 1);
        assert_eq!(h.app.mesh.edges().len(), 10, "a hidden edge is not picked (ERASE-004)");
        h.app.unhide_all();
        assert!(!h.app.mesh.edges()[split.0].hidden, "ERASE-006");
        assert_eq!(h.app.steps.names().0, Some("Unhide"));
        h.modifiers = Modifiers::CTRL;
        h.clicks(DVec3::new(300.0, 400.0, 0.0), 1);
        assert!(h.app.mesh.edges()[split.0].soft, "Ctrl softens");
        h.modifiers = Modifiers::NONE;
        h.clicks(DVec3::new(300.0, 400.0, 0.0), 1);
        assert!(h.app.mesh.edges()[split.0].soft, "the plain Eraser does not see softened edges (ERASE-004)");
        h.modifiers = Modifiers::ALT;
        h.clicks(DVec3::new(300.0, 400.0, 0.0), 1);
        assert!(!h.app.mesh.edges()[split.0].soft, "Alt unsoftens");
        // Esc drops marked edges.
        h.modifiers = Modifiers::NONE;
        let pos = h.app.to_screen(DVec3::new(600.0, 400.0, 0.0)).unwrap();
        h.button(PointerButton::Primary, pos, true);
        h.key(Key::Escape, Modifiers::NONE);
        h.button(PointerButton::Primary, pos, false);
        assert_eq!(h.app.mesh.faces().len(), 3);
    }

    // UNDO-001, UNDO-003, UNDO-005
    #[test]
    fn undo_001_line_segments_are_steps_and_amends_change_them() {
        let mut h = Harness::new();
        h.line();
        h.click_at(DVec3::ZERO);
        h.click_at(DVec3::new(1000.0, 3.0, 0.0));
        let one = h.app.mesh.clone();
        h.click_at(DVec3::new(1000.0, 800.0, 0.0));
        assert_eq!(h.app.steps.names(), (Some("Line"), None));
        h.type_text("500");
        h.key(Key::Enter, Modifiers::NONE);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.mesh, one, "the amended segment was one step");
        assert_eq!(h.app.line.start, None, "undo ends the line");
        assert_eq!(h.app.steps.names(), (Some("Line"), Some("Line")));
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.mesh, Mesh::new());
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
        assert_eq!(h.app.mesh.faces().len(), 1);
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
        let (lo, hi) = h.app.mesh.bounds().unwrap();
        assert!(lo.distance(DVec3::new(-1000.0, -500.0, 0.0)) < 1e-6 && hi.distance(DVec3::new(1000.0, 500.0, 0.0)) < 1e-6, "{lo} {hi}");
        assert_eq!(h.app.mesh.faces().len(), 1);
        h.type_text("500,500");
        h.key(Key::Enter, Modifiers::NONE);
        assert_eq!(h.app.steps.names(), (Some("Rectangle"), None));
        assert!(h.app.mesh.bounds().unwrap().1.distance(DVec3::new(250.0, 250.0, 0.0)) < 1e-6);
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.mesh, Mesh::new(), "the amended rectangle was one step");
    }

    // SHAPE-002, SHAPE-009
    #[test]
    fn shape_009_shapes_drawn_on_faces_split_them_in_their_plane() {
        let mut h = Harness::new();
        h.app.camera.set_view(StandardView::Top);
        h.key(Key::R, Modifiers::NONE);
        h.click_at(DVec3::new(-1000.0, -1000.0, 0.0));
        h.click_at(DVec3::new(1000.0, 1000.0, 0.0));
        assert_eq!(h.app.mesh.faces().len(), 1);
        h.key(Key::C, Modifiers::NONE);
        h.click_at(DVec3::new(30.0, 40.0, 0.0));
        h.click_at(DVec3::new(530.0, 40.0, 0.0));
        assert_eq!(h.app.mesh.faces().len(), 2);
        assert!(h.app.mesh.faces().iter().any(|f| f.holes.len() == 1 && f.holes[0].len() == 24));
        assert_eq!(h.app.steps.names().0, Some("Circle"));
        // A circle started on an upright face lies in its plane.
        let mut h = Harness::front();
        let wall = [(-1000.0, -1000.0), (1000.0, -1000.0), (1000.0, 1000.0), (-1000.0, 1000.0), (-1000.0, -1000.0)];
        h.app.mesh.add_polyline(&wall.map(|(x, z)| DVec3::new(x, 0.0, z)), None);
        h.app.mesh_changed();
        h.key(Key::C, Modifiers::NONE);
        h.click_at(DVec3::new(30.0, 0.0, 40.0));
        h.click_at(DVec3::new(330.0, 0.0, 40.0));
        let curve = &h.app.mesh.curves()[0];
        assert!(curve.normal.cross(DVec3::Y).length() < 1e-9, "{curve:?}");
        assert!(h.app.mesh.vertices().iter().all(|v| v.pos.y.abs() < 1e-6));
        assert_eq!(h.app.mesh.faces().len(), 2);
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
        let c = &h.app.mesh.curves()[0];
        assert!(c.normal.cross(DVec3::Z).length() < 1e-9 && (c.sweep - 4.0 * (400.0f64 / 500.0).atan()).abs() < 1e-3, "{c:?}");
        assert!(h.app.mesh.vertices().iter().all(|v| v.pos.z.abs() < 1e-6));
    }

    /// A 1000 × 800 mm rectangle at the origin and a 1000 mm high box beside it, seen from the iso view.
    fn pushpull_scene(h: &mut Harness) -> Mesh {
        for x in [0.0, 2000.0] {
            let p = [(0.0, 0.0), (1000.0, 0.0), (1000.0, 800.0), (0.0, 800.0), (0.0, 0.0)];
            h.app.mesh.add_polyline(&p.map(|(a, b)| DVec3::new(x + a, b, 0.0)), None);
        }
        assert!(h.app.mesh.push_pull(sketchy_core::mesh::FaceId(1), 1000.0, false));
        h.app.mesh_changed();
        h.app.run(Action::ZoomExtents);
        h.frame(vec![]);
        h.key(Key::P, Modifiers::NONE);
        h.app.mesh.clone()
    }

    fn has_vertex(h: &Harness, p: DVec3) -> bool {
        h.app.mesh.vertices().iter().any(|v| v.pos.distance(p) < 1e-6)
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
        assert_eq!(h.app.mesh, before, "PUSH-010");
        h.click_at(DVec3::new(500.0, 400.0, 0.0));
        // On the box's front face, level with the point under the cursor.
        h.hover(DVec3::new(2500.0, 0.0, 600.0));
        assert_eq!(h.app.inference.as_ref().unwrap().kind, Kind::OnFace);
        assert!(h.app.measurement().1.ends_with("600 mm"), "{:?}", h.app.measurement());
        h.hover(DVec3::new(2000.0, 0.0, 1000.0));
        assert_eq!(h.app.inference.as_ref().unwrap().kind, Kind::Endpoint);
        assert_eq!(h.app.measurement(), ("Distance", "1000 mm".to_owned()));
        assert_eq!(h.app.mesh, before, "the preview leaves the model alone");
        h.click_at(DVec3::new(2000.0, 0.0, 1000.0));
        assert!(has_vertex(&h, DVec3::new(0.0, 0.0, 1000.0)) && h.app.mesh.faces().len() == 12);
        h.type_text("1500");
        h.key(Key::Enter, Modifiers::NONE);
        assert!(has_vertex(&h, DVec3::new(0.0, 0.0, 1500.0)) && !has_vertex(&h, DVec3::new(0.0, 0.0, 1000.0)));
        assert_eq!(h.app.steps.names(), (Some("Push/Pull"), None));
        h.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(h.app.mesh, before, "the amended push was one step");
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
        assert_eq!(h.app.mesh.faces().len(), before.faces().len() + 5, "the top stays, with a new top and four sides");
        assert!((h.app.mesh.bounds().unwrap().1.z - 1400.0).abs() < 1.0);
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
        assert_eq!(h.app.mesh.bounds().unwrap().1.z, 1300.0);
        h.clicks(DVec3::new(500.0, 400.0, 0.0), 2);
        assert!(has_vertex(&h, DVec3::new(0.0, 0.0, 300.0)), "the rectangle is pulled 300 mm too");
        assert_eq!(h.app.mesh.faces().len(), 12);
        h.key(Key::Z, Modifiers::COMMAND);
        assert!(!has_vertex(&h, DVec3::new(0.0, 0.0, 300.0)) && h.app.mesh.bounds().unwrap().1.z == 1300.0, "one step");
    }
}
