//! Fan out frozen reads only. A group can continue independently using
//! the normal single-group cursor. Never hide a skipped row.
use super::{State, compact};
use serde_json::{Value, json};

impl State {
    pub(super) fn reports(&mut self, a: &Value) -> Result<Value, String> {
        let groups = a["groups"]
            .as_array()
            .filter(|g| (1..=6).contains(&g.len()))
            .ok_or("use 1..6 groups")?;
        if !a["instrument"].is_string() || a.get("group").is_some() || a.get("row").is_some() {
            return Err("groups requires one instrument and no group or row".into());
        }
        let mut results = json!({});
        for group in groups {
            let name = group
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= 128)
                .ok_or("invalid group")?;
            if results.get(name).is_some() {
                return Err("duplicate group".into());
            }
            let mut query = a.clone();
            query.as_object_mut().unwrap().remove("groups");
            query["group"] = group.clone();
            let mut result = self.tool("report", &query)?;
            compact::page("report", &query, &mut result);
            let total = result["total"].as_u64().ok_or("expected grouped report")?;
            let offset = a["offset"].as_u64().unwrap_or_default();
            let obj = result.as_object_mut().unwrap();
            for key in ["page", "measurementId", "instrument", "group"] {
                obj.remove(key);
            }
            if a["full"] != true {
                let rows = result["items"].as_array_mut().ok_or("no items")?;
                let mut bytes = 0;
                let limit = 4800 / groups.len();
                let n = rows
                    .iter()
                    .take_while(|row| {
                        bytes += row.to_string().len() + 1;
                        bytes <= limit
                    })
                    .count();
                rows.truncate(n);
            }
            let next = offset.saturating_add(result["items"].as_array().unwrap().len() as u64);
            if next < total {
                result["next"] = json!({"measurementId":a["measurementId"],"instrument":a["instrument"],"group":name,"offset":next});
            }
            results[name] = result;
        }
        Ok(
            json!({"measurementId":a["measurementId"],"instrument":a["instrument"],"groups":results}),
        )
    }

    pub(super) fn locate(&self, a: &Value) -> Result<Value, String> {
        let id = &a["shotId"];
        let shot = self.store.shot(id)?;
        let point = |p: &Value| {
            let number = |k: &str| p[k].as_f64().ok_or("expected PNG pixel coordinates");
            let mut r = shot.locate(number("x")?, number("y")?)?;
            for hit in r["candidates"].as_array_mut().unwrap() {
                hit["ref"] = json!(format!("s{id}e{}", hit["element"]));
            }
            Ok::<_, String>(r)
        };
        if let Some(points) = a.get("points") {
            if a.as_object().unwrap().len() != 2 {
                return Err("use shotId and points alone".into());
            }
            let points = points
                .as_array()
                .filter(|v| (1..=12).contains(&v.len()))
                .ok_or("use 1..12 points")?;
            let mut items = Vec::new();
            for p in points {
                if p.as_object().is_none_or(|o| o.len() != 2) {
                    return Err("expected x and y".into());
                }
                let r = point(p)?;
                let hits = r["candidates"].as_array().unwrap();
                let candidates = hits
                    .iter()
                    .take(3)
                    .map(|h| json!({"tag":h["tag"],"ref":h["ref"]}))
                    .collect::<Vec<_>>();
                items.push(json!({"point":p,"total":hits.len(),"candidates":candidates}));
            }
            return Ok(json!({"shotId":id,"basis":"frozenBounds","items":items}));
        }
        let mut r = point(a)?;
        r["shotId"] = id.clone();
        Ok(r)
    }
}
