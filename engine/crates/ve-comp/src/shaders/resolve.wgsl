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
    let c = (vec4<u32>(p) >> vec4<u32>(0u, 8u, 16u, 24u)) & vec4<u32>(255u);
    if (r.first == 1u) { acc[i] = c; } else { acc[i] = acc[i] + c; }
}

// The rounded mean of the 8-bit straight subframes, as ve_comp::accumulate computes it on the CPU.
@compute @workgroup_size(8, 8)
fn resolve_acc(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= r.dims.x || id.y >= r.dims.y) { return; }
    let i = id.y * r.dims.x + id.x;
    let m = (acc[i] + vec4<u32>(r.count / 2u)) / vec4<u32>(r.count);
    out[i] = m.x | (m.y << 8u) | (m.z << 16u) | (m.w << 24u);
}

@compute @workgroup_size(8, 8)
fn resolve_tex(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= r.dims.x || id.y >= r.dims.y) { return; }
    let i = id.y * r.dims.x + id.x;
    out[i] = pack4x8unorm(straight(textureLoad(src_t, vec2<i32>(id.xy), 0)));
}
