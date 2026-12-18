mod browser;
mod capture;
mod css;
mod maps;
mod mcp;
mod measurement;
mod snapshot;

use serde_json::{Value, json};
use snapshot::Snapshot;
use std::{env, fs, process::ExitCode};

const HELP: &str = "eupal skill\neupal measure SESSION [SCOPE]\neupal report FILE [INSTRUMENT [GROUP [OFFSET [LIMIT]]]]\neupal inspect SESSION SELECTOR FIELD [FIELD ...]\neupal screenshot SESSION [SELECTOR]\neupal capture SESSION KEY=CSS [KEY=CSS ...]\neupal show FILE KEY\neupal relate FILE A B\neupal live KEY=CSS [KEY=CSS ...]\neupal trace FILE KEY PROPERTY\neupal uses FILE KEY VARIABLE\neupal scan SESSION\neupal tokens GRAPH [PREFIX]\neupal impact GRAPH --token [OWNER]\neupal mcp [SESSION]\nMeasurement results are JSON. Use a dedicated agent-browser session for capture.";
type Error = (u8, String);

fn execute(args: &[String]) -> Result<Value, Error> {
    let bad = |msg: String| (2, msg);
    match args {
        [cmd, session, rest @ ..] if cmd == "measure" && rest.len() <= 1 => {
            browser::Browser::for_session(session)
                .and_then(|mut b| b.measure_scope(rest.first().map_or(":root", String::as_str)))
                .map_err(|e| (1, e))
        }
        [cmd, path, rest @ ..] if cmd == "report" && rest.len() <= 4 => {
            let raw = fs::read(path).map_err(|e| (1, e.to_string()))?;
            let measurement = measurement::Measurement::decode(
                serde_json::from_slice(&raw).map_err(|e| bad(e.to_string()))?,
            )
            .map_err(bad)?;
            let number = |i: usize| {
                rest.get(i)
                    .map(|v| {
                        v.parse::<usize>()
                            .map_err(|_| bad("expected nonnegative integer".into()))
                    })
                    .transpose()
            };
            measurement
                .query(measurement::Query {
                    instrument: rest.first().cloned(),
                    group: rest.get(1).filter(|s| *s != "-").cloned(),
                    offset: number(2)?,
                    limit: number(3)?,
                })
                .map_err(bad)
        }
        [cmd, session, selector, fields @ ..] if cmd == "inspect" && !fields.is_empty() => {
            browser::visual::validate_fields(fields).map_err(bad)?;
            browser::Browser::for_session(session)
                .and_then(|mut b| {
                    b.inspect(browser::visual::Target::Selector(selector.clone()), fields)
                })
                .map_err(|e| (1, e))
        }
        [cmd, session, rest @ ..] if cmd == "screenshot" && rest.len() <= 1 => {
            let mut opts = json!({"index":false});
            if let Some(s) = rest.first() {
                opts["selector"] = json!(s)
            }
            let shot = browser::Browser::for_session(session)
                .and_then(|mut b| b.screenshot(&opts))
                .map_err(|e| (1, e))?;
            let mut output = shot.meta;
            output["pngBase64"] = Value::String(shot.png);
            Ok(output)
        }
        [cmd, session] if cmd == "scan" => {
            let graph = browser::Browser::for_session(session)
                .and_then(|mut b| b.scan())
                .map_err(|e| (1, e))?;
            serde_json::to_value(graph).map_err(|e| (1, e.to_string()))
        }
        [cmd, path, rest @ ..] if cmd == "tokens" && rest.len() <= 1 => load_graph(path)?
            .catalog(rest.first().map_or("", String::as_str), 0, usize::MAX)
            .map_err(bad),
        [cmd, path, name, rest @ ..] if cmd == "impact" && rest.len() <= 1 => {
            let owner = rest
                .first()
                .map(|n| n.parse::<usize>())
                .transpose()
                .map_err(|_| bad("invalid definition element".into()))?;
            let graph = load_graph(path)?;
            graph.impact(name, owner, 0, usize::MAX).map_err(bad)
        }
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

fn load_graph(path: &str) -> Result<css::graph::Graph, Error> {
    serde_json::from_slice(&fs::read(path).map_err(|e| (1, e.to_string()))?)
        .map_err(|e| (2, e.to_string()))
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
    if args == ["skill"] {
        print!("{}", include_str!("../../skills/eupal/SKILL.md"));
        return ExitCode::SUCCESS;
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
