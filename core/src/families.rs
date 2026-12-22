//! Candidate component families in one composed document. Shape keys never
//! include the CSS values under test or the identity of the outer container.
use std::collections::{BTreeMap, BTreeSet};

pub struct Node {
    pub kind: String,
    pub classes: Vec<String>,
    pub children: Vec<usize>,
    /// A custom element or a structural element with no class anchor.
    pub standalone: bool,
}

pub struct Family {
    pub class: Option<String>,
    pub members: Vec<usize>,
}

/// Match the root kind and its ordered child kinds. A common class is enough
/// even if one instance has a modifier. Prefer larger groups when several
/// class tokens cover the same nodes. Each root belongs to at most one group.
pub fn discover(nodes: &[Option<Node>]) -> Vec<Family> {
    let mut shapes = BTreeMap::new();
    for (row, node) in nodes.iter().enumerate() {
        let Some(node) = node else { continue };
        if node.children.len() > 24 || (!node.standalone && node.classes.is_empty()) {
            continue;
        }
        let children = node
            .children
            .iter()
            .map(|&i| nodes.get(i)?.as_ref().map(|n| n.kind.as_str()))
            .collect::<Option<Vec<_>>>();
        let Some(children) = children else { continue };
        let shape = (&node.kind, children);
        let entry = shapes
            .entry(shape)
            .or_insert_with(BTreeMap::<Option<&str>, Vec<usize>>::new);
        if node.standalone {
            entry.entry(None).or_default().push(row);
        } else {
            for token in &node.classes {
                entry.entry(Some(token)).or_default().push(row);
            }
        }
    }
    let mut groups = Vec::new();
    for anchors in shapes.into_values() {
        let mut candidates = anchors
            .into_iter()
            .filter(|(_, ids)| ids.len() >= 3)
            .collect::<Vec<_>>();
        candidates.sort_by_key(|(_, ids)| std::cmp::Reverse(ids.len()));
        let mut used = BTreeSet::<usize>::new();
        for (class, mut members) in candidates {
            members.retain(|i| !used.contains(i));
            if members.len() < 3 {
                continue;
            }
            used.extend(members.iter().copied());
            groups.push(Family {
                class: class.map(str::to_owned),
                members,
            });
        }
    }
    groups.sort_by_key(|g| (std::cmp::Reverse(g.members.len()), g.members[0]));
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    fn node(kind: &str, classes: &[&str], children: Vec<usize>) -> Option<Node> {
        Some(Node {
            kind: kind.into(),
            classes: classes.iter().map(|s| s.to_string()).collect(),
            children,
            standalone: false,
        })
    }

    #[test]
    fn groups_across_containers_without_losing_modifiers_or_counting_twice() {
        let mut nodes = vec![
            node("article", &["card", "base"], vec![5]),
            node("article", &["base", "card", "sale"], vec![6]),
            node("article", &["card", "base"], vec![7]),
            node("article", &["card"], vec![8]),
            node("article", &["other"], vec![9]),
        ];
        for kind in ["title", "title", "title", "link", "title"] {
            nodes.push(node(kind, &[], vec![]));
        }
        let result = discover(&nodes);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].members, [0, 1, 2]);
    }
}
