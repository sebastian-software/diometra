//! Document semantics and bounded follow-up captures for a paired view.
use super::{
    visual::{Shot, Target},
    *,
};

const FIELD_BOXES: &str = r#"function(){
  let total=0, outside=0
  const examples=[]
  this.rowRefs.forEach((weak,row)=>{
    const el=weak.deref()
    if(!el?.isConnected || !el.matches('input,textarea,select,[role="textbox"],[role="combobox"],[role="searchbox"]'))return
    const r=el.getBoundingClientRect()
    if(!r.width || !r.height || getComputedStyle(el).visibility!=='visible')return
    total++
    if(r.bottom<=0 || r.right<=0 || r.top>=innerHeight || r.left>=innerWidth){
      outside++
      if(examples.length<2)examples.push({row,tag:el.localName})
    }
  })
  return {total,outside,examples}
}"#;

const ROW_CONTEXT: &str = r#"function(row){
  const el=this.rowRefs[row]?.deref()
  if (!el?.isConnected || el.ownerDocument!==document || !el.checkVisibility({visibilityProperty:true,opacityProperty:true})) return null
  const r=el.getBoundingClientRect()
  const doc=document.documentElement
  const x=r.left+scrollX,y=r.top+scrollY
  const w=Math.min(1280,innerWidth),h=Math.min(720,innerHeight)
  const maxX=Math.max(innerWidth,doc.scrollWidth),maxY=Math.max(innerHeight,doc.scrollHeight)
  if(!r.width || !r.height || x+r.width<=0 || y+r.height<=0 || x>=maxX || y>=maxY)return null
  const left=Math.max(0,Math.min(maxX-w,Math.floor(x+r.width/2-w/2)))
  const top=Math.max(0,Math.min(maxY-h,Math.floor(y+Math.min(r.height,h/2)/2-h/2)))
  return {region:{x:left-scrollX,y:top-scrollY,width:w,height:h},rect:[x,y,r.width,r.height]}
}"#;

fn ax_summary(nodes: &[Value]) -> (Value, Vec<(u64, &str)>) {
    let mut examples = Vec::new();
    let (mut headings, mut landmarks, mut controls, mut unnamed, mut unknown) = (0, 0, 0, 0, 0);
    for n in nodes {
        if n["ignored"] != false {
            continue;
        }
        match n["role"]["value"].as_str().unwrap_or_default() {
            "heading" => headings += 1,
            "banner" | "complementary" | "contentinfo" | "form" | "main" | "navigation"
            | "region" | "search" => landmarks += 1,
            "button" | "link" | "textbox" | "searchbox" | "checkbox" | "switch" | "combobox"
            | "listbox" | "radio" | "slider" | "spinbutton" | "tab" | "menuitem"
            | "menuitemcheckbox" | "menuitemradio" | "treeitem" | "DisclosureTriangle"
            | "toggleButton" => {
                controls += 1;
                match n["name"]["value"].as_str() {
                    Some(s) if s.trim().is_empty() => {
                        unnamed += 1;
                        if let Some(backend) = n["backendDOMNodeId"].as_u64()
                            && examples.len() < 3
                        {
                            examples
                                .push((backend, n["role"]["value"].as_str().unwrap_or_default()));
                        }
                    }
                    None => unknown += 1,
                    _ => {}
                }
            }
            _ => {}
        }
    }
    (
        json!({"headings":headings,"landmarks":landmarks,"controls":controls,
           "unnamedControls":unnamed,"unknownNames":unknown}),
        examples,
    )
}

impl Browser {
    // Resolve only the bounded examples and compare actual node identities.
    // Backend IDs and temporary remote handles never become public references.
    fn ax_location(&mut self, shot: &Shot, backend: u64) -> Answer {
        let handle = self.call("DOM.resolveNode", json!({"backendNodeId":backend}))?;
        let id = handle["object"]["objectId"]
            .as_str()
            .ok_or("missing AX node")?;
        let reply = self.call(
            "Runtime.callFunctionOn",
            json!({
                "objectId":shot.object, "arguments":[{"objectId":id}], "returnByValue":true,
                "functionDeclaration":r#"function(el){
                if(!el.isConnected || el.ownerDocument!==document)return null
                const row=this.rowRefs.findIndex(r=>r.deref()===el)
                return row<0 ? null : {row,tag:el.localName}
            }"#
            }),
        );
        let _ = self.call("Runtime.releaseObject", json!({"objectId":id}));
        Ok(reply?["result"]["value"].take())
    }

    pub(super) fn document_summary(&mut self, shot: &Shot) -> Answer {
        let tree = self.call("Accessibility.getFullAXTree", json!({}))?;
        let nodes = tree["nodes"]
            .as_array()
            .filter(|v| !v.is_empty())
            .ok_or("missing accessibility tree")?;
        let (mut summary, examples) = ax_summary(nodes);
        let mut mapped = vec![];
        for (backend, role) in examples {
            if let Ok(mut item) = self.ax_location(shot, backend)
                && item.is_object()
            {
                item["role"] = json!(role);
                mapped.push(item);
            }
        }
        if !mapped.is_empty() {
            summary["unnamedExamples"] = json!(mapped);
        }
        summary["scope"] = json!("main-document");
        // DOM box coverage differs from AX exposure. Join by row node identity.
        let mut fields = self.on_array(&shot.object, FIELD_BOXES, Value::Null)?;
        for item in fields["examples"]
            .as_array_mut()
            .ok_or("missing field samples")?
        {
            let Some(row) = item["row"].as_u64() else {
                continue;
            };
            if let Ok(value) = self.inspect(
                Target::Row(shot.object.clone(), row as usize),
                &["accessibility".into()],
            ) {
                let ax = &value["accessibility"];
                item["role"] = ax["role"].clone();
                item["nameStatus"] = json!(match ax["name"].as_str() {
                    _ if ax["ignored"] == true => "ignored",
                    Some(s) if s.trim().is_empty() => "empty",
                    Some(_) => "present",
                    None => "unknown",
                });
            }
        }
        if !shot.is_current_document(self) {
            return Err("document changed".into());
        }
        summary["fieldBoxes"] = fields;
        Ok(summary)
    }

    // Only the original DOM node can identify a row after a resize. A selector
    // or a new row at the same ordinal may refer to a replacement.
    pub(crate) fn recapture_row(&mut self, source: &Shot, row: usize) -> Result<Shot, String> {
        if source.meta["measurementId"].is_null()
            || row >= source.rows.len()
            || !source.is_current_document(self)
        {
            return Err("need a current paired view and its measurement row".into());
        }
        let v = &source.meta["viewport"];
        let mut output = None;
        let result = self.with_viewports(|browser| {
            browser.resize(
                v["width"].as_f64().ok_or("width")? as u32,
                v["height"].as_f64().ok_or("height")? as u32,
                source.meta["dpr"].as_f64().ok_or("device scale")?,
            )?;
            let mut attempts = 0;
            let (info, shot) = loop {
                attempts += 1;
                let info = browser.on_array(&source.object, ROW_CONTEXT, json!(row))?;
                if !info.is_object() {
                    return Err("original row detached, hidden or outside document".into());
                }
                match browser.screenshot(&json!({
                    "region": info["region"],
                    "freezeCss": ["position","z-index","float","display"]
                })) {
                    Ok(shot) => break (info, shot),
                    Err(e) if attempts < 3 && e.starts_with("geometry changed") => {
                        browser.settle()?;
                    }
                    Err(e) => return Err(e),
                }
            };
            // Keep the new shot reachable for cleanup if validation or restoration fails.
            let fresh = output.insert(shot);
            fresh.meta["attempts"] = json!(attempts);
            let found = browser.call(
                "Runtime.callFunctionOn",
                json!({
                    "objectId": source.object,
                    "functionDeclaration": r#"function(shot,row) {
                    const el=this.rowRefs[row]?.deref()
                    return el?.isConnected ? shot.refs.findIndex(r=>r.deref()===el) : -1
                }"#,
                    "arguments": [{"objectId":fresh.object},{"value":row}],
                    "returnByValue": true
                }),
            )?;
            let element = found["result"]["value"]
                .as_u64()
                .ok_or("row not present in new capture")?;
            if !source.same_document(fresh)
                || browser.on_array(&source.object, ROW_CONTEXT, json!(row))? != info
            {
                return Err("row moved during follow-up capture".into());
            }
            fresh.meta["source"] = json!("liveRow");
            fresh.meta["element"] = json!(element);
            fresh.meta["documentRect"] = info["rect"].clone();
            Ok(())
        });
        if let Err(e) = result {
            if let Some(shot) = output {
                shot.release(self)
            }
            return Err(e);
        }
        output.ok_or("no follow-up capture".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_unknown_names_from_empty_names_and_ignored_nodes() {
        let nodes = [
            json!({"ignored":false,"role":{"value":"main"}}),
            json!({"ignored":false,"role":{"value":"heading"}}),
            json!({"ignored":true,"role":{"value":"button"},"name":{"value":""}}),
            json!({"ignored":false,"role":{"value":"link"},"name":{"value":" "}}),
            json!({"ignored":false,"role":{"value":"textbox"}}),
            json!({"ignored":false,"role":{"value":"button"},"name":{"value":"Save"}}),
        ];
        assert_eq!(
            ax_summary(&nodes).0,
            json!({
                "headings":1,"landmarks":1,"controls":3,"unnamedControls":1,"unknownNames":1
            })
        );
    }
}
