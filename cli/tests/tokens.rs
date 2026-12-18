use serde_json::{Value, json};
use std::process::Command;

fn run(command: &str, args: &[&str]) -> Value {
    let file = if command == "trace" {
        "../examples/tokens-snapshot.json"
    } else {
        "../examples/tokens.json"
    };
    let out = Command::new(env!("CARGO_BIN_EXE_diometra"))
        .args([command, file])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{:?}", out.stderr);
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn definitions_do_not_merge_same_named_tokens() {
    let all = run("impact", &["--space"]);
    assert_eq!(all["activeElements"], 3);
    assert_eq!(all["totalEdges"], 5);
    assert_eq!(all["totalDefinitions"], 2);
    let global = run("impact", &["--space", "0"]);
    assert_eq!(global["totalEdges"], 4);
    let local = run("impact", &["--space", "10"]);
    assert_eq!(local["activeElements"], 1);
    let edge = &local["edges"][0];
    assert_eq!(edge["use"]["property"], "margin-left");
    assert_eq!(edge["use"]["computed"], "48px");
    assert_eq!(
        edge["selector"].as_str().unwrap().matches(" >>> ").count(),
        2
    );
    assert_eq!(
        run("trace", &["nested", "margin-right"])["resolution"]["computed"],
        "24px"
    );
}
#[test]
fn catalog_distinguishes_selected_fallbacks_and_ignored_mentions() {
    let c = run("tokens", &["--s"]);
    assert_eq!(c["total"], 2);
    assert_eq!(c["summary"]["openRoots"], 3);
    assert_eq!(c["summary"]["slotted"], 1);
    let f = run("impact", &["--size"]);
    assert_eq!(f["activeElements"], 0);
    assert_eq!(f["fallbackElements"], 1);
    assert_eq!(f["edges"][0]["use"]["fallback"], "var(--alias,var(--cold))");
    assert_eq!(run("impact", &["--cold"])["totalEdges"], 0);
}
#[test]
fn slot_host_and_original_source() {
    let t = run("trace", &["label", "padding-top"]);
    let r = &t["resolution"];
    assert_eq!(r["computed"], "24px");
    let v = &r["variables"];
    assert_eq!(v[0]["source"]["selector"], "slot");
    assert_eq!(v[1]["source"]["selector"], ":host");
    assert_eq!(
        v[3]["source"]["original"],
        json!({"status":"exact","path":"theme.scss","line":1,"column":2,"generatedColumn":2})
    );
    assert_eq!(
        run("impact", &["--space"])["definitions"]["0"]["declaration"]["original"],
        v[3]["source"]["original"]
    );
    for file in [
        include_str!("../../examples/tokens.json"),
        include_str!("../../examples/tokens-snapshot.json"),
    ] {
        assert!(
            !file.contains("PRIVATE_SOURCE_SENTINEL") && !file.contains("data:application/json")
        );
    }
}
#[test]
fn outer_part_beats_inner_inline_style() {
    let r = run("trace", &["editor", "width"]);
    assert_eq!(
        r["resolution"]["source"]["selector"],
        "x-editor::part(control)"
    );
    assert_eq!(r["resolution"]["computed"], "48px");
    assert!(r["resolution"]["source"]["rule"]["tree"].is_number());
}
