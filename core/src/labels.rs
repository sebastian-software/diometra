//! Compare a supported visible label with the browser's name, preserving uncertainty.
#[derive(Debug, PartialEq, Eq)]
pub enum Comparison {
    Unknown,
    NoVisibleText,
    MissingName,
    Contains,
    Mismatch,
}

fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn compare(visible: &str, name: Option<&str>, uncertain: bool) -> Comparison {
    if uncertain {
        return Comparison::Unknown;
    }
    let label = normalize(visible);
    if label.is_empty() {
        return Comparison::NoVisibleText;
    }
    let Some(name) = name else {
        return Comparison::Unknown;
    };
    let name = normalize(name);
    if name.is_empty() {
        Comparison::MissingName
    } else if name.contains(&label) {
        Comparison::Contains
    } else {
        Comparison::Mismatch
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whitespace_case_and_extra_context() {
        assert_eq!(
            compare(" Öffnen\n jetzt ", Some("Menü ÖFFNEN\u{a0}jetzt"), false),
            Comparison::Contains
        );
        assert_eq!(compare("Email", Some("Phone"), false), Comparison::Mismatch);
    }
    #[test]
    fn absence_is_not_uncertainty() {
        assert_eq!(compare("Email", None, false), Comparison::Unknown);
        assert_eq!(compare("Email", Some(""), false), Comparison::MissingName);
        assert_eq!(
            compare("", Some("Search"), false),
            Comparison::NoVisibleText
        );
        assert_eq!(compare("Email", Some("Phone"), true), Comparison::Unknown);
    }
}
