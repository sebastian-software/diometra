//! Small WebAssembly bridge for the four local examples on diometra.dev.
use diometra_core::{Rect, attention, reading, targets};
use std::cell::RefCell;

#[unsafe(no_mangle)]
pub extern "C" fn clearance(size: f64, gap: f64) -> f64 {
    let a = Rect::new(0., 0., size, size);
    let b = Rect::new(size + gap, 0., size, size);
    a.zip(b)
        .and_then(|(a, b)| targets::spacing(a, b))
        .and_then(|s| s.circle_clearance)
        .unwrap_or(f64::NAN)
}

#[unsafe(no_mangle)]
pub extern "C" fn diameter() -> f64 {
    targets::DIAMETER
}

#[unsafe(no_mangle)]
pub extern "C" fn proximity(outer: f64, inner: f64) -> u32 {
    let gaps = reading::Rhythm {
        outer: Some(outer),
        inner: Some(inner),
        ..Default::default()
    };
    match attention::proximity(&gaps, false) {
        Some("group-gap-inversion") => 1,
        Some("equal-group-gaps") => 2,
        _ => 0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn backtrack(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    x2: f64,
    y2: f64,
    w2: f64,
    h2: f64,
) -> bool {
    attention::visual_backtrack([x, y, w, h], [x2, y2, w2, h2], false)
}

thread_local! {
    static FRAGMENTS: RefCell<Vec<[f64; 4]>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn fragment(x: f64, y: f64, w: f64, h: f64) {
    FRAGMENTS.with_borrow_mut(|v| v.push([x, y, w, h]));
}

#[unsafe(no_mangle)]
pub extern "C" fn wrapping() -> u32 {
    let Some(widths) = reading::line_widths(&FRAGMENTS.take()) else {
        return 0;
    };
    let hint = match attention::wrap(&widths, false) {
        Some("many-heading-lines") => 1,
        Some("short-final-line") => 2,
        _ => 0,
    };
    (widths.len() as u32) << 8 | hint
}
