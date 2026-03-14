# GPU Image Optimization Tool

A high-performance image scaling utility that leverages GPU compute shaders via wgpu for fast image resizing operations.

## Features

- GPU-accelerated image scaling using WebGPU (wgpu)
- Bilinear interpolation for high-quality resizing
- Configurable scale factor and iteration count for benchmarking
- Outputs resized JPEG images
- Designed for performance testing and optimization research

## Build & Run

### Prerequisites
- Rust toolchain (stable)
- GPU with Vulkan, Metal, or DirectX 12 support
- [wgpu dependencies](https://wgpu.rs/#getting-started)

### Build
```bash
cargo build --release
```

### Run
```bash
# Basic usage (scales to 50% size, 1 iteration)
cargo run --release

# Custom scale factor (0.25 = 25% size) and iterations
cargo run --release 0.25 10
```

Arguments:
- `scale`: Float value for scaling (0.0-1.0 for downsampling, >1.0 for upscaling), default: 0.5
- `iterations`: Number of times to run the scaling operation for benchmarking, default: 1

### Example
```bash
# Scale input.jpg to 25% size and run 5 iterations for timing
cargo run --release 0.25 5
```

## How It Works

1. Loads `input.jpg` from the current directory
2. Decodes JPEG using zune-jpeg
3. Uploads image data to GPU storage buffer
4. Executes compute shader that performs bilinear scaling
5. Downloads result and saves as `res_gpu_ultimate_v2.jpg`
6. Reports average execution time across iterations

The compute shader (`SCALE_SHADER_ULTIMATE`) implements:
- Efficient memory access patterns
- Packed RGB storage (3 bytes per pixel in u32 arrays)
- Bilinear interpolation with proper edge handling
- Workgroup-based parallel processing

## Performance Notes

- First run includes GPU initialization overhead
- Subsequent runs show true GPU compute performance
- Performance scales with GPU capabilities and memory bandwidth
- Ideal for benchmarking GPU compute performance on image workloads

## License

MIT