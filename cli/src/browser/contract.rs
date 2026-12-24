//! Match logical targets across builds. Never carry browser handles between captures.
use super::{Browser, Value, json};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    fixture: String,
    state: String,
    build: String,
    targets: Vec<Target>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Target {
    key: String,
    selector: String,
    #[serde(default)]
    by: Option<String>,
    #[serde(default)]
    attributes: BTreeSet<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Contract {
    schema: String,
    plan: Plan,
    environment: Environment,
    overflow_x_px: u32,
    groups: Vec<Vec<Value>>,
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Environment {
    width: u32,
    height: u32,
    dpr: f64,
    scroll: [f64; 2],
    language: String,
    dark: bool,
    forced_colors: bool,
    reduced_motion: bool,
    user_agent: String,
}

mod fields;
pub use fields::Query;

fn supported_attribute(s: &str) -> bool {
    matches!(
        s,
        "id" | "name"
            | "type"
            | "role"
            | "for"
            | "form"
            | "method"
            | "target"
            | "required"
            | "autocomplete"
            | "aria-controls"
            | "aria-labelledby"
            | "aria-describedby"
    ) || (s.starts_with("data-")
        && (6..=80).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_'))
}

impl Plan {
    pub fn parse(v: Value) -> Result<Self, String> {
        let plan: Self = serde_json::from_value(v).map_err(|e| e.to_string())?;
        plan.validate()?;
        Ok(plan)
    }

    fn validate(&self) -> Result<(), String> {
        let valid = |s: &str| !s.trim().is_empty() && s.len() <= 256;
        if !valid(&self.fixture)
            || !valid(&self.state)
            || !valid(&self.build)
            || !(1..=32).contains(&self.targets.len())
        {
            return Err("supply fixture, state, build and 1..32 targets".into());
        }
        let mut keys = BTreeSet::new();
        for t in &self.targets {
            if !valid(&t.key)
                || !keys.insert(&t.key)
                || t.selector.trim().is_empty()
                || t.selector.len() > 1024
            {
                return Err("targets require distinct keys and nonempty selectors".into());
            }
            if t.attributes.len() > 12
                || t.attributes
                    .iter()
                    .chain(&t.by)
                    .any(|s| !supported_attribute(s))
            {
                return Err("use supported control attributes or explicit data-* hooks".into());
            }
        }
        Ok(())
    }
}

const CONTEXT: &str = r#"(() => {
 const root=document.scrollingElement||document.documentElement
 return {documentId:performance.timeOrigin,overflow:Math.max(0,root.scrollWidth-root.clientWidth),
 environment:{width:innerWidth,height:innerHeight,dpr:devicePixelRatio,scroll:[scrollX,scrollY],
 language:navigator.language,dark:matchMedia('(prefers-color-scheme: dark)').matches,
 forcedColors:matchMedia('(forced-colors: active)').matches,
 reducedMotion:matchMedia('(prefers-reduced-motion: reduce)').matches,userAgent:navigator.userAgent}}
})()"#;

impl Browser {
    pub fn contract(&mut self, plan: Plan) -> Result<Contract, String> {
        let start = self.eval(CONTEXT)?;
        let mut groups = Vec::new();
        let mut total = 0;
        for t in &plan.targets {
            let mut fields = [
                "geometry",
                "visibility",
                "contrast",
                "accessibility",
                "contract",
            ]
            .map(String::from)
            .to_vec();
            fields.extend(
                t.attributes
                    .iter()
                    .chain(&t.by)
                    .map(|name| format!("attr:{name}")),
            );
            let mut data = self.inspect_batch(&t.selector, &fields, 50)?;
            let items = serde_json::from_value::<Vec<Value>>(data["items"].take())
                .map_err(|e| e.to_string())?;
            total += items.len();
            if data["truncated"] != false || total > 128 {
                return Err("narrow contract to 50 matches per target and 128 total".into());
            }
            groups.push(items);
        }
        if self.eval(CONTEXT)? != start {
            return Err("page or viewport changed during capture".into());
        }
        let result = Contract {
            schema: "diometra.contract/1".into(),
            plan,
            environment: serde_json::from_value(start["environment"].clone())
                .map_err(|e| e.to_string())?,
            overflow_x_px: serde_json::from_value(start["overflow"].clone())
                .map_err(|e| e.to_string())?,
            groups,
        };
        result.validate()?;
        Ok(result)
    }
}

impl Contract {
    fn validate(&self) -> Result<(), String> {
        self.plan.validate()?;
        if self.schema != "diometra.contract/1"
            || self.groups.len() != self.plan.targets.len()
            || self.groups.iter().map(Vec::len).sum::<usize>() > 128
            || self.environment.width == 0
            || self.environment.height == 0
            || self.environment.dpr <= 0.
        {
            return Err("invalid contract snapshot".into());
        }
        for (t, rows) in self.plan.targets.iter().zip(&self.groups) {
            if rows.len() > 50
                || rows.iter().any(|r| {
                    !r["tag"].is_string()
                        || !r["geometry"]["width"].is_number()
                        || !r["accessibility"].is_object()
                        || !r["visibility"]["self"].is_number()
                        || !r["contrast"]["status"].is_string()
                        || !r["fontSize"].is_string()
                        || !r["control"]["focused"].is_boolean()
                        || !r["attributes"].is_object()
                        || t.attributes.iter().chain(&t.by).any(|name| {
                            r["attributes"]
                                .get(name)
                                .is_none_or(|v| !v.is_string() && !v.is_null())
                        })
                })
            {
                return Err("incomplete contract measurement".into());
            }
        }
        Ok(())
    }
}

type Index<'a> = BTreeMap<&'a str, &'a Value>;
fn index<'a>(target: &Target, rows: &'a [Value]) -> Result<Index<'a>, &'static str> {
    let mut result = Index::new();
    for row in rows {
        let key = match &target.by {
            None => "",
            Some(attr) => row["attributes"][attr]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or("missing-key")?,
        };
        if result.insert(key, row).is_some() {
            return Err("ambiguous-key");
        }
    }
    Ok(result)
}

fn duplicates(rows: &Index) -> Value {
    let mut names = BTreeMap::<&str, Vec<&str>>::new();
    for (key, row) in rows {
        if let Some(name) = row["accessibility"]["name"]
            .as_str()
            .filter(|s| !s.is_empty())
        {
            names.entry(name).or_default().push(key);
        }
    }
    names.retain(|_, ids| ids.len() > 1);
    json!(names)
}

pub fn compare(a: &Contract, b: &Contract) -> Result<Value, String> {
    compare_fields(a, b, None)
}

pub fn compare_fields(
    a: &Contract,
    b: &Contract,
    fields: Option<&[String]>,
) -> Result<Value, String> {
    if let Some(fields) = fields {
        fields::validate(fields)?;
    }
    let project = |row: &Value| fields.map_or_else(|| row.clone(), |f| fields::subset(row, f));
    let mut summaries = vec![];
    a.validate()?;
    b.validate()?;
    let mut issues = vec![];
    for (field, same) in [
        ("fixture", a.plan.fixture == b.plan.fixture),
        ("state", a.plan.state == b.plan.state),
        ("environment", a.environment == b.environment),
    ] {
        if !same {
            issues.push(json!({"reason":"different-context","field":field}))
        }
    }
    let mut changes = vec![];
    let mut hit_gaps = vec![];
    let mut matched = 0;
    let mut names = vec![];
    let mut coverage = vec![];
    let ready = issues.is_empty();
    if ready {
        let keys = a
            .plan
            .targets
            .iter()
            .chain(&b.plan.targets)
            .map(|t| t.key.as_str())
            .collect::<BTreeSet<_>>();
        for key in keys {
            let lookup = |c: &Contract| c.plan.targets.iter().position(|t| t.key == key);
            let (Some(i), Some(j)) = (lookup(a), lookup(b)) else {
                issues.push(json!({"target":key,"reason":"different-plan"}));
                continue;
            };
            let (t, u) = (&a.plan.targets[i], &b.plan.targets[j]);
            if t.by != u.by || t.attributes != u.attributes {
                issues.push(json!({"target":key,"reason":"different-plan"}));
                continue;
            }
            let left = index(t, &a.groups[i]);
            let right = index(u, &b.groups[j]);
            let (Ok(left), Ok(right)) = (&left, &right) else {
                issues.push(json!({"target":key,"before":left.err(),"after":right.err()}));
                continue;
            };
            if left.is_empty() && right.is_empty() {
                issues.push(json!({"target":key,"reason":"unmatched-both"}));
                continue;
            }
            let mut group = fields::coverage(t, left, right, fields);
            group["target"] = json!(key);
            group["selectors"] = json!([t.selector, u.selector]);
            group["counts"] = json!([left.len(), right.len()]);
            coverage.push(group);
            if let Some(fields) = fields {
                summaries.extend(fields::summaries(key, left, right, fields));
            }
            let (old, new) = (duplicates(left), duplicates(right));
            if old != json!({}) || new != json!({}) {
                names.push(json!({"target":key,"before":old,"after":new}));
            }
            for id in left.keys().chain(right.keys()).collect::<BTreeSet<_>>() {
                let mut entry = json!({"target":key});
                if t.by.is_some() {
                    entry["key"] = json!(id)
                }
                match (left.get(id), right.get(id)) {
                    (Some(before), Some(after)) => {
                        matched += 1;
                        if [before, after].iter().any(|r| {
                            r["visibility"]["self"] == 0 || r["visibility"]["outside"] != 0
                        }) {
                            hit_gaps.push(json!({"target":key,"key":entry["key"],
                                "before":before["visibility"], "after":after["visibility"]}));
                        }
                        let delta = if fields.is_some() {
                            crate::diff::diff(&project(before), &project(after))
                        } else {
                            crate::diff::diff(before, after)
                        };
                        if delta == json!([]) {
                            continue;
                        }
                        entry["status"] = json!("changed");
                        entry["fields"] = delta;
                    }
                    (Some(row), None) => {
                        entry["status"] = json!("removed");
                        entry["before"] = project(row)
                    }
                    (None, Some(row)) => {
                        entry["status"] = json!("added");
                        entry["after"] = project(row)
                    }
                    _ => unreachable!(),
                }
                changes.push(entry);
            }
        }
    }
    let mut result = json!({"schema":"diometra.contract-diff/1","builds":[a.plan.build,b.plan.build],
        "fixture":a.plan.fixture,"state":a.plan.state,"comparable":issues.is_empty(),"issues":issues,
        "contextChanges":crate::diff::diff(&json!(a.environment),&json!(b.environment)),
        "overflowXPx":ready.then_some([a.overflow_x_px,b.overflow_x_px]),
        "matched":matched,"hitGaps":hit_gaps,"coverage":coverage,"duplicateNames":names,"changes":changes});
    if let Some(fields) = fields {
        result["fields"] = json!(fields);
        result["summaries"] = json!(summaries);
    }
    Ok(result)
}

#[cfg(test)]
#[path = "contract_tests.rs"]
mod tests;
