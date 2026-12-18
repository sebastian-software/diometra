use super::*;
use diometra_core::hierarchy::{self, Hierarchy, Title};
use serde::Serialize;

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Typography {
    font_size: f64,
    weight: String,
    family: String,
    line_height: String,
    style: String,
}

#[derive(Deserialize, Serialize)]
struct LabelledAncestor {
    selector: String,
    tag: String,
}

#[derive(Deserialize, Serialize)]
struct Ax {
    role: Option<String>,
    level: Option<u64>,
    named: Option<bool>,
    ignored: Option<bool>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Candidate {
    authored: bool,
    #[serde(rename = "sizeRatio")]
    size_ratio: Option<f64>,
    #[serde(rename = "type")]
    typography: Typography,
    labels: Vec<LabelledAncestor>,
    #[serde(rename = "letterSpacing")]
    letter_spacing: String,
    ax: Ax,
}

fn owner(rows: &[Row], id: usize) -> Option<usize> {
    let mut node = rows[id].parent;
    while let Some(i) = node {
        if rows[i].section.is_some() || rows[i].role.as_deref() == Some("article") {
            return Some(i);
        }
        node = rows[i].parent;
    }
    None
}

pub(super) fn analyze(snapshot: &Snapshot) -> Result<Option<Hierarchy>, String> {
    match snapshot.hierarchy_version {
        None => return Ok(None),
        Some(1) => (),
        _ => return Err("unknown hierarchy version".into()),
    }
    let rows = &snapshot.rows;
    let mut styles = vec![];
    let mut titles = vec![];
    for (id, row) in rows.iter().enumerate() {
        let Some(t) = &row.title else { continue };
        if titles.len() >= 128 {
            return Err("too many hierarchy candidates".into());
        }
        let group = owner(rows, id);
        let container = group.map(|i| &rows[i]);
        let typography = styles
            .iter()
            .position(|&s| s == &t.typography)
            .unwrap_or_else(|| {
                styles.push(&t.typography);
                styles.len() - 1
            });
        let inset = container.map_or([0.; 2], |c| {
            [row.rect[0] - c.rect[0], row.rect[1] - c.rect[1]]
        });
        titles.push(Title {
            id,
            owner: group,
            parent: container.and_then(|c| c.parent),
            group_kind: container.map_or("", |c| c.role.as_deref().unwrap_or(&c.tag)),
            inset,
            typography,
            authored: t.authored,
            labels_owner: container
                .is_some_and(|c| t.labels.iter().any(|a| a.selector == c.selector)),
            role: if t.ax.ignored == Some(false) {
                t.ax.role.as_deref()
            } else {
                None
            },
            level: t.ax.level,
        });
    }
    Ok(Some(hierarchy::analyze(&titles)))
}

impl Measurement {
    fn title_evidence(&self, id: usize) -> Value {
        let rows = &self.snapshot.rows;
        let mut v = self.reference(id);
        v["tag"] = json!(rows[id].tag);
        v["title"] = json!(rows[id].title);
        if let Some(group) = owner(rows, id) {
            v["owner"] = self.reference(group);
            v["inset"] = json!([
                rows[id].rect[0] - rows[group].rect[0],
                rows[id].rect[1] - rows[group].rect[1]
            ]);
            v["container"] = json!(rows[group].parent.map(|i| self.reference(i)));
        }
        v
    }

    pub(super) fn outline(&self, id: usize) -> Value {
        let row = &self.snapshot.rows[id];
        let ax = row.title.as_ref().map(|t| &t.ax);
        json!({"selector":row.selector,"role":ax.and_then(|a|a.role.as_deref()),
            "level":ax.and_then(|a|a.level),"ignored":ax.and_then(|a|a.ignored)})
    }

    pub(super) fn hierarchy_evidence(&self, id: usize) -> Value {
        let Some(c) = self.hierarchy.as_ref().and_then(|h| h.comparisons.get(&id)) else {
            return Value::Null;
        };
        let mut facts = self.title_evidence(id);
        facts["comparison"] = json!(c.status);
        facts["peer"] = json!(c.peer.map(|other| self.title_evidence(other)));
        facts
    }
}
