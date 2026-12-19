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
    /// Nonnegative separation of bounding box projections, in CSS pixels.
    pub horizontal_gap: f64,
    pub vertical_gap: f64,
    /// Positive area only. An edge or corner contact does not overlap.
    pub rectangles_overlap: bool,
    pub center_distance: f64,
    pub box_distance: f64,
    pub circle_clearance: Option<f64>,
    pub target_clearance: f64,
}

impl Spacing {
    /// Only small peers have a spacing circle.
    pub fn spacing_circles_overlap(&self) -> Option<bool> {
        self.circle_clearance.map(|gap| gap < 0.)
    }

    pub fn circle_overlaps_peer_rect(&self) -> bool {
        self.target_clearance < 0.
    }

    pub fn intersects(&self) -> bool {
        self.spacing_circles_overlap() == Some(true) || self.circle_overlaps_peer_rect()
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
    let gap_x = target.x.max(peer.x) - (target.x + target.width).min(peer.x + peer.width);
    let gap_y = target.y.max(peer.y) - (target.y + target.height).min(peer.y + peer.height);
    Some(Spacing {
        horizontal_gap: gap_x.max(0.),
        vertical_gap: gap_y.max(0.),
        rectangles_overlap: gap_x < 0. && gap_y < 0.,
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
    /// Unordered pairs with a spacing intersection in at least one direction.
    pub intersecting_pairs: usize,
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
            let mut intersects = false;
            for (target, peer) in [(a, b), (b, a)] {
                if let Some(pair) = spacing(target.rect, peer.rect)
                    && pair.intersects()
                {
                    intersects = true;
                    let entry = result.conflicts.entry(target.id).or_default();
                    entry.count += 1;
                    if entry.examples.len() < 5 {
                        entry.examples.push((peer.id, pair));
                    }
                }
            }
            result.intersecting_pairs += usize::from(intersects);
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
    fn carousel_dots_have_a_gap_even_when_spacing_circles_overlap() {
        let a = rect(439.734375, 270.140625, 20.796875, 9.59375);
        let b = rect(468.1875, 270.140625, 9.59375, 9.59375);
        for pair in [spacing(a, b).unwrap(), spacing(b, a).unwrap()] {
            assert_eq!((pair.horizontal_gap, pair.vertical_gap), (7.65625, 0.));
            assert!(!pair.rectangles_overlap);
            assert_eq!(pair.spacing_circles_overlap(), Some(true));
            assert!(!pair.circle_overlaps_peer_rect());
        }
    }

    #[test]
    fn axis_gaps_separate_touch_from_positive_area() {
        let a = rect(-8., -8., 16., 16.);
        let diagonal = spacing(a, rect(10., 11., 2., 2.)).unwrap();
        assert_eq!((diagonal.horizontal_gap, diagonal.vertical_gap), (2., 3.));
        assert!(!diagonal.rectangles_overlap);
        let touching = spacing(a, rect(-4., 8., 24., 24.)).unwrap();
        assert_eq!((touching.horizontal_gap, touching.vertical_gap), (0., 0.));
        assert!(!touching.rectangles_overlap);
        assert!(touching.circle_overlaps_peer_rect());
        assert_eq!(touching.spacing_circles_overlap(), None);
        let inside = spacing(a, rect(-2., -2., 4., 4.)).unwrap();
        assert!(inside.rectangles_overlap);
        assert_eq!((inside.horizontal_gap, inside.vertical_gap), (0., 0.));
    }

    #[test]
    fn count_a_pair_once_even_when_only_one_direction_intersects() {
        let rows = [rect(0., 0., 16., 16.), rect(16., 0., 100., 12.)]
            .into_iter()
            .enumerate()
            .map(|(id, rect)| Candidate {
                id,
                rect,
                inline: false,
                excluded: false,
                samples: 0,
                hits: 0,
            })
            .collect::<Vec<_>>();
        let result = analyze(&rows);
        assert_eq!(result.intersecting_pairs, 1);
        assert_eq!(result.index.count("intersection"), 1);
        assert_eq!(result.conflicts[&0].examples[0].0, 1);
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
        assert_eq!(result.intersecting_pairs, MAX_PAIRS);
        assert_eq!(result.conflicts[&0].examples.len(), 5);
        assert_eq!(result.conflicts[&0].count, 709);
        assert_eq!(result.index.0["intersection"].occurrences, MAX_PAIRS * 2);
        assert_eq!(result.index.count("intersection"), 710);
    }
}
