//! Probe layout only. Reuse the exact overhanging controls from the upper shot.
use super::{Browser, Value, json, visual::Shot};
use std::collections::BTreeMap;

const PROBE: &str = r#"function () {
    const root=document.scrollingElement || document.documentElement
    let visible=true, intersects=true
    for (const weak of this.affected) {
        const el=weak.deref()
        if (!el?.isConnected || el.ownerDocument!==document || !el.checkVisibility({opacityProperty:true,visibilityProperty:true}))
            return null
        const r=el.getBoundingClientRect()
        if (!r.width || !r.height || r.top>=innerHeight || r.bottom<=0) return null
        intersects &&= r.right>0 && r.left<root.clientWidth
        visible &&= r.left>=0 && r.right<=root.clientWidth
    }
    return [innerWidth,Math.max(0,root.scrollWidth-root.clientWidth),visible,intersects]
}"#;

// Require both sides of a transition. A later regression among the probes
// invalidates the monotonic model. Never infer widths outside the bracket.
fn transition(samples: &BTreeMap<u32, [bool; 3]>, field: usize) -> Value {
    let mut found = None;
    for (&width, flags) in samples {
        if flags[field] {
            found.get_or_insert(width);
        } else if found.is_some() {
            return Value::Null;
        }
    }
    json!(found.filter(|w| samples.contains_key(&(w - 1))))
}

impl Browser {
    pub(super) fn clearance(
        &mut self,
        shot: &Shot,
        at: u32,
        end: u32,
        height: u32,
    ) -> Result<Value, String> {
        let controls = &shot.meta["overflowX"]["offscreenControls"];
        let track = controls.as_array().is_some_and(|c| !c.is_empty())
            && shot.meta["overflowX"]["controlsLimited"] == false;
        let mut samples = BTreeMap::new();
        let mut probe = |width: u32| -> Result<[bool; 3], String> {
            if let Some(&v) = samples.get(&width) {
                return Ok(v);
            }
            if width != at {
                self.resize(width, height, 1.)?;
                self.eval("scrollTo({left:0,top:0,behavior:'instant'});true")?;
            }
            let v = self.on_array(&shot.object, PROBE, json!(null))?;
            if v[0] != width
                || !v[1].is_u64()
                || !v[2].is_boolean()
                || !v[3].is_boolean()
                || (width == at && (v[1] != shot.meta["overflowXPx"] || (track && v[2] == true)))
            {
                return Err("changed width or control".into());
            }
            let flags = [v[1] == 0, track && v[2] == true, track && v[3] == true];
            samples.insert(width, flags);
            Ok(flags)
        };
        let base = probe(at)?;
        let upper = probe(end)?;
        for (field, clear) in upper.into_iter().enumerate() {
            if !clear || base[field] {
                continue;
            }
            let (mut lo, mut hi) = (at, end);
            while hi - lo > 1 {
                let mid = lo + (hi - lo) / 2;
                if probe(mid)?[field] {
                    hi = mid
                } else {
                    lo = mid
                }
            }
        }
        let tested: Vec<_> = samples
            .iter()
            .map(|(width, v)| json!([width, v[0], track.then_some(v[1]), track.then_some(v[2])]))
            .collect();
        Ok(
            json!({"status":"sampled","assumption":"single-transition","through":end,
            "overflowClearsAtPx":transition(&samples,0),"controlsVisibleAtPx":transition(&samples,1),
            "controlsIntersectAtPx":transition(&samples,2),
            "columns":["width","noOverflow","controlsFitX","controlsIntersectX"],"samples":tested}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_unbracketed_or_reversing_widths() {
        let mut samples = BTreeMap::from([
            (751, [false, false, false]),
            (798, [false, true, true]),
            (804, [true, true, true]),
        ]);
        assert!(transition(&samples, 1).is_null());
        samples.insert(797, [false, false, false]);
        assert_eq!(transition(&samples, 1), 798);
        samples.insert(812, [true, false, false]);
        assert!(transition(&samples, 1).is_null());
    }
}
