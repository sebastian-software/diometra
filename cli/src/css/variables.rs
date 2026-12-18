use super::*;

/// Preserve occurrences and fallback nesting. A set of referenced names alone
/// cannot distinguish an unused fallback from a selected dependency.
struct Call {
    range: std::ops::Range<usize>,
    name: String,
    fallback: Option<String>,
}

fn calls(text: &str) -> Vec<Call> {
    fn scan(parser: &mut Parser<'_, '_>, found: &mut Vec<Call>, depth: usize) {
        loop {
            let start = parser.position().byte_index();
            let Ok(token) = parser.next_including_whitespace_and_comments() else {
                break;
            };
            let var = match token {
                Token::Function(n) => n.eq_ignore_ascii_case("var"),
                Token::ParenthesisBlock | Token::SquareBracketBlock | Token::CurlyBracketBlock => {
                    false
                }
                _ => continue,
            };
            if depth >= 64 {
                continue;
            }
            let before = found.len();
            let _: Result<(), cssparser::ParseError<'_, ()>> = parser.parse_nested_block(|block| {
                if var {
                    if let Ok(name) = block.expect_ident_cloned() {
                        let fallback = if block.try_parse(|p| p.expect_comma()).is_ok() {
                            let start = block.position();
                            while block.next_including_whitespace_and_comments().is_ok() {}
                            Some(block.slice_from(start).trim().to_owned())
                        } else {
                            None
                        };
                        found.push(Call {
                            range: start..start,
                            name: name.to_string(),
                            fallback,
                        });
                    }
                } else {
                    scan(block, found, depth + 1)
                }
                Ok(())
            });
            if var && found.len() > before {
                found[before].range.end = parser.position().byte_index()
            }
        }
    }
    let mut found = Vec::new();
    let mut input = ParserInput::new(text);
    scan(&mut Parser::new(&mut input), &mut found, 0);
    found
}

// Only substitute var() tokens. Computation of lengths, colors, etc. stays
// with Blink. A comment fences the tokens so var(--n)px cannot become 2px.
fn substitute(text: &str, scope: &Scope, depth: usize) -> Option<String> {
    if depth > 64 {
        return None;
    }
    let mut result = String::new();
    let mut start = 0;
    for call in calls(text) {
        let v = match scope.values.get(&call.name)? {
            Some(v) => v.clone(),
            None => substitute(call.fallback.as_deref()?, scope, depth + 1)?,
        };
        result.push_str(&text[start..call.range.start]);
        result.push_str("/**/");
        result.push_str(&v);
        result.push_str("/**/");
        if result.len() > 65536 {
            return None;
        }
        start = call.range.end;
    }
    result.push_str(&text[start..]);
    Some(result)
}

impl Evidence {
    pub fn syntax_checks(&self) -> Vec<(usize, &str, String)> {
        self.declarations
            .iter()
            .enumerate()
            .filter_map(|(i, d)| {
                if d.variables.is_empty() || d.name.starts_with("--") {
                    return None;
                }
                let text = d.value.trim();
                let text = if d.important && text.to_ascii_lowercase().ends_with("!important") {
                    &text[..text.len() - 10]
                } else {
                    text
                };
                substitute(text, self.scopes.get(d.ancestor)?, 0).map(|v| (i, d.name.as_str(), v))
            })
            .collect()
    }
}

#[derive(Default)]
struct Walk {
    seen: BTreeSet<(usize, String)>,
    steps: Vec<Value>,
    active: BTreeSet<String>,
    incomplete: bool,
    invalid: bool,
}

impl Evidence {
    /// Same-element cycles include references in otherwise unused fallbacks.
    /// The browser's captured computed value determines availability.
    fn cycle(&self, first: &Declaration) -> bool {
        let mut todo: Vec<_> = first.variables.iter().collect();
        let mut seen = BTreeSet::new();
        while let Some(n) = todo.pop() {
            if n == &first.name {
                return true;
            }
            if !seen.insert(n) {
                continue;
            }
            if let Some(d) = self.select(n, first.ancestor).source
                && d.ancestor == first.ancestor
            {
                todo.extend(d.variables.iter());
            }
        }
        false
    }

    fn expand(&self, text: &str, depth: usize, level: usize, from: &str, w: &mut Walk) {
        if level >= 64 || w.steps.len() >= 1024 {
            w.incomplete = true;
            return;
        }
        for call in calls(text) {
            if w.steps.len() >= 1024 {
                w.incomplete = true;
                return;
            }
            let n = &call.name;
            let source = self.select(n, depth);
            let value = self.scopes[depth].values.get(n);
            let unavailable = matches!(value, Some(None));
            let uncertain = value.is_none()
                || !matches!(source.state, "declared" | "initial" | "registeredInitial");
            let branch = if uncertain {
                "unknown"
            } else if unavailable && call.fallback.is_some() {
                "fallback"
            } else if unavailable {
                "invalid"
            } else {
                "variable"
            };
            let cycle = unavailable && source.source.is_some_and(|d| self.cycle(d));
            w.steps.push(
                json!({"name":n,"from":from,"atAncestor":depth,"branch":branch,
                "fallback":call.fallback,"computedAtUse":value,"source":source.source,
                "state":source.state,"cycle":cycle,"registration":self.registrations.get(n)}),
            );
            if uncertain {
                w.incomplete = true;
                continue;
            }
            if unavailable {
                if let Some(f) = &call.fallback {
                    self.expand(f, depth, level + 1, from, w)
                } else {
                    w.invalid = true
                }
                continue;
            }
            if source.source.is_some() && self.registrations.get(n).is_some_and(|r| r.syntax != "*")
            {
                w.incomplete = true;
            }
            w.active.insert(n.clone());
            if let Some(d) = source.source
                && w.seen.insert((d.ancestor, n.clone()))
            {
                self.expand(&d.value, d.ancestor, level + 1, &d.name, w)
            }
        }
    }
    fn walk(&self, d: &Declaration) -> Walk {
        let mut w = Walk::default();
        self.expand(&d.value, d.ancestor, 0, &d.name, &mut w);
        w
    }
    pub(super) fn resolve(&self, name: &str) -> Value {
        let selection = self.select(name, 0);
        let walk = selection.source.map(|d| self.walk(d)).unwrap_or_default();
        let mut status = selection.state;
        if status == "initial" && selection.path.is_empty() && !self.resolved.contains_key(name) {
            status = "notCaptured";
        }
        let mut reason = None;
        if let Some(d) = selection.source {
            if name.starts_with("--") && self.scopes[0].values.get(name) == Some(&None) {
                status = "invalidAtComputedValue";
                if self.cycle(d) {
                    reason = Some("cycle")
                }
            } else if d.syntax_valid == Some(false) {
                status = "invalidAtComputedValue";
                reason = Some("substitutedSyntax");
            } else if self
                .registrations
                .get(name)
                .is_some_and(|r| r.syntax != "*")
            {
                status = "partial";
                reason = Some("typedRegistration");
            } else if walk.incomplete {
                status = "partial";
            } else if walk.invalid {
                status = "invalidAtComputedValue"
            } else if d.name == name && !d.longhands.is_empty() {
                status = "shorthand";
                reason = Some("queryIndividualLonghands")
            } else if d.value.contains("if(")
                || d.value.contains("attr(")
                || d.value.contains("env(")
            {
                status = "partial";
                reason = Some("conditionalOrExternalValue");
            }
        }
        let defaulting = if status == "invalidAtComputedValue" && !name.starts_with("--") {
            if self.inherits(name) {
                let parent = self.select(name, selection.source.map_or(1, |d| d.ancestor + 1));
                json!({"mode":"inherit","parentState":parent.state,"parentCandidate":parent.source})
            } else {
                json!({"mode":"initial"})
            }
        } else {
            Value::Null
        };
        let longhands=selection.source.filter(|d|d.name==name).map(|d|d.longhands.iter().map(|n|{
            let part=self.select(n,0);
            json!({"property":n,"state":part.state,"winnerId":part.path.first().and_then(|d|d.id),"sourceId":part.source.and_then(|d|d.id),"computed":self.resolved.get(n)})
        }).collect::<Vec<_>>()).unwrap_or_default();
        json!({"status":status,"reason":reason,"winner":selection.path.first(),
            "defaulting":defaulting,"longhands":longhands,
            "source":selection.source,"path":selection.path.iter().map(|d|d.id).collect::<Vec<_>>(),
            "overridden":selection.skipped,"computed":self.resolved.get(name),
            "registration":self.registrations.get(name),"variables":walk.steps})
    }

    pub(super) fn consumers(&self, name: &str, indices: &BTreeSet<usize>) -> Value {
        let mut consumers = BTreeSet::new();
        let mut partial = false;
        for i in indices {
            let d = &self.declarations[*i];
            let props: Vec<_> = if d.longhands.is_empty() {
                vec![&d.name]
            } else {
                d.longhands.iter().collect()
            };
            for prop in props {
                let sel = self.select(prop, 0);
                if !matches!(sel.state, "declared" | "initial" | "registeredInitial") {
                    partial = true
                }
                if sel.source.is_some_and(|s| s.id == d.id) {
                    let w = self.walk(d);
                    partial |= w.incomplete;
                    if !w.invalid
                        && !w.incomplete
                        && d.syntax_valid != Some(false)
                        && w.active.contains(name)
                    {
                        consumers.insert(prop);
                    }
                }
            }
        }
        json!({"status":if partial{"partial"}else{"traced"},"activeConsumers":consumers})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fallback_is_a_token_sequence() {
        let v = calls("calc(var(--X, min(2em, var(--a))) + var(--y,))");
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].fallback.as_deref(), Some("min(2em, var(--a))"));
        assert_eq!(v[1].fallback.as_deref(), Some(""));
    }
}
