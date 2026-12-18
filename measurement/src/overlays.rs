//! Row references and values needed for a page overlay. The original snapshot
//! supplies positions and selectors. Consumers never need to match live CSS.
use super::*;

impl Measurement {
    pub fn overlays(&self) -> Result<Value, String> {
        if self.snapshot.reading_version != Some(1) {
            return Err("missing reading data".into());
        }
        let targets = self.targets.as_ref().ok_or("missing target data")?;
        let ids = |index: &instruments::Index, key: &str| {
            index
                .0
                .get(key)
                .map(|g| g.elements.clone())
                .unwrap_or_default()
        };
        let buttons = ids(&targets.index, "all")
            .into_iter()
            .map(|id| {
                let r = self.snapshot.rows[id].input()?.rect;
                let peers = targets.conflicts.get(&id);
                Ok(json!({"id":id, "small":diometra_core::targets::small(r),
                "intersections":peers.map_or(0, |p|p.count),
                "peer":peers.and_then(|p|p.examples.first()).map(|p|p.0)}))
            })
            .collect::<Result<Vec<Value>, String>>()?;
        let wrapping = ids(&self.reading.wrapping, "all")
            .into_iter()
            .map(|id| {
                let h = &self.snapshot.rows[id].heading;
                json!({"id":id,"widths":h.as_ref().and_then(reading::Heading::lines)})
            })
            .collect::<Vec<_>>();
        // A lead heading carries the same outer gap as its section, plus
        // the inner gap to the following content. Draw that boundary once.
        let mut represented = vec![false; self.snapshot.rows.len()];
        for id in ids(&self.reading.rhythm, "sectionHeading") {
            if let Some(section) = self.reading.links[id].section {
                represented[section] = true;
            }
        }
        let rhythm = ids(&self.reading.rhythm, "all")
            .into_iter()
            .filter_map(|id| {
                let link = &self.reading.links[id];
                if represented[id] || (link.outer.is_none() && link.inner.is_none()) {
                    return None;
                }
                Some(
                    json!({"id":id,"outer":link.outer,"inner":link.inner,"section":link.section,
                "previous":link.previous,"following":link.following,"relation":link.relation}),
                )
            })
            .collect::<Vec<_>>();
        Ok(json!({"summary":self.summary(),"targets":buttons,"rhythm":rhythm,"wrapping":wrapping}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lead_heading_represents_its_section_boundary() {
        let mut v: Value =
            serde_json::from_str(include_str!("../../examples/reading.json")).unwrap();
        v["targetsVersion"] = json!(1);
        for row in v["rows"].as_array_mut().unwrap() {
            if row["control"] == true {
                row["target"] =
                    json!({"inline":false,"fragments":1,"sampling":"outside","samples":[]});
            }
        }
        let m = Measurement::decode(v).unwrap();
        let data = m.overlays().unwrap();
        let rows = data["rhythm"].as_array().unwrap();
        assert!(rows.iter().any(|r| r["id"] == 9 && r["section"] == 6));
        assert!(rows.iter().all(|r| r["id"] != 6));
        assert_eq!(m.summary()["rhythm"]["sectionPairs"], 3);
    }
}
