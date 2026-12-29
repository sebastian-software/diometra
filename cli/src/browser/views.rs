use super::{visual::Shot, *};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Views {
    pub sizes: Vec<[u32; 2]>,
    #[serde(default)]
    pub full_page: bool,
    #[serde(default)]
    pub hierarchy: bool,
    #[serde(default)]
    pub targets: bool,
    pub dpr: Option<u32>,
    pub scope: Option<String>,
    #[serde(default)]
    pub freeze_css: Vec<String>,
}

impl Views {
    pub fn validate(&self) -> Result<(), String> {
        super::visual::validate_css(&self.freeze_css)?;
        let scale = self.dpr.unwrap_or(1);
        if !(1..=6).contains(&self.sizes.len())
            || !(1..=3).contains(&scale)
            || self.sizes.iter().any(|&[w, h]| {
                !(1..=8192).contains(&w)
                    || !(1..=8192).contains(&h)
                    || w * h * scale * scale > 32_000_000
            })
        {
            return Err(
                "use 1..6 [width,height] pairs (1..8192), DPR 1..3 and at most 32 MP per view"
                    .into(),
            );
        }
        Ok(())
    }
}

impl Browser {
    fn dimensions(&mut self) -> Answer {
        self.eval("[innerWidth,innerHeight,devicePixelRatio,scrollX,scrollY,visualViewport.scale]")
    }

    pub(super) fn settle(&mut self) -> Result<(), String> {
        if self.eval("Promise.race([document.fonts.ready.then(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r(true))))),new Promise(r=>setTimeout(()=>r(false),3000))])")?!=true {
            return Err("viewport did not settle, check fonts and tab visibility".into())
        }
        Ok(())
    }

    pub(super) fn resize(&mut self, w: u32, h: u32, scale: f64) -> Result<(), String> {
        self.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":w,"height":h,"deviceScaleFactor":scale,"mobile":false}),
        )?;
        self.settle()?;
        let size = self.dimensions()?;
        if size[0] != w || size[1] != h || size[2].as_f64() != Some(scale) {
            return Err("viewport emulation did not take effect".into());
        }
        Ok(())
    }

    fn restore(&mut self, s: &Value) -> Result<(), String> {
        self.call("Emulation.clearDeviceMetricsOverride", json!({}))?;
        // Chrome may acknowledge the clear before the renderer applies it.
        // Compare settled dimensions before deciding whether to re-emulate.
        self.settle()?;
        let actual = self.dimensions()?;
        if actual[0] != s[0] || actual[1] != s[1] || actual[2] != s[2] {
            self.resize(
                s[0].as_u64().ok_or("missing width")? as u32,
                s[1].as_u64().ok_or("missing height")? as u32,
                s[2].as_f64().ok_or("missing DPR")?,
            )?;
        }
        self.eval(&format!(
            "scrollTo({{left:{},top:{},behavior:'instant'}});true",
            s[3], s[4]
        ))?;
        self.settle()?;
        if self.dimensions()? != *s {
            return Err("page changed while restoring viewport or scroll".into());
        }
        Ok(())
    }

    pub(super) fn with_viewports<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        let original = self.dimensions()?;
        if original[5] != 1 {
            return Err("pinch zoom unsupported".into());
        }
        self.in_views = true;
        let result = f(self);
        self.in_views = false;
        self.restore(&original)
            .map_err(|e| format!("could not restore original viewport: {e}"))?;
        result
    }

    pub fn at_shot_viewport<T>(
        &mut self,
        shot: &Shot,
        inspect: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        if !shot.is_current_document(self) {
            return Err("document changed, capture a new shot".into());
        }
        let v = &shot.meta["viewport"];
        let dpr = shot.meta["dpr"].as_f64().ok_or("missing DPR")?;
        let width = v["width"].as_u64().ok_or("missing width")? as u32;
        let height = v["height"].as_u64().ok_or("missing height")? as u32;
        let matches = |view: &Value| view["viewport"] == *v && view["dpr"].as_f64() == Some(dpr);
        if matches(&self.inspection_view()?) {
            return inspect(self);
        }
        self.with_viewports(|b| {
            b.resize(width, height, dpr)?;
            b.eval(&format!(
                "scrollTo({{left:{},top:{},behavior:'instant'}});true",
                v["x"], v["y"]
            ))?;
            b.settle()?;
            if !shot.is_current_document(b) || !matches(&b.inspection_view()?) {
                return Err("could not reproduce shot viewport and scroll".into());
            }
            inspect(b)
        })
    }

    pub(super) fn paired_view(
        &mut self,
        [w, h]: [u32; 2],
        scope: &str,
        hierarchy: bool,
        targets: bool,
        screenshot: &Value,
        repeats: bool,
    ) -> Result<(Shot, Value), String> {
        // Discard the whole pair if a font, lazy asset or responsive transition
        // moves boxes during acquisition. Never combine evidence across retries.
        const MAX_ATTEMPTS: usize = 5;
        for attempt in 1..=MAX_ATTEMPTS {
            if attempt > 1 {
                // A carousel transition can span several animation frames.
                // Back off only after evidence of movement. Never replay keys.
                std::thread::sleep(Duration::from_millis(120 << (attempt - 2)));
            }
            self.settle()?;
            let retry = |e: &str| {
                attempt < MAX_ATTEMPTS
                    && (e.starts_with("geometry changed")
                        || e.starts_with("hierarchy changed during capture"))
            };
            let facts = match self.measure_frame(scope, hierarchy, targets, None, repeats) {
                Err(e) if retry(&e) => continue,
                other => other?,
            };
            let mut shot = match self.screenshot(screenshot) {
                Err(e) if retry(&e) => continue,
                other => other?,
            };
            let check = self
                .measure_frame(scope, hierarchy, targets, Some(&shot.object), repeats)
                .and_then(|mut data| {
                    let links = data
                        .as_object_mut()
                        .and_then(|d| d.remove("shotElements"))
                        .ok_or("missing frame references")?;
                    shot.rows =
                        serde_json::from_value(links).map_err(|_| "invalid frame references")?;
                    Ok(data)
                });
            if shot.meta["viewport"]["width"] == w
                && shot.meta["viewport"]["height"] == h
                && facts["viewport"] == json!([w, h])
                && facts["scroll"]
                    == json!([shot.meta["viewport"]["x"], shot.meta["viewport"]["y"]])
                && check.as_ref() == Ok(&facts)
            {
                shot.meta["attempts"] = json!(attempt);
                shot.trace_overflow(self);
                return Ok((shot, facts));
            }
            shot.release(self);
            if let Err(e) = check
                && !retry(&e)
            {
                return Err(e);
            }
        }
        Err(format!(
            "unstable {w}x{h} view after {MAX_ATTEMPTS} attempts"
        ))
    }

    pub fn views(&mut self, options: &Views) -> Result<Vec<(Shot, Value)>, String> {
        self.views_for(options, None)
    }

    // Sample the original node even when it moved outside the shot's index.
    // These are point-in-time hit tests after capture, never evidence of keyboard reachability.
    pub(super) fn target_at_width(&mut self, shot: &Shot, (source, i): (&Shot, usize)) -> Value {
        if !source.same_document(shot) {
            return json!({"status":"differentDocument"});
        }
        let Ok(target) = source.reference(i) else {
            return json!({"status":"invalid"});
        };
        let Ok(sample) = self.inspect(
            target,
            &["geometry", "visibility", "control"].map(String::from),
        ) else {
            return json!({"status":"unavailable"});
        };
        let g = &sample["geometry"];
        let hits = &sample["visibility"];
        let view = &shot.meta["viewport"];
        let (Some(x), Some(y), Some(w), Some(h)) = (
            g["x"].as_f64(),
            g["y"].as_f64(),
            g["width"].as_f64(),
            g["height"].as_f64(),
        ) else {
            return json!({"status":"unavailable"});
        };
        let (vw, vh) = (
            view["width"].as_f64().unwrap_or_default(),
            view["height"].as_f64().unwrap_or_default(),
        );
        let bounds = if w <= 0. || h <= 0. {
            "noBox"
        } else if x >= vw || y >= vh || x + w <= 0. || y + h <= 0. {
            "outside"
        } else if x < 0. || y < 0. || x + w > vw || y + h > vh {
            "partial"
        } else {
            "inside"
        };
        json!({"status":"sameNode","bounds":bounds,"geometry":g,"disabled":sample["control"]["disabled"],
               "hits":hits["self"],"outside":hits["outside"],"solid":hits["solid"],"other":hits["other"],
               "unknown":hits["unknown"],"skipped":hits["skipped"],"truncated":hits["truncated"]})
    }

    pub fn views_for(
        &mut self,
        options: &Views,
        target: Option<(&Shot, usize)>,
    ) -> Result<Vec<(Shot, Value)>, String> {
        options.validate()?;
        let mut results = vec![];
        let run = self.with_viewports(|b| {
            for &[w, h] in &options.sizes {
                b.resize(w, h, options.dpr.unwrap_or(1) as f64)?;
                b.eval("scrollTo({left:0,top:0,behavior:'instant'});true")?;
                let scope = options.scope.as_deref().unwrap_or(":root");
                results.push(b.paired_view(
                    [w, h],
                    scope,
                    options.hierarchy,
                    options.targets,
                    &json!({"fullPage":options.full_page,"freezeCss":options.freeze_css}),
                    false,
                )?);
                if let Some(t) = target {
                    let shot = &mut results.last_mut().unwrap().0;
                    shot.meta["target"] = b.target_at_width(shot, t);
                }
            }
            Ok(())
        });
        if let Err(e) = run {
            for (shot, _) in results {
                shot.release(self)
            }
            return Err(e);
        }
        Ok(results)
    }
}
