//! Facts provided by Blink. Keep the matched-rule order instead of sorting
//! selector strings in Rust (nesting, @scope and layer order matter).
use super::*;
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Rule {
    pub id: usize,
    pub origin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tree: Option<u64>,
    pub layer: Vec<String>,
    pub selectors: Vec<Value>,
    pub conditions: Vec<String>,
    pub inactive: bool,
    pub uncertain: bool,
}

impl Rule {
    pub fn from_match(m: &Value, id: usize) -> Self {
        let r = &m["rule"];
        let selectors: Vec<_> = rows(&m["matchingSelectors"])
            .filter_map(|s| s.as_u64())
            .map(|i| &r["selectorList"]["selectors"][i as usize])
            .map(|s| {
                let p = &s["specificity"];
                json!({"text":s["text"],"specificity":[p["a"],p["b"],p["c"]]})
            })
            .collect();
        let mut inactive = false;
        let mut conditions = vec![];
        for k in [
            "media",
            "supports",
            "containerQueries",
            "scopes",
            "startingStyles",
        ] {
            for c in rows(&r[k]) {
                if let Some(t) = c["text"].as_str() {
                    conditions.push(format!("{k}: {t}"))
                }
                if c["active"] == false
                    || (rows(&c["mediaList"]).next().is_some()
                        && rows(&c["mediaList"]).all(|m| m["active"] == false))
                {
                    inactive = true
                }
            }
        }
        let mut uncertain = rows(&r["startingStyles"]).next().is_some();
        let layer = rows(&r["layers"])
            .map(|l| {
                if let Some(s) = l["text"].as_str().filter(|s| !s.is_empty()) {
                    return s.to_owned();
                }
                if l["range"].is_null() {
                    uncertain = true
                }
                format!("anonymous:{}:{}", l["styleSheetId"], l["range"])
            })
            .collect();
        let origin = r["origin"].as_str().unwrap_or("regular").to_owned();
        let tree = r["originTreeScopeNodeId"].as_u64();
        uncertain |= origin == "injected"
            || (tree.is_none()
                && r["selectorList"]["text"].as_str().is_some_and(|s| {
                    s.contains("::slotted") || s.contains(":host") || s.contains("::part")
                }));
        Self {
            id,
            origin,
            tree,
            selectors,
            conditions,
            inactive,
            layer,
            uncertain,
        }
    }
}

#[derive(Default, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scope {
    pub direction: String,
    pub writing_mode: String,
    pub values: BTreeMap<String, Option<String>>,
    pub animated: Vec<String>,
    pub shadow: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default)]
    pub slotted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registration {
    pub inherits: bool,
    pub initial: Option<String>,
    pub syntax: String,
    pub range: Value,
}
pub(super) fn registrations(m: &Value) -> BTreeMap<String, Registration> {
    let mut regs = BTreeMap::new();
    for r in rows(&m["cssPropertyRules"]) {
        let Some(n) = r["propertyName"]["text"].as_str() else {
            continue;
        };
        let get = |name: &str| {
            rows(&r["style"]["cssProperties"])
                .filter(|p| p["name"] == name)
                .filter_map(|p| p["value"].as_str())
                .last()
        };
        regs.insert(
            n.to_string(),
            Registration {
                inherits: get("inherits") == Some("true"),
                initial: get("initial-value").map(String::from),
                syntax: get("syntax").unwrap_or("*").trim_matches('"').into(),
                range: r["propertyName"]["range"].clone(),
            },
        );
    }
    for r in rows(&m["cssPropertyRegistrations"]) {
        if let Some(n) = r["propertyName"].as_str() {
            regs.insert(
                n.to_string(),
                Registration {
                    inherits: r["inherits"] == true,
                    initial: r["initialValue"]["text"].as_str().map(String::from),
                    syntax: r["syntax"].as_str().unwrap_or("*").into(),
                    range: Value::Null,
                },
            );
        }
    }
    regs
}
