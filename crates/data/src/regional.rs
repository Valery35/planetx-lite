// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Локальный поиск в статическом каталоге planetx-terrain.
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const URL: &str = "https://raw.githubusercontent.com/Valery35/planetx-terrain/main/catalogs/search.json";
pub const LIMIT: u64 = 8 << 20;

#[derive(Default)]
pub struct Filter {
    pub query: String,
    pub year: String,
    pub scale: String,
    pub topic: String,
    pub access: String,
    pub in_view: bool,
}

pub struct Entry {
    pub title: String,
    pub region: String,
    pub topic: String,
    pub access: String,
    pub url: String,
    pub source: String,
    pub source_url: String,
    pub note: String,
    pub author: String,
    pub report: String,
    pub sheet: String,
    pub scale: Option<u64>,
    pub period: Option<(u64, u64)>,
    pub point: Option<[f64; 2]>,
    words: Vec<String>,
}

fn link(v: &Value) -> Option<String> {
    let url = v.as_str()?;
    let host = url.strip_prefix("https://")?.split('/').next()?;
    (host.contains('.')
        && host.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
        && !url.chars().any(|c| c.is_control() || c.is_whitespace() || c == '\\'))
    .then(|| url.to_owned())
}

fn normalize(text: &str) -> String {
    text.to_lowercase()
        .replace('\u{451}', "е")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn sheet_key(text: &str) -> String {
    normalize(text)
        .replace(' ', "")
        .replace('о', "o")
        .replace('х', "x")
        .replace('і', "i")
        .replace('н', "n")
}

/// Обновляем каталог целиком. Частичный ответ не заменяет рабочий список.
pub fn parse(bytes: &[u8]) -> Option<Vec<Entry>> {
    if bytes.len() as u64 > LIMIT {
        return None;
    }
    let doc: Value = serde_json::from_slice(bytes).ok()?;
    if doc["version"].as_u64() != Some(1) {
        return None;
    }
    let mut sources = HashMap::new();
    for s in doc["sources"].as_array()? {
        if sources.insert(s["id"].as_str()?, s).is_some() {
            return None;
        }
    }
    let mut ids = HashSet::new();
    let mut entries = Vec::new();
    for item in doc["items"].as_array()? {
        if !ids.insert(item["id"].as_str()?) {
            return None;
        }
        let src = sources.get(item["source_id"].as_str()?)?;
        let access = item["access"].as_str()?;
        if !matches!(access, "file" | "provider" | "record") {
            return None;
        }
        let period = if item["period"].is_null() {
            None
        } else {
            let a = item["period"][0].as_u64()?;
            let b = item["period"][1].as_u64()?;
            if a > b || b > 9999 {
                return None;
            }
            Some((a, b))
        };
        let point = if let Some(place) = item["place"].as_str() {
            let p = &doc["places"][place]["point"];
            let (x, y) = (p[0].as_f64()?, p[1].as_f64()?);
            if x.abs() > 180. || y.abs() > 90. {
                return None;
            }
            Some([x, y])
        } else {
            None
        };
        let words = item["tokens"]
            .as_array()?
            .iter()
            .map(|t| t.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()?;
        entries.push(Entry {
            title: item["title"].as_str()?.into(),
            region: item["region"].as_str()?.into(),
            topic: item["topic"].as_str()?.into(),
            access: access.into(),
            url: link(&item["url"])?,
            source: src["name"].as_str()?.into(),
            source_url: link(&src["url"])?,
            author: item["author"].as_str().unwrap_or_default().into(),
            report: item["report_number"].as_str().unwrap_or_default().into(),
            note: item["note"].as_str().unwrap_or_default().into(),
            sheet: item["sheet"].as_str().unwrap_or_default().into(),
            scale: item["scale_denominator"].as_u64(),
            period,
            point,
            words,
        });
    }
    (!entries.is_empty()).then_some(entries)
}

impl Filter {
    pub fn results<'a>(&self, rows: &'a [Entry], view: [f64; 4]) -> Vec<&'a Entry> {
        let q = normalize(&self.query);
        let sheet = sheet_key(&q);
        let year = self.year.trim().parse::<u64>().ok();
        let scale = self.scale.split_whitespace().collect::<String>().parse::<u64>().ok();
        let [west, south, east, north] = view;
        let terms: Vec<_> = q
            .split_whitespace()
            .map(|word| {
                let prefix = word.chars().count() >= 3 && !word.bytes().all(|c| c.is_ascii_digit());
                (word, prefix)
            })
            .collect();
        rows.iter()
            .filter(|r| {
                if (!self.topic.is_empty() && self.topic != r.topic)
                    || (!self.access.is_empty() && self.access != r.access)
                    || (!self.scale.trim().is_empty() && (scale.is_none() || scale != r.scale))
                    || (!self.year.trim().is_empty() && !year.zip(r.period).is_some_and(|(y, (a, b))| a <= y && y <= b))
                {
                    return false;
                }
                // Точка места служит только для поиска. Это не рамка листа.
                if self.in_view {
                    let Some([x, y]) = r.point else {
                        return false;
                    };
                    if !(south..=north).contains(&y) || ![x, x - 360., x + 360.].iter().any(|lon| (west..=east).contains(lon)) {
                        return false;
                    }
                }
                self.query.trim().is_empty()
                    || (!q.is_empty()
                        && ((!r.sheet.is_empty() && sheet_key(&r.sheet) == sheet)
                            || terms
                                .iter()
                                .all(|&(word, prefix)| r.words.iter().any(|w| w == word || (prefix && w.starts_with(word))))))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Vec<u8> {
        serde_json::json!({"version":1,"sources":[{"id":"s","url":"https://example.org/","name":"Source"}],
            "places":{"town":{"point":[57.77,56.61]}},
            "items":[{"id":"r","source_id":"s","access":"record","url":"https://example.org/report","title":"Report","region":"Ural","topic":"geology","tokens":["красноуфимск","krasnoufimsk","100341"],"sheet":"О-40-XXXIV","scale_denominator":200000,"period":[1966,1967],"place":"town"}]}).to_string().into_bytes()
    }

    #[test]
    fn search_sheet_and_place() {
        let rows = parse(&sample()).unwrap_or_default();
        let view = [57.7, 56.55, 57.85, 56.68];
        let mut f = Filter {
            in_view: true,
            year: "1967".into(),
            scale: "200 000".into(),
            ..Filter::default()
        };
        for q in ["КРАСНОУФИМСК", "Krasnoufimsk", "O 40 XXXIV", "О-40-XXXIV", "100341"] {
            f.query = q.into();
            assert_eq!(f.results(&rows, view).len(), 1);
        }
        assert!(f.results(&rows, [0., 0., 1., 1.]).is_empty());
        f.year = "1968".into();
        assert!(f.results(&rows, view).is_empty());
        f.year.clear();
        f.access = "file".into();
        assert!(f.results(&rows, view).is_empty());
    }
    #[test]
    fn reject_invalid_updates() {
        let mut d: Value = serde_json::from_slice(&sample()).unwrap_or_default();
        for url in ["javascript:alert(1)", "https://user@example.com/", "file:///tmp/x"] {
            d["items"][0]["url"] = url.into();
            assert!(parse(d.to_string().as_bytes()).is_none());
        }
        assert!(parse(b"{}").is_none());
    }
}
