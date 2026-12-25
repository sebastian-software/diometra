use super::{BTreeSet, Contract, Deserialize, Index, Value, index, json};
use diometra_core::statistics::{Cell, joint_counts, project, summarize_by};

mod filter;
use diometra_core::predicate::Outcome;

const STANDARD: &[&str] = &[
    "tag",
    "fontSize",
    "geometry",
    "geometry.x",
    "geometry.y",
    "geometry.width",
    "geometry.height",
    "accessibility.name",
    "accessibility.role",
    "accessibility.domRole",
    "accessibility.ignored",
    "control.focused",
    "control.labels",
    "control.disabled",
    "control.tabIndex",
    "control.pressed",
    "control.expanded",
    "contrast.status",
    "contrast.ratio",
    "contrast.foreground",
    "contrast.background",
    "visibility.self",
    "visibility.outside",
    "visibility.solid",
    "visibility.other",
    "visibility.unknown",
    "visibility.skipped",
    "visibility.basis",
    "visibility.truncated",
    "visibility.fragments",
];

#[derive(Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    #[default]
    Rows,
    Summary,
    Brief,
    Selection,
    Keys,
    Joint,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    fields: Vec<String>,
    #[serde(default)]
    keys: Vec<String>,
    target: Option<String>,
    #[serde(default, rename = "where")]
    conditions: Vec<filter::Condition>,
    #[serde(default, rename = "anyOf")]
    alternatives: Vec<filter::Condition>,
    #[serde(default)]
    mode: Mode,
    #[serde(rename = "maxMatches")]
    max_matches: Option<usize>,
}

pub(super) fn validate(fields: &[String]) -> Result<(), String> {
    if !(1..=16).contains(&fields.len())
        || fields.iter().collect::<BTreeSet<_>>().len() != fields.len()
    {
        return Err("select 1..16 distinct contract fields".into());
    }
    for f in fields {
        let attr = f
            .strip_prefix("attributes.")
            .is_some_and(super::supported_attribute);
        if !attr && !STANDARD.contains(&f.as_str()) {
            return Err(format!("unsupported contract field: {f}"));
        }
    }
    Ok(())
}

fn cell<'a>(row: &'a Value, field: &str) -> Cell<&'a Value> {
    if matches!(
        field,
        "visibility.self"
            | "visibility.outside"
            | "visibility.solid"
            | "visibility.other"
            | "visibility.unknown"
    ) && (row["visibility"]["skipped"].is_string() || row["visibility"]["truncated"] == true)
    {
        return Cell::Skipped;
    }
    match field.split('.').try_fold(row, |v, name| v.get(name)) {
        Some(Value::Null) => Cell::Null,
        Some(v) => Cell::Value(v),
        None => Cell::Missing,
    }
}

fn value(cell: Cell<&Value>) -> Value {
    match cell {
        Cell::Value(v) => v.clone(),
        Cell::Null => Value::Null,
        Cell::Missing => json!({"unavailable":"missing"}),
        Cell::Skipped => json!({"unavailable":"skipped"}),
    }
}

fn distribution(rows: &Index, field: &str) -> Value {
    let s = summarize_by(
        rows.iter().map(|(&key, row)| (key, cell(row, field))),
        |v| v.as_f64(),
        |v| Some(*v),
    );
    let buckets = s
        .buckets
        .iter()
        .map(|b| json!({"value":b.value,"count":b.count,"examples":b.examples}))
        .collect::<Vec<_>>();
    json!({"measured":s.measured,"null":s.nulls,"missing":s.missing,"skipped":s.skipped,
        "distinct":s.distinct,"min":s.min,"max":s.max,"completeHistogram":s.distinct==buckets.len(),"buckets":buckets})
}

pub(super) fn summaries(key: &str, left: &Index, right: &Index, fields: &[String]) -> Vec<Value> {
    fields.iter().map(|f|json!({"target":key,"field":f,"before":distribution(left,f),"after":distribution(right,f)})).collect()
}

// Preserve nested field names so that the usual JSON pointer diff still applies.
pub(super) fn subset(row: &Value, fields: &[String]) -> Value {
    let mut out = json!({});
    for f in fields {
        match f.split_once('.') {
            Some((group, name)) => {
                if out.get(group).is_none() {
                    out[group] = json!({});
                }
                if row[group].get(name).is_some() {
                    out[group][name] = value(cell(row, f));
                }
            }
            None => out[f] = row[f].clone(),
        }
    }
    out
}

// Counts are mutually exclusive. Null means captured absence, missing means
// the field was not recorded. Neither establishes a usable numeric measurement.
#[derive(Default, Clone, Copy)]
struct Counts {
    measured: usize,
    null: usize,
    missing: usize,
    skipped: usize,
}
impl Counts {
    fn record(&mut self, row: &Value, field: &str) {
        match cell(row, field) {
            Cell::Value(_) => self.measured += 1,
            Cell::Null => self.null += 1,
            Cell::Missing => self.missing += 1,
            Cell::Skipped => self.skipped += 1,
        }
    }

    fn json(self) -> Value {
        json!({"measured":self.measured,"null":self.null,"missing":self.missing,"skipped":self.skipped})
    }
}

pub(super) fn coverage(
    target: &super::Target,
    left: &Index,
    right: &Index,
    fields: Option<&[String]>,
) -> Value {
    let names = match fields {
        Some(names) => names.to_vec(),
        None => STANDARD
            .iter()
            .map(|s| s.to_string())
            .chain(
                target
                    .attributes
                    .iter()
                    .chain(&target.by)
                    .map(|name| format!("attributes.{name}")),
            )
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
    };
    let mut complete = vec![];
    let mut gaps = serde_json::Map::new();
    for field in names {
        let [a, b] = [left, right].map(|rows| {
            let mut counts = Counts::default();
            for r in rows.values() {
                counts.record(r, &field);
            }
            counts
        });
        if a.measured == left.len()
            && b.measured == right.len()
            && !left.is_empty()
            && !right.is_empty()
        {
            complete.push(field);
        } else {
            gaps.insert(field, json!({"before":a.json(),"after":b.json()}));
        }
    }
    json!({"capturedFields":complete,"fieldGaps":gaps})
}

// A zero-row result still needs evidence of the population tested. Only assert
// a common tag or AX role when every candidate has the same observed value.
fn scope(target: &super::Target, rows: &Index, fields: &[String]) -> Value {
    let common = |f: &str| {
        let mut values = rows.values().map(|row| cell(row, f));
        if let Some(Cell::Value(first)) = values.next()
            && values.all(|v| v == Cell::Value(first))
        {
            Some(first)
        } else {
            None
        }
    };
    let mut ranges = serde_json::Map::new();
    for field in fields {
        let mut numbers = rows.values().filter_map(|row| match cell(row, field) {
            Cell::Value(value) => value.as_f64(),
            _ => None,
        });
        if let Some(first) = numbers.next() {
            let (min, max) = numbers.fold((first, first), |(min, max), v| (min.min(v), max.max(v)));
            ranges.insert(field.clone(), json!([min, max]));
        }
    }
    json!({"target":target.key,"selector":target.selector,"by":target.by,"candidates":rows.len(),
        "commonTag":common("tag"),"commonRole":common("accessibility.role"),"ranges":ranges})
}

// Keep mixed selections interpretable even when their predicates return no rows.
// Only report complete, low-cardinality histograms of observed string values.
fn categories<'a>(
    rows: &Index<'a>,
    field: &str,
) -> Option<std::collections::BTreeMap<&'a str, usize>> {
    let mut counts = std::collections::BTreeMap::new();
    for row in rows.values() {
        let Cell::Value(Value::String(name)) = cell(row, field) else {
            return None;
        };
        *counts.entry(name.as_str()).or_default() += 1;
        if counts.len() > 6 {
            return None;
        }
    }
    (counts.len() > 1).then_some(counts)
}

// A high-cardinality attribute can hide a simple absence question. Preserve
// complete availability counts only for a requested, bounded tag dimension.
fn coverage_by_tag(rows: &Index, fields: &[String]) -> Option<Value> {
    if !fields.iter().any(|f| f == "tag") {
        return None;
    }
    let tags = categories(rows, "tag")?;
    let mut groups = Vec::new();
    for (tag, count) in tags {
        let mut coverage = serde_json::Map::new();
        for field in fields.iter().filter(|f| *f != "tag") {
            let mut cells = Counts::default();
            for row in rows.values().filter(|r| r["tag"] == tag) {
                cells.record(row, field);
            }
            coverage.insert(field.clone(), cells.json());
        }
        groups.push(json!({"tag":tag, "matched":count, "fields":coverage}));
    }
    Some(Value::Array(groups))
}

fn joint(target: &str, rows: &Index, fields: &[String]) -> Value {
    const LIMIT: usize = 16;
    let tuples = rows
        .values()
        .map(|row| fields.iter().map(|f| cell(row, f)).collect::<Vec<_>>());
    let groups = joint_counts(tuples, LIMIT);
    let complete = groups.is_some();
    let buckets: Vec<_> = groups.unwrap_or_default().into_iter()
        .map(|(cells, count)| json!({"values": cells.into_iter().map(value).collect::<Vec<_>>(), "count": count}))
        .collect();
    let mut table = json!({"target":target, "matched":rows.len(), "complete":complete,
        "limit":LIMIT, "buckets":buckets});
    if !complete && let Some(coverage) = coverage_by_tag(rows, fields) {
        table["coverageByTag"] = coverage;
    }
    table
}

impl Contract {
    pub fn read_fields(&self, query: Query) -> Result<Value, String> {
        self.validate()?;
        validate(&query.fields)?;
        if query.mode == Mode::Joint && query.fields.len() > 3 {
            return Err("joint requires 1..3 fields".into());
        }
        if let Some(limit) = query.max_matches
            && (!matches!(query.mode, Mode::Rows | Mode::Brief)
                || !(1..=super::MAX_ROWS).contains(&limit))
        {
            return Err("maxMatches requires rows or brief mode and a limit of 1..2000".into());
        }
        let predicates = filter::compile(&query.conditions)?;
        let alternatives = filter::compile(&query.alternatives)?;
        let mut summaries = vec![];
        let mut scopes = vec![];
        let mut counts = query
            .fields
            .iter()
            .map(String::as_str)
            .chain(predicates.iter().chain(&alternatives).map(|(f, _)| *f))
            .map(|field| (field, Counts::default()))
            .collect::<std::collections::BTreeMap<_, _>>();
        let mut matched = 0usize;
        let mut excluded = 0usize;
        let mut unknown = 0usize;
        if query.keys.len() > 128
            || query.keys.iter().any(|k| k.trim().is_empty())
            || query.keys.iter().collect::<BTreeSet<_>>().len() != query.keys.len()
        {
            return Err("select up to 128 distinct nonempty keys".into());
        }
        let mut items = vec![];
        let mut missing = query
            .keys
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();
        let mut targets = vec![];
        for (t, group) in self.plan.targets.iter().zip(&self.groups) {
            if query.target.as_ref().is_some_and(|k| k != &t.key) {
                continue;
            }
            let mut rows = index(t, group).map_err(|msg| format!("{}: {msg}", t.key))?;
            if !query.keys.is_empty() {
                rows.retain(|key, _| query.keys.iter().any(|k| k == key));
            }
            if matches!(query.mode, Mode::Brief | Mode::Selection) {
                let mut population = scope(t, &rows, &query.fields);
                if query.mode == Mode::Selection {
                    for (field, name) in
                        [("tag", "tagCounts"), ("accessibility.role", "roleCounts")]
                    {
                        if let Some(counts) = categories(&rows, field) {
                            population[name] = json!(counts);
                        }
                    }
                }
                scopes.push(population);
            }
            targets.push(&t.key);
            let start = (matched, excluded, unknown);
            let mut examples = Vec::new();
            let mut gaps = Vec::new();
            let candidates = rows.into_iter().filter(|(key, row)| {
                missing.remove(key);
                for (field, counts) in &mut counts {
                    counts.record(row, field);
                }
                match filter::evaluate(row, &predicates, &alternatives) {
                    Outcome::Match => {
                        matched += 1;
                        if query.mode == Mode::Selection && examples.len() < 3 {
                            examples.push(t.by.as_ref().map(|_| *key));
                        }
                        // Continue counting through the whole selection even after the cap.
                        return query.max_matches.is_none_or(|limit| matched <= limit);
                    }
                    Outcome::Excluded => excluded += 1,
                    Outcome::Unknown => {
                        unknown += 1;
                        if query.mode == Mode::Selection && gaps.len() < 3 {
                            gaps.push(t.by.as_ref().map(|_| *key));
                        }
                    }
                }
                false
            });
            // Consume the whole iterator even when no individual rows leave the process.
            if query.mode == Mode::Selection {
                candidates.for_each(drop);
                let scope = scopes.last_mut().unwrap();
                scope["matched"] = json!(matched - start.0);
                scope["excluded"] = json!(excluded - start.1);
                scope["unknown"] = json!(unknown - start.2);
                scope["exampleKeys"] = json!(examples);
                scope["unknownExampleKeys"] = json!(gaps);
                continue;
            }
            if query.mode == Mode::Keys {
                items.extend(candidates.map(|(key, _)| json!([t.key, t.by.as_ref().map(|_| key)])));
                continue;
            }
            if query.mode == Mode::Joint {
                let selected: Index = candidates.collect();
                summaries.push(joint(&t.key, &selected, &query.fields));
                continue;
            }
            if query.mode == Mode::Summary {
                let selected: Index = candidates.collect();
                for f in &query.fields {
                    summaries.push(json!({"target":t.key,"field":f,"matched":selected.len(),"distribution":distribution(&selected,f)}));
                }
                continue;
            }
            for (key, cells) in project(candidates, &[], &query.fields, cell) {
                let values = cells.into_iter().map(value).collect::<Vec<_>>();
                let key = t.by.as_ref().map(|_| key);
                items.push(if query.mode == Mode::Brief {
                    json!([t.key, key, values])
                } else {
                    json!({"target":t.key,"key":key,"values":values})
                });
            }
        }
        if targets.is_empty() {
            return Err("unknown contract target".into());
        }
        let coverage = counts
            .into_iter()
            .map(|(field, n)| {
                let mut row = n.json();
                row["field"] = json!(field);
                row
            })
            .collect::<Vec<_>>();
        let over_limit = query.max_matches.is_some_and(|limit| matched > limit);
        if over_limit {
            items.clear();
        }
        let mut result = json!({"schema":"diometra.contract-read/1","fieldCoverage":coverage,
            "selection":{"candidates":matched+excluded+unknown,"matched":matched,"excluded":excluded,"unknown":unknown},
            "build":self.plan.build,"fields":query.fields,"targets":targets,"items":items,"missingKeys":missing});
        if query.mode == Mode::Joint && query.fields.len() > 3 {
            return Err("joint requires 1..3 fields".into());
        }
        if let Some(limit) = query.max_matches {
            result["maxMatches"] = json!(limit);
            result["overLimit"] = json!(over_limit);
        }
        if query.mode != Mode::Rows {
            result["fixture"] = json!(self.plan.fixture);
            result["state"] = json!(self.plan.state);
            result["where"] = json!(query.conditions);
            result["anyOf"] = json!(query.alternatives);
            result["keys"] = json!(query.keys);
            if matches!(query.mode, Mode::Summary | Mode::Joint) {
                result["schema"] = if query.mode == Mode::Joint {
                    json!("diometra.contract-joint/1")
                } else {
                    json!("diometra.contract-summary/1")
                };
                result["summaries"] = json!(summaries);
                result.as_object_mut().unwrap().remove("items");
            } else if query.mode == Mode::Selection {
                result["schema"] = json!("diometra.contract-selection/1");
                result["scope"] = json!(scopes);
                result.as_object_mut().unwrap().remove("items");
            } else if query.mode == Mode::Keys {
                result["schema"] = json!("diometra.contract-keys/1");
                result["columns"] = json!(["target", "key"]);
            } else {
                result["schema"] = json!("diometra.contract-brief/1");
                result["scope"] = json!(scopes);
                result["columns"] = json!(["target", "key", "values"]);
            }
        }
        Ok(result)
    }
}
