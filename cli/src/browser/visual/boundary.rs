//! Pick one visibly changing, shared node. A media match alone is not
//! evidence of a layout change. Never join by selector or by DOM position.
use super::{Rect, Shot};
use std::collections::HashMap;

fn clipped(r: Rect, width: f64) -> bool {
    r.x < -0.5 || r.x + r.width > width + 0.5
}

fn overlaps(a: Rect, b: Rect) -> bool {
    let w = ((a.x + a.width).min(b.x + b.width) - a.x.max(b.x)).max(0.);
    let h = ((a.y + a.height).min(b.y + b.height) - a.y.max(b.y)).max(0.);
    w * h > 0.75 * (a.width * a.height).min(b.width * b.height)
}

impl Shot {
    #[cfg(test)]
    fn boundary_change(&self, after: &Self) -> Option<(usize, &'static str)> {
        self.boundary_changes(after).into_iter().next()
    }

    pub fn boundary_changes(&self, after: &Self) -> Vec<(usize, &'static str)> {
        if !self.same_document(after) {
            return vec![];
        }
        let Some(width) = self.meta["viewport"]["width"].as_f64() else {
            return vec![];
        };
        let Some(next_width) = after.meta["viewport"]["width"].as_f64() else {
            return vec![];
        };
        // A wide, visually clipped descendant (for example an expanded
        // link hit area) need not cause horizontal document overflow.
        let overflow_changed = self.meta["overflowXPx"] != after.meta["overflowXPx"];
        let lookup: HashMap<_, _> = after
            .nodes
            .iter()
            .enumerate()
            .map(|(i, id)| (*id, i))
            .collect();
        let mut ranked = vec![];
        for (i, id) in self.nodes.iter().enumerate() {
            let Some(&j) = lookup.get(id) else { continue };
            let b = &self.boxes[i];
            let tag = b["tag"].as_str().unwrap_or_default();
            if matches!(tag, "html" | "body") {
                continue;
            }
            let (Ok(r), Ok(s)) = (self.geometry(i), after.geometry(j)) else {
                continue;
            };
            if r.width.min(s.width).min(r.height).min(s.height) < 8. {
                continue;
            }
            let landmark = matches!(
                tag,
                "header" | "nav" | "form" | "section" | "aside" | "main" | "footer"
            ) || matches!(
                b["structure"]["identity"]["role"].as_str(),
                Some("region" | "banner" | "navigation" | "search" | "dialog")
            );
            let (priority, reason) =
                if overflow_changed && clipped(r, width) != clipped(s, next_width) {
                    (5, "horizontal-clipping")
                } else if b["headingLines"].is_number()
                    && after.boxes[j]["headingLines"].is_number()
                    && b["headingLines"] != after.boxes[j]["headingLines"]
                {
                    (4, "heading-lines")
                } else if (r.height - s.height).abs() >= 8. {
                    (3, "height")
                } else if (r.width - s.width).abs() >= 16. {
                    (2, "width")
                } else if (r.x - s.x).abs() >= 16. && (landmark || b["control"].is_object()) {
                    (1, "horizontal-position")
                } else {
                    continue;
                };
            // Avoid large wrappers whose changing edge is beyond the panel.
            // Keep the first DOM occurrence on ties.
            let fits = r.height.max(s.height) <= super::sheet::MAX_H as f64;
            let score = (
                fits,
                priority,
                landmark,
                b["control"].is_object(),
                r.width.min(s.width) as u32,
            );
            ranked.push((score, i, reason, r, s));
        }
        ranked.sort_by_key(|item| std::cmp::Reverse(item.0));
        let mut chosen = Vec::new();
        let mut regions = Vec::new();
        for (_, i, reason, r, s) in ranked {
            if regions
                .iter()
                .any(|&(a, b)| overlaps(r, a) && overlaps(s, b))
            {
                continue;
            }
            regions.push((r, s));
            chosen.push((i, reason));
            if chosen.len() == 3 {
                break;
            }
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture(width: i32) -> Shot {
        Shot {
            meta: json!({"viewport":{"x":0,"y":0,"width":width},"overflowXPx":0}),
            epoch: 1,
            nodes: vec![11, 22],
            boxes: vec![
                json!({"tag":"a","rect":{"x":300,"y":0,"width":200,"height":24}}),
                json!({"tag":"div","rect":{"x":0,"y":0,"width":width,"height":80}}),
            ],
            styles: vec![],
            rows: vec![],
            png: String::new(),
            object: String::new(),
            group: String::new(),
        }
    }

    #[test]
    fn ignore_fluid_width_replacements_and_navigation() {
        let a = fixture(600);
        let mut b = fixture(601);
        assert_eq!(a.boundary_change(&b), None);
        b.boxes[1]["rect"]["height"] = json!(160);
        b.nodes[1] = 33;
        assert_eq!(a.boundary_change(&b), None);
        b.nodes[1] = 22;
        b.epoch = 2;
        assert_eq!(a.boundary_change(&b), None);
    }

    #[test]
    fn distinguish_page_overflow_from_a_clipped_descendant() {
        let a = fixture(499);
        let mut b = fixture(500);
        b.nodes.reverse();
        b.boxes.reverse();
        b.boxes[0]["rect"]["height"] = json!(120);
        assert_eq!(a.boundary_change(&b), Some((1, "height")));
        b.meta["overflowXPx"] = json!(9);
        b.boxes[1]["rect"]["x"] = json!(309);
        // Both boxes now extend beyond the page. Neither just became clipped.
        assert_eq!(a.boundary_change(&b), Some((1, "height")));
        let wider = fixture(501);
        assert_eq!(wider.boundary_change(&b), Some((0, "horizontal-clipping")));
    }
}
