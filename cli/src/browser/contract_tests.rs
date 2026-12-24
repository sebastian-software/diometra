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
