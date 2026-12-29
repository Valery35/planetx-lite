// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Локальные эскизы из editor.html. Начало сетки совпадает с точкой меню.
use crate::i18n::{Lang, tr};
use scene::features::Kind;
use scene::kml::{Folder, Item, Place};

pub const NAMES: [&str; 10] = [
    "Study area",
    "Bridge and ramp",
    "Dam and channel",
    "Pit and placer",
    "Road bridge",
    "Loop ramp",
    "Benched pit",
    "Embankment dam",
    "Gold placer",
    "Open channel",
];
type Sketch = (usize, f64, String, Vec<(f64, f64)>);
const COLORS: [[u8; 4]; 6] = [
    [255, 237, 221, 255],
    [255, 222, 102, 255],
    [218, 157, 81, 255],
    [220, 199, 170, 255],
    [255, 202, 37, 255],
    [85, 216, 252, 255],
];

pub fn folder(
    lang: Lang,
    (lat, lon): (f64, f64),
    index: usize,
    variant: usize,
    angle: i32,
) -> Option<Folder> {
    if !(-85.0..=85.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    let mut catalog: Vec<Vec<Vec<Sketch>>> =
        serde_json::from_str(include_str!("examples.json")).ok()?;
    let version = if index == 0 { 1 } else { variant };
    let group = catalog.get_mut(index)?.get_mut(version.checked_sub(1)?)?;
    let (sin, cos) = (angle as f64).to_radians().sin_cos();
    let scale = 111320.0 * lat.to_radians().cos();
    let mut items = Vec::new();
    for (id, h, model, xy) in group.drain(..) {
        let points = xy
            .into_iter()
            .map(|(x, y)| {
                (
                    lat + (y * cos - x * sin) / 111320.0,
                    (lon + (x * cos + y * sin) / scale + 180.0).rem_euclid(360.0) - 180.0,
                )
            })
            .collect();
        let kind = if id == 2 { Kind::Polygon } else { Kind::Line };
        let mut place = Place::new(tr(lang, NAMES.get(id + 4)?), kind, points);
        place.height = h;
        place.extrude = true;
        place.mode = "relativeToGround".into();
        place.color = *COLORS.get(id)?;
        place.fill = Some(place.color);
        place.width = 2.0;
        place.data = Some(vec![("px_model".into(), model)]);
        items.push(Item::Place(place));
    }
    let title = format!("{} · {} · {}°", tr(lang, NAMES.get(index)?), version, angle);
    Some(Folder::with(&title, items))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[allow(clippy::unwrap_used)]
    fn examples_at_dateline() {
        for (i, n) in [6, 2, 2, 2, 1, 1, 1, 1, 1, 1].into_iter().enumerate() {
            for v in 1..=16 {
                let f = folder(Lang::RU, (70.0, 180.0), i, v, 90).unwrap();
                assert_eq!(f.children.len(), n);
                for item in f.children {
                    if let Item::Place(p) = item {
                        assert!(p.data.unwrap()[0].1.contains("|v1|"));
                        assert!(p.points.iter().all(|(lat, lon)| (lat - 70.0).abs() < 0.003
                            && lon.abs() <= 180.0
                            && lon.abs() > 179.99));
                    }
                }
            }
        }
        assert!(folder(Lang::EN, (90., 0.), 2, 1, 0).is_none());
    }
}
