//! Bound list replies at row boundaries. Never shorten the stored record.
use serde_json::{Value, json};

pub(super) fn page(name: &str, args: &Value, v: &mut Value) {
    let inspection = matches!(name, "inspect" | "read");
    if !inspection && !matches!(name, "attention" | "report") {
        return;
    }
    let path = if inspection { "/data/items" } else { "/items" };
    let Some(rows) = v.pointer(path).and_then(Value::as_array) else {
        return;
    };
    let total = if inspection {
        rows.len()
    } else {
        v["total"].as_u64().unwrap_or_default() as usize
    };
    let offset = if name == "inspect" {
        0
    } else {
        args["offset"].as_u64().unwrap_or(0) as usize
    };
    let id = v["inspectionId"].clone();
    // Count just the envelope and the rows we will actually return.
    let mut records = v.pointer_mut(path).unwrap().take();
    let mut bytes = v.to_string().len();
    let rows = records.as_array_mut().unwrap();
    // Measurement queries already apply their offset. Batch inspection
    // continuations slice a copy of the complete original observation.
    if inspection && offset > 0 {
        rows.drain(..offset.min(rows.len()));
    }
    const BUDGET: usize = 5900;
    if args["full"] != true {
        let mut count = 0;
        for row in rows.iter() {
            let size = row.to_string().len() + 1;
            if count > 0 && bytes + size > BUDGET {
                break;
            }
            bytes += size;
            count += 1;
        }
        rows.truncate(count);
    }
    let returned = rows.len();
    *v.pointer_mut(path).unwrap() = records;
    let next = offset.saturating_add(returned);
    if next < total || (inspection && offset > 0) || bytes > BUDGET {
        let mut page = json!({"offset":offset,"returned":returned,"total":total});
        if next < total {
            page["nextOffset"] = json!(next);
            page["tool"] = json!(if inspection { "read" } else { name });
            if inspection {
                page["id"] = id;
            }
        }
        if bytes > BUDGET {
            page["oversize"] = json!(true);
        }
        v["page"] = page;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_does_not_skip_or_split_a_row() {
        let rows: Vec<_> = (0..12)
            .map(|i| json!({"n":i,"value":"x".repeat(1500)}))
            .collect();
        let original = json!({"inspectionId":3,"data":{"items":rows}});
        let mut seen = vec![];
        loop {
            let mut v = original.clone();
            page("read", &json!({"id":3,"offset":seen.len()}), &mut v);
            assert!(v.to_string().len() < 6100);
            seen.extend(v["data"]["items"].as_array().unwrap().iter().cloned());
            if v["page"]["nextOffset"].is_null() {
                break;
            }
            assert_eq!(v["page"]["nextOffset"], seen.len());
            assert_eq!(v["page"]["id"], 3);
        }
        assert_eq!(seen, rows);
    }
}
