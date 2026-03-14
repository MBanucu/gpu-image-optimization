use wgpu::{Device, ComputePipeline, PipelineCache, BindGroup};
pub struct PipelineSetup {
    pub pipeline: ComputePipeline,
    pub pipeline_cache: PipelineCache,
}

pub fn setup_pipeline(device: &Device, shader: &wgpu::ShaderModule, cache_data: Option<&[u8]>) -> PipelineSetup {
    let pipeline_cache = unsafe {
        device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
            label: Some("My Pipeline Cache"),
            data: cache_data,
            fallback: true,
        })
    };
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("scale_pipeline"),
        layout: None,
        module: shader,
        entry_point: Some("main"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: Some(&pipeline_cache),
    });
    PipelineSetup { pipeline, pipeline_cache }
}

pub fn create_bind_group(device: &Device, pipeline: &ComputePipeline, input_buffer: &wgpu::Buffer, output_buffer: &wgpu::Buffer, param_buffer: &wgpu::Buffer) -> BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: input_buffer.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: output_buffer.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: param_buffer.as_entire_binding() },
        ],
    })
}
