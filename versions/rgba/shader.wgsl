@group(0) @binding(0) var<storage, read> input_data: array<u32>;
@group(0) @binding(1) var<storage, read_write> output_data: array<u32>;
@group(0) @binding(2) var<uniform> params: Params;

struct Params {
    src_w: u32, src_h: u32,
    dst_w: u32, dst_h: u32,
}

fn get_rgba(idx: u32) -> vec4<f32> {
    let word = input_data[idx];
    let r = f32(word & 0xFFu) / 255.0;
    let g = f32((word >> 8u) & 0xFFu) / 255.0;
    let b = f32((word >> 16u) & 0xFFu) / 255.0;
    let a = f32((word >> 24u) & 0xFFu) / 255.0;
    return vec4<f32>(r, g, b, a);
}

fn sample_rgba(x: i32, y: i32) -> vec4<f32> {
    let cx = u32(clamp(x, 0, i32(params.src_w) - 1));
    let cy = u32(clamp(y, 0, i32(params.src_h) - 1));
    return get_rgba(cy * params.src_w + cx);
}

fn get_pixel_color(x: u32, y: u32) -> vec4<f32> {
    let u = (f32(x) + 0.5) * f32(params.src_w) / f32(params.dst_w) - 0.5;
    let v = (f32(y) + 0.5) * f32(params.src_h) / f32(params.dst_h) - 0.5;
    let x0 = i32(floor(u)); let y0 = i32(floor(v));
    let x1 = x0 + 1; let y1 = y0 + 1;
    let fx = u - floor(u); let fy = v - floor(v);
    return mix(mix(sample_rgba(x0, y0), sample_rgba(x1, y0), fx), 
               mix(sample_rgba(x0, y1), sample_rgba(x1, y1), fx), fy);
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let x = id.x;
    let y = id.y;
    if (x >= params.dst_w || y >= params.dst_h) { return; }

    let color = get_pixel_color(x, y);
    let r = u32(color.r * 255.0);
    let g = u32(color.g * 255.0);
    let b = u32(color.b * 255.0);
    let a = u32(color.a * 255.0);
    let idx = y * params.dst_w + x;
    output_data[idx] = (a << 24u) | (b << 16u) | (g << 8u) | r;
}
