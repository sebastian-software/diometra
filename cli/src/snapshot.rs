use diometra_core::{Rect, relate};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    #[serde(deserialize_with = "crate::legacy::schema")]
    schema: String,
    source: String,
    scope: String,
    pub space: String,
    viewport: Viewport,
    pub nodes: Vec<Node>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Viewport {
    width: u32,
    height: u32,
    dpr: f64,
    scroll_x: f64,
    scroll_y: f64,
}

#[derive(Serialize, Deserialize)]
pub struct Node {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css: Option<crate::css::Evidence>,
    #[serde(flatten)]
    observation: Observation,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum Observation {
    Measured { rect: Bounds, style: Style },
    NoBox { style: Style },
    Missing,
    Ambiguous { count: usize },
    InvalidSelector,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Style {
    color: String,
    background_color: String,
    font_family: String,
    font_size: String,
    font_weight: String,
    line_height: String,
    display: String,
    visibility: String,
}

#[derive(Serialize, Deserialize)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Bounds {
    fn rect(&self) -> Result<Rect, String> {
        Rect::new(self.x, self.y, self.width, self.height).ok_or("invalid rectangle".into())
    }
}

pub fn decode(bytes: &[u8]) -> Result<Snapshot, String> {
    let snap: Snapshot = serde_json::from_slice(bytes).map_err(|e| format!("snapshot: {e}"))?;
    if snap.schema != "diometra.snapshot/1"
        || snap.space != "viewport-css-px"
        || !matches!(
            snap.scope.as_str(),
            "document-light-dom" | "document-open-shadow"
        )
        || snap.viewport.dpr <= 0.
        || snap.source.is_empty()
    {
        return Err("unsupported snapshot, coordinate space, scope or invalid metadata".into());
    }
    let mut keys = HashSet::new();
    for n in &snap.nodes {
        if n.key.is_empty() || !keys.insert(&n.key) {
            return Err("empty or duplicate key".into());
        }
        match &n.observation {
            Observation::Measured { rect, .. } => {
                rect.rect()?;
            }
            Observation::Ambiguous { count } if *count < 2 => return Err("bad match count".into()),
            _ => {}
        }
    }
    Ok(snap)
}

impl Node {
    pub fn matched(&self) -> bool {
        matches!(
            self.observation,
            Observation::Measured { .. } | Observation::NoBox { .. }
        )
    }
    pub fn trace(&self, name: &str, reverse: bool) -> Value {
        match &self.css {
            Some(e) => e.trace(name, reverse),
            None => json!({"status":"unavailable","reason":"noDeclarationEvidence"}),
        }
    }
    fn bounds(&self) -> Result<Rect, &'static str> {
        match &self.observation {
            Observation::Measured { rect, .. } => rect.rect().map_err(|_| "invalidRect"),
            Observation::NoBox { .. } => Err("noBox"),
            Observation::Missing => Err("missing"),
            Observation::Ambiguous { .. } => Err("ambiguous"),
            Observation::InvalidSelector => Err("invalidSelector"),
        }
    }
}

impl Snapshot {
    pub fn node(&self, key: &str) -> Result<&Node, String> {
        self.nodes
            .iter()
            .find(|n| n.key == key)
            .ok_or_else(|| format!("unknown key: {key}"))
    }
    pub fn report(&self, a: &str, b: &str) -> Result<Value, String> {
        let left = self.node(a)?.bounds();
        let right = self.node(b)?.bounds();
        let mut result = json!({"schema":"diometra.relation/1","method":"bounding-client-rect/1",
            "space":self.space,"a":a,"b":b});
        if let (Ok(first), Ok(second)) = (left, right) {
            let r = relate(first, second).ok_or("unrepresentable geometry")?;
            result["status"] = json!("measured");
            result["values"] = json!({"leftDeltaPx":r.left_delta,"topDeltaPx":r.top_delta,
              "gapYPx":r.gap_y,"intersectionAreaPx2":r.intersection_area});
        } else {
            result["status"] = json!("unavailable");
            result["reasons"] = json!({"a":left.err(),"b":right.err()});
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_bad_version_dimensions_and_keys() {
        let s: Value = serde_json::from_str(include_str!("../../examples/desktop.json")).unwrap();
        for (path, bad) in [
            ("/schema", json!("diometra.snapshot/2")),
            ("/space", json!("device-px")),
            ("/nodes/0/rect/height", json!(-1)),
            ("/nodes/1/key", json!("title")),
        ] {
            let mut v = s.clone();
            *v.pointer_mut(path).unwrap() = bad;
            assert!(decode(&serde_json::to_vec(&v).unwrap()).is_err());
        }
    }
}
