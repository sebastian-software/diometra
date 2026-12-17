use serde_json::Value;
use std::process::Command;

pub fn parse(inputs: &[String]) -> Result<Vec<(&str, &str)>, String> {
    let mut out = Vec::new();
    for pair in inputs {
        let (key, selector) = pair.split_once('=').ok_or("expected KEY=CSS")?;
        if key.is_empty() || selector.is_empty() || out.iter().any(|(k, _)| *k == key) {
            return Err("use distinct keys and nonempty selectors".into());
        }
        out.push((key, selector));
    }
    Ok(out)
}

/// Bootstrap once from a named session, then speak directly to the chosen CDP tab.
pub fn endpoint(session: &str) -> Result<(String, String), String> {
    if session.is_empty()
        || session.starts_with('-')
        || !session
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    {
        return Err("invalid session name".into());
    }
    let query = |args: &[&str]| -> Result<String, String> {
        let out = Command::new("agent-browser")
            .args(["--session", session])
            .args(args)
            .output()
            .map_err(|e| format!("agent-browser: {e}"))?;
        if !out.status.success() {
            return Err("check running agent-browser session".into());
        }
        String::from_utf8(out.stdout).map_err(|_| "invalid session metadata".into())
    };
    let url = query(&["get", "cdp-url"])?;
    let tabs: Value = serde_json::from_str(&query(&["tab", "list", "--json"])?)
        .map_err(|_| "expected tab list")?;
    let ids: Vec<_> = tabs["data"]["tabs"]
        .as_array()
        .ok_or("no tabs")?
        .iter()
        .filter(|t| t["active"] == true && t["type"] == "page")
        .filter_map(|t| t["targetId"].as_str())
        .collect();
    let [id] = ids.as_slice() else {
        return Err("expected exactly one active tab".into());
    };
    Ok((url.trim().to_owned(), id.to_string()))
}
