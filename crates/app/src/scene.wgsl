// Viewport background (sky, horizon, ground), model faces and edges, and axes. Positions are relative to the eye.

struct Uniforms {
    view_proj: mat4x4<f32>,
    // xyz: the drawing axes' origin relative to the eye; w: dash length of the negative axes.
    origin: vec4<f32>,
    forward: vec4<f32>,
    // xyz: right times the half view width (tangent in perspective, model units in parallel).
    right: vec4<f32>,
    up: vec4<f32>,
    // x: eye height above the ground; y: 1 in perspective, 0 in parallel.
    eye: vec4<f32>,
    // The active section plane: a point rel from the eye is cut away when dot(xyz, rel) + w < 0.
    clip: vec4<f32>,
    // The drawing axes' red, green and blue directions.
    red: vec4<f32>,
    green: vec4<f32>,
    blue: vec4<f32>,
}

// Whether the active section plane cuts away a point relative to the eye; points within
// 0.05 mm of the plane, such as the face it was placed on, stay.
fn cut(rel: vec3<f32>) -> bool {
    return dot(u.clip.xyz, rel) + u.clip.w < -0.05;
}

// One drawing of a mesh: the columns of its transform's matrix, where its origin lies relative
// to the eye, and 1 when it fades because it lies outside the group being edited.
struct Instance {
    @location(2) c0: vec3<f32>,
    @location(3) c1: vec3<f32>,
    @location(4) c2: vec3<f32>,
    @location(5) origin: vec3<f32>,
    @location(6) fade: f32,
}

fn place(i: Instance, p: vec3<f32>) -> vec3<f32> {
    return i.c0 * p.x + i.c1 * p.y + i.c2 * p.z + i.origin;
}

// Faded colours lie closer to white.
fn faded(c: vec3<f32>, fade: f32) -> vec3<f32> {
    return mix(c, vec3<f32>(1.0), fade * 0.6);
}

@group(0) @binding(0) var<uniform> u: Uniforms;

fn linear(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3<f32>(2.2));
}

struct BgOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn bg_vs(@builtin(vertex_index) i: u32) -> BgOut {
    let ndc = vec2<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0);
    return BgOut(vec4<f32>(ndc, 0.0, 1.0), ndc);
}

@fragment
fn bg_fs(in: BgOut) -> @location(0) vec4<f32> {
    let offset = u.right.xyz * in.ndc.x + u.up.xyz * in.ndc.y;
    var dir = u.forward.xyz;
    var height = u.eye.x;
    if u.eye.y > 0.5 {
        dir = normalize(dir + offset);
    } else {
        height = height + offset.z;
    }
    // Rays heading down meet the ground; so does everything seen from below it.
    if height < 0.0 || dir.z < 0.0 {
        return vec4<f32>(linear(vec3<f32>(0.80, 0.80, 0.76)), 1.0);
    }
    let sky = mix(vec3<f32>(0.86, 0.91, 0.96), vec3<f32>(0.62, 0.76, 0.90), clamp(dir.z * 2.0, 0.0, 1.0));
    return vec4<f32>(linear(sky), 1.0);
}

struct AxisOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec3<f32>,
    // Signed distance from the origin along the axis.
    @location(1) along: f32,
}

@vertex
fn axis_vs(@location(0) p: vec3<f32>, @location(1) color: vec3<f32>) -> AxisOut {
    let world = u.origin.xyz + u.red.xyz * p.x + u.green.xyz * p.y + u.blue.xyz * p.z;
    return AxisOut(u.view_proj * vec4<f32>(world, 1.0), color, p.x + p.y + p.z);
}

@fragment
fn axis_fs(in: AxisOut) -> @location(0) vec4<f32> {
    if in.along < 0.0 && fract(-in.along / u.origin.w) > 0.5 {
        discard;
    }
    return vec4<f32>(linear(in.color), 1.0);
}

struct FaceOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    // Position relative to the eye.
    @location(1) rel: vec3<f32>,
    @location(2) fade: f32,
}

@vertex
fn face_vs(@location(0) p: vec3<f32>, @location(1) normal: vec3<f32>, i: Instance) -> FaceOut {
    let rel = place(i, p);
    // The cofactor matrix carries normals; a mirror keeps each face's front.
    let n = cross(i.c1, i.c2) * normal.x + cross(i.c2, i.c0) * normal.y + cross(i.c0, i.c1) * normal.z;
    let det = dot(i.c0, cross(i.c1, i.c2));
    return FaceOut(u.view_proj * vec4<f32>(rel, 1.0), normalize(n * sign(det)), rel, i.fade);
}

// Selected faces, drawn over the model, show a stipple of blue dots.
@fragment
fn selected_face_fs(in: FaceOut) -> @location(0) vec4<f32> {
    if cut(in.rel) {
        discard;
    }
    let px = vec2<u32>(in.pos.xy);
    if px.x % 3u != 0u || px.y % 3u != 0u {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 1.0, 1.0);
}

@fragment
fn face_fs(in: FaceOut) -> @location(0) vec4<f32> {
    if cut(in.rel) {
        discard;
    }
    // Front faces are light, back faces blue-grey, so reversed faces stand out.
    var to_eye = -in.rel;
    if u.eye.y < 0.5 {
        to_eye = -u.forward.xyz;
    }
    var n = in.normal;
    var colour = vec3<f32>(0.93, 0.92, 0.88);
    if dot(n, to_eye) < 0.0 {
        n = -n;
        colour = vec3<f32>(0.55, 0.60, 0.72);
    }
    let light = normalize(vec3<f32>(0.3, -0.5, 0.8));
    let shade = 0.7 + 0.3 * abs(dot(n, light));
    return vec4<f32>(faded(linear(colour * shade), in.fade), 1.0);
}

struct EdgeOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) fade: f32,
    @location(2) rel: vec3<f32>,
}

@vertex
fn edge_vs(@location(0) p: vec3<f32>, @location(1) color: vec3<f32>, i: Instance) -> EdgeOut {
    let rel = place(i, p);
    return EdgeOut(u.view_proj * vec4<f32>(rel, 1.0), color, i.fade, rel);
}

@fragment
fn edge_fs(in: EdgeOut) -> @location(0) vec4<f32> {
    if cut(in.rel) {
        discard;
    }
    return vec4<f32>(faded(linear(in.color), in.fade), 1.0);
}
