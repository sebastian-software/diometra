use super::*;
use crate::{browser::visual::Shot, css::graph::Graph};
use std::collections::BTreeMap;

pub enum Record {
    Capture(Snapshot),
    Graph(Graph),
    Measurement(Box<crate::measurement::Measurement>),
    Screenshot(Shot),
    Inspection(Value),
    TabOrder(Value),
}

#[derive(Default)]
pub struct Store {
    entries: BTreeMap<u64, Record>,
    next: u64,
}
impl Store {
    pub fn room(&self) -> Result<(), String> {
        self.reserve(1)
    }
    pub fn reserve(&self, count: usize) -> Result<(), String> {
        if self.entries.len() + count > 64 {
            Err("session limit is 64 records, release unused IDs first".into())
        } else {
            Ok(())
        }
    }
    pub fn insert(&mut self, entry: Record) -> Result<u64, String> {
        self.room()?;
        self.next += 1;
        self.entries.insert(self.next, entry);
        Ok(self.next)
    }
    pub fn get(&self, id: &Value) -> Result<&Record, String> {
        self.entries
            .get(&number(id)?)
            .ok_or("unknown or released record".into())
    }
    pub fn remove(&mut self, id: &Value) -> Result<Record, String> {
        self.entries
            .remove(&number(id)?)
            .ok_or("unknown or released record".into())
    }
    pub fn shot(&self, id: &Value) -> Result<&Shot, String> {
        match self.get(id)? {
            Record::Screenshot(s) => Ok(s),
            _ => Err("expected shotId".into()),
        }
    }
    pub fn inspection(&self, id: &Value) -> Result<&Value, String> {
        match self.get(id)? {
            Record::Inspection(v) => Ok(v),
            _ => Err("expected inspectionId".into()),
        }
    }
}

fn number(id: &Value) -> Result<u64, String> {
    id.as_u64().ok_or("missing or invalid ID".into())
}

pub fn diff(a: &Value, b: &Value) -> Value {
    let mut changes = vec![];
    fn walk(path: &str, a: Option<&Value>, b: Option<&Value>, out: &mut Vec<Value>) {
        if a == b {
            return;
        }
        if let (Some(Value::Object(x)), Some(Value::Object(y))) = (a, b) {
            for k in x
                .keys()
                .chain(y.keys())
                .collect::<std::collections::BTreeSet<_>>()
            {
                walk(
                    &format!("{path}/{}", k.replace('~', "~0").replace('/', "~1")),
                    x.get(k),
                    y.get(k),
                    out,
                )
            }
        } else {
            out.push(json!({"path":path,"before":a,"after":b,"capturedBefore":a.is_some(),"capturedAfter":b.is_some()}))
        }
    }
    walk("", Some(a), Some(b), &mut changes);
    json!(changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_inspections_survive_and_ids_never_rebind() {
        let mut s = Store::default();
        for n in 1..=64 {
            assert_eq!(s.insert(Record::Inspection(json!({"n":n}))).unwrap(), n)
        }
        assert!(s.room().is_err());
        assert_eq!(s.inspection(&json!(1)).unwrap()["n"], 1);
        assert!(s.shot(&json!(1)).is_err());
        s.remove(&json!(1)).unwrap();
        assert_eq!(s.insert(Record::Inspection(json!(null))).unwrap(), 65);
        assert!(s.get(&json!(1)).is_err());
    }
    #[test]
    fn diff_preserves_missing_fields() {
        let d = diff(
            &json!({"geometry":{"x":1},"fonts":null}),
            &json!({"geometry":{"x":2}}),
        );
        assert_eq!(d[0]["capturedAfter"], false);
        assert_eq!(d[1]["path"], "/geometry/x");
    }
}
