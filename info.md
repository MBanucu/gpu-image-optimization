When you pass a `Vec<u8>` from `zune-jpeg` (which is tightly packed RGB) into a WGSL storage buffer reinterpreted as `array<u32>`, things get a bit "crunchy" because of how memory alignment and bit-packing work.

Since RGB has **3 bytes per pixel** and a `u32` has **4 bytes**, the pixels will not align 1:1 with the array elements. They will "stride" across the `u32` boundaries.

---

## The Memory "Shift" Problem

In memory, your `zune-jpeg` output looks like this (each letter is 1 byte):
`[R1, G1, B1, R2, G2, B2, R3, G3, B3, R4, G4, B4, ...]`

When WGSL reads this as an `array<u32>`, it grabs 4 bytes at a time. Assuming a little-endian system (standard for most GPUs):

| WGSL `array<u32>` Index | Byte 0 (LSB) | Byte 1 | Byte 2 | Byte 3 (MSB) |
| --- | --- | --- | --- | --- |
| `data[0]` | **R1** | **G1** | **B1** | **R2** |
| `data[1]` | **G2** | **B2** | **R3** | **G3** |
| `data[2]` | **B3** | **R4** | **G4** | **B4** |

### Key Takeaway:

* **Pixel 1** is entirely inside `data[0]`.
* **Pixel 2** is split between `data[0]` and `data[1]`.
* **Pixel 3** is split between `data[1]` and `data[2]`.
* The pattern repeats every **3** `u32` elements, which will contain exactly **4** RGB pixels.

---

## How to extract a Pixel in WGSL

To handle this in a shader, you generally don't want to use `array<u32>` for RGB data because the bit-shifting logic is expensive and complex. However, if you must, you would calculate the byte offset:

```rust
// Logic to get the Red component of pixel 'i'
fn get_red(i: u32) -> u32 {
    let byte_offset = i * 3u;
    let u32_index = byte_offset / 4u;
    let shift = (byte_offset % 4u) * 8u;
    
    // Pull the u32 and shift the bits to the bottom
    return (data[u32_index] >> shift) & 0xFFu;
}

```

---

## A Better Way: The "Alpha" Pad

To make your life significantly easier in WGSL, it is highly recommended to decode or convert your image to **RGBA** (4 bytes per pixel) before sending it to the GPU.

In `zune-jpeg`, you can change the output format to `RGBA`:

```rust
use zune_core::colorspace::ColorSpace;

decoder.decode_into::<u8>().expect("failed");
// If zune doesn't support direct RGBA for your specific JPEG, 
// you may need to manually pad the Vec<u8> or use a converter.

```

**If you use RGBA (4 bytes per pixel):**

* `data[0]` = Pixel 1 (`0xAA_BB_GG_RR`)
* `data[1]` = Pixel 2 (`0xAA_BB_GG_RR`)
* No pixels are split across `u32` boundaries. You can use `unpack4x8unorm` in WGSL to get a `vec4<f32>` instantly.

---

## Comparison Table

| Feature | RGB (`array<u32>`) | RGBA (`array<u32>`) |
| --- | --- | --- |
| **Memory Usage** | 25% smaller | Larger |
| **Shader Complexity** | High (Bit-shifting required) | Low (Direct mapping) |
| **Performance** | Slower (More memory fetches) | Faster (Coalesced access) |

---

**Would you like me to provide a WGSL snippet that handles the bit-shifting for the 3-byte RGB layout, or should I show you how to efficiently convert the Rust `Vec<u8>` from RGB to RGBA?**