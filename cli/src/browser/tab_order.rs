use super::{
    visual::{Shot, Target},
    *,
};
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Options {
    pub steps: usize,
    #[serde(default)]
    pub reverse: bool,
    #[serde(default)]
    pub until_main: bool,
    #[serde(default)]
    pub annotate: bool,
    #[serde(default)]
    pub attention: bool,
}

impl Options {
    pub fn capacity(&self) -> Result<usize, String> {
        if !(1..=64).contains(&self.steps) {
            return Err("steps must be 1..64".into());
        }
        Ok(if self.annotate { self.steps.min(4) } else { 0 })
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

impl Browser {
    fn tab_sample(&mut self, tracker: &str) -> Answer {
        let probe = "function(){return this.sample()}";
        let mut step = self.on_array(tracker, probe, Value::Null)?;
        if step["node"].is_number() && step["tag"] != "iframe" && step["tag"] != "frame" {
            let target =
                self.inspect(Target::Active, &["accessibility".into(), "geometry".into()])?;
            if self.on_array(tracker, probe, Value::Null)? != step || target.is_null() {
                return Err("focus changed while sampling".into());
            }
            step["accessibility"] = target["accessibility"].clone();
        }
        Ok(step)
    }

    pub fn tab_order(&mut self, opts: &Options) -> Result<(Value, Vec<Shot>), String> {
        self.tab_order_for(opts, None)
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
        let mut first = self.tab_sample(tracker)?;
        first["step"] = json!(0);
        let mut path = vec![first];
        let mut shots: Vec<Shot> = Vec::new();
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
            if self
                .on_array(
                    tracker,
                    "function(node){return this.prepare(node)}",
                    previous["node"].clone(),
                )
                .ok()
                != Some(json!(true))
            {
                stop = "unstable";
                break;
            }
            attempts = i;
            let mut step = match self.send_key(key).and_then(|_| self.tab_sample(tracker)) {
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
            if opts.annotate
                && step["node"].is_number()
                && !omitted.contains(&segment)
                && !shots.iter().any(|s| s.meta["segment"] == segment)
            {
                if shots.len() < capacity {
                    match self.screenshot(&json!({"index":false})) {
                        Ok(mut shot) => {
                            let mut check = step.clone();
                            for k in ["step", "accessibility", "repeatedFrom", "effects"] {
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
        let mut images = vec![];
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
        let mut data = json!({"schema":"diometra.tab-order/1","key":key,"requested":opts.steps,"attempted":attempts,
            "stop":stop,"coverage":"partial","omittedSegments":omitted,"error":error});
        if opts.attention {
            data["attention"] = json!({"profile":"tab-order/1","items":hints(&path,opts.reverse)});
        }
        data["steps"] = Value::Array(path);
        Ok((data, images))
    }
}
