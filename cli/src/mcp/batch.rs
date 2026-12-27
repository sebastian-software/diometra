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
        if a.get("instrument").is_none()
            && let super::Record::Measurement(_, available) = self.store.get(&a["measurementId"])?
            && groups
                .iter()
                .all(|v| v.as_str().is_some_and(|k| available.get(k).is_some()))
        {
            let mut query = a.clone();
            query["instrument"] = json!("document");
            return self.reports(&query);
        }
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
            let obj = result.as_object_mut().ok_or("expected grouped report")?;
            for key in ["page", "measurementId", "instrument", "group"] {
                obj.remove(key);
            }
            if a["instrument"] == "targets" && a["full"] != true {
                let rows = result["items"].as_array_mut().ok_or("no items")?;
                if !rows.is_empty() {
                    for row in rows {
                        compact::report_target(row, a);
                    }
                    result["compactTargets"] = json!(true);
                }
            }
            results[name] = result;
        }
        let mut reply = json!({"measurementId":a["measurementId"],"instrument":a["instrument"]});
        reply["groups"] = results;
        pack(a, &mut reply)?;
        Ok(reply)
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

// Charge the exact encoded size of each prefix, including its cursor.
// Completing a list can cost less than leaving a single short row behind.
const BUDGET: usize = 6400;

fn pack(args: &Value, reply: &mut Value) -> Result<(), String> {
    let offset = args["offset"].as_u64().unwrap_or_default();
    let cursor = |name: &str, n: usize| {
        json!({"measurementId":args["measurementId"],"instrument":args["instrument"],
               "group":name,"offset":offset.saturating_add(n as u64)})
    };
    struct Group {
        name: String,
        costs: Vec<usize>,
        count: usize,
        remaining: u64,
        rows: Vec<Value>,
    }
    let mut groups = Vec::new();
    let mut used = 0;
    for (name, result) in reply["groups"].as_object_mut().unwrap() {
        let total = result["total"].as_u64().ok_or("expected grouped report")?;
        let remaining = total.saturating_sub(offset);
        let rows = result["items"].as_array_mut().ok_or("no items")?;
        if args["full"] == true {
            let count = rows.len();
            if (count as u64) < remaining {
                result["next"] = cursor(name, count);
            }
            continue;
        }
        let mut size = 0;
        let mut costs = Vec::with_capacity(rows.len() + 1);
        let cursor_base =
            r#","next":"#.len() + cursor(name, 0).to_string().len() - offset.to_string().len();
        for n in 0..=rows.len() {
            if n > 0 {
                size += rows[n - 1].to_string().len() + usize::from(n > 1);
            }
            let extra = if (n as u64) < remaining {
                cursor_base + (offset + n as u64).to_string().len()
            } else {
                0
            };
            costs.push(size + extra);
            if size > BUDGET {
                break;
            }
        }
        used += costs[0];
        groups.push(Group {
            name: name.clone(),
            costs,
            count: 0,
            remaining,
            rows: std::mem::take(rows),
        });
    }

    if groups.is_empty() {
        return Ok(());
    }
    used += reply.to_string().len();
    // Give each list a sample, then close short lists before sharing the
    // rest between longer lists. Never cross an explicit limit to finish.
    loop {
        let mut best = None;
        for (i, g) in groups.iter().enumerate() {
            let last = g.costs.len() - 1;
            if g.count == last {
                continue;
            }
            for n in [g.count + 1, last] {
                let bytes = used - g.costs[g.count] + g.costs[n];
                if bytes > BUDGET {
                    continue;
                }
                let done = n as u64 == g.remaining;
                if !done && n != g.count + 1 {
                    continue;
                }
                let rank = if g.count == 0 && n == 1 {
                    0
                } else if done {
                    1
                } else if g.remaining == n as u64 + 1 {
                    3
                } else {
                    2
                };
                let priority = (rank, g.costs[n], i, n, bytes);
                best = Some(best.map_or(priority, |b| priority.min(b)));
            }
        }
        let Some((_, _, i, n, bytes)) = best else {
            break;
        };
        groups[i].count = n;
        used = bytes;
    }
    for mut g in groups {
        let result = &mut reply["groups"][&g.name];
        g.rows.truncate(g.count);
        result["items"] = Value::Array(g.rows);
        if (g.count as u64) < g.remaining {
            result["next"] = cursor(&g.name, g.count);
        }
    }
    if used > BUDGET {
        return Err("group metadata exceeds reply budget, request fewer groups".into());
    }
    debug_assert_eq!(used, reply.to_string().len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(count: usize, size: usize) -> Value {
        let rows: Vec<_> = (0..count)
            .map(|i| json!({"row":i,"name":"ñ".repeat(size / 2)}))
            .collect();
        json!({"total":count,"items":rows})
    }

    #[test]
    fn short_lists_complete_and_long_lists_resume_at_the_first_omitted_row() {
        let args = json!({"measurementId":987,"instrument":"document"});
        let mut reply = args.clone();
        reply["groups"] = json!({
            "headings":list(8,110), "components":list(4,225), "componentOutliers":list(3,330),
            "landmarks":list(9,65), "componentFamilies":list(14,195), "breakpoints":list(5,245)
        });
        let original = reply.clone();
        pack(&args, &mut reply).unwrap();
        assert!(reply.to_string().len() <= BUDGET);
        for (name, group) in reply["groups"].as_object().unwrap() {
            let n = group["items"].as_array().unwrap().len();
            assert!(n > 0);
            let all = original["groups"][name]["items"].as_array().unwrap();
            assert_eq!(group["items"], json!(all[..n]));
            if name == "componentFamilies" {
                assert!(n < all.len());
                assert_eq!(
                    group["next"],
                    json!({"measurementId":987,"instrument":"document","group":name,"offset":n})
                );
            } else {
                assert_eq!(n, all.len());
                assert!(group.get("next").is_none());
            }
        }
    }

    #[test]
    fn the_boundary_includes_the_envelope_and_cursor_digit_growth() {
        let args = json!({"measurementId":87,"instrument":"document","offset":9});
        let mut reply = json!({"groups":{"headings":{"items":[""],"total":11}}});
        let mut baseline = reply.clone();
        pack(&args, &mut baseline).unwrap();
        assert_eq!(baseline["groups"]["headings"]["next"]["offset"], 10);
        let room = BUDGET - baseline.to_string().len();
        reply["groups"]["headings"]["items"][0] = json!("x".repeat(room));
        let mut exact = reply.clone();
        pack(&args, &mut exact).unwrap();
        assert_eq!(exact.to_string().len(), BUDGET);
        reply["groups"]["headings"]["items"][0] = json!("x".repeat(room + 1));
        pack(&args, &mut reply).unwrap();
        assert_eq!(reply["groups"]["headings"]["next"]["offset"], 9);
        assert!(reply.to_string().len() < BUDGET);
    }

    #[test]
    fn oversized_rows_are_recoverable_and_full_still_respects_requested_windows() {
        let args = json!({"measurementId":7,"instrument":"document","offset":9,"limit":2});
        let mut reply = json!({"groups":{"large":list(1,6400),"small":list(2,5)}});
        reply["groups"]["large"]["total"] = json!(10);
        reply["groups"]["small"]["total"] = json!(12);
        let mut full = reply.clone();
        pack(&args, &mut reply).unwrap();
        assert!(reply.to_string().len() <= BUDGET);
        assert_eq!(reply["groups"]["large"]["items"], json!([]));
        assert_eq!(reply["groups"]["large"]["next"]["offset"], 9);
        assert_eq!(reply["groups"]["small"]["next"]["offset"], 11);
        let mut args = args;
        args["full"] = json!(true);
        pack(&args, &mut full).unwrap();
        assert!(full.to_string().len() > BUDGET);
        assert!(full["groups"]["large"].get("next").is_none());
        assert_eq!(full["groups"]["small"]["next"]["offset"], 11);
    }
}
