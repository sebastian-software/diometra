//! Evidence from the original PNG only. Color matches do not establish glyph ownership.
use super::{Rect, Value, json};
use std::collections::HashMap;

type Rgb = [u8; 3];
// Local to a single read or comparison. Never retain decoded pages in the store.
#[derive(Default)]
pub struct Raster(std::cell::OnceCell<Result<(png::OutputInfo, Vec<u8>), String>>);

// Grayscale antialiasing can produce dozens of distinct colors along the
// segment between two paints. Only relax the majority rule when these
// intermediate shades explain the remaining samples.
fn between(rgb: Rgb, fg: Rgb, bg: Rgb) -> bool {
    let k = (0..3).max_by_key(|&i| fg[i].abs_diff(bg[i])).unwrap();
    let delta = |i: usize| i32::from(bg[i]) - i32::from(fg[i]);
    let offset = |i: usize| i32::from(rgb[i]) - i32::from(fg[i]);
    (fg[k].min(bg[k])..=fg[k].max(bg[k])).contains(&rgb[k])
        && (0..3).all(|i| (offset(i) * delta(k) - offset(k) * delta(i)).abs() <= 3 * delta(k).abs())
}

// With small type even the darkest glyph interiors can be blended. Infer
// only the backdrop and report the CSS foreground as an explicit assumption.
fn blended(colors: &[Rgb], fg: Rgb, ink: usize, area: Rect, css: &Value) -> Option<Value> {
    if colors.len() < 16 {
        return None;
    }
    let mut counts = HashMap::<Rgb, usize>::new();
    for &rgb in colors {
        *counts.entry(rgb).or_default() += 1;
    }
    let (&bg, &n) = counts.iter().max_by_key(|(_, n)| **n)?;
    if n * 100 < colors.len() * 55 || bg == fg {
        return None;
    }
    let axis = (0..3).max_by_key(|&i| fg[i].abs_diff(bg[i]))?;
    let span = fg[axis].abs_diff(bg[axis]) as usize;
    if span < 24 {
        return None;
    }
    let mut strong = 0;
    let mut supported = 0;
    let mut shades = 0;
    for (&rgb, &count) in &counts {
        if rgb == bg {
            continue;
        }
        if count * 5 >= colors.len() {
            return None;
        }
        if between(rgb, fg, bg) {
            supported += count;
            let depth = rgb[axis].abs_diff(bg[axis]) as usize;
            if depth * 100 >= span * 65 {
                strong += count;
            }
            if depth * 10 >= span && depth * 10 <= span * 9 {
                shades += 1;
            }
        }
    }
    if strong < 3 || shades < 3 || supported * 10 < (colors.len() - n) * 9 {
        return None;
    }
    Some(
        json!({"status":"css-foreground-pixel-backdrop","foreground":fg,"background":bg,
        "foregroundPixels":ink,"strongBlendPixels":strong,"backgroundPixels":n,"samplePixels":colors.len(),
        "ratio":diometra_core::contrast::ratio(fg,bg),"cssRatio":css["ratio"],"sourcePixels":area,
        "backgroundDiffers":css["background"].as_array().map(|_|css["background"]!=json!(bg))}),
    )
}

impl Raster {
    pub(super) fn decode(&self, png: &str) -> Result<&(png::OutputInfo, Vec<u8>), String> {
        self.0
            .get_or_init(|| super::super::visual_crop::decode(png))
            .as_ref()
            .map_err(Clone::clone)
    }

    pub(super) fn contrast(
        &self,
        png: &str,
        area: Rect,
        css: &Value,
        ranges: &[Rect],
    ) -> Result<Value, String> {
        let unknown = |reason| Ok(json!({"status":"unknown","reason":reason,"sourcePixels":area}));
        let Ok(fg) = serde_json::from_value::<Rgb>(css["foreground"].clone()) else {
            return unknown("unsupported-foreground");
        };
        if area.width * area.height > 262144. {
            return unknown("select-smaller-text-element");
        }
        let (info, bytes) = self.decode(png)?;
        let channels = info.color_type.samples();
        let (width, height) = (area.width as usize, area.height as usize);
        let (left, top) = (area.x as usize, area.y as usize);
        if left + width > info.width as usize || top + height > info.height as usize {
            return Err("pixel bounds exceed raster".into());
        }
        let pixel = |x: usize, y: usize| {
            let i = (top + y) * info.line_size + (left + x) * channels;
            (channels == 3 || bytes[i + 3] == 255).then(|| [bytes[i], bytes[i + 1], bytes[i + 2]])
        };
        // Include each neighbour once. Exact matches avoid treating antialiased
        // edge shades as text. Require a clear local mode in the surrounding ink gaps.
        let mut inside = vec![ranges.is_empty(); width * height];
        for r in ranges {
            let x = (r.x - area.x) as usize;
            let y = (r.y - area.y) as usize;
            for row in y..y + r.height as usize {
                inside[row * width + x..row * width + x + r.width as usize].fill(true);
            }
        }
        let mut near = vec![false; width * height];
        let mut ink = 0;
        for y in 0..height {
            for x in 0..width {
                if !inside[y * width + x] || pixel(x, y) != Some(fg) {
                    continue;
                }
                ink += 1;
                for (dx, dy) in [
                    (0, 2),
                    (0, -2),
                    (2, 0),
                    (-2, 0),
                    (3, 3),
                    (-3, 3),
                    (3, -3),
                    (-3, -3),
                ] {
                    let (u, v) = (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy));
                    if u < width && v < height {
                        near[v * width + u] = true;
                    }
                }
            }
        }
        let range_estimate = || {
            if ranges.is_empty() || inside.len() > 32768 {
                return None;
            }
            let samples: Vec<_> = inside
                .iter()
                .enumerate()
                .filter(|(_, valid)| **valid)
                .filter_map(|(i, _)| pixel(i % width, i / width))
                .collect();
            blended(&samples, fg, ink, area, css)
        };
        if ink < 3 {
            return range_estimate().map_or_else(|| unknown("insufficient-foreground-pixels"), Ok);
        }
        let mut counts = HashMap::<Rgb, usize>::new();
        let mut total = 0;
        for (i, sample) in near.into_iter().enumerate() {
            if sample
                && inside[i]
                && let Some(rgb) = pixel(i % width, i / width)
                && rgb != fg
            {
                total += 1;
                *counts.entry(rgb).or_default() += 1;
            }
        }
        let mut colors: Vec<_> = counts.into_iter().collect();
        colors.sort_unstable_by_key(|&(color, n)| (std::cmp::Reverse(n), color));
        let Some(&(bg, n)) = colors.first() else {
            return unknown("no-backdrop-samples");
        };
        let clear_mode = n * 5 >= total * 2
            && colors.get(1).is_none_or(|(_, second)| second * 4 < n)
            && colors
                .iter()
                .filter(|(color, _)| between(*color, fg, bg))
                .map(|(_, count)| count)
                .sum::<usize>()
                * 5
                >= total * 4;
        if n < 8
            || (n * 2 <= total && !clear_mode)
            || colors.get(1).is_some_and(|(_, second)| second * 5 >= total)
        {
            // Very few interior pixels may yield too few neighbours to
            // support a mode. Require agreement with a dominant range-wide
            // backdrop and reject competing local paints.
            if n < 8
                && n * 2 > total
                && ink <= 16
                && colors.get(1).is_none_or(|(_, second)| second * 5 < total)
                && let Some(mut sample) = range_estimate()
                && sample["background"] == json!(bg)
            {
                sample["status"] = json!("pixel-estimate");
                sample["backdropMethod"] = json!("text-range-mode");
                sample["neighbors"] = json!(total);
                return Ok(sample);
            }
            return unknown("ambiguous-backdrop");
        }
        let mut result = json!({"status":"pixel-estimate","sourcePixels":area,
            "foreground":fg,"foregroundPixels":ink,"background":bg,"backgroundPixels":n,"neighbors":total,
            "ratio":diometra_core::contrast::ratio(fg,bg)});
        if css["ratio"].is_number() {
            result["cssRatio"] = css["ratio"].clone();
            result["backgroundDiffers"] = json!(css["background"] != json!(bg));
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(backgrounds: [Rgb; 2]) -> Value {
        let fg = [51u8, 102, 204];
        let mut bytes = Vec::new();
        for _y in 0..16 {
            for x in 0..32 {
                bytes.extend(if x % 8 == 4 { fg } else { backgrounds[x / 16] });
            }
        }
        let mut encoded = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut encoded, 32, 16);
            encoder.set_color(png::ColorType::Rgb);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&bytes)
                .unwrap();
        }
        let area = Rect {
            x: 0.,
            y: 0.,
            width: 32.,
            height: 16.,
        };
        let css = json!({"foreground":fg,"background":[248,249,250],"ratio":5.09});
        Raster::default()
            .contrast(
                &base64_simd::STANDARD.encode_to_string(encoded),
                area,
                &css,
                &[],
            )
            .unwrap()
    }

    #[test]
    fn small_text_requires_multiple_blends_and_a_stable_background() {
        let area = Rect {
            x: 0.,
            y: 0.,
            width: 12.,
            height: 5.,
        };
        let check = |colors: &[Rgb]| blended(colors, [0; 3], 0, area, &Value::Null);
        let mut sample = vec![[220; 3]; 50];
        assert!(check(&sample).is_none());
        sample.extend([[70; 3], [45; 3], [40; 3], [120; 3], [100; 3], [88; 3]]);
        let value = check(&sample).unwrap();
        assert_eq!(value["status"], "css-foreground-pixel-backdrop");
        assert_eq!(value["foregroundPixels"], 0);
        sample.extend([[220, 20, 20]; 8]);
        assert!(check(&sample).is_none());
    }
    #[test]
    fn sparse_exact_ink_needs_a_text_range_and_local_agreement() {
        let area = Rect {
            x: 0.,
            y: 0.,
            width: 30.,
            height: 1.,
        };
        let mut bytes = vec![255u8; 90];
        bytes[30..39].fill(0);
        for (i, color) in [45, 80, 155].iter().enumerate() {
            bytes[60 + i * 3..63 + i * 3].fill(*color);
        }
        let mut png = Vec::new();
        {
            let mut writer = png::Encoder::new(&mut png, 30, 1);
            writer.set_color(png::ColorType::Rgb);
            writer
                .write_header()
                .unwrap()
                .write_image_data(&bytes)
                .unwrap();
        }
        let image = base64_simd::STANDARD.encode_to_string(png);
        let css = json!({"foreground":[0,0,0]});
        let raster = Raster::default();
        let sample = raster.contrast(&image, area, &css, &[area]).unwrap();
        assert_eq!(sample["backdropMethod"], "text-range-mode");
        assert_eq!(sample["ratio"], 21.);
        assert_eq!(
            raster.contrast(&image, area, &css, &[]).unwrap()["status"],
            "unknown"
        );
    }

    #[test]
    fn checks_two_paints_and_rejects_competing_backdrops() {
        let lavender = [221, 221, 255];
        let v = sample([lavender; 2]);
        assert_eq!(v["backgroundDiffers"], true);
        assert_eq!(v["background"], json!(lavender));
        assert!((v["ratio"].as_f64().unwrap() - 4.053).abs() < 0.001);
        assert_eq!(sample([lavender, [255; 3]])["reason"], "ambiguous-backdrop");
        assert!(between([96, 134, 218], [51, 102, 204], lavender));
        assert!(!between([0, 240, 240], [51, 102, 204], lavender));
    }
}
