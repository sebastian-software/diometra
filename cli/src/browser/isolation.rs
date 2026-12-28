//! Keyboard input is never replayed. A separately provisioned keyboard
//! browser owns its own node identities and cannot contribute primary refs.
use super::{Answer, Browser, json, tab_order, visual::Shot};

impl Browser {
    pub(crate) fn restoration(&mut self, shot: &Shot) -> &'static str {
        if !shot.is_current_document(self) {
            return "document-changed";
        }
        match self.on_array(
            &shot.object,
            "function(){return this.restored()}",
            json!(null),
        ) {
            Ok(v) if v == true => "sample-matches",
            Ok(v) if v == false => "sample-changed",
            _ => "unknown",
        }
    }

    pub(crate) fn review_tabs(
        &mut self,
        opts: &tab_order::Options,
        shot: &Shot,
        allow_resize: bool,
    ) -> Answer {
        let skip = |reason: &str| {
            Ok(json!({"coverage":"not-run","attempted":0,"reason":reason,"steps":[]}))
        };
        if !shot.is_current_document(self) {
            return skip("document-changed");
        }
        if let Some(url) = std::env::var_os("DIOMETRA_KEYBOARD_CDP") {
            let Ok(mut other) = Self::open(url.to_string_lossy().into_owned(), None) else {
                return skip("keyboard-browser-unavailable");
            };
            let target = |b: &mut Self| {
                b.call("Target.getTargetInfo", json!({}))
                    .map(|v| v["targetInfo"]["targetId"].clone())
            };
            let a = target(self)?;
            let b = target(&mut other)?;
            if !a.is_string() || !b.is_string() || a == b {
                return skip("need-separate-keyboard-target");
            }
            let href = self.eval("location.href")?;
            let ready = |b: &mut Self| -> Result<bool, String> {
                Ok(b.eval("location.href")? == href
                    && b.eval("document.readyState !== 'loading'")? == true)
            };
            if !ready(&mut other)? {
                return skip("keyboard-page-mismatch");
            }
            let matches = |v: &super::Value| {
                v["viewport"] == shot.meta["viewport"]
                    && v["dpr"].as_f64() == shot.meta["dpr"].as_f64()
            };
            let walk = |b: &mut Self| {
                let actual = b.inspection_view()?;
                if !matches(&actual) || !ready(b)? {
                    return skip("keyboard-page-mismatch");
                }
                let (mut path, _) = b.tab_order(opts)?;
                path["isolation"] = json!("separate-target");
                path["viewport"] = actual["viewport"].clone();
                path["dpr"] = actual["dpr"].clone();
                Ok(path)
            };
            if matches(&other.inspection_view()?) {
                return walk(&mut other);
            }
            if !allow_resize {
                return skip("keyboard-page-mismatch");
            }
            let v = &shot.meta["viewport"];
            // Preserve a completed path even if a page handler prevents restoration.
            let mut observed = None;
            let reset = other.with_viewports(|b| {
                b.resize(
                    v["width"].as_f64().ok_or("width")? as u32,
                    v["height"].as_f64().ok_or("height")? as u32,
                    shot.meta["dpr"].as_f64().ok_or("dpr")?,
                )?;
                b.eval(&format!(
                    "scrollTo({{left:{},top:{},behavior:'instant'}});true",
                    v["x"], v["y"]
                ))?;
                b.settle()?;
                observed = Some(walk(b));
                Ok(())
            });
            let Some(path) = observed else {
                return skip("keyboard-viewport-unavailable");
            };
            let mut path = path?;
            path["viewportRestored"] = json!(reset.is_ok());
            if reset.is_err() {
                path["reason"] = json!("keyboard-viewport-restore-failed");
            }
            return Ok(path);
        }
        let status = self.restoration(shot);
        if status != "sample-matches" {
            return skip(status);
        }
        let (mut path, _) = self.tab_order_for(opts, Some(shot))?;
        path["isolation"] = json!("same-target");
        Ok(path)
    }
}
