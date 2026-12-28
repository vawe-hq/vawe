// The GPU twin of `ve_comp::warp::resample`: same pixel centres, same 8-bit fixed-point weights, integer blend.

struct W {
    // m0.w is 1 when the source is a vello render, whose alpha is straight. m1's w bits are 1 for nearest sampling.
    m0: vec4<f32>,
    m1: vec4<f32>,
    m2: vec4<f32>,
    region: vec4<u32>,
    // source width, height, repeat x, repeat y
    src: vec4<u32>,
}

@group(0) @binding(0) var src_t: texture_2d<f32>;
@group(0) @binding(1) var dst_t: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(2) var<uniform> w: W;

fn wrap(v: i32, n: u32, on: u32) -> i32 {
    let m = i32(n);
    if (on == 1u) {
        return ((v % m) + m) % m;
    }
    return clamp(v, 0, m - 1);
}

fn texel(x: i32, y: i32) -> vec4<u32> {
    let c = textureLoad(src_t, vec2<i32>(wrap(x, w.src.x, w.src.z), wrap(y, w.src.y, w.src.w)), 0);
    let v = vec4<u32>(round(c * 255.0));
    if (w.m0.w > 0.5) {
        return vec4<u32>((v.rgb * v.a + vec3<u32>(127u)) / 255u, v.a);
    }
    return v;
}

@compute @workgroup_size(8, 8)
fn warp(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= w.region.z || id.y >= w.region.w) { return; }
    let px = f32(w.region.x + id.x) + 0.5;
    let py = f32(w.region.y + id.y) + 0.5;
    let qw = w.m2.x * px + w.m2.y * py + w.m2.z;
    var out = vec4<u32>(0u);
    if (qw > 0.0) {
        var u = (w.m0.x * px + w.m0.y * py + w.m0.z) / qw - 0.5;
        var v = (w.m1.x * px + w.m1.y * py + w.m1.z) / qw - 0.5;
        if (w.src.z == 0u) { u = clamp(u, -4.0, f32(w.src.x) + 4.0); }
        if (w.src.w == 0u) { v = clamp(v, -4.0, f32(w.src.y) + 4.0); }
        let fu = floor(u);
        let fv = floor(v);
        var wx = u32(floor((u - fu) * 256.0 + 0.5));
        var wy = u32(floor((v - fv) * 256.0 + 0.5));
        if (bitcast<u32>(w.m1.w) == 1u) {
            wx = select(0u, 256u, u - fu >= 0.5);
            wy = select(0u, 256u, v - fv >= 0.5);
        }
        let x0 = i32(fu);
        let y0 = i32(fv);
        let top = texel(x0, y0) * (256u - wx) + texel(x0 + 1, y0) * wx;
        let bottom = texel(x0, y0 + 1) * (256u - wx) + texel(x0 + 1, y0 + 1) * wx;
        out = (top * (256u - wy) + bottom * wy + vec4<u32>(32768u)) >> vec4<u32>(16u);
    }
    textureStore(dst_t, vec2<i32>(id.xy), vec4<f32>(out) / 255.0);
}
