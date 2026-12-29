mod browser;
mod capture;
mod css;
mod diff;
mod legacy;
mod maps;
mod mcp;
use diometra_measurement as measurement;
mod snapshot;

use serde_json::{Value, json};
use snapshot::Snapshot;
use std::{env, fs, process::ExitCode};

const HELP: &str = "diometra --version\ndiometra skill [contract|investigate]\ndiometra contract SESSION|- PLAN.json\ndiometra contract-diff BASE.json HEAD.json [FIELD ...]\ndiometra contract-read SNAPSHOT.json QUERY_JSON\ndiometra inspector SESSION [close]\ndiometra views SESSION WIDTHxHEIGHT ... [--full-page] [--dpr=N] [--hierarchy] [--targets] [--scope=CSS]\ndiometra attention FILE [rhythm|wrapping|focus|hierarchy|targets ...]\ndiometra tab-order SESSION STEPS [--until-main] [--capture-on-effect] [--follow-replacement] [--from-start] [--reverse] [--annotate] [--attention]\ndiometra focus SESSION [KEY] [--attention]\ndiometra wrap-trial SESSION SELECTOR [--attention]\ndiometra measure SESSION [SCOPE] [--hierarchy] [--targets]\ndiometra report FILE [INSTRUMENT [GROUP [OFFSET [LIMIT]]]]\ndiometra inspect SESSION SELECTOR FIELD [FIELD ...]\ndiometra screenshot SESSION [SELECTOR]\ndiometra capture SESSION KEY=CSS [KEY=CSS ...]\ndiometra show FILE KEY\ndiometra relate FILE A B\ndiometra live KEY=CSS [KEY=CSS ...]\ndiometra trace FILE KEY PROPERTY\ndiometra uses FILE KEY VARIABLE\ndiometra scan SESSION\ndiometra tokens GRAPH [PREFIX]\ndiometra impact GRAPH --token [OWNER]\ndiometra mcp [SESSION]\ndiometra mcp --review[=responsive|keyboard|responsive-keyboard|interactive] [SESSION]\ndiometra mcp --snapshot FILE\nMeasurement results are JSON. Use a dedicated agent-browser session for capture.";
type Error = (u8, String);

fn execute(args: &[String]) -> Result<Value, Error> {
    let bad = |msg: String| (2, msg);
    let load_contract = |path: &str| {
        serde_json::from_slice::<browser::contract::Contract>(
            &fs::read(path).map_err(|e| (1, e.to_string()))?,
        )
        .map_err(|e| bad(e.to_string()))
    };
    match args {
        [cmd, session, path] if cmd == "contract" => {
            let plan = browser::contract::Plan::parse(
                serde_json::from_slice(&fs::read(path).map_err(|e| (1, e.to_string()))?)
                    .map_err(|e| bad(e.to_string()))?,
            )
            .map_err(bad)?;
            let browser = if session == "-" {
                browser::Browser::attach()
            } else {
                browser::Browser::for_session(session)
            };
            browser
                .and_then(|mut b| b.contract(plan))
                .map(|c| json!(c))
                .map_err(|e| (1, e))
        }
        [cmd, base, head, fields @ ..] if cmd == "contract-diff" => {
            let (a, b) = (load_contract(base)?, load_contract(head)?);
            if fields.is_empty() {
                browser::contract::compare(&a, &b).map_err(bad)
            } else {
                browser::contract::compare_fields(&a, &b, Some(fields)).map_err(bad)
            }
        }
        [cmd, file, query] if cmd == "contract-read" => load_contract(file)?
            .read_fields(serde_json::from_str(query).map_err(|e| bad(e.to_string()))?)
            .map_err(bad),
        [cmd, session, rest @ ..]
            if cmd == "inspector" && (rest.is_empty() || rest == ["close"]) =>
        {
            browser::Browser::for_session(session)
                .and_then(|mut b| b.inspector(!rest.is_empty()))
                .map_err(|e| (1, e))
        }
        [cmd, session, args @ ..] if cmd == "views" => {
            let mut opts = browser::views::Views {
                sizes: vec![],
                freeze_css: vec![],
                scope: None,
                dpr: None,
                hierarchy: false,
                targets: false,
                full_page: false,
            };
            for a in args {
                if a == "--hierarchy" {
                    opts.hierarchy = true
                } else if a == "--targets" {
                    opts.targets = true
                } else if let Some(scope) = a.strip_prefix("--scope=") {
                    opts.scope = Some(scope.into())
                } else if a == "--full-page" {
                    opts.full_page = true
                } else if let Some(d) = a.strip_prefix("--dpr=") {
                    opts.dpr = Some(d.parse().map_err(|_| bad("invalid DPR".into()))?)
                } else {
                    let (w, h) = a
                        .split_once('x')
                        .ok_or_else(|| bad("expected WIDTHxHEIGHT".into()))?;
                    opts.sizes.push([
                        w.parse().map_err(|_| bad("invalid width".into()))?,
                        h.parse().map_err(|_| bad("invalid height".into()))?,
                    ]);
                }
            }
            opts.validate().map_err(bad)?;
            let pairs = browser::Browser::for_session(session)
                .and_then(|mut b| b.views(&opts))
                .map_err(|e| (1, e))?;
            let views = pairs
                .into_iter()
                .map(|(shot, measurement)| json!({"shot":shot.export(),"measurement":measurement}))
                .collect::<Vec<_>>();
            Ok(json!({"schema":"diometra.views/1","views":views}))
        }
        [cmd, session, n, flags @ ..] if cmd == "tab-order" => {
            let mut opts = browser::tab_order::Options {
                steps: n.parse().map_err(|_| bad("steps must be 1..64".into()))?,
                ..Default::default()
            };
            for flag in flags {
                match flag.as_str() {
                    "--until-main" => opts.until_main = true,
                    "--capture-on-effect" => opts.capture_on_effect = true,
                    "--from-start" => opts.start = Some(browser::tab_order::Start::Document),
                    "--follow-replacement" => opts.follow_replacement = true,
                    "--reverse" => opts.reverse = true,
                    "--annotate" => opts.annotate = true,
                    "--attention" => opts.attention = true,
                    _ => return Err(bad(HELP.into())),
                }
            }
            opts.capacity().map_err(bad)?;
            let (mut data, shots) = browser::Browser::for_session(session)
                .and_then(|mut b| b.tab_order(&opts))
                .map_err(|e| (1, e))?;
            data["images"] = Value::Array(
                shots
                    .into_iter()
                    .map(browser::visual::Shot::export)
                    .collect(),
            );
            Ok(data)
        }
        [cmd, session, rest @ ..] if cmd == "focus" || cmd == "wrap-trial" => {
            let hints = rest.last().is_some_and(|s| s == "--attention");
            let args = &rest[..rest.len() - usize::from(hints)];
            if args.len() > 1 || (cmd == "wrap-trial" && args.is_empty()) {
                return Err(bad(HELP.into()));
            }
            let mut browser = browser::Browser::for_session(session).map_err(|e| (1, e))?;
            if cmd == "wrap-trial" {
                return browser.wrap_trial(&args[0], hints).map_err(|e| (1, e));
            }
            let (shots, mut meta) = browser
                .focus_step(args.first().map(String::as_str), hints)
                .map_err(|e| (1, e))?;
            meta["shots"] = Value::Array(
                shots
                    .into_iter()
                    .map(browser::visual::Shot::export)
                    .collect(),
            );
            Ok(meta)
        }
        [cmd, path, topics @ ..] if cmd == "attention" => {
            replay_measurements(path, |m| m.attention(topics, 25))
        }
        [cmd, session, rest @ ..] if cmd == "measure" => {
            let mut scope = None;
            let mut hierarchy = false;
            let mut targets = false;
            for a in rest {
                if a == "--hierarchy" {
                    hierarchy = true
                } else if a == "--targets" {
                    targets = true
                } else if a.starts_with("--") || scope.replace(a.as_str()).is_some() {
                    return Err(bad(HELP.into()));
                }
            }
            browser::Browser::for_session(session)
                .and_then(|mut b| b.measure_with(scope.unwrap_or(":root"), hierarchy, targets))
                .map_err(|e| (1, e))
        }
        [cmd, path, rest @ ..] if cmd == "report" && rest.len() <= 4 => {
            let number = |i: usize| {
                rest.get(i)
                    .map(|v| {
                        v.parse::<usize>()
                            .map_err(|_| bad("expected nonnegative integer".into()))
                    })
                    .transpose()
            };
            let offset = number(2)?;
            let limit = number(3)?;
            replay_measurements(path, |m| {
                m.query(measurement::Query {
                    row: None,
                    instrument: rest.first().cloned(),
                    group: rest.get(1).filter(|s| *s != "-").cloned(),
                    offset,
                    limit,
                })
            })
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
            Ok(shot.export())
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
            Ok(json!({"schema":"diometra.node/1","space":s.space,"node":node}))
        }
        [cmd, path, a, b] if cmd == "relate" => {
            let s = load(path)?;
            s.report(a, b).map_err(bad)
        }
        _ => Err(bad(HELP.to_string())),
    }
}

fn replay_measurements(
    path: &str,
    query: impl Fn(&measurement::Measurement) -> Result<Value, String>,
) -> Result<Value, Error> {
    let data = fs::read(path).map_err(|e| (1, e.to_string()))?;
    let mut v: Value = serde_json::from_slice(&data).map_err(|e| (2, e.to_string()))?;
    let run = |value| {
        legacy::read_measurement(value)
            .and_then(|m| query(&m))
            .map_err(|e| (2, e))
    };
    if legacy::is_views(&v["schema"]) {
        let mut results = vec![];
        for pair in v["views"]
            .as_array_mut()
            .filter(|v| !v.is_empty())
            .ok_or((2, "missing views".into()))?
        {
            let measurement = pair["measurement"].take();
            let viewport = measurement["viewport"].clone();
            results.push(json!({"viewport":viewport,"result":run(measurement)?}))
        }
        return Ok(json!({"views":results}));
    }
    run(v)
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
    if args.first().is_some_and(|s| s == "mcp") {
        match &args[1..] {
            [flag, file] if flag == "--snapshot" => {
                return mcp::run(None, Some(file.into()), None);
            }
            [] => return mcp::run(None, None, None),
            [flag, rest @ ..] if flag.starts_with("--review") => {
                let Some(mode) = mcp::Review::from_flag(flag) else {
                    return ExitCode::from(2);
                };
                let session = match rest {
                    [] => None,
                    [name] if !name.starts_with("--") => Some(name.clone()),
                    _ => return ExitCode::from(2),
                };
                return mcp::run(session, None, Some(mode));
            }
            [session] if !session.starts_with("--") => {
                return mcp::run(Some(session.clone()), None, None);
            }
            _ => {}
        }
    }
    if args == ["--version"] {
        println!("diometra {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args == ["skill", "investigate"] {
        print!(
            "{}",
            include_str!("../../skills/diometra/references/investigate.md")
        );
        return ExitCode::SUCCESS;
    }
    if args == ["skill", "contract"] {
        print!(
            "{}",
            include_str!("../../skills/diometra/references/contract.md")
        );
        return ExitCode::SUCCESS;
    }
    if args == ["skill"] {
        print!("{}", include_str!("../../skills/diometra/SKILL.md"));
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
                json!({"schema":"diometra.error/1","message":message,"code":code})
            );
            ExitCode::from(code)
        }
    }
}
