//! Document semantics and bounded follow-up captures for a paired view.
use super::{
    visual::{Shot, Target},
    *,
};

use std::collections::{BTreeMap, BTreeSet};

const COMPONENT_REPORTS: [&str; 4] = [
    "components",
    "componentFamilies",
    "componentOutliers",
    "styleOutliers",
];

fn add_context(item: &mut Value, node: &Value, peer: bool) {
    let (role, name, truncated, ignored) = if peer {
        ("peerRole", "peerName", "peerNameTruncated", "peerIgnored")
    } else {
        ("role", "name", "nameTruncated", "ignored")
    };
    if node["ignored"] == true {
        item[ignored] = json!(true);
    } else if node["ignored"] == false {
        item[role] = node["role"]["value"].clone();
        if let Some(value) = node["name"]["value"].as_str() {
            item[name] = json!(value.chars().take(80).collect::<String>());
            if value.chars().nth(80).is_some() {
                item[truncated] = json!(true);
            }
        }
    }
}

const FIELD_BOXES: &str = r#"function(){
  let total=0, outside=0
  const examples=[]
  this.rowRefs.forEach((weak,row)=>{
    const el=weak.deref()
    if(!el?.isConnected || !el.matches('input,textarea,select,[role="textbox"],[role="combobox"],[role="searchbox"]'))return
    const r=el.getBoundingClientRect()
    if(!r.width || !r.height || getComputedStyle(el).visibility!=='visible')return
    total++
    if(r.bottom<=0 || r.right<=0 || r.top>=innerHeight || r.left>=innerWidth){
      outside++
      if(examples.length<2)examples.push({row,tag:el.localName})
    }
  })
  return {total,outside,examples}
}"#;

const ROW_CONTEXT: &str = r#"function([row,padding]){
  const el=this.rowRefs[row]?.deref()
  if (!el?.isConnected || el.ownerDocument!==document || !el.checkVisibility({visibilityProperty:true,opacityProperty:true})) return null
  const r=el.getBoundingClientRect()
  const doc=document.documentElement
  const x=r.left+scrollX,y=r.top+scrollY
  const w=Math.min(1280,innerWidth),h=Math.min(720,innerHeight)
  const maxX=Math.max(innerWidth,doc.scrollWidth),maxY=Math.max(innerHeight,doc.scrollHeight)
  if(!r.width || !r.height || x+r.width<=0 || y+r.height<=0 || x>=maxX || y>=maxY)return null
  if (padding!==null) {
    const left=Math.max(0,Math.floor(x)-padding),top=Math.max(0,Math.floor(y)-padding)
    const right=Math.min(maxX,Math.ceil(x+r.width)+padding),bottom=Math.min(maxY,Math.ceil(y+r.height)+padding)
    return {region:{x:left-scrollX,y:top-scrollY,width:right-left,height:bottom-top},rect:[x,y,r.width,r.height]}
  }
  const left=Math.max(0,Math.min(maxX-w,Math.floor(x+r.width/2-w/2)))
  const top=Math.max(0,Math.min(maxY-h,Math.floor(y+Math.min(r.height,h/2)/2-h/2)))
  return {region:{x:left-scrollX,y:top-scrollY,width:w,height:h},rect:[x,y,r.width,r.height]}
}"#;

fn ax_group(node: &Value) -> Option<&'static str> {
    if node["ignored"] != false {
        return None;
    }
    match node["role"]["value"].as_str()? {
        "heading" => Some("headings"),
        "banner" | "complementary" | "contentinfo" | "form" | "main" | "navigation" | "region"
        | "search" => Some("landmarks"),
        "button" | "link" | "textbox" | "searchbox" | "checkbox" | "switch" | "combobox"
        | "listbox" | "radio" | "slider" | "spinbutton" | "tab" | "menuitem"
        | "menuitemcheckbox" | "menuitemradio" | "treeitem" | "DisclosureTriangle"
        | "toggleButton" => Some(match node["name"]["value"].as_str() {
            Some(name) if name.trim().is_empty() => "unnamedControls",
            None => "unknownNames",
            _ => "namedControls",
        }),
        _ => None,
    }
}

// CDP can serialize siblings before earlier siblings' descendants. Walk
// childIds in order, including ignored containers with exposed descendants.
fn ax_order(nodes: &[Value]) -> Vec<&Value> {
    use std::collections::{HashMap, HashSet};
    let by_id: HashMap<_, _> = nodes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| Some((n["nodeId"].as_str()?, i)))
        .collect();
    let mut order = Vec::with_capacity(nodes.len());
    let mut seen = HashSet::new();
    let mut stack = Vec::new();
    // Disconnected subtrees still contribute to counts and lists.
    let roots = (0..nodes.len()).filter(|&i| {
        nodes[i]["parentId"]
            .as_str()
            .is_none_or(|id| !by_id.contains_key(id))
    });
    for root in roots.chain(0..nodes.len()) {
        stack.push(root);
        while let Some(i) = stack.pop() {
            if !seen.insert(i) {
                continue;
            }
            let node = &nodes[i];
            order.push(node);
            if let Some(children) = node["childIds"].as_array() {
                stack.extend(
                    children
                        .iter()
                        .rev()
                        .filter_map(|v| by_id.get(v.as_str()?).copied()),
                );
            }
        }
    }
    order
}

fn ax_summary(nodes: &[Value]) -> Value {
    let mut counts =
        json!({"headings":0,"landmarks":0,"controls":0,"unnamedControls":0,"unknownNames":0});
    for group in nodes.iter().filter_map(ax_group) {
        if matches!(group, "namedControls" | "unknownNames" | "unnamedControls") {
            counts["controls"] = json!(counts["controls"].as_u64().unwrap() + 1);
        }
        if group != "namedControls" {
            counts[group] = json!(counts[group].as_u64().unwrap() + 1);
        }
    }
    counts
}

// Group by observed structure, never by text, URL or a guessed ID prefix.
// Keep the original AX list intact. Missing evidence stays a singleton.
fn control_patterns(items: &[Value], shapes: &[Value]) -> Value {
    let mut groups = Vec::<Value>::new();
    let mut indices = std::collections::BTreeMap::new();
    for (offset, (item, shape)) in items.iter().zip(shapes).enumerate() {
        let index = if shape.is_object() {
            let key = json!([item["role"], shape]).to_string();
            *indices.entry(key).or_insert(groups.len())
        } else {
            groups.len()
        };
        if index == groups.len() {
            groups.push(json!({"role":item["role"],"tag":item["tag"],"shape":shape,
                "row":item["row"],"offsets":[]}));
        }
        let group = &mut groups[index];
        if group["row"].is_null() {
            group["row"] = item["row"].clone();
        }
        group["offsets"].as_array_mut().unwrap().push(json!(offset));
    }
    for g in &mut groups {
        g["count"] = json!(g["offsets"].as_array().unwrap().len());
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g["count"].as_u64()));
    json!({"observed":groups.len(),"sampled":items.len(),"items":groups})
}

impl Browser {
    // Resolve bounded AX samples in batches, never matching by text or position.
    fn ax_locations(&mut self, shot: &Shot, nodes: &[&Value], patterns: bool) -> Answer {
        let group = format!("diometra-ax-{}", self.id);
        let mut inputs = Vec::new();
        let mut slots = Vec::new();
        for (i, node) in nodes.iter().enumerate() {
            if let Some(id) = node["backendDOMNodeId"].as_u64() {
                slots.push(i);
                inputs.push(json!({"backendNodeId":id,"objectGroup":group}));
            }
        }
        let result = (|| {
            let handles = self.batch("DOM.resolveNode", inputs)?;
            let mut args = handles
                .iter()
                .map(|r| json!({"objectId":r["object"]["objectId"]}))
                .collect::<Vec<_>>();
            args.insert(0, json!({"value":patterns}));
            let reply = self.call(
                "Runtime.callFunctionOn",
                json!({
                    "objectId":shot.object,"arguments":args,"returnByValue":true,
                    "functionDeclaration":r#"function(patterns,...nodes){
                    function shape(el) {
                        if (el.childElementCount > 4) return null
                        const part = n => n && [n.localName,...Array.from(n.classList).sort()]
                        const value = {parent:part(el.parentElement || el.getRootNode().host),
                            self:part(el), children:Array.from(el.children,part),type:el.getAttribute('type')}
                        return JSON.stringify(value).length <= 320 ? value : null
                    }
                    const rows=new Map(),index=new Map()
                    this.refs.forEach((weak,i)=>{const el=weak.deref();if(el)index.set(el,i)})
                    this.rowRefs.forEach((weak,i)=>{const el=weak.deref();if(el)rows.set(el,i)})
                    return nodes.map(el=>{
                        if(!el?.isConnected || el.ownerDocument!==document)return null
                        return {shape:patterns ? shape(el) : undefined,row:rows.get(el),element:index.get(el),tag:el.localName,domRole:el.getAttribute('role')?.slice(0,128) ?? null}
                    })
                }"#
                }),
            )?;
            let mut mapped = json!({});
            for (slot, item) in slots
                .into_iter()
                .zip(reply["result"]["value"].as_array().into_iter().flatten())
            {
                mapped[slot.to_string()] = item.clone();
            }
            Ok(mapped)
        })();
        let _ = self.call("Runtime.releaseObjectGroup", json!({"objectGroup":group}));
        result
    }

    // A long page may have more controls than the AX location sample.
    // Resolve only the retained report rows still missing from that sample.
    // Reuse the same AX tree, even for elements outside the screenshot.
    fn component_ids(&mut self, shot: &Shot, rows: &[u64]) -> Result<BTreeMap<u64, u64>, String> {
        let group = format!("diometra-components-{}", self.id);
        let result = (|| {
            let handles = self.call(
                "Runtime.callFunctionOn",
                json!({
                    "objectId":shot.object,"objectGroup":group,"arguments":[{"value":rows}],
                    "functionDeclaration":r#"function(rows) {
                    return rows.map(i => {
                        const el=this.rowRefs[i]?.deref()
                        return el?.isConnected && el.ownerDocument===document ? el : null
                    })
                }"#
                }),
            )?;
            let props = self.call("Runtime.getProperties",json!({
                "objectId":handles["result"]["objectId"].as_str().ok_or("missing component list")?,
                "ownProperties":true
            }))?;
            let targets = props["result"]
                .as_array()
                .ok_or("missing component handles")?
                .iter()
                .filter_map(|p| {
                    let row = rows.get(p["name"].as_str()?.parse::<usize>().ok()?)?;
                    Some((*row, p["value"]["objectId"].as_str()?))
                })
                .collect::<Vec<_>>();
            let mut ids = BTreeMap::new();
            for chunk in targets.chunks(64) {
                let args = chunk
                    .iter()
                    .map(|(_, id)| json!({"objectId":id,"depth":0}))
                    .collect();
                for ((row, _), info) in chunk.iter().zip(self.batch("DOM.describeNode", args)?) {
                    if let Some(id) = info["node"]["backendNodeId"].as_u64() {
                        ids.insert(id, *row);
                    }
                }
            }
            Ok(ids)
        })();
        let _ = self.call("Runtime.releaseObjectGroup", json!({"objectGroup":group}));
        result
    }

    fn freeze_component_context<'a>(
        &mut self,
        shot: &Shot,
        reports: &mut Value,
        nodes: &'a [Value],
        mut contexts: BTreeMap<u64, &'a Value>,
    ) -> Result<(), String> {
        // Each group retains at most 128 items. A row can recur in
        // several groups and for several CSS properties.
        let missing: BTreeSet<_> = COMPONENT_REPORTS
            .iter()
            .flat_map(|key| reports[*key]["items"].as_array().into_iter().flatten())
            .flat_map(|item| [item["row"].as_u64(), item["peerRow"].as_u64()])
            .flatten()
            .filter(|row| !contexts.contains_key(row))
            .collect();
        if !missing.is_empty()
            && let Ok(ids) = self.component_ids(shot, &missing.into_iter().collect::<Vec<_>>())
        {
            for node in nodes {
                if let Some(row) = node["backendDOMNodeId"]
                    .as_u64()
                    .and_then(|id| ids.get(&id))
                {
                    contexts.insert(*row, node);
                }
            }
        }
        if !shot.is_current_document(self) {
            return Err("document changed".into());
        }
        for key in COMPONENT_REPORTS {
            if let Some(items) = reports.get_mut(key).and_then(|g| g["items"].as_array_mut()) {
                for item in items {
                    for (field, peer) in [("row", false), ("peerRow", true)] {
                        if let Some(node) = item[field].as_u64().and_then(|row| contexts.get(&row))
                        {
                            add_context(item, node, peer);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub(super) fn document_summary(&mut self, shot: &mut Shot, reports: &mut Value) -> Answer {
        let tree = self.call("Accessibility.getFullAXTree", json!({}))?;
        let nodes = tree["nodes"]
            .as_array()
            .filter(|v| !v.is_empty())
            .ok_or("missing accessibility tree")?;
        let mut summary = ax_summary(nodes);
        let mut groups = json!({});
        let ordered = ax_order(nodes);
        let mut contexts = BTreeMap::new();
        for group in ["unnamedControls", "landmarks", "headings", "namedControls"] {
            let mut selected = ordered
                .iter()
                .copied()
                .filter(|n| ax_group(n) == Some(group))
                .collect::<Vec<_>>();
            if group == "namedControls" {
                // A long navigation list should not crowd out focusable widgets.
                selected.sort_by_key(|n| n["role"]["value"] == "link");
            }
            selected.truncate(128);
            let mut items = Vec::new();
            let mut shapes = Vec::new();
            for chunk in selected.chunks(64) {
                let locations = self
                    .ax_locations(shot, chunk, group == "unnamedControls")
                    .unwrap_or_default();
                for (i, n) in chunk.iter().enumerate() {
                    let mut item = json!({"role":n["role"]["value"],"name":null});
                    if let Some(name) = n["name"]["value"].as_str() {
                        item["name"] = json!(name.chars().take(128).collect::<String>());
                        if name.chars().nth(128).is_some() {
                            item["nameTruncated"] = json!(true);
                        }
                    }
                    if let Some(level) = hierarchy::level(n) {
                        item["level"] = json!(level);
                    }
                    let loc = &locations[i.to_string()];
                    if group == "unnamedControls" {
                        shapes.push(loc["shape"].clone());
                    }
                    if loc.is_object() {
                        if let Some(el) = loc["element"].as_u64().map(|n| n as usize) {
                            let mut ax = item.clone();
                            ax["ignored"] = json!(false);
                            ax["domRole"] = loc["domRole"].clone();
                            shot.freeze_accessibility(el, ax);
                        }
                        if let Some(row) = loc["row"].as_u64() {
                            contexts.insert(row, *n);
                        }
                        item["row"] = loc["row"].clone();
                        item["tag"] = loc["tag"].clone();
                    }
                    if group != "namedControls" {
                        items.push(item);
                    }
                }
            }
            if group == "unnamedControls" {
                groups["patterns"] = control_patterns(&items, &shapes);
            }
            if group == "unnamedControls" && !items.is_empty() {
                summary["unnamedExamples"] = json!(
                    groups["patterns"]["items"].as_array().unwrap()
                        .iter()
                        .filter(|v| v["row"].is_number())
                        .take(3)
                        .map(|v| json!({"role":v["role"],"tag":v["tag"],"row":v["row"],"count":v["count"]}))
                        .collect::<Vec<_>>()
                );
            }
            if group != "namedControls" {
                groups[group] = json!({"observed":summary[group],"items":items});
            }
        }
        summary["scope"] = json!("main-document");
        // DOM box coverage differs from AX exposure. Join by row node identity.
        let mut fields = self.on_array(&shot.object, FIELD_BOXES, Value::Null)?;
        for item in fields["examples"]
            .as_array_mut()
            .ok_or("missing field samples")?
        {
            let Some(row) = item["row"].as_u64() else {
                continue;
            };
            if let Ok(value) = self.inspect(
                Target::Row(shot.object.clone(), row as usize),
                &["accessibility".into(), "labels".into()],
            ) {
                item["labelComparison"] = value["labels"]["comparison"]["status"].clone();
                item["visibleLabel"] =
                    super::overview::short(&value["labels"]["comparison"]["text"]);
                let ax = &value["accessibility"];
                item["role"] = ax["role"].clone();
                item["nameStatus"] = json!(match ax["name"].as_str() {
                    _ if ax["ignored"] == true => "ignored",
                    Some(s) if s.trim().is_empty() => "empty",
                    Some(_) => "present",
                    None => "unknown",
                });
            }
        }
        self.freeze_component_context(shot, reports, nodes, contexts)?;
        summary["fieldBoxes"] = fields;
        reports
            .as_object_mut()
            .ok_or("missing document reports")?
            .append(groups.as_object_mut().unwrap());
        Ok(summary)
    }

    // Only the original DOM node can identify a row after a resize. A selector
    // or a new row at the same ordinal may refer to a replacement.
    pub(crate) fn recapture_row(
        &mut self,
        source: &Shot,
        row: usize,
        padding: Option<u64>,
    ) -> Result<Shot, String> {
        if source.meta["measurementId"].is_null()
            || row >= source.rows.len()
            || !source.is_current_document(self)
        {
            return Err("need a current paired view and its measurement row".into());
        }
        let v = &source.meta["viewport"];
        let mut output = None;
        let result = self.with_viewports(|browser| {
            browser.resize(
                v["width"].as_f64().ok_or("width")? as u32,
                v["height"].as_f64().ok_or("height")? as u32,
                source.meta["dpr"].as_f64().ok_or("device scale")?,
            )?;
            let mut attempts = 0;
            let (info, shot) = loop {
                attempts += 1;
                let info = browser.on_array(&source.object, ROW_CONTEXT, json!([row, padding]))?;
                if !info.is_object() {
                    return Err("original row detached, hidden or outside document".into());
                }
                match browser.screenshot(&json!({
                    "region": info["region"],
                    "freezeCss": ["position","z-index","float","display"]
                })) {
                    Ok(shot) => break (info, shot),
                    Err(e) if attempts < 3 && e.starts_with("geometry changed") => {
                        browser.settle()?;
                    }
                    Err(e) => return Err(e),
                }
            };
            // Keep the new shot reachable for cleanup if validation or restoration fails.
            let fresh = output.insert(shot);
            fresh.meta["attempts"] = json!(attempts);
            let found = browser.call(
                "Runtime.callFunctionOn",
                json!({
                    "objectId": source.object,
                    "functionDeclaration": r#"function(shot,row) {
                    const el=this.rowRefs[row]?.deref()
                    return el?.isConnected ? shot.refs.findIndex(r=>r.deref()===el) : -1
                }"#,
                    "arguments": [{"objectId":fresh.object},{"value":row}],
                    "returnByValue": true
                }),
            )?;
            let element = found["result"]["value"]
                .as_u64()
                .ok_or("row not present in new capture")?;
            if !source.same_document(fresh)
                || browser.on_array(&source.object, ROW_CONTEXT, json!([row, padding]))? != info
            {
                return Err("row moved during follow-up capture".into());
            }
            if let Ok(data) = browser.inspect(
                Target::Shot(fresh.object.clone(), element as usize),
                &["accessibility".into()],
            ) {
                fresh.freeze_accessibility(element as usize, data["accessibility"].clone());
            }
            fresh.meta["source"] = json!("liveRow");
            fresh.meta["element"] = json!(element);
            fresh.meta["documentRect"] = info["rect"].clone();
            Ok(())
        });
        if let Err(e) = result {
            if let Some(shot) = output {
                shot.release(self)
            }
            return Err(e);
        }
        output.ok_or("no follow-up capture".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_context_bounds_names_and_distinguishes_ignored_from_unnamed() {
        let mut item = json!({});
        let node = json!({"ignored":false,"role":{"value":"link"},"name":{"value":"é".repeat(81)}});
        add_context(&mut item, &node, true);
        assert_eq!(item["peerName"], "é".repeat(80));
        assert_eq!(item["peerNameTruncated"], true);
        add_context(&mut item, &json!({"ignored":true}), false);
        assert_eq!(item["ignored"], true);
        assert!(item.get("name").is_none());
        let mut unnamed = json!({});
        add_context(
            &mut unnamed,
            &json!({"ignored":false,"role":{"value":"button"},"name":{"value":""}}),
            false,
        );
        assert_eq!(unnamed, json!({"role":"button","name":""}));
    }

    #[test]
    fn separates_roles_and_missing_evidence_and_keeps_source_offsets() {
        let link = json!({"role":"link","tag":"a","row":null});
        let button = json!({"role":"button","tag":"a","row":1});
        let mapped = json!({"role":"link","tag":"a","row":3});
        let shape = json!({"self":["a","icon"]});
        let groups = control_patterns(
            &[link.clone(), button, link.clone(), mapped, link],
            &[
                shape.clone(),
                shape.clone(),
                Value::Null,
                shape,
                Value::Null,
            ],
        );
        assert_eq!(groups["observed"], 4);
        assert_eq!(groups["items"][0]["offsets"], json!([0, 3]));
        assert_eq!(groups["items"][0]["row"], 3);
        assert_eq!(groups["items"][1]["role"], "button");
    }

    #[test]
    fn visits_nested_headings_before_later_siblings() {
        let nodes = [
            json!({"nodeId":"root","childIds":["section","footer"]}),
            json!({"nodeId":"section","parentId":"root","ignored":true,"childIds":["h1"]}),
            json!({"nodeId":"footer","parentId":"root","childIds":["h2"]}),
            json!({"nodeId":"h2","parentId":"footer"}),
            json!({"nodeId":"h1","parentId":"section"}),
        ];
        let ids = ax_order(&nodes)
            .iter()
            .map(|n| n["nodeId"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(ids, ["root", "section", "h1", "footer", "h2"]);
    }

    #[test]
    fn distinguishes_unknown_names_from_empty_names_and_ignored_nodes() {
        let nodes = [
            json!({"ignored":false,"role":{"value":"main"}}),
            json!({"ignored":false,"role":{"value":"heading"}}),
            json!({"ignored":true,"role":{"value":"button"},"name":{"value":""}}),
            json!({"ignored":false,"role":{"value":"link"},"name":{"value":" "}}),
            json!({"ignored":false,"role":{"value":"textbox"}}),
            json!({"ignored":false,"role":{"value":"button"},"name":{"value":"Save"}}),
        ];
        assert_eq!(
            ax_summary(&nodes),
            json!({
                "headings":1,"landmarks":1,"controls":3,"unnamedControls":1,"unknownNames":1
            })
        );
    }
}
