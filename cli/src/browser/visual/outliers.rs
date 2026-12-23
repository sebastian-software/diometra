use super::*;
use diometra_core::outliers::{Extension, contributors, singleton};
use std::collections::BTreeMap;

pub(super) fn overflow(mut scan: Value, px: f64) -> Value {
    let Some(Value::Array(mut samples)) = scan.as_object_mut().and_then(|o| o.remove("samples"))
    else {
        return json!({"matchesEdge":false,"items":[],"limited":true});
    };
    let edges: Vec<_> = samples
        .iter()
        .map(|s| Extension {
            excess: s["excess"].as_f64().unwrap_or_default(),
            ancestor: s["ancestor"].as_f64().unwrap_or_default(),
        })
        .collect();
    let ids = contributors(&edges, px);
    scan["candidates"] = json!(ids.len());
    scan["matchesEdge"] = json!(ids.first().is_some_and(|&i| edges[i].excess.round() == px));
    for &i in ids.iter().take(3) {
        samples[i]["cascadeStatus"] = json!("unverified");
    }
    scan["items"] = json!(ids.iter().take(3).map(|&i| &samples[i]).collect::<Vec<_>>());
    scan
}

impl Shot {
    // At most one extra cascade read, while the paired viewport is active.
    // Do not attribute a declaration to an earlier, different geometry.
    pub(crate) fn trace_overflow(&mut self, b: &mut Browser) {
        let scan = &self.meta["overflowX"];
        if scan["matchesEdge"] != true {
            return;
        }
        let item = &scan["items"][0];
        let Some(index) = item["element"].as_u64().map(|i| i as usize) else {
            return;
        };
        let Ok(target) = self.reference(index) else {
            return;
        };
        let Ok(rect) = self.geometry(index) else {
            return;
        };
        let mut fields = vec![
            "geometry".to_owned(),
            "trace:min-width".into(),
            "trace:width".into(),
        ];
        if item.get("transform").is_some() {
            fields.push("trace:transform".into());
        }
        let Ok(read) = b.inspect(target, &fields) else {
            return;
        };
        if serde_json::from_value::<Rect>(read["geometry"].clone()).ok() != Some(rect)
            || !self.is_current_document(b)
            || !b.inspection_view().is_ok_and(|v| {
                v["viewport"] == self.meta["viewport"]
                    && v["dpr"].as_f64() == self.meta["dpr"].as_f64()
            })
        {
            return;
        }
        let mut declarations = json!({});
        for (name, key) in [
            ("min-width", "minWidth"),
            ("width", "width"),
            ("transform", "transform"),
        ] {
            let t = &read["trace"][name];
            let src = &t["source"];
            if t["status"] != "declared" || !item[key].is_string() || t["computed"] != item[key] {
                continue;
            }
            let mut declaration = json!({});
            for field in ["value", "selector", "stylesheetPath"] {
                if let Some(s) = src[field].as_str().filter(|s| s.len() <= 128) {
                    declaration[field] = json!(s);
                }
            }
            if let Some(line) = src["range"]["startLine"].as_u64() {
                declaration["startLine"] = json!(line);
            }
            if declaration["value"].is_string() {
                // A resolved source can differ from the winning declaration
                // (inherit/revert). A matched cascade is not proof of cause.
                declaration["winnerStatus"] = json!(if t["winner"] == *src {
                    "matched"
                } else {
                    "indirect"
                });
                declarations[name] = declaration;
            }
        }
        if declarations != json!({}) {
            let item = &mut self.meta["overflowX"]["items"][0];
            item["declarations"] = declarations;
            item["cascadeStatus"] = json!("declared");
        }
    }

    /// Compare only siblings in this image. Do not mix in values from
    /// another viewport, a live selector match or an incomplete style set.
    pub(crate) fn style_outliers(&self) -> Value {
        let mut siblings = BTreeMap::<(u64, &str), Vec<usize>>::new();
        for (i, b) in self.boxes.iter().enumerate() {
            if let (Some(parent), Some(tag)) = (b["parentIndex"].as_u64(), b["tag"].as_str()) {
                siblings.entry((parent, tag)).or_default().push(i);
            }
        }
        let mut items = Vec::new();
        let mut observed = 0;
        let mut compared = 0;
        for ((_, tag), ids) in siblings.iter().filter(|(_, ids)| ids.len() >= 4) {
            for property in [
                "font-size",
                "font-weight",
                "line-height",
                "letter-spacing",
                "padding",
                "margin",
                "background-color",
            ] {
                let Some(values) = ids
                    .iter()
                    .map(|&i| {
                        let style = self
                            .styles
                            .get(self.boxes[i]["styleId"].as_u64()? as usize)?;
                        style["typography"][property]
                            .as_str()
                            .or_else(|| style["css"][property].as_str())
                            .filter(|s| !s.is_empty() && s.len() <= 128)
                    })
                    .collect::<Option<Vec<_>>>()
                else {
                    continue;
                };
                compared += 1;
                if let Some((odd, peer)) = singleton(&values) {
                    observed += 1;
                    if items.len() < 128 {
                        items.push(json!({"tag":tag,"property":property,"value":values[odd],"peerValue":values[peer],
                            "peerCount":ids.len()-1,"element":ids[odd],"peerElement":ids[peer]}));
                    }
                }
            }
        }
        if !items.is_empty() {
            let mut rows = vec![None; self.boxes.len()];
            for (row, element) in self.rows.iter().enumerate() {
                if let Some(index) = element {
                    rows[*index] = Some(row);
                }
            }
            for item in &mut items {
                for (id, key) in [("element", "row"), ("peerElement", "peerRow")] {
                    if let Some(row) = item[id].as_u64().and_then(|i| rows[i as usize]) {
                        item[key] = json!(row);
                    }
                }
            }
        }
        json!({"observed":observed,"scope":"indexed-siblings","propertiesCompared":compared,"items":items})
    }
}
