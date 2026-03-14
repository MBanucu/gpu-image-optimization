@group(0) @binding(0) var<storage, read> input_data: array<u32>;
@group(0) @binding(1) var<storage, read_write> output_data: array<u32>;
@group(0) @binding(2) var<uniform> params: Params;

struct Params {
    src_w: u32, src_h: u32,
    dst_w: u32, dst_h: u32,
}

fn get_rgb(idx: u32) -> vec3<f32> {
    let byte_offset = idx * 3u;
    let word_idx = byte_offset / 4u;
    let bit_offset = (byte_offset % 4u) * 8u;
    let word0 = input_data[word_idx];
    var r: u32; var g: u32; var b: u32;
    if (bit_offset == 0u) {
        r = word0 & 0xFFu; g = (word0 >> 8u) & 0xFFu; b = (word0 >> 16u) & 0xFFu;
    } else if (bit_offset == 8u) {
        r = (word0 >> 8u) & 0xFFu; g = (word0 >> 16u) & 0xFFu; b = (word0 >> 24u) & 0xFFu;
    } else if (bit_offset == 16u) {
        let word1 = input_data[word_idx + 1u];
        r = (word0 >> 16u) & 0xFFu; g = (word0 >> 24u) & 0xFFu; b = word1 & 0xFFu;
    } else {
        let word1 = input_data[word_idx + 1u];
        r = (word0 >> 24u) & 0xFFu; g = word1 & 0xFFu; b = (word1 >> 8u) & 0xFFu;
    }
    return vec3<f32>(f32(r)/255.0, f32(g)/255.0, f32(b)/255.0);
}

fn sample_rgb(x: i32, y: i32) -> vec3<f32> {
    let cx = u32(clamp(x, 0, i32(params.src_w) - 1));
    let cy = u32(clamp(y, 0, i32(params.src_h) - 1));
    return get_rgb(cy * params.src_w + cx);
}

fn get_pixel_color(x: u32, y: u32) -> vec3<f32> {
    let u = (f32(x) + 0.5) * f32(params.src_w) / f32(params.dst_w) - 0.5;
    let v = (f32(y) + 0.5) * f32(params.src_h) / f32(params.dst_h) - 0.5;
    let x0 = i32(floor(u)); let y0 = i32(floor(v));
    let x1 = x0 + 1; let y1 = y0 + 1;
    let fx = u - floor(u); let fy = v - floor(v);
    return mix(mix(sample_rgb(x0, y0), sample_rgb(x1, y0), fx), 
               mix(sample_rgb(x0, y1), sample_rgb(x1, y1), fx), fy);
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

    let byte_offset = (y * params.dst_w + x) * 3u;
    let word_idx = byte_offset / 4u;
    let bit_offset = (byte_offset % 4u) * 8u;
    
    if (bit_offset == 0u) {
        output_data[word_idx] &= 0xFF000000;
        output_data[word_idx] |= r | (g << 8u) | (b << 16u);
    } else if (bit_offset == 8u) {
        output_data[word_idx] &= 0x000000FF;
        output_data[word_idx] |= (r << 8u) | (g << 16u) | (b << 24u);
    } else if (bit_offset == 16u) {
        output_data[word_idx] &= 0x0000FFFF;
        output_data[word_idx] |= (r << 16u) | (g << 24u);
        output_data[word_idx + 1] &= 0xFFFFFF00;
        output_data[word_idx + 1] |= b;
    } else { // bit_offset == 24u
        output_data[word_idx] &= 0x00FFFFFF;
        output_data[word_idx] |= (r << 24u);
        output_data[word_idx + 1] &= 0xFFFF0000;
        output_data[word_idx + 1] |= g | (b << 8u);
    }
}