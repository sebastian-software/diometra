//! Typed predicates over one row of frozen measurements. No implicit conversions.
use crate::statistics::Cell;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scalar<'a> {
    Number(f64),
    Text(&'a str),
    Bool(bool),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Predicate<'a> {
    Eq(Scalar<'a>),
    Ne(Scalar<'a>),
    Lt(f64),
    Le(f64),
    Gt(f64),
    Ge(f64),
    IsNull,
    IsMissing,
    IsSkipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Match,
    Excluded,
    Unknown,
}

impl Predicate<'_> {
    pub fn evaluate(self, cell: Cell<Scalar<'_>>) -> Outcome {
        use Predicate::*;
        use Scalar::*;
        let result = match (self, cell) {
            (IsNull, v) => matches!(v, Cell::Null),
            (IsMissing, v) => matches!(v, Cell::Missing),
            (IsSkipped, v) => matches!(v, Cell::Skipped),
            (Eq(x) | Ne(x), Cell::Value(y))
                if std::mem::discriminant(&x) == std::mem::discriminant(&y) =>
            {
                if [x, y]
                    .iter()
                    .any(|v| matches!(v, Number(n) if !n.is_finite()))
                {
                    return Outcome::Unknown;
                }
                (x == y) == matches!(self, Eq(_))
            }
            (op, Cell::Value(Number(n))) if n.is_finite() => match op {
                Lt(v) if v.is_finite() => n < v,
                Le(v) if v.is_finite() => n <= v,
                Gt(v) if v.is_finite() => n > v,
                Ge(v) if v.is_finite() => n >= v,
                _ => return Outcome::Unknown,
            },
            _ => return Outcome::Unknown,
        };
        if result {
            Outcome::Match
        } else {
            Outcome::Excluded
        }
    }
}

/// A definite exclusion settles the conjunction even when another field is unknown.
pub fn all(results: impl IntoIterator<Item = Outcome>) -> Outcome {
    let mut result = Outcome::Match;
    for test in results {
        match test {
            Outcome::Excluded => return Outcome::Excluded,
            Outcome::Unknown => result = Outcome::Unknown,
            Outcome::Match => (),
        }
    }
    result
}

/// Three-valued disjunction. An empty disjunction matches no rows.
pub fn any(results: impl IntoIterator<Item = Outcome>) -> Outcome {
    let mut result = Outcome::Excluded;
    for test in results {
        match test {
            Outcome::Match => return Outcome::Match,
            Outcome::Unknown => result = Outcome::Unknown,
            Outcome::Excluded => (),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{Outcome::*, Predicate::*, Scalar::*, *};

    #[test]
    fn typed_comparisons_and_boundaries() {
        let v = || Cell::Value(Number(4.5));
        assert_eq!(Lt(4.5).evaluate(v()), Excluded);
        assert_eq!(Le(4.5).evaluate(v()), Match);
        assert_eq!(Gt(4.5).evaluate(v()), Excluded);
        assert_eq!(Ge(4.5).evaluate(v()), Match);
        assert_eq!(Eq(Text("4.5")).evaluate(v()), Unknown);
        assert_eq!(Ne(Bool(false)).evaluate(Cell::Null), Unknown);
        assert_eq!(Ne(Number(0.)).evaluate(Cell::Skipped), Unknown);
        assert_eq!(Ne(Number(0.)).evaluate(Cell::Missing), Unknown);
        assert_eq!(Lt(1.).evaluate(Cell::Value(Number(f64::NAN))), Unknown);
        assert_eq!(IsNull.evaluate(Cell::Null), Match);
        assert_eq!(IsSkipped.evaluate(Cell::Skipped), Match);
        assert_eq!(IsMissing.evaluate(Cell::Null), Excluded);
        assert_eq!(IsMissing.evaluate(Cell::Missing), Match);
    }

    #[test]
    fn unknowns_survive_only_when_relevant() {
        assert_eq!(any([]), Excluded);
        assert_eq!(any([Unknown, Excluded]), Unknown);
        assert_eq!(any([Unknown, Match]), Match);
        assert_eq!(any([Match, Unknown]), Match);
        assert_eq!(all([]), Match);
        assert_eq!(all([Match, Unknown]), Unknown);
        assert_eq!(all([Excluded, Unknown]), Excluded);
        assert_eq!(all([Unknown, Excluded]), Excluded);
    }
}
