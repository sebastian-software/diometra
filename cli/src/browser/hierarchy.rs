use super::*;

impl Browser {
    // Keep references only across this batch. Verify both identity and the measured
    // presentation again before joining browser semantics onto the frozen rows.
    pub(super) fn with_hierarchy(&mut self, probe: &str, frame: Option<&str>) -> Answer {
        let group = format!("diometra-hierarchy-{}", self.id);
        let expression = format!(
            "(()=>{{const run=()=>{probe}; const refs=run(); refs.run=run;return refs}})()"
        );
        let r = if let Some(id) = frame {
            self.call("Runtime.callFunctionOn", json!({"objectId":id,
                "functionDeclaration":format!("function(){{return {expression}}}"),"objectGroup":group,"timeout":5000}))?
        } else {
            self.call(
                "Runtime.evaluate",
                json!({"expression":expression,"objectGroup":group,"timeout":5000}),
            )?
        };
        let result = r["result"]["objectId"]
            .as_str()
            .filter(|_| r.get("exceptionDetails").is_none())
            .ok_or_else(|| "could not measure hierarchy".to_string())
            .and_then(|object| self.title_batch(object));
        self.call("Runtime.releaseObjectGroup", json!({"objectGroup":group}))?;
        result
    }

    fn title_batch(&mut self, object: &str) -> Answer {
        let mut data = self.on_array(
            object,
            "function(){return this.data || {matches:this.matches}}",
            Value::Null,
        )?;
        if let Some(matches) = data.get("matches") {
            return Err(format!("expected one scope, matched {matches}"));
        }
        let rows = data["rows"].as_array_mut().ok_or("missing rows")?;
        let count = rows.iter().filter(|r| r.get("title").is_some()).count();
        if count > 128 {
            return Err("more than 128 title candidates, choose a smaller scope".into());
        }
        if count == 0 {
            return Ok(data);
        }
        let props = self.call(
            "Runtime.getProperties",
            json!({"objectId":object,"ownProperties":true}),
        )?;
        let mut args = vec![Value::Null; count];
        for p in props["result"]
            .as_array()
            .ok_or("missing title references")?
        {
            if let Some(slot) = p["name"]
                .as_str()
                .and_then(|s| s.parse::<usize>().ok())
                .and_then(|i| args.get_mut(i))
                && let Some(id) = p["value"]["objectId"].as_str()
            {
                *slot = json!({"objectId":id,"fetchRelatives":false});
            }
        }
        if args.iter().any(Value::is_null) {
            return Err("incomplete title references".into());
        }
        let trees = self.batch("Accessibility.getPartialAXTree", args)?;
        let verify = "function() {
            const b = this.run()
            return b.length === this.length && this.every((el,i) => el === b[i] && el.isConnected)
                && JSON.stringify(this.data) === JSON.stringify(b.data)
        }";
        if self.on_array(object, verify, Value::Null)? != true {
            return Err("hierarchy changed during capture, retry on a stable page".into());
        }
        for (row, tree) in rows
            .iter_mut()
            .filter(|r| r.get("title").is_some())
            .zip(trees)
        {
            let node = &tree["nodes"][0];
            let level = level(node);
            row["title"]["ax"] = json!({"role":node["role"]["value"],"level":level,"ignored":node["ignored"],
                "named":node["name"]["value"].as_str().map(|s|!s.trim().is_empty())});
        }
        Ok(data)
    }
}

pub(super) fn level(node: &Value) -> Option<u64> {
    node["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == "level")?["value"]["value"]
        .as_u64()
}
