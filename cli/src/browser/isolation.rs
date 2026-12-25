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

    pub(crate) fn review_tabs(&mut self, opts: &tab_order::Options, shot: &Shot) -> Answer {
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
            let view = other.inspection_view()?;
            if self.eval("location.href")? != other.eval("location.href")?
                || other.eval("document.readyState !== 'loading'")? != true
                || view["viewport"] != shot.meta["viewport"]
                || view["dpr"].as_f64() != shot.meta["dpr"].as_f64()
            {
                return skip("keyboard-page-mismatch");
            }
            let (mut path, _) = other.tab_order(opts)?;
            path["isolation"] = json!("separate-target");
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
