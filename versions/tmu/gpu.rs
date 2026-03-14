// Re-export Params for use in pipeline and bench
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Params {
    pub src_w: u32,
    pub src_h: u32,
    pub dst_w: u32,
    pub dst_h: u32,
}

pub const SCALE_SHADER_ULTIMATE: &str = include_str!("shader.wgsl");
