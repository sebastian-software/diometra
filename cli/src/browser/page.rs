use super::*;
use css::graph::Graph;

impl Browser {
    pub(super) fn batch(&mut self, method: &str, params: Vec<Value>) -> Result<Vec<Value>, String> {
        let ids = params
            .into_iter()
            .map(|p| self.send(method, p))
            .collect::<Result<Vec<_>, _>>()?;
        ids.into_iter().map(|id| self.receive(method, id)).collect()
    }
    pub(super) fn on_array(&mut self, id: &str, code: &str, inputs: Value) -> Answer {
        let r = self.call(
            "Runtime.callFunctionOn",
            json!({
                "functionDeclaration":code,"objectId":id,"arguments":[{"value":inputs}],
                "returnByValue":true,"timeout":5000
            }),
        )?;
        if r["exceptionDetails"].is_object() {
            return Err("page changed or context probe failed".into());
        }
        Ok(r["result"]["value"].clone())
    }
    pub fn scan(&mut self) -> Result<Graph, String> {
        self.reset_maps();
        self.call("DOM.getDocument", json!({"depth":0}))?;
        let arr=self.call("Runtime.evaluate",json!({"expression":format!("{}()",include_str!("page.js").trim()),"objectGroup":"diometra-page","timeout":5000}))?;
        let result = arr["result"]["objectId"]
            .as_str()
            .ok_or("could not enumerate document".to_string())
            .and_then(|id| self.index(id));
        let released = self.call(
            "Runtime.releaseObjectGroup",
            json!({"objectGroup":"diometra-page"}),
        );
        released?;
        result
    }
    fn index(&mut self, id: &str) -> Result<Graph, String> {
        let meta = self.on_array(id, include_str!("meta.js"), Value::Null)?;
        let count = meta.as_array().ok_or("missing element metadata")?.len();
        let mut graph =
            Graph::new(serde_json::from_value(meta).map_err(|_| "invalid element metadata")?);
        let objects = self.call(
            "Runtime.getProperties",
            json!({"objectId":id,"ownProperties":true}),
        )?;
        let mut handles = vec![Value::Null; count];
        for p in objects["result"].as_array().ok_or("missing elements")? {
            if let Some(i) = p["name"].as_str().and_then(|n| n.parse::<usize>().ok())
                && let Some(h) = handles.get_mut(i)
            {
                *h = p["value"]["objectId"].clone()
            }
        }
        let context = format!(
            "function(batch){{const probe={};const cache=new Map();return batch.map(([i,args])=>probe(this[i],...args,cache))}}",
            include_str!("../css/context.js").trim()
        );
        const BATCH: usize = 32;
        for (chunk, parts) in handles.chunks(BATCH).enumerate() {
            let ids = self.batch(
                "DOM.requestNode",
                parts
                    .iter()
                    .map(|object| json!({"objectId":object}))
                    .collect(),
            )?;
            let matches = self.batch("CSS.getMatchedStylesForNode", ids)?;
            let mut evidence = vec![];
            let mut indices = vec![];
            let mut inputs = vec![];
            for (j, m) in matches.into_iter().enumerate() {
                let mut e = css::collect(&m);
                if !e.declarations.iter().any(|d| {
                    d.name.starts_with("--") && d.ancestor == 0
                        || !d.name.starts_with("--") && !d.variables.is_empty()
                }) {
                    continue;
                }
                let i = chunk * BATCH + j;
                self.sources(&mut e);
                inputs.push((i, Self::context_args(&e, &m, true)));
                indices.push(i);
                evidence.push(e);
            }
            if inputs.is_empty() {
                continue;
            }
            let mut results = self.on_array(id, &context, json!(inputs))?;
            let values = results
                .as_array_mut()
                .filter(|v| v.len() == evidence.len())
                .ok_or("incomplete context batch")?;
            for (e, v) in evidence.iter_mut().zip(values) {
                Self::merge(e, v.take())?
            }
            self.validate(&mut evidence)?;
            for (i, e) in indices.into_iter().zip(evidence) {
                graph.record(i, &e)
            }
        }
        let check = format!(
            "function(){{const now={}();return now.length===this.length && this.every((el,i)=>now[i]===el)}}",
            include_str!("page.js").trim()
        );
        if self.on_array(id, &check, Value::Null)? != true {
            return Err("document changed during scan".into());
        }
        Ok(graph)
    }
}
