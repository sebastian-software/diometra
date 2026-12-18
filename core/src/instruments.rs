//! Deterministic indexes over one composed-tree traversal. All IDs are row offsets.
use crate::{Rect, relate, shadow};
use std::collections::BTreeMap;

pub type Line = (f64, String, String);

pub struct Input<'a> {
    pub parent: Option<usize>,
    pub rect: Rect,
    pub has_box: bool,
    pub control: bool,
    pub fill: &'a str,
    pub image: bool,
    pub edges: &'a [Line; 4],
    pub outline: &'a Line,
    pub border_image: bool,
    pub shadow: &'a str,
    pub position: &'a str,
    pub z: &'a str,
    pub item: bool,
    pub triggers: &'a [String],
    pub top: &'a [String],
    pub overflow: &'a [String; 2],
}

#[derive(Default)]
pub struct Group {
    pub elements: Vec<usize>,
    pub occurrences: usize,
}

#[derive(Default)]
pub struct Index(pub BTreeMap<String, Group>);

impl Index {
    pub(crate) fn add(&mut self, key: impl Into<String>, id: usize) {
        let group = self.0.entry(key.into()).or_default();
        group.occurrences += 1;
        if group.elements.last() != Some(&id) {
            group.elements.push(id)
        }
    }
    pub fn count(&self, key: &str) -> usize {
        self.0.get(key).map_or(0, |g| g.elements.len())
    }
    pub fn distinct(&self, prefix: &str) -> usize {
        self.0.keys().filter(|k| k.starts_with(prefix)).count()
    }
}

#[derive(Default)]
pub struct Facts {
    pub surface: bool,
    pub enclosing: Option<usize>,
    pub enclosing_frame: Option<usize>,
    pub depth: usize,
    pub insets: Option<[f64; 4]>,
    pub context: bool,
    pub parent_context: Option<usize>,
    pub overflow_ancestor: Option<usize>,
    pub reasons: Vec<String>,
    pub overlaps: Vec<(usize, f64)>,
}

#[derive(Default)]
pub struct Report {
    pub surfaces: Index,
    pub borders: Index,
    pub elevation: Index,
    pub stacking: Index,
    pub facts: Vec<Facts>,
    pub boxes: usize,
    pub pairs_checked: usize,
    pub overlaps: usize,
    pub truncated: bool,
}

fn visible((width, style, color): &Line) -> bool {
    *width > 0. && !matches!(style.as_str(), "none" | "hidden") && !shadow::transparent(color)
}

fn borders(index: &mut Index, id: usize, row: &Input<'_>) -> usize {
    if visible(row.outline) {
        index.add("outline", id)
    }
    if row.border_image {
        index.add("borderImage", id)
    }
    let mut sides = vec![];
    let mut recipe = vec![];
    for (side, line) in ["top", "right", "bottom", "left"]
        .into_iter()
        .zip(row.edges)
    {
        if !visible(line) {
            continue;
        }
        let (w, s, c) = line;
        sides.push(side);
        let style = format!("{w}px {s} {c}");
        index.add(format!("line:{style}"), id);
        index.add(format!("style:{s}"), id);
        index.add("edges", id);
        recipe.push(format!("{side} {style}"));
    }
    if !sides.is_empty() {
        index.add(
            match sides.len() {
                4 => "frame",
                1 => "single",
                _ => "partial",
            },
            id,
        );
        index.add(format!("sides:{}", sides.join("+")), id);
        index.add(format!("recipe:{}", recipe.join(" | ")), id);
        if sides.len() == 4 && row.edges.windows(2).any(|p| p[0] != p[1]) {
            index.add("mixedFrame", id)
        }
    }
    sides.len()
}

fn elevation(index: &mut Index, id: usize, css: &str) -> bool {
    let mut candidate = false;
    let mut count = 0;
    for (raw, layer) in shadow::layers(css) {
        count += 1;
        index.add("layers", id);
        index.add(format!("layer:{raw}"), id);
        let Some(layer) = layer else {
            index.add("unparsed", id);
            continue;
        };
        index.add(layer.kind(), id);
        if layer.candidate() {
            let placement = if layer.inset { "inset" } else { "outer" };
            index.add(placement, id);
            index.add(format!("{placement}:{}", layer.kind()), id);
            candidate = true;
            index.add("candidate", id);
        }
    }
    if count != 0 {
        index.add("declared", id);
        index.add(format!("recipe:{css}"), id);
        if count > 1 {
            index.add("multiple", id)
        }
    }
    candidate
}

fn insets(a: Rect, b: Rect) -> Option<[f64; 4]> {
    let gaps = [
        b.y - a.y,
        a.x + a.width - (b.x + b.width),
        a.y + a.height - (b.y + b.height),
        b.x - a.x,
    ];
    gaps.iter().all(|&x| x >= 0.).then_some(gaps)
}

fn surfaces(r: &mut Report, rows: &[Input<'_>], id: usize, f: &mut Facts) {
    let row = &rows[id];
    let n = borders(&mut r.borders, id, row);
    let shadow = elevation(&mut r.elevation, id, row.shadow);
    let mut signals = vec![];
    if !shadow::transparent(row.fill) {
        signals.push("fill")
    }
    if row.image {
        signals.push("image")
    }
    if n == 4 {
        signals.push("frame")
    }
    if shadow {
        signals.push("shadow")
    }
    if signals.is_empty() {
        return;
    }
    f.surface = true;
    f.depth = 1;
    let index = &mut r.surfaces;
    index.add("all", id);
    index.add(if row.control { "control" } else { "other" }, id);
    for &signal in &signals {
        index.add(signal, id)
    }
    index.add(format!("combination:{}", signals.join("+")), id);
    let mut p = row.parent;
    while let Some(a) = p {
        if r.facts[a].surface
            && let Some(gaps) = insets(rows[a].rect, row.rect)
        {
            if f.enclosing.is_none() {
                f.enclosing = Some(a);
                f.depth = r.facts[a].depth + 1;
                f.insets = Some(gaps);
                index.add("nested", id);
            }
            if n != 4 {
                break;
            }
            if rows[a].edges.iter().all(visible) {
                f.enclosing_frame = Some(a);
                if f.enclosing == Some(a) {
                    index.add("directNestedFrame", id)
                }
                index.add("nestedFrame", id);
                index.add(
                    if row.control {
                        "nestedFrameControl"
                    } else {
                        "nestedFrameOther"
                    },
                    id,
                );
                break;
            }
        }
        p = rows[a].parent;
    }
    index.add(format!("depth:{}", f.depth), id);
}

fn stacking(r: &mut Report, rows: &[Input<'_>], id: usize, f: &mut Facts) {
    let row = &rows[id];
    let index = &mut r.stacking;
    if let Some(p) = row.parent {
        let parent = &r.facts[p];
        f.parent_context = if parent.context {
            Some(p)
        } else {
            parent.parent_context
        };
        f.overflow_ancestor = if rows[p].overflow.iter().any(|v| v != "visible") {
            Some(p)
        } else {
            parent.overflow_ancestor
        };
    }
    f.reasons = row.triggers.to_vec();
    if !row.top.is_empty() {
        f.parent_context = None;
        f.overflow_ancestor = None;
        index.add("topLayer", id);
        f.reasons.extend_from_slice(row.top);
    }
    if matches!(row.position, "fixed" | "sticky") {
        f.reasons.push(row.position.into())
    }
    if row.z != "auto" {
        index.add("numeric", id);
        index.add(format!("z:{}", row.z), id);
        if row.position != "static" || row.item {
            f.reasons.push("z-index".into());
        } else {
            index.add("inactiveZ", id)
        }
    }
    f.context = !f.reasons.is_empty();
    if f.context {
        index.add("contexts", id);
        for k in &f.reasons {
            index.add(format!("reason:{k}"), id)
        }
        if f.overflow_ancestor.is_some() {
            index.add("underOverflow", id)
        }
        let parent = if !row.top.is_empty() {
            "topLayer".into()
        } else {
            f.parent_context.map_or("outside".into(), |p| p.to_string())
        };
        index.add(format!("parent:{parent}"), id);
        if f.reasons.iter().any(|k| k == "z-index") {
            index.add(format!("parent:{parent}:z:{}", row.z), id);
        }
    }
}

pub fn measure(rows: &[Input<'_>]) -> Result<Report, &'static str> {
    let mut r = Report::default();
    let mut peers = BTreeMap::<_, Vec<usize>>::new();
    for (id, row) in rows.iter().enumerate() {
        if row.parent.is_some_and(|p| p >= id) {
            return Err("invalid measurement parent");
        }
        let mut f = Facts::default();
        if row.has_box {
            r.boxes += 1;
            surfaces(&mut r, rows, id, &mut f);
        }
        // Zero-size ancestors can still establish a stacking context.
        stacking(&mut r, rows, id, &mut f);
        if row.has_box && f.context && !row.triggers.iter().any(|t| t == "root") {
            peers
                .entry((f.parent_context, !row.top.is_empty()))
                .or_default()
                .push(id);
        }
        r.facts.push(f);
    }
    // Bound the quadratic case and explicitly report incomplete comparisons.
    'pairs: for group in peers.values() {
        for (i, &id) in group.iter().enumerate() {
            for &other in &group[..i] {
                if r.pairs_checked == 50_000 {
                    r.truncated = true;
                    break 'pairs;
                }
                r.pairs_checked += 1;
                let area = relate(rows[id].rect, rows[other].rect)
                    .ok_or("invalid intersection")?
                    .intersection_area;
                if area > 0. {
                    r.facts[id].overlaps.push((other, area));
                    r.facts[other].overlaps.push((id, area));
                    r.overlaps += 1;
                }
            }
        }
    }
    for (id, f) in r.facts.iter().enumerate() {
        if !f.overlaps.is_empty() {
            r.stacking.add("overlap", id)
        }
    }
    Ok(r)
}
