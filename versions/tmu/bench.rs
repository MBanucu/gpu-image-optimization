use wgpu::ComputePipeline;
use wgpu::util::DeviceExt;
use crate::gpu::Params;
use image::{RgbaImage, ImageBuffer};
use std::time::{Duration, Instant};

pub fn run_benchmark(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pipeline: &ComputePipeline,
    input_texture_view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    width: usize,
    height: usize,
    target_w: u32,
    target_h: u32,
    iterations: u32,
    scale: f32,
    storage_output_buffer: &wgpu::Buffer,
    readback_buffer: &wgpu::Buffer,
) {
    let output_bytes = (target_w * target_h * 4) as u64;
    let mut total_duration = Duration::ZERO;
    for i in 0..iterations {
        let params = Params {
            src_w: width as u32,
            src_h: height as u32,
            dst_w: target_w,
            dst_h: target_h,
        };
        let param_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bind_group = crate::pipeline::create_bind_group(
            device, pipeline, input_texture_view, sampler, storage_output_buffer, &param_buffer
        );
        let t0 = Instant::now();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        let t1 = Instant::now();
        {
            let mut cpass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: None,
                timestamp_writes: None,
            });
            cpass.set_pipeline(pipeline);
            cpass.set_bind_group(0, &bind_group, &[]);
            cpass.dispatch_workgroups((target_w + 15) / 16, (target_h + 15) / 16, 1);
        }
        // Copy from storage_output_buffer to readback_buffer
        encoder.copy_buffer_to_buffer(
            storage_output_buffer,
            0,
            readback_buffer,
            0,
            output_bytes,
        );
        let t2 = Instant::now();
        let t2a = Instant::now();
        let finished_cmd = encoder.finish();
        let t2b = Instant::now();
        queue.submit(Some(finished_cmd));
        let t3 = Instant::now();
        let output_slice = readback_buffer.slice(..);
        output_slice.map_async(wgpu::MapMode::Read, |_| {});
        let t4 = Instant::now();
        device.poll(wgpu::Maintain::Wait);
        let t5 = Instant::now();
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
        // Save the output image for each iteration
        {
            let result_range = readback_buffer.slice(..).get_mapped_range();
            let result_data = result_range.to_vec();
            let img: RgbaImage = ImageBuffer::from_raw(
                target_w as u32,
                target_h as u32,
                result_data[0..output_bytes as usize].to_vec(),
            )
            .unwrap();
            img.save(format!("res_gpu_ultimate_v2_tmu_{:.2}_iter{}.png", scale, i + 1)).unwrap();
        }
        readback_buffer.unmap();
    }
    let avg_duration = total_duration / iterations;
    println!(
        "Average GPU Execution ({} iterations): {:?}",
        iterations, avg_duration
    );
    let _ = std::fs::create_dir_all("benchmark_results");
    let mut log_file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("benchmark_results/tmu_version.log")
        .unwrap();
    use std::io::Write;
    writeln!(log_file, 
        "Scale: {:.2}, Iterations: {}, Avg Time: {:?}", 
        scale, iterations, avg_duration)
        .unwrap();
}
