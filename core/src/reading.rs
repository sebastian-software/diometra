//! Structural relationships and rendered geometry. Row IDs are local to one capture.
use crate::{Rect, instruments::Index};

pub struct Node<'a> {
    pub parent: Option<usize>,
    pub rect: Rect,
    pub flow: bool,
    pub content_box: bool,
    pub inline_action: bool,
    pub section: Option<[f64; 2]>,
    pub heading: bool,
    pub heading_fragments: Option<&'a [[f64; 4]]>,
    pub labels_section: bool,
    pub lines: Option<Vec<f64>>,
    pub focused: bool,
}

#[derive(Default)]
pub struct Rhythm {
    pub section: Option<usize>,
    pub previous: Option<usize>,
    pub previous_content: Option<usize>,
    pub content_gap: Option<f64>,
    pub following: Option<usize>,
    pub inline_action: Option<usize>,
    pub relation: &'static str,
    pub outer: Option<f64>,
    pub inner: Option<f64>,
    pub box_gap: Option<f64>,
}

#[derive(Default)]
pub struct Reading {
    pub rhythm: Index,
    pub wrapping: Index,
    pub focus: Index,
    pub links: Vec<Rhythm>,
}

// Range often yields several adjacent fragments for one line of styled text.
// Keep the union width, not the sum of widths across overlapping fragments.
pub fn line_widths(fragments: &[[f64; 4]]) -> Option<Vec<f64>> {
    let mut bands: Vec<[f64; 4]> = Vec::new();
    for &[x, y, w, h] in fragments {
        if w <= 0. || h <= 0. || !(x + w).is_finite() || !(y + h).is_finite() {
            return None;
        }
        let mid = y + h / 2.;
        if let Some([l, r, center, height]) = bands.last_mut() {
            if (mid - *center).abs() <= 0.35 * h.min(*height) {
                *l = l.min(x);
                *r = r.max(x + w);
                continue;
            }
            if mid < *center || x >= *r || x + w <= *l {
                return None;
            }
        }
        bands.push([x, x + w, mid, h])
    }
    (!bands.is_empty()).then(|| bands.iter().map(|b| b[1] - b[0]).collect())
}

fn same_column(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width
}

// Adjacent text fragments can share a line while the union of a wrapped
// heading intersects an action. Preserve real collisions and unknowns.
fn beside_heading(heading: &Node<'_>, action: &Node<'_>) -> bool {
    if !action.inline_action
        || action.parent != heading.parent
        || action.heading
        || action.section.is_some()
    {
        return false;
    }
    let Some(fragments) = heading.heading_fragments else {
        return false;
    };
    let a = action.rect;
    let center = a.y + a.height / 2.;
    let mut beside = false;
    for &[x, y, width, height] in fragments {
        if a.y < y + height && y < a.y + a.height && a.x < x + width && x < a.x + a.width {
            return false;
        }
        beside |= y <= center && center < y + height;
    }
    beside
}

fn boundary(nodes: &[Node<'_>], id: usize, prev: usize) -> Rhythm {
    let a = &nodes[prev];
    let b = &nodes[id];
    let siblings = a.section.is_some();
    let mut r = Rhythm {
        section: Some(id),
        previous: Some(prev),
        relation: if siblings {
            "section-siblings"
        } else {
            "block-before-section"
        },
        ..Default::default()
    };
    if same_column(a.rect, b.rect) {
        let gap = b.rect.y - a.rect.y - a.rect.height;
        r.box_gap = Some(gap);
        r.outer = Some(gap + a.section.map_or(0., |s| s[1]) + b.section.map_or(0., |s| s[0]));
    }
    r
}

pub fn analyze(nodes: &[Node<'_>]) -> Reading {
    let mut result = Reading::default();
    let mut prev = vec![None; nodes.len()];
    let mut next = prev.clone();
    let mut owner = prev.clone();
    let mut first = prev.clone();
    let mut child = prev.clone();
    let mut tail = vec![None; nodes.len() + 1];
    // Parent order has already been validated by instruments::measure.
    for (i, n) in nodes.iter().enumerate() {
        owner[i] = n.parent.and_then(|p| {
            if nodes[p].section.is_some() {
                Some(p)
            } else {
                owner[p]
            }
        });
        if !n.flow {
            continue;
        }
        if n.heading
            && let Some(s) = owner[i]
        {
            if n.labels_section {
                first[s] = Some(i)
            } else {
                first[s].get_or_insert(i);
            }
        }
        if let Some(p) = n.parent {
            child[p].get_or_insert(i);
        }
        let parent = n.parent.unwrap_or(nodes.len());
        prev[i] = tail[parent];
        if let Some(a) = prev[i] {
            next[a] = Some(i)
        }
        tail[parent] = Some(i);
    }
    for (i, n) in nodes.iter().enumerate() {
        let mut r = Rhythm::default();
        if n.focused {
            result.focus.add("active", i)
        }
        if n.section.is_some()
            && n.flow
            && let Some(p) = prev[i]
            && nodes[p].section.is_some()
        {
            r = boundary(nodes, i, p);
            if first[i].is_none()
                && let Some(a) = child[i]
                && let Some(b) = next[a]
                && nodes[a].section.is_none()
                && nodes[b].section.is_none()
                && same_column(nodes[a].rect, nodes[b].rect)
            {
                r.inner = Some(nodes[b].rect.y - nodes[a].rect.y - nodes[a].rect.height);
                r.following = Some(b);
                r.relation = "section-children";
            }
            result.rhythm.add("sectionPair", i);
            result.rhythm.add("all", i);
        }
        if n.heading {
            result.wrapping.add("all", i);
            if let Some(widths) = &n.lines {
                result.wrapping.add(format!("lines:{}", widths.len()), i);
                if widths.len() > 1 {
                    result.wrapping.add("multiline", i)
                }
            } else {
                result.wrapping.add("unknown", i)
            }
            if n.flow {
                let section = owner[i];
                let lead = section.filter(|&s| first[s] == Some(i));
                let neighbor = |mut at: usize, links: &[Option<usize>]| {
                    while Some(at) != section {
                        if let Some(p) = links[at] {
                            return Some(p);
                        }
                        at = nodes[at].parent?;
                    }
                    None
                };
                if let Some(s) = lead {
                    r = prev[s].map_or_else(
                        || Rhythm {
                            section: Some(s),
                            relation: "first-section",
                            ..Default::default()
                        },
                        |p| boundary(nodes, s, p),
                    );
                } else {
                    r.section = section;
                    r.relation = "flow-neighbors";
                    r.previous = neighbor(i, &prev);
                    r.outer = r.previous.and_then(|p| {
                        let a = nodes[p].rect;
                        same_column(a, n.rect).then_some(n.rect.y - a.y - a.height)
                    });
                }
                let mut after = neighbor(i, &next);
                while let Some(p) = after {
                    if !beside_heading(n, &nodes[p]) {
                        break;
                    }
                    r.inline_action.get_or_insert(p);
                    after = neighbor(p, &next);
                }
                r.following = after.filter(|&p| !nodes[p].heading && nodes[p].section.is_none());
                r.inner = r.following.and_then(|p| {
                    let b = nodes[p].rect;
                    same_column(n.rect, b).then_some(b.y - n.rect.y - n.rect.height)
                });
                result.rhythm.add("all", i);
                result.rhythm.add("heading", i);
                if lead.is_some() {
                    result.rhythm.add("sectionHeading", i)
                }
                if n.labels_section {
                    result.rhythm.add("labelledBy", i)
                }
                result.rhythm.add(
                    if r.outer.is_some() && r.inner.is_some() {
                        "paired"
                    } else {
                        "incomplete"
                    },
                    i,
                );
            }
        }
        result.links.push(r);
    }
    // Fold child edges into their preceding parent in reverse tree order.
    // Keep an inner edge separate from the existing container measurement.
    let mut last: Vec<Option<usize>> = vec![None; nodes.len()];
    let bottom = |i: usize| nodes[i].rect.y + nodes[i].rect.height;
    for (i, n) in nodes.iter().enumerate().rev() {
        if !n.flow {
            continue;
        }
        if n.content_box && last[i].is_none() {
            last[i] = Some(i);
        }
        if let (Some(p), Some(child)) = (n.parent, last[i])
            && last[p].is_none_or(|a| bottom(a) < bottom(child))
        {
            last[p] = Some(child);
        }
    }
    for (i, link) in result.links.iter_mut().enumerate() {
        if let Some(content) = link.previous.and_then(|p| last[p]) {
            let a = nodes[content].rect;
            let b = nodes[i].rect;
            if same_column(a, b) {
                link.previous_content = Some(content);
                link.content_gap = Some(b.y - bottom(content));
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inline_actions_beside_text_are_not_the_body() {
        let row = |x, y, width, height| Node {
            rect: Rect::new(x, y, width, height).unwrap(),
            parent: None,
            flow: true,
            content_box: true,
            inline_action: false,
            heading: false,
            heading_fragments: None,
            section: None,
            labels_section: false,
            lines: None,
            focused: false,
        };
        let mut nodes = [
            row(0., 0., 100., 40.),
            row(50., 23., 20., 16.),
            row(0., 45., 100., 20.),
        ];
        nodes[0].heading = true;
        nodes[0].heading_fragments = Some(&[[0., 0., 100., 20.], [0., 20., 45., 20.]]);
        nodes[1].inline_action = true;
        let reading = analyze(&nodes);
        let link = &reading.links[0];
        assert_eq!(
            (link.inline_action, link.following, link.inner),
            (Some(1), Some(2), Some(5.))
        );
        nodes[1].rect.x = 40.;
        assert_eq!(analyze(&nodes).links[0].inner, Some(-17.));
        nodes[1].rect.y = 42.;
        assert_eq!(analyze(&nodes).links[0].inner, Some(2.));
    }

    #[test]
    fn fragments_are_not_lines() {
        assert_eq!(
            line_widths(&[[1., 0., 20., 20.], [21., 2., 30., 18.], [1., 19., 25., 20.]]),
            Some(vec![50., 25.])
        );
        assert!(line_widths(&[[1., 30., 20., 20.], [52., 0., 20., 20.]]).is_none());
        assert_eq!(line_widths(&[]), None);
    }
}
