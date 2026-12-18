//! Adapted from Impeccable engine-v0.1.54, css/measures.rs.
//! Copyright 2025 Paul Bakaus, Apache-2.0. See THIRD_PARTY_NOTICES.md.
//! Modified for computed px values, nested functions and explicit layer evidence.

#[derive(Debug, PartialEq)]
pub struct Layer<'a> {
    pub color: &'a str,
    pub x: f64,
    pub y: f64,
    pub blur: f64,
    pub spread: f64,
    pub inset: bool,
}

impl Layer<'_> {
    pub fn kind(&self) -> &'static str {
        if transparent(self.color) {
            return "transparent";
        }
        if self.blur == 0. && self.x.hypot(self.y) + self.spread <= 0. {
            return "zeroExtent";
        }
        match (self.x == 0. && self.y == 0., self.blur == 0.) {
            (true, true) => "ring",
            (true, false) => "centeredBlur",
            (false, true) => "hardOffset",
            (false, false) => "offsetBlur",
        }
    }

    pub fn candidate(&self) -> bool {
        !matches!(self.kind(), "transparent" | "zeroExtent")
    }
}

// Chromium serializes alpha as a fourth comma argument or after a slash.
pub fn transparent(color: &str) -> bool {
    if color == "transparent" {
        return true;
    }
    let Some(body) = color.strip_suffix(')') else {
        return false;
    };
    let alpha = body.rsplit_once('/').or_else(|| {
        (body.starts_with("rgba(") || body.starts_with("hsla("))
            .then(|| body.rsplit_once(','))
            .flatten()
    });
    alpha.is_some_and(|(_, a)| a.trim().trim_end_matches('%').parse::<f64>() == Ok(0.))
}

fn split(s: &str, sep: char) -> impl Iterator<Item = &str> {
    let mut depth = 0i32;
    s.split(move |c| {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        depth == 0 && c == sep
    })
}

pub fn layers(s: &str) -> impl Iterator<Item = (&str, Option<Layer<'_>>)> {
    split(s, ',')
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "none")
        .map(|raw| (raw, parse(raw)))
}

fn parse(raw: &str) -> Option<Layer<'_>> {
    let mut color = None;
    let mut inset = false;
    let mut nums = [0.; 4];
    let mut n = 0;
    for part in split(raw, ' ').filter(|s| !s.is_empty()) {
        if part == "inset" {
            inset = true
        } else if let Some(px) = part.strip_suffix("px") {
            let v = px.parse::<f64>().ok().filter(|v| v.is_finite())?;
            *nums.get_mut(n)? = v;
            n += 1;
        } else if color.replace(part).is_some() {
            return None;
        }
    }
    if n < 2 {
        return None;
    }
    Some(Layer {
        color: color?,
        x: nums[0],
        y: nums[1],
        blur: nums[2],
        spread: nums[3],
        inset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    // Computed-value cases adapted from Impeccable's box_shadow_paints_cases.
    #[test]
    fn candidate_matches_upstream_computed_examples() {
        for (css, expected) in [
            ("none", false),
            ("", false),
            (
                "rgba(0, 0, 0, 0) 0px 0px 0px 0px, rgba(0, 0, 0, 0) 0px 0px 0px 0px",
                false,
            ),
            ("rgb(0, 0, 0) 0px 0px 0px 0px", false),
            ("rgba(0, 0, 0, 0) 0px 4px 6px 0px", false),
            ("rgb(229, 231, 235) 0px 1px 0px 0px", true),
            (
                "rgba(0, 0, 0, 0) 0px 0px 0px 0px, rgba(0, 0, 0, 0.1) 0px 0px 0px 1px",
                true,
            ),
            ("rgb(0, 0, 0) 0px 0px 0px -1px", false),
            ("rgb(0, 0, 0) 0px 0px 0px -4px inset", false),
            ("rgb(0, 0, 0) 2px -2px 0px -3px", false),
            ("rgb(0, 0, 0) 4px 4px 0px -4px", true),
            ("rgb(0, 0, 0) 0px 4px 0px -3px", true),
            ("rgb(0, 0, 0) 0px 0px 6px -2px", true),
        ] {
            assert_eq!(
                layers(css).any(|(_, l)| l.unwrap().candidate()),
                expected,
                "{css}"
            );
        }
    }

    #[test]
    fn separate_layers_without_splitting_colors() {
        let v: Vec<_> = layers("rgba(1, 2, 3, 0) 0px 0px 2px, color(display-p3 1 0 0 / 0.6) 0px 0px 0px 2px inset, rgb(1, 2, 3) -2px 3px 0px 0px, bad").collect();
        assert_eq!(v.len(), 4);
        assert_eq!(v[0].1.as_ref().unwrap().kind(), "transparent");
        let ring = v[1].1.as_ref().unwrap();
        assert!(ring.inset && ring.candidate());
        assert_eq!(ring.kind(), "ring");
        assert_eq!(v[2].1.as_ref().unwrap().kind(), "hardOffset");
        assert!(v[3].1.is_none());
        assert!(transparent("oklch(0.9 0.1 90 / 0%)"));
        assert!(
            !layers("black 0px 1px 0px -2px")
                .next()
                .unwrap()
                .1
                .unwrap()
                .candidate()
        );
    }
}
