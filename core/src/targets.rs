//! WCAG 2.5.8 spacing geometry over candidate boxes. Exceptions require review.
use crate::{Rect, instruments::Index};
use std::collections::BTreeMap;

pub const DIAMETER: f64 = 24.;
const RADIUS: f64 = DIAMETER / 2.;
const MAX_PAIRS: usize = 250_000;

pub fn small(r: Rect) -> bool {
    r.width < DIAMETER || r.height < DIAMETER
}

pub fn center(r: Rect) -> [f64; 2] {
    [r.x + r.width / 2., r.y + r.height / 2.]
}

#[derive(Debug)]
pub struct Spacing {
    pub center_distance: f64,
    pub box_distance: f64,
    pub circle_clearance: Option<f64>,
    pub target_clearance: f64,
}

impl Spacing {
    pub fn intersects(&self) -> bool {
        self.circle_clearance.is_some_and(|gap| gap < 0.) || self.target_clearance < 0.
    }
}

/// Directed test. Even a very wide, short peer can intersect the circle at one end.
pub fn spacing(target: Rect, peer: Rect) -> Option<Spacing> {
    if !small(target) {
        return None;
    }
    let [x, y] = center(target);
    let [px, py] = center(peer);
    let distance = (x - px).hypot(y - py);
    let dx = x - x.clamp(peer.x, peer.x + peer.width);
    let dy = y - y.clamp(peer.y, peer.y + peer.height);
    let box_distance = dx.hypot(dy);
    Some(Spacing {
        center_distance: distance,
        box_distance,
        circle_clearance: small(peer).then_some(distance - DIAMETER),
        target_clearance: box_distance - RADIUS,
    })
}

pub struct Candidate {
    pub id: usize,
    pub rect: Rect,
    pub inline: bool,
    pub excluded: bool,
    pub samples: usize,
    pub hits: usize,
}

#[derive(Default)]
pub struct Intersections {
    pub count: usize,
    pub examples: Vec<(usize, Spacing)>,
}

#[derive(Default)]
pub struct Targets {
    pub index: Index,
    pub conflicts: BTreeMap<usize, Intersections>,
    pub checked: usize,
    pub truncated: bool,
}

pub fn analyze(rows: &[Candidate]) -> Targets {
    let mut result = Targets::default();
    let mut sweep = Vec::new();
    for row in rows {
        let id = row.id;
        let r = row.rect;
        if row.excluded || r.width == 0. || r.height == 0. {
            result.index.add("excluded", id);
            continue;
        }
        result.index.add("all", id);
        if small(r) {
            result.index.add("small", id)
        }
        if row.inline {
            result.index.add("inline", id)
        }
        if row.samples == 0 {
            result.index.add("unsampled", id)
        } else if row.hits < row.samples {
            result.index.add("hitMismatch", id)
        }
        // Include both the rectangle and its review circle in the sweep envelope.
        let cy = center(r)[1];
        sweep.push((
            (cy - RADIUS).min(r.y),
            (cy + RADIUS).max(r.y + r.height),
            row,
        ));
    }
    sweep.sort_by(|a, b| a.0.total_cmp(&b.0));
    'scan: for (i, &(_, bottom, a)) in sweep.iter().enumerate() {
        for &(top, _, b) in &sweep[i + 1..] {
            if top >= bottom {
                break;
            }
            if result.checked == MAX_PAIRS {
                result.truncated = true;
                break 'scan;
            }
            result.checked += 1;
            for (target, peer) in [(a, b), (b, a)] {
                if let Some(pair) = spacing(target.rect, peer.rect)
                    && pair.intersects()
                {
                    let entry = result.conflicts.entry(target.id).or_default();
                    entry.count += 1;
                    if entry.examples.len() < 5 {
                        entry.examples.push((peer.id, pair));
                    }
                }
            }
        }
    }
    for (&id, peers) in &result.conflicts {
        for _ in 0..peers.count {
            result.index.add("intersection", id)
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect::new(x, y, w, h).unwrap()
    }
    #[test]
    fn circles_touch_and_diagonal_distance_counts() {
        let a = rect(0., 0., 16., 16.);
        let check = |x, y| spacing(a, rect(x, y, 16., 16.)).unwrap().intersects();
        assert!(check(23.99, 0.));
        assert!(!check(24., 0.));
        assert!(check(16., 16.));
        assert!(!check(17., 17.));
        assert!(spacing(rect(0., 0., 24., 24.), a).is_none());
    }
    #[test]
    fn circle_against_large_and_wide_short_peers() {
        let a = rect(0., 0., 16., 16.);
        assert!(!spacing(a, rect(20., 0., 24., 24.)).unwrap().intersects());
        assert!(spacing(a, rect(19.9, 0., 24., 24.)).unwrap().intersects());
        let b = rect(16., 0., 100., 12.);
        assert!(spacing(a, b).unwrap().intersects());
        assert!(!spacing(b, a).unwrap().intersects());
    }
    #[test]
    fn bounded_sweep_preserves_both_directions() {
        let mut rows: Vec<_> = (0..710)
            .map(|id| Candidate {
                id,
                rect: rect(0., id as f64 * 24., 12., 12.),
                inline: false,
                excluded: false,
                samples: 0,
                hits: 0,
            })
            .collect();
        assert_eq!(analyze(&rows).checked, 0);
        for row in &mut rows {
            row.rect = rect(0., 0., 12., 12.)
        }
        let result = analyze(&rows);
        assert!(result.truncated);
        assert_eq!(result.conflicts[&0].examples.len(), 5);
        assert_eq!(result.conflicts[&0].count, 709);
        assert_eq!(result.index.0["intersection"].occurrences, MAX_PAIRS * 2);
        assert_eq!(result.index.count("intersection"), 710);
    }
}
