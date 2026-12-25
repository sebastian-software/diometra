use super::{Deserialize, Value, cell, validate};
use diometra_core::{
    predicate::{Outcome, Predicate, Scalar, all, any},
    statistics::Cell,
};

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Condition {
    field: String,
    op: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    value: Value,
}

fn scalar(v: &Value) -> Option<Scalar<'_>> {
    match v {
        Value::Bool(b) => Some(Scalar::Bool(*b)),
        Value::String(s) => Some(Scalar::Text(s)),
        Value::Number(n) => n.as_f64().map(Scalar::Number),
        _ => None,
    }
}

fn compatible(field: &str, v: Scalar<'_>) -> bool {
    match field {
        "geometry" | "contrast.foreground" | "contrast.background" => false,
        "control.disabled"
        | "control.focused"
        | "accessibility.ignored"
        | "visibility.truncated" => matches!(v, Scalar::Bool(_)),
        "control.tabIndex"
        | "control.labels"
        | "contrast.ratio"
        | "geometry.x"
        | "geometry.y"
        | "geometry.width"
        | "geometry.height"
        | "visibility.self"
        | "visibility.outside"
        | "visibility.unknown"
        | "visibility.solid"
        | "visibility.other"
        | "visibility.fragments" => matches!(v, Scalar::Number(_)),
        _ => matches!(v, Scalar::Text(_)),
    }
}

pub(super) fn compile(conditions: &[Condition]) -> Result<Vec<(&str, Predicate<'_>)>, String> {
    if conditions.len() > 8 {
        return Err("select at most 8 conditions".into());
    }
    conditions
        .iter()
        .map(|cond| {
            use Predicate::*;
            use Scalar::Number;
            validate(std::slice::from_ref(&cond.field))?;
            let v = scalar(&cond.value).filter(|v| compatible(&cond.field, *v));
            let op = match (cond.op.as_str(), v) {
                ("eq", Some(x)) => Eq(x),
                ("ne", Some(x)) => Ne(x),
                ("lt", Some(Number(n))) => Lt(n),
                ("lte", Some(Number(n))) => Le(n),
                ("gt", Some(Number(n))) => Gt(n),
                ("gte", Some(Number(n))) => Ge(n),
                ("isNull", _) if cond.value.is_null() => IsNull,
                ("isMissing", _) if cond.value.is_null() => IsMissing,
                ("isSkipped", _) if cond.value.is_null() => IsSkipped,
                _ => return Err(format!("invalid operator or value type for {}", cond.field)),
            };
            Ok((cond.field.as_str(), op))
        })
        .collect()
}

pub(super) fn evaluate(
    row: &Value,
    conditions: &[(&str, Predicate<'_>)],
    alternatives: &[(&str, Predicate<'_>)],
) -> Outcome {
    let test = |(field, op): &(&str, Predicate<'_>)| {
        let v = match cell(row, field) {
            Cell::Value(v) => match scalar(v) {
                Some(x) => Cell::Value(x),
                None => {
                    return if matches!(
                        op,
                        Predicate::IsMissing | Predicate::IsSkipped | Predicate::IsNull
                    ) {
                        Outcome::Excluded
                    } else {
                        Outcome::Unknown
                    };
                }
            },
            Cell::Null => Cell::Null,
            Cell::Skipped => Cell::Skipped,
            Cell::Missing => Cell::Missing,
        };
        op.evaluate(v)
    };
    let required = all(conditions.iter().map(test));
    if alternatives.is_empty() || required == Outcome::Excluded {
        required
    } else {
        all([required, any(alternatives.iter().map(test))])
    }
}
