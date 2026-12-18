//! Crop a viewport PNG locally. CDP clip overrides can reset device emulation
//! owned by another connection. Derive scale from the actual raster dimensions.
use super::visual::Rect;
use std::io::Cursor;

pub fn crop(encoded: &str, view: Rect, area: &mut Rect) -> Result<String, String> {
    let bytes = base64_simd::STANDARD
        .decode_to_vec(encoded)
        .map_err(|_| "invalid PNG encoding")?;
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(|_| "invalid PNG")?;
    let mut data = vec![
        0;
        reader
            .output_buffer_size()
            .filter(|n| *n <= 128_000_000)
            .ok_or("oversized viewport")?
    ];
    let info = reader
        .next_frame(&mut data)
        .map_err(|_| "cannot decode PNG")?;
    if info.bit_depth != png::BitDepth::Eight
        || !matches!(info.color_type, png::ColorType::Rgb | png::ColorType::Rgba)
    {
        return Err("unsupported viewport color format".into());
    }
    let sx = info.width as f64 / view.width;
    let sy = info.height as f64 / view.height;
    let x = ((area.x - view.x) * sx).floor() as usize;
    let y = ((area.y - view.y) * sy).floor() as usize;
    let right = (((area.x - view.x + area.width) * sx).ceil() as usize).min(info.width as usize);
    let bottom = (((area.y - view.y + area.height) * sy).ceil() as usize).min(info.height as usize);
    if x >= right || y >= bottom {
        return Err("empty crop".into());
    }
    let channels = info.color_type.samples();
    let mut pixels = Vec::with_capacity((right - x) * (bottom - y) * channels);
    for row in data.chunks_exact(info.line_size).take(bottom).skip(y) {
        pixels.extend_from_slice(&row[x * channels..right * channels]);
    }
    let mut output = vec![];
    {
        let mut writer = png::Encoder::new(&mut output, (right - x) as u32, (bottom - y) as u32);
        writer.set_color(info.color_type);
        writer.set_compression(png::Compression::Fast);
        writer
            .write_header()
            .map_err(|_| "missing PNG header")?
            .write_image_data(&pixels)
            .map_err(|_| "PNG crop failed")?;
    }
    *area = Rect {
        x: view.x + x as f64 / sx,
        y: view.y + y as f64 / sy,
        width: (right - x) as f64 / sx,
        height: (bottom - y) as f64 / sy,
    };
    Ok(base64_simd::STANDARD.encode_to_string(output))
}
