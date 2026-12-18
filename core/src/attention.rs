//! Optional, versioned prompts for review. No design scores or pass/fail.
use crate::reading::Rhythm;

pub fn proximity(gaps: &Rhythm, separator: bool) -> Option<&'static str> {
    let (a, b) = (gaps.outer?, gaps.inner?);
    if a < 0. || b < 0. {
        return Some("overlapping-flow-boxes");
    }
    if separator {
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

#[cfg(test)]
mod tests {
    use super::*;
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
