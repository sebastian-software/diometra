//! Cross-shot comparisons are pure reads. A ref is always interpreted in its
//! source shot, never as an array offset in the destination.
use super::{Store, parse_ref, store};
use crate::browser::visual::{self, Shot};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    #[serde(rename = "ref")]
    reference: String,
    #[serde(rename = "shotId")]
    shot_id: u64,
    fields: Option<Vec<String>>,
}

pub(super) fn element(store: &Store, args: &Value) -> Result<Value, String> {
    if let Some(ids) = args.get("shotIds") {
        if args.as_object().is_none_or(|o| o.len() != 2) {
            return Err("visual comparison accepts only ref and shotIds".into());
        }
        return sheet(store, &args["ref"], ids);
    }
    compare(store, args, &Default::default())
}
fn compare(store: &Store, args: &Value, rasters: &[visual::Raster; 2]) -> Result<Value, String> {
    if let Some(refs) = args.get("refs") {
        let refs = refs
            .as_array()
            .filter(|v| (1..=20).contains(&v.len()))
            .ok_or("need 1..20 refs")?;
        if args.get("ref").is_some() {
            return Err("use ref or refs".into());
        }
        let mut query = args.clone();
        let obj = query.as_object_mut().unwrap();
        obj.remove("refs");
        let offset = obj
            .remove("offset")
            .unwrap_or(json!(0))
            .as_u64()
            .filter(|n| *n < refs.len() as u64)
            .ok_or("invalid batch offset")?;
        let source = parse_ref(&refs[0])?.0;
        let mut items = Vec::new();
        for r in refs {
            if parse_ref(r)?.0 != source {
                return Err("all refs must belong to one shot".into());
            }
            query["ref"] = r.clone();
            items.push(compare(store, &query, rasters)?);
        }
        let meta = |side: &str| {
            let view = &items[0][side];
            json!({"shotId":view["shotId"],"viewport":view["viewport"],"dpr":view["dpr"],"observedAtMs":view["observedAtMs"]})
        };
        let mut result = json!({"schema":"diometra.comparisons/1","before":meta("before"),"after":meta("after"),"total":items.len()});
        for item in &mut items {
            for side in ["before", "after"] {
                item[side]
                    .as_object_mut()
                    .unwrap()
                    .retain(|k, _| matches!(k.as_str(), "ref" | "unavailable"));
            }
            item.as_object_mut().unwrap().remove("schema");
            if let Some(changes) = item.get_mut("changes").and_then(Value::as_array_mut) {
                for change in changes {
                    change
                        .as_object_mut()
                        .unwrap()
                        .retain(|k, _| !k.starts_with("captured"));
                }
            }
        }
        result["items"] = json!(&items[offset as usize..]);
        return Ok(result);
    }
    let q: Query = serde_json::from_value(args.clone()).map_err(|e| e.to_string())?;
    let (a, i) = parse_ref(&json!(q.reference))?;
    let b = q.shot_id;
    if a == b {
        return Err("choose two different shots".into());
    }
    let from = store.shot(&json!(a))?;
    let to = store.shot(&json!(b))?;
    if from.meta["indexed"] != true || to.meta["indexed"] != true {
        return Err("compare needs two indexed shots".into());
    }
    let mut fields = q
        .fields
        .unwrap_or_else(|| vec!["geometry".into(), "typography".into()]);
    // These are the display keys emitted by responsive.headings.
    for field in &mut fields {
        if matches!(field.as_str(), "headingLines" | "fontSize") {
            *field = "typography".into();
        }
    }
    visual::validate_fields(&fields)?;
    let read = |shot: &Shot, id: u64, index: usize| -> Result<Value, String> {
        let mut snapshot = shot.frozen_with(index, &fields, &rasters[usize::from(id == b)])?;
        snapshot["ref"] = json!(format!("s{id}e{index}"));
        snapshot["shotId"] = json!(id);
        if fields.iter().any(|f| f == "typography")
            && let Some(n) = shot.heading(index)["lines"].as_u64()
        {
            snapshot["data"]["headingLines"] = json!(n);
        }
        Ok(snapshot)
    };
    let before = read(from, a, i)?;
    let Some(j) = from.counterpart(i, to) else {
        return Ok(json!({"schema":"diometra.compare/1","before":before,
            "after":{"shotId":b,"viewport":to.meta["viewport"],"dpr":to.meta["dpr"],"observedAtMs":to.meta["observedAtMs"]},
            "status":if from.same_document(to) {"notIndexed"} else {"differentDocument"}}));
    };
    let after = read(to, b, j)?;
    // A one-sided capture is missing evidence, not a style change.
    let mut changes = store::diff(&before["data"], &after["data"]);
    changes.as_array_mut().unwrap().retain(|d| {
        d["capturedBefore"] == true
            && d["capturedAfter"] == true
            && d["path"] != "/layout/parent/element"
    });
    Ok(
        json!({"schema":"diometra.compare/1","status":"sameNode","before":before,"after":after,"changes":changes}),
    )
}

// A compact comparison stays with the new view so an agent sees the size
// and wrap count at each width even after Chrome restores the desktop.
pub(super) fn headings(a: u64, from: &Shot, b: u64, to: &Shot) -> Option<Value> {
    if !from.same_document(to) || from.meta["viewport"]["width"] == to.meta["viewport"]["width"] {
        return None;
    }
    let items = from
        .headings()
        .take(3)
        .map(|i| {
            let mut row = json!({"ref":format!("s{a}e{i}"),"before":from.heading(i)});
            if let Some(j) = from.counterpart(i, to) {
                row["status"] = json!("sameNode");
                row["afterRef"] = json!(format!("s{b}e{j}"));
                row["compare"] = json!({"ref":row["ref"],"shotIds":[b]});
                row["after"] = to.heading(j);
            } else {
                row["status"] = json!("notIndexed");
            }
            row
        })
        .collect::<Vec<_>>();
    if items.is_empty() {
        return None;
    }
    Some(json!({"beforeShotId":a,"afterShotId":b,
        "beforeWidth":from.meta["viewport"]["width"],"afterWidth":to.meta["viewport"]["width"],
        "headings":items,"omitted":from.headings().count().saturating_sub(3)}))
}

// A visual comparison always follows the original browser node. An absent
// counterpart has a result row but never gets a substitute picture.
pub(super) fn sheet(store: &Store, reference: &Value, targets: &Value) -> Result<Value, String> {
    sheet_with(store, reference, targets, None)
}

// Reuse the two decoded boundary screenshots across pairs. Ordinary full-page
// comparisons release each raster before decoding the next one.
pub(super) fn sheet_with(
    store: &Store,
    reference: &Value,
    targets: &Value,
    cache: Option<&mut std::collections::HashMap<u64, visual::Raster>>,
) -> Result<Value, String> {
    let mut cache = cache;
    let (a, i) = parse_ref(reference)?;
    let from = store.shot(&json!(a))?;
    from.reference(i)?;
    let targets = targets
        .as_array()
        .filter(|v| (1..=3).contains(&v.len()))
        .ok_or("supply 1..3 other shotIds")?;
    let mut ids = vec![a];
    for id in targets {
        let id = id.as_u64().ok_or("invalid shotId")?;
        if ids.contains(&id) {
            return Err("use distinct shots, excluding the source".into());
        }
        ids.push(id);
    }
    let mut summary = visual::Sheet::default();
    let mut rows = Vec::new();
    for sid in ids {
        let shot = store.shot(&json!(sid))?;
        let mut row = json!({"shotId":sid,"viewport":shot.meta["viewport"],"dpr":shot.meta["dpr"],"observedAtMs":shot.meta["observedAtMs"]});
        if shot.meta["indexed"] != true {
            row["status"] = json!("unindexed");
        } else if let Some(j) = if sid == a {
            Some(i)
        } else {
            from.counterpart(i, shot)
        } {
            row["status"] = json!(if sid == a { "source" } else { "sameNode" });
            row["ref"] = json!(format!("s{sid}e{j}"));
            let temp = visual::Raster::default();
            let raster = match &mut cache {
                Some(entries) => &*entries.entry(sid).or_default(),
                None => &temp,
            };
            summary.add(shot, j, &mut row, raster)?;
        } else {
            row["status"] = json!(if from.same_document(shot) {
                "notIndexed"
            } else {
                "differentDocument"
            });
        }
        rows.push(row);
    }
    let mut result = json!({"schema":"diometra.responsive/1","rows":rows,"order":"top-to-bottom","scale":"css-pixels"});
    if rows.iter().any(|r| r.get("panelPixels").is_some()) {
        result["pngBase64"] = json!(summary.encode()?);
    }
    Ok(result)
}
