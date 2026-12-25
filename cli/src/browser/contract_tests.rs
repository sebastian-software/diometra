use super::*;

fn snapshot() -> Contract {
    serde_json::from_value(json!({
        "schema":"diometra.contract/1",
        "plan":{"build":"base","fixture":"news","state":"list",
            "targets":[{"key":"vote","selector":"a","by":"data-id"}]},
        "environment":{"width":751,"height":700,"scroll":[0,0],"dpr":1,
            "language":"de","dark":false,"forcedColors":false,"reducedMotion":false,"userAgent":"Chrome"},
        "overflowXPx":53,
        "groups":[(["a","b"]).map(|id|json!({
            "tag":"a","attributes":{"data-id":id},"geometry":{"width":20,"height":20,"x":1,"y":1},
            "accessibility":{"name":id,"role":"link","ignored":false},
            "visibility":{"self":9,"outside":0},"fontSize":"16px",
            "contrast":{"status":"unknown"},"control":{"focused":false}
        }))]
    })).unwrap()
}

#[test]
fn joins_by_id_across_reorder_and_selector_change() {
    let a = snapshot();
    let mut b = snapshot();
    b.groups[0].reverse();
    b.plan.targets[0].selector = ".story a".into();
    let d = compare(&a, &b).unwrap();
    assert_eq!(d["matched"], 2);
    assert_eq!(d["changes"], json!([]));
    b.groups[0][0]["accessibility"]["name"] = json!("a");
    let d = compare(&a, &b).unwrap();
    assert_eq!(d["changes"][0]["key"], "b");
    assert_eq!(d["duplicateNames"][0]["after"]["a"], json!(["a", "b"]));
}

#[test]
fn reports_removed_and_added_keys_even_at_same_count() {
    let mut b = snapshot();
    b.groups[0][1]["attributes"]["data-id"] = json!("c");
    let d = compare(&snapshot(), &b).unwrap();
    assert_eq!(d["matched"], 1);
    assert_eq!(d["changes"][0]["status"], "removed");
    assert_eq!(d["changes"][1]["status"], "added");
}

#[test]
fn refuses_silent_mismatches() {
    let a = snapshot();
    let mut b = snapshot();
    b.environment.width += 1;
    let d = compare(&a, &b).unwrap();
    assert_eq!(d["comparable"], false);
    assert!(d["overflowXPx"].is_null());
    assert_eq!(d["matched"], 0);
    let mut b = snapshot();
    b.plan.state = "menu".into();
    assert_eq!(compare(&a, &b).unwrap()["comparable"], false);
    b.plan.state = "list".into();
    b.plan.targets[0].by = None;
    assert_eq!(
        compare(&a, &b).unwrap()["issues"][0]["reason"],
        "different-plan"
    );
    assert_eq!(compare(&b, &b).unwrap()["comparable"], false);
    b.groups[0].clear();
    assert_eq!(
        compare(&b, &b).unwrap()["issues"][0]["reason"],
        "unmatched-both"
    );
}

#[test]
fn refuses_ambiguous_missing_and_invalid_records() {
    let a = snapshot();
    let mut b = snapshot();
    b.groups[0][1]["attributes"]["data-id"] = json!("a");
    assert_eq!(
        compare(&a, &b).unwrap()["issues"][0]["after"],
        "ambiguous-key"
    );
    b.groups[0][1]["attributes"]["data-id"] = Value::Null;
    assert_eq!(
        compare(&a, &b).unwrap()["issues"][0]["after"],
        "missing-key"
    );
    b.groups[0][1]["geometry"] = Value::Null;
    assert!(compare(&a, &b).is_err());
    let mut plan = json!(a.plan);
    plan["targets"][0]["attributes"] = json!(["value"]);
    assert!(Plan::parse(plan).is_err());
}

#[test]
fn disappearing_overflow_does_not_hide_unchanged_misses() {
    let mut a = snapshot();
    let mut b = snapshot();
    b.overflow_x_px = 0;
    for s in [&mut a, &mut b] {
        s.groups[0][1]["visibility"] = json!({"self":0,"outside":9});
    }
    let d = compare(&a, &b).unwrap();
    assert_eq!(d["hitGaps"][0]["key"], "b");
    assert_eq!(d["overflowXPx"], json!([53, 0]));
    assert_eq!(d["changes"], json!([]));
}

#[test]
fn scoped_stats_include_unchanged_values_and_keep_coverage() {
    let mut a = snapshot();
    let mut b = snapshot();
    for c in [&mut a, &mut b] {
        c.groups[0][0]["contrast"] = json!({"status":"css-estimate","ratio":4.478089453577214});
        c.groups[0][1]["control"]["labels"] = Value::Null;
        c.groups[0][1]["visibility"] = json!({"self":0,"outside":0,"skipped":"no-visible-box"});
    }
    b.groups[0][0]["geometry"]["width"] = json!(50);
    b.groups[0][0]["control"]["labels"] = json!(0);
    let fields = [
        "contrast.ratio",
        "control.labels",
        "visibility.self",
        "control.focused",
    ]
    .map(String::from);
    let d = compare_fields(&a, &b, Some(&fields)).unwrap();
    let s = &d["summaries"];
    assert_eq!(s[0]["after"]["min"], json!(4.478089453577214));
    assert_eq!(s[0]["after"]["missing"], 1);
    assert_eq!(s[0]["after"]["buckets"][0]["examples"], json!(["a"]));
    assert_eq!(s[1]["after"]["null"], 1);
    assert_eq!(s[1]["after"]["min"], 0.0);
    assert_eq!(s[2]["after"]["skipped"], 1);
    assert_eq!(s[2]["after"]["min"], 9.0);
    assert_eq!(s[3]["after"]["buckets"][0]["value"], false);
    assert_eq!(d["changes"][0]["fields"].as_array().unwrap().len(), 1);
    assert_eq!(d["changes"][0]["fields"][0]["path"], "/control/labels");
    assert_eq!(d["changes"][0]["fields"][0]["capturedBefore"], false);
    assert!(compare(&a, &b).unwrap().get("summaries").is_none());
    b.environment.width += 1;
    let d = compare_fields(&a, &b, Some(&fields)).unwrap();
    assert_eq!(d["comparable"], false);
    assert_eq!(d["summaries"], json!([]));
}

#[test]
fn selective_reads_respect_targets_and_reject_invalid_queries() {
    let mut c = snapshot();
    c.groups.push(c.groups[0].clone());
    c.plan.targets.push(
        serde_json::from_value(json!({"key":"other","selector":"b","by":"data-id"})).unwrap(),
    );
    c.groups[1][0]["control"]["labels"] = Value::Null;
    let read = |q| c.read_fields(serde_json::from_value(q).unwrap());
    let d = read(json!({"keys":["a","z"],"fields":["accessibility.name"]})).unwrap();
    assert_eq!(d["items"].as_array().unwrap().len(), 2);
    assert_eq!(d["missingKeys"], json!(["z"]));
    let d=read(json!({"target":"other","keys":["a"],"fields":["control.labels","control.tabIndex","accessibility.name"]})).unwrap();
    assert_eq!(
        d["items"],
        json!([{"target":"other","key":"a","values":[null,{"unavailable":"missing"},"a"]}])
    );
    for query in [
        json!({"fields":[]}),
        json!({"fields":["tag","tag"]}),
        json!({"fields":["attributes.value"]}),
        json!({"fields":["control.value"]}),
        json!({"target":"unknown","fields":["tag"]}),
    ] {
        assert!(read(query).is_err());
    }
    c.groups[1][1]["attributes"]["data-id"] = json!("a");
    assert!(
        c.read_fields(serde_json::from_value(json!({"fields":["tag"]})).unwrap())
            .is_err()
    );
}

#[test]
fn filters_intersect_on_one_row_and_preserve_missing_keys() {
    let mut c = snapshot();
    for row in &mut c.groups[0] {
        row["contrast"] = json!({"status":"css-estimate","ratio":4.499999999});
        row["control"]["disabled"] = json!(false);
    }
    c.groups[0][1]["control"]["disabled"] = json!(true);
    let query = json!({"fields":["tag"],"keys":["a","b","z"],"where":[
        {"field":"contrast.ratio","op":"lt","value":4.5},
        {"field":"control.disabled","op":"eq","value":false}
    ]});
    let read = |c: &Contract| {
        c.read_fields(serde_json::from_value(query.clone()).unwrap())
            .unwrap()
    };
    let result = read(&c);
    assert_eq!(
        result["items"],
        json!([{"target":"vote","key":"a","values":["a"]}])
    );
    assert_eq!(result["missingKeys"], json!(["z"]));
    assert_eq!(
        result["selection"],
        json!({"candidates":2,"matched":1,"excluded":1,"unknown":0})
    );
    assert_eq!(result["fieldCoverage"].as_array().unwrap().len(), 3);
    c.groups[0][0]["contrast"]["ratio"] = json!(4.5);
    assert_eq!(read(&c)["selection"]["matched"], 0);
    c.groups[0][0]["contrast"] = json!({"status":"unknown"});
    c.groups[0][1]["contrast"] = json!({"status":"unknown"});
    assert_eq!(
        read(&c)["selection"],
        json!({"candidates":2,"matched":0,"excluded":1,"unknown":1})
    );
}

#[test]
fn coverage_reports_incomplete_measurements_by_build() {
    let a = snapshot();
    let mut b = snapshot();
    b.groups[0][1]["visibility"]["skipped"] = json!("no-visible-box");
    b.groups[0][0]["control"]["labels"] = Value::Null;
    let d = compare(&a, &b).unwrap();
    let cov = &d["coverage"][0];
    let captured = cov["capturedFields"].as_array().unwrap();
    assert!(captured.contains(&json!("attributes.data-id")));
    assert!(!captured.contains(&json!("visibility.self")));
    assert_eq!(cov["fieldGaps"]["visibility.self"]["after"]["skipped"], 1);
    assert_eq!(cov["fieldGaps"]["control.labels"]["before"]["missing"], 2);
    assert_eq!(cov["fieldGaps"]["control.labels"]["after"]["null"], 1);
    for (field, op, key) in [
        ("control.labels", "isNull", "a"),
        ("control.labels", "isMissing", "b"),
        ("visibility.self", "isSkipped", "b"),
    ] {
        let q = json!({"fields":["tag"],"where":[{"field":field,"op":op}]});
        let r = b.read_fields(serde_json::from_value(q).unwrap()).unwrap();
        assert_eq!(r["selection"]["matched"], 1);
        assert_eq!(r["items"][0]["key"], key);
    }
}

#[test]
fn filter_conditions_are_bounded_and_typed() {
    let c = snapshot();
    let invalid = |conditions: Value| {
        let query = json!({"fields":["tag"],"where":conditions});
        assert!(
            c.read_fields(serde_json::from_value(query).unwrap())
                .is_err()
        );
    };
    invalid(json!([{"field":"control.disabled","op":"eq","value":"false"}]));
    invalid(json!([{"field":"geometry","op":"lt","value":3}]));
    invalid(json!([{"field":"attributes.value","op":"isNull"}]));
    invalid(json!([{"field":"control.focused","op":"unsupported"}]));
    invalid(json!([{"field":"contrast.ratio","op":"lt"}]));
    invalid(json!([{"field":"contrast.ratio","op":"isMissing","value":1}]));
    invalid(json!(vec![json!({"field":"tag","op":"eq","value":"a"}); 9]));
}

#[test]
fn any_of_is_grouped_with_required_conditions_and_keeps_unknowns() {
    let c = snapshot();
    let mut q = json!({"fields":["tag"],"mode":"brief","anyOf":[
        {"field":"accessibility.name","op":"eq","value":"a"},
        {"field":"contrast.ratio","op":"lt","value":4.5}
    ]});
    let read = |v: Value| c.read_fields(serde_json::from_value(v).unwrap()).unwrap();
    let r = read(q.clone());
    assert_eq!(r["items"], json!([["vote", "a", ["a"]]]));
    assert_eq!(r["anyOf"], q["anyOf"]);
    assert_eq!(
        r["selection"],
        json!({"candidates":2,"matched":1,"excluded":0,"unknown":1})
    );
    q["where"] = json!([{"field":"accessibility.name","op":"ne","value":"a"}]);
    let r = read(q.clone());
    assert_eq!(
        r["selection"],
        json!({"candidates":2,"matched":0,"excluded":1,"unknown":1})
    );
    q["anyOf"] = json!([]);
    q["mode"] = json!("summary");
    let r = read(q);
    assert!(r.get("items").is_none());
    assert_eq!(
        r["summaries"][0]["distribution"]["buckets"][0]["examples"],
        json!(["b"])
    );
    assert_eq!(r["selection"]["matched"], 1);
    assert_eq!(r["fieldCoverage"][0]["measured"], 2);
}

#[test]
fn large_contract_limits_and_complete_rare_buckets() {
    let mut c = snapshot();
    let template = c.groups[0][0].clone();
    c.groups[0] = (0..2000)
        .map(|i| {
            let mut row = template.clone();
            row["attributes"]["data-id"] = json!(format!("k{i}"));
            row["control"]["disabled"] = json!(i < 10);
            row
        })
        .collect();
    let q = json!({"fields":["control.disabled","attributes.data-id"],"mode":"summary"});
    let r = c.read_fields(serde_json::from_value(q).unwrap()).unwrap();
    let buckets = &r["summaries"][0]["distribution"]["buckets"];
    assert_eq!(buckets[0]["examples"].as_array().unwrap().len(), 10);
    assert_eq!(buckets[1]["examples"].as_array().unwrap().len(), 3);
    assert_eq!(r["summaries"][1]["distribution"]["distinct"], 2000);
    c.groups[0].push(template);
    assert!(c.validate().is_err());
}

#[test]
fn over_limit_returns_exact_counts_and_no_misleading_prefix() {
    let c = snapshot();
    let mut q = json!({"fields":["tag"],"mode":"brief","maxMatches":1,"keys":["a","z","b"]});
    let read = |q: Value| c.read_fields(serde_json::from_value(q).unwrap());
    let r = read(q.clone()).unwrap();
    assert_eq!(r["selection"]["matched"], 2);
    assert_eq!(r["fieldCoverage"][0]["measured"], 2);
    assert_eq!(r["overLimit"], true);
    assert_eq!(r["scope"][0]["commonTag"], "a");
    assert_eq!(r["scope"][0]["commonRole"], "link");
    assert_eq!(r["scope"][0]["candidates"], 2);
    assert_eq!(r["items"], json!([]));
    assert_eq!(r["missingKeys"], json!(["z"]));
    q["maxMatches"] = json!(2);
    let r = read(q.clone()).unwrap();
    assert_eq!(r["overLimit"], false);
    assert_eq!(r["items"].as_array().unwrap().len(), 2);
    q["maxMatches"] = json!(0);
    assert!(read(q).is_err());
}

#[test]
fn selection_and_keys_retain_target_and_unknown_identity() {
    let mut c = snapshot();
    let mut t = serde_json::to_value(&c.plan.targets[0]).unwrap();
    t["key"] = json!("other");
    c.plan.targets.push(serde_json::from_value(t).unwrap());
    c.groups.push(c.groups[0].clone());
    c.groups[1][1]["tag"] = json!("button");
    c.groups[1][1]["accessibility"]["role"] = json!("button");
    let read = |q: Value| c.read_fields(serde_json::from_value(q).unwrap());
    let mut q = json!({"mode":"selection","fields":["control.tabIndex"],"keys":["a","b","absent"],
        "anyOf":[{"field":"accessibility.name","op":"eq","value":"a"},
                 {"field":"control.tabIndex","op":"gt","value":0}]});
    let r = read(q.clone()).unwrap();
    assert!(r.get("items").is_none());
    assert_eq!(r["missingKeys"], json!(["absent"]));
    assert_eq!(
        r["selection"],
        json!({"candidates":4,"matched":2,"excluded":0,"unknown":2})
    );
    for scope in r["scope"].as_array().unwrap() {
        assert_eq!(scope["matched"], 1);
        assert_eq!(scope["unknown"], 1);
        assert_eq!(scope["exampleKeys"], json!(["a"]));
        assert_eq!(scope["unknownExampleKeys"], json!(["b"]));
    }
    assert!(r["scope"][0].get("tagCounts").is_none());
    assert_eq!(r["scope"][1]["tagCounts"], json!({"a":1,"button":1}));
    assert_eq!(r["scope"][1]["roleCounts"], json!({"link":1,"button":1}));
    q["maxMatches"] = json!(5);
    assert!(read(q.clone()).is_err());
    q["mode"] = json!("keys");
    assert!(read(q.clone()).is_err());
    q.as_object_mut().unwrap().remove("maxMatches");
    let exported = read(q.clone()).unwrap();
    assert_eq!(exported["items"], json!([["vote", "a"], ["other", "a"]]));
    assert_eq!(exported["selection"], r["selection"]);
    assert_eq!(exported["fieldCoverage"], r["fieldCoverage"]);
    q["target"] = json!("other");
    assert_eq!(read(q).unwrap()["items"], json!([["other", "a"]]));
}

#[test]
fn singleton_without_key_and_empty_selection() {
    let mut c = snapshot();
    c.groups[0].truncate(1);
    c.plan.targets[0].by = None;
    let read = |q: Value| c.read_fields(serde_json::from_value(q).unwrap()).unwrap();
    let mut q = json!({"mode":"keys","fields":["tag"]});
    assert_eq!(read(q.clone())["items"], json!([["vote", null]]));
    q["mode"] = json!("selection");
    q["where"] = json!([{"field":"tag","op":"eq","value":"button"}]);
    let r = read(q);
    assert_eq!(r["scope"][0]["excluded"], 1);
    assert_eq!(r["scope"][0]["exampleKeys"], json!([]));
}

#[test]
fn joint_preserves_unavailable_cells_and_counts_beyond_table_limit() {
    let mut c = snapshot();
    let mut row = c.groups[0][0].clone();
    row["attributes"]["aria-controls"] = Value::Null;
    row["visibility"]["skipped"] = json!("offscreen");
    c.groups[0] = (0..20)
        .map(|n| {
            let mut r = row.clone();
            r["attributes"]["data-id"] = json!(format!("k{n}"));
            r
        })
        .collect();
    let read = |q: Value| c.read_fields(serde_json::from_value(q).unwrap());
    let mut q = json!({"mode":"joint","fields":["attributes.aria-controls","contrast.ratio","visibility.self"]});
    let r = read(q.clone()).unwrap();
    assert_eq!(r["schema"], "diometra.contract-joint/1");
    assert_eq!(
        r["summaries"][0]["buckets"],
        json!([{"values":[null,{"unavailable":"missing"},{"unavailable":"skipped"}],"count":20}])
    );
    q["fields"] = json!(["tag", "control.tabIndex", "accessibility.name", "fontSize"]);
    assert!(read(q.clone()).is_err());
    q["fields"] = json!(["attributes.data-id"]);
    let r = read(q.clone()).unwrap();
    assert_eq!(r["selection"]["matched"], 20);
    assert_eq!(r["fieldCoverage"][0]["measured"], 20);
    assert_eq!(r["summaries"][0]["complete"], false);
    assert_eq!(r["summaries"][0]["buckets"], json!([]));
    q["where"] = json!([{"field":"tag","op":"eq","value":"button"}]);
    let r = read(q).unwrap();
    assert_eq!(r["summaries"][0]["complete"], true);
    assert_eq!(r["summaries"][0]["matched"], 0);
    assert_eq!(r["selection"]["excluded"], 20);
}
