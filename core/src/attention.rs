//! Optional, versioned prompts for review. No design scores or pass/fail.
use crate::reading::Rhythm;

pub fn proximity(gaps: &Rhythm, separator: bool) -> Option<&'static str> {
    let (a, b) = (gaps.outer?, gaps.inner?);
    if a < 0. || b < 0. {
        return Some("overlapping-flow-boxes");
    }
    // A flush wrapper can include generous space after its last content.
    // Preserve the measured container gap, suppress only this review hint.
    if separator || (a <= b && gaps.content_gap.is_some_and(|gap| gap > b)) {
        return None;
    }
    if a < b {
        Some("group-gap-inversion")
    } else if a == b {
        Some("equal-group-gaps")
    } else {
        None
    }
}

pub fn wrap(lines: &[f64], hard_break: bool) -> Option<&'static str> {
    if hard_break || lines.len() < 2 {
        return None;
    }
    if lines.len() >= 4 {
        return Some("many-heading-lines");
    }
    if lines.last()? < &(lines.iter().copied().fold(0., f64::max) * 0.45) {
        return Some("short-final-line");
    }
    None
}

pub fn focus(samples: usize, hits: usize) -> Option<&'static str> {
    if samples == 0 {
        Some("no-in-viewport-samples")
    } else if hits == 0 {
        Some("focus-hit-mismatch")
    } else if hits < samples {
        Some("partial-focus-hit")
    } else {
        None
    }
}

pub fn trial(counts: [Option<usize>; 4]) -> Option<&'static str> {
    let [Some(base), Some(small), Some(wide), Some(both)] = counts else {
        return None;
    };
    if small >= base && wide >= base && both < base {
        Some("combined-change-only")
    } else if small.min(wide).min(both) < base {
        Some("line-count-sensitive")
    } else {
        None
    }
}

/// Compare two horizontal writing-mode targets in the same visual group.
/// The caller supplies rectangles in forward order, including for a reverse walk.
pub fn visual_backtrack(a: [f64; 4], b: [f64; 4], rtl: bool) -> bool {
    if !a.iter().chain(&b).all(|n| n.is_finite())
        || a[2] <= 0.
        || a[3] <= 0.
        || b[2] <= 0.
        || b[3] <= 0.
    {
        return false;
    }
    let earlier_in_row = if rtl {
        b[0] >= a[0] + a[2]
    } else {
        b[0] + b[2] <= a[0]
    };
    b[1] + b[3] <= a[1] || (earlier_in_row && b[1] < a[1] + a[3] && a[1] < b[1] + b[3])
}

pub fn target_spacing(intersections: usize, inline: bool) -> Option<&'static str> {
    (intersections > 0 && !inline).then_some("target-spacing-intersection")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compare_rows_in_their_writing_direction() {
        let first = [50., 10., 30., 18.];
        let left = [5., 12., 30., 18.];
        assert!(visual_backtrack(first, left, false));
        assert!(!visual_backtrack(first, left, true));
        assert!(!visual_backtrack(first, [5., 28., 30., 18.], false));
        assert!(visual_backtrack(first, [90., 0., 40., 10.], true));
        assert!(!visual_backtrack(first, [0.; 4], false));
    }
    #[test]
    fn content_edge_only_suppresses_non_overlapping_container_hints() {
        let mut r = Rhythm {
            outer: Some(0.),
            inner: Some(30.),
            content_gap: Some(41.),
            ..Default::default()
        };
        assert_eq!(proximity(&r, false), None);
        r.outer = Some(-2.);
        assert_eq!(proximity(&r, false), Some("overlapping-flow-boxes"));
        r.outer = Some(0.);
        r.content_gap = Some(4.);
        assert_eq!(proximity(&r, false), Some("group-gap-inversion"));
    }

    #[test]
    fn explicit_breaks_and_separators() {
        let r = Rhythm {
            outer: Some(8.),
            inner: Some(19.),
            ..Default::default()
        };
        assert_eq!(proximity(&r, false), Some("group-gap-inversion"));
        assert_eq!(proximity(&r, true), None);
        assert!(wrap(&[100., 90., 20.], true).is_none());
        assert!(wrap(&[80.; 5], false).is_some());
        assert_eq!(
            trial([Some(3), Some(3), Some(3), Some(2)]),
            Some("combined-change-only")
        );
        assert_eq!(trial([Some(3); 4]), None);
    }
}
