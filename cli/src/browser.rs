//! A single attached tab. No navigation or process management.
use crate::{
    css,
    snapshot::{self, Snapshot},
};
use serde_json::{Value, json};
use std::{
    env,
    net::{SocketAddr, TcpStream},
    time::Duration,
};
use tungstenite::{Message, WebSocket, client, http::Uri};

pub struct Browser {
    socket: WebSocket<TcpStream>,
    id: u64,
    session: Option<String>,
    sheets: std::collections::BTreeMap<String, String>,
}
type Answer = Result<Value, String>;

impl Browser {
    pub fn for_session(name: &str) -> Result<Self, String> {
        let (url, target) = crate::capture::endpoint(name)?;
        Self::open(url, Some(target))
    }
    pub fn attach() -> Result<Self, String> {
        let url =
            env::var("EUPAL_CDP").map_err(|_| "set EUPAL_CDP to a loopback WebSocket endpoint")?;
        Self::open(url, env::var("EUPAL_TARGET").ok())
    }
    fn open(url: String, wanted: Option<String>) -> Result<Self, String> {
        let uri: Uri = url.parse().map_err(|_| "invalid CDP URI")?;
        let addr: SocketAddr = uri
            .authority()
            .ok_or("missing endpoint")?
            .as_str()
            .parse()
            .map_err(|_| "use a numeric loopback address and port")?;
        if uri.scheme_str() != Some("ws") || !addr.ip().is_loopback() {
            return Err("only loopback ws endpoints are supported".into());
        }
        let timeout = Duration::from_secs(8);
        let stream =
            TcpStream::connect_timeout(&addr, timeout).map_err(|_| "CDP connection failed")?;
        stream
            .set_read_timeout(Some(timeout))
            .and_then(|_| stream.set_write_timeout(Some(timeout)))
            .and_then(|_| stream.set_nodelay(true))
            .map_err(|e| e.to_string())?;
        let (socket, _) = client(url.as_str(), stream).map_err(|_| "CDP handshake failed")?;
        let mut b = Self {
            socket,
            id: 0,
            session: None,
            sheets: Default::default(),
        };
        if !uri.path().starts_with("/devtools/page/") {
            let list = b.call("Target.getTargets", json!({}))?;

            let ids: Vec<_> = list["targetInfos"]
                .as_array()
                .ok_or("no targets")?
                .iter()
                .filter(|t| t["type"] == "page")
                .filter_map(|t| t["targetId"].as_str())
                .filter(|id| wanted.as_deref().is_none_or(|v| v == *id))
                .collect();
            let [id] = ids.as_slice() else {
                return Err("select exactly one page with EUPAL_TARGET".into());
            };
            let session = b.call(
                "Target.attachToTarget",
                json!({"targetId":id,"flatten":true}),
            )?;
            b.session = Some(
                session["sessionId"]
                    .as_str()
                    .ok_or("missing session id")?
                    .into(),
            );
        }
        b.call("DOM.enable", json!({}))?;
        b.call("CSS.enable", json!({}))?;
        Ok(b)
    }
    fn call(&mut self, method: &str, params: Value) -> Answer {
        self.id += 1;
        let mut msg = json!({"id":self.id,"method":method,"params":params});
        if let Some(s) = &self.session {
            msg["sessionId"] = json!(s);
        }
        self.socket
            .send(Message::text(msg.to_string()))
            .map_err(|_| "CDP write failed")?;
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            let frame = self
                .socket
                .read()
                .map_err(|_| "CDP disconnected or timed out")?;
            if !frame.is_text() {
                continue;
            }
            let mut answer: Value =
                serde_json::from_slice(&frame.into_data()).map_err(|_| "invalid CDP frame")?;
            if answer["method"] == "CSS.styleSheetAdded" {
                let h = &answer["params"]["header"];
                if let (Some(id), Some(url)) = (h["styleSheetId"].as_str(), h["sourceURL"].as_str())
                    && (url.starts_with("https://") || url.starts_with("http://"))
                    && let Some(path) = url
                        .split(['?', '#'])
                        .next()
                        .and_then(|u| u.split_once("://"))
                        .and_then(|(_, host)| host.split_once('/'))
                        .map(|(_, path)| path)
                {
                    self.sheets.insert(id.to_string(), format!("/{path}"));
                }
            } else if answer["method"] == "CSS.styleSheetRemoved"
                && let Some(id) = answer["params"]["styleSheetId"].as_str()
            {
                self.sheets.remove(id);
            }
            if answer["id"] != self.id {
                continue;
            }
            if answer.get("error").is_some() {
                return Err(format!("CDP failed at {method}"));
            }
            return Ok(answer["result"].take());
        }
        Err("CDP request expired".into())
    }
    fn eval(&mut self, js: &str) -> Answer {
        let mut r = self.call(
            "Runtime.evaluate",
            json!({"expression":js,"returnByValue":true,"timeout":4000}),
        )?;
        if r.get("exceptionDetails").is_some() {
            return Err("probe failed in page".into());
        }
        Ok(r["result"]["value"].take())
    }
    pub fn review(&mut self, action: &str) -> Answer {
        if !matches!(action, "start" | "list" | "stop") {
            return Err("unknown review action".into());
        }
        self.eval(&format!(
            "{}('{}')",
            include_str!("review.js").trim(),
            action
        ))
    }

    pub fn capture(&mut self, selectors: &[(&str, &str)]) -> Result<Snapshot, String> {
        let doc = self.call("DOM.getDocument", json!({"depth":0}))?;
        let root = &doc["root"]["nodeId"];
        let args = serde_json::to_string(selectors).map_err(|e| e.to_string())?;
        let mut data = self.eval(&format!("{}({args})", include_str!("probe.js").trim()))?;
        data["source"] = json!("cdp/1");
        let mut snap = snapshot::decode(&serde_json::to_vec(&data).map_err(|e| e.to_string())?)?;
        if !snap
            .nodes
            .iter()
            .map(|n| n.key.as_str())
            .eq(selectors.iter().map(|p| p.0))
        {
            return Err("unexpected element keys".into());
        }
        for (node, (_, sel)) in snap.nodes.iter_mut().zip(selectors) {
            if !node.matched() {
                continue;
            }
            let id =
                self.call("DOM.querySelector", json!({"nodeId":root,"selector":sel}))?["nodeId"]
                    .clone();
            if id == 0 {
                return Err("page changed while collecting CSS".into());
            }
            let matched = self.call("CSS.getMatchedStylesForNode", json!({"nodeId":id}))?;
            let mut evidence = css::collect(&matched);
            for d in &mut evidence.declarations {
                d.stylesheet_path = d.sheet.as_ref().and_then(|id| self.sheets.get(id)).cloned();
            }
            let names = serde_json::to_string(&evidence.names()).map_err(|e| e.to_string())?;
            let selector = serde_json::to_string(sel).map_err(|e| e.to_string())?;
            let mut vars = vec![
                std::collections::BTreeSet::new();
                1 + matched["inherited"].as_array().map_or(0, Vec::len)
            ];
            for d in &evidence.declarations {
                vars[d.ancestor].extend(d.variables.iter().map(String::as_str));
                if d.name.starts_with("--") {
                    vars[d.ancestor].insert(d.name.as_str());
                }
            }
            vars[0].extend(evidence.names().into_iter().filter(|n| n.starts_with("--")));
            let vars = serde_json::to_string(&vars).map_err(|e| e.to_string())?;
            let mut captured = self.eval(&format!(
                "{}({selector},{names},{vars})",
                include_str!("css/context.js").trim()
            ))?;
            evidence.resolved = serde_json::from_value(captured["resolved"].take())
                .map_err(|_| "invalid resolved values")?;
            evidence.scopes = serde_json::from_value(captured["scopes"].take())
                .map_err(|_| "invalid ancestor context")?;
            let expansion: std::collections::BTreeMap<String, Vec<String>> =
                serde_json::from_value(captured["expansion"].take())
                    .map_err(|_| "invalid shorthand expansion")?;
            for d in &mut evidence.declarations {
                if d.longhands.is_empty()
                    && let Some(parts) = expansion.get(&d.name)
                {
                    d.longhands = parts.clone()
                }
            }
            let checks = evidence.syntax_checks();
            if !checks.is_empty() {
                let batch = serde_json::to_string(&checks).map_err(|e| e.to_string())?;
                let valid = self.eval(&format!("{batch}.map(([,p,v])=>CSS.supports(p,v))"))?;
                let valid: Vec<bool> =
                    serde_json::from_value(valid).map_err(|_| "invalid CSS syntax response")?;
                let indices: Vec<_> = checks.into_iter().map(|(i, _, _)| i).collect();
                if valid.len() != indices.len() {
                    return Err("missing CSS syntax responses".into());
                }
                for (i, v) in indices.into_iter().zip(valid) {
                    evidence.declarations[i].syntax_valid = Some(v)
                }
            }
            let check = self.call("DOM.querySelector", json!({"nodeId":root,"selector":sel}))?;
            if check["nodeId"] != id {
                return Err("element changed during capture".into());
            }
            node.css = Some(evidence);
        }
        Ok(snap)
    }
}
