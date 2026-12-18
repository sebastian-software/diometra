use super::*;
use crate::maps::Index;

impl Browser {
    pub(super) fn sources(&mut self, evidence: &mut css::Evidence) {
        for d in &mut evidence.declarations {
            let Some(id) = &d.sheet else { continue };
            let Some(sheet) = self.sheets.get(id) else {
                continue;
            };
            d.stylesheet_path = sheet.path.clone();
            if sheet.map.is_none()
                && let Some(link) = sheet.link()
            {
                let map = match link {
                    Err(e) => Err(e),
                    Ok(url) if url.scheme() == "data" => Index::inline(&url, sheet.base.as_ref()),
                    Ok(url) if !matches!(url.scheme(), "http" | "https") => {
                        Err("unsupportedScheme")
                    }
                    Ok(_) if env::var("DIOMETRA_SOURCE_MAPS").as_deref() != Ok("same-origin") => {
                        Err("externalDisabled")
                    }
                    Ok(url) => {
                        let js =
                            format!("{}({})", include_str!("map.js").trim(), json!(url.as_str()));
                        match self.eval(&js) {
                            Ok(r) if r == "crossOrigin" => Err("crossOrigin"),
                            Ok(r) if r == "tooLarge" => Err("tooLarge"),
                            Ok(r) => r["text"]
                                .as_str()
                                .ok_or("unavailable")
                                .and_then(|s| Index::decode(s, Some(&url))),
                            Err(_) => Err("unavailable"),
                        }
                    }
                };
                if let Some(sheet) = self.sheets.get_mut(id) {
                    sheet.map = Some(map)
                }
            }
            d.original = self.sheets.get(id).and_then(|s| s.original(&d.range));
        }
    }
    pub(super) fn reset_maps(&mut self) {
        for sheet in self.sheets.values_mut() {
            sheet.map = None;
        }
    }
}
