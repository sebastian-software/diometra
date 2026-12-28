use serde_json::{Value, json};

pub fn diff(a: &Value, b: &Value) -> Value {
    let mut changes = vec![];
    fn walk(path: &str, a: Option<&Value>, b: Option<&Value>, out: &mut Vec<Value>) {
        if a == b {
            return;
        }
        // Snapshot rectangles pass through Rust f64. CDP can send the same
        // CSS coordinate as an integer, e.g. 104 instead of 104.0.
        if let (Some(Value::Number(x)), Some(Value::Number(y))) = (a, b)
            && (x.is_f64() || y.is_f64())
            && x.as_f64() == y.as_f64()
        {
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
        } else if matches!(path, "/visibility/blockers" | "/textRuns/styles")
            && let (Some(a), Some(b)) = (a, b)
        {
            // Array items can carry shot-local indexes. They are useful for
            // lookup within a shot but cannot identify changes across shots.
            let comparable = |v: &Value| {
                let mut rows = v.clone();
                if let Some(items) = rows.as_array_mut() {
                    for item in items.iter_mut().filter_map(Value::as_object_mut) {
                        item.remove("element");
                        item.remove("firstElement");
                    }
                }
                rows
            };
            if comparable(a) != comparable(b) {
                out.push(json!({"path":path,"before":a,"after":b,"capturedBefore":true,"capturedAfter":true}))
            }
        } else {
            out.push(json!({"path":path,"before":a,"after":b,"capturedBefore":a.is_some(),"capturedAfter":b.is_some()}))
        }
    }
    walk("", Some(a), Some(b), &mut changes);
    json!(changes)
}
