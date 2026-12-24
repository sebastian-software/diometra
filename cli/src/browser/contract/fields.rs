use super::{BTreeSet, Contract, Deserialize, Index, Value, index, json};
use diometra_core::statistics::{Cell, project, summarize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    fields: Vec<String>,
    #[serde(default)]
    keys: Vec<String>,
    target: Option<String>,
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
        if !attr
            && !matches!(
                f.as_str(),
                "tag"
                    | "fontSize"
                    | "geometry"
                    | "geometry.x"
                    | "geometry.y"
                    | "geometry.width"
                    | "geometry.height"
                    | "accessibility.name"
                    | "accessibility.role"
                    | "accessibility.domRole"
                    | "accessibility.ignored"
                    | "control.focused"
                    | "control.labels"
                    | "control.disabled"
                    | "control.tabIndex"
                    | "control.pressed"
                    | "control.expanded"
                    | "contrast.status"
                    | "contrast.ratio"
                    | "contrast.foreground"
                    | "contrast.background"
                    | "visibility.self"
                    | "visibility.outside"
                    | "visibility.solid"
                    | "visibility.other"
                    | "visibility.unknown"
                    | "visibility.skipped"
                    | "visibility.basis"
                    | "visibility.truncated"
                    | "visibility.fragments"
            )
        {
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
    let s = summarize(
        rows.iter().map(|(&key, row)| (key, cell(row, field))),
        |v| v.as_f64(),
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

impl Contract {
    pub fn read_fields(&self, query: Query) -> Result<Value, String> {
        self.validate()?;
        validate(&query.fields)?;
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
            let rows = index(t, group).map_err(|msg| format!("{}: {msg}", t.key))?;
            targets.push(&t.key);
            for (key, cells) in project(rows, &query.keys, &query.fields, cell) {
                missing.remove(key);
                let values = cells.into_iter().map(value).collect::<Vec<_>>();
                items.push(json!({"target":t.key,"key":t.by.as_ref().map(|_|key),"values":values}));
            }
        }
        if targets.is_empty() {
            return Err("unknown contract target".into());
        }
        Ok(
            json!({"schema":"diometra.contract-read/1","build":self.plan.build,
            "fields":query.fields,"targets":targets,"items":items,"missingKeys":missing}),
        )
    }
}
