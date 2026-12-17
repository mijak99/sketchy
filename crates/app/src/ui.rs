//! The window's panels (modeler-ux.md, Screen) and the viewport's navigation input.

use egui::{Color32, Key, Modifiers, PointerButton, Pos2, Rect, Sense, Stroke, Vec2};
use glam::{DVec2, DVec3};
use sketchy_core::camera::{Camera, StandardView};
use sketchy_core::inference::{Arrow, DWELL, Engine, Inference, Kind, MeshIndex, Probe, pick};
use sketchy_core::mesh::Mesh;
use sketchy_core::units::{format_length, parse_length};

use crate::line::LineTool;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Line,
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
    &[("S", "Select", "Space", Some(Action::Tool(Tool::Select))), ("La", "Lasso", "Shift+Space", None)],
    &[("B", "Paint Bucket", "B", None), ("E", "Eraser", "E", None)],
    &[("G", "Make Component", "G", None)],
    &[("L", "Line", "L", Some(Action::Tool(Tool::Line)))],
    &[("R", "Rectangle", "R", None), ("RR", "Rotated Rectangle", "", None)],
    &[("C", "Circle", "C", None), ("Po", "Polygon", "", None)],
    &[("A", "Arc", "", None), ("2A", "2 Point Arc", "A", None)],
    &[("M", "Move", "M", None), ("P", "Push/Pull", "P", None)],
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
    /// The cursor's inference while a drawing tool is active.
    inference: Option<Inference>,
    /// Shift or Alt was down in the last frame.
    lock_held: bool,
    /// Text typed into the Measurements box, and whether it failed to apply.
    typed: String,
    typed_bad: bool,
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
            inference: None,
            lock_held: false,
            typed: String::new(),
            typed_bad: false,
        }
    }
}

/// The status bar hint for a tool.
pub fn hint(tool: Tool) -> &'static str {
    match tool {
        Tool::Line => "Select start point.",
        Tool::Select => "Select objects. Shift to extend select. Drag mouse to select multiple.",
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

    /// Call after every change to `mesh`.
    pub fn mesh_changed(&mut self) {
        self.index = MeshIndex::new(&self.mesh);
        self.mesh_version += 1;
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
            t => hint(t),
        }
    }

    /// The Line tool's click at `p`.
    fn line_click(&mut self, p: DVec3) {
        if self.line.click(&mut self.mesh, p) {
            self.mesh_changed();
        }
        self.line_moved();
    }

    /// After the line's start point moves: the inference follows it, freed of locks.
    fn line_moved(&mut self) {
        self.engine.reference = self.line.start;
        self.engine.clear_locks();
    }

    /// Enter in the Measurements box: applies the typed value to the active tool.
    fn apply_typed(&mut self) {
        let toward = self.inference.as_ref().map(|i| i.point).or(self.line.start).unwrap_or_default();
        let applied = match parse_length(&self.typed) {
            Some(length) => self.line.typed(&mut self.mesh, length, toward),
            None => false,
        };
        if applied {
            self.mesh_changed();
            self.line_moved();
            self.typed.clear();
        }
        self.typed_bad = !applied;
    }

    /// Esc: cancels the operation in progress.
    fn escape(&mut self) {
        self.line.escape();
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
                            ui.label("No Selection");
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
                egui::Event::Text(t) if self.tool == Tool::Line => {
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
                        _ if typing || repeat || m.ctrl || m.command || m.alt => {}
                        _ if arrow.is_some() && self.tool == Tool::Line => {
                            let toward = self.inference.as_ref().map_or(DVec3::ZERO, |i| i.point);
                            self.engine.arrow(arrow.expect("matched"), toward);
                        }
                        _ => {
                            let action = match (key, m.shift) {
                                (Key::Space, false) => Action::Tool(Tool::Select),
                                (Key::L, false) => Action::Tool(Tool::Line),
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
                    "Edit" => {
                        ui.add_enabled(false, egui::Button::new("Undo").shortcut_text("Ctrl+Z"));
                        ui.add_enabled(false, egui::Button::new("Redo").shortcut_text("Ctrl+Y"));
                    }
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
        if self.tool == Tool::Line {
            self.line_input(ui, &response, latest, mods, time);
        }
    }

    /// The Line tool's pointer input, and its inference drawn at the cursor.
    fn line_input(&mut self, ui: &egui::Ui, response: &egui::Response, pointer: Option<Pos2>, mods: Modifiers, time: f64) {
        // Off the viewport the last inference stays, for a value typed in the meantime.
        let Some(pos) = pointer.filter(|p| self.viewport.contains(*p)) else { return };
        // Hovering still for a moment sets the references (INF-005, INF-006).
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(DWELL));
        let mut inf = self.engine.infer(&self.mesh, &self.index, &probe(&self.camera, self.viewport, pos), time);
        // Shift, or Alt in the Line tool except on macOS, locks the inference while held (INF-010).
        let held = mods.shift || mods.alt && !cfg!(target_os = "macos");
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
        if pressed || response.drag_stopped_by(PointerButton::Primary) && self.line.start.is_some() {
            self.line_click(inf.point);
            inf = self.engine.infer(&self.mesh, &self.index, &probe(&self.camera, self.viewport, pos), time);
        }
        self.draw_inference(ui.painter(), &inf, pos);
        // The status bar is laid out before the viewport: show it the new length.
        if self.inference.as_ref() != Some(&inf) {
            ui.ctx().request_repaint();
        }
        self.inference = Some(inf);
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
        if let Some(s) = self.line.start
            && let (Some(a), Some(b)) = (self.to_screen(s), self.to_screen(inf.point))
        {
            painter.line_segment([a, b], Stroke::new(width, segment_colour(s, inf)));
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
            self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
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
}
