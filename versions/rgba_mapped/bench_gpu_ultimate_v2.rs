use clap::Parser;
mod args;
mod gpu;
use args::Args;
use gpu::SCALE_SHADER_ULTIMATE;
// RGBA version with mapped_at_creation input buffer (forked from rgba)
// ...existing code...


mod image_utils;
mod pipeline;
mod bench;
use image_utils::load_jpeg_as_rgba;
use pipeline::setup_pipeline;
use bench::run_benchmark;
use wgpu::util::DeviceExt;

fn main() {
    let args = Args::parse();
    let scales = &args.scale;
    let iterations = args.iterations;
    let input_files = &args.input;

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

    let cache_path = "shader_cache.bin";
    let initial_data = std::fs::read(cache_path).ok();
    if initial_data.is_some() {
        println!("Pipeline cache HIT: loaded from {}", cache_path);
    } else {
        println!("Pipeline cache MISS: no cache file at {}", cache_path);
    }

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("scale_shader_ultimate"),
        source: wgpu::ShaderSource::Wgsl(SCALE_SHADER_ULTIMATE.into()),
    });
    let pipeline_setup = setup_pipeline(&device, &shader, initial_data.as_deref());

    // Find the largest needed output buffer size
    let mut max_output_bytes = 0u64;
    for input_path in input_files {
        let loaded = load_jpeg_as_rgba(input_path);
        let width = loaded.width;
        let height = loaded.height;
        for &scale in scales {
            let target_w = (width as f32 * scale) as u32;
            let target_h = (height as f32 * scale) as u32;
            let output_bytes = (target_w as u64) * (target_h as u64) * 4;
            if output_bytes > max_output_bytes {
                max_output_bytes = output_bytes;
            }
        }
    }
    let output_buffer_size = (max_output_bytes + 12) & !3;
    let output_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("GlobalOutput"),
        size: output_buffer_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    for input_path in input_files {
        let loaded = load_jpeg_as_rgba(input_path);
        let width = loaded.width;
        let height = loaded.height;
        let input_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Input"),
            contents: &loaded.rgba,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::MAP_WRITE,
        });
        for &scale in scales {
            let target_w = (width as f32 * scale) as u32;
            let target_h = (height as f32 * scale) as u32;
            println!(
                "Scaling {}x{} -> {}x{} (Scale: {:.2}, Iterations: {}) for file {}",
                width, height, target_w, target_h, scale, iterations, input_path
            );
            run_benchmark(
                &device,
                &queue,
                &pipeline_setup.pipeline,
                &input_buffer,
                width,
                height,
                target_w,
                target_h,
                iterations,
                scale,
                &output_buffer,
            );
        }
    }
    // Save pipeline cache only once at the end
    if let Some(data) = pipeline_setup.pipeline_cache.get_data() {
        std::fs::write(cache_path, data).expect("Failed to write pipeline cache to disk");
        println!("Pipeline cache saved to {}", cache_path);
    }
}
