pub struct JpegHeader {
    pub width: usize,
    pub height: usize,
}

pub fn load_jpeg_header(input_path: &str) -> JpegHeader {
    let encoded_data = fs::read(input_path).unwrap_or_else(|_| panic!("Failed to read input file: {}", input_path));
    let mut decoder = JpegDecoder::new(std::io::Cursor::new(&encoded_data));
    decoder.decode_headers().unwrap();
    let (width, height) = decoder.dimensions().unwrap();
    JpegHeader { width: width as usize, height: height as usize }
}
use std::fs;
use zune_jpeg::JpegDecoder;

pub struct LoadedImage {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

pub fn load_jpeg_as_rgba(input_path: &str) -> LoadedImage {
    let encoded_data = fs::read(input_path).unwrap_or_else(|_| panic!("Failed to read input file: {}", input_path));
    let mut decoder = JpegDecoder::new(std::io::Cursor::new(&encoded_data));
    decoder.decode_headers().unwrap();
    let (width, height) = decoder.dimensions().unwrap();
    let mut rgb = vec![0u8; width as usize * height as usize * 3];
    decoder.decode_into(&mut rgb).unwrap();
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for i in 0..(width as usize * height as usize) {
        rgba.push(rgb[i * 3]);
        rgba.push(rgb[i * 3 + 1]);
        rgba.push(rgb[i * 3 + 2]);
        rgba.push(255u8);
    }
    LoadedImage { width: width as usize, height: height as usize, rgba }
}
