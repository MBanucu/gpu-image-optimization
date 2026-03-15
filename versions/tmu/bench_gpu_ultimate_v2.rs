use clap::Parser;
mod args;
mod gpu;
use args::Args;
use gpu::SCALE_SHADER_ULTIMATE;

mod image_utils;
mod pipeline;
mod bench;
use image_utils::load_jpeg_as_rgba;
use pipeline::setup_pipeline;
use bench::run_benchmark;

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
    use image_utils::load_jpeg_header;
    for input_path in input_files {
        let header = load_jpeg_header(input_path);
        let width = header.width;
        let height = header.height;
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
    // Single buffer for compute shader output and CPU readback (STORAGE | MAP_READ)
    let output_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("OutputBuffer"),
        size: output_buffer_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    // Create a linear sampler for bilinear filtering
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });

    let mut current_tex_size: Option<wgpu::Extent3d> = None;
    let mut input_texture: Option<wgpu::Texture> = None;
    let mut input_view: Option<wgpu::TextureView> = None;
    for input_path in input_files {
        let loaded = load_jpeg_as_rgba(input_path);
        let width = loaded.width;
        let height = loaded.height;
        let texture_size = wgpu::Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        };
        let need_new_texture = match current_tex_size {
            Some(ref sz) => sz.width != texture_size.width || sz.height != texture_size.height,
            None => true,
        };
        if need_new_texture {
            input_texture = Some(device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Input Texture"),
                size: texture_size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            }));
            input_view = Some(input_texture.as_ref().unwrap().create_view(&wgpu::TextureViewDescriptor::default()));
            current_tex_size = Some(texture_size);
        }
        // Always upload new image data
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: input_texture.as_ref().unwrap(),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &loaded.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width as u32),
                rows_per_image: Some(height as u32),
            },
            texture_size,
        );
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
                input_view.as_ref().unwrap(),
                &sampler,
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
