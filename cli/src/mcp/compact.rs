//! Bound list replies at row boundaries. Never shorten the stored record.
use serde_json::{Value, json};

pub(super) fn report_target(row: &mut Value, args: &Value) {
    compact_target(row);
    row["report"] =
        json!({"measurementId":args["measurementId"],"instrument":"targets","row":row["id"]});
}

fn compact_target(row: &mut Value) {
    if row["selector"].as_str().is_some_and(|s| s.len() > 80) {
        row.as_object_mut().unwrap().remove("selector");
    }
    let facts = &mut row["facts"];
    if let Some(target) = facts["target"].as_object_mut() {
        target.remove("boxes");
        if let Some(Value::Array(samples)) = target.remove("samples") {
            target.insert("sampleCount".into(), json!(samples.len()));
            target.insert(
                "insideCount".into(),
                json!(samples.iter().filter(|s| s["inside"] == true).count()),
            );
        }
    }
    if let Some(examples) = facts["examples"].as_array_mut() {
        examples.truncate(1);
        if let Some(first) = examples.first_mut() {
            first.as_object_mut().unwrap().remove("peerTarget");
            first["peer"].as_object_mut().unwrap().remove("selector");
        }
    }
}

// Small reference batches are often one row over the ordinary paging
// threshold. Keep the requested fields intact whenever they fit. Try
// shorter field groups only when this would avoid a round trip entirely.
// The stored inspection and all read pages always contain the original.
fn fit_refs(v: &mut Value) -> bool {
    // 6.5 KiB leaves room below the review client's 6,800-character limit.
    const LIMIT: usize = 6656;
    if v.to_string().len() <= LIMIT {
        return true;
    }
    let mut reply = v.clone();
    reply["details"] = json!({"tool":"read","id":v["inspectionId"],"offset":0});
    let mut fields = Vec::new();
    for field in ["labels", "lines", "layout", "typography", "textRuns"] {
        let mut changed = false;
        for (i, row) in reply["data"]["items"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .enumerate()
        {
            if let Some(value) = row.get_mut(field) {
                shorten(field, value);
                changed |= *value != v["data"]["items"][i][field];
            }
        }
        if changed {
            fields.push(field);
            reply["compactFields"] = json!(fields);
            if reply.to_string().len() <= LIMIT {
                *v = reply;
                return true;
            }
        }
    }
    false
}

fn shorten(field: &str, value: &mut Value) {
    let Some(map) = value.as_object_mut() else {
        return;
    };
    match field {
        "labels" => {
            map.remove("target");
            if let Some(ax) = map.get_mut("accessible").and_then(Value::as_object_mut) {
                ax.remove("sources");
            }
            if let Some(items) = map.get_mut("candidates").and_then(Value::as_array_mut) {
                for candidate in items.iter_mut().filter_map(Value::as_object_mut) {
                    for key in ["selector", "owner", "fragments"] {
                        candidate.remove(key);
                    }
                }
            }
        }
        "lines" => {
            if let Some(items) = map.get("fragments").and_then(Value::as_array)
                && items.len() > 2
            {
                let count = items.len();
                map.remove("fragments");
                map.insert("fragmentCount".into(), json!(count));
            }
        }
        "layout" => {
            map.remove("previous");
            map.remove("next");
            if let Some(style) = map.get_mut("self").and_then(Value::as_object_mut) {
                style.retain(|k, _| {
                    matches!(
                        k.as_str(),
                        "display" | "float" | "position" | "margin" | "padding"
                    )
                });
            }
            if let Some(parent) = map.get_mut("parent").and_then(Value::as_object_mut)
                && let Some(style) = parent.get_mut("style").and_then(Value::as_object_mut)
            {
                style.retain(|k, _| matches!(k.as_str(), "display" | "float" | "position" | "gap"));
            }
        }
        "typography" => map.retain(|k, _| {
            matches!(
                k.as_str(),
                "font-size" | "font-weight" | "line-height" | "letter-spacing" | "font-style"
            )
        }),
        "textRuns" => {
            if let Some(items) = map.get_mut("styles").and_then(Value::as_array_mut) {
                for style in items.iter_mut().filter_map(Value::as_object_mut) {
                    style.remove("fontFamily");
                }
            }
        }
        _ => unreachable!(),
    }
}

// A contract can have several long arrays. Keep group indexes stable across pages.
// Partial exports must never masquerade as full offline snapshots.
fn contract_page(args: &Value, v: &mut Value, snapshot: bool) {
    const BUDGET: usize = 5900;
    let offset = args["offset"].as_u64().unwrap_or_default() as usize;
    if args["full"] == true || (offset == 0 && v.to_string().len() <= BUDGET) {
        return;
    }
    let paths = if snapshot {
        v["schema"] = json!("diometra.contract-page/1");
        (0..v["groups"].as_array().unwrap().len())
            .map(|i| format!("/groups/{i}"))
            .collect::<Vec<_>>()
    } else if v.get("fieldCoverage").is_some() {
        let mut paths = vec!["/fieldCoverage".into()];
        if v.get("scope").is_some() {
            paths.push("/scope".into());
        }
        for path in ["/summaries", "/items", "/missingKeys"] {
            if v.pointer(path).is_some() {
                paths.push(path.into());
            }
        }
        paths
    } else {
        [
            "/issues",
            "/coverage",
            "/summaries",
            "/duplicateNames",
            "/hitGaps",
            "/changes",
        ]
        .into_iter()
        .filter(|p| v.pointer(p).is_some())
        .map(String::from)
        .collect()
    };
    let mut all = vec![];
    for path in &paths {
        let list = v.pointer_mut(path).unwrap().as_array_mut().unwrap();
        all.extend(list.drain(..).map(|row| (path, row)));
    }
    let total = all.len();
    let mut bytes = v.to_string().len();
    let mut returned = 0;
    for (path, row) in all.into_iter().skip(offset) {
        let size = row.to_string().len() + 1;
        if returned > 0 && bytes + size > BUDGET {
            break;
        }
        bytes += size;
        v.pointer_mut(path)
            .unwrap()
            .as_array_mut()
            .unwrap()
            .push(row);
        returned += 1;
    }
    let mut page =
        json!({"offset":offset,"total":total,"returned":returned,"oversize":bytes>BUDGET});
    if offset.saturating_add(returned) < total {
        page["nextOffset"] = json!(offset + returned);
        if snapshot {
            page["id"] = args["id"].clone();
        }
    }
    v["page"] = page;
}

// Keep every stop in the initial response, even for long paths with many
// overlays. The original, including every selector, remains in the store.
fn path_table(v: &Value) -> Value {
    let steps = v["steps"].as_array().expect("keyboard steps");
    let mut result = json!({"schema":v["schema"],"pathId":v["pathId"],"key":v["key"],
        "attempted":v["attempted"],"stop":v["stop"],"coverage":v["coverage"],"viewport":v["viewport"],
        "dpr":v["dpr"],"compactSteps":true,"details":{"tool":"read","id":v["pathId"],"offset":0}});
    for k in [
        "start",
        "viewportRestored",
        "restorationError",
        "error",
        "omittedEffectSteps",
        "offscreenSteps",
        "replacements",
        "visualSummary",
        "previewError",
        "missingPairs",
        "omittedSegments",
        "attention",
    ] {
        if let Some(value) = v.get(k).filter(|x| !x.is_null()) {
            result[k] = value.clone();
        }
    }
    let images: Vec<_> = v["images"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|img| {
            let mut item = json!({"shotId":img["shotId"]});
            for key in ["effectStep", "segment", "annotated"] {
                if let Some(value) = img.get(key) {
                    item[key] = value.clone();
                }
            }
            item
        })
        .collect();
    result["images"] = json!(images);
    let mut changes = Vec::new();
    for step in steps {
        let effects = &step["effects"];
        if effects["hitTest"]["tested"] == 0
            || effects["changes"].is_array()
            || effects["hitTest"]["other"].is_array()
            || effects["coverage"].is_string()
        {
            changes.push(json!({"step":step["step"],"effects":effects}));
        }
    }
    result["effectSteps"] = json!(changes.iter().map(|c| &c["step"]).collect::<Vec<_>>());
    for (cap, rects) in [(56, true), (24, true), (16, false), (0, false)] {
        let mut columns = vec!["step", "role", "name", "focusVisible", "inMain"];
        if rects {
            columns.push("rect");
        }
        let mut rows = Vec::new();
        for s in steps {
            let shorten = |value: &Value, n| {
                value.as_str().map(|text| {
                    let mut short: String = text.chars().take(n).collect();
                    if text.len() > short.len() {
                        short.push('…');
                    }
                    short
                })
            };
            let mut row = vec![
                s["step"].clone(),
                json!(shorten(&s["accessibility"]["role"], 18)),
                json!(shorten(&s["accessibility"]["name"], cap)),
                s["focusVisible"].clone(),
                s["inMain"].clone(),
            ];
            if rects {
                row.push(s["rect"].clone());
            }
            rows.push(row);
        }
        result["stepTable"] = json!({"columns":columns,"rows":rows});
        if result.to_string().len() < 5050 {
            break;
        }
        result.as_object_mut().unwrap().remove("attention");
    }
    let mut kept = Vec::new();
    let mut bytes = result.to_string().len() + 80;
    for mut change in changes {
        let e = &mut change["effects"];
        if let Some(items) = e["changes"].as_array_mut() {
            // Include the first shift alongside an expanded or revealed panel.
            let shift = items
                .iter()
                .find(|i| i["deltaXYWH"][1].as_f64().is_some_and(|dy| dy != 0.))
                .cloned();
            items.truncate(2);
            if let Some(item) = shift
                && !items.contains(&item)
            {
                items.push(item);
            }
        }
        let cost = change.to_string().len() + 1;
        if bytes + cost <= 6450 {
            kept.push(change);
            bytes += cost;
        }
    }
    result["effectSamples"] = json!(kept);
    result
}

pub(super) fn page(name: &str, args: &Value, v: &mut Value) {
    if matches!(name, "contract_diff" | "contract_read")
        || (name == "read" && v["schema"] == "diometra.contract/1")
    {
        return contract_page(args, v, name == "read");
    }
    // A long walk is active. Summarize it once and point at the stored
    // path for detail. Never suggest sending another set of keys to page.
    if name == "tab_order" {
        if v.to_string().len() <= 6450 {
            return;
        }
        let mut compact = v.clone();
        compact["details"] = json!({"tool":"read","id":v["pathId"],"offset":0});
        compact["compactSteps"] = json!(true);
        for step in compact["steps"].as_array_mut().into_iter().flatten() {
            if let Some(row) = step.as_object_mut() {
                row.retain(|key, value| {
                    !value.is_null()
                        && matches!(
                            key.as_str(),
                            "step"
                                | "node"
                                | "segment"
                                | "effects"
                                | "accessibility"
                                | "inMain"
                                | "focusVisible"
                                | "documentFocused"
                                | "rect"
                                | "tag"
                                | "tabIndex"
                                | "previousNodeDetached"
                                | "activeElement"
                                | "repeatedFrom"
                                | "insideModal"
                        )
                });
            }
        }
        if compact.to_string().len() <= 6450 {
            *v = compact;
        } else {
            *v = path_table(v);
        }
        return;
    }
    let inspection = matches!(name, "inspect" | "read");
    if !inspection && !matches!(name, "attention" | "report" | "compare") {
        return;
    }
    let keyboard = name == "read" && v["schema"] == "diometra.tab-order/1";
    let path = if keyboard {
        "/steps"
    } else if inspection {
        "/data/items"
    } else {
        "/items"
    };
    let Some(rows) = v.pointer(path).and_then(Value::as_array) else {
        return;
    };
    let total = if inspection {
        rows.len()
    } else {
        v["total"].as_u64().unwrap_or_default() as usize
    };
    if name == "inspect"
        && args["full"] != true
        && args["refs"].is_array()
        && (2..=10).contains(&total)
        && fit_refs(v)
    {
        return;
    }
    let offset = if name == "inspect" {
        0
    } else {
        args["offset"].as_u64().unwrap_or(0) as usize
    };
    let id = v[if keyboard { "pathId" } else { "inspectionId" }].clone();
    // Count just the envelope and the rows we will actually return.
    let mut records = v.pointer_mut(path).unwrap().take();

    let rows = records.as_array_mut().unwrap();
    // Measurement queries already apply their offset. Batch inspections
    // and keyboard reads slice a copy of the complete original observation.
    if inspection && offset > 0 {
        rows.drain(..offset.min(rows.len()));
    }
    let target_list =
        name == "report" && args["instrument"] == "targets" && args.get("group").is_some();
    let mut bytes = v.to_string().len();
    const BUDGET: usize = 5900;
    if args["full"] != true {
        let mut count = 0;
        for row in rows.iter_mut() {
            let hint = name == "attention" && row["topic"] == "targets";
            if target_list || hint {
                if hint {
                    compact_target(&mut row["evidence"]);
                } else {
                    report_target(row, args);
                }
                v["compactTargets"] = json!(true);
            }
            let size = row.to_string().len() + 1;
            if count > 0 && bytes + size > BUDGET {
                break;
            }
            bytes += size;
            count += 1;
        }
        rows.truncate(count);
    }
    let returned = rows.len();
    *v.pointer_mut(path).unwrap() = records;
    let next = offset.saturating_add(returned);
    if next < total || (inspection && offset > 0) || bytes > BUDGET {
        let mut page = json!({"offset":offset,"returned":returned,"total":total});
        if next < total {
            page["nextOffset"] = json!(next);
            page["tool"] = json!(if inspection { "read" } else { name });
            if inspection {
                page["id"] = id;
            }
        }
        if bytes > BUDGET {
            page["oversize"] = json!(true);
        }
        v["page"] = page;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_active_walk_keeps_all_stops_with_replay_pointer() {
        let steps: Vec<_> = (0..=16)
            .map(|i| {
                json!({"step":i,"selector":"s".repeat(600),"focusVisible":false,"inMain":true,
                "accessibility":{"name":"Next","role":"link"}})
            })
            .collect();
        let mut path = json!({"schema":"diometra.tab-order/1","pathId":17,"steps":steps});
        page("tab_order", &json!({"steps":16}), &mut path);
        assert_eq!(path["steps"].as_array().unwrap().len(), 17);
        assert_eq!(path["steps"][0]["focusVisible"], false);
        assert_eq!(path["steps"][16]["accessibility"]["name"], "Next");
        assert_eq!(path["details"], json!({"tool":"read","id":17,"offset":0}));
        for step in path["steps"].as_array_mut().unwrap() {
            step["accessibility"]["name"] = json!("n".repeat(600));
        }
        let mut long = json!({"schema":"diometra.tab-order/1","pathId":18,"steps":path["steps"]});
        page("tab_order", &json!({"steps":16}), &mut long);
        assert_eq!(long["details"]["id"], 18);
        assert_eq!(long["stepTable"]["rows"].as_array().unwrap().len(), 17);
        assert!(long.to_string().len() <= 6450);
        let mut huge = json!({"pathId":19,"steps":(0..=64).map(|i|json!({"step":i,"accessibility":{"name":"🌐".repeat(200),"role":"link"},"effects":{"changes":[{"selector":"s".repeat(240)}]}})).collect::<Vec<_>>()});
        page("tab_order", &json!({"steps":64}), &mut huge);
        assert_eq!(huge["stepTable"]["rows"].as_array().unwrap().len(), 65);
        assert!(huge.to_string().len() <= 6450);
    }

    #[test]
    fn keyboard_reads_page_complete_steps_without_replaying_keys() {
        let steps: Vec<_> = (0..=32)
            .map(|i| json!({"step":i,"selector":"step".repeat(145)}))
            .collect();
        let original =
            json!({"schema":"diometra.tab-order/1","pathId":17,"steps":steps,"stop":"limit"});
        let mut rows = Vec::new();
        loop {
            let mut r = original.clone();
            page("read", &json!({"id":17,"offset":rows.len()}), &mut r);
            assert!(r.to_string().len() < 6800);
            rows.extend(r["steps"].as_array().unwrap().iter().cloned());
            if r["page"]["nextOffset"].is_null() {
                break;
            }
            assert_eq!(r["page"]["nextOffset"], rows.len());
            assert_eq!(r["page"]["id"], 17);
        }
        assert_eq!(rows, steps);
        let mut full = original.clone();
        page("read", &json!({"id":17,"full":true}), &mut full);
        assert_eq!(full, original);
    }

    #[test]
    fn small_ref_batches_keep_css_and_link_back_to_exact_rows() {
        let refs: Vec<_> = (0..6).map(|i| format!("s3e{i}")).collect();
        let args = json!({"refs":refs,"fields":["typography","css:font-family","geometry"]});
        let rows: Vec<_> = refs
            .iter()
            .map(|r| {
                json!({"ref":r,"geometry":{"width":13.5},
            "typography":{"font-size":"14px","font-family":"woff,".repeat(110)},
            "css":{"font-family":"woff,".repeat(110)},"unavailable":[] })
            })
            .collect();
        let original = json!({"inspectionId":42,"data":{"items":rows}});
        let mut reply = original.clone();
        page("inspect", &args, &mut reply);
        assert_eq!(reply["compactFields"], json!(["typography"]));
        assert_eq!(reply["details"], json!({"id":42,"tool":"read","offset":0}));
        assert!(reply.get("page").is_none());
        for (i, row) in rows.iter().enumerate() {
            let item = &reply["data"]["items"][i];
            for key in ["ref", "geometry", "css", "unavailable"] {
                assert_eq!(item[key], row[key]);
            }
            assert_eq!(item["typography"]["font-size"], "14px");
        }

        for (tool, args) in [
            ("read", reply["details"].clone()),
            ("inspect", json!({"refs":refs,"full":true})),
        ] {
            let mut detailed = original.clone();
            page(tool, &args, &mut detailed);
            assert!(detailed.get("compactFields").is_none());
            assert_eq!(detailed["data"]["items"][0], rows[0]);
        }
    }

    #[test]
    fn unsuitable_projection_keeps_full_paginated_rows() {
        let row = json!({"ref":"s2e7","lines":{"fragments":[1,2,3]},
            "accessibility":{"name":"x".repeat(1500)}});
        let mut batch = json!({"inspectionId":2,"data":{"items":vec![row.clone();5]}});
        page("inspect", &json!({"refs":vec!["s2e7";5]}), &mut batch);
        assert!(batch.get("compactFields").is_none() && batch.get("details").is_none());
        assert_eq!(batch["page"]["tool"], "read");
        assert_eq!(batch["data"]["items"][0], row);
    }

    #[test]
    fn replay_does_not_skip_or_split_a_row() {
        let rows: Vec<_> = (0..12)
            .map(|i| json!({"n":i,"value":"x".repeat(1500)}))
            .collect();
        let original = json!({"inspectionId":3,"data":{"items":rows}});
        let mut seen = vec![];
        loop {
            let mut v = original.clone();
            page("read", &json!({"id":3,"offset":seen.len()}), &mut v);
            assert!(v.to_string().len() < 6100);
            seen.extend(v["data"]["items"].as_array().unwrap().iter().cloned());
            if v["page"]["nextOffset"].is_null() {
                break;
            }
            assert_eq!(v["page"]["nextOffset"], seen.len());
            assert_eq!(v["page"]["id"], 3);
        }
        assert_eq!(seen, rows);
    }
}
