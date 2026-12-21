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
}

impl Review {
    pub(super) fn allows_resize(self) -> bool {
        matches!(self, Self::Responsive | Self::ResponsiveKeyboard)
    }

    pub(super) fn permits(self, name: &str) -> bool {
        FOLLOW_UP.contains(&name) || (self.allows_resize() && name == "boundary")
    }

    pub fn from_flag(flag: &str) -> Option<Self> {
        match flag {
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
            && let Some(crop) = entries.iter_mut().find(|t| t["name"] == "crop")
        {
            crop["inputSchema"]["properties"]
                .as_object_mut()
                .unwrap()
                .remove("liveRow");
            crop["description"] = json!(
                "Frozen pixels only. Use ref alone or shotId with region in original PNG pixels."
            );
        }
        let action = match self {
            Self::Observe => "Current view only. No resize or keys.",
            Self::Responsive => "Temporarily resize for a second view. No keys.",
            Self::Keyboard => "Current view, then up to five real Tab keys.",
            Self::ResponsiveKeyboard => {
                "Temporarily resize for a second view, restore, then send up to five real Tab keys at the original width."
            }
        };
        entries.insert(0,json!({
            "name":"page_review",
            "description":format!("Start a page review once with {{}}. {action} Active checks require an authorized disposable tab. Returns PNGs in views order with measured hints and refs. Use locate for unmarked elements."),
            "inputSchema":{"type":"object","properties":{},"required":[],"additionalProperties":false}
        }));
    }
}

// Keep the model context small and preserve the original counts. Limit before
// linking so no number on the PNG loses its corresponding ref.
pub(super) fn limit(d: &mut Value) {
    let mut topics = Vec::new();
    let hints = d["layout"]["items"].as_array_mut().unwrap();
    hints.retain(|hint| {
        let topic = &hint["topic"];
        if topics.contains(topic) || topics.len() == 2 {
            return false;
        }
        topics.push(topic.clone());
        true
    });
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

    fn review_keyboard(&mut self, id: &Value) -> Result<Value, String> {
        let shot = self.store.shot(id)?;
        let b = self.browser.as_mut().ok_or("missing browser")?;
        if !shot.is_current_document(b) {
            return Ok(json!({"coverage":"not-run","reason":"document-changed"}));
        }
        let (path, _) = b.tab_order_for(
            &tab_order::Options {
                steps: 5,
                attention: true,
                ..Default::default()
            },
            Some(shot),
        )?;
        let mut summary = overview::keyboard(&path);
        overview::link_stops(&mut summary, id.as_u64().ok_or("invalid shot ID")?);
        summary["pathId"] = json!(self.store.insert(Record::TabOrder(path))?);
        Ok(summary)
    }

    pub(super) fn page_review(&mut self, mode: Review, args: &Value) -> Result<Value, String> {
        if args != &json!({}) {
            return Err("page_review takes no arguments. The server configures the checks.".into());
        }
        let resize = mode.allows_resize();
        let keys = matches!(mode, Review::Keyboard | Review::ResponsiveKeyboard);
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
        if keys && result.get("resizeFailure").is_none() {
            result["keyboard"] = self
                .review_keyboard(&views[0]["shotId"])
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
    content[0] = json!({"type":"text","text":v.to_string()});
    json!({"content":content,"isError":false})
}
