//! Same viewport-pixel window on both sides of one real key. The before
//! image is ephemeral. Only the small pairs and the verified after shots survive.
use super::{Shot, Value, json};
use crate::browser::visual_crop;

const GAP: usize = 6;

#[derive(Default)]
pub(super) struct Summary {
    rows: Vec<Value>,
    rgb: Vec<u8>,
    width: usize,
    height: usize,
}

pub(super) fn outside(step: &Value) -> bool {
    let Ok([x, y, w, h]) = serde_json::from_value::<[f64; 4]>(step["rect"].clone()) else {
        return false;
    };
    w > 0.
        && h > 0.
        && (x + w <= 0.
            || y + h <= 0.
            || x >= step["view"][2].as_f64().unwrap_or(f64::INFINITY)
            || y >= step["view"][3].as_f64().unwrap_or(f64::INFINITY))
}

impl Summary {
    pub(super) fn add(&mut self, before: &Shot, after: &Shot, step: &Value) -> Result<(), String> {
        let (w, h) = visual_crop::dimensions(&after.png)?;
        if visual_crop::dimensions(&before.png)? != (w, h)
            || before.meta["dpr"] != after.meta["dpr"]
        {
            return Err("viewport changed".into());
        }
        let (w, h) = (w as usize, h as usize);
        let (cw, ch) = (w.min(550), h.min(212));
        let stride = 2 * cw + GAP;
        if self.width != 0 && self.width != stride {
            return Err("different width".into());
        }
        let [x, y, width, height] = serde_json::from_value::<[f64; 4]>(step["rect"].clone())
            .map_err(|_| "no focused box")?;
        let scale = after.meta["dpr"].as_f64().ok_or("no scale")?;
        // Preserve the label and the area immediately below a disclosure.
        let left = (((x + width.min(cw as f64 / scale) / 2.) * scale - cw as f64 / 2.).max(0.)
            as usize)
            .min(w - cw);
        let top = (((y + height / 2.) * scale - ch as f64 / 3.).max(0.) as usize).min(h - ch);
        let mut row = vec![112; stride * ch * 3];
        for (i, png) in [&before.png, &after.png].into_iter().enumerate() {
            let (info, buf) = visual_crop::decode(png)?;
            let channels = info.color_type.samples();
            for dy in 0..ch {
                let base = (top + dy) * info.line_size + left * channels;
                let dst = (dy * stride + i * (cw + GAP)) * 3;
                for (src, out) in buf[base..base + cw * channels]
                    .chunks_exact(channels)
                    .zip(row[dst..dst + cw * 3].as_chunks_mut::<3>().0)
                {
                    out.copy_from_slice(&src[..3]);
                }
            }
        }
        self.width = stride;
        if self.height > 0 {
            self.rgb.resize(self.rgb.len() + GAP * stride * 3, 112);
            self.height += GAP;
        }
        self.rgb.extend(row);
        self.height += ch;
        self.rows
            .push(json!({"step":step["step"],"sourcePixels":[left,top,cw,ch],
            "scrolled":before.meta["viewport"]!=after.meta["viewport"],"offscreen":outside(step)}));
        Ok(())
    }

    pub(super) fn finish(self, data: &mut Value) -> Result<(), String> {
        if self.rows.is_empty() {
            return Ok(());
        }
        let mut encoded = Vec::new();
        {
            let mut writer = png::Encoder::new(&mut encoded, self.width as u32, self.height as u32);
            writer.set_color(png::ColorType::Rgb);
            writer.set_compression(png::Compression::Fast);
            writer
                .write_header()
                .map_err(|_| "preview header")?
                .write_image_data(&self.rgb)
                .map_err(|_| "preview pixels")?;
        }
        data["visualSummary"] = json!({"columns":["before","after"],"rows":self.rows,"gapPx":GAP});
        data["pngBase64"] = json!(base64_simd::STANDARD.encode_to_string(encoded));
        Ok(())
    }
}
