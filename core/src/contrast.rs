//! sRGB color contrast for known, solid CSS backgrounds.
fn luminance(rgb: [u8; 3]) -> f64 {
    let [r, g, b] = rgb.map(|channel| {
        let c = f64::from(channel) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn ratio(foreground: [u8; 3], background: [u8; 3]) -> f64 {
    let a = luminance(foreground);
    let b = luminance(background);
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn symmetric_srgb_ratios() {
        let white = [255; 3];
        let gray = [119; 3];
        assert_eq!(ratio(white, [0; 3]), 21.0);
        assert_eq!(ratio(white, white), 1.0);
        assert_eq!(ratio(white, gray), ratio(gray, white));
        assert!((ratio(white, gray) - 4.47809).abs() < 0.00001);
    }
}
