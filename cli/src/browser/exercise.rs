//! Explicit single actions in a disposable interactive review. An action
//! may run application code. Never retry input, even if capture fails.
use super::{
    Browser, Value, json,
    visual::{Shot, Target},
};

impl Browser {
    pub(crate) fn exercise(
        &mut self,
        source: &Shot,
        index: usize,
        action: &str,
    ) -> Result<Value, String> {
        let dismiss = if action == "dismiss" {
            std::env::var("DIOMETRA_DISMISS_SELECTOR").ok()
        } else {
            None
        };
        let hit = |b: &mut Browser| -> Result<Value, String> {
            // Leaving a tooltip can change an unrelated part of the view.
            // Recheck identity, state, geometry and hit testing on this trigger.
            if !source.is_current_document(b) {
                return Err("document changed, request a fresh component ref".into());
            }
            let point = b.on_array(
                &source.object,
                include_str!("trigger.js"),
                json!({"index":index,"action":action,"dismiss":dismiss}),
            )?;
            if !point.is_object() {
                return Err("unsupported, stale, disabled or covered trigger. Check the latest trigger refs".into());
            }
            Ok(point)
        };
        let point = hit(self)?;
        let mouse = |b: &mut Browser, event: &str| {
            let mut params = point.clone();
            params["type"] = json!(event);
            if event != "mouseMoved" {
                params["button"] = json!("left");
                params["clickCount"] = json!(1);
            }
            b.call("Input.dispatchMouseEvent", params)
        };
        mouse(self, "mouseMoved")?;
        self.settle()?;
        if matches!(action, "click" | "dismiss") {
            if hit(self)? != point {
                return Err("trigger moved after hover, click skipped".into());
            }
            mouse(self, "mousePressed")?;
            mouse(self, "mouseReleased")?;
        }
        // Allow a short tooltip delay. Never synthesize a click to reveal one.
        if action == "hover" {
            for _ in 0..10 {
                let v = self.inspect(source.reference(index)?, &["component".into()])?;
                if v["component"]["panel"]["rendered"] == true {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
        }
        self.settle()?;
        Ok(point)
    }

    pub(crate) fn active_summary(&mut self) -> Value {
        self.inspect(Target::Active, &["accessibility".into(), "geometry".into()])
            .unwrap_or_else(|_| json!({"status":"unavailable"}))
    }

    pub(crate) fn modal_tabs(&mut self, shot: &Shot, steps: u64) -> Value {
        let mut stops = Vec::new();
        let mut reason = "limit";
        for _ in 0..steps {
            if !shot.is_current_document(self)
                || self.eval("!!document.querySelector('dialog:modal')").ok() != Some(json!(true))
            {
                reason = "no-native-modal";
                break;
            }
            if self.send_key("Tab").is_err() {
                reason = "key-error";
                break;
            }
            if !shot.is_current_document(self) {
                reason = "document-changed";
                break;
            }
            let inside = self
                .eval("!!document.querySelector('dialog:modal:focus-within')")
                .ok();
            let focused = self.eval("document.hasFocus()").ok();
            let focus = self.active_summary();
            stops.push(json!({"focus":focus,"documentFocused":focused,"insideModal":inside}));
            // Headless Chrome can move focus to browser UI. This does not
            // establish that an element behind the modal received focus.
            if focused != Some(json!(true))
                || focus.is_null()
                || focus["status"] == "unavailable"
                || inside.is_none()
            {
                reason = "focus-unobserved";
                break;
            }
            if inside != Some(json!(true)) {
                reason = "focus-outside";
                break;
            }
        }
        json!({"stops":stops,"stop":reason})
    }
}

impl Browser {
    pub(crate) fn state_sample(
        &mut self,
        shot: &Shot,
        field: &str,
        results: &str,
    ) -> Result<Value, String> {
        if self.restoration(shot) != "sample-matches" {
            return Err("state changed, take a new screenshot".into());
        }
        let result=self.on_array(&shot.object,r#"function([field,results]){
            const fields=document.querySelectorAll(field)
            const rows=document.querySelectorAll(results)
            if(fields.length>1 || rows.length>10000) return null
            const visible=el=>{
                const r=el.getBoundingClientRect()
                return r.width>0 && r.height>0 && r.left<innerWidth && r.right>0 &&
                    r.top<innerHeight && r.bottom>0 && el.checkVisibility({opacityProperty:true,visibilityProperty:true})
            }
            const el=fields[0]
            return {fieldY:el?.getClientRects().length ? el.getBoundingClientRect().y : null,
                fieldInViewport:!!el && visible(el), visibleResults:Array.from(rows).filter(visible).length,
                results:rows.length}
        }"#,json!([field,results]))?;
        if !result.is_object() {
            return Err("ambiguous field or too many results".into());
        }
        Ok(result)
    }
}
