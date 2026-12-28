//! Convert the double-checked page sample into bounded, immutable reports.
use super::{Value, json, visual::Shot};
use diometra_core::{
    families::{Node, discover},
    outliers::singleton,
};
use std::collections::BTreeSet;

// Column order in probes/measure.js.
const PROPERTIES: [&str; 9] = [
    "font-size",
    "font-weight",
    "line-height",
    "letter-spacing",
    "padding",
    "margin",
    "background-color",
    "border-radius",
    "gap",
];

pub(super) struct Reports {
    families: Value,
    differences: Value,
}

impl Reports {
    pub fn attach(self, digest: &mut Value, groups: &mut Value) {
        let n = &self.families["observed"];
        if n != 0 || self.families["limited"] == true {
            digest["repeated"] = json!({"families":n,"outliers":self.differences["observed"]});
            if self.families["limited"] == true {
                digest["repeated"]["limited"] = json!(true);
            }
        }
        groups["componentFamilies"] = self.families;
        groups["componentOutliers"] = self.differences;
    }
}

pub(super) fn summarize(raw: &mut Value, shot: &Shot) -> Reports {
    let sample = raw
        .as_object_mut()
        .and_then(|o| o.remove("repeats"))
        .unwrap_or_default();
    let rows = raw["rows"].as_array().map_or(&[][..], Vec::as_slice);
    let inputs = sample["nodes"].as_array().map_or(&[][..], Vec::as_slice);
    let limited = sample["limited"] != false || inputs.len() != rows.len();
    let mut nodes = Vec::<Option<Node>>::with_capacity(inputs.len());
    for (i, s) in inputs.iter().enumerate() {
        let r = &rows[i];
        if s.is_null() {
            nodes.push(None);
            continue;
        }
        if let Some(parent) = r["parent"]
            .as_u64()
            .and_then(|p| nodes.get_mut(p as usize))
            .and_then(Option::as_mut)
        {
            parent.children.push(i);
        }
        let classes = s["classes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let tag = r["tag"].as_str().unwrap_or_default();
        let kind = json!([tag, r["role"], s["type"], s["host"], s["state"]]).to_string();
        nodes.push(Some(Node {
            kind,
            classes,
            children: vec![],
            standalone: tag.contains('-'),
        }));
    }
    for (i, node) in nodes.iter_mut().enumerate() {
        let Some(n) = node else { continue };
        if n.standalone {
            continue;
        }
        // Plain inline text and syntax-highlighting spans can be parts
        // of a component, but are poor evidence for an independent one.
        if inputs[i]["inline"] == true && rows[i]["control"] != true {
            n.classes.clear();
            continue;
        }
        let semantic = matches!(
            rows[i]["tag"].as_str(),
            Some("article" | "li" | "tr" | "fieldset" | "section")
        );
        if n.children.is_empty() {
            if let Some(parent) = rows[i]["parent"].as_u64() {
                n.kind.push_str(&rows[parent as usize]["tag"].to_string());
            }
        } else if n.children.len() <= 24
            && n.classes.is_empty()
            && (semantic || n.children.len() >= 2)
        {
            // A bare tr/td sequence alone can merge a pagination row
            // with regular entries. Require the child classes as well.
            n.standalone = true;
            for &child in &n.children {
                n.kind.push_str(&inputs[child]["classes"].to_string());
            }
        }
    }
    let families = discover(&nodes);
    let mut inventory = Vec::new();
    let mut differences = Vec::new();
    let mut seen = BTreeSet::new();
    let mut compared = 0;
    let indexed = |id: usize| shot.row_element(&json!(id)).is_some();
    let node = |i: usize| {
        nodes[i]
            .as_ref()
            .expect("group members have a measured shape")
    };
    let style = |i: usize| {
        inputs[i]["style"]
            .as_u64()
            .and_then(|id| sample["styles"].get(id as usize))
    };
    for (id, g) in families.iter().enumerate() {
        let first = g.members[0];
        let exemplar = g
            .members
            .iter()
            .copied()
            .find(|&r| indexed(r))
            .unwrap_or(first);
        let before = seen.len();
        // Compare corresponding children, even when they have no class of
        // their own. Avoid counting a nested difference twice.
        if !limited && g.members.len() >= 4 {
            for slot in 0..=node(first).children.len() {
                let ids = g
                    .members
                    .iter()
                    .map(|&r| {
                        if slot == 0 {
                            r
                        } else {
                            node(r).children[slot - 1]
                        }
                    })
                    .collect::<Vec<_>>();
                for (col, key) in PROPERTIES.iter().enumerate() {
                    let Some(values) = ids
                        .iter()
                        .map(|&i| style(i)?[col].as_str())
                        .collect::<Option<Vec<_>>>()
                    else {
                        continue;
                    };
                    compared += 1;
                    let Some((odd, normal)) = singleton(&values) else {
                        continue;
                    };
                    let row = ids[odd];
                    if !seen.insert((row, col)) || differences.len() >= 128 {
                        continue;
                    }
                    let peer = ids
                        .iter()
                        .enumerate()
                        .position(|(i, &r)| i != odd && indexed(r))
                        .unwrap_or(normal);
                    differences.push(json!({"family":id,"tag":rows[row]["tag"],"row":row,"peerRow":ids[peer],
                        "rootRow":g.members[odd],"peerRootRow":g.members[peer],"property":key,"value":values[odd],
                        "peerValue":values[peer],"peerCount":ids.len()-1}));
                }
            }
        }
        let parents = g
            .members
            .iter()
            .map(|&i| rows[i]["parent"].as_u64())
            .collect::<BTreeSet<_>>();
        inventory.push(
            json!({"family":id,"row":exemplar,"tag":rows[first]["tag"],"class":g.class,
          "children":node(first).children.iter().map(|&i|&rows[i]["tag"]).collect::<Vec<_>>(),
          "instances":g.members.len(),"parents":parents.len(),"outliers":seen.len()-before,
          "indexed":g.members.iter().filter(|&&i|indexed(i)).count()}),
        );
    }
    inventory.sort_by_key(|i| i["outliers"] == 0);
    inventory.truncate(128);
    let report = |items: Vec<Value>, count: usize| {
        json!({"scope":"composed-document","items":items,
       "sampled":inputs.len(),"limited":limited,"observed":count,"propertiesCompared":compared})
    };
    Reports {
        families: report(inventory, families.len()),
        differences: report(differences, seen.len()),
    }
}
