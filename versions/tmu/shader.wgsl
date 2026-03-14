@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_sampler: sampler;
@group(0) @binding(2) var<storage, read_write> output_data: array<u32>;
@group(0) @binding(3) var<uniform> params: Params;

struct Params {
    src_w: u32, src_h: u32,
    dst_w: u32, dst_h: u32,
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.dst_w || id.y >= params.dst_h) { return; }

    // 1. Calculate normalized UV coordinates
    let uv = vec2<f32>(
        (f32(id.x) + 0.5) / f32(params.dst_w),
        (f32(id.y) + 0.5) / f32(params.dst_h)
    );

    // 2. Hardware-accelerated bilinear sampling
    let color = textureSampleLevel(src_tex, src_sampler, uv, 0.0);

    // 3. Pack result back to the output buffer
    let r = u32(color.r * 255.0);
    let g = u32(color.g * 255.0);
    let b = u32(color.b * 255.0);
    let a = u32(color.a * 255.0);
    
    let idx = id.y * params.dst_w + id.x;
    output_data[idx] = (a << 24u) | (b << 16u) | (g << 8u) | r;
}
