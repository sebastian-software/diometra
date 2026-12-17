//! Evidence, not cascade arbitration. Preserve all returned author candidates.
use cssparser::{Parser, ParserInput, Token};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Declaration {
    pub name: String,
    value: String,
    text: Option<String>,
    selector: String,
    ancestor: usize,
    pub sheet: Option<String>,
    pub stylesheet_path: Option<String>,
    range: Value,
    important: bool,
    pub variables: BTreeSet<String>,
    longhands: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub declarations: Vec<Declaration>,
    pub resolved: BTreeMap<String, String>,
}

fn references(value: &str) -> BTreeSet<String> {
    fn walk(p: &mut Parser<'_, '_>, out: &mut BTreeSet<String>, depth: usize) {
        while let Ok(t) = p.next() {
            let var = match t {
                Token::Function(name) => name.eq_ignore_ascii_case("var"),
                Token::ParenthesisBlock | Token::SquareBracketBlock | Token::CurlyBracketBlock => {
                    false
                }
                _ => continue,
            };
            if depth >= 64 {
                continue;
            }
            let _: Result<(), cssparser::ParseError<'_, ()>> = p.parse_nested_block(|b| {
                if var
                    && let Ok(name) = b.try_parse(|a| a.expect_ident_cloned())
                    && name.starts_with("--")
                {
                    out.insert(name.to_string());
                }
                walk(b, out, depth + 1);
                Ok(())
            });
        }
    }
    let mut input = ParserInput::new(value);
    let mut out = BTreeSet::new();
    walk(&mut Parser::new(&mut input), &mut out, 0);
    out
}

fn rows(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn add(style: &Value, selector: &str, ancestor: usize, out: &mut Vec<Declaration>) {
    for p in rows(&style["cssProperties"]) {
        // Chrome may include a second, normalized CSSOM copy without a source range.
        if p["disabled"] == true
            || p["implicit"] == true
            || p["parsedOk"] == false
            || p["range"].is_null() && p["text"].is_null()
        {
            continue;
        }
        let (Some(name), Some(value)) = (p["name"].as_str(), p["value"].as_str()) else {
            continue;
        };
        out.push(Declaration {
            name: name.into(),
            value: value.into(),
            text: p["text"].as_str().map(String::from),
            selector: selector.into(),
            ancestor,
            stylesheet_path: None,
            sheet: style["styleSheetId"].as_str().map(String::from),
            range: p["range"].clone(),
            important: p["important"] == true,
            variables: references(value),
            longhands: rows(&p["longhandProperties"])
                .filter_map(|x| x["name"].as_str().map(String::from))
                .collect(),
        });
    }
}

pub fn collect(matched: &Value) -> Evidence {
    let mut declarations = vec![];
    for (depth, entry) in std::iter::once(matched)
        .chain(rows(&matched["inherited"]))
        .enumerate()
    {
        add(
            &entry["inlineStyle"],
            "style attribute",
            depth,
            &mut declarations,
        );
        for m in rows(&entry["matchedCSSRules"]) {
            let r = &m["rule"];
            if r["origin"] != "regular" {
                continue;
            }
            add(
                &r["style"],
                r["selectorList"]["text"].as_str().unwrap_or(""),
                depth,
                &mut declarations,
            );
        }
    }
    Evidence {
        declarations,
        resolved: BTreeMap::new(),
    }
}

impl Evidence {
    pub fn names(&self) -> BTreeSet<&str> {
        self.declarations
            .iter()
            .flat_map(|d| {
                std::iter::once(&d.name)
                    .chain(d.variables.iter())
                    .chain(d.longhands.iter())
            })
            .map(String::as_str)
            .collect()
    }
    pub fn trace(&self, property: &str, reverse: bool) -> Value {
        let mut pending = vec![property];
        let mut visited = BTreeSet::new();
        let mut selected = BTreeSet::new();
        while let Some(name) = pending.pop() {
            if !visited.insert(name) {
                continue;
            }
            for (i, d) in self.declarations.iter().enumerate() {
                if reverse {
                    if d.variables.contains(name) {
                        selected.insert(i);
                        pending.push(&d.name);
                    }
                } else if d.name == name || d.longhands.iter().any(|v| v == name) {
                    selected.insert(i);
                    pending.extend(d.variables.iter().map(String::as_str));
                }
            }
        }
        let resolved: BTreeMap<_, _> = visited
            .iter()
            .map(|&name| (name, self.resolved.get(name)))
            .collect();
        let declarations: Vec<_> = selected.iter().map(|&i| &self.declarations[i]).collect();
        json!({"schema":"eupal.trace/1","query":property,"reverse":reverse,
            "basis":"matched-author-candidates","resolvedOnTarget":resolved,"declarations":declarations})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_references_exclude_comments_and_strings() {
        assert_eq!(
            references(r#"calc(var(--A, var(--b)) * 2) /* var(--x) */ "var(--y)""#),
            BTreeSet::from(["--A".into(), "--b".into()])
        );
    }
    #[test]
    fn cycles_and_reverse_edges_are_bounded() {
        let mut e = collect(&json!({}));
        add(
            &json!({"cssProperties":[
                {"name":"gap","value":"var(--x)","text":"gap:var(--x)"},
                {"name":"--x","value":"var(--y)","text":"--x:var(--y)"},
                {"name":"--y","value":"var(--x)","text":"--y:var(--x)"}
            ]}),
            "p",
            0,
            &mut e.declarations,
        );
        for (q, reverse) in [("gap", false), ("--y", true)] {
            assert_eq!(
                e.trace(q, reverse)["declarations"]
                    .as_array()
                    .unwrap()
                    .len(),
                3
            );
        }
    }
}
