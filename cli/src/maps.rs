//! Resolve positions only. Never persist map URLs, original bodies or credentials.
use oxc_sourcemap::SourceMap;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use url::Url;

const LIMIT: usize = 4 * 1024 * 1024;

#[derive(Default)]
pub struct Sheet {
    pub path: Option<String>,
    pub base: Option<Url>,
    pub link: Option<String>,
    pub map: Option<Result<Index, &'static str>>,
}
impl Sheet {
    pub fn new(header: &Value) -> Self {
        let base = header["sourceURL"]
            .as_str()
            .and_then(|u| Url::parse(u).ok())
            .filter(|u| matches!(u.scheme(), "http" | "https"));
        Self {
            path: base.as_ref().map(|u| u.path().into()),
            base,
            link: header["sourceMapURL"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(String::from),
            map: None,
        }
    }
    pub fn link(&self) -> Option<Result<Url, &'static str>> {
        let link = self.link.as_ref()?;
        Some(if link.len() > LIMIT * 2 {
            Err("tooLarge")
        } else {
            Url::options()
                .base_url(self.base.as_ref())
                .parse(link)
                .map_err(|_| "invalidUrl")
        })
    }
    pub fn original(&self, range: &Value) -> Option<Value> {
        match self.map.as_ref()? {
            Err(e) => Some(json!({"status":e})),
            Ok(index) => Some(
                index
                    .lookup(range)
                    .unwrap_or_else(|| json!({"status":"unmapped"})),
            ),
        }
    }
}

type Position = (u32, u32, u32);
pub struct Index {
    // One entry per generated segment. Unmapped segments end a previous match.
    positions: BTreeMap<(u32, u32), Option<Position>>,
    paths: Vec<Option<String>>,
}
impl Index {
    pub fn inline(link: &Url, base: Option<&Url>) -> Result<Self, &'static str> {
        let (bytes, _) = data_url::DataUrl::process(link.as_str())
            .map_err(|_| "invalidData")?
            .decode_to_vec()
            .map_err(|_| "invalidData")?;
        Self::decode(
            std::str::from_utf8(&bytes).map_err(|_| "invalidData")?,
            base,
        )
    }
    pub fn decode(text: &str, base: Option<&Url>) -> Result<Self, &'static str> {
        if text.len() > LIMIT {
            return Err("tooLarge");
        }
        let text = if text.starts_with(")]}'") {
            text.split_once('\n').ok_or("invalidData")?.1
        } else {
            text
        };
        let map = SourceMap::from_json_string(text).map_err(|_| "invalidMap")?;
        let root = map.get_source_root().unwrap_or("");
        let paths = map
            .get_sources()
            .map(|src| {
                let s = if root.is_empty() {
                    src.to_string()
                } else {
                    format!(
                        "{}/{}",
                        root.trim_end_matches('/'),
                        src.trim_start_matches('/')
                    )
                };
                match Url::options().base_url(base).parse(&s) {
                    Ok(u) if !u.cannot_be_a_base() => Some(u.path().to_owned()),
                    Ok(_) => None,
                    Err(_) => s.split(['?', '#']).next().map(String::from),
                }
            })
            .collect();
        let positions = map
            .get_tokens()
            .map(|t| {
                (
                    (t.get_dst_line(), t.get_dst_col()),
                    t.get_source_id()
                        .map(|id| (id, t.get_src_line(), t.get_src_col())),
                )
            })
            .collect();
        Ok(Self { positions, paths })
    }
    fn lookup(&self, range: &Value) -> Option<Value> {
        let line = u32::try_from(range["startLine"].as_u64()?).ok()?;
        let col = u32::try_from(range["startColumn"].as_u64()?).ok()?;
        let ((_, start), token) = self.positions.range((line, 0)..=(line, col)).next_back()?;
        let (id, l, c) = (*token)?;
        let path = self.paths.get(id as usize)?.as_ref()?;
        Some(
            json!({"status":if *start==col{"exact"}else{"precedingSegment"},"path":path,"line":l,"column":c,"generatedColumn":start}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolves_relative_paths_and_respects_unmapped_regions() {
        let base = Url::parse("https://example.test/assets/theme.css.map?secret").unwrap();
        let i=Index::decode(r#"{"version":3,"sources":["theme.scss?private"],"sourceRoot":"../src","mappings":"EAEG,G;AACA","sourcesContent":["hidden"]}"#,Some(&base)).unwrap();
        let pos = |l, c| i.lookup(&json!({"startLine":l,"startColumn":c}));
        assert_eq!(
            pos(0, 2).unwrap(),
            json!({"status":"exact","path":"/src/theme.scss","line":2,"column":3,"generatedColumn":2})
        );
        assert_eq!(pos(0, 4).unwrap()["status"], "precedingSegment");
        assert!(pos(0, 1).is_none() && pos(0, 5).is_none() && pos(2, 0).is_none());
        assert_eq!(pos(1, 0).unwrap()["line"], 3);
    }
    #[test]
    fn inline_and_invalid() {
        let url=Url::parse("data:application/json,%7B%22version%22:3,%22sources%22:[%22a.scss%22],%22mappings%22:%22AAAA%22%7D").unwrap();
        assert!(Index::inline(&url, None).is_ok());
        assert!(Index::decode("{}", None).is_err());
    }
}
