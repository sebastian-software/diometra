use super::{Record, State, parse_ref};
use crate::browser::visual::Shot;
use serde_json::{Value, json};

pub(super) fn summarize(d: &mut Value, groups: &Value, shot: &Shot, sid: u64, resize: bool) {
    let reference = |item: &Value| {
        shot.row_element(&item["row"])
            .map(|el| format!("s{sid}e{el}"))
    };
    if let Some(items) = groups["breakpoints"]["items"].as_array() {
        let edges = &groups["breakpoints"];
        let mut summary = json!({"observed":edges["observed"],"at":items.iter().take(6).map(|i|&i["at"]).collect::<Vec<_>>()});
        if resize && let Some(edge) = items.first() {
            summary["capture"] = json!({"measurementId":d["measurementId"],"at":edge["at"]});
        }
        d["breakpoints"] = summary;
    }
    if let Some(items) = groups["components"]["items"].as_array() {
        let mut summary = json!({"kinds":groups["components"]["kinds"]});
        if let Some((kind, r)) = items
            .iter()
            .find_map(|i| reference(i).map(|r| (&i["kind"], r)))
        {
            summary["example"] = json!({"kind":kind,"ref":r});
        }
        d["components"] = summary;
    }
    if let Some(items) = groups["headings"]["items"].as_array() {
        let mut jumps = items.windows(2).filter_map(|pair| {
            let from = pair[0]["level"].as_u64()?;
            let to = pair[1]["level"].as_u64()?;
            (to > from.saturating_add(1)).then_some((from, to, &pair[1]))
        });
        if let Some((from, to, item)) = jumps.next() {
            d["document"]["headingJumps"] = json!({"sampled":items.len(),"count":1+jumps.count(),
                "first":{"from":from,"to":to,"row":item["row"],"ref":reference(item)}});
        }
    }
}

impl State {
    pub(super) fn boundary(&mut self, a: &Value) -> Result<Value, String> {
        if a.as_object().map(|o| o.len()) != Some(2) || !a["at"].is_u64() {
            return Err("expected measurementId and at".into());
        }
        let mid = &a["measurementId"];
        let Record::Measurement(_, groups) = self.store.get(mid)? else {
            return Err("expected measurementId".into());
        };
        let edge = groups["breakpoints"]["items"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|i| i["at"] == a["at"])
            .ok_or("choose a recorded breakpoint")?
            .clone();
        let (_, source) = self.store.paired(mid).ok_or("missing paired screenshot")?;
        self.store.reserve(2)?;
        let shots = self
            .browser
            .as_mut()
            .ok_or("missing browser")?
            .boundary(source, &edge)?;
        let mut views = Vec::new();
        for shot in shots {
            let mut view = shot.meta.clone();
            view["pngBase64"] = json!(shot.png);
            view["shotId"] = json!(self.store.insert(Record::Screenshot(shot))?);
            views.push(view);
        }
        Ok(
            json!({"schema":"diometra.boundary/1","at":edge["at"],"conditions":edge["conditions"],
            "conditionsOmitted":edge["conditionsOmitted"],"mediaChanged":views[0]["mediaMatches"]!=views[1]["mediaMatches"],"views":views}),
        )
    }

    pub(super) fn observe(&mut self, a: &Value) -> Result<Value, String> {
        if a.as_object().map(|o| o.len()) != Some(1) {
            return Err("expected a single component ref".into());
        }
        self.store.room()?;
        let (sid, index) = parse_ref(&a["ref"])?;
        let source = self.store.shot(&json!(sid))?;
        let before = source
            .component(index)
            .ok_or("expected a recorded component")?;
        let b = self.browser.as_mut().ok_or("missing browser")?;
        if !source.is_current_document(b) {
            return Err("document changed, take a fresh overview".into());
        }
        let shot = b.screenshot(&json!({}))?;
        if !source.same_document(&shot) {
            shot.release(b);
            return Err("document changed during observation".into());
        }
        let mut reply = shot.meta.clone();
        let new = source.counterpart(index, &shot);
        reply["observation"] = json!({"sourceRef":a["ref"],"before":before,"sourceViewport":source.meta["viewport"],"status":"notIndexed"});
        if let Some(i) = new {
            reply["observation"]["status"] = json!("sameNode");
            reply["observation"]["after"] = json!(shot.component(i));
        }
        let id = self.store.insert(Record::Screenshot(shot))?;
        reply["shotId"] = json!(id);
        if let Some(i) = new {
            reply["observation"]["ref"] = json!(format!("s{id}e{i}"));
        }
        Ok(reply)
    }
}
