//! Reverse index of observed var() paths. Keys are local to one scan.
use super::*;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Element {
    tag: String,
    position: usize,
    dom_parent: Option<usize>,
    host: Option<usize>,
    slot: Option<usize>,
    parent: Option<usize>,
    part: Option<String>,
    open: bool,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TokenUses {
    definitions: BTreeMap<usize, Value>,
    active: Vec<Edge>,
    fallback: Vec<Edge>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Edge {
    element: usize,
    property: String,
    computed: Option<String>,
    applied_at: usize,
    from: String,
    from_element: usize,
    definition: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fallback: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    #[serde(deserialize_with = "crate::legacy::schema")]
    schema: String,
    elements: Vec<Element>,
    tokens: BTreeMap<String, TokenUses>,
    unresolved: Vec<(usize, String, String)>,
}

impl Graph {
    pub fn new(elements: Vec<Element>) -> Self {
        Self {
            schema: "diometra.graph/1".into(),
            elements,
            tokens: BTreeMap::new(),
            unresolved: vec![],
        }
    }

    fn ancestor(&self, mut index: usize, level: usize) -> Option<usize> {
        for _ in 0..level {
            index = self.elements.get(index)?.parent?
        }
        Some(index)
    }

    fn selector(&self, mut index: usize) -> Option<String> {
        let mut parts = vec![];
        for _ in 0..=self.elements.len() {
            let e = self.elements.get(index)?;
            parts.push(if e.dom_parent.is_some() {
                format!(":nth-child({})", e.position)
            } else if e.host.is_some() {
                format!(":nth-child({}):not(* *)", e.position)
            } else {
                ":root".into()
            });
            if let Some(p) = e.dom_parent {
                parts.push(" > ".to_string());
                index = p
            } else if let Some(h) = e.host {
                parts.push(" >>> ".to_string());
                index = h
            } else {
                return Some(parts.into_iter().rev().collect());
            }
        }
        None
    }

    pub fn record(&mut self, element: usize, e: &Evidence) {
        let mut props = BTreeSet::new();
        for d in &e.declarations {
            if d.name.starts_with("--") {
                if d.ancestor == 0 && e.select(&d.name, 0).source.is_some_and(|s| s.id == d.id) {
                    self.tokens.entry(d.name.clone()).or_default().definitions.insert(element,json!({
                        "references":d.variables,"value":d.value,"selector":d.selector,"original":d.original,"range":d.range,
                        "stylesheetPath":d.stylesheet_path,"sheet":d.sheet
                    }));
                }
                continue;
            }
            if d.variables.is_empty() {
                continue;
            }
            if d.longhands.is_empty() {
                props.insert(&d.name);
            } else {
                props.extend(d.longhands.iter());
            }
        }
        for prop in props {
            let selected = e.select(prop, 0);
            let Some(source) = selected.source else {
                if !matches!(selected.state, "initial" | "registeredInitial") {
                    self.unresolved
                        .push((element, prop.clone(), selected.state.into()));
                }
                continue;
            };
            if source.variables.is_empty() {
                continue;
            }
            let Some(applied_at) = self.ancestor(element, source.ancestor) else {
                self.unresolved
                    .push((element, prop.clone(), "ancestorMismatch".into()));
                continue;
            };
            let r = e.resolve(prop);
            if r["status"] != "declared" {
                self.unresolved.push((
                    element,
                    prop.clone(),
                    r["status"].as_str().unwrap_or("unknown").into(),
                ));
                continue;
            }
            for step in rows(&r["variables"]) {
                let Some(name) = step["name"].as_str() else {
                    continue;
                };
                let definition = step["source"]["ancestor"]
                    .as_u64()
                    .and_then(|a| self.ancestor(element, a as usize));
                let edge = Edge {
                    element,
                    property: prop.clone(),
                    computed: e.resolved.get(prop).cloned(),
                    applied_at,
                    from: step["from"].as_str().unwrap_or(prop).into(),
                    from_element: self
                        .ancestor(
                            element,
                            step["atAncestor"].as_u64().unwrap_or_default() as usize,
                        )
                        .unwrap_or(applied_at),
                    definition,
                    fallback: if step["branch"] == "fallback" {
                        step["fallback"].as_str().map(String::from)
                    } else {
                        None
                    },
                };
                let token = self.tokens.entry(name.into()).or_default();
                if step["branch"] == "variable" {
                    token.active.push(edge)
                } else if step["branch"] == "fallback" {
                    token.fallback.push(edge)
                }
            }
        }
    }

    pub fn summary(&self) -> Value {
        json!({"elements":self.elements.len(),"openRoots":self.elements.iter().filter(|e|e.open).count(),
        "slotted":self.elements.iter().filter(|e|e.slot.is_some()).count(),
        "tokens":self.tokens.len(),"unresolved":self.unresolved.len()})
    }

    pub fn catalog(&self, prefix: &str, offset: usize, limit: usize) -> Result<Value, String> {
        if self.schema != "diometra.graph/1" {
            return Err("expected diometra.graph/1".into());
        }
        let mut tokens = vec![];
        let mut total = 0;
        for (name, t) in self.tokens.iter().filter(|(k, _)| k.starts_with(prefix)) {
            if total >= offset && tokens.len() < limit {
                tokens.push(json!({"name":name,"definitions":t.definitions.len(),
                                   "activeEdges":t.active.len(),"fallbackEdges":t.fallback.len()}))
            }
            total += 1;
        }
        Ok(
            json!({"schema":"diometra.tokens/1","summary":self.summary(),"tokens":tokens,"offset":offset,"total":total}),
        )
    }

    pub fn impact(
        &self,
        name: &str,
        owner: Option<usize>,
        offset: usize,
        limit: usize,
    ) -> Result<Value, String> {
        if self.schema != "diometra.graph/1" || !name.starts_with("--") {
            return Err("expected diometra.graph/1 and --token".into());
        }
        let empty = TokenUses::default();
        let token = self.tokens.get(name).unwrap_or(&empty);
        let mut active = BTreeSet::new();
        let mut fallback = BTreeSet::new();
        let mut count = 0;
        let mut rows = vec![];
        for (branch, edges, ids) in [
            ("active", &token.active, &mut active),
            ("fallback", &token.fallback, &mut fallback),
        ] {
            for edge in edges {
                if owner.is_some() && owner != edge.definition {
                    continue;
                }
                ids.insert(edge.element);
                if count >= offset && rows.len() < limit {
                    let node = self
                        .elements
                        .get(edge.element)
                        .ok_or("invalid graph edge")?;
                    rows.push(json!({"branch":branch,"use":edge,"selector":self.selector(edge.element),"tag":node.tag,"host":node.host,"slot":node.slot,"part":node.part}));
                }
                count += 1;
            }
        }
        let visible: BTreeSet<_> = rows
            .iter()
            .filter_map(|row| row["use"]["definition"].as_u64().map(|id| id as usize))
            .collect();
        let definitions: BTreeMap<_, _> = token
            .definitions
            .iter()
            .filter(|(k, _)| {
                owner.map_or(
                    token.definitions.len() <= limit || visible.contains(*k),
                    |o| o == **k,
                )
            })
            .map(|(k, v)| (k, json!({"selector":self.selector(*k),"declaration":v})))
            .collect();
        Ok(
            json!({"schema":"diometra.impact/1","token":name,"owner":owner,"definitions":definitions,"totalDefinitions":token.definitions.len(),
        "activeElements":active.len(),"fallbackElements":fallback.len(),"totalEdges":count,"offset":offset,"edges":rows,
        "unresolvedProperties":self.unresolved.len()}),
        )
    }
}
