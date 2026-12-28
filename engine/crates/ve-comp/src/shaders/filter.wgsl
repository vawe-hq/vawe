struct P {
    dims: vec2<u32>,
    dir: u32,
    mode: u32,
    sigma: f32,
    dx: f32,
    dy: f32,
    pad: f32,
    color: vec4<f32>,
    matrix: mat4x4<f32>,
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

@compute @workgroup_size(8, 8)
fn premul(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= p.dims.x || id.y >= p.dims.y) { return; }
    let c = vec2<i32>(id.xy);
    let o = textureLoad(src_t, c, 0);
    textureStore(dst_t, c, vec4<f32>(o.rgb * o.a, o.a));
}

@compute @workgroup_size(8, 8)
fn color_matrix(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= p.dims.x || id.y >= p.dims.y) { return; }
    let c = vec2<i32>(id.xy);
    let o = textureLoad(src_t, c, 0);
    var rgb = vec3<f32>(0.0);
    if (o.a > 0.0) { rgb = min(o.rgb / o.a, vec3<f32>(1.0)); }
    let n = clamp(p.matrix * vec4<f32>(rgb, o.a) + p.color, vec4<f32>(0.0), vec4<f32>(1.0));
    textureStore(dst_t, c, vec4<f32>(n.rgb * n.a, n.a));
}

// Mean of src over [i - left, i + right] along one line (left in dx, right in dy), outside the texture counts as
// transparent. One invocation per line, running sum, so the cost does not depend on the window.
@compute @workgroup_size(64)
fn box_blur(@builtin(global_invocation_id) id: vec3<u32>) {
    let horizontal = p.dir == 0u;
    let len = select(i32(p.dims.y), i32(p.dims.x), horizontal);
    let lines = select(i32(p.dims.x), i32(p.dims.y), horizontal);
    let line = i32(id.x);
    if (line >= lines) { return; }
    let l = i32(p.dx);
    let r = i32(p.dy);
    let inv = 1.0 / f32(l + r + 1);
    var acc = vec4<f32>(0.0);
    for (var i = 0; i <= min(r, len - 1); i++) {
        acc += textureLoad(src_t, select(vec2<i32>(line, i), vec2<i32>(i, line), horizontal), 0);
    }
    for (var i = 0; i < len; i++) {
        textureStore(dst_t, select(vec2<i32>(line, i), vec2<i32>(i, line), horizontal), acc * inv);
        let add = i + 1 + r;
        if (add < len) { acc += textureLoad(src_t, select(vec2<i32>(line, add), vec2<i32>(add, line), horizontal), 0); }
        if (i >= l) { acc -= textureLoad(src_t, select(vec2<i32>(line, i - l), vec2<i32>(i - l, line), horizontal), 0); }
    }
}

// Index `i` folded into [lo, lo + n) by mirroring at both ends.
fn reflect(i: i32, lo: i32, n: i32) -> i32 {
    var k = (i - lo) % (2 * n);
    if (k < 0) { k += 2 * n; }
    if (k >= n) { k = 2 * n - 1 - k; }
    return lo + k;
}

// The rect is in `color`.
@compute @workgroup_size(8, 8)
fn mirror(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= p.dims.x || id.y >= p.dims.y) { return; }
    let c = vec2<i32>(id.xy);
    let r = vec4<i32>(p.color);
    textureStore(dst_t, c, textureLoad(src_t, vec2<i32>(reflect(c.x, r.x, r.z), reflect(c.y, r.y, r.w)), 0));
}
