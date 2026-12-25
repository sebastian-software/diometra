use super::*;
use diometra_core::targets::{self, Candidate, Targets};

#[derive(Deserialize, serde::Serialize)]
pub(super) struct Target {
    excluded: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    clipped: Option<bool>,
    pub inline: bool,
    fragments: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    boxes: Vec<[f64; 4]>,
    sampling: String,
    samples: Vec<Sample>,
}

impl Target {
    pub(super) fn in_view(&self) -> bool {
        matches!(self.sampling.as_str(), "attempted" | "limit")
    }
}

#[derive(Deserialize, serde::Serialize)]
struct Sample {
    x: f64,
    y: f64,
    inside: bool,
    hit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relation: Option<String>,
}

pub(super) fn analyze(snapshot: &Snapshot) -> Result<Option<Targets>, String> {
    match snapshot.targets_version {
        None => return Ok(None),
        Some(1) => (),
        Some(_) => return Err("unsupported targets version".into()),
    }
    let mut candidates = Vec::new();
    let mut parts = std::collections::BTreeMap::new();
    for (id, row) in snapshot.rows.iter().enumerate() {
        let Some(t) = &row.target else {
            if row.control && row.has_box {
                return Err("missing target data".into());
            }
            continue;
        };
        if !t.boxes.is_empty() {
            if t.boxes.len() != t.fragments || !(2..=32).contains(&t.fragments) {
                return Err("invalid fragment count".into());
            }
            let [left, top, width, height] = row.rect;
            let boxes = t
                .boxes
                .iter()
                .map(|&[x, y, w, h]| {
                    Rect::new(x, y, w, h)
                        .filter(|_| {
                            w > 0.
                                && h > 0.
                                && x >= left - 0.01
                                && y >= top - 0.01
                                && x + w <= left + width + 0.01
                                && y + h <= top + height + 0.01
                        })
                        .ok_or("invalid target fragment")
                })
                .collect::<Result<Vec<_>, _>>()?;
            parts.insert(id, boxes);
        }
        candidates.push(Candidate {
            id,
            rect: row.input()?.rect,
            inline: t.inline,
            excluded: t.excluded.is_some(),
            samples: t.samples.len(),
            hits: t.samples.iter().filter(|s| s.inside).count(),
        });
    }
    Ok(Some(targets::analyze_with_fragments(&candidates, &parts)))
}

impl Measurement {
    pub(super) fn target_summary(&self) -> Option<Value> {
        let t = self.targets.as_ref()?;
        let i = &t.index;
        Some(
            json!({"diameter":targets::DIAMETER,"candidates":i.count("all"),"small":i.count("small"),
            "intersectingTargets":i.count("intersection"),"intersectingPairs":t.intersecting_pairs,"inline":i.count("inline"),"excluded":i.count("excluded"),
            "hitMismatch":i.count("hitMismatch"),"unsampled":i.count("unsampled"),
            "pairsChecked":t.checked,"truncated":t.truncated}),
        )
    }

    pub(super) fn target_evidence(&self, id: usize) -> Value {
        let row = &self.snapshot.rows[id];
        let rect = row.input().expect("validated row").rect;
        let peers = self.targets.as_ref().and_then(|t| t.conflicts.get(&id));
        let examples = peers.into_iter().flat_map(|p| &p.examples).map(|(p, d)| {
            let peer = &self.snapshot.rows[*p].target;
            let fragmented = [&row.target, peer]
                .into_iter()
                .flatten()
                .any(|t| !t.boxes.is_empty());
            json!({"peer":self.reference(*p),"peerTarget":peer,
                "spacingBasis":if fragmented {"client-rects"} else {"bounding-box"},
                "spacing":{
                    "horizontalGap":d.horizontal_gap,"verticalGap":d.vertical_gap,
                    "rectanglesOverlap":d.rectangles_overlap,
                    "spacingCirclesOverlap":d.spacing_circles_overlap(),
                    "circleOverlapsPeerRect":d.circle_overlaps_peer_rect(),
                    "hitAreaOverlap":"unknown"
                },
                "centerDistance":d.center_distance,"centerToBox":d.box_distance,
                "circleClearance":d.circle_clearance,"targetClearance":d.target_clearance})
        });
        let mut misses = std::collections::BTreeMap::new();
        for sample in row
            .target
            .iter()
            .flat_map(|t| &t.samples)
            .filter(|s| !s.inside)
        {
            *misses
                .entry(sample.relation.as_deref().unwrap_or("unknown"))
                .or_insert(0usize) += 1;
        }
        let mut evidence = json!({"basis":"bounding-box","center":targets::center(rect),"small":targets::small(rect),
            "target":row.target,"intersectionCount":peers.map_or(0,|p|p.count),"examples":examples.collect::<Vec<_>>()});
        if !misses.is_empty() {
            evidence["hitRelations"] = json!(misses);
        }
        evidence
    }
}
