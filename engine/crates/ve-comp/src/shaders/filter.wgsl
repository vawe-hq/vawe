struct P {
    dims: vec2<u32>,
    dir: u32,
    mode: u32,
    sigma: f32,
    dx: f32,
    dy: f32,
    pad: f32,
    color: vec4<f32>,
}

@group(0) @binding(0) var src_t: texture_2d<f32>;
@group(0) @binding(1) var orig_t: texture_2d<f32>;
@group(0) @binding(2) var dst_t: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(3) var<uniform> p: P;

fn load_or_zero(t: texture_2d<f32>, c: vec2<i32>) -> vec4<f32> {
    if (c.x < 0 || c.y < 0 || c.x >= i32(p.dims.x) || c.y >= i32(p.dims.y)) {
        return vec4<f32>(0.0);
    }
    return textureLoad(t, c, 0);
}

@compute @workgroup_size(8, 8)
fn blur(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= p.dims.x || id.y >= p.dims.y) { return; }
    let c = vec2<i32>(id.xy);
    let sigma = max(p.sigma, 0.05);
    let r = i32(ceil(3.0 * sigma));
    let step = select(vec2<i32>(1, 0), vec2<i32>(0, 1), p.dir == 1u);
    let k = -0.5 / (sigma * sigma);
    var acc = vec4<f32>(0.0);
    var ws = 0.0;
    for (var i = -r; i <= r; i++) {
        let w = exp(k * f32(i * i));
        acc += w * load_or_zero(src_t, c + step * i);
        ws += w;
    }
    textureStore(dst_t, c, acc / ws);
}

@compute @workgroup_size(8, 8)
fn combine(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= p.dims.x || id.y >= p.dims.y) { return; }
    let c = vec2<i32>(id.xy);
    let o = textureLoad(orig_t, c, 0);
    let off = vec2<i32>(i32(round(p.dx)), i32(round(p.dy)));
    let b = load_or_zero(src_t, c - off);
    let sa = b.a * p.color.a;
    let sh = vec4<f32>(p.color.rgb * sa, sa);
    textureStore(dst_t, c, o + sh * (1.0 - o.a));
}

@compute @workgroup_size(8, 8)
fn unpremul(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= p.dims.x || id.y >= p.dims.y) { return; }
    let c = vec2<i32>(id.xy);
    let o = textureLoad(src_t, c, 0);
    var rgb = o.rgb;
    if (o.a > 0.0) { rgb = o.rgb / o.a; }
    textureStore(dst_t, c, vec4<f32>(rgb, o.a));
}
