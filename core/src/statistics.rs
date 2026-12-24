//! Exact distributions for small, keyed sets of frozen measurements.
//! No acceptance thresholds. The caller supplies field access and numeric interpretation.

#[derive(Debug, PartialEq)]
pub enum Cell<T> {
    Value(T),
    Null,
    Missing,
    Skipped,
}

/// Project only requested columns and keys. An empty key list selects all rows.
/// Preserve scope in the caller: keys need only be unique within one target.
pub fn project<'a, R: 'a, T>(
    rows: impl IntoIterator<Item = (&'a str, &'a R)>,
    keys: &[String],
    fields: &[String],
    get: impl Fn(&'a R, &str) -> Cell<T>,
) -> impl Iterator<Item = (&'a str, Vec<Cell<T>>)> {
    rows.into_iter()
        .filter(move |(key, _)| keys.is_empty() || keys.iter().any(|k| k == key))
        .map(move |(key, row)| (key, fields.iter().map(|f| get(row, f)).collect()))
}

#[derive(Debug)]
pub struct Bucket<'a, T> {
    pub value: T,
    pub count: usize,
    pub examples: Vec<&'a str>,
}

#[derive(Debug)]
pub struct Summary<'a, T> {
    pub measured: usize,
    pub nulls: usize,
    pub missing: usize,
    pub skipped: usize,
    pub distinct: usize,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// Complete histogram up to six distinct values, otherwise only numeric extrema.
    pub buckets: Vec<Bucket<'a, T>>,
}

pub fn summarize<'a, T: PartialEq>(
    rows: impl IntoIterator<Item = (&'a str, Cell<T>)>,
    number: impl Fn(&T) -> Option<f64>,
) -> Summary<'a, T> {
    let mut s = Summary {
        measured: 0,
        nulls: 0,
        missing: 0,
        skipped: 0,
        distinct: 0,
        min: None,
        max: None,
        buckets: Vec::new(),
    };
    for (key, cell) in rows {
        let v = match cell {
            Cell::Value(v) => v,
            Cell::Null => {
                s.nulls += 1;
                continue;
            }
            Cell::Missing => {
                s.missing += 1;
                continue;
            }
            Cell::Skipped => {
                s.skipped += 1;
                continue;
            }
        };
        s.measured += 1;
        let numeric = number(&v).filter(|n| n.is_finite());
        if let Some(n) = numeric {
            s.min = Some(s.min.map_or(n, |x| x.min(n)));
            s.max = Some(s.max.map_or(n, |x| x.max(n)));
        }
        // At most 50 rows per contract target. Keep the original value and key order.
        if let Some(bucket) = s
            .buckets
            .iter_mut()
            .find(|b| b.value == v || (numeric.is_some() && number(&b.value) == numeric))
        {
            bucket.count += 1;
            if bucket.examples.len() < 3 {
                bucket.examples.push(key);
            }
        } else {
            s.buckets.push(Bucket {
                value: v,
                count: 1,
                examples: vec![key],
            });
        }
    }
    s.distinct = s.buckets.len();
    if s.distinct > 6 {
        s.buckets
            .retain(|b| number(&b.value).is_some_and(|x| Some(x) == s.min || Some(x) == s.max));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_extrema_with_bounded_examples() {
        let rows = (0..10).map(|i| ("id", Cell::Value(i))).chain([
            ("a", Cell::Value(0)),
            ("b", Cell::Value(0)),
            ("c", Cell::Value(0)),
            ("d", Cell::Skipped),
            ("e", Cell::Null),
            ("f", Cell::Missing),
        ]);
        let s = summarize(rows, |n| Some(f64::from(*n)));
        assert_eq!((s.measured, s.nulls, s.missing, s.skipped), (13, 1, 1, 1));
        assert_eq!((s.distinct, s.min, s.max), (10, Some(0.), Some(9.)));
        assert_eq!(s.buckets.len(), 2);
        assert_eq!(s.buckets[0].count, 4);
        assert_eq!(s.buckets[0].examples, ["id", "a", "b"]);
    }

    #[test]
    fn projection_skips_unrequested_rows() {
        let keys = ["b".to_string()];
        let fields = ["ok".to_string()];
        let rows = project([("a", &true), ("b", &false)], &keys, &fields, |v, f| {
            assert_eq!(f, "ok");
            assert!(!v);
            Cell::Value(*v)
        })
        .collect::<Vec<_>>();
        assert_eq!(rows, [("b", vec![Cell::Value(false)])]);
    }
}
