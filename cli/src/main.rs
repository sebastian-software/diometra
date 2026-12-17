mod browser;
mod capture;
mod css;
mod mcp;
mod snapshot;

use serde_json::{Value, json};
use snapshot::Snapshot;
use std::{env, fs, process::ExitCode};

const HELP: &str = "eupal capture SESSION KEY=CSS [KEY=CSS ...]\neupal show FILE KEY\neupal relate FILE A B\neupal live KEY=CSS [KEY=CSS ...]\neupal trace FILE KEY PROPERTY\neupal uses FILE KEY VARIABLE\neupal mcp [SESSION]\nAll results are JSON. Use a dedicated agent-browser session for capture.";
type Error = (u8, String);

fn execute(args: &[String]) -> Result<Value, Error> {
    let bad = |msg: String| (2, msg);
    match args {
        [cmd, inputs @ ..] if cmd == "live" && !inputs.is_empty() => {
            let selectors = capture::parse(inputs).map_err(bad)?;
            let s = browser::Browser::attach()
                .and_then(|mut b| b.capture(&selectors))
                .map_err(|e| (1, e))?;
            serde_json::to_value(s).map_err(|e| (1, e.to_string()))
        }
        [cmd, path, key, name] if cmd == "trace" || cmd == "uses" => Ok(load(path)?
            .node(key)
            .map_err(bad)?
            .trace(name, cmd == "uses")),
        [cmd, session, inputs @ ..] if cmd == "capture" && !inputs.is_empty() => {
            let selectors = capture::parse(inputs).map_err(bad)?;
            let s = browser::Browser::for_session(session)
                .and_then(|mut b| b.capture(&selectors))
                .map_err(|e| (1, e))?;
            serde_json::to_value(s).map_err(|e| (1, e.to_string()))
        }
        [cmd, path, key] if cmd == "show" => {
            let s = load(path)?;
            let node = s.node(key).map_err(bad)?;
            Ok(json!({"schema":"eupal.node/1","space":s.space,"node":node}))
        }
        [cmd, path, a, b] if cmd == "relate" => {
            let s = load(path)?;
            s.report(a, b).map_err(bad)
        }
        _ => Err(bad(HELP.to_string())),
    }
}

fn load(path: &str) -> Result<Snapshot, Error> {
    let data = fs::read(path).map_err(|e| (1, e.to_string()))?;
    snapshot::decode(&data).map_err(|e| (2, e))
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.first().is_some_and(|s| s == "mcp") && args.len() <= 2 {
        return mcp::run(args.get(1).cloned());
    }
    if args == ["--help"] {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    match execute(&args) {
        Ok(v) => {
            println!("{v}");
            ExitCode::SUCCESS
        }
        Err((code, message)) => {
            eprintln!(
                "{}",
                json!({"schema":"eupal.error/1","message":message,"code":code})
            );
            ExitCode::from(code)
        }
    }
}
