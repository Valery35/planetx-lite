// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Разломы GEM, границы плит PB2002, кабели OSM: разбор, ближайшая
//! линия, картинка тайла. Перенос `tests/test_faults.py`,
//! `test_plates.py` и `test_cables.py` модуля.

use data::{faults, linesets, plates};

const FAULTS: &str = r#"{"type": "FeatureCollection", "features": [
 {"type": "Feature", "geometry": {"type": "LineString", "coordinates": [[-121.9, 37.8], [-121.8, 37.9]]},
  "properties": {"name": "Mount Diablo Thrust", "slip_type": "Reverse", "net_slip_rate": "(1.55,0.8,2.22)",
   "average_dip": "(38,,)", "dip_dir": "E", "catalog_name": "UCERF3"}},
 {"type": "Feature", "geometry": {"type": "MultiLineString", "coordinates": [[[30.0, 40.0], [31.0, 40.0]], [[32.0, 40.0], [33.0, 40.2]]]},
  "properties": {"fs_name": "North Anatolian", "slip_type": "Dextral", "strike_slip_rate": "(20.0, 15.0, 25.0)"}},
 {"type": "Feature", "geometry": {"type": "Point", "coordinates": [0.0, 0.0]}, "properties": {}},
 {"type": "Feature", "geometry": {"type": "LineString", "coordinates": [[10.0, 10.0]]}, "properties": {}}]}"#;

const CABLES: &str = r#"{"date": "2026-10-11", "cables": [
 {"kind": "telecom", "name": "A", "osm": "way/1", "points": [[50.0, -10.0], [40.0, -60.0]]},
 {"kind": "power", "name": "B", "voltage": "450000", "osm": "way/2", "points": [[55.0, 8.0], [56.0, 8.0]]},
 {"kind": "pipe", "points": [[0.0, 0.0], [1.0, 1.0]]},
 {"kind": "power", "points": [[0.0, 0.0]]}]}"#;

#[test]
fn fault_kinds() {
    let cases = [
        ("Normal", "normal"),
        ("Normal-Dextral", "normal"),
        ("Reverse-Strike-Slip", "reverse"),
        ("Subduction_Thrust", "reverse"),
        ("Blind Thrust", "reverse"),
        ("Dextral_Transform", "strike"),
        ("Sinistral", "strike"),
        ("Strike-Slip", "strike"),
        ("Spreading_Ridge", "ridge"),
        ("Anticline", "fold"),
        ("Syncline", "fold"),
        ("", "other"),
        ("Unknown", "other"),
    ];
    for (slip, kind) in cases {
        assert_eq!(faults::kind_of(slip), kind, "{slip}");
    }
}

#[test]
fn fault_first_value() {
    let v = |s: &str| faults::first_value(Some(&serde_json::Value::String(s.into())));
    assert_eq!(v("(1.55,0.8,2.22)"), Some(1.55));
    assert_eq!(v("(38,,)"), Some(38.0));
    assert_eq!(v("(3.0, 1.0, 5.0)"), Some(3.0));
    assert_eq!(v("(,1600000,)"), None);
    assert_eq!(faults::first_value(None), None);
    assert_eq!(faults::first_value(Some(&serde_json::json!(2))), Some(2.0));
}

#[test]
fn faults_parse_and_nearest() {
    let (found, lines) = faults::parse(FAULTS.as_bytes()).unwrap_or_default();
    assert_eq!(found.len(), 3);
    let first = &found[0];
    assert_eq!((first.kind, first.name.as_str(), first.rate, first.dip, first.dip_dir.as_str(), first.catalog.as_str()), ("reverse", "Mount Diablo Thrust", Some(1.55), Some(38.0), "E", "UCERF3"));
    assert_eq!(lines[0].points, [(37.8, -121.9), (37.9, -121.8)]);
    // Части MultiLineString - отдельные разломы, имя из fs_name, скорость -
    // сдвиговая, если общей нет.
    assert_eq!(found[1].name, "North Anatolian");
    assert_eq!(found[2].name, "North Anatolian");
    assert_eq!(found[1].rate, Some(20.0));
    assert_eq!(found[2].kind, "strike");
    let name = |lat: f64, lon: f64, m: f64| linesets::nearest(&lines, lat, lon, m).map(|i| found[i].name.clone());
    assert_eq!(name(40.01, 30.5, 2000.0).as_deref(), Some("North Anatolian"));
    assert_eq!(name(41.0, 30.5, 2000.0), None);
    assert_eq!(name(37.85, -121.85, 500.0).as_deref(), Some("Mount Diablo Thrust"));
}

#[test]
fn cables_parse_and_nearest() {
    let (cables, lines, date) = plates::parse_cables(CABLES.as_bytes()).unwrap_or_default();
    assert_eq!(cables.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["A", "B"]);
    assert_eq!(date, "2026-10-11");
    assert_eq!(lines[1].bbox, (55.0, 8.0, 56.0, 8.0));
    // Середина отрезка в тысячи километров - вершин рядом нет.
    assert_eq!(linesets::nearest(&lines, 45.6, -33.0, 60000.0), Some(0));
    assert_eq!(linesets::nearest(&lines, 30.0, -33.0, 60000.0), None);
    assert_eq!(linesets::nearest(&lines, 55.5, 8.01, 2000.0), Some(1));
    assert_eq!(plates::kilovolts(&cables[1].voltage), Some(450.0));
    assert_eq!(plates::kilovolts("320kV;150000"), Some(320.0));
    assert_eq!(plates::kilovolts("medium"), None);
}

#[test]
fn plates_from_module_file() {
    // Файл данных модуля, если он рядом.
    let Ok(bytes) = std::fs::read(r"C:\Dev\planetx\planetx\data\plates.json") else {
        eprintln!("данных модуля нет, проверка пропущена");
        return;
    };
    let (bounds, lines, names) = plates::parse_plates(&bytes).unwrap_or_default();
    assert_eq!(names.len(), 54);
    assert!(bounds.len() > 1500);
    assert!(names.iter().any(|p| p.name == "Pacific"));
    // Японский жёлоб у эпицентра Тохоку: граница рядом, схождение.
    let near = linesets::nearest(&lines, 38.3, 143.9, 80000.0);
    assert_eq!(near.and_then(|i| plates::group(&bounds[i].code)), Some("convergent"));
    // Середина Африки - до границ сотни километров.
    assert_eq!(linesets::nearest(&lines, 5.0, 20.0, 50000.0), None);
}

#[test]
fn draw_line_on_tile() {
    let line = linesets::Line::new(vec![(0.0, -170.0), (0.0, -10.0)], [255, 0, 0, 255], 2.0);
    // Экватор тайла 1/0/0 и 1/0/1 - у их общего края, линия на краю.
    let lines = [line];
    let up = linesets::draw((1, 0, 0), &[&lines]);
    assert!(up.is_some());
    // Тайл далеко от линии - пусто.
    assert!(linesets::draw((4, 3, 2), &[&lines]).is_none());
}

/// Залитые столбцы картинки тайла: есть ли в столбце непрозрачный пиксель.
fn filled_columns(rgba: &[u8]) -> Vec<bool> {
    let side = linesets::SIZE as usize;
    (0..side).map(|x| (0..side).any(|y| rgba.get((y * side + x) * 4 + 3).is_some_and(|a| *a > 0))).collect()
}

#[test]
fn polygon_across_the_date_line_is_cut_not_striped() {
    // Квадрат 60..64 с.ш. от 176 в.д. до 176 з.д. через меридиан 180 -
    // кольцо прыгает с +178 на -178, как у слоёв в полярной проекции
    // после пересчёта в градусы. Тайлы уровня 2 - восточный x=3
    // и западный x=0, ряд y=1.
    let ring = vec![(60.0, 176.0), (60.0, -176.0), (64.0, -176.0), (64.0, 176.0), (60.0, 176.0)];
    let lines = [linesets::Line::polygon(ring.clone(), Vec::new(), [255, 0, 0, 255], 2.0, [0, 0, 255, 255])];
    let east = filled_columns(&linesets::draw((2, 3, 1), &[&lines]).unwrap_or_default());
    let west = filled_columns(&linesets::draw((2, 0, 1), &[&lines]).unwrap_or_default());
    let middle = linesets::draw((2, 1, 1), &[&lines]);
    // Квадрат залит у правого края восточного тайла и у левого края
    // западного, середина тайлов и средний тайл пусты: полос нет.
    let side = linesets::SIZE as usize;
    assert!(east.len() == side && east[side - 3..].iter().all(|c| *c), "восток у шва не залит");
    assert!(east[..side - 20].iter().all(|c| !*c), "полоса в восточном тайле");
    assert!(west.len() == side && west[..3].iter().all(|c| *c), "запад у шва не залит");
    assert!(west[20..].iter().all(|c| !*c), "полоса в западном тайле");
    assert!(middle.is_none(), "полоса в среднем тайле");
    // Линия через шов тоже непрерывна у края обоих тайлов.
    let line = [linesets::Line::new(vec![(62.0, 176.0), (62.0, -176.0)], [255, 0, 0, 255], 2.0)];
    let east = filled_columns(&linesets::draw((2, 3, 1), &[&line]).unwrap_or_default());
    let west = filled_columns(&linesets::draw((2, 0, 1), &[&line]).unwrap_or_default());
    assert!(east.len() == side && east[side - 1] && west.len() == side && west[0]);
}

#[test]
fn hole_across_the_date_line_stays_a_hole() {
    // Внешнее кольцо 60..64 с.ш., 176 в.д. - 176 з.д., дыра за швом
    // у 178 з.д. Без учёта шва дыра выходила отдельным многоугольником.
    let outer = vec![(60.0, 176.0), (60.0, -176.0), (64.0, -176.0), (64.0, 176.0), (60.0, 176.0)];
    let hole = vec![(61.0, -179.0), (61.0, -177.0), (63.0, -177.0), (63.0, -179.0), (61.0, -179.0)];
    let polygons = data::layers::polygons(&[outer, hole]);
    assert_eq!(polygons.len(), 1);
    assert_eq!(polygons[0].1.len(), 1);
}

#[test]
fn polygon_with_hole_filled_on_tile() {
    // Квадрат на большую часть тайла 0/0/0 с дырой посередине, без
    // контура. Шаг долготы меньше 180°: больший разрывает линию.
    let outer = vec![(-60.0, -120.0), (-60.0, 0.0), (-60.0, 120.0), (60.0, 120.0), (60.0, 0.0), (60.0, -120.0)];
    let hole = vec![(-20.0, -40.0), (-20.0, 40.0), (20.0, 40.0), (20.0, -40.0)];
    let lines = [linesets::Line::polygon(outer, vec![hole], [0, 0, 0, 0], 0.0, [0, 0, 255, 255])];
    let rgba = linesets::draw((0, 0, 0), &[&lines]).unwrap_or_default();
    assert_eq!(rgba.len(), (linesets::SIZE * linesets::SIZE * 4) as usize);
    let alpha = |x: usize, y: usize| rgba[(y * linesets::SIZE as usize + x) * 4 + 3];
    // Между кольцом и дырой - залито, в дыре и вне квадрата - пусто.
    assert_eq!(alpha(50, 128), 255);
    assert_eq!(alpha(128, 128), 0);
    assert_eq!(alpha(2, 2), 0);
}

#[test]
fn wrangel_fill_reaches_inner_dateline_tiles() {
    let ring = vec![(70.0, 176.0), (70.0, -176.0), (72.6, -176.0), (72.6, 176.0)];
    let lines = [linesets::Line::polygon(ring, vec![], [0; 4], 0.0, [180, 0, 255, 255])];
    for x in [0, 255] {
        let rgba = linesets::draw((8, x, 55), &[&lines]).unwrap_or_default();
        assert_eq!(rgba.get((128 * 256 + 128) * 4 + 3), Some(&255));
    }
    assert!(linesets::draw((8, 128, 55), &[&lines]).is_none());
}

#[test]
fn projected_geojson_preserves_polar_edges_and_heights() -> Result<(), String> {
    let source = r#"{"type":"FeatureCollection","crs":{"type":"name","properties":{"name":"EPSG:3411"}},"features":[{"type":"Feature","properties":{"name":"polar"},"geometry":{"type":"Polygon","coordinates":[[[-1670000,1390000,5],[-1450000,1230000,7],[-1220000,1460000,9],[-1400000,1600000,11],[-1670000,1390000,5]]]}}]}"#;
    let layer = data::layers::read_geojson(source, "source")?.remove(0);
    let item = &layer.items[0];
    assert_eq!(item.values, ["polar"]);
    assert!(item.parts[0].len() > 4);
    assert_eq!(item.heights[0].len(), item.parts[0].len());
    assert!(item.parts[0].iter().all(|&(lat, lon)| (65.0..75.0).contains(&lat) && lon.abs() > 160.0));
    Ok(())
}

#[test]
fn split_glacier_components_touching_the_dateline_are_both_shells() {
    let west = vec![(68.46, 180.0), (68.35, 179.78), (68.26, 180.0)];
    let east = vec![(68.28, -179.9), (68.24, -180.0), (68.48, -180.0), (68.4, -179.47)];
    let result = data::layers::polygons(&[west, east]);
    assert_eq!(result.len(), 2);
    assert!(result.iter().all(|(_, holes)| holes.is_empty()));
}

#[test]
fn host_geojson_accepts_roundoff_but_rejects_out_of_range_longitude() -> Result<(), String> {
    for sign in [-1.0, 1.0] {
        let point = |lon: f64| format!(r#"{{"type":"Point","coordinates":[{lon},68]}}"#);
        let parsed = data::layers::read_geojson(&point(sign * 180.0000000001), "ice")?;
        assert_eq!(parsed[0].items[0].parts[0], [(68.0, sign * 180.0)]);
        assert!(data::layers::read_geojson(&point(sign * 180.1), "ice").is_err());
    }
    Ok(())
}

#[test]
fn host_geojson_requires_a_known_georeference() -> Result<(), String> {
    use serde_json::json;

    let point = json!({"type": "Point", "coordinates": [20, 30]});
    let mut named = point.clone();
    for name in ["ENGINEERING", "LOCAL:9", "EPSG:invalid"] {
        named["crs"] = json!({"type": "name", "properties": {"name": name}});
        assert!(data::layers::read_geojson_value(&named, "local").is_err(), "{name}");
    }
    named["crs"] = json!({"type": "link", "properties": {"href": "local.wkt"}});
    assert!(data::layers::read_geojson_value(&named, "linked").is_err());
    named["crs"] = serde_json::Value::Null;
    assert!(data::layers::read_geojson_value(&named, "unknown").is_err());
    for name in ["EPSG:4326", "urn:ogc:def:crs:OGC:1.3:CRS84", "urn:ogc:def:crs:EPSG::4326"] {
        named["crs"] = json!({"type":"name", "properties":{"name":name}});
        let layer = data::layers::read_geojson_value(&named, "earth")?.remove(0);
        assert_eq!(layer.items[0].parts[0], [(30.0, 20.0)]);
    }
    let layer = data::layers::read_geojson_value(&point, "default")?.remove(0);
    assert_eq!(layer.items[0].parts[0], [(30.0, 20.0)]);
    Ok(())
}
