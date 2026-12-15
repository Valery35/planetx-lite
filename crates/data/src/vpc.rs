// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Локальный каталог PDAL VPC. Один предел точек на весь набор.
use crate::cloud::Cloud;
#[cfg(not(target_arch = "wasm32"))]
use crate::cloud::SparseCloud;
#[cfg(not(target_arch = "wasm32"))]
use std::io::{Read, Seek, SeekFrom};
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn entries(bytes: &[u8]) -> Result<Vec<String>, String> {
    if bytes.len() > 32 << 20 {
        return Err("Слишком большой каталог VPC".into());
    }
    let doc: serde_json::Value = serde_json::from_slice(bytes).map_err(err)?;
    let features = doc["features"].as_array().ok_or("Нет объектов VPC")?;
    if doc["type"] != "FeatureCollection" || features.is_empty() || features.len() > 10000 {
        return Err("Неверный размер каталога VPC".into());
    }
    let mut files = std::collections::BTreeSet::new();
    for feature in features {
        let assets = feature["assets"].as_object().ok_or("Нет файлов в VPC")?;
        let data = assets.get("data").or_else(|| {
            assets.values().find(|a| {
                a["roles"]
                    .as_array()
                    .is_some_and(|r| r.iter().any(|v| v == "data"))
            })
        });
        let href = data
            .and_then(|a| a["href"].as_str())
            .ok_or("Нет адреса облака VPC")?;
        let href = href.replace('\\', "/");
        let href = href.trim_start_matches("./");
        if href.contains(':')
            || href.starts_with('/')
            || href.split('/').any(|c| c == ".." || c.is_empty())
        {
            return Err(format!("Нужна локальная плитка в папке VPC: {href}"));
        }
        let lower = href.to_ascii_lowercase();
        if !lower.ends_with(".las") && !lower.ends_with(".laz") {
            return Err(format!("Недопустимая плитка VPC: {href}"));
        }
        files.insert(href.to_string());
    }
    Ok(files.into_iter().collect())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn tiles(path: &Path) -> Result<Vec<PathBuf>, String> {
    let base = path.canonicalize().map_err(err)?;
    let root = base.parent().ok_or("Нет папки VPC")?;
    let mut bytes = Vec::new();
    std::fs::File::open(&base)
        .map_err(err)?
        .take((32 << 20) + 1)
        .read_to_end(&mut bytes)
        .map_err(err)?;
    let mut files = std::collections::BTreeSet::new();
    for href in entries(&bytes)? {
        let p = root
            .join(&href)
            .canonicalize()
            .map_err(|e| format!("{href}: {e}"))?;
        let ext = p
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !p.starts_with(root) || !p.is_file() || !matches!(ext.as_str(), "las" | "laz") {
            return Err(format!("Недопустимая плитка VPC: {href}"));
        }
        files.insert(p);
    }
    Ok(files.into_iter().collect())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn read(path: &Path, limit: usize) -> Result<Cloud, String> {
    let files = tiles(path)?;
    if files.len() > limit {
        return Err("Предел точек меньше числа плиток".into());
    }
    let mut out = Cloud::default();
    for (i, p) in files.iter().enumerate() {
        let budget = (limit - out.points.len()) / (files.len() - i);
        let name = p.to_string_lossy();
        let mut f = std::fs::File::open(p).map_err(err)?;
        let len = f.metadata().map_err(err)?.len();
        let tile = if name.to_ascii_lowercase().ends_with(".copc.laz") {
            let mut reader = SparseCloud::new(&name, Some(len), budget);
            loop {
                if let Some(c) = reader.read()? {
                    break c;
                }
                for (offset, size) in reader.missing() {
                    if size > 256 << 20 || offset.saturating_add(size) > len {
                        return Err(format!("Неверный блок {name}"));
                    }
                    let mut buf = vec![0; size as usize];
                    f.seek(SeekFrom::Start(offset)).map_err(err)?;
                    f.read_exact(&mut buf).map_err(err)?;
                    reader.insert(offset, &buf);
                }
            }
        } else {
            if len > 512 << 20 {
                return Err(format!("Плитку больше 512 МБ преобразуйте в COPC: {name}"));
            }
            crate::cloud::read(std::fs::read(p).map_err(err)?, &name, budget as u64)?
        };
        append(&mut out, tile, budget);
    }
    if out.points.is_empty() {
        return Err("Нет точек VPC".into());
    }
    Ok(out)
}

pub fn append(out: &mut Cloud, tile: Cloud, budget: usize) {
    if budget == 0 {
        return;
    }
    if out.total == 0 {
        out.epsg = tile.epsg;
    } else if out.epsg != tile.epsg {
        out.epsg = None;
    }
    out.total = out.total.saturating_add(tile.total);
    let stride = tile.points.len().div_ceil(budget).max(1);
    out.points.extend(tile.points.into_iter().step_by(stride));
    out.colors.extend(tile.colors.into_iter().step_by(stride));
}

#[test]
fn local_assets_only() {
    let list = |href: &str| {
        entries(serde_json::json!({"type":"FeatureCollection","features":[
        {"assets":{"data":{"href":"./a.laz"}}},{"assets":{"tile":{"roles":["data"],"href":href}}}
    ]}).to_string().as_bytes())
    };
    assert_eq!(list("a.laz"), Ok(vec!["a.laz".into()]));
    assert_eq!(
        list("b.copc.laz"),
        Ok(vec!["a.laz".into(), "b.copc.laz".into()])
    );
    for name in [
        "../b.las",
        "..\\b.las",
        "https://example.org/a.laz",
        "/a.las",
        "a.csv",
    ] {
        assert!(list(name).is_err());
    }
}
