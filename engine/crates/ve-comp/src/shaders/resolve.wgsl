struct R {
    dims: vec2<u32>,
    count: u32,
    first: u32,
}

@group(0) @binding(0) var src_t: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> acc: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read_write> out: array<u32>;
@group(0) @binding(3) var<uniform> r: R;

fn straight(c: vec4<f32>) -> vec4<f32> {
    if (c.a > 0.0) { return vec4<f32>(c.rgb / c.a, c.a); }
    return c;
}

@compute @workgroup_size(8, 8)
fn accumulate(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= r.dims.x || id.y >= r.dims.y) { return; }
    let i = id.y * r.dims.x + id.x;
    let p = pack4x8unorm(straight(textureLoad(src_t, vec2<i32>(id.xy), 0)));
    let s = (vec4<u32>(p) >> vec4<u32>(0u, 8u, 16u, 24u)) & vec4<u32>(255u);
    let c = vec4<u32>(s.rgb * s.a, s.a);
    if (r.first == 1u) { acc[i] = c; } else { acc[i] = acc[i] + c; }
}

// The rounded mean of the 8-bit straight subframes, each colour weighed by its alpha, as ve_comp::accumulate computes it on the CPU.
@compute @workgroup_size(8, 8)
fn resolve_acc(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= r.dims.x || id.y >= r.dims.y) { return; }
    let i = id.y * r.dims.x + id.x;
    let s = acc[i];
    if (s.a == 0u) { out[i] = 0u; return; }
    let m = vec4<u32>((s.rgb + vec3<u32>(s.a / 2u)) / s.a, (s.a + r.count / 2u) / r.count);
    out[i] = m.x | (m.y << 8u) | (m.z << 16u) | (m.w << 24u);
}

@compute @workgroup_size(8, 8)
fn resolve_tex(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= r.dims.x || id.y >= r.dims.y) { return; }
    let i = id.y * r.dims.x + id.x;
    out[i] = pack4x8unorm(straight(textureLoad(src_t, vec2<i32>(id.xy), 0)));
}
