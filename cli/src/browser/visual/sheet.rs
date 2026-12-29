//! Stack frozen element crops at a shared CSS scale. The original source
//! coordinates stay available for pixel measurements (never sample this sheet).
use super::{Raster, Rect, Shot, Value, json};

const GAP: usize = 8;
const MAX_W: usize = 1600;
pub(super) const MAX_H: usize = 448;

#[derive(Default)]
pub struct Sheet {
    panels: Vec<Panel>,
}

struct Panel {
    w: usize,
    h: usize,
    pixels: Vec<u8>,
}

impl Sheet {
    pub fn add(
        &mut self,
        shot: &Shot,
        index: usize,
        row: &mut Value,
        raster: &Raster,
    ) -> Result<(), String> {
        let geometry = shot.geometry(index)?;
        row["geometry"] = json!(geometry);
        row["type"] = shot.heading(index);
        let Ok(bounds) = shot.pixels(index) else {
            row["image"] = json!("outsideCapture");
            return Ok(());
        };
        let (info, src) = raster.decode(&shot.png)?;
        let dpr = shot.meta["dpr"]
            .as_f64()
            .filter(|d| *d > 0.)
            .ok_or("missing scale")?;
        let (x, y) = (bounds.x as usize, bounds.y as usize);
        let (w, h) = (
            ((bounds.width / dpr).ceil() as usize).min(MAX_W),
            ((bounds.height / dpr).ceil() as usize).min(MAX_H),
        );
        let end_x = x + (bounds.width.min((w as f64 * dpr).ceil()) as usize);
        let end_y = y + (bounds.height.min((h as f64 * dpr).ceil()) as usize);
        if w == 0 || h == 0 || end_x > info.width as usize || end_y > info.height as usize {
            return Err("invalid sheet bounds".into());
        }
        // Average device pixels into CSS pixels. Bin edges are shared between
        // adjacent output pixels for fractional device scales.
        let mut pixels = Vec::with_capacity(w * h * 3);
        let edge = |base: usize, i: usize, end: usize| {
            (base + (i as f64 * dpr).round() as usize).min(end - 1)
        };
        for dy in 0..h {
            let top = edge(y, dy, end_y);
            let bottom = if dy + 1 == h {
                end_y
            } else {
                edge(y, dy + 1, end_y).max(top + 1)
            };
            for dx in 0..w {
                let left = edge(x, dx, end_x);
                let right = if dx + 1 == w {
                    end_x
                } else {
                    edge(x, dx + 1, end_x).max(left + 1)
                };
                let mut sum = [0usize; 3];
                for sy in top..bottom {
                    for sx in left..right {
                        let offset = sy * info.line_size + sx * info.color_type.samples();
                        for c in 0..3 {
                            sum[c] += src[offset + c] as usize;
                        }
                    }
                }
                let count = (right - left) * (bottom - top);
                pixels.extend(sum.map(|n| ((n + count / 2) / count) as u8));
            }
        }
        let offset: usize = self.panels.iter().map(|p| p.h + GAP).sum();
        let clip: Rect =
            serde_json::from_value(shot.meta["clip"].clone()).map_err(|_| "invalid clip")?;
        let rect: Rect =
            serde_json::from_value(shot.boxes[index]["rect"].clone()).map_err(|_| "invalid box")?;
        row["clipped"] = json!(
            rect.x < clip.x
                || rect.y < clip.y
                || rect.x + rect.width > clip.x + clip.width
                || rect.y + rect.height > clip.y + clip.height
        );
        row["limited"] =
            json!(end_x - x < bounds.width as usize || end_y - y < bounds.height as usize);
        row["sourcePixels"] = json!([x, y, end_x - x, end_y - y]);
        row["panelPixels"] = json!([0, offset, w, h]);
        self.panels.push(Panel { w, h, pixels });
        Ok(())
    }

    pub fn encode(self) -> Result<String, String> {
        let width = self
            .panels
            .iter()
            .map(|p| p.w)
            .max()
            .ok_or("no visible element")?;
        let height = self.panels.iter().map(|p| p.h + GAP).sum::<usize>() - GAP;
        let mut rgb = vec![112; width * height * 3];
        let mut y = 0;
        for p in self.panels {
            for line in p.pixels.chunks_exact(3 * p.w) {
                let start = y * width * 3;
                rgb[start..start + line.len()].copy_from_slice(line);
                y += 1;
            }
            y += GAP;
        }
        let mut bytes = Vec::new();
        {
            let mut writer = png::Encoder::new(&mut bytes, width as u32, height as u32);
            writer.set_color(png::ColorType::Rgb);
            writer.set_compression(png::Compression::Fast);
            writer
                .write_header()
                .map_err(|_| "PNG header")?
                .write_image_data(&rgb)
                .map_err(|_| "PNG pixels")?;
        }
        Ok(base64_simd::STANDARD.encode_to_string(bytes))
    }
}
