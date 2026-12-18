//! Compare local title slots. A difference is evidence, never a prescribed rank.
use crate::instruments::Index;
use std::collections::BTreeMap;

pub struct Title<'a> {
    pub id: usize,
    pub owner: Option<usize>,
    pub parent: Option<usize>,
    pub group_kind: &'a str,
    pub inset: [f64; 2],
    pub typography: usize,
    pub authored: bool,
    pub labels_owner: bool,
    pub role: Option<&'a str>,
    pub level: Option<u64>,
}

#[derive(Default)]
pub struct Hierarchy {
    pub index: Index,
    pub comparisons: BTreeMap<usize, Comparison>,
}

pub struct Comparison {
    pub peer: Option<usize>,
    pub status: &'static str,
}

fn similar(a: &Title<'_>, b: &Title<'_>) -> bool {
    a.owner.is_some()
        && a.owner != b.owner
        && a.parent.is_some()
        && a.parent == b.parent
        && a.group_kind == b.group_kind
        && a.typography == b.typography
        && a.inset
            .iter()
            .zip(b.inset)
            .all(|(x, y)| (x - y).abs() <= 2.)
}

fn status(a: &Title<'_>, b: &Title<'_>) -> &'static str {
    match (a.role, b.role) {
        (None, _) | (_, None) => "unknown",
        (Some("heading"), Some("heading")) => match (a.level, b.level) {
            (Some(x), Some(y)) if x > 0 && y > 0 => {
                if x == y {
                    "sameLevel"
                } else {
                    "levelDifference"
                }
            }
            _ => "unknown",
        },
        (Some("heading"), _) | (_, Some("heading")) => "roleDifference",
        _ => "unknown",
    }
}

pub fn analyze(titles: &[Title<'_>]) -> Hierarchy {
    let mut report = Hierarchy::default();
    // An explicitly linked heading wins over an earlier incidental heading.
    let mut primary = BTreeMap::new();
    for t in titles.iter().filter(|t| t.authored) {
        if let Some(owner) = t.owner {
            let first = primary.entry(owner).or_insert(t);
            if t.labels_owner && !first.labels_owner {
                *first = t
            }
        }
    }
    let anchors: Vec<_> = titles
        .iter()
        .filter(|t| t.authored && t.owner.is_none_or(|o| primary[&o].id == t.id))
        .collect();
    for t in titles {
        let local = t.owner.and_then(|o| primary.get(&o));
        if local.is_some_and(|first| first.id != t.id) {
            continue;
        }
        let mut peers = anchors.iter().copied().filter(|other| similar(t, other));
        // A text-only sibling is a candidate only if its slot matches a real heading.
        let peer = if t.authored {
            peers.rfind(|p| p.id < t.id)
        } else {
            let Some(reference) = peers.find(|p| p.role == Some("heading")) else {
                continue;
            };
            Some(reference)
        };
        let result = if let Some(other) = peer {
            status(t, other)
        } else if titles.iter().any(|other| {
            similar(t, other)
                && other.owner.is_some_and(|o| {
                    primary
                        .get(&o)
                        .map_or(t.role == Some("heading"), |head| head.id == other.id)
                })
        }) {
            "reference"
        } else {
            "unpaired"
        };
        report.index.add("all", t.id);
        report.index.add("outline", t.id);
        report.index.add(result, t.id);
        if peer.is_some() {
            report.index.add("pairs", t.id)
        }
        report.comparisons.insert(
            t.id,
            Comparison {
                peer: peer.map(|p| p.id),
                status: result,
            },
        );
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    fn title(id: usize, level: u64) -> Title<'static> {
        Title {
            id,
            owner: Some(id - 1),
            parent: Some(0),
            group_kind: "article",
            inset: [10., 20.],
            typography: 0,
            authored: true,
            labels_owner: false,
            role: Some("heading"),
            level: Some(level),
        }
    }
    #[test]
    fn compares_local_slots_only() {
        let mut far = title(8, 3);
        far.inset[1] += 5.;
        let mut unrelated = title(10, 4);
        unrelated.parent = Some(7);
        let mut other_style = title(12, 2);
        other_style.typography = 1;
        let r = analyze(&[
            title(2, 2),
            title(4, 3),
            title(6, 3),
            far,
            unrelated,
            other_style,
        ]);
        assert_eq!(r.index.count("levelDifference"), 1);
        assert_eq!(r.index.count("sameLevel"), 1);
        assert_eq!(r.index.count("unpaired"), 3);
    }
    #[test]
    fn plain_text_needs_a_heading_peer_and_missing_ax_is_unknown() {
        let mut p = title(2, 0);
        p.authored = false;
        p.role = Some("paragraph");
        let mut subtitle = title(5, 0);
        subtitle.authored = false;
        subtitle.owner = Some(3);
        let mut hidden = title(6, 3);
        hidden.role = None;
        let r = analyze(&[p, title(4, 2), subtitle, hidden]);
        assert_eq!(r.index.count("roleDifference"), 1);
        assert_eq!(r.index.count("unknown"), 1);
        assert!(!r.comparisons.contains_key(&5));
    }
}
