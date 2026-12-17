//! The window's panels (modeler-ux.md, Screen) and the viewport's navigation input.

use egui::{Key, Modifiers, PointerButton, Pos2, Rect, Sense, Vec2};
use glam::{DVec2, DVec3};
use sketchy_core::camera::{Camera, StandardView};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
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
    &[("L", "Line", "L", None)],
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
        }
    }
}

/// The status bar hint for a tool.
pub fn hint(tool: Tool) -> &'static str {
    match tool {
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
        let r = self.viewport;
        DVec2::new(
            ((p.x - r.left()) / r.width() * 2.0 - 1.0) as f64,
            (1.0 - (p.y - r.top()) / r.height() * 2.0) as f64,
        )
    }

    fn point_under(&self, p: Pos2) -> DVec3 {
        self.camera.point_under(self.ndc(p), self.aspect())
    }

    /// Records the camera for Previous before a navigation changes it.
    fn remember(&mut self) {
        // Unbounded: a camera is 80 bytes, so even a long session stays small.
        self.history.push(self.camera);
    }

    pub fn run(&mut self, action: Action) {
        match action {
            Action::Tool(t) => self.tool = t,
            Action::ZoomExtents => {
                self.remember();
                // The model has no geometry yet, so its extents are the empty model's.
                self.camera.zoom_extents(None, self.aspect());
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
        let keys: Vec<(Key, Modifiers)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
                .collect()
        });
        for (key, m) in keys {
            if m.ctrl || m.command || m.alt {
                continue;
            }
            let action = match (key, m.shift) {
                (Key::Space, false) => Action::Tool(Tool::Select),
                (Key::O, false) => Action::Tool(Tool::Orbit),
                (Key::H, false) => Action::Tool(Tool::Pan),
                (Key::Z, false) => Action::Tool(Tool::Zoom),
                (Key::Z, true) => Action::ZoomExtents,
                _ => continue,
            };
            self.run(action);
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
            _ => ("", String::new()),
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(hint(self.tool));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (label, value) = self.measurement();
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.add_sized([110.0, 16.0], egui::Label::new(value));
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
        let primary = response.dragged_by(PointerButton::Primary) && self.tool != Tool::Select;
        let started = response.drag_started_by(PointerButton::Middle)
            || response.drag_started_by(PointerButton::Primary) && self.tool != Tool::Select;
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
}
