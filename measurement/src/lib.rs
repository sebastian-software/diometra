mod hierarchy;
mod overlays;
pub mod reading;
mod targets;
use diometra_core::{
    Rect,
    instruments::{self, Input, Line, Report},
    shadow,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    parent: Option<usize>,
    target: Option<targets::Target>,
    title: Option<hierarchy::Candidate>,
    heading: Option<reading::Heading>,
    section: Option<[f64; 2]>,
    focus: Option<reading::Active>,
    selector: String,
    tag: String,
    role: Option<String>,
    control: bool,
    #[serde(rename = "box")]
    has_box: bool,
    #[serde(default)]
    content_box: bool,
    #[serde(default)]
    inline: bool,
    #[serde(default)]
    inline_action: bool,
    rect: [f64; 4],
    fill: String,
    image: bool,
    radii: [String; 4],
    edges: [Line; 4],
    outline: Line,
    border_image: bool,
    shadow: String,
    z: String,
    position: String,
    item: bool,
    triggers: Vec<String>,
    top: Vec<String>,
    overflow: [String; 2],
}

impl Row {
    fn input(&self) -> Result<Input<'_>, String> {
        let [x, y, w, h] = self.rect;
        Ok(Input {
            parent: self.parent,
            rect: Rect::new(x, y, w, h).ok_or("invalid measurement rectangle")?,
            has_box: self.has_box,
            control: self.control,
            fill: &self.fill,
            image: self.image,
            edges: &self.edges,
            outline: &self.outline,
            border_image: self.border_image,
            shadow: &self.shadow,
            position: &self.position,
            z: &self.z,
            item: self.item,
            triggers: &self.triggers,
            top: &self.top,
            overflow: &self.overflow,
        })
    }
}

#[derive(Deserialize)]
struct Snapshot {
    #[serde(rename = "targetsVersion")]
    targets_version: Option<u32>,
    #[serde(rename = "hierarchyVersion")]
    hierarchy_version: Option<u32>,
    #[serde(rename = "readingVersion")]
    reading_version: Option<u32>,
    schema: String,
    scope: String,
    viewport: [f64; 2],
    scroll: [f64; 2],
    rows: Vec<Row>,
}

pub struct Measurement {
    targets: Option<diometra_core::targets::Targets>,
    hierarchy: Option<diometra_core::hierarchy::Hierarchy>,
    snapshot: Snapshot,
    report: Report,
    reading: diometra_core::reading::Reading,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub instrument: Option<String>,
    pub group: Option<String>,
    pub row: Option<usize>,
    pub offset: Option<usize>,
    pub limit: Option<usize>,
}

impl Measurement {
    pub fn decode(v: Value) -> Result<Self, String> {
        let snapshot: Snapshot = serde_json::from_value(v).map_err(|e| e.to_string())?;
        if snapshot.schema != "diometra.measurement/1" {
            return Err("unknown measurement schema".into());
        }
        let report = instruments::measure(
            &snapshot
                .rows
                .iter()
                .map(Row::input)
                .collect::<Result<Vec<_>, _>>()?,
        )?;
        let reading = reading::analyze(&snapshot.rows)?;
        Ok(Self {
            targets: targets::analyze(&snapshot)?,
            hierarchy: hierarchy::analyze(&snapshot)?,
            snapshot,
            report,
            reading,
        })
    }

    pub fn summary(&self) -> Value {
        let r = &self.report;
        let (s, b, e, z) = (&r.surfaces, &r.borders, &r.elevation, &r.stacking);
        let occurrences =
            |index: &instruments::Index, k: &str| index.0.get(k).map_or(0, |g| g.occurrences);
        let mut summary = json!({"schema":"diometra.report/1","scope":self.snapshot.scope,"viewport":self.snapshot.viewport,
          "scroll":self.snapshot.scroll,"rows":r.facts.len(),"boxes":r.boxes,
          "surfaces":{"elements":s.count("all"),"controls":s.count("control"),"nested":s.count("nested"),
            "nestedFrames":s.count("nestedFrame"),"directNestedFrames":s.count("directNestedFrame"),"nestedFrameControls":s.count("nestedFrameControl"),
            "maxDepth":r.facts.iter().map(|f|f.depth).max().unwrap_or(0),"combinations":s.distinct("combination:")},
          "borders":{"elements":b.count("edges"),"edges":occurrences(b,"edges"),"frames":b.count("frame"),
            "mixedFrames":b.count("mixedFrame"),"single":b.count("single"),"partial":b.count("partial"),
            "outlines":b.count("outline"),"borderImages":b.count("borderImage"),"lines":b.distinct("line:")},
          "elevation":{"elements":e.count("declared"),"candidates":e.count("candidate"),"recipes":e.distinct("recipe:"),
            "layers":occurrences(e,"layers"),"unparsedLayers":occurrences(e,"unparsed"),"ringElements":e.count("ring"),
            "insetElements":e.count("inset"),"outerElements":e.count("outer"),
            "outerHardOffsetElements":e.count("outer:hardOffset"),"insetHardOffsetElements":e.count("inset:hardOffset"),"multiLayerElements":e.count("multiple")},
          "stacking":{"contexts":z.count("contexts"),"numeric":z.count("numeric"),"values":z.distinct("z:"),
            "inactiveZ":z.count("inactiveZ"),"topLayer":z.count("topLayer"),"underOverflow":z.count("underOverflow"),
            "peerPairsChecked":r.pairs_checked,"overlappingPairs":r.overlaps,"truncated":r.truncated}});
        if self.snapshot.reading_version == Some(1) {
            let t = &self.reading;
            summary["rhythm"] = json!({"headings":t.rhythm.count("heading"),"paired":t.rhythm.count("paired"),"sectionPairs":t.rhythm.count("sectionPair")});
            summary["wrapping"] = json!({"headings":t.wrapping.count("all"),"multiline":t.wrapping.count("multiline"),"unknown":t.wrapping.count("unknown")});
            summary["focus"] = json!({"active":t.focus.count("active")});
        }
        if let Some(h) = &self.hierarchy {
            summary["hierarchy"] = json!({"titles":h.index.count("all"),"pairs":h.index.count("pairs"),
             "levelDifferences":h.index.count("levelDifference"),"roleDifferences":h.index.count("roleDifference"),
             "unpaired":h.index.count("unpaired"),"unknown":h.index.count("unknown")});
        }
        if let Some(t) = self.target_summary() {
            summary["targets"] = t
        }
        summary
    }

    pub fn row_reference(&self, id: usize) -> Option<Value> {
        self.snapshot.rows.get(id).map(|_| self.reference(id))
    }

    fn reference(&self, id: usize) -> Value {
        let row = &self.snapshot.rows[id];
        json!({"id":id,"selector":row.selector,"rect":row.rect})
    }

    fn evidence(&self, instrument: &str, id: usize) -> Value {
        let a = &self.snapshot.rows[id];
        let f = &self.report.facts[id];
        let mut v = self.reference(id);
        v["tag"] = json!(a.tag);
        v["role"] = json!(a.role);
        v["control"] = json!(a.control);
        v["facts"] = match instrument {
            "targets" => self.target_evidence(id),
            "hierarchy" => self.hierarchy_evidence(id),
            "rhythm" | "wrapping" | "focus" => self.reading_evidence(instrument, id),
            "surfaces" => {
                json!({"depth":f.depth,"fill":a.fill,"image":a.image,"radii":a.radii,"edges":a.edges,
                "shadow":a.shadow,"insets":f.insets,"enclosingFrame":f.enclosing_frame.map(|p|self.reference(p)),"enclosing":f.enclosing.map(|p|{
                    let mut parent=self.reference(p);
                    parent["radii"]=json!(self.snapshot.rows[p].radii);
                    parent["control"]=json!(self.snapshot.rows[p].control);
                    parent
                })})
            }
            "borders" => {
                json!({"edges":a.edges,"outline":a.outline,"borderImage":a.border_image,"radii":a.radii})
            }
            "elevation" => {
                json!({"recipe":a.shadow,"layers":shadow::layers(&a.shadow).map(|(raw,l)|match l {
                Some(l)=>json!({"x":l.x,"y":l.y,"blur":l.blur,"spread":l.spread,"inset":l.inset,"color":l.color,"kind":l.kind()}),
                None=>json!({"unparsed":raw})
            }).collect::<Vec<_>>()})
            }
            _ => json!({"z":a.z,"position":a.position,"flexOrGridItem":a.item,"reasons":f.reasons,
                "parentContext":f.parent_context.map(|p|{
                    let mut parent=self.reference(p);
                    parent["z"]=json!(self.snapshot.rows[p].z);
                    parent["reasons"]=json!(self.report.facts[p].reasons);
                    parent
                }),
                "overflowAncestor":f.overflow_ancestor.map(|p|json!({"element":self.reference(p),"overflow":self.snapshot.rows[p].overflow})),
                "overlapCount":f.overlaps.len(),"overlapExamples":f.overlaps.iter().take(5).map(|&(p,area)|
                    json!({"peer":self.reference(p),"area":area,"z":self.snapshot.rows[p].z})).collect::<Vec<_>>()}),
        };
        v
    }

    pub fn query(&self, q: Query) -> Result<Value, String> {
        self.query_ordered(q, false)
    }

    pub fn query_ordered(&self, q: Query, viewport_first: bool) -> Result<Value, String> {
        let Some(name) = q.instrument else {
            if q.row.is_some() || q.group.is_some() || q.limit.is_some() || q.offset.is_some() {
                return Err("choose an instrument".into());
            }
            return Ok(self.summary());
        };
        let index = match name.as_str() {
            "targets" => {
                &self
                    .targets
                    .as_ref()
                    .ok_or("targets unavailable, capture with --targets")?
                    .index
            }
            "hierarchy" => {
                &self
                    .hierarchy
                    .as_ref()
                    .ok_or("hierarchy unavailable, capture with --hierarchy")?
                    .index
            }
            "rhythm" | "wrapping" | "focus" if self.snapshot.reading_version != Some(1) => {
                return Err("reading data unavailable, measure again".into());
            }
            "rhythm" => &self.reading.rhythm,
            "wrapping" => &self.reading.wrapping,
            "focus" => &self.reading.focus,
            "surfaces" => &self.report.surfaces,
            "borders" => &self.report.borders,
            "elevation" => &self.report.elevation,
            "stacking" => &self.report.stacking,
            _ => return Err("unknown instrument".into()),
        };
        if let Some(id) = q.row {
            if q.group.is_some() || q.limit.is_some() || q.offset.is_some() {
                return Err("row selects one item without group, limit or offset".into());
            }
            if id >= self.snapshot.rows.len() {
                return Err("unknown measurement row".into());
            }
            let groups: Vec<_> = index
                .0
                .iter()
                .filter(|(_, group)| group.elements.contains(&id))
                .map(|(key, _)| key)
                .collect();
            return Ok(
                json!({"schema":"diometra.report/1","instrument":name,"row":id,
                "groups":groups,"total":1,"items":[self.evidence(&name,id)]}),
            );
        }
        let offset = q.offset.unwrap_or(0);
        let limit = q.limit.unwrap_or(if q.group.is_some() { 5 } else { 25 });
        if !(1..=100).contains(&limit) {
            return Err("limit must be 1..100".into());
        }
        let mut v =
            json!({"schema":"diometra.report/1","instrument":name,"offset":offset,"limit":limit});
        if name == "targets" {
            v["coverage"] = json!(self.target_summary());
        }
        if name == "stacking" {
            v["overlapScanTruncated"] = json!(self.report.truncated);
        }
        if let Some(key) = q.group {
            // The same exact key can disappear between captures.
            let empty = instruments::Group::default();
            let g = index.0.get(&key).unwrap_or(&empty);
            v["observed"] = json!(!g.elements.is_empty());
            v["group"] = json!(key);
            v["total"] = json!(g.elements.len());
            let mut ids = std::borrow::Cow::Borrowed(g.elements.as_slice());
            if viewport_first && name == "targets" {
                v["order"] = json!("viewport-first");
                ids.to_mut().sort_by_key(|&id| {
                    self.snapshot.rows[id]
                        .target
                        .as_ref()
                        .is_none_or(|t| !t.in_view())
                });
            }
            v["items"] = json!(
                ids.iter()
                    .skip(offset)
                    .take(limit)
                    .map(|&id| if name == "hierarchy" && key == "outline" {
                        self.outline(id)
                    } else {
                        self.evidence(&name, id)
                    })
                    .collect::<Vec<_>>()
            );
        } else {
            v["total"] = json!(index.0.len());
            let groups = index.0.iter().skip(offset).take(limit).map(|(key,g)| {
                json!({"group":key,"elements":g.elements.len(),"occurrences":g.occurrences,"example":g.elements[0]})
            });
            v["items"] = Value::Array(groups.collect());
        }
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Value {
        serde_json::from_str(include_str!("../../examples/instruments.json")).unwrap()
    }
    #[test]
    fn invalid_parents_and_versions_do_not_replay() {
        let mut v = fixture();
        v["rows"][0]["parent"] = json!(0);
        assert!(Measurement::decode(v).is_err());
        let mut v = fixture();
        v["schema"] = json!("diometra.measurement/2");
        assert!(Measurement::decode(v).is_err());
    }
    #[test]
    fn frozen_spacing_distinguishes_rectangles_circles_and_hits() {
        let snapshot = serde_json::from_str(include_str!("../../examples/targets.json")).unwrap();
        let m = Measurement::decode(snapshot).unwrap();
        let summary = m.summary();
        assert_eq!(summary["targets"]["intersectingTargets"], 2);
        assert_eq!(summary["targets"]["intersectingPairs"], 1);
        let hints = m.attention(&["targets".into()], 5).unwrap();
        assert_eq!(hints["total"], 2);
        for item in hints["items"].as_array().unwrap() {
            let example = &item["evidence"]["facts"]["examples"][0];
            assert_eq!(example["circleClearance"], -4.);
            assert_eq!(example["targetClearance"], 0.);
            assert_eq!(
                example["spacing"],
                json!({
                    "horizontalGap":4., "verticalGap":0., "rectanglesOverlap":false,
                    "spacingCirclesOverlap":true, "circleOverlapsPeerRect":false,
                    "hitAreaOverlap":"unknown"
                })
            );
        }
    }

    #[test]
    fn quadratic_overlap_work_is_bounded_and_flagged() {
        let mut v = fixture();
        let mut peer = v["rows"][8].clone();
        peer["parent"] = Value::Null;
        v["rows"] = Value::Array(vec![peer; 318]);
        let m = Measurement::decode(v).unwrap();
        assert_eq!(m.summary()["stacking"]["peerPairsChecked"], 50000);
        assert_eq!(m.summary()["stacking"]["truncated"], true);
    }
}
