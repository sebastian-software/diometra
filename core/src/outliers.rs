//! Relative observations. No property value is intrinsically a design error.

#[derive(Clone, Copy, Debug)]
pub struct Extension {
    /// Distance beyond the document's inline scroll edge, in CSS pixels.
    pub excess: f64,
    /// Furthest edge of any composed ancestor on the same side.
    pub ancestor: f64,
}

/// Preserve distinct branches and children extending beyond their parents.
/// scrollWidth is integral while bounding boxes retain fractional pixels.
pub fn contributors(samples: &[Extension], overflow: f64) -> Vec<usize> {
    let mut ids: Vec<_> = (0..samples.len())
        .filter(|&i| {
            let s = samples[i];
            s.excess.round() > s.ancestor.max(0.).round() && s.excess.round() <= overflow
        })
        .collect();
    ids.sort_by(|&a, &b| samples[b].excess.total_cmp(&samples[a].excess));
    ids
}

/// Exactly one different observation against at least three equal peers.
/// Return the exception and one contrasting example in input order.
pub fn singleton<T: Eq>(values: &[T]) -> Option<(usize, usize)> {
    if values.len() < 4 {
        return None;
    }
    let peer = if values[0] == values[1] || values[0] == values[2] {
        0
    } else {
        1
    };
    let mut different = (0..values.len()).filter(|&i| values[i] != values[peer]);
    let first = different.next()?;
    different.next().is_none().then_some((first, peer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_edges_that_extend_their_branch() {
        let edges = [
            (10., 0.),
            (9., 10.),
            (10.3, 10.),
            (52.9, 10.),
            (53., 0.),
            (111., 0.),
        ]
        .map(|(excess, ancestor)| Extension { excess, ancestor });
        assert_eq!(contributors(&edges, 53.), [4, 3, 0]);
        assert!(contributors(&edges, 0.).is_empty());
    }

    #[test]
    fn names_one_exception_only_with_consistent_peers() {
        assert_eq!(singleton(&[5, 4, 4, 4]), Some((0, 1)));
        assert_eq!(singleton(&[4, 4, 4, 5]), Some((3, 0)));
        for a in [&[4, 4, 5][..], &[4, 4, 5, 5], &[4, 4, 4, 4], &[4, 3, 4, 5]] {
            assert_eq!(singleton(a), None);
        }
    }
}
