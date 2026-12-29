//! Passive discovery is stored with the overview. Each requested width pair
//! is a new observation in the same document, never a rewrite of that record.
use super::{Browser, visual::Shot};
use crate::measurement::Measurement;
use serde_json::{Value, json};
use std::collections::BTreeSet;

// Prioritize the mobile-to-desktop review interval. CSS counts describe
// candidate impact only. The boundary tool measures the actual transition.
fn prioritize(edges: &mut Value) {
    let Some(items) = edges["items"].as_array_mut() else {
        return;
    };
    let rank = |item: &Value| {
        let at = item["at"].as_u64().unwrap_or_default();
        let s = &item["signals"];
        (
            (391..=1280).contains(&at),
            s["layoutRules"].as_u64(),
            s["styleRules"].as_u64(),
            s["queries"].as_u64(),
            std::cmp::Reverse(at.abs_diff(835)),
            std::cmp::Reverse(at),
        )
    };
    items.sort_by_key(|item| std::cmp::Reverse(rank(item)));
    items.truncate(128);
    let Some(top) = items.first() else { return };
    let suggested = top["at"].clone();
    items.sort_by_key(|item| item["at"].as_u64());
    edges["suggested"] = suggested;
}

impl Browser {
    fn media_edges(&mut self, shot: &Shot) -> Result<Value, String> {
        let media = self.call("CSS.getMediaQueries", json!({}))?;
        let queries = media["medias"]
            .as_array()
            .ok_or("missing media list")?
            .iter()
            .filter_map(|m| m["text"].as_str())
            .filter(|s| s.contains("width"))
            .collect::<BTreeSet<_>>();
        let selected = queries
            .iter()
            .filter(|s| s.len() <= 512)
            .take(2048)
            .collect::<Vec<_>>();
        let mut edges = self.on_array(
            &shot.object,
            include_str!("breakpoints.js"),
            json!(selected),
        )?;
        prioritize(&mut edges);
        edges["queriesOmitted"] = json!(queries.len() - selected.len());
        Ok(edges)
    }

    pub(super) fn discover(&mut self, shot: &Shot, groups: &mut Value) {
        if let Ok(edges) = self.media_edges(shot) {
            groups["breakpoints"] = edges;
        }
        let collect = format!(
            r#"function(){{
            const read={};
            let observed=0
            const items=[], kinds={{}}
            this.rowRefs.forEach((weak,row)=>{{
                const el=weak.deref()
                if(!el) return
                const indexed=this.components.has(el)
                const signal=indexed ? this.components.get(el) : el.isConnected && read(el)
                if(!signal) return
                if(!indexed) {{
                    if(!el.checkVisibility({{opacityProperty:true,visibilityProperty:true}})) return
                    const r=el.getBoundingClientRect()
                    if(!r.width || !r.height) return
                }}
                observed++
                kinds[signal.kind]=(kinds[signal.kind]||0)+1
                if(items.length<128) items.push({{row,tag:el.localName,...signal}})
            }})
            return {{observed,items,kinds}}
        }}"#,
            include_str!("component.js")
        );
        if let Ok(components) = self.on_array(&shot.object, &collect, Value::Null) {
            groups["components"] = components;
        }
    }

    pub fn boundary(
        &mut self,
        source: &Shot,
        edge: &Value,
        end: u32,
        target: Option<(&Shot, usize)>,
    ) -> Result<(Vec<Shot>, Value), String> {
        let mut shots = Vec::new();
        if !source.is_current_document(self) {
            return Err("document changed, take a fresh overview".into());
        }
        let height = source.meta["viewport"]["height"]
            .as_u64()
            .ok_or("missing viewport")?
            .min(960) as u32;
        let at = edge["at"]
            .as_u64()
            .filter(|n| (2..=8192).contains(n))
            .ok_or("invalid boundary")? as u32;
        let matches = |b: &mut Browser| {
            b.on_array(
                &source.object,
                "function(queries){return queries.map(q=>matchMedia(q).matches)}",
                edge["conditions"].clone(),
            )
        };
        let result = self.with_viewports(|b| {
            for w in [at - 1, at] {
                b.resize(w, height, 1.)?;
                b.eval("scrollTo({left:0,top:0,behavior:'instant'});true")?;
                let before = matches(b)?;
                let (shot, raw) = b.paired_view(
                    [w, height],
                    ":root",
                    false,
                    false,
                    &json!({"freezeCss":["display","position","overflow","z-index"]}),
                    false,
                )?;
                shots.push(shot);
                let current = shots.last_mut().unwrap();
                if !current.same_document(source) || matches(b)? != before {
                    return Err("document or media conditions changed during capture".into());
                }
                current.bind_headings(&Measurement::decode(raw)?);
                current.meta["mediaMatches"] = before;
                if let Some(t) = target {
                    current.meta["target"] = b.target_at_width(current, t);
                }
            }
            let top = &shots[1];
            if top.meta["overflowXPx"].as_u64().unwrap_or(0) == 0 || end <= at {
                return Ok(Value::Null);
            }
            let clearance = b.clearance(top, at, end, height);
            if !source.is_current_document(b) {
                return Err("document changed during width search".into());
            }
            Ok(clearance.unwrap_or_else(|_| json!({"status":"unstable"})))
        });
        match result {
            Ok(search) => Ok((shots, search)),
            Err(e) => {
                for shot in shots {
                    shot.release(self);
                }
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_before_capping_and_preserves_numeric_order() {
        let mut items = (2..=400)
            .map(|w| json!({"at":w,"signals":{"layoutRules":1}}))
            .collect::<Vec<_>>();
        items.push(json!({"at":1111,"signals":{"layoutRules":12}}));
        items.push(json!({"at":1500,"signals":{"layoutRules":15}}));
        let mut edges = json!({"items":items});
        prioritize(&mut edges);
        assert_eq!(edges["suggested"], 1111);
        let rows = edges["items"].as_array().unwrap();
        assert_eq!(rows.len(), 128);
        assert!(
            rows.windows(2)
                .all(|p| p[0]["at"].as_u64() < p[1]["at"].as_u64())
        );
        assert!(rows.iter().any(|r| r["at"] == 1111));
    }
}
