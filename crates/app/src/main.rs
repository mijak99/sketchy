//! sketchy: the app shell. `sketchy --screenshot <file.png>` renders one frame
//! offscreen and saves it instead of opening a window.

mod axes;
mod guides;
mod icons;
mod line;
mod offset;
mod pushpull;
mod render;
mod shapes;
mod transform;
mod ui;

use std::sync::Arc;
use std::time::Instant;

use egui_wgpu::wgpu;
use egui_winit::winit;
use render::{Frame, Renderer};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

async fn device(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        })
        .await
        .expect("no graphics adapter");
    let (device, queue) = adapter.request_device(&Default::default()).await.expect("no graphics device");
    (adapter, device, queue)
}

struct Running {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
    input: egui_winit::State,
    title: String,
}

#[derive(Default)]
struct Shell {
    app: ui::App,
    ctx: egui::Context,
    running: Option<Running>,
    /// When egui next wants a frame.
    repaint_at: Option<Instant>,
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title(self.app.title())
            .with_inner_size(winit::dpi::LogicalSize::new(1400.0, 900.0));
        let window = Arc::new(event_loop.create_window(attributes).expect("cannot open a window"));
        let display = Box::new(event_loop.owned_display_handle());
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(display));
        let surface = instance.create_surface(window.clone()).expect("cannot draw to the window");
        let (adapter, device, queue) = pollster::block_on(device(&instance, Some(&surface)));
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .expect("window surface unsupported");
        let caps = surface.get_capabilities(&adapter);
        config.format = caps.formats.iter().copied().find(|f| f.is_srgb()).unwrap_or(config.format);
        surface.configure(&device, &config);
        let renderer = Renderer::new(&device, config.format);
        let input = egui_winit::State::new(self.ctx.clone(), egui::ViewportId::ROOT, &window, Some(window.scale_factor() as f32), None, None);
        let title = self.app.title();
        self.running = Some(Running { window, surface, config, device, queue, renderer, input, title });
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(r) = self.running.as_mut() else { return };
        let response = r.input.on_window_event(&r.window, &event);
        match event {
            // Asks to save changes first; the frame then closes the window (FILE-003).
            WindowEvent::CloseRequested => {
                self.app.request(ui::Then::Exit);
                r.window.request_redraw();
            }
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                r.config.width = size.width;
                r.config.height = size.height;
                r.surface.configure(&r.device, &r.config);
                r.window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                let texture = match r.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
                    wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                        r.surface.configure(&r.device, &r.config);
                        r.window.request_redraw();
                        return;
                    }
                    wgpu::CurrentSurfaceTexture::Timeout => {
                        r.window.request_redraw();
                        return;
                    }
                    // Hidden: the next window event redraws.
                    _ => return,
                };
                let input = r.input.take_egui_input(&r.window);
                let output = self.ctx.run_ui(input, |ui| self.app.ui(ui));
                r.input.handle_platform_output(&r.window, output.platform_output.clone());
                let title = self.app.title();
                if title != r.title {
                    r.window.set_title(&title);
                    r.title = title;
                }
                if output.viewport_output.values().any(|v| v.commands.contains(&egui::ViewportCommand::Close)) {
                    event_loop.exit();
                }
                let delay = output.viewport_output.values().map(|v| v.repaint_delay).min();
                self.repaint_at = delay.and_then(|d| Instant::now().checked_add(d));
                let view = texture.texture.create_view(&Default::default());
                let frame = Frame {
                    size: [r.config.width, r.config.height],
                    pixels_per_point: output.pixels_per_point,
                    viewport: self.app.viewport,
                    camera: &self.app.camera,
                    show_axes: self.app.show_axes,
                    model: &self.app.model,
                    placements: &self.app.placements,
                    context: &self.app.path,
                    selection: &self.app.selection,
                    document: self.app.document,
                    section: self.app.model.active_plane(&self.app.placements),
                };
                r.renderer.render(&r.device, &r.queue, &view, &self.ctx, output, &frame);
                r.window.pre_present_notify();
                r.queue.present(texture);
            }
            _ => {}
        }
        if response.repaint {
            r.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        match (self.repaint_at, &self.running) {
            (Some(t), Some(r)) if t <= Instant::now() => {
                self.repaint_at = None;
                r.window.request_redraw();
                event_loop.set_control_flow(ControlFlow::Wait);
            }
            (Some(t), _) => event_loop.set_control_flow(ControlFlow::WaitUntil(t)),
            _ => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }
}

/// Renders the window at 1400 x 900 into a PNG, after a frame for each list of input events.
fn screenshot(path: &str, app: &mut ui::App, frames: Vec<Vec<egui::Event>>) {
    let (w, h) = (1400u32, 900u32);
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let (_, device, queue) = pollster::block_on(device(&instance, None));
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screenshot"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mut renderer = Renderer::new(&device, format);
    let ctx = egui::Context::default();
    let input = |events, time| egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32))),
        events,
        time: Some(time),
        ..Default::default()
    };
    // The first pass sizes the panels; the next lay out with those sizes.
    let mut textures = egui::TexturesDelta::default();
    let mut output = ctx.run_ui(input(vec![], 0.0), |ui| app.ui(ui));
    for (i, events) in std::iter::once(vec![]).chain(frames).enumerate() {
        textures.append(std::mem::take(&mut output.textures_delta));
        output = ctx.run_ui(input(events, 0.1 * (i + 1) as f64), |ui| app.ui(ui));
    }
    textures.append(std::mem::take(&mut output.textures_delta));
    output.textures_delta = textures;
    let frame = Frame {
        size: [w, h],
        pixels_per_point: 1.0,
        viewport: app.viewport,
        camera: &app.camera,
        show_axes: app.show_axes,
        model: &app.model,
        placements: &app.placements,
        context: &app.path,
        selection: &app.selection,
        document: app.document,
        section: app.model.active_plane(&app.placements),
    };
    renderer.render(&device, &queue, &texture.create_view(&Default::default()), &ctx, output, &frame);

    let row = (w * 4).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (row * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("cannot read the screenshot"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("GPU did not finish");
    let data = buffer.slice(..).get_mapped_range().expect("screenshot buffer is mapped");
    let pixels: Vec<u8> = data.chunks(row as usize).flat_map(|r| &r[..(w * 4) as usize]).copied().collect();
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("cannot create the screenshot file"));
    let mut png = png::Encoder::new(file, w, h);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header().and_then(|mut w| w.write_image_data(&pixels)).expect("cannot write the screenshot");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let [_, flag, path] = args.as_slice()
        && flag == "--screenshot"
    {
        return screenshot(path, &mut ui::App::default(), vec![]);
    }
    let event_loop = EventLoop::new().expect("no event loop");
    event_loop.run_app(&mut Shell::default()).expect("event loop failed");
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton};
    use glam::dvec3;

    /// Draws a rectangle with the Line tool, then starts a line along the red axis, and saves the
    /// window to target/line-tool.png for a look against modeler-ux.md.
    #[test]
    #[ignore = "needs a GPU; writes target/line-tool.png"]
    fn line_tool_screenshot() {
        const OUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/line-tool.png");
        let mut app = ui::App::default();
        // Lay out once so the viewport is known, then aim at model points.
        screenshot(OUT, &mut app, vec![]);
        let key = |key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        let mut frames = vec![vec![key(Key::L)]];
        let corners = [dvec3(0.0, 0.0, 0.0), dvec3(1500.0, 0.0, 0.0), dvec3(1500.0, 1000.0, 0.0), dvec3(0.0, 1000.0, 0.0)];
        for p in corners.iter().chain([&corners[0], &corners[2]]) {
            let pos = app.to_screen(*p).expect("in view");
            frames.push(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let button = Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                frames.push(vec![Event::PointerMoved(pos), button]);
            }
        }
        frames.push(vec![Event::PointerMoved(app.to_screen(dvec3(1505.0, 497.0, 0.0)).expect("in view"))]);
        // One more frame, as the repaint the inference asks for.
        frames.push(vec![]);
        screenshot(OUT, &mut app, frames);
        assert_eq!(app.work.mesh.faces().len(), 1);
    }

    /// Two faces, one selected with its edges, a softened and a hidden edge, and a crossing box
    /// being dragged; saves the window to target/select.png for a look against modeler-ux.md.
    #[test]
    #[ignore = "needs a GPU; writes target/select.png"]
    fn select_screenshot() {
        use sketchy_core::mesh::{EdgeId, FaceId};
        use sketchy_core::select::{Entity, with_neighbours};
        const OUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/select.png");
        let mut app = ui::App::default();
        screenshot(OUT, &mut app, vec![]);
        let p = [(0.0, 0.0), (3000.0, 0.0), (3000.0, 2000.0), (0.0, 2000.0)].map(|(x, y)| dvec3(x, y, 0.0));
        for i in 0..4 {
            app.work.mesh.add_edge(p[i], p[(i + 1) % 4]);
        }
        app.work.mesh.add_edge(dvec3(1500.0, 0.0, 0.0), dvec3(1500.0, 2000.0, 0.0));
        // A wall on the right half's far side, its shared edge softened, and a hidden edge across the left half.
        for (a, b) in [((1500.0, 2000.0, 0.0), (1500.0, 2000.0, 1500.0)), ((1500.0, 2000.0, 1500.0), (3000.0, 2000.0, 1500.0)), ((3000.0, 2000.0, 1500.0), (3000.0, 2000.0, 0.0))] {
            app.work.mesh.add_edge(dvec3(a.0, a.1, a.2), dvec3(b.0, b.1, b.2));
        }
        app.work.mesh.add_edge(dvec3(0.0, 1000.0, 0.0), dvec3(1500.0, 1000.0, 0.0));
        let find = |m: &sketchy_core::mesh::Mesh, a: glam::DVec3, b: glam::DVec3| {
            EdgeId(m.edges().iter().position(|e| e.ends.map(|v| m.pos(v)) == [a, b] || e.ends.map(|v| m.pos(v)) == [b, a]).unwrap())
        };
        let soft = find(&app.work.mesh, dvec3(1500.0, 2000.0, 0.0), dvec3(3000.0, 2000.0, 0.0));
        let hidden = find(&app.work.mesh, dvec3(0.0, 1000.0, 0.0), dvec3(1500.0, 1000.0, 0.0));
        app.work.mesh.set_soft(soft, true);
        app.work.mesh.set_hidden(hidden, true);
        app.mesh_changed();
        assert_eq!(app.work.mesh.faces().len(), 4);
        let left = (0..4).map(FaceId).find(|&f| app.work.mesh.faces()[f.0].outer.iter().all(|h| app.work.mesh.pos(h.from).x <= 1500.0 && app.work.mesh.pos(h.from).y <= 1000.0)).unwrap();
        app.selection = with_neighbours(&app.work.mesh, Entity::Face(left)).into_iter().collect();
        let (a, b) = (app.to_screen(dvec3(2800.0, 300.0, 0.0)).unwrap(), app.to_screen(dvec3(2000.0, 1200.0, 0.0)).unwrap());
        let press = egui::Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE };
        let frames = vec![vec![Event::PointerMoved(a)], vec![press], vec![Event::PointerMoved(a.lerp(b, 0.5))], vec![Event::PointerMoved(b)]];
        let selected = app.selection.clone();
        screenshot(OUT, &mut app, frames);
        assert_eq!(app.selection, selected, "the box only selects on release");
    }
    /// A rectangle with a circle on it, a 2 Point Arc, a 5-sided circle and a circle being drawn; saves the window to target/shapes.png for a look against modeler-ux.md.
    #[test]
    #[ignore = "needs a GPU; writes target/shapes.png"]
    fn shapes_screenshot() {
        const OUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/shapes.png");
        let mut app = ui::App::default();
        screenshot(OUT, &mut app, vec![]);
        // Pressed and released, or egui takes the next press of the same key for a repeat.
        let key = |key| [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }).to_vec();
        let mut frames = Vec::new();
        let click = |frames: &mut Vec<Vec<Event>>, p: glam::DVec3| {
            let pos = app.to_screen(p).expect("in view");
            frames.push(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let button = Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                frames.push(vec![Event::PointerMoved(pos), button]);
            }
        };
        frames.push(key(Key::R));
        click(&mut frames, dvec3(0.0, 0.0, 0.0));
        click(&mut frames, dvec3(2000.0, 1500.0, 0.0));
        frames.push(key(Key::C));
        click(&mut frames, dvec3(1000.0, 750.0, 0.0));
        click(&mut frames, dvec3(1500.0, 750.0, 0.0));
        frames.push(key(Key::A));
        click(&mut frames, dvec3(-1500.0, 0.0, 0.0));
        click(&mut frames, dvec3(-500.0, 0.0, 0.0));
        click(&mut frames, dvec3(-1000.0, 400.0, 0.0));
        frames.push(key(Key::C));
        frames.push("5s".chars().map(|c| Event::Text(c.to_string())).collect());
        frames.push(key(Key::Enter));
        click(&mut frames, dvec3(-1000.0, 1500.0, 0.0));
        click(&mut frames, dvec3(-600.0, 1500.0, 0.0));
        // A circle being drawn: its preview follows the cursor.
        click(&mut frames, dvec3(500.0, -2000.0, 0.0));
        frames.push(vec![Event::PointerMoved(app.to_screen(dvec3(1000.0, -1700.0, 0.0)).expect("in view"))]);
        frames.push(vec![]);
        screenshot(OUT, &mut app, frames);
        assert_eq!(app.work.mesh.curves().len(), 3);
    }

    /// A box pulled from a rectangle by a typed distance, a cylinder double-clicked up from a circle
    /// on its top, a window pushed through its front and its right side being pulled; saves the window to
    /// target/push-pull.png for a look against modeler-ux.md.
    #[test]
    #[ignore = "needs a GPU; writes target/push-pull.png"]
    fn push_pull_screenshot() {
        const OUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/push-pull.png");
        let mut app = ui::App::default();
        screenshot(OUT, &mut app, vec![]);
        let key = |key| [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }).to_vec();
        let typed = |s: &str| s.chars().map(|c| Event::Text(c.to_string())).collect::<Vec<_>>();
        let mut frames = Vec::new();
        let press = |frames: &mut Vec<Vec<Event>>, pos| {
            for pressed in [true, false] {
                frames.push(vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
            }
        };
        let click = |frames: &mut Vec<Vec<Event>>, p: glam::DVec3| {
            let pos = app.to_screen(p).expect("in view");
            frames.push(vec![Event::PointerMoved(pos)]);
            press(frames, pos);
        };
        frames.push(key(Key::R));
        click(&mut frames, dvec3(0.0, 0.0, 0.0));
        click(&mut frames, dvec3(2000.0, 1500.0, 0.0));
        frames.push(key(Key::P));
        click(&mut frames, dvec3(1000.0, 750.0, 0.0));
        frames.push(typed("1000"));
        frames.push(key(Key::Enter));
        frames.push(key(Key::C));
        click(&mut frames, dvec3(1000.0, 750.0, 1000.0));
        click(&mut frames, dvec3(1400.0, 750.0, 1000.0));
        frames.push(key(Key::P));
        // A double-click on the circle repeats 1000 mm.
        click(&mut frames, dvec3(1000.0, 750.0, 1000.0));
        press(&mut frames, app.to_screen(dvec3(1000.0, 750.0, 1000.0)).expect("in view"));
        frames.push(key(Key::R));
        click(&mut frames, dvec3(300.0, 0.0, 200.0));
        click(&mut frames, dvec3(800.0, 0.0, 700.0));
        frames.push(key(Key::P));
        click(&mut frames, dvec3(550.0, 0.0, 450.0));
        frames.push(vec![Event::PointerMoved(app.to_screen(dvec3(550.0, 500.0, 450.0)).expect("in view"))]);
        frames.push(typed("1500"));
        frames.push(key(Key::Enter));
        // The right side being pulled out.
        click(&mut frames, dvec3(2000.0, 750.0, 500.0));
        frames.push(vec![Event::PointerMoved(app.to_screen(dvec3(2600.0, 750.0, 500.0)).expect("in view"))]);
        frames.push(vec![]);
        screenshot(OUT, &mut app, frames);
        assert!(app.work.mesh.edges().iter().any(|e| e.soft), "the cylinder's sides are smooth");
    }

    /// A box being copied with Move, a box being rotated with its protractor, and a box with its
    /// Scale grips; saves target/move.png, target/rotate.png and target/scale.png for a look
    /// against modeler-ux.md.
    #[test]
    #[ignore = "needs a GPU; writes target/move.png, target/rotate.png and target/scale.png"]
    fn transform_screenshots() {
        use sketchy_core::mesh::FaceId;
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/");
        let key = |key, modifiers| [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }).to_vec();
        for (name, tool) in [("move.png", Key::M), ("rotate.png", Key::Q), ("scale.png", Key::S)] {
            let out = format!("{dir}{name}");
            let mut app = ui::App::default();
            let p = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (0.0, 1000.0), (0.0, 0.0)];
            app.work.mesh.add_polyline(&p.map(|(x, y)| dvec3(x, y, 0.0)), None);
            app.work.mesh.push_pull(FaceId(0), 1000.0, false);
            app.mesh_changed();
            screenshot(&out, &mut app, vec![]);
            app.selection = sketchy_core::select::all(&app.work.mesh);
            let at = |p| app.to_screen(p).expect("in view");
            let press = |pos| [true, false].map(|pressed| vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]).to_vec();
            let mut frames = vec![key(tool, Modifiers::NONE)];
            match tool {
                Key::M => {
                    frames.push(vec![Event::PointerMoved(at(dvec3(2000.0, 0.0, 0.0)))]);
                    frames.extend([vec![Event::ModifiersChanged(Modifiers::CTRL)], vec![Event::ModifiersChanged(Modifiers::NONE)]]);
                    frames.extend(press(at(dvec3(2000.0, 0.0, 0.0))));
                    frames.push(vec![Event::PointerMoved(at(dvec3(3200.0, 0.0, 0.0)))]);
                }
                Key::Q => {
                    frames.push(vec![Event::PointerMoved(at(dvec3(0.0, 0.0, 0.0)))]);
                    frames.extend(press(at(dvec3(0.0, 0.0, 0.0))));
                    frames.extend(press(at(dvec3(2000.0, 0.0, 0.0))));
                    frames.push(vec![Event::PointerMoved(at(dvec3(1000.0, 1700.0, 0.0)))]);
                }
                _ => frames.push(vec![Event::PointerMoved(at(dvec3(2000.0, 1000.0, 1000.0)))]),
            }
            frames.push(vec![]);
            screenshot(&out, &mut app, frames);
        }
    }

    /// A box component with a turned copy and a flat group beside them, the Outliner open: saves
    /// target/groups.png with the group selected, and target/group-edit.png with the copy open for
    /// editing and the rest faded, for a look against modeler-ux.md.
    #[test]
    #[ignore = "needs a GPU; writes target/groups.png and target/group-edit.png"]
    fn groups_screenshots() {
        use sketchy_core::mesh::FaceId;
        use sketchy_core::select::{Entity, Selection, connected};
        use sketchy_core::transform::Items;
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/");
        for (name, edit) in [("groups.png", false), ("group-edit.png", true)] {
            let out = format!("{dir}{name}");
            let mut app = ui::App::default();
            let p = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (0.0, 1000.0), (0.0, 0.0)];
            app.work.mesh.add_polyline(&p.map(|(x, y)| dvec3(x, y, 0.0)), None);
            app.work.mesh.push_pull(FaceId(0), 1000.0, false);
            let q = [(0.0, -2500.0), (1500.0, -2500.0), (1500.0, -1500.0), (0.0, -1500.0), (0.0, -2500.0)];
            app.work.mesh.add_polyline(&q.map(|(x, y)| dvec3(x, y, 0.0)), None);
            app.mesh_changed();
            let m = &app.work.mesh;
            let top = (0..m.faces().len()).find(|&f| m.faces()[f].outer.iter().all(|h| m.pos(h.from).z == 1000.0)).expect("the box's top");
            app.selection = connected(m, Entity::Face(FaceId(top))).into_iter().collect();
            app.make("Box".into(), false);
            app.selection = sketchy_core::select::all(&app.work.mesh);
            app.make("Group".into(), true);
            let turned = glam::DAffine3::from_translation(dvec3(3500.0, 0.0, 0.0)) * glam::DAffine3::from_rotation_z(0.5);
            app.work.transform(&Items { instances: vec![0], ..Default::default() }, &[turned], true, false).expect("instances never bend");
            app.mesh_changed();
            screenshot(&out, &mut app, vec![]);
            app.run(ui::Action::ZoomExtents);
            if edit {
                app.enter(2);
            } else {
                app.selection = Selection::from([Entity::Instance(1)]);
            }
            // The Outliner's header, below Entity Info's lines.
            let header = egui::pos2(1210.0, 176.0 + 17.0 * (app.entity_info().lines().count() - 1) as f32);
            let frames = [true, false].map(|pressed| vec![Event::PointerMoved(header), Event::PointerButton { pos: header, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
            screenshot(&out, &mut app, frames.into_iter().chain([vec![], vec![]]).collect());
            assert_eq!(app.outline().len(), 3);
        }
    }

    /// The File menu open, and the question New asks about changes not saved with the status bar
    /// showing the last save; saves target/file-menu.png and target/save-changes.png for a look
    /// against modeler-ux.md.
    #[test]
    #[ignore = "needs a GPU; writes target/file-menu.png and target/save-changes.png"]
    fn file_screenshots() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/");
        let drawn = || {
            let mut app = ui::App::default();
            let p = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (0.0, 1000.0), (0.0, 0.0)];
            app.work.mesh.add_polyline(&p.map(|(x, y)| dvec3(x, y, 0.0)), None);
            app.mesh_changed();
            app
        };
        let out = format!("{dir}file-menu.png");
        let mut app = drawn();
        screenshot(&out, &mut app, vec![]);
        let at = egui::pos2(18.0, 10.0);
        let click = [true, false].map(|pressed| vec![Event::PointerMoved(at), Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        // More frames, for the menu to size itself and fade in.
        screenshot(&out, &mut app, click.into_iter().chain([vec![], vec![], vec![], vec![]]).collect());

        let out = format!("{dir}save-changes.png");
        let mut app = drawn();
        app.file = Some(std::path::PathBuf::from(format!("{dir}house.sketchy")));
        app.save();
        app.wait();
        app.work.mesh.add_edge(dvec3(0.0, 0.0, 0.0), dvec3(2000.0, 1000.0, 0.0));
        app.mesh_changed();
        app.request(ui::Then::New);
        screenshot(&out, &mut app, vec![vec![]]);
        assert_eq!(app.title(), "house.sketchy* - sketchy");
    }

    /// A box group on the Walls tag cut by an active section plane through its middle, the
    /// Furniture tag hidden, two scenes and their tabs; saves target/sections.png for a look
    /// against modeler-ux.md.
    #[test]
    #[ignore = "needs a GPU; writes target/sections.png"]
    fn sections_screenshot() {
        use sketchy_core::mesh::FaceId;
        use sketchy_core::model::Tag;
        use sketchy_core::section::SectionPlane;
        const OUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/sections.png");
        let mut app = ui::App::default();
        let p = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (0.0, 1000.0), (0.0, 0.0)];
        app.work.mesh.add_polyline(&p.map(|(x, y)| dvec3(x, y, 0.0)), None);
        app.work.mesh.push_pull(FaceId(0), 1000.0, false);
        app.mesh_changed();
        app.selection = sketchy_core::select::all(&app.work.mesh);
        app.make("Group".into(), true);
        app.model.tags.push(Tag { name: "Walls".into(), visible: true });
        app.model.tags.push(Tag { name: "Furniture".into(), visible: false });
        app.set_tag(0, 1);
        let id = app.model.new_id();
        app.work.sections.push(SectionPlane { id, origin: dvec3(0.0, 500.0, 0.0), normal: glam::DVec3::Y });
        app.model.active_section = Some((vec![], id));
        app.mesh_changed();
        app.scene_command("Add Scene");
        app.scene_command("Add Scene");
        screenshot(OUT, &mut app, vec![]);
        app.run(ui::Action::ZoomExtents);
        screenshot(OUT, &mut app, vec![vec![]]);
        assert_eq!(app.model.scenes.len(), 2);
    }

    /// A rectangle with a guide line 400 mm in from an edge and a guide point placed by the Tape
    /// Measure, and a second guide line being placed, then the Protractor under way; saves
    /// target/guides.png and target/protractor.png for a look against modeler-ux.md.
    #[test]
    #[ignore = "needs a GPU; writes target/guides.png and target/protractor.png"]
    fn guides_screenshot() {
        const OUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/guides.png");
        let mut app = ui::App::default();
        let p = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 1500.0), (0.0, 1500.0), (0.0, 0.0)];
        app.work.mesh.add_polyline(&p.map(|(x, y)| dvec3(x, y, 0.0)), None);
        app.mesh_changed();
        screenshot(OUT, &mut app, vec![]);
        let key = |key| [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }).to_vec();
        let tap = || {
            let m = if cfg!(target_os = "macos") { Modifiers::ALT } else { Modifiers::CTRL };
            [vec![Event::ModifiersChanged(m)], vec![Event::ModifiersChanged(Modifiers::NONE)]]
        };
        let mut frames = vec![key(Key::T)];
        let click = |frames: &mut Vec<Vec<Event>>, p: glam::DVec3| {
            let pos = app.to_screen(p).expect("in view");
            frames.push(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frames.push(vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
            }
        };
        click(&mut frames, dvec3(700.0, 0.0, 0.0));
        frames.push(vec![Event::PointerMoved(app.to_screen(dvec3(700.0, 200.0, 0.0)).expect("in view"))]);
        frames.push(vec![Event::Text("400".into())]);
        frames.push(key(Key::Enter));
        frames.extend(tap());
        click(&mut frames, dvec3(1500.0, 1000.0, 0.0));
        frames.extend(tap());
        frames.extend(tap());
        click(&mut frames, dvec3(0.0, 600.0, 0.0));
        frames.push(vec![Event::PointerMoved(app.to_screen(dvec3(-500.0, 700.0, 0.0)).expect("in view"))]);
        frames.push(vec![]);
        screenshot(OUT, &mut app, frames);
        assert_eq!(app.work.guides.len(), 2);

        // The Protractor, its vertex on the rectangle's corner, turning a guide line.
        let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/protractor.png");
        app.run(ui::Action::Tool(ui::Tool::Protractor));
        let mut frames = Vec::new();
        for p in [dvec3(0.0, 0.0, 0.0), dvec3(1000.0, 0.0, 0.0)] {
            let pos = app.to_screen(p).expect("in view");
            for pressed in [true, false] {
                frames.push(vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
            }
        }
        frames.push(vec![Event::PointerMoved(app.to_screen(dvec3(1200.0, 700.0, 0.0)).expect("in view"))]);
        frames.push(vec![]);
        screenshot(out, &mut app, frames);
        assert_eq!(app.measurement().0, "Angle");
    }

    /// The drawing axes placed along a rectangle at an angle, and a line being drawn along the red
    /// one; saves target/axes.png for a look against modeler-ux.md.
    #[test]
    #[ignore = "needs a GPU; writes target/axes.png"]
    fn axes_screenshot() {
        const OUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/axes.png");
        let mut app = ui::App::default();
        let turned = glam::DAffine3::from_translation(dvec3(500.0, 300.0, 0.0)) * glam::DAffine3::from_rotation_z(0.5);
        let p = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (0.0, 1000.0), (0.0, 0.0)].map(|(x, y)| turned.transform_point3(dvec3(x, y, 0.0)));
        app.work.mesh.add_polyline(&p, None);
        app.mesh_changed();
        screenshot(OUT, &mut app, vec![]);
        app.run(ui::Action::Tool(ui::Tool::Axes));
        let click = |app: &ui::App, p: glam::DVec3| {
            let pos = app.to_screen(p).expect("in view");
            [true, false].map(|pressed| vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }])
        };
        let frames = [p[0], p[1], p[3]].iter().flat_map(|&p| click(&app, p)).collect();
        screenshot(OUT, &mut app, frames);
        assert!(app.model.axes.abs_diff_eq(turned, 1e-6), "{:?}", app.model.axes);
        app.run(ui::Action::Tool(ui::Tool::Line));
        let mut frames = click(&app, turned.transform_point3(dvec3(-600.0, -800.0, 0.0))).to_vec();
        frames.push(vec![Event::PointerMoved(app.to_screen(turned.transform_point3(dvec3(900.0, -798.0, 0.0))).expect("in view"))]);
        frames.push(vec![]);
        screenshot(OUT, &mut app, frames);
    }
}
