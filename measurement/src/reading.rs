use super::*;
use diometra_core::{
    attention,
    reading::{self, Node, Reading},
};

#[derive(Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Heading {
    pub fragments: Vec<[f64; 4]>,
    pub font_size: f64,
    pub line_height: String,
    pub width: f64,
    pub max_width: String,
    pub wrap: String,
    pub hard_break: bool,
    pub truncated: bool,
    pub writing_mode: String,
    #[serde(default)]
    pub labels_section: bool,
}
impl Heading {
    pub fn lines(&self) -> Option<Vec<f64>> {
        if self.truncated || self.writing_mode != "horizontal-tb" {
            return None;
        }
        reading::line_widths(&self.fragments)
    }
    pub fn report(&self) -> Value {
        let lines = self.lines();
        json!({"lines":lines.as_ref().map(Vec::len),"widths":lines,"fontSize":self.font_size,
            "lineHeight":self.line_height,"width":self.width,"maxWidth":self.max_width,
            "wrap":self.wrap,"hardBreak":self.hard_break,"writingMode":self.writing_mode,
            "fragments":self.fragments.len(),"truncated":self.truncated})
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Active {
    chain: Vec<String>,
    focus_visible: bool,
    outline_offset: String,
    samples: Vec<Value>,
}

pub(super) fn analyze(rows: &[Row]) -> Result<Reading, String> {
    let nodes = rows
        .iter()
        .map(|r| {
            Ok(Node {
                parent: r.parent,
                content_box: r.content_box,
                inline_action: r.inline && r.inline_action,
                rect: r.input()?.rect,
                flow: r.has_box && !matches!(r.position.as_str(), "absolute" | "fixed"),
                section: r.section,
                heading: r.heading.is_some(),
                heading_fragments: r
                    .heading
                    .as_ref()
                    .filter(|h| !h.truncated && h.writing_mode == "horizontal-tb")
                    .map(|h| h.fragments.as_slice()),
                labels_section: r.heading.as_ref().is_some_and(|h| h.labels_section),
                lines: r.heading.as_ref().and_then(Heading::lines),
                focused: r.focus.is_some(),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(reading::analyze(&nodes))
}

fn edge(line: &Line) -> bool {
    line.0 > 0. && !matches!(line.1.as_str(), "none" | "hidden") && !shadow::transparent(&line.2)
}

impl Measurement {
    /// Preserve the existing line grouping and uncertainty when a shot outlives its measurement.
    pub fn heading_lines(&self) -> impl Iterator<Item = (usize, Option<usize>)> + '_ {
        self.snapshot
            .rows
            .iter()
            .enumerate()
            .filter_map(|(id, row)| {
                let heading = row.heading.as_ref()?;
                Some((id, heading.lines().map(|lines| lines.len())))
            })
    }

    pub(super) fn separator(&self, id: usize) -> bool {
        let r = &self.reading.links[id];
        let current = &self.snapshot.rows[r.section.unwrap_or(id)];
        r.previous.is_some_and(|p| {
            let prev = &self.snapshot.rows[p];
            edge(&current.edges[0])
                || edge(&prev.edges[2])
                || prev.tag == "hr"
                || (current.fill != prev.fill
                    && (!shadow::transparent(&current.fill) || !shadow::transparent(&prev.fill)))
        })
    }

    pub(super) fn reading_evidence(&self, name: &str, id: usize) -> Value {
        let row = &self.snapshot.rows[id];
        match name {
            "rhythm"=>{
                let r=&self.reading.links[id];
                let neighbor = |p| {
                    let mut reference = self.reference(p);
                    let row = &self.snapshot.rows[p];
                    reference["tag"] = json!(row.tag);
                    reference["inline"] = json!(row.inline);
                    reference
                };
                json!({"relation":r.relation,"section":r.section.map(|p|self.reference(p)),
                    "previous":r.previous.map(|p|self.reference(p)),"following":r.following.map(neighbor),
                    "inlineAction":r.inline_action.map(neighbor),
                    "beforeContentGap":r.content_gap,"previousContent":r.previous_content.map(|p|self.reference(p)),
                    "headingBottomRule":row.heading.as_ref().map(|_|edge(&row.edges[2])),
                    "boxGap":r.box_gap,"beforeGroup":r.outer,"headingToBody":row.heading.as_ref().and(r.inner),"insideGroup":r.inner,
                    "outerMinusInner":r.outer.zip(r.inner).map(|(a,b)|a-b),
                    "labelsSection":row.heading.as_ref().is_some_and(|h|h.labels_section),
                    "separatorSignal":self.separator(id)})
            }
            "wrapping"=>row.heading.as_ref().map(Heading::report).unwrap_or_default(),
            _=>row.focus.as_ref().map(|a|json!({"chain":a.chain,"focusVisible":a.focus_visible,
                "samples":a.samples,"outline":row.outline,"outlineOffset":a.outline_offset,"shadow":row.shadow,
                "inViewportSamples":a.samples.len(),"selfHits":a.samples.iter().filter(|v|v["inside"]==true).count()})).unwrap_or_default()
        }
    }

    // The target and a band of neighboring content in original PNG pixels.
    // Called only for a paired screenshot after checking the record IDs.
    pub fn context_pixels(&self, id: usize, meta: &Value, topic: &str) -> Option<Value> {
        let [mut x, mut y, mut w, mut h] = self.snapshot.rows.get(id)?.rect;
        let peer = match topic {
            "hierarchy" => self.hierarchy.as_ref()?.comparisons.get(&id)?.peer,
            "targets" => Some(
                self.targets
                    .as_ref()?
                    .conflicts
                    .get(&id)?
                    .examples
                    .first()?
                    .0,
            ),
            _ => None,
        };
        if let Some(peer) = peer {
            let [px, py, pw, ph] = self.snapshot.rows.get(peer)?.rect;
            w = (x + w).max(px + pw) - x.min(px);
            h = (y + h).max(py + ph) - y.min(py);
            x = x.min(px);
            y = y.min(py);
        }
        let [sx, sy] = self.snapshot.scroll;
        let clip = &meta["clip"];
        let left = clip["x"].as_f64()? - sx;
        let top = clip["y"].as_f64()? - sy;
        let cw = clip["width"].as_f64()?;
        let ch = clip["height"].as_f64()?;
        if (peer.is_some() || topic == "hierarchy")
            && (x < left || y < top || x + w > left + cw || y + h > top + ch)
        {
            return None;
        }
        if x + w <= left || y + h <= top || x >= left + cw || y >= top + ch {
            return None;
        }
        let scale_x = meta["width"].as_f64()? / cw;
        let scale_y = meta["height"].as_f64()? / ch;
        let links = &self.reading.links[id];
        let above = links
            .section
            .filter(|&s| s != id && links.relation != "flow-neighbors")
            .map_or(y, |s| self.snapshot.rows[s].rect[1].min(y));
        let pad = 64.;
        let start = (above - links.box_gap.unwrap_or(0.).clamp(0., 256.) - pad).max(y - 512.);
        let bottom = links.following.map_or(y + h, |p| {
            self.snapshot.rows[p].rect[1].min(y + h + 256.).max(y + h)
        });
        let x0 = ((x - left - pad).max(0.) * scale_x).floor();
        let y0 = ((start - top).max(0.) * scale_y).floor();
        let x1 = ((x + w + pad - left).min(cw) * scale_x)
            .ceil()
            .min(meta["width"].as_f64()?);
        let y1 = ((bottom + pad - top).min(ch) * scale_y)
            .ceil()
            .min(meta["height"].as_f64()?);
        Some(json!({"x":x0,"y":y0,"width":x1-x0,"height":y1-y0}))
    }

    pub fn attention(&self, topics: &[String], limit: usize) -> Result<Value, String> {
        self.attention_page(topics, 0, limit)
    }

    pub fn attention_page(
        &self,
        topics: &[String],
        offset: usize,
        limit: usize,
    ) -> Result<Value, String> {
        if self.snapshot.reading_version != Some(1) {
            return Err("reading data unavailable, measure again".into());
        }
        if topics.iter().any(|t| t == "targets") && self.targets.is_none() {
            return Err("targets unavailable, capture with --targets".into());
        }
        if topics.iter().any(|t| t == "hierarchy") && self.hierarchy.is_none() {
            return Err("hierarchy unavailable, capture with --hierarchy".into());
        }
        if !(1..=100).contains(&limit)
            || topics.iter().any(|t| {
                !matches!(
                    t.as_str(),
                    "rhythm" | "wrapping" | "focus" | "hierarchy" | "targets"
                )
            })
        {
            return Err(
                "choose rhythm, wrapping, focus, hierarchy or targets and limit 1..100".into(),
            );
        }
        let mut items = Vec::new();
        let mut total = 0;
        for (i, row) in self.snapshot.rows.iter().enumerate() {
            let mut add = |topic: &str, reason: Option<&str>| {
                if let Some(reason) = reason
                    && (topics.is_empty() || topics.iter().any(|t| t == topic))
                {
                    total += 1;
                    if total > offset && items.len() < limit {
                        items.push(json!({"topic":topic,"reason":reason,"evidence":self.evidence(topic,i)}));
                    }
                }
            };
            if let Some(t) = &row.target
                && let Some(peers) = self.targets.as_ref().and_then(|t| t.conflicts.get(&i))
            {
                add("targets", attention::target_spacing(peers.count, t.inline));
            }
            if let Some(c) = self.hierarchy.as_ref().and_then(|h| h.comparisons.get(&i)) {
                add(
                    "hierarchy",
                    match c.status {
                        "levelDifference" => Some("peer-heading-levels"),
                        "roleDifference" => Some("peer-heading-roles"),
                        _ => None,
                    },
                );
            }
            if self.reading.links[i].relation == "section-children" {
                add(
                    "rhythm",
                    attention::proximity(&self.reading.links[i], self.separator(i)),
                );
            }
            if let Some(h) = &row.heading {
                add(
                    "rhythm",
                    attention::proximity(&self.reading.links[i], self.separator(i)),
                );
                if let Some(widths) = h.lines() {
                    add("wrapping", attention::wrap(&widths, h.hard_break))
                }
            }
            if let Some(f) = &row.focus {
                add(
                    "focus",
                    attention::focus(
                        f.samples.len(),
                        f.samples.iter().filter(|s| s["inside"] == true).count(),
                    ),
                )
            }
        }
        let mut result = json!({"schema":"diometra.attention/1","profile":if self.hierarchy.is_some() {"reading/2"}else{"reading/1"},"total":total,"items":items});
        if (topics.is_empty() || topics.iter().any(|t| t == "targets"))
            && let Some(summary) = self.target_summary()
        {
            result["targetsProfile"] = json!("wcag-2.5.8-geometry/1");
            result["targetsCoverage"] = summary;
        }
        Ok(result)
    }
}
