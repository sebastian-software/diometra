//! A single host-selected dismissal. No inferred consent choice, form submit,
//! retry or focus reset. Both snapshots live in the same disposable document.
use super::{Record, State, parse_ref};
use serde_json::{Value, json};

pub(super) fn enabled() -> bool {
    std::env::var("DIOMETRA_DISMISS_SELECTOR").is_ok_and(|s| !s.trim().is_empty())
        && std::env::var_os("DIOMETRA_KEYBOARD_CDP").is_none()
}

pub(super) fn tool() -> Value {
    json!({"name":"state_review","description":"Only with permission for this exact button in a disposable tab. Click the host-configured dismissal once. Compare one field and visible result boxes before/after, then Tab until main or tabSteps. Use read with each shotId. Never retry automatically.",
    "inputSchema":{"type":"object","properties":{
        "ref":{"type":"string","pattern":"^s[0-9]+e[0-9]+$"},
        "fieldSelector":{"type":"string","minLength":1,"maxLength":256},
        "resultSelector":{"type":"string","minLength":1,"maxLength":256},
        "tabSteps":{"type":"integer","minimum":1,"maximum":32}
    },"required":["ref","fieldSelector","resultSelector","tabSteps"],"additionalProperties":false}})
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Probe {
    r#ref: String,
    field_selector: String,
    result_selector: String,
    tab_steps: usize,
}

impl State {
    pub(super) fn state_review(&mut self, args: &Value) -> Result<Value, String> {
        let probe: Probe = serde_json::from_value(args.clone()).map_err(|e| e.to_string())?;
        if !enabled()
            || !(1..=32).contains(&probe.tab_steps)
            || [&probe.field_selector, &probe.result_selector]
                .iter()
                .any(|s| s.trim().is_empty() || s.len() > 256)
        {
            return Err("expected configured dismissal, two selectors and 1..32 Tab steps".into());
        }
        let (sid, index) = parse_ref(&json!(probe.r#ref))?;
        self.store.reserve(2)?;
        let shot = self.store.shot(&json!(sid))?;
        let b = self.browser.as_mut().ok_or("missing browser")?;
        let mut before = b.state_sample(shot, &probe.field_selector, &probe.result_selector)?;
        before["shotId"] = json!(sid);
        b.exercise(shot, index, "dismiss")?;
        if !shot.is_current_document(b) {
            return Err("document changed after input, do not retry".into());
        }
        let next = b.screenshot(&json!({}))?;
        let mut after = match b.state_sample(&next, &probe.field_selector, &probe.result_selector) {
            Ok(data) if shot.same_document(&next) => data,
            _ => {
                next.release(b);
                return Err("state changed after input, do not retry".into());
            }
        };
        let next_id = self.store.insert(Record::Screenshot(next))?;
        after["shotId"] = json!(next_id);
        let keyboard = self
            .review_keyboard(&json!(next_id), probe.tab_steps, true)
            .unwrap_or_else(|_| json!({"coverage":"unavailable"}));
        Ok(
            json!({"schema":"diometra.state-review/1","before":before,"after":after,"keyboard":keyboard}),
        )
    }
}
