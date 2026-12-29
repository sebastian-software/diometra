//! A short tool list for open reviews. Pixels precede any keyboard interaction.
use super::{Record, State};
use crate::browser::{overview, tab_order};
use serde_json::{Value, json};

pub(super) const FOLLOW_UP: &[&str] = &[
    "observe",
    "crop",
    "locate",
    "inspect",
    "compare",
    "read",
    "report",
    "attention",
    "release",
];

#[derive(Clone, Copy)]
pub enum Review {
    Observe,
    Responsive,
    Keyboard,
    ResponsiveKeyboard,
    Interactive,
}

impl Review {
    pub(super) fn allows_resize(self) -> bool {
        matches!(self, Self::Responsive | Self::ResponsiveKeyboard)
    }

    pub(super) fn permits(self, name: &str) -> bool {
        (matches!(self, Self::Interactive)
            && (name == "exercise" || (name == "state_review" && super::state_review::enabled())))
            || FOLLOW_UP.contains(&name)
            || (self.allows_resize() && matches!(name, "boundary" | "screenshot"))
    }

    pub fn from_flag(flag: &str) -> Option<Self> {
        match flag {
            "--review=interactive" => Some(Self::Interactive),
            "--review" => Some(Self::Observe),
            "--review=responsive" => Some(Self::Responsive),
            "--review=keyboard" => Some(Self::Keyboard),
            "--review=responsive-keyboard" => Some(Self::ResponsiveKeyboard),
            _ => None,
        }
    }

    pub(super) fn catalog(self, list: &mut Value) {
        let entries = list["tools"].as_array_mut().expect("tool array");
        entries.retain(|t| self.permits(t["name"].as_str().unwrap_or_default()));
        if let Some(tool) = entries.iter_mut().find(|t| t["name"] == "screenshot") {
            tool["description"] = json!(
                "New full-page PNG of current tab without element indexing. Large pages may exceed image limits."
            );
            tool["inputSchema"] = json!({"type":"object","properties":{"fullPage":{"type":"boolean","enum":[true]},"index":{"type":"boolean","enum":[false]}},"required":["fullPage","index"],"additionalProperties":false});
        }
        if matches!(self, Self::Interactive) {
            if super::state_review::enabled() {
                entries.push(super::state_review::tool());
            }
            entries.push(json!({"name":"exercise","description":"Authorized disposable test pages only. Send one click to a disclosure, dialog or popover trigger or hover a tooltip trigger. This can run application handlers. Optional tabSteps probes a native modal after the returned screenshot. Use the returned triggers for fresh refs after layout changes. Never retry input automatically.",
                "inputSchema":{"type":"object","properties":{"ref":{"type":"string","pattern":"^s[0-9]+e[0-9]+$"},"action":{"type":"string","enum":["click","hover"]},"tabSteps":{"type":"integer","minimum":1,"maximum":5}},"required":["ref","action"],"additionalProperties":false}}));
        }
        // Review snapshots never run the optional hierarchy probe.
        for tool in entries.iter_mut() {
            let path = match tool["name"].as_str() {
                Some("attention") => "/inputSchema/properties/topics/items/enum",
                Some("report") => "/inputSchema/properties/instrument/enum",
                _ => continue,
            };
            if let Some(values) = tool.pointer_mut(path).and_then(Value::as_array_mut) {
                values.retain(|v| v != "hierarchy");
            }
        }
        if !self.allows_resize()
            && let Some(tool) = entries.iter_mut().find(|t| t["name"] == "inspect")
        {
            tool["inputSchema"]["properties"]
                .as_object_mut()
                .unwrap()
                .remove("atShotViewport");
        }
        if !self.allows_resize()
            && let Some(crop) = entries.iter_mut().find(|t| t["name"] == "crop")
        {
            crop["inputSchema"]["properties"]
                .as_object_mut()
                .unwrap()
                .remove("liveRow");
            crop["description"] = json!(
                "Frozen pixels only. Use ref with optional padding (0..512 CSS px, 0 unmarked) or shotId with region in original PNG pixels."
            );
        }
        let action = match self {
            Self::Interactive => {
                "Current view only. Exercise is separate and requires explicit permission for each target."
            }
            Self::Observe => "Current view only. No resize or keys.",
            Self::Responsive => "Temporarily resize for a second view. No keys.",
            Self::Keyboard => {
                "Current view, then real Tab keys. Set tabSteps (1–32, default 5) and optionally untilMain."
            }
            Self::ResponsiveKeyboard => {
                "Temporarily resize for a second view, restore, then probe Tab at the original width. Set tabSteps (1–32, default 5) and optionally untilMain. Check keyboard.isolation."
            }
        };
        let mut properties = json!({});
        if matches!(self, Self::Keyboard | Self::ResponsiveKeyboard) {
            properties["tabSteps"] = json!({"type":"integer","minimum":1,"maximum":32,"description":"Maximum number of authorized Tab keys, default 5."});
            properties["untilMain"] =
                json!({"type":"boolean","description":"Stop when focus reaches main."});
        }
        entries.insert(0,json!({
            "name":"page_review",
            "description":format!("Start a page review once. {action} Active checks require an authorized disposable tab. Returns PNGs in views order with measured hints and refs. Use locate for unmarked elements."),
            "inputSchema":{"type":"object","properties":properties,"required":[],"additionalProperties":false}
        }));
    }
}

// Keep the model context small and preserve the original counts. Limit before
// linking so no number on the PNG loses its corresponding ref.
pub(super) fn limit(d: &mut Value) {
    let hints = d["layout"]["items"].as_array_mut().unwrap();
    hints.sort_by_key(|h| h["reason"] != "group-gap-inversion");
    hints.truncate(5);
}

impl State {
    fn review_view(&mut self, size: Option<[u32; 2]>) -> Result<Value, String> {
        let mut v = self.overview(overview::Options::for_review(size))?;
        let obj = v.as_object_mut().unwrap();
        for key in ["schema", "keyboard", "guide", "examples"] {
            obj.remove(key);
        }
        if let Some(layout) = v["layout"].as_object_mut() {
            for key in ["schema", "profile", "targetsProfile"] {
                layout.remove(key);
            }
        }
        for item in v["fields"]["items"].as_array_mut().into_iter().flatten() {
            if item["status"] == item["labelComparison"] {
                item.as_object_mut().unwrap().remove("status");
            }
            if item["ref"].is_string() {
                item.as_object_mut().unwrap().remove("element");
            }
        }
        if !v["pngBase64"].is_string() {
            v["pngBase64"] = Value::String(self.store.shot(&v["shotId"])?.png.clone());
        }
        Ok(v)
    }

    pub(super) fn review_keyboard(
        &mut self,
        id: &Value,
        steps: usize,
        until_main: bool,
    ) -> Result<Value, String> {
        let shot = self.store.shot(id)?;
        let b = self.browser.as_mut().ok_or("missing browser")?;
        if !shot.is_current_document(b) {
            return Ok(json!({"coverage":"not-run","reason":"document-changed"}));
        }
        let path = b.review_tabs(
            &tab_order::Options {
                steps,
                until_main,
                attention: true,
                ..Default::default()
            },
            shot,
            false,
        )?;
        let mut summary = overview::keyboard(&path);
        overview::link_stops(&mut summary, id.as_u64().ok_or("invalid shot ID")?);
        summary["pathId"] = json!(self.store.insert(Record::TabOrder(path, vec![]))?);
        Ok(summary)
    }

    pub(super) fn page_review(&mut self, mode: Review, args: &Value) -> Result<Value, String> {
        let resize = mode.allows_resize();
        let keys = matches!(mode, Review::Keyboard | Review::ResponsiveKeyboard);
        let params = args.as_object().ok_or("expected an object")?;
        if params
            .keys()
            .any(|k| !keys || !matches!(k.as_str(), "tabSteps" | "untilMain"))
        {
            return Err("only keyboard profiles accept tabSteps and untilMain".into());
        }
        let steps = params
            .get("tabSteps")
            .map_or(Some(5), Value::as_u64)
            .filter(|n| (1..=32).contains(n))
            .ok_or("expected tabSteps 1..32")? as usize;
        let until_main = params
            .get("untilMain")
            .map_or(Some(false), Value::as_bool)
            .ok_or("expected boolean untilMain")?;
        self.store
            .reserve(2 + 2 * usize::from(resize) + usize::from(keys))?;
        let first = self.review_view(None)?;
        let width = first["viewport"]["width"].as_f64().unwrap_or_default();
        let mut views = vec![first];
        let mut result = json!({"schema":"diometra.page-review/1","keyboard":{"coverage":"not-run"},
          "guide":"PNGs follow views order. Verify numbered hints with refs. Keyboard at original width."});
        if resize {
            let size = if width <= 600. {
                [1280, 800]
            } else {
                [390, 844]
            };
            match self.review_view(Some(size)) {
                Ok(mut second) => {
                    if let Some(summary) = second.as_object_mut().unwrap().remove("responsive") {
                        result["responsive"] = summary;
                    }
                    let to = &second["shotId"];
                    let from = &views[0];
                    let reference = from["layout"]["items"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .chain(from["fields"]["items"].as_array().into_iter().flatten())
                        .find_map(|i| i["ref"].as_str())
                        .or_else(|| result["responsive"]["headings"][0]["ref"].as_str());
                    if let Some(r) = reference {
                        result["exampleCompare"] = json!({"ref":r,"shotId":to});
                    }
                    views.push(second);
                }
                Err(error) => {
                    // A failed resize may also mean restoration failed. Keep the
                    // first shot available and never send keys in that state.
                    result["resizeFailure"] = json!({"requested":size,"error":error});
                    result["keyboard"]["reason"] = json!("resize-failed");
                }
            }
        }
        if resize && result.get("resizeFailure").is_none() {
            let original = self.store.shot(&views[0]["shotId"])?;
            result["restoration"] = json!(
                self.browser
                    .as_mut()
                    .ok_or("missing browser")?
                    .restoration(original)
            );
        }
        if keys && result.get("resizeFailure").is_none() {
            result["keyboard"] = self
                .review_keyboard(&views[0]["shotId"], steps, until_main)
                .unwrap_or_else(|_| json!({"coverage":"unavailable"}));
        }
        result["views"] = Value::Array(views);
        Ok(result)
    }
}

pub(super) fn response(v: &mut Value) -> Value {
    let mut content = vec![Value::Null];
    for view in v["views"].as_array_mut().unwrap() {
        let png = view.as_object_mut().unwrap().remove("pngBase64").unwrap();
        content.push(json!({"type":"image","mimeType":"image/png","data":png}));
    }
    if v["schema"] == "diometra.boundary/1"
        && let Some(Value::Array(images)) = v.as_object_mut().unwrap().remove("pairImages")
    {
        for png in images {
            content.push(json!({"type":"image","mimeType":"image/png","data":png}));
        }
    }
    if v["schema"] == "diometra.page-review/1" && v.to_string().len() > 6450 {
        for view in v["views"].as_array_mut().unwrap() {
            compact_view(view);
        }
        if v.to_string().len() > 6450 {
            for view in v["views"].as_array_mut().unwrap() {
                compact_examples(view);
            }
        }
    }
    if v["schema"] == "diometra.page-review/1" && v.to_string().len() > 6450 {
        if let Some(keys) = v["keyboard"]["stops"].as_array_mut() {
            for key in keys {
                key.as_object_mut().unwrap().remove("rect");
            }
        }
        let views = v["views"].as_array_mut().unwrap();
        if views.len() == 2
            && views[0]["breakpoints"]["condition"] == views[1]["breakpoints"]["condition"]
            && let Some(b) = views[1]["breakpoints"].as_object_mut()
        {
            b.remove("condition");
        }
        for view in views {
            compact_repeated(view);
        }
        if v.to_string().len() > 6450 {
            for view in v["views"].as_array_mut().unwrap() {
                compact_markers(view);
            }
        }
    }
    if v["schema"] == "diometra.page-review/1" && v.to_string().len() > 6450 {
        v.as_object_mut().unwrap().remove("guide");
        for view in v["views"].as_array_mut().unwrap() {
            if let Some(b) = view["breakpoints"].as_object_mut() {
                b.remove("signals");
            }
        }
        if v.to_string().len() > 6450 {
            compact_path(v);
        }
    }
    content[0] = json!({"type":"text","text":v.to_string()});
    json!({"content":content,"isError":false})
}

// Keep the familiar endpoint objects. Store intervening stops as rows
// before dropping any information. The path ID still replays full detail.
fn compact_path(v: &mut Value) {
    let Some(keys) = v["keyboard"].as_object_mut() else {
        return;
    };
    if !keys.contains_key("pathId") {
        return;
    }
    if keys
        .get("attention")
        .and_then(|a| a["items"].as_array())
        .is_some_and(Vec::is_empty)
    {
        keys.remove("attention");
    }
    if let Some(stops) = keys.get_mut("stops").and_then(Value::as_array_mut)
        && stops.len() > 5
    {
        let n = stops.len() - 5;
        let rows: Vec<_> = stops
            .drain(4..4 + n)
            .map(|s| {
                json!([
                    s["step"],
                    s["role"],
                    s["name"],
                    s["focusVisible"],
                    s["segment"],
                    s["ref"]
                ])
            })
            .collect();
        keys.insert(
            "middle".into(),
            json!({"columns":["step","role","name","focusVisible","segment","ref"],"rows":rows}),
        );
    }
    // Trim redundant examples before losing the focus path or named fields.
    if v.to_string().len() > 6450 {
        for view in v["views"].as_array_mut().unwrap() {
            if let Some(rows) = view["document"]["unnamedExamples"].as_array_mut() {
                rows.truncate(1);
            }
            if let Some(info) = view["presentation"].as_object_mut() {
                for key in [
                    "lowestCssContrast",
                    "lowestNormalTextContrast",
                    "smallestText",
                ] {
                    if let Some(sample) = info.get_mut(key).and_then(Value::as_object_mut) {
                        for k in ["fg", "bg", "rect"] {
                            sample.remove(k);
                        }
                    }
                }
            }
        }
    }
    if v.to_string().len() > 6450 {
        // Keep measured gaps for each marked pair. The report row has
        // full rectangles and the detailed overlap tests for that pair.
        for view in v["views"].as_array_mut().unwrap() {
            for item in view["layout"]["items"].as_array_mut().into_iter().flatten() {
                if item["report"]["instrument"] == "targets"
                    && let Some(facts) = item
                        .pointer_mut("/evidence/facts")
                        .and_then(Value::as_object_mut)
                {
                    facts.remove("peerRect");
                    if let Some(spacing) = facts.get_mut("spacing").and_then(Value::as_object_mut) {
                        spacing.retain(|k, _| {
                            matches!(
                                k.as_str(),
                                "horizontalGap"
                                    | "verticalGap"
                                    | "targetClearance"
                                    | "rectanglesOverlap"
                            )
                        });
                    }
                }
            }
        }
    }
    if v.to_string().len() > 6450 && v["keyboard"]["middle"].is_object() {
        // A report can replay these offscreen hints. Only discard rows
        // without image anchors. Keep all totals and all marked facts.
        for view in v["views"].as_array_mut().unwrap() {
            if let Some(items) = view["layout"]["items"].as_array_mut() {
                let before = items.len();
                items.retain(|i| {
                    i["marker"].is_number() || i["ref"].is_string() || i["peerRef"].is_string()
                });
                let removed = before - items.len();
                if removed > 0 {
                    view["layout"]["hintsOmitted"] = json!(removed);
                }
            }
            if let Some(boxes) = view
                .pointer_mut("/document/fieldBoxes")
                .and_then(Value::as_object_mut)
            {
                boxes.remove("examples");
            }
        }
    }
    if v.to_string().len() > 6450
        && let Some(middle) = v["keyboard"].as_object_mut().unwrap().remove("middle")
    {
        v["keyboard"]["omittedStops"] = json!(middle["rows"].as_array().unwrap().len());
    }
    if v.to_string().len() > 6450 {
        v["keyboard"].as_object_mut().unwrap().remove("attention");
    }
}

// Preserve every marker and its report address. Remove repeated metadata before
// trimming expensive details which can be recovered from the frozen report.
pub(super) fn compact_view(v: &mut Value) {
    let pres = &mut v["presentation"];
    if pres["lowestCssContrast"].is_object()
        && pres["lowestNormalTextContrast"] == pres["lowestCssContrast"]
    {
        let normal = &mut pres["lowestNormalTextContrast"];
        for k in ["fg", "bg", "text", "rect", "inViewport"] {
            normal.as_object_mut().unwrap().remove(k);
        }
        normal["context"] = json!("lowestCssContrast");
    }
    v["compact"] = json!(true);
    for f in v["fields"]["items"].as_array_mut().into_iter().flatten() {
        let obj = f.as_object_mut().unwrap();
        for k in ["controlRect", "element", "status"] {
            if k != "status" || obj.contains_key("labelComparison") {
                obj.remove(k);
            }
        }
        if obj
            .get("attention")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
        {
            obj.remove("attention");
        }
    }
    for i in v["layout"]["items"].as_array_mut().into_iter().flatten() {
        if let Some(e) = i["evidence"].as_object_mut() {
            e.remove("rect");
            e.remove("id");
        }
    }
    if let Some(e) = v["document"]["fieldBoxes"]["examples"].as_array_mut() {
        e.truncate(1);
    }
}
pub(super) fn compact_examples(v: &mut Value) {
    for item in v["layout"]["items"].as_array_mut().into_iter().flatten() {
        if item["marker"].is_number() {
            if let Some(e) = item["evidence"].as_object_mut() {
                e.retain(|key, _| key == "facts");
            }
        } else {
            item.as_object_mut().unwrap().remove("evidence");
        }
    }
    for f in v["fields"]["items"].as_array_mut().into_iter().flatten() {
        f.as_object_mut().unwrap().remove("associatedLabel");
    }
    if let Some(coverage) = v["layout"]["targetsCoverage"].as_object_mut() {
        for key in ["intersectionExamples", "hitMismatchExamples"] {
            if let Some(items) = coverage.get_mut(key).and_then(Value::as_array_mut) {
                items.truncate(1);
            }
        }
    }
}

pub(super) fn compact_repeated(v: &mut Value) {
    for item in v["layout"]["items"].as_array_mut().into_iter().flatten() {
        if item["report"]["instrument"] == item["topic"] {
            item.as_object_mut().unwrap().remove("topic");
        }
    }
    for f in v["fields"]["items"].as_array_mut().into_iter().flatten() {
        if f["nameStatus"] == "present" && f["name"].is_string() {
            f.as_object_mut().unwrap().remove("nameStatus");
        }
        if f["visibleLabel"] == f["name"] || f["visibleLabel"] == "" {
            f.as_object_mut().unwrap().remove("visibleLabel");
        }
    }
    if let Some(coverage) = v["layout"]["targetsCoverage"].as_object_mut() {
        for key in ["pairsChecked", "diameter", "truncated", "candidates"] {
            coverage.remove(key);
        }
    }
}

pub(super) fn compact_markers(v: &mut Value) {
    v["markersOnly"] = json!(true);
    for f in v["fields"]["items"].as_array_mut().into_iter().flatten() {
        let flagged = matches!(
            f["labelComparison"].as_str(),
            Some("mismatch" | "missing-name")
        );
        f.as_object_mut().unwrap().retain(|k, _| {
            if flagged && matches!(k.as_str(), "name" | "visibleLabel" | "nameStatus") {
                return true;
            }
            matches!(
                k.as_str(),
                "marker" | "ref" | "role" | "labelComparison" | "status"
            )
        });
    }
    for item in v["layout"]["items"].as_array_mut().into_iter().flatten() {
        item.as_object_mut().unwrap().remove("recapture");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_path_keeps_marked_evidence_and_does_not_invent_refs() {
        let stops: Vec<_> = (1..=16).map(|step| json!({"step":step,"role":"link","name":"Next","segment":1,"focusVisible":true})).collect();
        let mut v = json!({"keyboard":{"stops":stops,"isolation":"separate-target","pathId":7,
            "attention":{"items":[{"step":8,"reason":"visual-backtrack"}]}},
            "views":[{"layout":{"total":2,"items":[{"reason":"x".repeat(6500)},{"marker":1,"ref":"s2e5","report":{"row":4}}]},
              "document":{"fieldBoxes":{"total":3,"examples":[]}}}]});
        compact_path(&mut v);
        let k = &v["keyboard"];
        assert_eq!(k["stops"][4]["step"], 16);
        assert_eq!(
            k["middle"]["rows"][0],
            json!([5, "link", "Next", true, 1, null])
        );
        assert_eq!(k["middle"]["rows"][10][0], 15);
        assert_eq!(k["attention"]["items"][0]["step"], 8);
        let layout = &v["views"][0]["layout"];
        assert_eq!(layout["hintsOmitted"], 1);
        assert_eq!(layout["items"][0]["report"]["row"], 4);
        assert_eq!(layout["total"], 2);
    }
}
