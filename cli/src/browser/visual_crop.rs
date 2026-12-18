//! Crop a viewport PNG locally. CDP clip overrides can reset device emulation
//! owned by another connection. A padded raster is never evidence of a larger device scale.
use super::visual::Rect;
use std::io::Cursor;

pub fn dimensions(png: &str) -> Result<(u32, u32), String> {
    let header = base64_simd::STANDARD
        .decode_to_vec(png.get(..32).ok_or("short PNG")?)
        .map_err(|_| "invalid PNG header")?;
    Ok((
        u32::from_be_bytes(header[16..20].try_into().unwrap()),
        u32::from_be_bytes(header[20..24].try_into().unwrap()),
    ))
}

pub fn crop(encoded: &str, view: Rect, area: &mut Rect, scale: f64) -> Result<String, String> {
    let (info, data) = decode(encoded)?;
    let (sx, sy) = (scale, scale);
    if info.width < (view.width * sx).round() as u32
        || info.height < (view.height * sy).round() as u32
    {
        return Err("viewport exceeds the captured raster".into());
    }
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

fn decode(encoded: &str) -> Result<(png::OutputInfo, Vec<u8>), String> {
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
    Ok((info, data))
}

pub fn difference(a: &str, b: &str) -> Result<serde_json::Value, String> {
    let (info, first) = decode(a)?;
    let (other, second) = decode(b)?;
    if (info.width, info.height, info.color_type) != (other.width, other.height, other.color_type) {
        return Err("different screenshot rasters".into());
    }
    let channels = info.color_type.samples();
    let (mut x0, mut y0, mut x1, mut y1, mut count) = (info.width, info.height, 0, 0, 0u32);
    for (i, (a, b)) in first
        .chunks_exact(channels)
        .zip(second.chunks_exact(channels))
        .enumerate()
    {
        if a != b {
            let (x, y) = (i as u32 % info.width, i as u32 / info.width);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + 1);
            y1 = y1.max(y + 1);
            count += 1;
        }
    }
    Ok(
        serde_json::json!({"changedPixels":count,"bounds":(count>0).then(||[x0,y0,x1-x0,y1-y0]),"unit":"image-px"}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trims_padding_instead_of_rescaling_the_right_edge() {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 500, 2);
        encoder.set_color(png::ColorType::Rgb);
        let mut data = vec![0u8; 500 * 2 * 3];
        data[389 * 3] = 255;
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&data)
            .unwrap();
        let png = base64_simd::STANDARD.encode_to_string(bytes);
        let view = Rect {
            x: 0.,
            y: 100.,
            width: 390.,
            height: 2.,
        };
        let mut region = Rect {
            x: 389.,
            y: 100.,
            width: 1.,
            height: 1.,
        };
        let result = crop(&png, view, &mut region, 1.).unwrap();
        assert_eq!(decode(&result).unwrap().1, [255, 0, 0]);
        let result = crop(&png, view, &mut view.clone(), 1.).unwrap();
        assert_eq!(dimensions(&result).unwrap(), (390, 2));
        assert_eq!(decode(&result).unwrap().1[389 * 3], 255);
        assert_eq!(difference(&result, &result).unwrap()["changedPixels"], 0);
    }
}
