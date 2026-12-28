//! Geometry and UI measurements over viewport-relative bounding rectangles, in CSS pixels.
//! Optional review heuristics are isolated in attention. No browser or serialization dependencies.
pub mod attention;
pub mod contrast;
pub mod families;
pub mod hierarchy;
pub mod instruments;
pub mod labels;
pub mod outliers;
pub mod predicate;
pub mod reading;
pub mod shadow;
pub mod statistics;
pub mod targets;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Rect {
    /// Reject negative dimensions, non-finite numbers and unrepresentable edges.
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Option<Self> {
        (width >= 0.
            && height >= 0.
            && [x, y, width, height, x + width, y + height]
                .iter()
                .all(|n| n.is_finite()))
        .then_some(Self {
            x,
            y,
            width,
            height,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Relations {
    pub left_delta: f64,
    pub top_delta: f64,
    pub gap_y: f64,
    pub intersection_area: f64,
}

/// B relative to A. Gap is B.top - A.bottom, irrespective of horizontal position.
/// Intersection of axis-aligned bounding boxes says nothing about paint order.
pub fn relate(a: Rect, b: Rect) -> Option<Relations> {
    let w = ((a.x + a.width).min(b.x + b.width) - a.x.max(b.x)).max(0.);
    let h = ((a.y + a.height).min(b.y + b.height) - a.y.max(b.y)).max(0.);
    let r = Relations {
        left_delta: b.x - a.x,
        top_delta: b.y - a.y,
        gap_y: b.y - (a.y + a.height),
        intersection_area: w * h,
    };
    [r.left_delta, r.top_delta, r.gap_y, r.intersection_area]
        .iter()
        .all(|n| n.is_finite())
        .then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directed_fractional_gaps_and_symmetric_intersection() {
        let a = Rect::new(-2., 0., 10., 10.).unwrap();
        let b = Rect::new(0.5, 8., 12., 6.).unwrap();
        let ab = relate(a, b).unwrap();
        let ba = relate(b, a).unwrap();
        assert_eq!(ab.left_delta, 2.5);
        assert_eq!(ab.gap_y, -2.);
        assert_eq!(ab.intersection_area, 15.);
        assert_eq!(ba.intersection_area, ab.intersection_area);
        assert_eq!(ba.left_delta, -ab.left_delta);
    }
    #[test]
    fn zero_width_is_valid_and_overlap_on_one_axis_is_not_area() {
        let a = Rect::new(0., 0., 10., 10.).unwrap();
        let b = Rect::new(20., 5., 0., 10.).unwrap();
        assert_eq!(relate(a, b).unwrap().intersection_area, 0.);
        assert!(Rect::new(0., 0., -1., 10.).is_none());
        assert!(Rect::new(f64::NAN, 0., 1., 1.).is_none());
    }
}
