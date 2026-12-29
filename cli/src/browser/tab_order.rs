mod preview;
use super::{
    visual::{Shot, Target},
    *,
};
use serde::Deserialize;

#[derive(Clone, Copy, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Start {
    Current,
    Document,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Options {
    #[serde(skip)]
    pub retain_focus: bool,
    pub steps: usize,
    #[serde(default)]
    pub reverse: bool,
    #[serde(default)]
    pub until_main: bool,
    #[serde(default)]
    pub annotate: bool,
    #[serde(default)]
    pub attention: bool,
    #[serde(default)]
    pub capture_on_effect: bool,
    #[serde(default)]
    pub follow_replacement: bool,
    pub start: Option<Start>,
    pub size: Option<[u32; 2]>,
}

impl Options {
    pub fn capacity(&self) -> Result<usize, String> {
        if !(1..=64).contains(&self.steps) {
            return Err("steps must be 1..64".into());
        }
        if let Some([w, h]) = self.size
            && (w == 0 || h == 0 || w > 8192 || h > 8192 || w * h > 32_000_000)
        {
            return Err("invalid tab_order size".into());
        }
        Ok(self.steps.min(4) * (usize::from(self.annotate) + usize::from(self.capture_on_effect)))
    }
}

fn hints(path: &[Value], reverse: bool) -> Vec<Value> {
    let mut hints = vec![];
    for (i, p) in path.iter().enumerate().skip(1) {
        let prev = &path[i - 1];
        let mut add = |reason| hints.push(json!({"step":i,"reason":reason}));
        if p["domMove"] == (if reverse { "forward" } else { "backward" })
            && p["repeatedFrom"].is_null()
        {
            add("dom-backtrack")
        }
        if p["tabIndex"].as_i64().is_some_and(|x| x > 0) {
            add("positive-tabindex")
        }
        if p["group"].is_string()
            && p["group"] != prev["group"]
            && path[..i - 1].iter().any(|old| old["group"] == p["group"])
        {
            add("group-reentry")
        }
        if p["repeatedFrom"].is_null()
            && prev["segment"] == p["segment"]
            && p["group"] == prev["group"]
            && p["writingMode"] == "horizontal-tb"
            && prev["writingMode"] == p["writingMode"]
            && p["direction"] == prev["direction"]
            && p["composite"].is_null()
            && prev["composite"].is_null()
        {
            let (a, b) = if reverse { (p, prev) } else { (prev, p) };
            if let (Ok(r), Ok(s)) = (
                serde_json::from_value::<[f64; 4]>(a["rect"].clone()),
                serde_json::from_value::<[f64; 4]>(b["rect"].clone()),
            ) && diometra_core::attention::visual_backtrack(r, s, p["direction"] == "rtl")
            {
                add("visual-backtrack")
            }
        }
    }
    hints
}

fn compatible(old: &Value, new: &Value) -> bool {
    let rect = |s: &Value| serde_json::from_value::<[f64; 4]>(s["rect"].clone());
    let (Ok([x, y, w, h]), Ok([left, top, width, height])) = (rect(old), rect(new)) else {
        return false;
    };
    let (cx, cy) = (x + w / 2., y + h / 2.);
    new["documentFocused"] == true
        && w > 0.
        && h > 0.
        && cx >= left
        && cx < left + width
        && cy >= top
        && cy < top + height
        && new["accessibility"]["role"].is_string()
        && ["tag", "tabIndex", "modal", "group", "inMain", "view"]
            .iter()
            .all(|k| old[*k] == new[*k])
}

impl Browser {
    fn tab_sample(&mut self, tracker: &str, retain: bool) -> Answer {
        let probe = "function(){return this.sample()}";
        let mut step = self.on_array(tracker, probe, Value::Null)?;
        if step["node"].is_number() && step["tag"] != "iframe" && step["tag"] != "frame" {
            let mut fields = vec!["accessibility".into(), "geometry".into()];
            if retain {
                fields.extend(
                    [
                        "dom",
                        "identity",
                        "attributes",
                        "control",
                        "visibility",
                        "typography",
                        "contrast",
                    ]
                    .map(String::from),
                );
            }
            let target = self.inspect(Target::Active, &fields)?;
            if self.on_array(tracker, probe, Value::Null)? != step || target.is_null() {
                return Err("focus changed while sampling".into());
            }
            step["accessibility"] = target["accessibility"].clone();
            if retain {
                step["_focus"] = target;
            }
        }
        Ok(step)
    }

    pub fn tab_order(&mut self, opts: &Options) -> Result<(Value, Vec<Shot>), String> {
        opts.capacity()?;
        let Some([w, h]) = opts.size else {
            return self.tab_order_for(opts, None);
        };
        let mut observation = None;
        let reset = self.with_viewports(|b| {
            b.resize(w, h, 1.)?;
            b.eval("scrollTo({left:0,top:0,behavior:'instant'});true")?;
            b.settle()?;
            observation = Some(b.tab_order_for(opts, None));
            Ok(())
        });
        let Some(path) = observation else {
            return Err(reset.err().unwrap_or_else(|| "viewport unavailable".into()));
        };
        let (mut data, shots) = path?;
        data["viewportRestored"] = json!(reset.is_ok());
        if let Err(e) = reset {
            data["restorationError"] = json!(e);
        }
        Ok((data, shots))
    }

    pub(crate) fn tab_order_for(
        &mut self,
        opts: &Options,
        shot: Option<&Shot>,
    ) -> Result<(Value, Vec<Shot>), String> {
        let capacity = opts.capacity()?;
        let expr = format!(
            "{}({})",
            include_str!("tab_order.js").trim(),
            include_str!("../../../probes/path.js").trim()
        );
        let r = self.call(
            "Runtime.evaluate",
            json!({"expression":expr,"timeout":5000}),
        )?;
        let tracker = r["result"]["objectId"]
            .as_str()
            .ok_or("cannot initialize focus path")?;
        let result = (|| {
            if let Some(shot) = shot {
                let linked=self.call("Runtime.callFunctionOn",json!({"objectId":tracker,
                    "functionDeclaration":"function(shot){this.link(shot)}","arguments":[{"objectId":shot.object}]}))?;
                if linked.get("exceptionDetails").is_some() {
                    return Err("cannot link keyboard document".into());
                }
            }
            self.walk_tabs(tracker, opts, capacity)
        })();
        let _ = self.call("Runtime.releaseObject", json!({"objectId":tracker}));
        result
    }

    fn walk_tabs(
        &mut self,
        tracker: &str,
        opts: &Options,
        capacity: usize,
    ) -> Result<(Value, Vec<Shot>), String> {
        let key = if opts.reverse { "Shift+Tab" } else { "Tab" };
        let start = opts
            .start
            .unwrap_or(if opts.size.is_some() && !opts.reverse {
                Start::Document
            } else {
                Start::Current
            });
        if start == Start::Document {
            if self.on_array(tracker, "function(){return this.fromStart()}", Value::Null)? != true {
                return Err("cannot establish document focus origin".into());
            }
            self.settle()?;
        }
        let mut first = self.tab_sample(tracker, opts.retain_focus)?;
        if start == Start::Document
            && (first["node"].is_number()
                || first["documentFocused"] != true
                || first["view"][0].as_f64() != Some(0.)
                || first["view"][1].as_f64() != Some(0.))
        {
            return Err("document focus origin changed before first key".into());
        }
        first["step"] = json!(0);
        let mut path = vec![first];
        let mut shots: Vec<Shot> = Vec::new();
        let mut effect_images = Vec::new();
        let mut summary = preview::Summary::default();
        let mut missing_pairs = Vec::new();
        let mut replacements = Vec::new();
        let mut omitted_effects = Vec::new();
        let mut omitted = Vec::new();
        let mut stop = "limit";
        let mut error = None;
        let mut attempts = 0;
        if opts.until_main && path[0]["inMain"] == true {
            stop = "main";
        }
        for i in 1..=opts.steps {
            if stop == "main" {
                break;
            }
            let previous = &path[i - 1];
            if previous["tag"] == "iframe" || previous["tag"] == "frame" {
                stop = "unsupported-frame";
                break;
            }
            if previous["documentFocused"] == false {
                stop = "focus-left-document";
                break;
            }
            let capture = |browser: &mut Browser| {
                if opts.capture_on_effect && effect_images.len() < 4 {
                    browser
                        .screenshot(&json!({"index":false}))
                        .ok()
                        .inspect(|shot| shot.release(browser))
                } else {
                    None
                }
            };
            // Recheck identity after the before image. Never replay a key.
            let mut before = capture(self);
            let prepare = |browser: &mut Browser, node: &Value| {
                browser
                    .on_array(
                        tracker,
                        "function(node){return this.prepare(node)}",
                        node.clone(),
                    )
                    .ok()
                    == Some(json!(true))
            };
            if !prepare(self, &previous["node"]) {
                stop = "unstable";
                if !opts.follow_replacement
                    || !replacements.is_empty()
                    || !previous["node"].is_number()
                {
                    break;
                }
                if self.settle().is_err() {
                    break;
                }
                let Ok(candidate) = self.on_array(
                    tracker,
                    "function(node){return this.replacement(node)}",
                    previous["node"].clone(),
                ) else {
                    break;
                };
                error = Some(
                    candidate["reason"]
                        .as_str()
                        .unwrap_or("replacement-unstable")
                        .to_owned(),
                );
                let node = candidate["node"].clone();
                if !node.is_number() || path.iter().any(|s| s["node"] == node) {
                    break;
                }
                // The replacement can still be animating. Retry observations
                // only. A second identity change aborts the walk.
                let mut stable = None;
                for attempt in 0..4 {
                    if attempt > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(80));
                    }
                    let Ok(next) = self.tab_sample(tracker, opts.retain_focus) else {
                        continue;
                    };
                    if next["node"] != node || !compatible(previous, &next) {
                        error = Some("replacement-context-changed".into());
                        break;
                    }
                    before = capture(self);
                    if self
                        .on_array(tracker, "function(){return this.sample()}", Value::Null)
                        .is_ok_and(|s| {
                            s["node"] == node
                                && s["view"] == next["view"]
                                && s["rect"] == next["rect"]
                                && s["group"] == next["group"]
                                && s["modal"] == next["modal"]
                        })
                        && prepare(self, &node)
                    {
                        stable = Some(next);
                        break;
                    }
                }
                let Some(next) = stable else {
                    break;
                };
                replacements.push(json!({
                    "afterStep":i-1,"fromNode":previous["node"],"toNode":node,"basis":candidate["basis"],
                    "role":next["accessibility"]["role"],"name":next["accessibility"]["name"],
                    "selector":next["selector"],"rect":next["rect"]
                }));
                error = None;
                stop = "limit";
            }
            attempts = i;
            let mut step = match self
                .send_key(key)
                .and_then(|_| self.tab_sample(tracker, opts.retain_focus))
            {
                Ok(step) => step,
                Err(e) => {
                    error = Some(e);
                    stop = "capture-error";
                    break;
                }
            };
            step["effects"] = self
                .on_array(
                    tracker,
                    "function(args){return this.effects(args[0],args[1])}",
                    json!([step["node"], step["rect"]]),
                )
                .unwrap_or_else(|_| json!({"coverage":"unavailable"}));
            step["step"] = json!(i);
            if step["documentFocused"] == false {
                stop = "focus-left-document";
            } else if !step["node"].is_number() {
                stop = "focus-unobserved";
            } else if step["tag"] == "iframe" || step["tag"] == "frame" {
                stop = "unsupported-frame";
            } else if opts.until_main && step["inMain"] == true {
                stop = "main";
            } else if let Some(start) = path.iter().position(|v| {
                v["node"] == step["node"] && v["activeDescendant"] == step["activeDescendant"]
            }) {
                stop = if step["modal"].is_string()
                    && path[start..].iter().all(|v| v["modal"] == step["modal"])
                {
                    "modal-cycle"
                } else {
                    "repeated-target"
                };
                step["repeatedFrom"] = json!(start);
            }
            let segment = step["segment"].clone();
            let effects = &step["effects"];
            if opts.capture_on_effect
                && (effects["changes"].is_array()
                    || effects["hitTest"]["other"].is_array()
                    || (preview::outside(&step) && !preview::outside(previous)))
            {
                if effect_images.len() >= 4 {
                    omitted_effects.push(i);
                } else {
                    match self.screenshot(&json!({"index":false})) {
                        Ok(mut shot) => {
                            // A later key must never be used to reconstruct an earlier state.
                            let check = self.on_array(
                                tracker,
                                "function(args){return this.effects(args[0],args[1])}",
                                json!([step["node"], step["rect"]]),
                            );
                            let current = self.on_array(
                                tracker,
                                "function(){return this.sample()}",
                                Value::Null,
                            );
                            if check.as_ref() == Ok(effects)
                                && current.is_ok_and(|s| {
                                    s["view"] == step["view"]
                                        && s["node"] == step["node"]
                                        && s["segment"] == segment
                                })
                            {
                                shot.meta["effectStep"] = json!(i);
                                if before
                                    .as_ref()
                                    .is_none_or(|b| summary.add(b, &shot, &step).is_err())
                                {
                                    missing_pairs.push(i);
                                }
                                effect_images.push(shot);
                            } else {
                                shot.release(self);
                                omitted_effects.push(i);
                                stop = "unstable";
                            }
                        }
                        Err(e) => {
                            error = Some(e);
                            omitted_effects.push(i);
                        }
                    }
                }
            }
            if opts.annotate
                && stop != "unstable"
                && step["node"].is_number()
                && !omitted.contains(&segment)
                && !shots.iter().any(|s| s.meta["segment"] == segment)
            {
                if shots.len() < capacity.min(4) {
                    match self.screenshot(&json!({"index":false})) {
                        Ok(mut shot) => {
                            let mut check = step.clone();
                            for k in ["step", "accessibility", "repeatedFrom", "effects", "_focus"]
                            {
                                check.as_object_mut().unwrap().remove(k);
                            }
                            if self
                                .on_array(tracker, "function(){return this.mark()}", Value::Null)
                                .ok()
                                != Some(check)
                            {
                                shot.release(self);
                                path.push(step);
                                stop = "unstable";
                                break;
                            }
                            shot.meta["segment"] = segment;
                            shots.push(shot);
                        }
                        Err(e) => {
                            error = Some(e);
                            omitted.push(segment);
                        }
                    }
                } else {
                    omitted.push(segment);
                }
            }
            path.push(step);
            if stop != "limit" {
                break;
            }
        }
        let mut images = effect_images;
        for mut shot in shots {
            match super::visual_crop::annotate(&shot.png, &path, &shot.meta["segment"]) {
                Ok(png) => {
                    shot.png = png;
                    shot.meta["annotated"] = json!(true);
                    images.push(shot);
                }
                Err(e) => {
                    error = Some(e);
                    omitted.push(shot.meta["segment"].clone());
                    shot.release(self);
                }
            }
        }
        let mut data = json!({"schema":"diometra.tab-order/1","key":key,"start":start,"requested":opts.steps,"attempted":attempts,
            "stop":stop,"coverage":"partial","omittedSegments":omitted,"error":error});
        if opts.capture_on_effect {
            data["omittedEffectSteps"] = json!(omitted_effects);
            if let Err(e) = summary.finish(&mut data) {
                data["previewError"] = json!(e);
            }
            if !missing_pairs.is_empty() {
                data["missingPairs"] = json!(missing_pairs);
            }
        }
        let view = &path[0]["view"];
        data["viewport"] = json!({"x":view[0],"y":view[1],"width":view[2],"height":view[3]});
        data["dpr"] = view[4].clone();
        if opts.attention {
            data["attention"] = json!({"profile":"tab-order/1","items":hints(&path,opts.reverse)});
        }
        let outside: Vec<_> = path
            .iter()
            .filter(|s| preview::outside(s))
            .map(|s| s["step"].clone())
            .collect();
        if !replacements.is_empty() {
            data["replacements"] = json!(replacements);
        }
        if !outside.is_empty() {
            data["offscreenSteps"] = json!(outside);
        }
        data["steps"] = Value::Array(path);
        Ok((data, images))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacement_keeps_the_control_context() {
        let old = json!({"tag":"input","view":[0,0,800,600,1],"rect":[20,10,120,40],"group":"#search","documentFocused":true,"accessibility":{"role":"searchbox"}});
        let mut next = old.clone();
        next["accessibility"]["role"] = json!("combobox");
        assert!(compatible(&old, &next));
        for (key, value) in [
            ("group", json!("#other")),
            ("view", json!([0, 5, 800, 600, 1])),
            ("rect", json!([300, 200, 40, 40])),
            ("modal", json!("#dialog")),
            ("documentFocused", json!(false)),
        ] {
            let mut unrelated = next.clone();
            unrelated[key] = value;
            assert!(!compatible(&old, &unrelated));
        }
    }
}
