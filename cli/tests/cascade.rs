//! Same checks run against recorded Chrome data or a freshly captured fixture.
use serde_json::{Value, json};
use std::process::Command;

fn run(cmd: &str, key: &str, name: &str) -> Value {
    let path = std::env::var("DIOMETRA_TEST_SNAPSHOT")
        .unwrap_or_else(|_| "../examples/cascade.json".into());
    let out = Command::new(env!("CARGO_BIN_EXE_diometra"))
        .args([cmd, &path, key, name])
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", out.stderr);
    serde_json::from_slice(&out.stdout).unwrap()
}
fn trace(key: &str, name: &str) -> Value {
    run("trace", key, name)["resolution"].take()
}

#[test]
fn normal_priority_comes_from_blink_even_for_functional_selectors() {
    let t = trace("card", "word-spacing");
    assert_eq!(t["computed"], "6px");
    assert_eq!(t["winner"]["selector"], ":is(#example, .card)");
    assert_eq!(
        t["winner"]["rule"]["selectors"][0]["specificity"],
        json!([1, 0, 0])
    );
    assert_eq!(t["overridden"].as_array().unwrap().len(), 2);
    assert_eq!(trace("edge", "text-indent")["winner"]["value"], "5px");
    assert_eq!(trace("card", "letter-spacing")["computed"], "3px");
}

#[test]
fn layers_reverse_only_for_important_and_inline_retains_priority() {
    let t = trace("card", "padding-top");
    assert_eq!(t["computed"], "24px");
    assert_eq!(t["winner"]["rule"]["layer"], json!(["base"]));
    assert_eq!(t["winner"]["important"], true);
    let r = trace("card", "height");
    assert_eq!(r["winner"]["value"], "revert-layer");
    assert_eq!(r["source"]["rule"]["layer"], json!(["theme"]));
    assert_eq!(r["computed"], "96px");
    for (node, name, value) in [
        ("edge", "padding-right", "32px"),
        ("card", "width", "210px"),
    ] {
        let r = trace(node, name);
        assert_eq!(r["computed"], value);
        assert_eq!(r["winner"]["rule"]["origin"], "inline");
    }
}
#[test]
fn inheritance_is_scoped_to_the_definition() {
    let t = run("trace", "card", "font-size");
    assert_eq!(t["resolvedOnTarget"]["--base"], "5rem");
    let r = &t["resolution"];
    assert_eq!(r["computed"], "24px");
    let vars = r["variables"].as_array().unwrap();
    assert_eq!(vars.len(), 2);
    assert_eq!(vars[0]["name"], "--alias");
    assert_eq!(vars[1]["name"], "--base");
    assert_eq!(vars[1]["atAncestor"], 3);
    assert_eq!(vars[1]["computedAtUse"], "1.5rem");
    assert_eq!(vars[1]["source"]["selector"], ":root");
    let margin = trace("card", "margin-top");
    assert_eq!(margin["winner"]["value"], "inherit");
    assert_eq!(margin["source"]["selector"], "main");
    assert_eq!(margin["computed"], "21px");
    assert_eq!(trace("edge", "margin-top")["status"], "initial");
}

#[test]
fn cycles_fallbacks_and_invalid_declarations() {
    let r = trace("card", "padding-bottom");
    let vars = &r["variables"];
    assert_eq!(vars[0]["cycle"], true);
    assert_eq!(vars[0]["branch"], "fallback");
    assert_eq!(vars[1]["name"], "--absent");
    assert_eq!(vars[1]["fallback"], "2em");
    assert_eq!(r["computed"], "48px");
    assert_eq!(trace("card", "--cycle-a")["reason"], "cycle");
    let invalid = trace("edge", "width");
    assert_eq!(invalid["status"], "invalidAtComputedValue");
    assert_eq!(invalid["winner"]["value"], "var(--wrong)");
    assert_eq!(invalid["defaulting"]["mode"], "initial");
    let inherited = trace("edge", "font-size");
    assert_eq!(inherited["defaulting"]["mode"], "inherit");
    assert_eq!(
        inherited["defaulting"]["parentCandidate"]["selector"],
        ":root"
    );
    assert_eq!(inherited["computed"], "16px");
    assert_eq!(trace("edge", "--blank")["status"], "declared");
}

#[test]
fn registration_and_physical_mapping_are_element_specific() {
    let var = trace("card", "--local");
    assert_eq!(var["status"], "registeredInitial");
    assert_eq!(var["registration"]["inherits"], false);
    assert_eq!(var["computed"], "7px");
    let left = trace("card", "margin-left");
    assert_eq!(left["source"]["name"], "margin-inline-start");
    assert_eq!(left["computed"], "7px");
    let rtl = trace("edge", "margin-left");
    assert_eq!(rtl["source"]["name"], "margin-inline-end");
    assert_eq!(rtl["computed"], "4px");
}
#[test]
fn shorthand_with_var_can_have_independent_winners() {
    let p = trace("edge", "padding");
    assert_eq!(p["status"], "shorthand");
    assert_eq!(p["longhands"].as_array().unwrap().len(), 4);
    assert_eq!(trace("edge", "padding-top")["source"]["name"], "padding");
    assert_eq!(trace("edge", "padding-top")["computed"], "12px");
    assert_eq!(
        trace("edge", "padding-left")["source"]["name"],
        "padding-left"
    );
}

#[test]
fn reverse_distinguishes_mentioned_from_active() {
    let cold = run("uses", "edge", "--cold");
    assert_eq!(cold["declarations"].as_array().unwrap().len(), 2);
    assert_eq!(cold["resolution"]["activeConsumers"], json!([]));
    let hot = run("uses", "edge", "--hot");
    assert_eq!(
        hot["resolution"]["activeConsumers"],
        json!(["outline-offset"])
    );
    assert_eq!(
        run("uses", "edge", "--pad")["resolution"]["activeConsumers"],
        json!(["padding-bottom", "padding-top"])
    );
}

#[test]
fn legacy_snapshot_does_not_invent_provenance() {
    let out = Command::new(env!("CARGO_BIN_EXE_diometra"))
        .args(["trace", "../examples/styles.json", "title", "font-size"])
        .output()
        .unwrap();
    let t: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(t["resolution"]["reason"], "missingCascadeContext");
    assert_eq!(t["resolvedOnTarget"]["font-size"], "24px");
}
