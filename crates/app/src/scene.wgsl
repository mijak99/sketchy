// Viewport background (sky, horizon, ground) and axes. Positions are relative to the eye.

struct Uniforms {
    view_proj: mat4x4<f32>,
    // xyz: model origin relative to the eye; w: dash length of the negative axes.
    origin: vec4<f32>,
    forward: vec4<f32>,
    // xyz: right times the half view width (tangent in perspective, model units in parallel).
    right: vec4<f32>,
    up: vec4<f32>,
    // x: eye height above the ground; y: 1 in perspective, 0 in parallel.
    eye: vec4<f32>,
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
    let world = u.origin.xyz + p;
    return AxisOut(u.view_proj * vec4<f32>(world, 1.0), color, p.x + p.y + p.z);
}

@fragment
fn axis_fs(in: AxisOut) -> @location(0) vec4<f32> {
    if in.along < 0.0 && fract(-in.along / u.origin.w) > 0.5 {
        discard;
    }
    return vec4<f32>(linear(in.color), 1.0);
}
