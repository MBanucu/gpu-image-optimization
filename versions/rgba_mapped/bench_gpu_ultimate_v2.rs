// RGBA version with mapped_at_creation input buffer (forked from rgba)
use image::{ImageBuffer, RgbaImage};

use std::fs;
use std::time::Instant;
use wgpu::util::DeviceExt;
use clap::Parser;
mod gpu;
use gpu::{Params, SCALE_SHADER_ULTIMATE};

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Scale factor (e.g. 0.5)
    #[arg(short, long, default_value_t = 0.5)]
    scale: f32,

    /// Number of iterations
    #[arg(short, long, default_value_t = 1)]
    iterations: u32,

    /// Input JPEG file
    #[arg(short, long, default_value = "input.jpg")]
    input: String,
}

fn main() {
    let args = Args::parse();
    let scale = args.scale;
    let iterations = args.iterations;
    let input_path = &args.input;
    let encoded_data = fs::read(input_path).unwrap_or_else(|_| panic!("Failed to read input file: {}", input_path));

    let mut decoder = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(&encoded_data));
    decoder.decode_headers().unwrap();
    let (width, height) = decoder.dimensions().unwrap();
    let (target_w, target_h) = (
        (width as f32 * scale) as u32,
        (height as f32 * scale) as u32,
    );

    println!(
        "Scaling {}x{} -> {}x{} (Scale: {:.2}, Iterations: {})",
        width, height, target_w, target_h, scale, iterations
    );

    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .unwrap();

    let mut required_features = wgpu::Features::empty();
    let mappable_available = adapter.features().contains(wgpu::Features::MAPPABLE_PRIMARY_BUFFERS);
    let pipeline_cache_available = adapter.features().contains(wgpu::Features::PIPELINE_CACHE);
    println!("MAPPABLE_PRIMARY_BUFFERS available: {}", mappable_available);
    println!("PIPELINE_CACHE available: {}", pipeline_cache_available);
    if mappable_available {
        required_features |= wgpu::Features::MAPPABLE_PRIMARY_BUFFERS;
        println!("MAPPABLE_PRIMARY_BUFFERS enabled in required_features");
    } else {
        println!("MAPPABLE_PRIMARY_BUFFERS NOT enabled");
    }
    if pipeline_cache_available {
        required_features |= wgpu::Features::PIPELINE_CACHE;
        println!("PIPELINE_CACHE enabled in required_features");
    } else {
        println!("PIPELINE_CACHE NOT enabled");
    }

    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: None,
            required_features,
            required_limits: adapter.limits(),
            memory_hints: wgpu::MemoryHints::default(),
        },
        None,
    ))
    .unwrap();

    // Pipeline cache setup
    use std::path::Path;
    let cache_path = Path::new("shader_cache.bin");
    let initial_data = std::fs::read(cache_path).ok();
    if initial_data.is_some() {
        println!("Pipeline cache HIT: loaded from {:?}", cache_path);
    } else {
        println!("Pipeline cache MISS: no cache file at {:?}", cache_path);
    }
    let pipeline_cache = unsafe {
        device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
            label: Some("My Pipeline Cache"),
            data: initial_data.as_deref(),
            fallback: true,
        })
    };

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("scale_shader_ultimate"),
        source: wgpu::ShaderSource::Wgsl(SCALE_SHADER_ULTIMATE.into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("scale_pipeline"),
        layout: None,
        module: &shader,
        entry_point: Some("main"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: Some(&pipeline_cache),
    });

    // --- RGBA conversion ---
    let mut decoder = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(&encoded_data));
    let mut rgb = vec![0u8; width as usize * height as usize * 3];
    decoder.decode_into(&mut rgb).unwrap();
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for i in 0..(width as usize * height as usize) {
        rgba.push(rgb[i * 3]);
        rgba.push(rgb[i * 3 + 1]);
        rgba.push(rgb[i * 3 + 2]);
        rgba.push(255u8); // Alpha = 255
    }

    let input_size = (width * height * 4) as u64;
    let input_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Input"),
        size: input_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::MAP_WRITE,
        mapped_at_creation: true,
    });
    {
        let mut mapping = input_buffer.slice(..).get_mapped_range_mut();
        mapping.copy_from_slice(&rgba);
    }
    input_buffer.unmap();

    let output_bytes = (target_w * target_h * 4) as u64;
    let output_buffer_size = (output_bytes + 12) & !3; // Extra padding for safety
    let output_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Output"),
        size: output_buffer_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let params = Params {
        src_w: width as u32,
        src_h: height as u32,
        dst_w: target_w as u32,
        dst_h: target_h as u32,
    };
    let param_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::bytes_of(&params),
        usage: wgpu::BufferUsages::UNIFORM,
    });

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: input_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: output_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: param_buffer.as_entire_binding(),
            },
        ],
    });

    let mut total_duration = std::time::Duration::ZERO;

    for i in 0..iterations {
        let t0 = Instant::now();

        // Command encoder and compute pass
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        let t1 = Instant::now();
        {
            let mut cpass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: None,
                timestamp_writes: None,
            });
            cpass.set_pipeline(&pipeline);
            cpass.set_bind_group(0, &bind_group, &[]);
            cpass.dispatch_workgroups((target_w as u32 + 15) / 16, (target_h as u32 + 15) / 16, 1);
        }

        let t2 = Instant::now();
        let t2a = Instant::now();
        let finished_cmd = encoder.finish();
        let t2b = Instant::now();
        queue.submit(Some(finished_cmd));
        let t3 = Instant::now();

        // Map output buffer for reading
        let output_slice = output_buffer.slice(..);
        output_slice.map_async(wgpu::MapMode::Read, |_| {});
        let t4 = Instant::now();
        device.poll(wgpu::Maintain::Wait);
        let t5 = Instant::now();

        // Ensure we touch the data to simulate real-world usage
        {
            let range = output_slice.get_mapped_range();
            let _first_byte = range[0];
        }
        let t6 = Instant::now();

        let total = t6.duration_since(t0);

        let d_encoder = t1.duration_since(t0);
        let d_compute = t2.duration_since(t1);
        let d_finish = t2b.duration_since(t2a);
        let d_submit = t3.duration_since(t2b);
        let d_map_async = t4.duration_since(t3);
        let d_poll = t5.duration_since(t4);
        let d_read = t6.duration_since(t5);

        total_duration += total;

        println!(
            "Iteration {}: total={:?} encoder={:?} compute_pass={:?} finish={:?} submit={:?} map_async={:?} poll={:?} read={:?}",
            i + 1, total, d_encoder, d_compute, d_finish, d_submit, d_map_async, d_poll, d_read
        );

        if i < iterations - 1 {
            output_buffer.unmap();
        }
    }


     let avg_duration = total_duration / iterations;
     println!(
         "Average GPU Execution ({} iterations): {:?}",
         iterations, avg_duration
     );

     // Save pipeline cache to disk (after first run)
     if let Some(data) = pipeline_cache.get_data() {
         std::fs::write(cache_path, data).expect("Failed to write pipeline cache to disk");
         println!("Pipeline cache saved to {:?}", cache_path);
     }

     // Log results to file
     let _ = fs::create_dir_all("benchmark_results");
     let mut log_file = fs::OpenOptions::new()
         .create(true)
         .append(true)
         .open("benchmark_results/rgba_mapped_version.log")
         .unwrap();
     use std::io::Write;
     writeln!(log_file, 
         "Scale: {:.2}, Iterations: {}, Avg Time: {:?}", 
         scale, iterations, avg_duration)
         .unwrap();

    // --- VERIFICATION (on last run) ---
    let result_range = output_buffer.slice(..).get_mapped_range();
    let result_data = result_range.to_vec();
    let img: RgbaImage = ImageBuffer::from_raw(
        target_w as u32,
        target_h as u32,
        result_data[0..output_bytes as usize].to_vec(),
    )
    .unwrap();
    img.save("res_gpu_ultimate_v2_rgba_mapped.png").unwrap();
}
