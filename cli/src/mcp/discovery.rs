use super::{Record, State, parse_ref};
use crate::browser::visual::Shot;
use serde_json::{Value, json};

pub(super) fn summarize(d: &mut Value, groups: &Value, shot: &Shot, sid: u64, resize: bool) {
    let reference = |item: &Value| {
        shot.row_element(&item["row"])
            .map(|el| format!("s{sid}e{el}"))
    };
    if let Some(items) = groups["prose"]["items"]
        .as_array()
        .filter(|v| !v.is_empty())
    {
        let mut lines = Vec::new();
        for item in items {
            if let Some(chars) = item["characters"].as_array() {
                // A paragraph's last line is often deliberately short.
                for (line, n) in chars.iter().take(chars.len().saturating_sub(1)).enumerate() {
                    if let Some(count) = n.as_u64() {
                        lines.push((count, line, item));
                    }
                }
            }
        }
        let mut summary = json!({"paragraphs":items.len(),"limited":groups["prose"]["limited"]});
        lines.sort_by_key(|e| e.0);
        for (key, sample) in [("shortest", lines.first()), ("longest", lines.last())] {
            if let Some((count, line, item)) = sample {
                summary[key] = json!({"chars":count,"line":line+1,"ref":reference(item)});
            }
        }
        d["prose"] = summary;
    }
    if let Some(items) = groups["breakpoints"]["items"].as_array() {
        let edges = &groups["breakpoints"];
        let mut summary = json!({"observed":edges["observed"],"at":items.iter().take(6).map(|i|&i["at"]).collect::<Vec<_>>()});
        if let Some(edge) = items.iter().find(|e| e["at"] == edges["suggested"]) {
            summary["suggested"] = edge["at"].clone();
            summary["signals"] = edge["signals"].clone();
            summary["condition"] = edge["conditions"][0].clone();
            if resize {
                summary["capture"] = json!({"measurementId":d["measurementId"],"at":edge["at"]});
            }
        }
        d["breakpoints"] = summary;
    }
    if let Some(patterns) = groups["patterns"]["items"].as_array()
        && !patterns.is_empty()
    {
        d["document"]["patterns"] =
            json!({"groups":patterns.len(),"sampled":groups["patterns"]["sampled"]});
    }
    if let Some(items) = groups["components"]["items"].as_array() {
        let mut summary = json!({"kinds":groups["components"]["kinds"]});
        if let Some((kind, r)) = items
            .iter()
            .find_map(|i| reference(i).map(|r| (&i["kind"], r)))
        {
            summary["example"] = json!({"kind":kind,"ref":r});
        }
        d["components"] = summary;
    }
    if let Some(items) = groups["landmarks"]["items"].as_array() {
        let mut seen = std::collections::BTreeSet::new();
        let mut repeated = 0;
        let mut unnamed = 0;
        for item in items {
            if let Some(name) = item["name"].as_str()
                && item["nameTruncated"] != true
            {
                if name.trim().is_empty() {
                    unnamed += 1;
                }
                if !seen.insert((item["role"].as_str(), name.trim())) {
                    repeated += 1;
                }
            }
        }
        if unnamed + repeated > 0 {
            d["document"]["landmarkSample"] =
                json!({"sampled":items.len(),"unnamed":unnamed,"repeatedRoleName":repeated});
        }
    }
    if let Some(items) = groups["headings"]["items"].as_array() {
        let mut jumps = items.windows(2).filter_map(|pair| {
            let from = pair[0]["level"].as_u64()?;
            let to = pair[1]["level"].as_u64()?;
            (to > from.saturating_add(1)).then_some((from, to, &pair[1]))
        });
        if let Some((from, to, item)) = jumps.next() {
            d["document"]["headingJumps"] = json!({"sampled":items.len(),"count":1+jumps.count(),
                "first":{"from":from,"to":to,"row":item["row"],"ref":reference(item)}});
        }
    }
}

pub(super) fn target_examples(
    d: &mut Value,
    m: &crate::measurement::Measurement,
    shot: &Shot,
    sid: u64,
) {
    let coverage = &mut d["layout"]["targetsCoverage"];
    for (group, count) in [
        ("hitMismatch", "hitMismatch"),
        ("intersection", "intersectingTargets"),
    ] {
        if coverage[count].as_u64().unwrap_or(0) == 0 {
            continue;
        }
        let q = crate::measurement::Query {
            instrument: Some("targets".into()),
            group: Some(group.into()),
            limit: Some(4),
            ..Default::default()
        };
        if let Ok(rows) = m.query_ordered(q, true) {
            let examples = rows["items"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| {
                    let el = shot.row_element(&row["id"])?;
                    let mut ex = json!({"ref":format!("s{sid}e{el}"),"row":row["id"]});
                    if group == "hitMismatch" {
                        ex["hitRelations"] = row["facts"]["hitRelations"].clone();
                        if row["facts"]["target"]["clipped"] == true {
                            ex["clipped"] = json!(true);
                        }
                        if let Some(name) = shot.accessible_name(el) {
                            ex["name"] = json!(name.chars().take(64).collect::<String>());
                        }
                    }
                    let peer = &row["facts"]["examples"][0];
                    if group == "intersection" && peer.is_object() {
                        ex["verticalGap"] = peer["spacing"]["verticalGap"].clone();
                        ex["targetClearance"] = peer["targetClearance"].clone();
                        if let Some(i) = shot.row_element(&peer["peer"]["id"]) {
                            ex["peerRef"] = json!(format!("s{sid}e{i}"));
                        }
                    }
                    Some(ex)
                })
                .take(2)
                .collect::<Vec<_>>();
            if !examples.is_empty() {
                coverage[format!("{group}Examples")] = json!(examples);
            }
        }
    }
}

impl State {
    pub(super) fn boundary(&mut self, a: &Value) -> Result<Value, String> {
        if !a["at"].is_u64()
            || a.as_object()
                .unwrap()
                .keys()
                .any(|k| !matches!(k.as_str(), "at" | "measurementId" | "ref" | "maxPairs"))
        {
            return Err("expected measurementId and at".into());
        }
        let mid = &a["measurementId"];
        let Record::Measurement(_, groups) = self.store.get(mid)? else {
            return Err("expected measurementId".into());
        };
        let edge = groups["breakpoints"]["items"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|i| i["at"] == a["at"])
            .ok_or("choose a recorded breakpoint")?
            .clone();
        let limit = a
            .get("maxPairs")
            .map_or(Some(3), Value::as_u64)
            .filter(|n| (1..=3).contains(n))
            .ok_or("maxPairs must be 1..3")? as usize;
        let target = if let Some(r) = a.get("ref") {
            let (sid, i) = parse_ref(r)?;
            let shot = self.store.shot(&json!(sid))?;
            shot.reference(i)?;
            Some((shot, i))
        } else {
            None
        };
        let (_, source) = self.store.paired(mid).ok_or("missing paired screenshot")?;
        self.store.reserve(2)?;
        let at = edge["at"].as_u64().unwrap();
        let end = groups["breakpoints"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| item["at"].as_u64())
            .filter(|n| *n > at)
            .map(|n| n - 1)
            .min()
            .unwrap_or(8192)
            .min(at + 256);
        let (shots, search) = self
            .browser
            .as_mut()
            .ok_or("missing browser")?
            .boundary(source, &edge, end as u32, target)?;
        let mut changes = shots[0].boundary_changes(&shots[1]);
        if let Some((source, i)) = target
            && let Some(j) = source.counterpart(i, &shots[0])
            && source.counterpart(i, &shots[1]).is_some()
        {
            changes.retain(|(n, _)| *n != j);
            changes.insert(0, (j, "requested"));
        }
        let mut views = Vec::new();
        for shot in shots {
            let mut view = shot.meta.clone();
            view["pngBase64"] = json!(shot.png);
            view["shotId"] = json!(self.store.insert(Record::Screenshot(shot))?);
            views.push(view);
        }
        let mut reply = json!({"schema":"diometra.boundary/1","at":edge["at"],"conditions":edge["conditions"],
            "conditionsOmitted":edge["conditionsOmitted"],"mediaChanged":views[0]["mediaMatches"]!=views[1]["mediaMatches"],"views":views});
        let mut images = vec![];
        let mut extra = vec![];
        let mut rasters = std::collections::HashMap::new();
        for (index, reason) in changes.into_iter().take(limit) {
            let sid = &reply["views"][0]["shotId"];
            let reference = json!(format!("s{sid}e{index}"));
            let targets = json!([reply["views"][1]["shotId"]]);
            if let Ok(mut sheet) =
                super::compare::sheet_with(&self.store, &reference, &targets, Some(&mut rasters))
                && sheet["rows"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().all(|r| r["panelPixels"].is_array()))
            {
                for row in sheet["rows"].as_array_mut().unwrap() {
                    row.as_object_mut().unwrap().retain(|k, _| {
                        !matches!(k.as_str(), "observedAtMs" | "dpr" | "viewport" | "status")
                    });
                }
                let pair = json!({"image":3+images.len(),"reason":reason,"order":sheet["order"],
                    "scale":sheet["scale"],"sameNode":true,"rows":sheet["rows"]});
                if images.is_empty() {
                    reply["visualSummary"] = pair
                } else {
                    extra.push(pair)
                }
                images.push(sheet["pngBase64"].take());
            }
        }
        if !images.is_empty() {
            reply["pairImages"] = Value::Array(images);
        }
        if !extra.is_empty() {
            reply["additionalPairs"] = Value::Array(extra)
        }
        if !search.is_null() {
            reply["clearance"] = search;
        }
        Ok(reply)
    }

    pub(super) fn exercise(&mut self, a: &Value) -> Result<Value, String> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields, rename_all = "camelCase")]
        struct Action {
            r#ref: String,
            action: String,
            tab_steps: Option<u64>,
        }
        let act: Action = serde_json::from_value(a.clone()).map_err(|e| e.to_string())?;
        if !matches!(act.action.as_str(), "click" | "hover")
            || (a.get("tabSteps").is_some() && !matches!(act.tab_steps, Some(1..=5)))
        {
            return Err("use click or hover and optionally 1..5 Tab steps".into());
        }
        self.store.room()?;
        let reference = json!(act.r#ref);
        let (sid, index) = parse_ref(&reference)?;
        let shot = self.store.shot(&json!(sid))?;
        let trigger = shot
            .component(index)
            .ok_or("expected a recorded component")?;
        if act.tab_steps.is_some()
            && !(act.action == "click"
                && (trigger["kind"] == "dialog-trigger" || trigger["popup"] == "dialog"))
        {
            return Err("tabSteps requires a dialog trigger".into());
        }
        let b = self.browser.as_mut().ok_or("missing browser")?;
        let before = b.active_summary();
        let point = b.exercise(shot, index, &act.action)?;
        let mut reply = self
            .observe(&json!({"ref":reference}))
            .map_err(|e| format!("input sent, no stable follow-up, do not repeat: {e}"))?;
        let b = self.browser.as_mut().unwrap();
        reply["interaction"] = json!({"action":act.action,"point":point,"focusBefore":before,"focusAfter":b.active_summary()});
        if let Some(steps) = act.tab_steps {
            reply["interaction"]["afterScreenshot"] =
                b.modal_tabs(self.store.shot(&reply["shotId"])?, steps);
        }
        Ok(reply)
    }

    pub(super) fn observe(&mut self, a: &Value) -> Result<Value, String> {
        if a.as_object().map(|o| o.len()) != Some(1) {
            return Err("expected a single component ref".into());
        }
        self.store.room()?;
        let (sid, index) = parse_ref(&a["ref"])?;
        let source = self.store.shot(&json!(sid))?;
        let before = source
            .component(index)
            .ok_or("expected a recorded component")?;
        let b = self.browser.as_mut().ok_or("missing browser")?;
        if !source.is_current_document(b) {
            return Err("document changed, take a fresh overview".into());
        }
        let shot = b.screenshot(&json!({}))?;
        if !source.same_document(&shot) {
            shot.release(b);
            return Err("document changed during observation".into());
        }
        let mut reply = shot.meta.clone();
        let new = source.counterpart(index, &shot);
        reply["observation"] = json!({"sourceRef":a["ref"],"before":before,"sourceViewport":source.meta["viewport"],"status":"notIndexed"});
        if let Some(i) = new {
            reply["observation"]["status"] = json!("sameNode");
            reply["observation"]["after"] = json!(shot.component(i));
        }
        let id = self.store.insert(Record::Screenshot(shot))?;
        reply["shotId"] = json!(id);
        reply["triggers"] = self.store.shot(&reply["shotId"])?.triggers(id);
        if let Some(i) = new {
            reply["observation"]["ref"] = json!(format!("s{id}e{i}"));
        }
        Ok(reply)
    }
}
