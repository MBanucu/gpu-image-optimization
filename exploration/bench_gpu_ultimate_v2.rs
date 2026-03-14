use std::time::Instant;
use std::fs;
use wgpu::util::DeviceExt;
use image::{ImageBuffer, RgbImage};

const SCALE_SHADER_ULTIMATE: &str = r#"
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
    let x_start = id.x * 4u;
    let y = id.y;
    if (x_start >= params.dst_w || y >= params.dst_h) { return; }

    var colors: array<vec3<f32>, 4>;
    for (var i = 0u; i < 4u; i = i + 1u) {
        let x = x_start + i;
        if (x < params.dst_w) {
            colors[i] = get_pixel_color(x, y);
        } else {
            colors[i] = vec3<f32>(0.0);
        }
    }

    let r = array<u32, 4>(u32(colors[0].r * 255.0), u32(colors[1].r * 255.0), u32(colors[2].r * 255.0), u32(colors[3].r * 255.0));
    let g = array<u32, 4>(u32(colors[0].g * 255.0), u32(colors[1].g * 255.0), u32(colors[2].g * 255.0), u32(colors[3].g * 255.0));
    let b = array<u32, 4>(u32(colors[0].b * 255.0), u32(colors[1].b * 255.0), u32(colors[2].b * 255.0), u32(colors[3].b * 255.0));

    let words_per_row = (params.dst_w * 3u + 3u) / 4u;
    let word_base = y * words_per_row + (x_start * 3u / 4u);
    
    output_data[word_base + 0u] = r[0] | (g[0] << 8u) | (b[0] << 16u) | (r[1] << 24u);
    if (x_start + 1u < params.dst_w) {
        output_data[word_base + 1u] = g[1] | (b[1] << 8u) | (r[2] << 16u) | (g[2] << 24u);
    }
    if (x_start + 2u < params.dst_w) {
        output_data[word_base + 2u] = b[2] | (r[3] << 8u) | (g[3] << 16u) | (b[3] << 24u);
    }
}
"#;

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    src_w: u32, src_h: u32,
    dst_w: u32, dst_h: u32,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let scale: f32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(0.5);
    let iterations: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);

    let input_path = "input.jpg";
    let encoded_data = fs::read(input_path).unwrap();
    
    let mut decoder = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(&encoded_data));
    decoder.decode_headers().unwrap();
    let (width, height) = decoder.dimensions().unwrap();
    let (target_w, target_h) = ((width as f32 * scale) as u32, (height as f32 * scale) as u32);

    println!("Scaling {}x{} -> {}x{} (Scale: {:.2}, Iterations: {})", width, height, target_w, target_h, scale, iterations);

    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    })).unwrap();

    let mut required_features = wgpu::Features::empty();
    if adapter.features().contains(wgpu::Features::MAPPABLE_PRIMARY_BUFFERS) {
        required_features |= wgpu::Features::MAPPABLE_PRIMARY_BUFFERS;
    }

    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: None, required_features, required_limits: adapter.limits(), memory_hints: wgpu::MemoryHints::default(),
    }, None)).unwrap();

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(SCALE_SHADER_ULTIMATE.into()) });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None, layout: None, module: &shader, entry_point: Some("main"),
        compilation_options: wgpu::PipelineCompilationOptions::default(), cache: None,
    });

    let input_size = (width * height * 3) as u64;
    let input_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Input"), size: input_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::MAP_WRITE,
        mapped_at_creation: true,
    });
    
    let output_bytes = (target_w * target_h * 3) as u64;
    let output_buffer_size = (output_bytes + 12) & !3; // Extra padding for safety
    let output_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Output"), size: output_buffer_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let params = Params { src_w: width as u32, src_h: height as u32, dst_w: target_w as u32, dst_h: target_h as u32 };
    let param_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::bytes_of(&params), usage: wgpu::BufferUsages::UNIFORM });
    
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None, layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: input_buffer.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: output_buffer.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: param_buffer.as_entire_binding() },
        ],
    });

    {
        let mut mapping = input_buffer.slice(..).get_mapped_range_mut();
        let mut decoder = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(&encoded_data));
        decoder.decode_into(&mut mapping).unwrap();
    }
    input_buffer.unmap();

    let mut total_duration = std::time::Duration::ZERO;

    for i in 0..iterations {
        let start = Instant::now();

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut cpass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: None });
            cpass.set_pipeline(&pipeline);
            cpass.set_bind_group(0, &bind_group, &[]);
            cpass.dispatch_workgroups((target_w as u32 + 63) / 64, (target_h as u32 + 15) / 16, 1);
        }
        queue.submit(Some(encoder.finish()));

        let output_slice = output_buffer.slice(..);
        output_slice.map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::Maintain::Wait);
        
        // Ensure we touch the data to simulate real-world usage
        {
            let range = output_slice.get_mapped_range();
            let _first_byte = range[0];
        }
        
        let duration = start.elapsed();
        total_duration += duration;
        
        if iterations > 1 {
            println!("  Iteration {}: {:?}", i + 1, duration);
        }
        
        if i < iterations - 1 {
            output_buffer.unmap();
        }
    }

    let avg_duration = total_duration / iterations;
    println!("Average GPU Execution ({} iterations): {:?}", iterations, avg_duration);

    // --- VERIFICATION (on last run) ---
    let result_range = output_buffer.slice(..).get_mapped_range();
    let result_data = result_range.to_vec();
    let img: RgbImage = ImageBuffer::from_raw(target_w as u32, target_h as u32, result_data[0..output_bytes as usize].to_vec()).unwrap();
    img.save("res_gpu_ultimate_v2.jpg").unwrap();
}
