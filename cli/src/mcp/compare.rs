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
    let fields = q
        .fields
        .unwrap_or_else(|| vec!["geometry".into(), "typography".into()]);
    visual::validate_fields(&fields)?;
    if fields.iter().any(|f| {
        !matches!(
            f.as_str(),
            "geometry" | "typography" | "textRuns" | "visibility"
        ) && !f.starts_with("css:")
    }) {
        return Err(
            "compare supports geometry, typography, visibility, textRuns and css:property".into(),
        );
    }
    let read = |shot: &Shot, id: u64, index: usize| -> Result<Value, String> {
        let mut snapshot = shot.frozen(index, &fields)?;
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
    changes
        .as_array_mut()
        .unwrap()
        .retain(|d| d["capturedBefore"] == true && d["capturedAfter"] == true);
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
