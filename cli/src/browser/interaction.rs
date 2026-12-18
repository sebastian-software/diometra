use super::{
    visual::{Shot, Target},
    *,
};
use crate::measurement::{Measurement, Query, reading::Heading};

impl Browser {
    pub fn wrap_trial(&mut self, selector: &str, hints: bool) -> Answer {
        let mut v = self.eval(&format!(
            "{}({},{},{})",
            include_str!("trial.js").trim(),
            json!(selector),
            include_str!("../../../probes/select.js").trim(),
            include_str!("../../../probes/heading.js").trim()
        ))?;
        let mut result =
            json!({"schema":"diometra.wrap-trial/1","selector":selector,"variants":{}});
        let mut counts = [None; 4];
        for (i, key) in ["original", "smaller", "wider", "both"].iter().enumerate() {
            let h: Heading = serde_json::from_value(v[key].take())
                .map_err(|_| "expected one visible heading")?;
            counts[i] = h.lines().map(|l| l.len());
            result["variants"][key] = h.report();
        }
        if hints {
            result["attention"] = json!(diometra_core::attention::trial(counts))
        }
        Ok(result)
    }

    fn focus_sample(&mut self, hints: bool) -> Result<Shot, String> {
        let m = Measurement::decode(self.measure_scope(":root")?)?;
        let page = m.query(Query {
            instrument: Some("focus".into()),
            group: Some("active".into()),
            ..Default::default()
        })?;
        let fields = [
            "geometry",
            "accessibility",
            "css:outline",
            "css:box-shadow",
            "css:opacity",
        ]
        .map(String::from);
        let target = self.inspect(Target::Active, &fields)?;
        let mut shot = self.screenshot(&json!({}))?;
        shot.meta["focus"] = json!({"active":page["items"][0],"inspection":target});
        if hints {
            shot.meta["focus"]["attention"] = m.attention(&["focus".into()], 5)?["items"].take();
            if !target.is_null() && shot.meta["focus"]["active"].is_null() {
                shot.meta["focus"]["attention"] =
                    json!([{"topic":"focus","reason":"active-outside-measured-boxes"}])
            }
        }
        Ok(shot)
    }

    pub(super) fn send_key(&mut self, key: &str) -> Result<(), String> {
        let (name, code, modifiers) = match key {
            "Tab" => ("Tab", 9, 0),
            "Shift+Tab" => ("Tab", 9, 8),
            "Escape" => ("Escape", 27, 0),
            "ArrowLeft" => ("ArrowLeft", 37, 0),
            "ArrowUp" => ("ArrowUp", 38, 0),
            "ArrowRight" => ("ArrowRight", 39, 0),
            "ArrowDown" => ("ArrowDown", 40, 0),
            _ => return Err("unsupported focus key".into()),
        };
        for kind in ["rawKeyDown", "keyUp"] {
            self.call(
                "Input.dispatchKeyEvent",
                json!({"type":kind,"key":name,"code":name,"modifiers":modifiers,
                "windowsVirtualKeyCode":code}),
            )?;
        }
        self.settle()
    }

    pub fn focus_step(
        &mut self,
        key: Option<&str>,
        hints: bool,
    ) -> Result<(Vec<Shot>, Value), String> {
        let mut shots = vec![self.focus_sample(hints)?];
        let mut meta = json!({"schema":"diometra.focus/1","key":key});
        if let Some(key) = key {
            let comparison = (|| -> Answer {
                self.send_key(key)?;
                shots.push(self.focus_sample(hints)?);
                if shots[0].meta["viewport"] != shots[1].meta["viewport"] {
                    return Ok(json!({"status":"viewport-changed"}));
                }
                super::visual_crop::difference(&shots[0].png, &shots[1].png)
            })();
            match comparison {
                Ok(delta) => {
                    if hints
                        && delta["changedPixels"] == 0
                        && shots[0].meta["focus"]["active"]["selector"]
                            != shots[1].meta["focus"]["active"]["selector"]
                    {
                        meta["attention"] =
                            json!([{"topic":"focus","reason":"focus-moved-without-pixel-change"}])
                    }
                    meta["difference"] = delta
                }
                Err(e) => {
                    for s in shots {
                        s.release(self)
                    }
                    return Err(e);
                }
            }
        }
        Ok((shots, meta))
    }
}
