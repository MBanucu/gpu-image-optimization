use image::{ImageBuffer, RgbImage};
use std::fs;
use std::time::Instant;
use wgpu::util::DeviceExt;
mod gpu;
use gpu::{Params, SCALE_SHADER_ULTIMATE};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let scale: f32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(0.5);
    let iterations: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);

    let input_path = args.get(3).map(|s| s.as_str()).unwrap_or("input.jpg");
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
    if adapter
        .features()
        .contains(wgpu::Features::MAPPABLE_PRIMARY_BUFFERS)
    {
        required_features |= wgpu::Features::MAPPABLE_PRIMARY_BUFFERS;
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
        cache: None,
    });

    let input_size = (width * height * 3) as u64;
    let input_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Input"),
        size: input_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::MAP_WRITE,
        mapped_at_creation: true,
    });

    let output_bytes = (target_w * target_h * 3) as u64;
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

    {
        let mut mapping = input_buffer.slice(..).get_mapped_range_mut();
        let mut decoder = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(&encoded_data));
        decoder.decode_into(&mut mapping).unwrap();
    }
    input_buffer.unmap();

    let mut total_duration = std::time::Duration::ZERO;

    for i in 0..iterations {
        let start = Instant::now();

         let mut encoder =
             device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
         {
             let mut cpass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                 label: None,
                 timestamp_writes: None,
             });
             cpass.set_pipeline(&pipeline);
             cpass.set_bind_group(0, &bind_group, &[]);
             cpass.dispatch_workgroups((target_w as u32 + 15) / 16, (target_h as u32 + 15) / 16, 1);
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
     println!(
         "Average GPU Execution ({} iterations): {:?}",
         iterations, avg_duration
     );
     
     // Log results to file
     let _ = fs::create_dir_all("benchmark_results");
     let mut log_file = fs::OpenOptions::new()
         .create(true)
         .append(true)
         .open("benchmark_results/simple_version.log")
         .unwrap();
     
     use std::io::Write;
     writeln!(log_file, 
         "Scale: {:.2}, Iterations: {}, Avg Time: {:?}", 
         scale, iterations, avg_duration)
         .unwrap();

    // --- VERIFICATION (on last run) ---
    let result_range = output_buffer.slice(..).get_mapped_range();
    let result_data = result_range.to_vec();
    let img: RgbImage = ImageBuffer::from_raw(
        target_w as u32,
        target_h as u32,
        result_data[0..output_bytes as usize].to_vec(),
    )
    .unwrap();
    img.save("res_gpu_ultimate_v2.jpg").unwrap();
}
