//! One paired image and measurement, followed by bounded live probes.
//! Active keyboard traversal is always last and requires an explicit budget.
use super::{tab_order, visual::Shot, *};
use crate::measurement::Measurement;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Media {
    color_scheme: Option<String>,
    reduced_motion: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub size: Option<[u32; 2]>,
    media: Option<Media>,
    #[serde(default)]
    hierarchy: bool,
    #[serde(skip)]
    compact: bool,
    pub tab_steps: Option<usize>,
    #[serde(default)]
    pub annotate: bool,
}

impl Options {
    pub fn for_review(size: Option<[u32; 2]>) -> Self {
        Self {
            size,
            compact: true,
            annotate: true,
            ..Default::default()
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if let Some([w, h]) = self.size
            && (!(1..=8192).contains(&w) || !(1..=8192).contains(&h) || w * h > 32_000_000)
        {
            return Err("invalid overview size".into());
        }
        if let Some(media) = &self.media {
            if self.tab_steps.is_some() {
                return Err("use media and tabSteps in separate overviews".into());
            }
            if (media.color_scheme.is_none() && media.reduced_motion.is_none())
                || !matches!(media.color_scheme.as_deref(), None | Some("dark" | "light"))
                || !matches!(
                    media.reduced_motion.as_deref(),
                    None | Some("reduce" | "no-preference")
                )
            {
                return Err(
                    "media needs colorScheme (dark/light) or reducedMotion (reduce/no-preference)"
                        .into(),
                );
            }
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
    pub document_groups: Value,
}

pub(super) fn short(value: &Value) -> Value {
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
                let mut facts = json!({"beforeGroup":f["beforeGroup"],"beforeContentGap":f["beforeContentGap"],"headingBottomRule":f["headingBottomRule"],"headingToBody":f["headingToBody"],"relation":f["relation"]});
                for key in ["following", "inlineAction"] {
                    if f[key]["tag"].is_string() {
                        facts[key] =
                            json!({"tag":short(&f[key]["tag"]), "inline":f[key]["inline"]});
                    }
                }
                facts
            }
            Some("wrapping") => {
                json!({"lines":f["lines"],"fontSize":f["fontSize"],"width":f["width"]})
            }
            Some("hierarchy") => json!({"comparison":f["comparison"],"peerRect":f["peer"]["rect"]}),
            Some("targets") => {
                let example = &f["examples"][0];
                json!({"intersectionCount":f["intersectionCount"],"peerRect":example["peer"]["rect"],
                    "spacing":example["spacing"]})
            }
            _ => json!({"selfHits":f["selfHits"],"samples":f["inViewportSamples"]}),
        };
        let peer = match item["topic"].as_str() {
            Some("targets") => &f["examples"][0]["peer"]["id"],
            Some("hierarchy") => &f["peer"]["id"],
            _ => &Value::Null,
        };
        let mut compact = json!({"id":row["id"],"tag":row["tag"],"rect":row["rect"],"facts":facts});
        if !peer.is_null() {
            compact["peerId"] = peer.clone();
        }
        item["evidence"] = compact;
    }
    Ok(hints)
}

fn step_effect(step: &Value) -> Option<Value> {
    let effects = &step["effects"];
    let hits = &effects["hitTest"];
    let changes = effects["changes"].as_array().map_or(0, Vec::len) as u64
        + effects["omitted"].as_u64().unwrap_or(0);
    if changes == 0
        && !effects["coverage"].is_string()
        && !hits["other"].is_array()
        && hits["tested"] != 0
    {
        return None;
    }
    let mut summary = json!({"step":step["step"],"changes":changes,"first":effects["changes"][0],
        "hits":hits["hits"],"tested":hits["tested"],"other":hits["other"][0],"coverage":effects["coverage"]});
    summary.as_object_mut()?.retain(|_, v| !v.is_null());
    Some(summary)
}

pub fn keyboard(path: &Value) -> Value {
    let stops: Vec<_> = path["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["node"].is_number())
        .map(|s| {
            json!({"step":s["step"],"name":short(&s["accessibility"]["name"]),
            "rect":s["rect"],"segment":s["segment"],"role":s["accessibility"]["role"],
            "focusVisible":s["focusVisible"],"element":s["shotElement"]})
        })
        .collect();
    let reason = path["reason"]
        .as_str()
        .or_else(|| path["error"].as_str())
        .map(|s| s.chars().take(160).collect::<String>());
    let mut result = json!({"coverage":path["coverage"],"stop":path["stop"],"attempted":path["attempted"],
        "stops":stops,"attention":path["attention"],"isolation":path["isolation"],"reason":reason});
    for key in ["viewport", "dpr", "viewportRestored", "offscreenSteps"] {
        if let Some(value) = path.get(key) {
            result[key] = value.clone();
        }
    }
    let effects: Vec<_> = path["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(step_effect)
        .collect();
    if !effects.is_empty() {
        result["effects"] = json!(&effects[..effects.len().min(3)]);
        if effects.len() > 3 {
            result["omittedEffects"] = json!(effects.len() - 3);
        }
    }
    if matches!(
        path["stop"].as_str(),
        Some("focus-unobserved" | "focus-left-document")
    ) && let Some(last) = path["steps"].as_array().and_then(|s| s.last())
    {
        result["lastSample"] = json!({"documentFocused":last["documentFocused"],
            "activeElement":last["activeElement"],"previousNodeDetached":last["previousNodeDetached"]});
    }
    result
}

pub fn link_stops(keyboard: &mut Value, sid: u64) {
    if let Some(stops) = keyboard["stops"].as_array_mut() {
        for stop in stops {
            if let Some(index) = stop
                .as_object_mut()
                .unwrap()
                .remove("element")
                .and_then(|v| v.as_u64())
            {
                stop["ref"] = json!(format!("s{sid}e{index}"));
            }
        }
    }
}

impl Browser {
    fn field_overview(&mut self, shot: &mut Shot, limit: usize) -> Value {
        let mut items = Vec::new();
        let count = shot.fields().count();
        let elements: Vec<_> = shot.fields().take(limit).collect();
        for element in elements {
            let result = shot
                .reference(element)
                .and_then(|target| self.inspect(target, &["labels:attention".into()]));
            match result {
                Ok(data) => {
                    let l = &data["labels"];
                    shot.freeze_labels(element, l);
                    let name = &l["accessible"]["name"];
                    let mut field = json!({"element":element,"name":short(name),
                        "role":l["accessible"]["role"],"visibleLabel":short(&l["comparison"]["text"]),
                        "nameStatus":match name.as_str() {Some(s) if s.trim().is_empty()=>"empty",Some(_)=>"present",None=>"unknown"},
                        "labelComparison":l["comparison"]["status"],"status":l["comparison"]["status"],"attention":l["attention"]["items"]});
                    if let Some(basis) = l["comparison"].get("basis") {
                        field["labelBasis"] = basis.clone();
                    }
                    if let Some(label) = l["candidates"]
                        .as_array()
                        .and_then(|list| list.iter().find(|c| c["kind"] == "label"))
                    {
                        if matches!(
                            field["labelComparison"].as_str(),
                            Some("mismatch" | "unknown")
                        ) && let Some(parts) = label["segments"].as_array()
                        {
                            field["segments"]=json!(parts.iter().take(6).map(|p|json!({"text":short(&p["text"]),"visibility":p["visibility"]})).collect::<Vec<_>>());
                            if parts.len() > 6 {
                                field["segmentsOmitted"] = json!(parts.len() - 6);
                            }
                        }
                        field["associatedLabel"] =
                            json!({"text":short(&label["text"]),"visibility":label["visibility"]});
                    }
                    items.push(field);
                }
                Err(_) => items.push(json!({"element":element,"status":"unavailable"})),
            }
        }
        json!({"source":"live","profile":"labels/2","candidates":count,"omitted":count-items.len(),"items":items})
    }

    fn overview_at(&mut self, opts: &Options, size: [u32; 2]) -> Result<Overview, String> {
        let (mut shot, mut raw) = self.paired_view(size, ":root", opts.hierarchy, true,
            &json!({"freezeCss":["position","z-index","display","float","overflow","clip-path","background-color","padding","margin"]}),true)?;
        let repeats = super::families::summarize(&mut raw, &shot);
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
        shot.freeze_blockers(self);
        let mut document_groups = json!({});
        self.discover(&shot, &mut document_groups);
        repeats.attach(&mut digest, &mut document_groups);
        let styles = shot.style_outliers();
        if styles["observed"] != 0 {
            digest["styleOutliers"] = styles["observed"].clone();
        }
        document_groups["styleOutliers"] = styles;
        digest["document"] = self
            .document_summary(&mut shot, &mut document_groups)
            .unwrap_or_else(|_| json!({"status":"unavailable"}));
        for item in document_groups["unnamedControls"]["items"]
            .as_array_mut()
            .into_iter()
            .flatten()
        {
            if let Some(r) = item["row"]
                .as_u64()
                .and_then(|id| measurement.row_reference(id as usize))
            {
                item["selector"] = r["selector"].clone();
                item["rect"] = r["rect"].clone();
            }
        }
        let rows: Vec<_> = digest["document"]["unnamedExamples"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| v["row"].clone())
            .collect();
        if let Ok(mut reading) =
            self.on_array(&shot.object, include_str!("reading.js"), json!(rows))
        {
            for (item, ctx) in digest
                .pointer_mut("/document/unnamedExamples")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
                .zip(reading["controls"].as_array().into_iter().flatten())
            {
                if let Some(obj) = ctx.as_object() {
                    item.as_object_mut().unwrap().extend(obj.clone());
                }
            }
            document_groups["prose"] = reading["prose"].take();
            digest["reading"] = reading;
        }
        digest["fields"] = self.field_overview(&mut shot, if opts.compact { 5 } else { 6 });
        let mut path = None;
        if let Some(steps) = opts.tab_steps {
            let options = tab_order::Options {
                steps,
                reverse: false,
                until_main: false,
                attention: true,
                annotate: false,
                ..Default::default()
            };
            match self.review_tabs(&options, &shot, opts.size.is_some()) {
                Ok(data) => {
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
            document_groups,
        })
    }

    pub fn overview(&mut self, opts: &Options) -> Result<Overview, String> {
        let Some(media) = &opts.media else {
            return self.overview_size(opts);
        };
        let preferences = "({colorScheme:matchMedia('(prefers-color-scheme: dark)').matches?'dark':'light',reducedMotion:matchMedia('(prefers-reduced-motion: reduce)').matches?'reduce':'no-preference'})";
        let before = self.eval(preferences)?;
        let mut features = vec![];
        let mut requested = before.clone();
        for (key, name, value) in [
            ("colorScheme", "prefers-color-scheme", &media.color_scheme),
            (
                "reducedMotion",
                "prefers-reduced-motion",
                &media.reduced_motion,
            ),
        ] {
            if let Some(value) = value {
                features.push(json!({"name":name,"value":value}));
                requested[key] = json!(value);
            }
        }
        let result = (|| {
            self.call("Emulation.setEmulatedMedia", json!({"features":features}))?;
            self.settle()?;
            if self.eval(preferences)? != requested {
                return Err("media emulation did not take effect".to_owned());
            }
            self.overview_size(opts)
        })();
        let reset = self
            .call("Emulation.setEmulatedMedia", json!({"features":[]}))
            .and_then(|_| self.settle())
            .and_then(|_| self.eval(preferences));
        if reset.as_ref() != Ok(&before) {
            if let Ok(o) = result {
                o.shot.release(self);
            }
            return Err("could not verify media restoration, discard the disposable tab".into());
        }
        let mut output = result?;
        let evidence = json!({"before":before,"observed":requested,"restored":true});
        output.digest["media"] = evidence.clone();
        output.shot.meta["media"] = evidence;
        Ok(output)
    }

    fn overview_size(&mut self, opts: &Options) -> Result<Overview, String> {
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

// Return the exact index order used for painting. Row IDs from the
// measurement are never accepted as image element IDs.
pub fn link(digest: &mut Value, shot: &Shot, sid: u64, opts: &Options) -> Vec<usize> {
    digest["attempts"] = shot.meta["attempts"].clone();
    digest["overflowXPx"] = shot.meta["overflowXPx"].clone();
    if let Some(scan) = shot.meta.get("overflowX") {
        digest["overflowX"] = scan.clone();
    }
    let reading = digest
        .as_object_mut()
        .unwrap()
        .remove("reading")
        .unwrap_or(Value::Null);
    digest["presentation"] = shot.overview_evidence(sid, &reading);
    link_stops(&mut digest["keyboard"], sid);
    let mid = digest["measurementId"].clone();
    let mut marks = Vec::new();
    let mut bind = |item: &mut Value, el: usize| {
        item["ref"] = json!(format!("s{sid}e{el}"));
        if opts.annotate {
            let i = marks.iter().position(|&n| n == el).unwrap_or_else(|| {
                marks.push(el);
                marks.len() - 1
            });
            item["marker"] = json!(i + 1);
        }
    };
    for item in digest["layout"]["items"].as_array_mut().unwrap() {
        item["report"] =
            json!({"measurementId":mid,"instrument":item["topic"],"row":item["evidence"]["id"]});
        if let Some(el) = shot.row_element(&item["evidence"]["id"]) {
            bind(item, el);
        }
        if let Some(el) = shot.row_element(&item["evidence"]["peerId"]) {
            item["peerRef"] = json!(format!("s{sid}e{el}"));
        }
    }
    for field in digest["fields"]["items"].as_array_mut().unwrap() {
        if let Some(el) = field["element"].as_u64() {
            bind(field, el as usize);
            if let Ok(r) = shot.geometry(el as usize) {
                field["controlRect"] = json!([r.x, r.y, r.width, r.height]);
            }
        }
    }
    digest["markers"] = json!(marks.len());
    // Supply real, copyable arguments. Keep choices with the agent.
    if let Some(item) = digest["layout"]["items"]
        .as_array()
        .and_then(|list| list.iter().find(|i| i["ref"].is_string()))
    {
        digest["examples"] = json!({"crop":{"ref":item["ref"]}});
    }
    if let Some(field) = digest["fields"]["items"]
        .as_array()
        .and_then(|list| list.first())
    {
        digest["examples"]["inspect"] = if opts.size.is_some() {
            json!({"ref":field["ref"],"fields":["geometry"]})
        } else {
            json!({"ref":field["ref"],"fields":["geometry","labels"],"source":"live"})
        };
    }
    digest["guide"] = json!(
        "Blue numbers identify elements. Verify the exact ref before a finding. controlRect excludes any extra label area. Unknown labelComparison is inconclusive. For spacing use ref and peerRef. Report measured gaps. Spacing circles are guides. Hit area overlap is unknown. Check inline exceptions."
    );
    marks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_summary_keeps_capture_errors() {
        let path =
            json!({"stop":"capture-error","error":"focus changed while sampling","steps":[]});
        assert_eq!(keyboard(&path)["reason"], "focus changed while sampling");
    }
}
