mod boundary;
mod outliers;
mod pixels;
mod sheet;
use super::*;
pub use pixels::Raster;
use serde::Deserialize;
pub use sheet::Sheet;

#[derive(PartialEq, Clone, Copy, Deserialize, serde::Serialize)]
pub struct Rect {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub selector: Option<String>,
    pub full_page: Option<bool>,
    pub region: Option<Rect>,
    pub index: Option<bool>,
    #[serde(default)]
    pub freeze_css: Vec<String>,
}

pub struct Shot {
    pub meta: Value,
    pub png: String,
    boxes: Vec<Value>,
    // CDP identities are private. Public refs stay local to each shot.
    epoch: u64,
    nodes: Vec<u64>,
    styles: Vec<Value>,
    pub(super) object: String,
    pub(super) rows: Vec<Option<usize>>,
    group: String,
}

fn inspector() -> String {
    include_str!("inspect.js").replace("/*component*/", include_str!("component.js"))
}

fn finish_contrast(item: &mut Value) {
    if item["contrast"]["status"] != "css-estimate" {
        return;
    }
    let rgb = |k: &str| serde_json::from_value::<[u8; 3]>(item["contrast"][k].clone());
    if let (Ok(fg), Ok(bg)) = (rgb("foreground"), rgb("background")) {
        item["contrast"]["ratio"] = json!(diometra_core::contrast::ratio(fg, bg));
    } else {
        item["contrast"] = json!({"status":"unknown","reason":"unsupported-rgb"});
    }
}

impl Shot {
    pub fn bind_headings(&mut self, measurement: &crate::measurement::Measurement) {
        for (row, lines) in measurement.heading_lines() {
            if let Some(&Some(el)) = self.rows.get(row) {
                self.boxes[el]["headingLines"] = json!(lines);
            }
        }
    }

    pub fn is_current_document(&self, browser: &mut Browser) -> bool {
        let Some((epoch, registry)) = browser.node_registry.clone() else {
            return false;
        };
        self.epoch == epoch
            && browser
                .on_array(
                    &registry,
                    "function(){return this.doc.deref() === document}",
                    Value::Null,
                )
                .is_ok_and(|v| v == true)
    }

    pub fn same_document(&self, other: &Self) -> bool {
        self.epoch != 0 && self.epoch == other.epoch
    }

    pub fn counterpart(&self, index: usize, other: &Self) -> Option<usize> {
        let node = self.nodes.get(index)?;
        if !self.same_document(other) {
            return None;
        }
        other.nodes.iter().position(|v| v == node)
    }

    pub fn headings(&self) -> impl Iterator<Item = usize> + '_ {
        self.boxes
            .iter()
            .enumerate()
            .filter_map(|(i, b)| b.get("headingLines").map(|_| i))
    }

    pub fn heading(&self, index: usize) -> Value {
        let b = &self.boxes[index];
        let size = b["styleId"]
            .as_u64()
            .and_then(|i| self.styles.get(i as usize))
            .map(|s| &s["typography"]["font-size"]);
        let mut row = json!({"tag":b["tag"],"fontSize":size,"lines":b["headingLines"],"width":b["rect"]["width"]});
        if let Some(styles) = b["textRuns"]["styles"].as_array() {
            let mut sizes = Vec::new();
            for run in styles {
                if run["self"].as_u64().unwrap_or(0) > 0 && !sizes.contains(&&run["fontSize"]) {
                    sizes.push(&run["fontSize"]);
                }
            }
            row["sampledTextSizes"] = json!(sizes);
        }
        row
    }

    pub fn accessible_name(&self, index: usize) -> Option<&str> {
        self.boxes.get(index)?["accessibility"]["name"].as_str()
    }

    pub(super) fn freeze_accessibility(&mut self, index: usize, data: Value) {
        if let Some(b) = self.boxes.get_mut(index) {
            b["accessibility"] = data;
        }
    }

    // Field probes already bracket the AX read with two label samples. Keep
    // their semantic result, without shot-local fragments or DOM paths.
    pub(super) fn freeze_labels(&mut self, index: usize, labels: &Value) {
        let ax = &labels["accessible"];
        self.boxes[index]["labels"] = json!({
            "scope":"summary", "comparison":labels["comparison"],
            "accessible":{"name":ax["name"],"role":ax["role"],"ignored":ax["ignored"]}
        });
    }

    pub(super) fn freeze_blockers(&mut self, browser: &mut Browser) {
        let mut ids = Vec::new();
        for b in &self.boxes {
            if let Some(blockers) = b["visibility"]["blockers"].as_array() {
                for blocker in blockers {
                    if let Some(i) = blocker["element"].as_u64()
                        && !ids.contains(&(i as usize))
                        && ids.len() < 12
                    {
                        ids.push(i as usize);
                    }
                }
            }
        }
        // Preserve labels and fields even when their AX role is generic or ignored.
        ids.extend(
            self.boxes
                .iter()
                .enumerate()
                .filter(|(_, b)| b["field"] == true || b["tag"] == "label")
                .take(24)
                .map(|(i, _)| i),
        );
        ids.extend(
            self.boxes
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    b.get("visibility").is_some()
                        && matches!(b["tag"].as_str(), Some("button" | "a"))
                })
                .take(32)
                .map(|(i, _)| i),
        );
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            return;
        }
        let Ok(data) = browser.inspect_refs(
            &self.object,
            &ids,
            &["geometry".into(), "accessibility".into()],
        ) else {
            return;
        };
        for (i, item) in ids
            .into_iter()
            .zip(data["items"].as_array().into_iter().flatten())
        {
            if let Ok(r) = self.geometry(i)
                && serde_json::from_value::<Rect>(item["geometry"].clone()).ok() == Some(r)
            {
                self.boxes[i]["accessibility"] = item["accessibility"].clone();
            }
        }
    }

    pub fn triggers(&self, sid: u64) -> Value {
        let triggers = self
            .boxes
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let kind = b["component"]["kind"].as_str()?;
                (kind == "disclosure" || kind.ends_with("-trigger"))
                    .then(|| json!({"kind":kind,"ref":format!("s{sid}e{i}")}))
            })
            .take(12)
            .collect::<Vec<_>>();
        json!(triggers)
    }

    pub fn component(&self, index: usize) -> Option<&Value> {
        self.boxes.get(index)?.get("component")
    }

    pub fn overview_evidence(&self, sid: u64, reading: &Value) -> Value {
        let mut hints = vec![];
        let mut sampled = 0;
        let mut smallest = f64::INFINITY;
        let mut lowest = f64::INFINITY;
        let mut normal = f64::INFINITY;
        let mut summary = json!({});
        for (i, b) in self.boxes.iter().enumerate() {
            let v = &b["visibility"];
            if !v.is_object() {
                continue;
            }
            sampled += 1;
            // Grouped runs can pool hits across descendants. Use only a
            // direct owner's own hit sample for the two extrema.
            for run in b["textRuns"]["styles"].as_array().into_iter().flatten() {
                if run["firstElement"] != i || run["ownerHit"] != true {
                    continue;
                }
                let Some(size) = run["fontSize"]
                    .as_str()
                    .and_then(|s| s.strip_suffix("px"))
                    .and_then(|s| s.parse::<f64>().ok())
                else {
                    continue;
                };
                if size < smallest {
                    smallest = size;
                    summary["smallestText"] = json!({"ref":format!("s{sid}e{i}"),"px":size});
                }
                if let Some(style) = b["styleId"]
                    .as_u64()
                    .and_then(|n| self.styles.get(n as usize))
                    && let Some(ratio) = style["contrast"]["ratio"].as_f64()
                {
                    let r = &b["rect"];
                    let context = || {
                        json!({"ref":format!("s{sid}e{i}"),"px":size,"ratio":(ratio*100.).round()/100.,
                        "text":b["excerpt"],"inViewport":true,"rect":[r["x"].as_f64().unwrap_or_default()-self.meta["viewport"]["x"].as_f64().unwrap_or_default(),r["y"].as_f64().unwrap_or_default()-self.meta["viewport"]["y"].as_f64().unwrap_or_default(),r["width"],r["height"]],
                        "fg":style["contrast"]["foreground"],"bg":style["contrast"]["background"]})
                    };
                    let weight = run["fontWeight"]
                        .as_str()
                        .and_then(|s| s.parse::<u16>().ok());
                    if size < 24.
                        && (size < 56. / 3. || weight.is_some_and(|w| w < 700))
                        && ratio < normal
                    {
                        normal = ratio;
                        summary["lowestNormalTextContrast"] = context();
                    }
                    if ratio >= lowest {
                        continue;
                    }
                    lowest = ratio;
                    summary["lowestCssContrast"] = context();
                }
            }
            let heading = b.get("headingLines").is_some();
            let solid = v["solid"].as_u64().unwrap_or(0);
            let other = v["other"].as_u64().unwrap_or(0);
            let details = if heading {
                self.heading(i)
            } else {
                Value::Null
            };
            let mismatch = details["sampledTextSizes"]
                .as_array()
                .is_some_and(|sizes| sizes.iter().any(|s| s != &details["fontSize"]));
            let control = b["field"] == true || matches!(b["tag"].as_str(), Some("button" | "a"));
            let possible_blocker = (heading && (solid > 0 || other > 0)) || (control && solid > 0);
            if !mismatch && !possible_blocker {
                continue;
            }
            let mut row = json!({"ref":format!("s{sid}e{i}"),"tag":b["tag"]});
            if heading {
                row["heading"] = details;
            }
            if possible_blocker {
                row["otherHits"] = json!(other);
                row["solidHits"] = json!(solid);
                row["selfHits"] = v["self"].clone();
                if let Some(id) = v["blockers"][0]["element"].as_u64() {
                    row["blockerRef"] = json!(format!("s{sid}e{id}"));
                    if let Some(ax) = self
                        .boxes
                        .get(id as usize)
                        .and_then(|b| b.get("accessibility"))
                    {
                        row["blockerRole"] = ax["role"].clone();
                    }
                }
            }
            hints.push((!heading, row));
        }
        // Below the fold there is no screenshot hit test. Keep row identity
        // and explicit viewport evidence instead of fabricating a shot ref.
        if reading["sampled"].is_number() {
            summary["offscreenSampled"] = reading["sampled"].clone();
        }
        for item in reading["offscreen"].as_array().into_iter().flatten() {
            let rgb = |k: &str| serde_json::from_value::<[u8; 3]>(item[k].clone()).ok();
            let (Some(fg), Some(bg), Some(px)) = (rgb("fg"), rgb("bg"), item["px"].as_f64()) else {
                continue;
            };
            let ratio = diometra_core::contrast::ratio(fg, bg);
            let mut context = item.clone();
            context["ratio"] = json!((ratio * 100.).round() / 100.);
            context.as_object_mut().unwrap().remove("weight");
            if ratio < normal
                && px < 24.
                && (px < 56. / 3. || item["weight"].as_f64().is_some_and(|w| w < 700.))
            {
                normal = ratio;
                summary["lowestNormalTextContrast"] = context.clone();
            }
            if ratio < lowest {
                lowest = ratio;
                summary["lowestCssContrast"] = context;
            }
        }
        hints.sort_by_key(|r| r.0);
        summary["sampled"] = json!(sampled);
        summary["total"] = json!(hints.len());
        summary["items"] = json!(hints.iter().take(3).map(|p| &p.1).collect::<Vec<_>>());
        summary
    }

    pub fn row_element(&self, row: &Value) -> Option<usize> {
        self.rows
            .get(usize::try_from(row.as_u64()?).ok()?)
            .copied()
            .flatten()
    }

    fn pixels(&self, index: usize) -> Result<Rect, String> {
        let b = self
            .boxes
            .get(index)
            .ok_or("unknown element for this shot")?;
        let r: Rect = serde_json::from_value(b["rect"].clone()).map_err(|_| "invalid element")?;
        self.project(r)
    }

    fn project(&self, r: Rect) -> Result<Rect, String> {
        let c: Rect =
            serde_json::from_value(self.meta["clip"].clone()).map_err(|_| "invalid clip")?;
        let w = self.meta["width"].as_f64().ok_or("missing width")?;
        let h = self.meta["height"].as_f64().ok_or("missing height")?;
        let x = ((r.x - c.x) * w / c.width).floor().max(0.);
        let y = ((r.y - c.y) * h / c.height).floor().max(0.);
        let width = ((r.x + r.width - c.x) * w / c.width).ceil().min(w) - x;
        let height = ((r.y + r.height - c.y) * h / c.height).ceil().min(h) - y;
        if width <= 0. || height <= 0. {
            return Err("element outside image".into());
        }
        Ok(Rect {
            x,
            y,
            width,
            height,
        })
    }

    pub fn marked(&self, elements: &[usize]) -> Result<String, String> {
        let rects = elements
            .iter()
            .map(|&i| self.pixels(i))
            .collect::<Result<Vec<_>, _>>()?;
        super::visual_crop::mark(&self.png, &rects, self.meta["dpr"].as_f64().unwrap_or(1.))
    }

    pub fn detail(&self, index: usize, padding: Option<u64>) -> Answer {
        let mut r = self.pixels(index)?;
        let dpr = self.meta["dpr"].as_f64().unwrap_or(1.);
        let x = (r.x - padding.unwrap_or(128) as f64 * dpr).floor().max(0.);
        let y = (r.y - padding.unwrap_or(80) as f64 * dpr).floor().max(0.);
        let width = (r.x + r.width + padding.unwrap_or(128) as f64 * dpr)
            .ceil()
            .min(self.meta["width"].as_f64().unwrap())
            - x;
        let height = (r.y + r.height + padding.unwrap_or(80) as f64 * dpr)
            .ceil()
            .min(self.meta["height"].as_f64().unwrap())
            - y;
        let mut result = self.crop(&json!(Rect {
            x,
            y,
            width,
            height
        }))?;
        if padding == Some(0) {
            return Ok(result);
        }
        r.x -= x;
        r.y -= y;
        result["pngBase64"] = json!(super::visual_crop::mark(
            result["pngBase64"].as_str().ok_or("missing crop")?,
            &[r],
            dpr
        )?);
        result["marker"] = json!(1);
        Ok(result)
    }

    pub fn crop(&self, region: &Value) -> Answer {
        let mut area: Rect =
            serde_json::from_value(region.clone()).map_err(|_| "invalid pixel region")?;
        let view = Rect {
            x: 0.,
            y: 0.,
            width: self.meta["width"].as_f64().unwrap(),
            height: self.meta["height"].as_f64().unwrap(),
        };
        if area.x < 0.
            || area.y < 0.
            || area.width < 1.
            || area.height < 1.
            || area.x + area.width > view.width
            || area.y + area.height > view.height
        {
            return Err("crop outside original image pixels".into());
        }
        let png = super::visual_crop::crop(&self.png, view, &mut area, 1.)?;
        Ok(json!({"schema":"diometra.crop/1","sourcePixels":area,"pngBase64":png}))
    }
    pub fn export(self) -> Value {
        let mut v = self.meta;
        v["pngBase64"] = Value::String(self.png);
        v
    }
    pub fn locate(&self, x: f64, y: f64) -> Answer {
        if self.meta["indexed"] != true {
            return Err("screenshot has no spatial index".into());
        }
        let width = self.meta["width"].as_f64().unwrap();
        let height = self.meta["height"].as_f64().unwrap();
        if !(0.0..width).contains(&x) || !(0.0..height).contains(&y) {
            return Err("point outside image pixels".into());
        }
        let c: Rect =
            serde_json::from_value(self.meta["clip"].clone()).map_err(|_| "invalid clip")?;
        let (px, py) = (c.x + x * c.width / width, c.y + y * c.height / height);
        let mut hits = vec![];
        for (i, b) in self.boxes.iter().enumerate() {
            let r: Rect = serde_json::from_value(b["rect"].clone())
                .map_err(|_| "invalid indexed rectangle")?;
            if (r.x..r.x + r.width).contains(&px) && (r.y..r.y + r.height).contains(&py) {
                let mut hit = b.clone();
                for field in [
                    "excerpt",
                    "styleId",
                    "visibility",
                    "textRuns",
                    "accessibility",
                    "parentIndex",
                    "otherInk",
                    "inkFragments",
                    "structure",
                    "control",
                ] {
                    hit.as_object_mut().unwrap().remove(field);
                }
                hit["element"] = json!(i);
                hits.push(hit)
            }
        }
        hits.sort_by_key(|h| std::cmp::Reverse(h["depth"].as_u64()));
        Ok(json!({"basis":"frozenBounds","pageCss":{"x":px,"y":py},"candidates":hits}))
    }
    pub(super) fn geometry(&self, index: usize) -> Result<Rect, String> {
        let b = self
            .boxes
            .get(index)
            .ok_or("unknown element for this shot")?;
        let mut r: Rect =
            serde_json::from_value(b["rect"].clone()).map_err(|_| "invalid spatial index")?;
        r.x -= self.meta["viewport"]["x"]
            .as_f64()
            .ok_or("invalid viewport")?;
        r.y -= self.meta["viewport"]["y"]
            .as_f64()
            .ok_or("invalid viewport")?;
        Ok(r)
    }

    /// Return only evidence stored alongside this image, even after navigation.
    pub fn other_ink(&self, index: usize) -> impl Iterator<Item = u64> + '_ {
        self.boxes
            .get(index)
            .and_then(|b| b["otherInk"].as_array())
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
    }

    pub fn frozen(&self, index: usize, fields: &[String]) -> Answer {
        self.frozen_with(index, fields, &Raster::default())
    }

    pub fn frozen_with(&self, index: usize, fields: &[String], raster: &Raster) -> Answer {
        let b = self
            .boxes
            .get(index)
            .ok_or("unknown element for this shot")?;
        let style = b["styleId"]
            .as_u64()
            .and_then(|i| self.styles.get(i as usize));
        let viewport = &self.meta["viewport"];
        let mut data = json!({"tag":b["tag"]});
        let mut unavailable = vec![];
        for field in fields {
            if field == "geometry" {
                // The spatial index uses document CSS pixels. Match live inspect's
                // viewport coordinates, including when a region has its own origin.
                data["geometry"] = json!(self.geometry(index)?);
            } else if matches!(field.as_str(), "dom" | "attributes" | "identity")
                && !b["structure"][field].is_null()
            {
                data[field] = b["structure"][field].clone();
            } else if field == "component"
                || (matches!(
                    field.as_str(),
                    "visibility" | "textRuns" | "accessibility" | "labels" | "control"
                ) && !b[field].is_null())
            {
                data[field] = b[field].clone();
            } else if field == "layout"
                && let Some(p) = b["parentIndex"].as_u64()
            {
                let parent = &self.boxes[p as usize];
                let css = parent["styleId"]
                    .as_u64()
                    .and_then(|id| self.styles.get(id as usize))
                    .map(|style| &style["css"]);
                let mut layout = json!({"scope":"parent","parent":{"element":p,"tag":parent["tag"],"rect":self.geometry(p as usize)?}});
                for key in ["display", "float", "position"] {
                    if let Some(value) = css.and_then(|c| c.get(key)) {
                        layout["parent"]["style"][key] = value.clone();
                    }
                }
                data["layout"] = layout;
            } else if field == "pixelContrast" {
                let mut boxes = Vec::new();
                let mut fragments = Vec::new();
                for fragment in b["inkFragments"].as_array().into_iter().flatten() {
                    let start = boxes.len();
                    for rect in fragment["rects"].as_array().into_iter().flatten() {
                        let r: Rect = serde_json::from_value(rect.clone())
                            .map_err(|_| "invalid text rectangle")?;
                        boxes.push(self.project(r)?);
                    }
                    fragments.push(json!({"text":fragment["text"],"sourcePixels":&boxes[start..]}));
                }
                let area = if boxes.is_empty() {
                    self.pixels(index)?
                } else {
                    let mut area = boxes[0];
                    for r in &boxes[1..] {
                        let right = (area.x + area.width).max(r.x + r.width);
                        let bottom = (area.y + area.height).max(r.y + r.height);
                        area.x = area.x.min(r.x);
                        area.y = area.y.min(r.y);
                        area.width = right - area.x;
                        area.height = bottom - area.y;
                    }
                    area
                };
                data[field] = raster.contrast(
                    &self.png,
                    area,
                    style.map_or(&Value::Null, |s| &s["contrast"]),
                    &boxes,
                )?;
                if boxes.is_empty() {
                    data[field]["textEvidence"] = json!("unattributed");
                    data[field]["warning"] =
                        json!("Box sample only. No text range supports a text contrast claim.");
                    data[field]["basis"] = json!("element-box");
                } else {
                    data[field]["basis"] = json!("text-ranges");
                    let text = fragments
                        .iter()
                        .filter_map(|f| f["text"].as_str())
                        .flat_map(str::chars);
                    if text.clone().any(char::is_alphanumeric) {
                        data[field]["textEvidence"] = json!("text");
                    } else {
                        data[field]["textEvidence"] = json!("symbols-only");
                        data[field]["warning"] = json!(
                            "Only symbols or punctuation. Do not attribute this ratio to adjacent words."
                        );
                    }
                    data[field]["fragments"] = json!(fragments);
                }
                // Only expose a top-level ratio when the sampled ranges contain
                // letters or numbers. Keep box/symbol measurements separately.
                if data[field]["textEvidence"] != "text" {
                    let key = if boxes.is_empty() {
                        "boxSample"
                    } else {
                        "symbolSample"
                    };
                    let mut sample = json!({});
                    for k in ["ratio", "cssRatio"] {
                        if let Some(value) = data[field].as_object_mut().unwrap().remove(k) {
                            sample[k] = value;
                        }
                    }
                    if sample.get("ratio").is_some() || sample.get("cssRatio").is_some() {
                        data[field][key] = sample;
                    }
                }
                if b["otherInk"].is_array() {
                    data[field]["scope"] = json!("own-color-only");
                }
            } else if field == "contrast"
                && let Some(v) = style.and_then(|s| s.get("contrast"))
            {
                data["contrast"] = v.clone();
            } else if field == "typography"
                && let Some(s) = style
            {
                data["typography"] = s["typography"].clone();
            } else if let Some(name) = field.strip_prefix("css:")
                && let Some(value) =
                    style.and_then(|s| s["css"].get(name).or_else(|| s["typography"].get(name)))
            {
                data["css"][name] = value.clone();
            } else {
                unavailable.push(field);
            }
        }
        Ok(
            json!({"source":"snapshot","data":data,"unavailable":unavailable,
            "viewport":viewport,"dpr":self.meta["dpr"],"observedAtMs":self.meta["observedAtMs"]}),
        )
    }
    pub(super) fn fields(&self) -> impl Iterator<Item = usize> + '_ {
        self.boxes
            .iter()
            .enumerate()
            .filter_map(|(i, b)| (b["field"] == true).then_some(i))
    }

    pub fn row_reference(&self, row: &Value) -> Result<Target, String> {
        let index = row
            .as_u64()
            .and_then(|i| usize::try_from(i).ok())
            .filter(|&i| i < self.rows.len())
            .ok_or("unknown row for this measurement")?;
        Ok(Target::Row(self.object.clone(), index))
    }

    pub fn reference(&self, index: usize) -> Result<Target, String> {
        if index >= self.boxes.len() {
            return Err("unknown element for this shot".into());
        }
        Ok(Target::Shot(self.object.clone(), index))
    }
    pub fn release(&self, browser: &mut Browser) {
        let _ = browser.call(
            "Runtime.releaseObjectGroup",
            json!({"objectGroup":self.group}),
        );
    }
}

pub enum Target {
    Active,
    Selector(String),
    Shot(String, usize),
    Row(String, usize),
    Note(u64),
}

impl Browser {
    pub fn screenshot(&mut self, options: &Value) -> Result<Shot, String> {
        let o: Options =
            serde_json::from_value(options.clone()).map_err(|_| "invalid screenshot options")?;
        validate_css(&o.freeze_css)?;
        if o.index == Some(false) && !o.freeze_css.is_empty() {
            return Err("freezeCss needs an indexed screenshot".into());
        }
        if o.selector.is_some() as u8
            + o.region.is_some() as u8
            + o.full_page.unwrap_or(false) as u8
            > 1
            || o.selector.as_deref() == Some("")
        {
            return Err("choose viewport, fullPage, region or one selector".into());
        }
        let group = format!("diometra-shot-{}", self.id);
        let result = self.take_shot(options, o.index.unwrap_or(true), &group);
        if result.is_err() {
            let _ = self.call("Runtime.releaseObjectGroup", json!({"objectGroup":group}));
        }
        result
    }
    // Keep a single private WeakMap in the renderer, outside the per-shot
    // object groups. A fresh execution context starts a new identity epoch.
    fn indexed_frame(&mut self, frame: &str) -> Result<(u64, Value), String> {
        for attempt in 0..2 {
            if self.node_registry.is_none() {
                let r = self.call(
                    "Runtime.evaluate",
                    json!({
                        "expression":"({ids:new WeakMap(),next:0,doc:new WeakRef(document)})",
                        "objectGroup":"diometra-identities"
                    }),
                )?;
                let id = r["result"]["objectId"]
                    .as_str()
                    .ok_or("missing node registry")?;
                self.node_registry = Some((self.id, id.to_owned()));
            }
            let (epoch, registry) = self.node_registry.as_ref().unwrap();
            let epoch = *epoch;
            let response = self.call(
                "Runtime.callFunctionOn",
                json!({
                    "objectId":frame, "arguments":[{"objectId":registry}],
                    "functionDeclaration":include_str!("identify.js"),
                    "returnByValue":true, "timeout":5000
                }),
            );
            match response {
                Ok(mut r) if r["result"]["value"].is_object() => {
                    return Ok((epoch, r["result"]["value"].take()));
                }
                Ok(r) if r["exceptionDetails"].is_object() => {
                    return Err("geometry changed during screenshot identification".into());
                }
                Err(e) if attempt == 1 || e != "CDP failed at Runtime.callFunctionOn" => {
                    return Err(e);
                }
                _ => {
                    // Navigation can invalidate the old handle between captures.
                    self.node_registry = None;
                }
            }
        }
        Err("could not identify screenshot document".into())
    }

    fn take_shot(&mut self, options: &Value, indexed: bool, group: &str) -> Result<Shot, String> {
        let js = format!(
            "{}({options},{},{})",
            include_str!("frame.js").trim(),
            include_str!("../../../probes/select.js").trim(),
            inspector()
        );
        let observed_at = observed_at_ms();
        let reply = self.call(
            "Runtime.evaluate",
            json!({"expression":js,"objectGroup":group,"timeout":5000}),
        )?;
        let object = reply["result"]["objectId"]
            .as_str()
            .filter(|_| reply.get("exceptionDetails").is_none())
            .ok_or("frame failed, check selector and pinch zoom")?
            .to_owned();
        let (epoch, mut data) = if indexed {
            self.indexed_frame(&object)?
        } else {
            (
                0,
                self.on_array(&object, "function(){return this.data}", Value::Null)?,
            )
        };
        let nodes: Vec<u64> = if indexed {
            serde_json::from_value(data["nodes"].take()).map_err(|_| "invalid node index")?
        } else {
            vec![]
        };
        let mut clip: Rect =
            serde_json::from_value(data["clip"].clone()).map_err(|_| "missing image clip")?;
        let dpr = data["dpr"].as_f64().ok_or("missing device scale")?;
        if clip.x < 0.
            || clip.y < 0.
            || clip.width < 1.
            || clip.height < 1.
            || clip.width * clip.height * dpr * dpr > 32_000_000.
        {
            return Err("invalid or oversized crop, use a smaller visible region".into());
        }
        let viewport: Rect =
            serde_json::from_value(data["viewport"].clone()).map_err(|_| "invalid viewport")?;
        let within = clip.x >= viewport.x
            && clip.y >= viewport.y
            && clip.x + clip.width <= viewport.x + viewport.width
            && clip.y + clip.height <= viewport.y + viewport.height;
        let capture = |b: &mut Browser| {
            let mut params = json!({"format":"png","fromSurface":true});
            if !within {
                params["clip"] = json!(clip);
                params["clip"]["scale"] = json!(1);
                params["captureBeyondViewport"] = json!(true);
            }
            b.call("Page.captureScreenshot", params)
        };
        // A clip beyond the viewport can otherwise reset another CDP session's emulation.
        let mut image = if within || self.in_views {
            capture(self)?
        } else {
            self.with_viewports(|b| {
                b.resize(viewport.width as u32, viewport.height as u32, dpr)?;
                capture(b)
            })?
        };
        // Chrome may acknowledge an offscreen raster before restoring its
        // temporary surface size. Validate the index after the next paint.
        if !within && self.in_views {
            self.settle()?;
        }
        if self.on_array(&object, "function(){return this.check()}", Value::Null)? != true {
            return Err("geometry changed during screenshot, retry when stable".into());
        }
        let Value::String(png) = image["data"].take() else {
            return Err("missing PNG".into());
        };
        let (w, h) = super::visual_crop::dimensions(&png)?;
        let expected = (
            (viewport.width * dpr).round() as u32,
            (viewport.height * dpr).round() as u32,
        );
        let png = if within && (clip != viewport || (w, h) != expected) {
            // Chrome can pad a narrow view to the native window's minimum width.
            // Only trim a horizontal surplus when the other axis confirms the scale.
            if h != expected.1 || w < expected.0 {
                return Err("unexpected viewport raster, use views".into());
            }
            super::visual_crop::crop(&png, viewport, &mut clip, dpr)?
        } else {
            png
        };
        let (width, height) = super::visual_crop::dimensions(&png)?;
        if width.abs_diff((clip.width * dpr).round() as u32) > 1
            || height.abs_diff((clip.height * dpr).round() as u32) > 1
        {
            return Err("raster dimensions disagree with clip and device scale".into());
        }
        let Value::Array(boxes) = data["boxes"].take() else {
            return Err("invalid spatial index".into());
        };
        let Value::Array(mut styles) = data["styles"].take() else {
            return Err("invalid snapshot styles".into());
        };
        for style in &mut styles {
            finish_contrast(style);
        }
        let mut meta = json!({"observedAtMs":observed_at,"schema":"diometra.screenshot/1","width":width,"height":height,"clip":clip,
            "viewport":data["viewport"],"overflowXPx":data["overflowX"],"dpr":dpr,"indexed":indexed,"elements":boxes.len(),"pointUnit":"image-px"});
        if data["overflow"].is_object() {
            meta["overflowX"] = outliers::overflow(
                data["overflow"].take(),
                data["overflowX"].as_f64().unwrap_or_default(),
            );
        }
        if nodes.len() != boxes.len() {
            return Err("inconsistent node index".into());
        }
        Ok(Shot {
            epoch,
            nodes,
            meta,
            png,
            boxes,
            styles,
            rows: vec![],
            object,
            group: group.into(),
        })
    }
    pub fn inspection_view(&mut self) -> Answer {
        self.eval("({viewport:{x:visualViewport.pageLeft,y:visualViewport.pageTop,width:innerWidth,height:innerHeight},dpr:devicePixelRatio})")
    }
    pub fn inspect(&mut self, target: Target, fields: &[String]) -> Answer {
        validate_fields(fields)?;
        if fields.iter().any(|f| f == "pixelContrast") {
            return Err("pixelContrast requires a frozen screenshot reference".into());
        }
        let active = matches!(target, Target::Active);
        let reply = match target {
            Target::Active=>self.call("Runtime.evaluate",json!({"expression":"(()=>{let a=document.activeElement;while(a?.shadowRoot?.activeElement)a=a.shadowRoot.activeElement;return a?.matches(':focus')?a:null})()"}))?,
            Target::Selector(sel) => {
                let js = format!(
                    "(list=>list.length===1 ? list[0]:list.length)({}({}))",
                    include_str!("../../../probes/select.js").trim(),
                    json!(sel)
                );
                let reply = self.call("Runtime.evaluate", json!({"expression":js,"timeout":4000}))?;
                if let Some(n) = reply["result"]["value"].as_u64().filter(|n| *n > 1) {
                    return Err(format!("selector matched {n} elements. Use limit for multiple matches or refine the selector"));
                }
                reply
            }
            Target::Row(object,index) => self.call("Runtime.callFunctionOn",json!({
                "objectId":object,"functionDeclaration":"function(i){return this.rowRefs[i]?.deref()}",
                "arguments":[{"value":index}]
            }))?,
            Target::Shot(object, index) => {
                let params = json!({
                    "objectId":object,
                    "functionDeclaration":"function(i){return this.refs[i]?.deref()}",
                    "arguments":[{"value":index}]
                });
                self.call("Runtime.callFunctionOn", params)
                    .map_err(|_| "shot document no longer available")?
            }
            Target::Note(id) => {
                let js = format!("window[Symbol.for('diometra.review.1')]?.element({id})");
                self.call("Runtime.evaluate", json!({"expression":js}))?
            }
        };
        if active && reply["result"]["subtype"] == "null" {
            return Ok(Value::Null);
        }
        let object = reply["result"]["objectId"]
            .as_str()
            .filter(|_| reply["result"]["subtype"] == "node")
            .ok_or("missing, ambiguous or detached target")?;
        let result = self.measure(object, fields);
        let _ = self.call("Runtime.releaseObject", json!({"objectId":object}));
        result
    }
    pub fn inspect_refs(&mut self, shot: &str, indices: &[usize], fields: &[String]) -> Answer {
        let group = format!("diometra-refs-{}", self.id);
        let reply=self.call("Runtime.callFunctionOn",json!({
            "objectId":shot,"objectGroup":group,"timeout":4000,
            "functionDeclaration":"function(ids){return Object.assign(ids.map(i=>this.refs[i]?.deref()), {matched:ids.length})}",
            "arguments":[{"value":indices}]
        }))?;
        self.inspect_list(reply, group, fields, true)
    }

    pub fn inspect_many(&mut self, selector: &str, fields: &[String], limit: usize) -> Answer {
        validate_fields(fields)?;
        if !(1..=50).contains(&limit) {
            return Err("limit must be 1..50".into());
        }
        self.selector_list(selector, fields, limit, true)
    }

    pub(super) fn inspect_batch(
        &mut self,
        selector: &str,
        fields: &[String],
        limit: usize,
    ) -> Answer {
        self.selector_list(selector, fields, limit, false)
    }

    fn selector_list(
        &mut self,
        selector: &str,
        fields: &[String],
        limit: usize,
        partial: bool,
    ) -> Answer {
        let group = format!("diometra-list-{}", self.id);
        let expression = format!(
            "(list=>Object.assign(list.slice(0,{limit}),{{matched:list.length}}))({}({}))",
            include_str!("../../../probes/select.js").trim(),
            json!(selector)
        );
        let reply = self.call(
            "Runtime.evaluate",
            json!({"expression":expression,"objectGroup":group,"timeout":4000}),
        )?;
        self.inspect_list(reply, group, fields, partial)
    }

    fn inspect_list(
        &mut self,
        reply: Value,
        group: String,
        fields: &[String],
        partial: bool,
    ) -> Answer {
        let result = reply["result"]["objectId"]
            .as_str()
            .filter(|_| reply.get("exceptionDetails").is_none())
            .ok_or("invalid selector or reference list".to_string())
            .and_then(|object| match self.measure_many(object, fields) {
                Err(_) if partial => self.salvage_list(object, fields),
                result => result,
            });
        self.call("Runtime.releaseObjectGroup", json!({"objectGroup":group}))?;
        result
    }

    // Slow path for a changing page. The array still holds the original node
    // handles. Never rerun a selector or replace a missing node by its ordinal.
    fn salvage_list(&mut self, object: &str, fields: &[String]) -> Answer {
        let counts = self.on_array(
            object,
            "function(){return [this.length,this.matched]}",
            Value::Null,
        )?;
        let count = counts[0]
            .as_u64()
            .filter(|n| *n <= 50)
            .ok_or("invalid batch size")? as usize;
        if count > 5
            && fields
                .iter()
                .any(|f| matches!(f.as_str(), "labels" | "labels:attention"))
        {
            return Err("live labels support up to five targets per batch. Split refs into sets of five or use limit=5 with a selector".into());
        }
        let handles = self.call(
            "Runtime.getProperties",
            json!({"objectId":object,"ownProperties":true}),
        )?;
        let mut ids = vec![None; count];
        for prop in handles["result"].as_array().ok_or("missing handles")? {
            if let Some(i) = prop["name"].as_str().and_then(|s| s.parse::<usize>().ok())
                && i < count
            {
                ids[i] = prop["value"]["objectId"].as_str();
            }
        }
        let mut items = Vec::with_capacity(count);
        let mut failed = 0;
        for id in ids {
            let item = id
                .ok_or_else(|| "detached element".to_owned())
                .and_then(|id| self.measure(id, fields));
            items.push(match item {
                Ok(data) => data,
                Err(e) => {
                    failed += 1;
                    let reason = if e.contains("detached") {
                        "detached"
                    } else {
                        "measurement-unavailable"
                    };
                    json!({"error":reason,"unavailable":fields})
                }
            });
        }
        // Losing the document or transport invalidates the batch as a whole.
        self.on_array(object, "function(){return this.length}", Value::Null)?;
        Ok(
            json!({"items":items,"matched":counts[1],"truncated":counts[1].as_u64().unwrap_or_default()>count as u64,
            "failed":failed,"measured":count-failed,"resampled":true}),
        )
    }

    fn measure_many(&mut self, object: &str, fields: &[String]) -> Answer {
        let code = format!(
            "function(fields){{const read={};return {{matched:this.matched,items:this.map(el=>el && read.call(el,fields))}}}}",
            inspector()
        );
        let mut data = self.on_array(object, &code, json!(fields))?;
        let items = data["items"].as_array_mut().ok_or("missing measurements")?;
        for item in &mut *items {
            finish_contrast(item);
        }
        let count = items.len();
        if items.iter().any(|i| !i.is_object()) {
            return Err("element detached while measuring".into());
        }
        let fonts = fields.iter().any(|f| f == "fonts");
        let accessibility = fields.iter().any(|f| f == "accessibility");
        let labels = fields
            .iter()
            .any(|f| matches!(f.as_str(), "labels" | "labels:attention"));
        if labels && count > 5 {
            return Err("live labels support up to five targets per batch. Split refs into sets of five or use limit=5 with a selector".into());
        }
        if (fonts || accessibility || labels) && count > 0 {
            self.call("DOM.getDocument", json!({"depth":0}))?;
            let properties = self.call(
                "Runtime.getProperties",
                json!({"objectId":object,"ownProperties":true}),
            )?;
            let mut requests = vec![Value::Null; count];
            for property in properties["result"].as_array().ok_or("missing handles")? {
                if let Some(i) = property["name"]
                    .as_str()
                    .and_then(|n| n.parse::<usize>().ok())
                    && let Some(request) = requests.get_mut(i)
                {
                    *request = json!({"objectId":property["value"]["objectId"]});
                }
            }
            // Reuse the single-target path, including the second label sample
            // surrounding the AX read. All handles belong to the list group.
            if labels {
                for (item, request) in items.iter_mut().zip(&requests) {
                    *item = self.measure(
                        request["objectId"].as_str().ok_or("missing label target")?,
                        fields,
                    )?;
                }
            } else {
                // Do not queue thousands of CDP replies while waiting for the first.
                let mut ids = Vec::with_capacity(count);
                for chunk in requests.chunks(50) {
                    ids.extend(self.batch("DOM.requestNode", chunk.to_vec())?);
                }
                if fonts {
                    let fonts = self.batch("CSS.getPlatformFontsForNode", ids.clone())?;
                    for (item, mut f) in items.iter_mut().zip(fonts) {
                        item["fonts"] = f["fonts"].take()
                    }
                }
                if accessibility {
                    for (rows, chunk) in items.chunks_mut(50).zip(ids.chunks(50)) {
                        let requests = chunk
                            .iter()
                            .map(|n| json!({"nodeId":n["nodeId"],"fetchRelatives":false}))
                            .collect();
                        let trees = self.batch("Accessibility.getPartialAXTree", requests)?;
                        for (item, tree) in rows.iter_mut().zip(trees) {
                            Self::save_ax(item, &tree["nodes"][0]);
                        }
                    }
                }
            }
            if self.on_array(
                object,
                "function(){return this.every(el=>el.isConnected && el.ownerDocument===document)}",
                Value::Null,
            )? != true
            {
                return Err("element detached during batch lookup".into());
            }
        }
        data["truncated"] = json!(data["matched"].as_u64().unwrap_or_default() > count as u64);
        Ok(data)
    }

    fn save_ax(item: &mut Value, a: &Value) {
        let mut v =
            json!({"name":a["name"]["value"],"role":a["role"]["value"],"ignored":a["ignored"]});
        if a["role"]["value"] == "heading" {
            v["level"] = json!(super::hierarchy::level(a));
        }
        v["domRole"] = item
            .as_object_mut()
            .unwrap()
            .remove("domRole")
            .unwrap_or(Value::Null);
        if a["ignored"] == true {
            v["ignoredReasons"] = json!(
                a["ignoredReasons"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|reason| reason["name"].as_str())
                    .take(12)
                    .collect::<Vec<_>>()
            );
        }
        item["accessibility"] = v;
    }

    fn measure(&mut self, object: &str, fields: &[String]) -> Answer {
        let mut measured = self.on_array(object, &inspector(), json!(fields))?;
        if !measured.is_object() {
            return Err("detached element, take a new screenshot".into());
        }
        let traces: Vec<_> = fields
            .iter()
            .filter_map(|s| s.strip_prefix("trace:"))
            .collect();
        let wants = |field: &str| fields.iter().any(|f| f == field);
        let labels = wants("labels") || wants("labels:attention");
        if wants("fonts") || wants("accessibility") || labels || !traces.is_empty() {
            self.call("DOM.getDocument", json!({"depth":0}))?;
            let node = self.call("DOM.requestNode", json!({"objectId":object}))?;
            if wants("fonts") {
                measured["fonts"] =
                    self.call("CSS.getPlatformFontsForNode", node.clone())?["fonts"].take();
            }
            if wants("accessibility") || labels {
                let evidence = if labels {
                    Some(self.label_evidence(object)?)
                } else {
                    None
                };
                let ax = self.call(
                    "Accessibility.getPartialAXTree",
                    json!({"nodeId":node["nodeId"],"fetchRelatives":false}),
                )?;
                let a = &ax["nodes"][0];
                if let Some(first) = evidence {
                    if self.label_evidence(object)? != first {
                        return Err("label evidence changed during inspection".into());
                    }
                    measured["labels"] = super::labels::finish(first, a, wants("labels:attention"));
                }
                if wants("accessibility") {
                    Self::save_ax(&mut measured, a);
                }
            }
            if !traces.is_empty() {
                self.reset_maps();
                let matched = self.call("CSS.getMatchedStylesForNode", node)?;
                let mut evidence = css::collect(&matched);
                self.sources(&mut evidence);
                let args = Self::context_args(&evidence, &matched, false);
                let probe = format!(
                    "function(args){{const read={};return read(this,...args)}}",
                    include_str!("../css/context.js").trim()
                );
                let captured = self.on_array(object, &probe, args)?;
                Self::merge(&mut evidence, captured)?;
                self.validate(std::slice::from_mut(&mut evidence))?;
                for name in traces {
                    measured["trace"][name] = evidence.trace(name, false)["resolution"].take()
                }
            }
            if self.on_array(
                object,
                "function(){return this.isConnected && this.ownerDocument===document}",
                Value::Null,
            )? != true
            {
                return Err("detached during inspection".into());
            }
        }
        finish_contrast(&mut measured);
        Ok(measured)
    }
}

pub fn observed_at_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub(super) fn validate_css(names: &[String]) -> Result<(), String> {
    if names.len() > 16
        || names.iter().any(|name| {
            name.is_empty()
                || name.len() > 128
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        })
    {
        return Err("freezeCss expects up to 16 CSS property names".into());
    }
    Ok(())
}

pub fn validate_fields(fields: &[String]) -> Result<(), String> {
    if fields.is_empty() || fields.len() > 32 {
        return Err("request 1..32 fields".into());
    }
    for f in fields {
        if !matches!(
            f.as_str(),
            "geometry"
                | "layout"
                | "contrast"
                | "pixelContrast"
                | "dom"
                | "attributes"
                | "identity"
                | "control"
                | "visibility"
                | "component"
                | "textRuns"
                | "typography"
                | "lines"
                | "fonts"
                | "accessibility"
                | "labels"
                | "labels:attention"
        ) && !f
            .strip_prefix("css:")
            .or_else(|| f.strip_prefix("trace:"))
            .is_some_and(|p| {
                !p.is_empty()
                    && p.chars()
                        .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
            })
        {
            let suggestion = |name: &str| match name {
                "text" | "content" => "textRuns".to_owned(),
                "fontSize" | "headingLines" | "font" => "typography".to_owned(),
                "aria" | "role" | "name" => "accessibility".to_owned(),
                "css" | "color" | "style" => "css:color".to_owned(),
                "rect" | "bounds" | "size" => "geometry".to_owned(),
                _ => name.to_owned(),
            };
            let retry: Vec<_> = fields.iter().map(|name| suggestion(name)).collect();
            let hint = if retry != fields && validate_fields(&retry).is_ok() {
                format!("try fields={} (suggested alternatives)", json!(retry))
            } else {
                "choose geometry, layout, dom, identity, attributes, control, accessibility, labels, component, visibility, typography, textRuns, contrast, pixelContrast (snapshot), fonts, lines, css:property or trace:property".into()
            };
            return Err(format!("unknown inspection field {f}, {hint}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suggest_inspection_fields_without_silently_substituting() {
        let fields = ["text", "css", "role", "fontSize", "control"].map(str::to_owned);
        let err = validate_fields(&fields).unwrap_err();
        assert!(err.contains(r#"["textRuns","css:color","accessibility","typography","control"]"#));
        assert!(validate_fields(&["pixelContrast".into(), "control".into()]).is_ok());
    }
    #[test]
    fn transform_uses_actual_image_size_and_scrolled_crop() {
        let mut shot = Shot {
            meta: json!({"width":400,"height":200,"indexed":true,"clip":{"x":14,"y":82,"width":200,"height":100}}),
            png: String::new(),
            object: String::new(),
            rows: vec![],
            epoch: 0,
            nodes: vec![],
            group: String::new(),
            styles: vec![],
            boxes: vec![
                json!({"depth":1,"rect":{"x":0,"y":0,"width":300,"height":500}}),
                json!({"depth":2,"rect":{"x":24,"y":102,"width":10,"height":5}}),
            ],
        };
        let r = shot.locate(20., 40.).unwrap();
        assert_eq!(r["pageCss"], json!({"x":24.0,"y":102.0}));
        assert_eq!(r["candidates"][0]["element"], 1);
        assert_eq!(
            shot.locate(40., 40.).unwrap()["candidates"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert!(shot.locate(400., 0.).is_err() && shot.locate(-1., 0.).is_err());
        assert!(shot.reference(2).is_err());
        shot.meta["indexed"] = json!(false);
        assert!(shot.locate(0., 0.).is_err());
    }
    #[test]
    fn frozen_geometry_uses_scroll_not_crop_or_dpr() {
        let shot = Shot {
            meta: json!({"viewport":{"x":14,"y":82,"width":200,"height":100},
                "clip":{"x":24,"y":100},"dpr":2,"observedAtMs":1234}),
            png: String::new(),
            object: String::new(),
            rows: vec![],
            epoch: 0,
            nodes: vec![],
            group: String::new(),
            styles: vec![
                json!({"typography":{"font-size":"32px","font-weight":"400"},
                "css":{"color":"red"}}),
            ],
            boxes: vec![
                json!({"tag":"h1","rect":{"x":25.5,"y":79,"width":60,"height":50},"styleId":0}),
                json!({"tag":"p","styleId":null}),
            ],
        };
        let v = shot
            .frozen(
                0,
                &["geometry", "css:font-size", "css:color", "fonts"].map(String::from),
            )
            .unwrap();
        assert_eq!(
            v["data"]["geometry"],
            json!({"x":11.5,"y":-3.0,"width":60.0,"height":50.0})
        );
        assert_eq!(v["data"]["css"], json!({"font-size":"32px","color":"red"}));
        assert!(v["data"].get("typography").is_none());
        assert_eq!(v["unavailable"], json!(["fonts"]));
        let absent = shot.frozen(1, &["typography".into()]).unwrap();
        assert_eq!(absent["unavailable"], json!(["typography"]));
        assert!(shot.frozen(2, &["geometry".into()]).is_err());
    }
    #[test]
    fn field_names_are_explicit() {
        assert!(
            validate_fields(&[
                "fonts".into(),
                "trace:--title".into(),
                "css:font-size".into()
            ])
            .is_ok()
        );
        for v in [
            vec![],
            vec!["css:".into()],
            vec!["all".into()],
            vec!["fonts".into(); 33],
        ] {
            assert!(validate_fields(&v).is_err());
        }
    }
}
