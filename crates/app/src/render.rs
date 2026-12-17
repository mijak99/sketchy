//! Draws one frame: the 3D viewport (background, model and axes), then egui on top.

use egui_wgpu::wgpu;
use glam::DVec3;
use sketchy_core::camera::Camera;
use sketchy_core::mesh::{FaceId, Mesh};

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Half length of each axis line, in mm.
const AXIS_LENGTH: f32 = 1e7;

pub struct Renderer {
    egui: egui_wgpu::Renderer,
    background: wgpu::RenderPipeline,
    axes: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    axis_vertices: wgpu::Buffer,
    faces: wgpu::RenderPipeline,
    edges: wgpu::RenderPipeline,
    model: Option<Model>,
    depth: Option<(wgpu::TextureView, [u32; 2])>,
}

/// The mesh on the GPU: triangles and edge lines, relative to `origin`.
struct Model {
    version: u64,
    origin: DVec3,
    faces: Option<(wgpu::Buffer, u32)>,
    edges: Option<(wgpu::Buffer, u32)>,
}

/// One frame's input: the egui output and the camera for the viewport.
pub struct Frame<'a> {
    pub size: [u32; 2],
    pub pixels_per_point: f32,
    pub viewport: egui::Rect,
    pub camera: &'a Camera,
    pub show_axes: bool,
    pub mesh: &'a Mesh,
    /// Changes whenever `mesh` does.
    pub mesh_version: u64,
}

/// The mesh as vertex data relative to its bounding box's centre: triangles of position and
/// face normal, and edge lines of position and zero.
fn mesh_vertices(mesh: &Mesh) -> (DVec3, Vec<f32>, Vec<f32>) {
    let origin = mesh.bounds().map_or(DVec3::ZERO, |(lo, hi)| (lo + hi) / 2.0);
    let rel = |v| (mesh.pos(v) - origin).as_vec3().to_array();
    let mut faces = Vec::new();
    for (i, f) in mesh.faces().iter().enumerate() {
        for tri in mesh.triangles(FaceId(i)) {
            for v in tri {
                faces.extend(rel(v));
                faces.extend(f.normal.as_vec3().to_array());
            }
        }
    }
    let mut edges = Vec::new();
    for e in mesh.edges() {
        for v in e.ends {
            edges.extend(rel(v));
            edges.extend([0.0; 3]);
        }
    }
    (origin, faces, edges)
}

fn vertex_buffer(device: &wgpu::Device, label: &str, data: &[f32]) -> Option<(wgpu::Buffer, u32)> {
    if data.is_empty() {
        return None;
    }
    let bytes = as_bytes(data);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.len() as u64,
        usage: wgpu::BufferUsages::VERTEX,
        mapped_at_creation: true,
    });
    buffer.slice(..).get_mapped_range_mut().expect("mapped at creation").copy_from_slice(&bytes);
    buffer.unmap();
    Some((buffer, (data.len() / 6) as u32))
}

fn axis_vertices() -> Vec<f32> {
    let colors = [[0.85, 0.1, 0.1], [0.1, 0.6, 0.1], [0.1, 0.1, 0.85]];
    let mut v = Vec::new();
    for (i, c) in colors.iter().enumerate() {
        for end in [AXIS_LENGTH, -AXIS_LENGTH] {
            for t in [0.0, end] {
                let mut p = [0.0; 3];
                p[i] = t;
                v.extend(p);
                v.extend(c);
            }
        }
    }
    v
}

fn as_bytes(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

impl Renderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene"),
            source: wgpu::ShaderSource::Wgsl(include_str!("scene.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 4 * (16 + 6 * 4),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |entry: &str, topology, buffers: &[Option<wgpu::VertexBufferLayout>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(&format!("{entry}_vs")),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    topology,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(entry != "bg"),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    // Faces sit behind their edges: reverse Z, so nearer is larger.
                    bias: if entry == "face" {
                        wgpu::DepthBiasState { constant: -2, slope_scale: -1.5, clamp: 0.0 }
                    } else {
                        Default::default()
                    },
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(&format!("{entry}_fs")),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let background = pipeline("bg", wgpu::PrimitiveTopology::TriangleList, &[]);
        let layout = [Some(wgpu::VertexBufferLayout {
            array_stride: 24,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
        })];
        let axes = pipeline("axis", wgpu::PrimitiveTopology::LineList, &layout);
        let faces = pipeline("face", wgpu::PrimitiveTopology::TriangleList, &layout);
        let edges = pipeline("edge", wgpu::PrimitiveTopology::LineList, &layout);
        let (axis_vertices, _) = vertex_buffer(device, "axes", &axis_vertices()).expect("axes have vertices");
        let egui = egui_wgpu::Renderer::new(
            device,
            format,
            egui_wgpu::RendererOptions {
                depth_stencil_format: None,
                ..Default::default()
            },
        );
        Self {
            egui,
            background,
            axes,
            uniforms,
            bind_group,
            axis_vertices,
            faces,
            edges,
            model: None,
            depth: None,
        }
    }

    fn write_uniforms(&self, queue: &wgpu::Queue, camera: &Camera, aspect: f64, model_origin: DVec3) {
        let f = camera.forward();
        let half_h = if camera.perspective {
            (camera.fov_deg.to_radians() / 2.0).tan()
        } else {
            camera.view_height(0.0) / 2.0
        };
        let r = camera.right() * half_h * aspect;
        let up = camera.up * half_h;
        let o = -camera.eye;
        let mut u: Vec<f32> = camera.view_proj(aspect).as_mat4().to_cols_array().to_vec();
        let dash = (camera.distance() / 100.0) as f32;
        u.extend([o.x as f32, o.y as f32, o.z as f32, dash]);
        u.extend([f.x as f32, f.y as f32, f.z as f32, 0.0]);
        u.extend([r.x as f32, r.y as f32, r.z as f32, 0.0]);
        u.extend([up.x as f32, up.y as f32, up.z as f32, 0.0]);
        let persp = if camera.perspective { 1.0 } else { 0.0 };
        u.extend([camera.eye.z as f32, persp, 0.0, 0.0]);
        let m = (model_origin - camera.eye).as_vec3();
        u.extend([m.x, m.y, m.z, 0.0]);
        queue.write_buffer(&self.uniforms, 0, &as_bytes(&u));
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        ctx: &egui::Context,
        mut output: egui::FullOutput,
        frame: &Frame,
    ) {
        if self.depth.as_ref().map(|d| d.1) != Some(frame.size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("depth"),
                size: wgpu::Extent3d {
                    width: frame.size[0],
                    height: frame.size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.depth = Some((texture.create_view(&Default::default()), frame.size));
        }
        let ppp = frame.pixels_per_point;
        let vp = frame.viewport;
        let aspect = (vp.width() / vp.height()) as f64;
        if self.model.as_ref().map(|m| m.version) != Some(frame.mesh_version) {
            let (origin, faces, edges) = mesh_vertices(frame.mesh);
            self.model = Some(Model {
                version: frame.mesh_version,
                origin,
                faces: vertex_buffer(device, "faces", &faces),
                edges: vertex_buffer(device, "edges", &edges),
            });
        }
        let model = self.model.as_ref().expect("built above");
        self.write_uniforms(queue, frame.camera, aspect, model.origin);

        for (id, deltas) in output.textures_delta.set.drain() {
            for delta in &deltas {
                self.egui.update_texture(device, queue, id, delta);
            }
        }
        let jobs = ctx.tessellate(output.shapes, ppp);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: frame.size,
            pixels_per_point: ppp,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let user_buffers = self.egui.update_buffers(device, queue, &mut encoder, &jobs, &screen);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("viewport"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth.as_ref().expect("created above").0,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let px = vp * ppp;
        if px.width() >= 1.0 && px.height() >= 1.0 {
            // A quarter-pixel shift keeps lines through the view centre, such as an
            // axis seen edge-on, off pixel boundaries where the rasteriser drops them.
            pass.set_viewport(px.left() + 0.25, px.top() + 0.25, px.width(), px.height(), 0.0, 1.0);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_pipeline(&self.background);
            pass.draw(0..3, 0..1);
            for (pipeline, buffer) in [(&self.faces, &model.faces), (&self.edges, &model.edges)] {
                if let Some((buffer, count)) = buffer {
                    pass.set_pipeline(pipeline);
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.draw(0..*count, 0..1);
                }
            }
            if frame.show_axes {
                pass.set_pipeline(&self.axes);
                pass.set_vertex_buffer(0, self.axis_vertices.slice(..));
                pass.draw(0..12, 0..1);
            }
        }
        drop(pass);

        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            })
            .forget_lifetime();
        self.egui.render(&mut pass, &jobs, &screen);
        drop(pass);

        queue.submit(user_buffers.into_iter().chain([encoder.finish()]));
        for id in output.textures_delta.free.drain() {
            self.egui.free_texture(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // NAV-015
    #[test]
    fn nav_015_model_draws_faces_as_triangles_and_edges_as_lines() {
        let mut m = Mesh::new();
        let square = |m: &mut Mesh, a: f64, b: f64| {
            let p = [(a, a), (b, a), (b, b), (a, b)].map(|(x, y)| DVec3::new(x, y, 500.0));
            for i in 0..4 {
                m.add_edge(p[i], p[(i + 1) % 4]);
            }
        };
        square(&mut m, 0.0, 1000.0);
        square(&mut m, 400.0, 600.0);
        let (origin, faces, edges) = mesh_vertices(&m);
        assert_eq!(origin, DVec3::new(500.0, 500.0, 500.0));
        // The face with a hole is 8 triangles, the face in the hole 2.
        assert_eq!(faces.len() / 6, 3 * 10);
        assert_eq!(edges.len() / 6, 2 * 8);
        let area: f32 = faces
            .chunks(18)
            .map(|t| {
                let p = |i: usize| glam::Vec3::from_slice(&t[i * 6..i * 6 + 3]);
                let n = glam::Vec3::from_slice(&t[3..6]);
                (p(1) - p(0)).cross(p(2) - p(0)).dot(n) / 2.0
            })
            .sum();
        assert!((area - 1e6).abs() < 1.0, "triangles cover both faces, facing their normals: {area}");
    }

    // NAV-001: each axis runs from the origin both ways in its colour; the shader dots the negative half.
    #[test]
    fn axes_run_both_ways_in_red_green_blue() {
        let v = axis_vertices();
        let lines: Vec<&[f32]> = v.chunks(12).collect();
        assert_eq!(lines.len(), 6);
        for (i, line) in lines.iter().enumerate() {
            let (axis, sign) = (i / 2, if i % 2 == 0 { 1.0 } else { -1.0 });
            let (start, end) = (&line[0..6], &line[6..12]);
            assert_eq!(&start[0..3], &[0.0; 3]);
            assert_eq!(end[axis], sign * AXIS_LENGTH);
            let colour = &start[3..6];
            let strongest = (0..3).max_by(|&a, &b| colour[a].total_cmp(&colour[b])).unwrap();
            assert_eq!(strongest, axis, "X red, Y green, Z blue");
        }
    }
}
