use super::*;
use diometra_core::targets::{self, Candidate, Targets};

#[derive(Deserialize, serde::Serialize)]
pub(super) struct Target {
    excluded: Option<String>,
    pub inline: bool,
    fragments: usize,
    sampling: String,
    samples: Vec<Sample>,
}

#[derive(Deserialize, serde::Serialize)]
struct Sample {
    x: f64,
    y: f64,
    inside: bool,
    hit: Option<String>,
}

pub(super) fn analyze(snapshot: &Snapshot) -> Result<Option<Targets>, String> {
    match snapshot.targets_version {
        None => return Ok(None),
        Some(1) => (),
        Some(_) => return Err("unsupported targets version".into()),
    }
    let mut candidates = Vec::new();
    for (id, row) in snapshot.rows.iter().enumerate() {
        let Some(t) = &row.target else {
            if row.control && row.has_box {
                return Err("missing target data".into());
            }
            continue;
        };
        candidates.push(Candidate {
            id,
            rect: row.input()?.rect,
            inline: t.inline,
            excluded: t.excluded.is_some(),
            samples: t.samples.len(),
            hits: t.samples.iter().filter(|s| s.inside).count(),
        });
    }
    Ok(Some(targets::analyze(&candidates)))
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
            json!({"peer":self.reference(*p),"peerTarget":self.snapshot.rows[*p].target,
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
        json!({"basis":"bounding-box","center":targets::center(rect),"small":targets::small(rect),
            "target":row.target,"intersectionCount":peers.map_or(0,|p|p.count),"examples":examples.collect::<Vec<_>>()})
    }
}
