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

pub(super) fn decode(encoded: &str) -> Result<(png::OutputInfo, Vec<u8>), String> {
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

// Paint step numbers on the captured raster. Never insert an overlay in the tab.
pub(super) fn annotate(
    encoded: &str,
    path: &[serde_json::Value],
    segment: &serde_json::Value,
) -> Result<String, String> {
    let (info, mut pixels) = decode(encoded)?;
    for p in path
        .iter()
        .skip(1)
        .filter(|p| &p["segment"] == segment && p["repeatedFrom"].is_null())
    {
        let Ok([x, y, w, h]) = serde_json::from_value::<[f64; 4]>(p["rect"].clone()) else {
            continue;
        };
        let vw = p["view"][2].as_f64().ok_or("missing viewport")?;
        let vh = p["view"][3].as_f64().ok_or("missing viewport")?;
        if w <= 0. || h <= 0. || x >= vw || y >= vh || x + w <= 0. || y + h <= 0. {
            continue;
        }
        let sx = info.width as f64 / vw;
        let sy = info.height as f64 / vh;
        let scale = (sx.round() as i32).clamp(1, 4);
        let radius = 13 * scale;
        let bound = |pos: f64, size: u32| {
            (pos.round() as i32).clamp(radius, (size as i32 - radius - 1).max(radius))
        };
        // Attach the badge to the target's top edge. A fixed offset to
        // the left puts it on the preceding control in a tight button row.
        let cx = bound((x.max(0.) + (x + w).min(vw)) * 0.5 * sx, info.width);
        let cy = bound((y - 4.) * sy, info.height);
        badge(
            &info,
            &mut pixels,
            cx,
            cy,
            scale,
            p["step"].as_u64().unwrap_or_default(),
        );
    }
    encode(info, &pixels)
}

fn badge(info: &png::OutputInfo, pixels: &mut [u8], cx: i32, cy: i32, scale: i32, number: u64) {
    let channels = info.color_type.samples();
    const DIGITS: [[u8; 5]; 10] = [
        [7, 5, 5, 5, 7],
        [2, 6, 2, 2, 7],
        [7, 1, 7, 4, 7],
        [7, 1, 7, 1, 7],
        [5, 5, 7, 1, 1],
        [7, 4, 7, 1, 7],
        [7, 4, 7, 5, 7],
        [7, 1, 2, 2, 2],
        [7, 5, 7, 5, 7],
        [7, 5, 7, 1, 7],
    ];
    let radius = 13 * scale;
    let number = number.to_string();
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let d = dx * dx + dy * dy;
            let (px, py) = (cx + dx, cy + dy);
            if d > radius * radius
                || px < 0
                || py < 0
                || px >= info.width as i32
                || py >= info.height as i32
            {
                continue;
            }
            let u = (dx + scale * 4 * number.len() as i32 - scale).div_euclid(2 * scale);
            let v = (dy + 5 * scale).div_euclid(2 * scale);
            let digit = u >= 0
                && (0..5).contains(&v)
                && u % 4 < 3
                && number.as_bytes().get((u / 4) as usize).is_some_and(|&n| {
                    DIGITS[(n - b'0') as usize][v as usize] & (4 >> (u % 4)) != 0
                });
            let color = if digit || d > (radius - 2 * scale).pow(2) {
                [255, 255, 255, 255]
            } else {
                [20, 55, 176, 255]
            };
            let at = py as usize * info.line_size + px as usize * channels;
            pixels[at..at + channels].copy_from_slice(&color[..channels]);
        }
    }
}

fn encode(info: png::OutputInfo, pixels: &[u8]) -> Result<String, String> {
    let mut out = vec![];
    let mut encoder = png::Encoder::new(&mut out, info.width, info.height);
    encoder.set_color(info.color_type);
    encoder.set_compression(png::Compression::Fast);
    encoder
        .write_header()
        .and_then(|mut w| w.write_image_data(pixels))
        .map_err(|_| "annotation encoding failed")?;
    Ok(base64_simd::STANDARD.encode_to_string(out))
}

// Rectangles are clipped PNG coordinates. Place badges on alternate sides
// when small targets are closer together than the diameter of a badge.
pub(super) fn mark(encoded: &str, rects: &[Rect], dpr: f64) -> Result<String, String> {
    let (info, mut pixels) = decode(encoded)?;
    let scale = (dpr.round() as i32).clamp(1, 4);
    let radius = 13 * scale;
    let (width, height) = (info.width as i32, info.height as i32);
    let channels = info.color_type.samples();
    let mut centers = Vec::new();
    // Prefer flat areas. A badge on a glyph can look like clipped text.
    // Score the original raster before drawing any outlines or connectors.
    let detail = |x: i32, y: i32| {
        let mut edges = 0;
        for py in (y - radius).max(0)..=(y + radius).min(height - 1) {
            for px in (x - radius).max(1)..=(x + radius).min(width - 1) {
                if (px - x).pow(2) + (py - y).pow(2) > radius * radius {
                    continue;
                }
                let i = py as usize * info.line_size + px as usize * channels;
                if (0..3).any(|c| {
                    pixels[i + c].abs_diff(pixels[i + c - channels]) > 20
                        || (py > 0 && pixels[i + c].abs_diff(pixels[i + c - info.line_size]) > 20)
                }) {
                    edges += 1;
                }
            }
        }
        edges
    };
    let mut outlines = Vec::new();
    for r in rects {
        let (left, top, right, bottom) = (
            r.x.floor() as i32,
            r.y.floor() as i32,
            (r.x + r.width).ceil() as i32 - 1,
            (r.y + r.height).ceil() as i32 - 1,
        );
        let x = (left + right) / 2;
        let y = (top + bottom) / 2;
        let pad = radius + 7 * scale;
        let choices = [
            (x, top - pad),
            (x, bottom + pad),
            (left - pad, y),
            (right + pad, y),
            (left + pad, top - pad),
            (right - pad, top - pad),
            (left + pad, bottom + pad),
            (right - pad, bottom + pad),
        ];
        let (cx, cy) = choices
            .into_iter()
            .map(|(a, b)| {
                (
                    a.clamp(radius, (width - 1 - radius).max(radius)),
                    b.clamp(radius, (height - 1 - radius).max(radius)),
                )
            })
            .min_by_key(|&(a, b)| {
                let collisions = centers
                    .iter()
                    .filter(|&&(u, v): &&(i32, i32)| {
                        (a - u).abs() < 2 * radius && (b - v).abs() < 2 * radius
                    })
                    .count();
                let overlaps = rects
                    .iter()
                    .filter(|r| {
                        (a + radius) as f64 > r.x
                            && ((a - radius) as f64) < r.x + r.width
                            && (b + radius) as f64 > r.y
                            && ((b - radius) as f64) < r.y + r.height
                    })
                    .count();
                (collisions, overlaps, detail(a, b))
            })
            .unwrap();
        centers.push((cx, cy));
        outlines.push((left, top, right, bottom));
    }
    let mut paint = |x: i32, y: i32, white: bool| {
        if (0..width).contains(&x) && (0..height).contains(&y) {
            let i = y as usize * info.line_size + x as usize * channels;
            let color = if white {
                [255, 255, 255, 255]
            } else {
                [20, 55, 176, 255]
            };
            pixels[i..i + channels].copy_from_slice(&color[..channels]);
        }
    };
    for (&(cx, cy), (left, top, right, bottom)) in centers.iter().zip(outlines) {
        let dx = cx.clamp(left, right) - cx;
        let dy = cy.clamp(top, bottom) - cy;
        let len = dx.abs().max(dy.abs()).max(1);
        for k in 0..=len {
            for d in -scale..=scale {
                paint(
                    cx + dx * k / len + if dy != 0 { d } else { 0 },
                    cy + dy * k / len + if dy == 0 { d } else { 0 },
                    false,
                );
            }
        }
        // Two-tone outline outside the target, preserving the interior.
        for d in 0..3 * scale {
            let white = d >= 2 * scale;
            for x in left - d..=right + d {
                paint(x, top - d, white);
                paint(x, bottom + d, white);
            }
            for y in top - d..=bottom + d {
                paint(left - d, y, white);
                paint(right + d, y, white);
            }
        }
    }
    for (i, (x, y)) in centers.into_iter().enumerate() {
        badge(&info, &mut pixels, x, y, scale, (i + 1) as u64);
    }
    encode(info, &pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tab_badges_stay_on_their_own_button_in_a_tight_row() {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 320, 160);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&vec![255; 320 * 160 * 3])
            .unwrap();
        let png = base64_simd::STANDARD.encode_to_string(bytes);
        let path = [
            serde_json::Value::Null,
            serde_json::json!({"step":1,"segment":1,"view":[0,0,160,80],"rect":[80,24,64,44]}),
            serde_json::json!({"step":2,"segment":1,"view":[0,0,160,80],"rect":[8,24,64,44]}),
        ];
        let result = annotate(&png, &path, &serde_json::json!(1)).unwrap();
        let (_, pixels) = decode(&result).unwrap();
        let pixel = |x: usize, y: usize| {
            let at = (y * 320 + x) * 3;
            &pixels[at..at + 3]
        };
        // At DPR 2, sample the blue disk outside the central digit.
        for center in [80, 224] {
            assert_eq!(pixel(center + 16, 40), [20, 55, 176]);
        }
        assert_eq!(pixel(138, 92), [255, 255, 255]);
    }

    #[test]
    fn marked_copies_keep_the_raster_and_target_interior() {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 200, 120);
        encoder.set_color(png::ColorType::Rgba);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&vec![246; 200 * 120 * 4])
            .unwrap();
        let png = base64_simd::STANDARD.encode_to_string(bytes);
        let rects = [68., 84., 100., 116.].map(|x| Rect {
            x,
            y: 55.,
            width: 10.,
            height: 10.,
        });
        let marked = mark(&png, &rects, 1.).unwrap();
        let (info, p) = decode(&marked).unwrap();
        let pixel =
            |x: usize, y: usize| &p[y * info.line_size + x * 4..y * info.line_size + x * 4 + 4];
        assert_eq!(dimensions(&marked).unwrap(), (200, 120));
        for x in [68, 84, 100, 116] {
            assert_eq!(pixel(x, 55), [20, 55, 176, 255]);
            assert_eq!(pixel(x + 4, 59), [246; 4]);
        }
        // Neighboring badges in a dense row alternate above and below.
        for (x, y) in [(72, 35), (88, 84), (104, 35), (120, 84)] {
            assert_eq!(pixel(x + 8, y), [20, 55, 176, 255]);
        }
        assert_eq!(pixel(0, 0), [246; 4]);
    }

    #[test]
    fn badge_avoids_text_in_the_row_above() {
        let mut bytes = Vec::new();
        let mut pixels = vec![255; 100 * 100 * 3];
        for y in 23..33 {
            for x in (43..57).step_by(2) {
                let i = (y * 100 + x) * 3;
                pixels[i..i + 3].fill(0);
            }
        }
        let mut encoder = png::Encoder::new(&mut bytes, 100, 100);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();
        let png = base64_simd::STANDARD.encode_to_string(bytes);
        let result = mark(
            &png,
            &[Rect {
                x: 45.,
                y: 48.,
                width: 10.,
                height: 10.,
            }],
            1.,
        )
        .unwrap();
        let (_, marked) = decode(&result).unwrap();
        assert_eq!(marked[..40 * 300], pixels[..40 * 300]);
        assert_ne!(marked[66 * 300..], pixels[66 * 300..]);
    }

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
