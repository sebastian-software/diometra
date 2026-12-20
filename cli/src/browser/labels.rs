use super::*;
use diometra_core::labels::{Comparison, compare};

impl Browser {
    pub(super) fn label_evidence(&mut self, object: &str) -> Answer {
        let probe = format!(
            "function(){{return ({}).call(this,{})}}",
            include_str!("labels.js"),
            include_str!("../../../probes/path.js")
        );
        let evidence = self.on_array(object, &probe, Value::Null)?;
        if !evidence.is_object() {
            return Err("target detached while reading labels".into());
        }
        Ok(evidence)
    }
}

pub(super) fn finish(mut data: Value, ax: &Value, attention: bool) -> Value {
    let name = ax["name"]["value"].as_str();
    let mut visible = Vec::new();
    let mut uncertain =
        data["truncated"] == true || data["unresolved"] != json!([]) || ax["ignored"] != false;
    let mut segmented = false;
    let mut host_only = false;
    if let Some(items) = data["candidates"].as_array() {
        // Prefer visible native labels or button contents over competing ARIA references.
        for kinds in [
            &["label", "content"][..],
            &["host-label"][..],
            &["aria-labelledby"][..],
            &["host-labelledby"][..],
        ] {
            let group = items
                .iter()
                .filter(|v| kinds.contains(&v["kind"].as_str().unwrap_or_default()))
                .collect::<Vec<_>>();
            if group.is_empty() {
                continue;
            }
            for item in group {
                if let Some(text) = item["renderedText"].as_str().filter(|v| !v.is_empty()) {
                    visible.push(text);
                    segmented = true;
                } else if item["visibility"] == "rendered" {
                    if let Some(text) = item["text"].as_str() {
                        visible.push(text);
                    }
                } else if matches!(item["visibility"].as_str(), Some("uncertain" | "hidden")) {
                    uncertain = true;
                }
            }
            host_only = kinds[0].starts_with("host-");
            if !visible.is_empty() || uncertain {
                break;
            }
        }
    }
    let visible = visible.join(" ");
    let comparison = compare(&visible, name, uncertain);
    if attention {
        let reason = match comparison {
            Comparison::Mismatch => Some("label-name-mismatch"),
            Comparison::MissingName => Some("label-without-name"),
            Comparison::NoVisibleText
                if ax["role"]["value"] == "textbox"
                    && name.is_some_and(|s| s.trim().is_empty()) =>
            {
                Some("unnamed-textbox")
            }
            _ => None,
        };
        data["attention"] = json!({"profile":"labels/2","items":reason.map(|r|json!({"reason":r})).into_iter().collect::<Vec<_>>()});
    }
    let status = match comparison {
        Comparison::Unknown => "unknown",
        Comparison::NoVisibleText => "no-visible-text",
        Comparison::MissingName => "missing-name",
        Comparison::Contains => "contains",
        Comparison::Mismatch => "mismatch",
    };
    let sources = ax["name"]["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| {
            json!({
                "type":s["type"], "attribute":s["attribute"], "nativeSource":s["nativeSource"],
                "superseded":s["superseded"]==true, "invalid":s["invalid"]==true
            })
        })
        .collect::<Vec<_>>();
    data["accessible"] =
        json!({"name":name,"role":ax["role"]["value"],"ignored":ax["ignored"],"sources":sources});
    data["comparison"] = json!({"status":status,"text":visible.split_whitespace().collect::<Vec<_>>().join(" "),"hostContext":host_only});
    if segmented {
        data["comparison"]["basis"] = json!("rendered-segments");
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_known_empty_textbox_name_prompts_review_without_a_label() {
        let data = json!({"candidates":[],"unresolved":[]});
        let ax = json!({"ignored":false,"role":{"value":"textbox"},"name":{"value":""}});
        let hints = |data, ax: &Value| finish(data, ax, true)["attention"]["items"].clone();
        assert_eq!(
            hints(data.clone(), &ax),
            json!([{"reason":"unnamed-textbox"}])
        );
        assert!(finish(data.clone(), &ax, false).get("attention").is_none());
        for (key, value) in [
            ("name", json!({"value":"Email"})),
            ("name", Value::Null),
            ("role", json!({"value":"button"})),
            ("ignored", json!(true)),
        ] {
            let mut other = ax.clone();
            other[key] = value;
            assert_eq!(hints(data.clone(), &other), json!([]));
        }
        let mut uncertain = data;
        uncertain["unresolved"] = json!([{"id":"unknown"}]);
        assert_eq!(hints(uncertain, &ax), json!([]));
    }
}
