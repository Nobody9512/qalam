@group(0) @binding(0) var<uniform> screen: vec4<f32>;
@group(0) @binding(1) var mask_atlas: texture_2d<f32>;
@group(0) @binding(2) var color_atlas: texture_2d<f32>;

struct Instance {
    @builtin(vertex_index) corner: u32,
    @location(0) pos: vec2<i32>,
    @location(1) size: vec2<u32>,
    @location(2) uv: vec2<u32>,
    @location(3) color: vec4<f32>,
    @location(4) kind: u32,
}

struct Varying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) color: vec4<f32>,
    @location(2) @interpolate(flat) kind: u32,
    @location(3) local: vec2<f32>,
    @location(4) @interpolate(flat) half: vec2<f32>,
}

@vertex
fn vs(in: Instance) -> Varying {
    let unit = vec2<f32>(f32(in.corner & 1u), f32(in.corner >> 1u));
    let offset = unit * vec2<f32>(in.size);
    let px = vec2<f32>(in.pos) + offset;
    var out: Varying;
    out.clip = vec4(px.x * screen.x * 2.0 - 1.0, 1.0 - px.y * screen.y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(in.uv) + offset;
    out.color = in.color;
    out.kind = in.kind;
    out.half = vec2<f32>(in.size) * 0.5;
    out.local = offset - out.half;
    return out;
}

// Natija premultiplied alpha.
@fragment
fn fs(in: Varying) -> @location(0) vec4<f32> {
    let texel = vec2<i32>(floor(in.uv));
    switch in.kind {
        case 0u: { return vec4(in.color.rgb * in.color.a, in.color.a); }
        case 1u: {
            let a = in.color.a * textureLoad(mask_atlas, texel, 0).r;
            return vec4(in.color.rgb * a, a);
        }
        // Yumaloq to'rtburchak: `uv.x` — radius (cho'zilmaydigan qiymat, shuning uchun ayriladi).
        case 3u: {
            let radius = in.uv.x - (in.local.x + in.half.x);
            let q = abs(in.local) - in.half + radius;
            let distance = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
            let a = in.color.a * clamp(0.5 - distance, 0.0, 1.0);
            return vec4(in.color.rgb * a, a);
        }
        default: { return textureLoad(color_atlas, texel, 0) * in.color.a; }
    }
}
