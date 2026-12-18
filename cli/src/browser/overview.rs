//! One paired image and measurement, followed by bounded live probes.
//! Active keyboard traversal is always last and requires an explicit budget.
use super::{tab_order, visual::Shot, *};
use crate::measurement::Measurement;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    size: Option<[u32; 2]>,
    #[serde(default)]
    hierarchy: bool,
    pub tab_steps: Option<usize>,
}

impl Options {
    pub fn validate(&self) -> Result<(), String> {
        if let Some([w, h]) = self.size
            && (!(1..=8192).contains(&w) || !(1..=8192).contains(&h) || w * h > 32_000_000)
        {
            return Err("invalid overview size".into());
        }
        if self.tab_steps.is_some_and(|n| !(1..=12).contains(&n)) {
            return Err("tabSteps must be 1..12".into());
        }
        Ok(())
    }
}

pub struct Overview {
    pub shot: Shot,
    pub measurement: Measurement,
    pub path: Option<Value>,
    pub digest: Value,
}

fn short(value: &Value) -> Value {
    match value.as_str() {
        Some(s) if s.chars().count() > 80 => {
            json!(format!("{}…", s.chars().take(80).collect::<String>()))
        }
        _ => value.clone(),
    }
}

fn layout(m: &Measurement) -> Answer {
    let mut hints = m.attention(&[], 6)?;
    for item in hints["items"]
        .as_array_mut()
        .ok_or("missing attention items")?
    {
        let row = &item["evidence"];
        let f = &row["facts"];
        let facts = match item["topic"].as_str() {
            Some("rhythm") => {
                json!({"beforeGroup":f["beforeGroup"],"headingToBody":f["headingToBody"],"relation":f["relation"]})
            }
            Some("wrapping") => {
                json!({"lines":f["lines"],"fontSize":f["fontSize"],"width":f["width"]})
            }
            Some("hierarchy") => json!({"comparison":f["comparison"],"peerRect":f["peer"]["rect"]}),
            Some("targets") => {
                json!({"intersectionCount":f["intersectionCount"],"peerRect":f["examples"][0]["peer"]["rect"]})
            }
            _ => json!({"selfHits":f["selfHits"],"samples":f["inViewportSamples"]}),
        };
        item["evidence"] =
            json!({"id":row["id"],"tag":row["tag"],"rect":row["rect"],"facts":facts});
    }
    Ok(hints)
}

fn keyboard(path: &Value) -> Value {
    let stops: Vec<_> = path["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["node"].is_number())
        .map(|s| {
            json!({"step":s["step"],"name":short(&s["accessibility"]["name"]),
            "rect":s["rect"],"segment":s["segment"]})
        })
        .collect();
    json!({"coverage":path["coverage"],"stop":path["stop"],"attempted":path["attempted"],
        "stops":stops,"attention":path["attention"]})
}

impl Browser {
    fn field_overview(&mut self, shot: &Shot) -> Value {
        let mut items = Vec::new();
        let count = shot.fields().count();
        for element in shot.fields().take(6) {
            let result = shot
                .reference(element)
                .and_then(|target| self.inspect(target, &["labels:attention".into()]));
            match result {
                Ok(data) => {
                    let l = &data["labels"];
                    items.push(json!({"element":element,"name":short(&l["accessible"]["name"]),
                        "role":l["accessible"]["role"],"visibleLabel":short(&l["comparison"]["text"]),
                        "status":l["comparison"]["status"],"attention":l["attention"]["items"]}));
                }
                Err(_) => items.push(json!({"element":element,"status":"unavailable"})),
            }
        }
        json!({"source":"live","profile":"labels/2","candidates":count,"omitted":count-items.len(),"items":items})
    }

    fn overview_at(&mut self, opts: &Options, size: [u32; 2]) -> Result<Overview, String> {
        let (shot, raw) = self.paired_view(size, ":root", opts.hierarchy, true, &json!({}))?;
        let prepare = || -> Result<_, String> {
            let measurement = Measurement::decode(raw)?;
            let hints = layout(&measurement)?;
            let summary = measurement.summary();
            let candidates = &summary["targets"]["candidates"];
            let mut digest = json!({"schema":"diometra.overview/1","viewport":shot.meta["viewport"],
                "dpr":shot.meta["dpr"],"observedAtMs":shot.meta["observedAtMs"],
                "layout":hints,"coverage":{"hierarchy":opts.hierarchy,"targets":candidates,
                "targetPairsTruncated":summary["targets"]["truncated"],"unknownWraps":summary["wrapping"]["unknown"]},
                "keyboard":{"coverage":"not-run"}});
            if candidates.as_u64().unwrap_or(0) > 0 {
                digest["keyboard"]["next"] =
                    json!("In a disposable tab, request tabSteps for real Tab traversal.");
            }
            Ok((measurement, digest))
        };
        let (measurement, mut digest) = match prepare() {
            Ok(data) => data,
            Err(e) => {
                shot.release(self);
                return Err(e);
            }
        };
        digest["fields"] = self.field_overview(&shot);
        let mut path = None;
        if let Some(steps) = opts.tab_steps {
            let options = tab_order::Options {
                steps,
                reverse: false,
                attention: true,
                annotate: false,
            };
            match self.tab_order(&options) {
                Ok((data, _)) => {
                    digest["keyboard"] = keyboard(&data);
                    path = Some(data);
                }
                // Never retry an interaction. Preserve the passive evidence.
                Err(_) => digest["keyboard"] = json!({"coverage":"unavailable"}),
            }
        }
        Ok(Overview {
            shot,
            measurement,
            path,
            digest,
        })
    }

    pub fn overview(&mut self, opts: &Options) -> Result<Overview, String> {
        let Some([w, h]) = opts.size else {
            let size = serde_json::from_value(self.eval("[innerWidth,innerHeight]")?)
                .map_err(|e| e.to_string())?;
            return self.overview_at(opts, size);
        };
        let mut output = None;
        let result = self.with_viewports(|b| {
            b.resize(w, h, 1.)?;
            b.eval("scrollTo({left:0,top:0,behavior:'instant'});true")?;
            output = Some(b.overview_at(opts, [w, h])?);
            Ok(())
        });
        if let Err(e) = result {
            if let Some(o) = output {
                o.shot.release(self)
            }
            return Err(e);
        }
        output.ok_or("no overview".into())
    }
}
