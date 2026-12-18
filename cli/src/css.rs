//! Preserve declaration evidence independently from the offline cascade.
mod cascade;
mod context;
pub mod graph;
mod variables;
use context::{Registration, Rule, Scope};
use cssparser::{Parser, ParserInput, Token};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Declaration {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rule: Option<Rule>,
    pub name: String,
    value: String,
    text: Option<String>,
    selector: String,
    pub ancestor: usize,
    pub sheet: Option<String>,
    pub stylesheet_path: Option<String>,
    pub range: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<Value>,
    important: bool,
    pub variables: BTreeSet<String>,
    pub longhands: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub syntax_valid: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub declarations: Vec<Declaration>,
    pub resolved: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scopes: Vec<Scope>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    registrations: BTreeMap<String, Registration>,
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

fn add(style: &Value, selector: &str, ancestor: usize, out: &mut Vec<Declaration>, rule: Rule) {
    let ranged =
        style["range"].is_object() || rows(&style["cssProperties"]).any(|p| p["range"].is_object());
    for p in rows(&style["cssProperties"]) {
        // Chrome may include a second, normalized CSSOM copy without a source range.
        if p["disabled"] == true
            || p["implicit"] == true
            || p["parsedOk"] == false
            || ranged && p["range"].is_null() && p["text"].is_null()
        {
            continue;
        }
        let (Some(name), Some(value)) = (p["name"].as_str(), p["value"].as_str()) else {
            continue;
        };
        out.push(Declaration {
            id: Some(out.len()),
            rule: Some(rule.clone()),
            name: if name.starts_with("--") {
                name.into()
            } else {
                name.to_ascii_lowercase()
            },
            value: value.into(),
            text: p["text"].as_str().map(String::from),
            selector: selector.into(),
            ancestor,
            stylesheet_path: None,
            original: None,
            sheet: style["styleSheetId"].as_str().map(String::from),
            range: p["range"].clone(),
            important: p["important"] == true,
            variables: references(value),
            syntax_valid: None,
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
        let mut id = 0;
        for m in rows(&entry["matchedCSSRules"]) {
            let r = &m["rule"];
            let rule = Rule::from_match(m, id);
            let selector = rule
                .selectors
                .iter()
                .filter_map(|s| s["text"].as_str())
                .collect::<Vec<_>>()
                .join(", ");
            add(
                &r["style"],
                if selector.is_empty() {
                    r["selectorList"]["text"].as_str().unwrap_or("")
                } else {
                    &selector
                },
                depth,
                &mut declarations,
                rule,
            );
            id += 1;
        }
        for (src, origin, label) in [
            ("attributesStyle", "attribute", "presentation attribute"),
            ("inlineStyle", "inline", "style attribute"),
        ] {
            add(
                &entry[src],
                label,
                depth,
                &mut declarations,
                Rule {
                    id,
                    origin: origin.into(),
                    ..Default::default()
                },
            );
            id += 1;
        }
    }
    Evidence {
        declarations,
        resolved: BTreeMap::new(),
        registrations: context::registrations(matched),
        scopes: vec![],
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
            .chain(self.registrations.keys())
            .map(String::as_str)
            .collect()
    }
    pub fn trace(&self, property: &str, reverse: bool) -> Value {
        let lower = property.to_ascii_lowercase();
        let property = if property.starts_with("--") {
            property
        } else {
            &lower
        };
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
                } else if d.name == name
                    || d.longhands.iter().any(|v| v == name)
                    || self
                        .scopes
                        .get(d.ancestor)
                        .is_some_and(|s| d.affects(name, s))
                {
                    selected.insert(i);
                    pending.extend(d.variables.iter().map(String::as_str));
                }
            }
        }
        // Include longhand overrides in a shorthand report so its declaration IDs are usable.
        if !reverse && !self.scopes.is_empty() {
            let parts: BTreeSet<_> = selected
                .iter()
                .filter_map(|i| self.declarations.get(*i))
                .filter(|d| d.name == property)
                .flat_map(|d| d.longhands.iter())
                .collect();
            if !parts.is_empty() {
                for (i, d) in self.declarations.iter().enumerate() {
                    if let Some(scope) = self.scopes.get(d.ancestor)
                        && parts.iter().any(|n| d.affects(n, scope))
                    {
                        selected.insert(i);
                    }
                }
            }
        }
        let resolved: BTreeMap<_, _> = visited
            .iter()
            .map(|&name| (name, self.resolved.get(name)))
            .collect();
        let declarations: Vec<_> = selected.iter().map(|&i| &self.declarations[i]).collect();
        let resolution = if self.scopes.is_empty()
            || self.declarations.iter().enumerate().any(|(i, d)| {
                d.rule.is_none() || d.ancestor >= self.scopes.len() || d.id != Some(i)
            }) {
            json!({"status":"unavailable","reason":"missingCascadeContext"})
        } else if reverse {
            self.consumers(property, &selected)
        } else {
            self.resolve(property)
        };
        json!({"resolution":resolution,"schema":"diometra.trace/1","query":property,"reverse":reverse,
            "basis":"matched-candidates","resolvedOnTarget":resolved,"declarations":declarations})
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
            Rule::default(),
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
