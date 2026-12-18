use serde_json::{Value, json};
use std::process::{Command, Output};

fn invoke(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_diometra"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .output()
        .unwrap()
}

fn run(args: &[&str]) -> Value {
    let output = invoke(args);
    assert!(output.status.success(), "{:?}", output.stderr);
    assert!(output.stderr.is_empty());
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn same_request_on_two_real_snapshots() {
    for (name, delta) in [("desktop", 3.5), ("mobile", 0.0)] {
        let path = format!("../examples/{name}.json");
        let args = ["relate", &path, "title", "subtitle"];
        let report = run(&args);
        assert_eq!(
            report["values"],
            json!({"gapYPx":12.0,"intersectionAreaPx2":0.0,"leftDeltaPx":delta,"topDeltaPx":44.0})
        );
        assert_eq!(report["schema"], "diometra.relation/1");
        assert_eq!(invoke(&args).stdout, invoke(&args).stdout);
    }
}

#[test]
fn absence_does_not_create_zero_distances() {
    for (key, reason) in [
        ("more", "noBox"),
        ("absent", "missing"),
        ("many", "ambiguous"),
    ] {
        let report = run(&["relate", "../examples/desktop.json", "title", key]);
        assert_eq!(report["status"], "unavailable");
        assert_eq!(report["reasons"]["b"], reason);
        assert!(report.get("values").is_none());
    }
}

#[test]
fn unknown_key_is_a_request_error() {
    let output = invoke(&["show", "../examples/desktop.json", "typo"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let e: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(e["schema"], "diometra.error/1");
}

#[test]
fn declaration_graph_survives_offline_replay() {
    let path = "../examples/styles.json";
    let t = run(&["trace", path, "title", "font-size"]);
    assert_eq!(t["resolvedOnTarget"]["font-size"], "24px");
    assert_eq!(t["resolvedOnTarget"]["--step"], "1.5rem");
    assert!(
        t["declarations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["text"] == "font-size:var(--heading, 2em);")
    );
    let r = run(&["uses", path, "title", "--step"]);
    let names: Vec<_> = r["declarations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["font-size", "--heading"]);
    let em = run(&["trace", path, "title", "padding-left"]);
    assert_eq!(em["declarations"][0]["value"], "1em");
    assert_eq!(em["resolvedOnTarget"]["padding-left"], "24px");
    assert_eq!(
        run(&["trace", "../examples/mobile.json", "title", "font-size"])["status"],
        "unavailable"
    );
}

#[test]
fn stdio_server_handles_multiple_requests_without_starting_a_browser() {
    use std::{io::Write, process::Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_diometra"))
        .arg("mcp")
        .env_remove("DIOMETRA_CDP")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    for req in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"trace","arguments":{"revision":1,"key":"missing","property":"gap"}}}),
        json!({"jsonrpc":"2.0","id":4,"method":"ping"}),
    ] {
        writeln!(pipe, "{req}").unwrap()
    }
    drop(pipe);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let replies: Vec<Value> = serde_json::Deserializer::from_slice(&output.stdout)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    assert_eq!(replies.len(), 4);
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "diometra");
    let tools = replies[1]["result"]["tools"].as_array().unwrap();
    for name in [
        "overview",
        "views",
        "crop",
        "wrap_trial",
        "focus",
        "tab_order",
        "attention",
        "measure",
        "report",
        "screenshot",
        "locate",
        "inspect",
        "diff",
        "read",
        "release",
        "trace",
        "scan",
        "tokens",
        "impact",
        "capture",
        "show",
        "relate",
        "review",
    ] {
        assert!(tools.iter().any(|t| t["name"] == name));
    }
    assert_eq!(replies[2]["result"]["isError"], true);
    assert_eq!(replies[3]["id"], 4);
}

const UI: &str = "../examples/instruments.json";

#[test]
fn instrument_replay_separates_boxes_edges_and_layers() {
    let v = run(&["report", UI]);
    assert_eq!(v["boxes"], 12);
    assert_eq!(v["borders"]["frames"], 2);
    assert_eq!(v["borders"]["single"], 1);
    assert_eq!(v["borders"]["edges"], 9);
    assert_eq!(v["borders"]["outlines"], 1);
    assert_eq!(v["elevation"]["recipes"], 1);
    assert_eq!(v["elevation"]["layers"], 2);
    let groups = run(&["report", UI, "borders"]);
    let line = groups["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["group"] == "line:2px solid rgb(255, 0, 0)")
        .unwrap();
    assert_eq!(line["elements"], 2);
    assert_eq!(line["occurrences"], 5);
    let shadow = run(&["report", UI, "elevation", "outer:ring"]);
    let layers = &shadow["items"][0]["facts"]["layers"];
    assert_eq!(layers[0]["spread"], 2.0);
    assert_eq!(layers[1]["inset"], true);
    assert_eq!(layers[1]["kind"], "hardOffset");
}

#[test]
fn slotted_control_has_distinct_surface_and_frame_ancestors() {
    let r = run(&["report", UI, "surfaces", "nestedFrameControl"]);
    let item = &r["items"][0];
    assert_eq!(item["selector"], "#action");
    assert_eq!(item["facts"]["enclosing"]["selector"], "#host >>> #surface");
    assert_eq!(item["facts"]["enclosingFrame"]["selector"], "#panel");
    assert_eq!(
        run(&["report", UI, "surfaces", "nestedFrameOther"])["observed"],
        false
    );
}

#[test]
fn only_compare_context_peers() {
    let r = run(&["report", UI, "stacking", "overlap", "1", "1"]);
    assert_eq!(r["total"], 2);
    assert_eq!(r["items"].as_array().unwrap().len(), 1);
    assert_eq!(r["items"][0]["selector"], "#b");
    assert_eq!(r["items"][0]["facts"]["overlapExamples"][0]["area"], 600.0);
    let nested = run(&["report", UI, "stacking", "z:9999"]);
    assert_eq!(
        nested["items"][0]["facts"]["parentContext"]["selector"],
        "#a"
    );
    assert_eq!(nested["items"][0]["facts"]["overlapCount"], 0);
    assert_eq!(
        run(&["report", UI, "stacking", "inactiveZ"])["items"][0]["selector"],
        "#line"
    );
    assert_eq!(
        run(&["report", UI, "stacking", "topLayer"])["items"][0]["selector"],
        "#pop"
    );
}

#[test]
fn reject_invalid_reports() {
    for args in [
        vec!["report", UI, "unknown"],
        vec!["report", UI, "borders", "-", "0", "0"],
        vec!["report", UI, "borders", "frame", "0", "101"],
        vec!["report", "../examples/desktop.json"],
    ] {
        assert_eq!(invoke(&args).status.code(), Some(2));
    }
}

const READING: &str = "../examples/reading.json";

#[test]
fn section_labels_and_columns_constrain_gaps() {
    let sections = run(&["report", READING, "rhythm", "sectionPair"]);
    assert_eq!(sections["total"], 3);
    let groups = &sections["items"];
    assert_eq!(groups[0]["facts"]["boxGap"], 0.);
    assert_eq!(groups[0]["facts"]["beforeGroup"], 8.);
    assert_eq!(groups[1]["facts"]["separatorSignal"], true);
    assert!(groups[2]["facts"]["beforeGroup"].is_null());
    let headings = run(&["report", READING, "rhythm", "labelledBy"]);
    let h = &headings["items"][0];
    assert_eq!(h["facts"]["section"]["selector"], "#two");
    assert_eq!(h["facts"]["previous"]["selector"], "#one");
    assert_eq!(h["facts"]["headingToBody"], 18.);
    assert!(h.get("attention").is_none());
    let hints = run(&["attention", READING, "rhythm"]);
    assert_eq!(hints["total"], 1);
    assert_eq!(hints["items"][0]["reason"], "group-gap-inversion");
}
#[test]
fn explicit_breaks_are_recorded_and_attention_is_opt_in() {
    let headings = run(&["report", READING, "wrapping", "lines:4"]);
    assert_eq!(headings["total"], 2);
    assert_eq!(headings["items"][0]["facts"]["fragments"], 5);
    assert_eq!(headings["items"][1]["facts"]["hardBreak"], true);
    let hints = run(&["attention", READING, "wrapping"]);
    assert_eq!(hints["total"], 1);
    assert_eq!(hints["items"][0]["evidence"]["selector"], "#title");
    assert_eq!(invoke(&["attention", UI]).status.code(), Some(2));
    assert_eq!(invoke(&["report", UI, "focus"]).status.code(), Some(2));
    assert_eq!(
        invoke(&["attention", READING, "typo"]).status.code(),
        Some(2)
    );
}
#[test]
fn focus_evidence_survives_without_chrome() {
    let focus = run(&["report", READING, "focus", "active"]);
    assert_eq!(focus["items"][0]["facts"]["inViewportSamples"], 5);
    assert_eq!(focus["items"][0]["facts"]["selfHits"], 0);
    assert_eq!(
        run(&["attention", READING, "focus"])["items"][0]["reason"],
        "focus-hit-mismatch"
    );
}

#[test]
fn scoped_hierarchy_replays_without_a_browser() {
    let path = "../examples/hierarchy.json";
    let items = run(&["report", path, "hierarchy", "outline"]);
    assert_eq!(items["items"][0]["level"], 2);
    assert_eq!(items["items"][1]["level"], 3);
    assert_eq!(items["items"][2]["role"], "paragraph");
    let pair = run(&["report", path, "hierarchy", "pairs", "1", "1"]);
    assert_eq!(pair["total"], 2);
    assert_eq!(pair["items"][0]["facts"]["peer"]["selector"], "#profile");
    let review = run(&["attention", path, "hierarchy"]);
    assert_eq!(review["items"][0]["reason"], "peer-heading-levels");
    assert_eq!(review["items"][1]["reason"], "peer-heading-roles");
    assert!(!invoke(&["report", READING, "hierarchy"]).status.success());
    assert!(
        !invoke(&["attention", READING, "hierarchy"])
            .status
            .success()
    );
}

#[test]
fn spacing_distinguishes_a_missing_capture_from_an_empty_group() {
    let path = "../examples/targets.json";
    let args = ["report", path, "targets", "intersection", "1", "1"];
    let result = run(&args);
    assert_eq!(result["coverage"]["small"], 6);
    assert_eq!(result["coverage"]["unsampled"], 1);
    assert_eq!(result["total"], 2);
    assert_eq!(
        result["items"][0]["facts"]["examples"][0]["circleClearance"],
        -4.
    );
    assert_eq!(run(&["attention", path, "targets"])["total"], 2);
    assert_eq!(run(&args), result);
    assert_eq!(
        run(&["report", path, "targets", "absent"])["observed"],
        false
    );
    assert!(
        !invoke(&["report", "../examples/reading.json", "targets"])
            .status
            .success()
    );
}
