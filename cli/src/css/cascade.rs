use super::*;
use std::sync::LazyLock;

static INHERITED: LazyLock<BTreeSet<&str>> =
    LazyLock::new(|| include_str!("inherited.txt").lines().collect());

/// Convert logical box properties into the physical property for this element.
fn physical(name: &str, scope: &Scope) -> String {
    if !name.contains("inline") && !name.contains("block") {
        return name.into();
    }
    let vertical = matches!(
        scope.writing_mode.as_str(),
        "vertical-lr" | "vertical-rl" | "sideways-lr" | "sideways-rl"
    );
    let (mut start, mut end) = if vertical {
        ("top", "bottom")
    } else {
        ("left", "right")
    };
    if (scope.direction == "rtl") ^ (scope.writing_mode == "sideways-lr") {
        std::mem::swap(&mut start, &mut end)
    }
    let (before, after) = if !vertical {
        ("top", "bottom")
    } else if scope.writing_mode.ends_with("-rl") {
        ("right", "left")
    } else {
        ("left", "right")
    };
    for (logical, side) in [
        ("inline-start", start),
        ("inline-end", end),
        ("block-start", before),
        ("block-end", after),
    ] {
        if name == format!("inset-{logical}") {
            return side.into();
        }
        for family in [
            "margin",
            "padding",
            "border",
            "scroll-margin",
            "scroll-padding",
        ] {
            if let Some(tail) = name.strip_prefix(&format!("{family}-{logical}")) {
                return format!("{family}-{side}{tail}");
            }
        }
    }
    for prefix in ["", "min-", "max-"] {
        for axis in ["block", "inline"] {
            if name == format!("{prefix}{axis}-size") {
                return format!(
                    "{prefix}{}",
                    if (axis == "block") == vertical {
                        "width"
                    } else {
                        "height"
                    }
                );
            }
        }
    }
    name.into()
}

#[derive(Default)]
pub(super) struct Selection<'a> {
    pub path: Vec<&'a Declaration>,
    pub source: Option<&'a Declaration>,
    pub state: &'static str,
    pub skipped: Vec<usize>,
}
impl Declaration {
    pub(super) fn affects(&self, property: &str, scope: &Scope) -> bool {
        if property.starts_with("--") {
            return self.name == property;
        }
        if self.name.starts_with("--") {
            return false;
        }
        if self.name == "all" && !matches!(property, "direction" | "unicode-bidi") {
            return true;
        }
        let target = physical(property, scope);
        std::iter::once(&self.name)
            .chain(self.longhands.iter())
            .any(|n| physical(n, scope) == target)
    }
    fn keyword(&self) -> String {
        let text = self.value.trim();
        let lower = text.to_ascii_lowercase();
        if self.important && lower.ends_with("!important") {
            lower[..lower.len() - 10].trim().into()
        } else {
            lower
        }
    }
    fn rule(&self) -> &Rule {
        self.rule
            .as_ref()
            .expect("cascade metadata checked by trace")
    }
    fn origin(&self) -> &str {
        match self.rule().origin.as_str() {
            "inline" | "attribute" | "inspector" => "regular",
            o => o,
        }
    }
    fn inline(&self) -> bool {
        self.rule().origin == "inline"
    }
    // Inline declarations sit in the element's own encapsulation context.
    // Outer parts beat normal inline values, inner host/slot rules beat important inline.
    fn precedence(&self) -> u8 {
        if self.rule().origin == "regular" {
            if self.important
                && (self.selector.contains("::slotted(")
                    || self.selector == ":host"
                    || self.selector.starts_with(":host(") && self.selector.ends_with(')'))
            {
                return 9;
            }
            if !self.important && self.selector.contains("::part(") {
                return 6;
            }
        }
        match (self.important, self.rule().origin.as_str()) {
            (true, "user-agent") => 10,
            (true, "inline") => 8,
            (true, _) => 7,
            (false, "inline") => 5,
            (false, "regular" | "inspector" | "injected") => 4,
            (false, "attribute") => 3,
            _ => 1,
        }
    }
    fn same_layer(&self, other: &Declaration) -> bool {
        self.origin() == other.origin()
            && self.inline() == other.inline()
            && self.rule().tree == other.rule().tree
            && self.rule().layer == other.rule().layer
    }
}
impl Evidence {
    pub(super) fn inherits(&self, name: &str) -> bool {
        if name.starts_with("--") {
            self.registrations.get(name).is_none_or(|r| r.inherits)
        } else {
            INHERITED.contains(name)
        }
    }

    /// The browser sorts rule matches by normal cascade order. Within a layer
    /// take the last match. Important reverses layer and tree ordering.
    pub(super) fn select(&self, property: &str, start: usize) -> Selection<'_> {
        let mut result = Selection {
            state: "initial",
            ..Default::default()
        };
        let inherits = self.inherits(property);
        for (depth, scope) in self.scopes.iter().enumerate().skip(start) {
            if scope.shadow
                || scope
                    .animated
                    .iter()
                    .any(|a| a == property || physical(a, scope) == physical(property, scope))
            {
                result.state = if scope.shadow {
                    "shadowScope"
                } else {
                    "animated"
                };
                return result;
            }
            let mut candidates: Vec<_> = self
                .declarations
                .iter()
                .filter(|d| d.ancestor == depth && !d.rule().inactive && d.affects(property, scope))
                .collect();
            if candidates.iter().any(|d| d.rule().uncertain) {
                result.state = "ambiguous";
                return result;
            }
            let mut next = inherits;
            while !candidates.is_empty() {
                let priority = candidates
                    .iter()
                    .map(|d| d.precedence())
                    .max()
                    .unwrap_or_default();
                let mut same = candidates
                    .iter()
                    .copied()
                    .filter(|d| d.precedence() == priority);
                let Some(first) = same.next() else { break };
                let d = same
                    .rfind(|d| !first.important || first.same_layer(d))
                    .unwrap_or(first);
                result.path.push(d);
                let keyword = d.keyword();
                match keyword.as_str() {
                    "revert" | "revert-rule" | "revert-layer" => {
                        candidates.retain(|other| {
                            let keep = match keyword.as_str() {
                                "revert" => other.origin() != d.origin(),
                                "revert-rule" => other.rule().id != d.rule().id,
                                _ => !other.same_layer(d),
                            };
                            if !keep && other.id != d.id {
                                result.skipped.extend(other.id)
                            }
                            keep
                        });
                        continue;
                    }
                    "inherit" => next = true,
                    "initial" => next = false,
                    "unset" => next = inherits,
                    _ => {
                        result.state = "declared";
                        result.source = Some(d);
                        next = false;
                    }
                }
                result.skipped.extend(
                    candidates
                        .iter()
                        .filter(|c| c.id != d.id)
                        .filter_map(|c| c.id),
                );
                break;
            }
            if !next {
                break;
            }
        }
        if result.source.is_none() && self.registrations.contains_key(property) {
            result.state = "registeredInitial"
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direction_and_vertical_axes() {
        let mut s = Scope {
            direction: "rtl".into(),
            writing_mode: "horizontal-tb".into(),
            ..Default::default()
        };
        assert_eq!(physical("padding-inline-start", &s), "padding-right");
        s.writing_mode = "vertical-rl".into();
        assert_eq!(physical("margin-inline-start", &s), "margin-bottom");
        assert_eq!(physical("border-block-end-color", &s), "border-left-color");
        assert_eq!(physical("inline-size", &s), "height");
    }
}
