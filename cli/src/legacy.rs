//! Accept the four original, versioned file formats at the CLI input boundary.
//! Never rewrite a selector, CSS string or another value in captured content.
use serde::{Deserialize, Deserializer};
use serde_json::Value;

pub fn schema<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let name = String::deserialize(d)?;
    Ok(match name.as_str() {
        "eupal.snapshot/1" => "diometra.snapshot/1".into(),
        "eupal.graph/1" => "diometra.graph/1".into(),
        _ => name,
    })
}

pub fn is_views(name: &Value) -> bool {
    matches!(name.as_str(), Some("diometra.views/1" | "eupal.views/1"))
}

pub fn read_measurement(mut value: Value) -> Result<crate::measurement::Measurement, String> {
    if value["schema"] == "eupal.measurement/1" {
        value["schema"] = "diometra.measurement/1".into();
    }
    crate::measurement::Measurement::decode(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn replay_pre_rename_files_without_changing_content_or_versions() {
        let mut data: Value =
            serde_json::from_str(include_str!("../../examples/desktop.json")).unwrap();
        data["schema"] = json!("eupal.snapshot/1");
        data["nodes"][0]["key"] = json!("eupal.snapshot/1");
        let s = crate::snapshot::decode(&serde_json::to_vec(&data).unwrap()).unwrap();
        assert_eq!(s.nodes[0].key, "eupal.snapshot/1");
        assert_eq!(
            serde_json::to_value(s).unwrap()["schema"],
            "diometra.snapshot/1"
        );
        data["schema"] = json!("eupal.snapshot/2");
        assert!(crate::snapshot::decode(&serde_json::to_vec(&data).unwrap()).is_err());

        let mut graph: Value =
            serde_json::from_str(include_str!("../../examples/tokens.json")).unwrap();
        graph["schema"] = json!("eupal.graph/1");
        let graph: crate::css::graph::Graph = serde_json::from_value(graph).unwrap();
        assert_eq!(
            serde_json::to_value(graph).unwrap()["schema"],
            "diometra.graph/1"
        );

        assert!(is_views(&json!("eupal.views/1")));
        assert!(!is_views(&json!("eupal.views/2")));
        let mut v: Value =
            serde_json::from_str(include_str!("../../examples/targets.json")).unwrap();
        v["schema"] = json!("eupal.measurement/1");
        assert_eq!(
            read_measurement(v.clone()).unwrap().summary()["schema"],
            "diometra.report/1"
        );
        v["schema"] = json!("eupal.measurement/2");
        assert!(read_measurement(v).is_err());
    }
}
