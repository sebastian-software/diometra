use serde_json::{Value, json};
use std::process::{Command, Output};

fn invoke(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_eupal"))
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
        assert_eq!(report["schema"], "eupal.relation/1");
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
    assert_eq!(e["schema"], "eupal.error/1");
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
    let mut child = Command::new(env!("CARGO_BIN_EXE_eupal"))
        .arg("mcp")
        .env_remove("EUPAL_CDP")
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
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "eupal");
    let tools = replies[1]["result"]["tools"].as_array().unwrap();
    for name in [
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
