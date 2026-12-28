//! A single attached tab. No navigation or process management.
mod clearance;
pub mod contract;
mod discovery;
mod document;
mod exercise;
mod families;
mod hierarchy;
mod interaction;
mod isolation;
mod labels;
pub mod overview;
mod page;
mod sources;
pub mod tab_order;
pub mod views;
pub mod visual;
mod visual_crop;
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
    in_views: bool,
    node_registry: Option<(u64, String)>,
    socket: WebSocket<TcpStream>,
    id: u64,
    pending: std::collections::BTreeMap<u64, Value>,
    session: Option<String>,
    sheets: std::collections::BTreeMap<String, crate::maps::Sheet>,
}
type Answer = Result<Value, String>;

impl Browser {
    pub fn for_session(name: &str) -> Result<Self, String> {
        let (url, target) = crate::capture::endpoint(name)?;
        Self::open(url, Some(target))
    }
    pub fn attach() -> Result<Self, String> {
        let url = env::var("DIOMETRA_CDP")
            .map_err(|_| "set DIOMETRA_CDP to a loopback WebSocket endpoint")?;
        Self::open(url, env::var("DIOMETRA_TARGET").ok())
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
            in_views: false,
            node_registry: None,
            id: 0,
            pending: Default::default(),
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
                return Err("select exactly one page with DIOMETRA_TARGET".into());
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
        let id = self.send(method, params)?;
        self.receive(method, id)
    }
    fn send(&mut self, method: &str, params: Value) -> Result<u64, String> {
        self.id += 1;
        let mut msg = json!({"id":self.id,"method":method,"params":params});
        if let Some(s) = &self.session {
            msg["sessionId"] = json!(s);
        }
        self.socket
            .send(Message::text(msg.to_string()))
            .map_err(|_| "CDP write failed")?;
        Ok(self.id)
    }
    fn receive(&mut self, method: &str, id: u64) -> Answer {
        if let Some(reply) = self.pending.remove(&id) {
            return Self::result(method, reply);
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while std::time::Instant::now() < deadline {
            let frame = self
                .socket
                .read()
                .map_err(|_| "CDP disconnected or timed out")?;
            if !frame.is_text() {
                continue;
            }
            let answer: Value =
                serde_json::from_slice(&frame.into_data()).map_err(|_| "invalid CDP frame")?;
            if answer["method"] == "CSS.styleSheetAdded" {
                let h = &answer["params"]["header"];
                if let Some(id) = h["styleSheetId"].as_str() {
                    self.sheets
                        .insert(id.to_string(), crate::maps::Sheet::new(h));
                }
            } else if answer["method"] == "CSS.styleSheetRemoved"
                && let Some(id) = answer["params"]["styleSheetId"].as_str()
            {
                self.sheets.remove(id);
            }
            if answer["id"] == id {
                return Self::result(method, answer);
            }
            if let Some(other) = answer["id"].as_u64()
                && other > id
                && other <= self.id
            {
                self.pending.insert(other, answer);
            }
        }
        Err("CDP request expired".into())
    }
    fn result(method: &str, mut answer: Value) -> Answer {
        if answer.get("error").is_some() {
            return Err(format!("CDP failed at {method}"));
        }
        Ok(answer["result"].take())
    }
    fn eval(&mut self, js: &str) -> Answer {
        let mut r = self.call(
            "Runtime.evaluate",
            json!({"expression":js,"returnByValue":true,"timeout":5000,"awaitPromise":true}),
        )?;
        if r.get("exceptionDetails").is_some() {
            return Err("probe failed in page".into());
        }
        Ok(r["result"]["value"].take())
    }
    pub fn inspector(&mut self, close: bool) -> Answer {
        let bundle = include_str!(concat!(env!("OUT_DIR"), "/inspector.js"));
        if bundle.is_empty() {
            return Err(
                "build with tools/build_inspector.py and DIOMETRA_EMBED_INSPECTOR=1".into(),
            );
        }
        if close {
            return self.eval(r#"(()=>{document.querySelector("diometra-inspector[data-diometra-cli]")?.remove();return {open:false}})()"#);
        }
        self.eval(bundle)
    }
    pub fn measure_scope(&mut self, scope: &str) -> Answer {
        self.measure_with(scope, false, false)
    }
    pub fn measure_with(&mut self, scope: &str, hierarchy: bool, targets: bool) -> Answer {
        self.measure_frame(scope, hierarchy, targets, None, false)
    }
    fn measure_frame(
        &mut self,
        scope: &str,
        hierarchy: bool,
        targets: bool,
        frame: Option<&str>,
        repeats: bool,
    ) -> Answer {
        let probe = format!(
            "{}({},{},{},{},{},{},{})",
            include_str!("../../probes/measure.js").trim(),
            json!(scope),
            include_str!("../../probes/select.js").trim(),
            include_str!("../../probes/heading.js").trim(),
            include_str!("../../probes/path.js").trim(),
            if hierarchy {
                include_str!("browser/hierarchy.js").trim()
            } else {
                "null"
            },
            targets,
            match (frame.is_some(), repeats) {
                (false, false) => "null".to_owned(),
                (false, true) => "{repeats:true}".to_owned(),
                (true, _) => format!(
                    "{{repeats:{repeats},row:el=>{{links.push(index.get(el)??null);rows.push(new WeakRef(el))}}}}"
                ),
            }
        );
        // Join by node identity within the CDP object, never by row order,
        // selectors or overlapping rectangles. The probe walks composed DOM.
        let probe = if frame.is_some() {
            format!(
                "(()=>{{const links=[], rows=[], index=new WeakMap();
                this.refs.forEach((ref,i)=>{{const el=ref.deref();if(el)index.set(el,i)}});
                const result={probe}; this.rowRefs=rows; (result.data??result).shotElements=links;return result}})()"
            )
        } else {
            probe
        };
        if hierarchy {
            return self.with_hierarchy(&probe, frame);
        }
        let v = if let Some(id) = frame {
            self.on_array(id, &format!("function(){{return {probe}}}"), Value::Null)?
        } else {
            self.eval(&probe)?
        };
        if let Some(matches) = v.get("matches") {
            return Err(format!("expected one scope, matched {matches}"));
        }
        Ok(v)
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
        self.reset_maps();
        self.call("DOM.getDocument", json!({"depth":0}))?;
        let select = include_str!("../../probes/select.js").trim();
        let args = serde_json::to_string(selectors).map_err(|e| e.to_string())?;
        let mut data = self.eval(&format!(
            "{}({args},{select})",
            include_str!("probe.js").trim()
        ))?;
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
            let expression = format!("{select}({})[0]", json!(sel));
            let id = self.element_id(&expression)?;
            let matched = self.call("CSS.getMatchedStylesForNode", json!({"nodeId":id}))?;
            let mut evidence = css::collect(&matched);
            self.sources(&mut evidence);
            let args = Self::context_args(&evidence, &matched, false);
            let captured = self.eval(&format!(
                "{}({expression},...{args})",
                include_str!("css/context.js").trim()
            ))?;
            Self::merge(&mut evidence, captured)?;
            self.validate(std::slice::from_mut(&mut evidence))?;
            if self.element_id(&expression)? != id {
                return Err("element changed during capture".into());
            }
            node.css = Some(evidence);
        }
        Ok(snap)
    }
    fn element_id(&mut self, expression: &str) -> Answer {
        let r = self.call(
            "Runtime.evaluate",
            json!({"expression":expression,"timeout":4000}),
        )?;
        let object = r["result"]["objectId"].as_str().ok_or("element missing")?;
        let id = self.call("DOM.requestNode", json!({"objectId":object}));
        self.call("Runtime.releaseObject", json!({"objectId":object}))?;
        Ok(id?["nodeId"].take())
    }
    fn context_args(evidence: &css::Evidence, matched: &Value, graph: bool) -> Value {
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
        if graph {
            // The reverse index needs values only for properties with var() calls.
            let props: std::collections::BTreeSet<_> = evidence
                .declarations
                .iter()
                .filter(|d| !d.name.starts_with("--") && !d.variables.is_empty())
                .flat_map(|d| std::iter::once(&d.name).chain(d.longhands.iter()))
                .collect();
            return json!([props, vars]);
        }
        vars[0].extend(evidence.names().into_iter().filter(|n| n.starts_with("--")));
        json!([evidence.names(), vars])
    }
    fn merge(evidence: &mut css::Evidence, mut captured: Value) -> Result<(), String> {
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
        Ok(())
    }
    fn validate(&mut self, group: &mut [css::Evidence]) -> Result<(), String> {
        let checks: Vec<_> = group
            .iter()
            .enumerate()
            .flat_map(|(n, e)| {
                e.syntax_checks()
                    .into_iter()
                    .map(move |(i, p, v)| (n, i, p, v))
            })
            .collect();
        if checks.is_empty() {
            return Ok(());
        }
        let batch = serde_json::to_string(&checks).map_err(|e| e.to_string())?;
        let valid = self.eval(&format!("{batch}.map(([,,p,v])=>CSS.supports(p,v))"))?;
        let valid: Vec<bool> =
            serde_json::from_value(valid).map_err(|_| "invalid CSS syntax response")?;
        let indices: Vec<_> = checks.into_iter().map(|(n, i, _, _)| (n, i)).collect();
        if valid.len() != indices.len() {
            return Err("missing CSS syntax responses".into());
        }
        for ((n, i), v) in indices.into_iter().zip(valid) {
            group[n].declarations[i].syntax_valid = Some(v)
        }
        Ok(())
    }
}
