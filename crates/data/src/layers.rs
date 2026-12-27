// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Векторные слои из байтов файла, через terrio: GeoPackage, Shapefile,
//! GeoJSON, GPX, TopoJSON, GML, MapInfo, FlatGeobuf, DXF и DWG. Без
//! признака `import` (RustPlanetX) читается только GeoJSON в WGS84 -
//! своим разбором [`read_geojson`], так слои отдаёт RustGIS.
//!
//! Объект слоя - части геометрии в широте и долготе WGS84 (точка - одна
//! часть из одной точки, многоугольник - внешнее кольцо и дыры
//! отдельными частями) и значения полей текстом. Таблица без геометрии -
//! слой без частей у объектов.
//!
//! Шейпфайл и MapInfo - несколько файлов. Из памяти terrio читает их
//! архивом ZIP, [`bundle`] собирает архив из главного файла и соседних.
//! Слой без системы координат читается в градусах. Координаты вне
//! градусов у такого слоя - ошибка [`NO_CRS`]: чертёж DXF в метрах лёг
//! бы у нулевой точки.

use std::io::Write;

#[cfg(feature = "import")]
use terrio::crs::{SpatialRef, Transformer};
#[cfg(feature = "import")]
use terrio::{FieldValue, Geometry};

/// Расширения векторных файлов, которые открываются слоями.
pub const EXTENSIONS: [&str; 14] = ["gpkg", "shp", "geojson", "json", "geojsonl", "gpx", "topojson", "gml", "mif", "tab", "fgb", "dxf", "dwg", "zip"];

/// Расширения соседних файлов шейпфайла и MapInfo.
pub const SIDECARS: [&str; 9] = ["dbf", "shx", "prj", "cpg", "qpj", "mid", "dat", "map", "id"];

/// Главные файлы, которым нужны соседние.
pub const WITH_SIDECARS: [&str; 3] = ["shp", "mif", "tab"];

/// Инженерный чертёж без привязки к Земле.
pub const LOCAL_METRES: &str = "ENGINEERING: локальные метры. Привяжите чертёж к Земле в RustGIS перед показом на глобусе.";

/// Ошибка слоя без системы координат с координатами не в градусах.
pub const NO_CRS: &str = "The layer has no coordinate system, and its coordinates are not degrees";

/// Расширение имени файла строчными буквами, пустое - без расширения.
pub fn extension(name: &str) -> String {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    file.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// Имя файла без расширения.
pub fn stem(name: &str) -> &str {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    file.rsplit_once('.').map_or(file, |(s, _)| s)
}

/// Файл открывается векторным слоем.
pub fn is_vector(name: &str) -> bool {
    EXTENSIONS.contains(&extension(name).as_str())
}

/// Файл - соседний у шейпфайла или MapInfo.
pub fn is_sidecar(name: &str) -> bool {
    SIDECARS.contains(&extension(name).as_str())
}

/// Главному файлу нужны соседние.
pub fn needs_sidecars(name: &str) -> bool {
    WITH_SIDECARS.contains(&extension(name).as_str())
}

/// Соседние файлы главного name из списка files: то же имя без
/// расширения, без учёта регистра, расширение из [`SIDECARS`].
pub fn sidecars_of<'a>(name: &str, files: &'a [(String, Vec<u8>)]) -> Vec<&'a (String, Vec<u8>)> {
    let base = stem(name).to_lowercase();
    files.iter().filter(|(n, _)| is_sidecar(n) && stem(n).to_lowercase() == base).collect()
}

/// Архив ZIP из главного файла и соседних для чтения из памяти: байты
/// и имя архива. Расширения в архиве строчные, как их ищет terrio.
pub fn bundle(main: &[u8], name: &str, sidecars: &[&(String, Vec<u8>)]) -> Result<(Vec<u8>, String), String> {
    let base = stem(name);
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (ext, bytes) in std::iter::once((extension(name), main)).chain(sidecars.iter().map(|(n, b)| (extension(n), b.as_slice()))) {
        zip.start_file(format!("{base}.{ext}"), options).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())?;
    }
    let cursor = zip.finish().map_err(|e| e.to_string())?;
    Ok((cursor.into_inner(), format!("{base}.zip")))
}

/// Точка в градусах.
fn in_degrees(x: f64, y: f64) -> bool {
    (-180.0..=180.0).contains(&x) && (-90.0..=90.0).contains(&y)
}

/// Вид геометрии объекта.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    None,
    Point,
    Line,
    Polygon,
}

/// Объект слоя.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub shape: Shape,
    /// Части геометрии, точки (широта, долгота).
    pub parts: Vec<Vec<(f64, f64)>>,
    /// Отметки Z точек частей, у части без отметок пусто.
    pub heights: Vec<Vec<f64>>,
    /// Значения полей текстом в порядке полей слоя.
    pub values: Vec<String>,
}

/// Слой.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerData {
    pub name: String,
    pub epsg: Option<u32>,
    pub fields: Vec<String>,
    /// Поле числовое: все непустые значения - целые или дробные числа.
    pub numeric: Vec<bool>,
    pub items: Vec<Item>,
}

#[cfg(feature = "import")]
fn text(v: &FieldValue) -> String {
    match v {
        FieldValue::Integer(i) => i.to_string(),
        FieldValue::Float(f) => f.to_string(),
        FieldValue::Text(t) | FieldValue::Date(t) | FieldValue::DateTime(t) => t.clone(),
        FieldValue::Boolean(b) => b.to_string(),
        FieldValue::Blob(b) => format!("<{} байт>", b.len()),
        FieldValue::Null => String::new(),
    }
}

/// Точки частей в системе слоя с отметками Z.
type RawParts = Vec<Vec<(f64, f64, Option<f64>)>>;

/// Пересчёт в градусы с сохранением прямых сторон в исходной проекции.
/// У шва четыре угла полярного прямоугольника не описывают его границу.
/// Ограничиваем число дополнительных отсчётов у больших входных колец.
fn convert_parts(raw: RawParts, shape: Shape, projected: bool, xy: impl Fn(f64, f64) -> Option<(f64, f64)>) -> Option<RawParts> {
    let point = |(x, y, z)| xy(x, y).map(|(lon, lat)| (lon, lat, z));
    raw.into_iter().map(|ring| {
        let corners: Vec<_> = ring.iter().copied().map(point).collect::<Option<_>>()?;
        if !projected || shape != Shape::Polygon || !corners.windows(2).any(|p| (p[0].0 - p[1].0).abs() > 180.0) {
            return Some(corners);
        }
        let mut out = Vec::new();
        let limit = (8192 / ring.len()).clamp(1, 512);
        for i in 0..ring.len() {
            let j = (i + 1) % ring.len();
            let (lon, lat, _) = corners[i];
            let (next_lon, next_lat, _) = corners[j];
            let dx = ((next_lon - lon + 180.0).rem_euclid(360.0) - 180.0) * ((lat + next_lat) / 2.0).to_radians().cos();
            let steps = ((dx.hypot(next_lat - lat) / 0.02).ceil() as usize).clamp(1, limit);
            out.push(corners[i]);
            let (a, b) = (ring[i], ring[j]);
            for k in 1..steps {
                let t = k as f64 / steps as f64;
                let z = a.2.zip(b.2).map(|(za, zb)| za + t * (zb - za));
                out.push(point((a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1), z))?);
            }
        }
        Some(out)
    }).collect()
}

/// Части и вид геометрии в системе слоя.
#[cfg(feature = "import")]
fn parts(g: &Geometry, out: &mut RawParts) -> Shape {
    macro_rules! line {
        ($c:expr) => {
            $c.iter().map(|p| (p.x, p.y, p.z)).collect::<Vec<_>>()
        };
    }
    match g {
        Geometry::Point(p) => {
            out.push(vec![(p.x, p.y, p.z)]);
            Shape::Point
        }
        Geometry::MultiPoint(ps) => {
            out.extend(ps.iter().map(|p| vec![(p.x, p.y, p.z)]));
            Shape::Point
        }
        Geometry::LineString(c) => {
            out.push(line!(c));
            Shape::Line
        }
        Geometry::MultiLineString(ls) => {
            out.extend(ls.iter().map(|c| line!(c)));
            Shape::Line
        }
        Geometry::Polygon { exterior, interiors } => {
            out.push(line!(exterior.0));
            out.extend(interiors.iter().map(|r| line!(r.0)));
            Shape::Polygon
        }
        Geometry::MultiPolygon(ps) => {
            for (exterior, interiors) in ps {
                out.push(line!(exterior.0));
                out.extend(interiors.iter().map(|r| line!(r.0)));
            }
            Shape::Polygon
        }
        // На глобусе дуги рисуются отрезками. Разбиваем их в исходной системе
        // координат, до пересчёта вершин в широту и долготу.
        Geometry::CircularString(_) | Geometry::CompoundCurve(_) | Geometry::CurvePolygon { .. }
        | Geometry::MultiCurve(_) | Geometry::MultiSurface(_) => parts(&g.to_linear(), out),
        Geometry::GeometryCollection(gs) => gs.iter().map(|g| parts(g, out)).last().unwrap_or(Shape::None),
    }
}

#[cfg(all(test, feature = "import"))]
#[test]
fn curved_parts_keep_arc_and_hole() -> Result<(), String> {
    let mut out = RawParts::new();
    let arc = Geometry::from_wkt("CIRCULARSTRING (0 0,1 1,2 0)").map_err(|e| e.to_string())?;
    assert_eq!(parts(&arc, &mut out), Shape::Line);
    assert_eq!(out.len(), 1);
    assert!(out[0].len() > 3 && out[0].iter().any(|p| p.1 > 0.99));
    out.clear();
    let ring = Geometry::from_wkt("CURVEPOLYGON (CIRCULARSTRING (0 0,2 2,4 0,2 -2,0 0),(1 0,2 1,3 0,1 0))")
        .map_err(|e| e.to_string())?;
    assert_eq!(parts(&ring, &mut out), Shape::Polygon);
    assert_eq!(out.len(), 2);
    // В Ring начало кольца не дублируется в конце.
    assert!(out[0].len() > 5 && out[0].iter().all(|p| ((p.0 - 2.0).hypot(p.1) - 2.0).abs() < 1e-8));
    assert_eq!(out[1], [(1.0, 0.0, None), (2.0, 1.0, None), (3.0, 0.0, None)]);
    Ok(())
}

/// Кольцо или линия: точки (широта, долгота).
pub type Ring = Vec<(f64, f64)>;
/// Многоугольник: внешнее кольцо и дыры.
pub type Polygon = (Ring, Vec<Ring>);

/// Многоугольники объекта из его частей: внешнее кольцо и дыры. Кольцо
/// внутри нечётного количества других - дыра того из объемлющих, что
/// вложен глубже всех.
pub fn polygons(parts: &[Ring]) -> Vec<Polygon> {
    polygon_indices(parts).into_iter().map(|(outer, holes)| {
        (parts[outer].clone(), holes.into_iter().map(|i| parts[i].clone()).collect())
    }).collect()
}

// Номера исходных частей связывают каждое кольцо с его собственными Z.
fn polygon_indices(parts: &[Ring]) -> Vec<(usize, Vec<usize>)> {
    let ids: Vec<_> = (0..parts.len()).filter(|&i| parts[i].len() > 2).collect();
    let rings: Vec<_> = ids.iter().map(|&i| &parts[i]).collect();
    // Кольцо j - без скачка через шов 180° у долготы точки: кольца
    // у Чукотки в полярной проекции после пересчёта в градусы
    // прыгают с +179 на -179.
    let continuous: Vec<_> = rings.iter().map(|r| crate::linesets::unwrap(r, r[0].1)).collect();
    let bounds: Vec<_> = continuous.iter().map(|r| {
        r.iter().fold((f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY),
            |(s, n, w, e), &(lat, lon)| (s.min(lat), n.max(lat), w.min(lon), e.max(lon)))
    }).collect();
    let within = |i: usize, j: usize| {
        let (s, n, w, e) = bounds[i];
        let (south, north, west, east) = bounds[j];
        let shift = (((west + east) - (w + e)) / 720.0).round() * 360.0;
        if i == j || s < south || n > north || w + shift < west || e + shift > east {
            return false;
        }
        let (lat, lon) = continuous[i][0];
        crate::site::inside(&[(lat, lon + shift)], &continuous[j])[0]
    };
    let depth: Vec<usize> = (0..rings.len()).map(|i| (0..rings.len()).filter(|&j| within(i, j)).count()).collect();
    let mut out: Vec<(usize, Vec<usize>)> = (0..rings.len()).filter(|&i| depth[i].is_multiple_of(2)).map(|i| (i, Vec::new())).collect();
    for i in (0..rings.len()).filter(|&i| !depth[i].is_multiple_of(2)) {
        let owner = out.iter_mut().filter(|(o, _)| within(i, *o)).max_by_key(|(o, _)| depth[*o]);
        if let Some((_, holes)) = owner {
            holes.push(ids[i]);
        }
    }
    out.into_iter().map(|(outer, holes)| (ids[outer], holes)).collect()
}

/// Точки части в GeoJSON: [долгота, широта] или с отметкой Z, если
/// у части есть отметки всех точек. closed - кольцо замыкается.
fn coords(part: &[(f64, f64)], heights: Option<&Vec<f64>>, closed: bool) -> serde_json::Value {
    let z = heights.filter(|h| h.len() == part.len());
    let mut out: Vec<serde_json::Value> = part
        .iter()
        .enumerate()
        .map(|(n, (lat, lon))| match z.and_then(|h| h.get(n)) {
            Some(h) => serde_json::json!([lon, lat, h]),
            None => serde_json::json!([lon, lat]),
        })
        .collect();
    if closed && part.len() > 2 && part.first() != part.last()
        && let Some(first) = out.first().cloned()
    {
        out.push(first);
    }
    serde_json::Value::Array(out)
}

/// Геометрия объекта в GeoJSON, None - объект без геометрии.
fn geometry(item: &Item) -> Option<serde_json::Value> {
    let height = |n: usize| item.heights.get(n);
    let (kind, coordinates) = match item.shape {
        Shape::None => return None,
        Shape::Point => {
            let points: Vec<serde_json::Value> = item.parts.iter().enumerate().filter(|(_, p)| !p.is_empty()).map(|(n, p)| coords(&p[..1], height(n), false)).collect();
            match points.as_slice() {
                [] => return None,
                [one] => ("Point", one.get(0).cloned().unwrap_or_default()),
                _ => ("MultiPoint", serde_json::json!(points.iter().filter_map(|p| p.get(0).cloned()).collect::<Vec<_>>())),
            }
        }
        Shape::Line => {
            let lines: Vec<serde_json::Value> = item.parts.iter().enumerate().filter(|(_, p)| p.len() > 1).map(|(n, p)| coords(p, height(n), false)).collect();
            match lines.as_slice() {
                [] => return None,
                [one] => ("LineString", one.clone()),
                _ => ("MultiLineString", serde_json::Value::Array(lines)),
            }
        }
        Shape::Polygon => {
            let shapes: Vec<_> = polygon_indices(&item.parts)
                .into_iter()
                .map(|(outer, holes)| serde_json::Value::Array(
                    std::iter::once(outer).chain(holes)
                        .map(|i| coords(&item.parts[i], height(i), true)).collect()
                ))
                .collect();
            match shapes.as_slice() {
                [] => return None,
                [one] => ("Polygon", one.clone()),
                _ => ("MultiPolygon", serde_json::Value::Array(shapes)),
            }
        }
    };
    Some(serde_json::json!({ "type": kind, "coordinates": coordinates }))
}

/// Значение поля в GeoJSON: число у числового поля, пустое - null.
fn value(text: &str, numeric: bool) -> serde_json::Value {
    let t = text.trim();
    if t.is_empty() {
        return serde_json::Value::Null;
    }
    if numeric {
        if let Ok(i) = t.parse::<i64>() {
            return serde_json::json!(i);
        }
        if let Some(n) = t.parse::<f64>().ok().and_then(serde_json::Number::from_f64) {
            return serde_json::Value::Number(n);
        }
    }
    serde_json::Value::String(text.to_string())
}

/// Слой текстом GeoJSON в WGS84. Чтение [`read`] этого текста даёт те же
/// объекты, поля и признаки числовых полей. Объект без геометрии пишется
/// с геометрией null.
pub fn to_geojson(layer: &LayerData) -> String {
    let features: Vec<serde_json::Value> = layer
        .items
        .iter()
        .map(|item| {
            let properties: serde_json::Map<String, serde_json::Value> = layer
                .fields
                .iter()
                .enumerate()
                .map(|(n, f)| (f.clone(), value(item.values.get(n).map_or("", String::as_str), layer.numeric.get(n).copied().unwrap_or(false))))
                .collect();
            serde_json::json!({ "type": "Feature", "geometry": geometry(item), "properties": properties })
        })
        .collect();
    serde_json::json!({ "type": "FeatureCollection", "name": layer.name, "features": features }).to_string()
}

/// Метки разных типов в одном GeoPackage. Все координаты в WGS84.
#[cfg(feature = "import")]
pub fn to_gpkg(layers: &[LayerData]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for layer in layers.iter().filter(|l| !l.items.is_empty()) {
        let dataset = terrio::memory::open_vector_bytes(
            to_geojson(layer).into_bytes(), "marks.geojson", &Default::default()
        ).map_err(|e|e.to_string())?;
        for mut part in dataset.layers {
            part.name = layer.name.clone();
            out.push(part);
        }
    }
    terrio::memory::write_vector_bytes(&out, "marks.gpkg", &Default::default())
        .map_err(|e|e.to_string())
}

/// Слои из байтов файла без terrio: только GeoJSON.
#[cfg(not(feature = "import"))]
pub fn read(bytes: Vec<u8>, name: &str) -> Result<Vec<LayerData>, String> {
    match extension(name).as_str() {
        "geojson" | "json" => read_geojson(&String::from_utf8_lossy(&bytes), stem(name)),
        _ => Err(format!("формат файла {name} читается через RustGIS")),
    }
}

/// Значение свойства GeoJSON текстом, как его отдаёт terrio: число -
/// своей записью Rust, null - пусто, массив и объект - текстом JSON.
fn json_text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Null => String::new(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => match n.as_i64() {
            Some(i) => i.to_string(),
            None => n.as_f64().map(|f| f.to_string()).unwrap_or_else(|| n.to_string()),
        },
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Наибольшая глубина вложения геометрий GeoJSON - защита стека.
const MAX_GEOMETRY_DEPTH: usize = 16;

/// Точка GeoJSON: [долгота, широта] или с отметкой Z.
fn json_point(v: &serde_json::Value) -> Option<(f64, f64, Option<f64>)> {
    let a = v.as_array()?;
    let (x, y) = (a.first()?.as_f64()?, a.get(1)?.as_f64()?);
    (x.is_finite() && y.is_finite()).then_some((x, y, a.get(2).and_then(serde_json::Value::as_f64).filter(|z| z.is_finite())))
}

/// Линия или кольцо GeoJSON. Кольцо - без замыкающей точки, как его
/// отдаёт terrio.
fn json_line(v: &serde_json::Value, ring: bool) -> Option<Vec<(f64, f64, Option<f64>)>> {
    let mut out: Vec<_> = v.as_array()?.iter().map(json_point).collect::<Option<_>>()?;
    if ring && out.len() > 1 && out.first().map(|p| (p.0, p.1)) == out.last().map(|p| (p.0, p.1)) {
        out.pop();
    }
    Some(out)
}

/// Части и вид геометрии GeoJSON. None - геометрия испорчена.
fn json_parts(g: &serde_json::Value, out: &mut RawParts, depth: usize) -> Option<Shape> {
    if depth > MAX_GEOMETRY_DEPTH {
        return None;
    }
    let c = &g["coordinates"];
    let polygon = |p: &serde_json::Value, out: &mut RawParts| -> Option<()> {
        for ring in p.as_array()? {
            out.push(json_line(ring, true)?);
        }
        Some(())
    };
    match g["type"].as_str()? {
        "Point" => {
            out.push(vec![json_point(c)?]);
            Some(Shape::Point)
        }
        "MultiPoint" => {
            for p in c.as_array()? {
                out.push(vec![json_point(p)?]);
            }
            Some(Shape::Point)
        }
        "LineString" => {
            out.push(json_line(c, false)?);
            Some(Shape::Line)
        }
        "MultiLineString" => {
            for l in c.as_array()? {
                out.push(json_line(l, false)?);
            }
            Some(Shape::Line)
        }
        "Polygon" => {
            polygon(c, out)?;
            Some(Shape::Polygon)
        }
        "MultiPolygon" => {
            for p in c.as_array()? {
                polygon(p, out)?;
            }
            Some(Shape::Polygon)
        }
        "GeometryCollection" => {
            let mut shape = Shape::None;
            for g in g["geometries"].as_array()? {
                shape = json_parts(g, out, depth + 1)?;
            }
            Some(shape)
        }
        _ => None,
    }
}

/// Слой из текста GeoJSON в WGS84: коллекция объектов, один объект или
/// одна геометрия. name - имя слоя, если у коллекции нет своего. Объект
/// с испорченной геометрией пропускается.
pub fn read_geojson(text: &str, name: &str) -> Result<Vec<LayerData>, String> {
    let root: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("GeoJSON: {e}"))?;
    read_geojson_value(&root, name)
}

/// Decode a host response without serializing and parsing its coordinates again.
pub fn read_geojson_value(root: &serde_json::Value, name: &str) -> Result<Vec<LayerData>, String> {
    let epsg = match root.get("crs").filter(|c| !c.is_null()) {
        None => 4326,
        Some(crs) => {
            let name = crs.pointer("/properties/name").and_then(|v| v.as_str())
                .or_else(|| crs.as_str()).ok_or(NO_CRS)?.to_ascii_uppercase();
            match name.as_str() {
                "ENGINEERING" => return Err(LOCAL_METRES.into()),
                "CRS84" | "OGC:CRS84" | "URN:OGC:DEF:CRS:OGC:1.3:CRS84" => 4326,
                _ => name.strip_prefix("EPSG:").or_else(|| name.strip_prefix("URN:OGC:DEF:CRS:EPSG::"))
                    .and_then(|s| s.parse::<u32>().ok()).filter(|&id| id > 0)
                    .ok_or("Unsupported coordinate system. Reproject the layer to EPSG:4326.")?,
            }
        }
    };
    let source = terrio_crs::SpatialRef::from_epsg(epsg).map_err(|e| e.to_string())?;
    let transform = if epsg == 4326 { None } else {
        Some(terrio_crs::Transformer::new(&source, &terrio_crs::SpatialRef::from_epsg(4326).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?)
    };
    let features: Vec<&serde_json::Value> = match root["type"].as_str() {
        Some("FeatureCollection") => root["features"].as_array().ok_or("GeoJSON: нет объектов")?.iter().collect(),
        Some("Feature") => vec![root],
        Some(_) => Vec::new(),
        None => return Err("GeoJSON: нет типа".into()),
    };
    let lone = features.is_empty() && root["type"].as_str() != Some("FeatureCollection");
    // Поля - в порядке первого появления.
    let mut fields: Vec<String> = Vec::new();
    for f in &features {
        if let Some(props) = f["properties"].as_object() {
            for key in props.keys() {
                if !fields.contains(key) {
                    fields.push(key.clone());
                }
            }
        }
    }
    let (mut numeric, mut filled) = (vec![true; fields.len()], vec![false; fields.len()]);
    let mut items = Vec::with_capacity(features.len());
    let geometries: Vec<(&serde_json::Value, Option<&serde_json::Map<String, serde_json::Value>>)> =
        if lone { vec![(root, None)] } else { features.iter().map(|f| (&f["geometry"], f["properties"].as_object())).collect() };
    for (geometry, props) in geometries {
        let mut raw = Vec::new();
        let shape = if geometry.is_null() {
            Shape::None
        } else {
            match json_parts(geometry, &mut raw, 0) {
                Some(s) => s,
                None => continue,
            }
        };
        let values: Vec<String> = fields
            .iter()
            .enumerate()
            .map(|(n, key)| {
                let v = props.and_then(|p| p.get(key)).unwrap_or(&serde_json::Value::Null);
                match v {
                    serde_json::Value::Null => {}
                    serde_json::Value::Number(_) => filled[n] = true,
                    _ => {
                        filled[n] = true;
                        numeric[n] = false;
                    }
                }
                json_text(v)
            })
            .collect();
        let mut raw = if let Some(t) = &transform {
            convert_parts(raw, shape, !source.is_geographic(), |x, y| t.transform(x, y).ok()).ok_or("GeoJSON: ошибка пересчёта координат")?
        } else { raw };
        // A GeoPackage split at 180 degrees can round the shared edge slightly past it.
        for (lon, _, _) in raw.iter_mut().flatten() {
            if (lon.abs() - 180.0).abs() <= 1e-9 {
                *lon = 180.0_f64.copysign(*lon);
            }
        }
        for part in &raw {
            if part.iter().any(|p| p.2.is_some()) && part.iter().any(|p| p.2.is_none()) {
                return Err("Incomplete vertex heights in GeoJSON".into());
            }
        }
        let heights = raw.iter().map(|part| part.iter().map(|p| p.2).collect::<Option<Vec<f64>>>().unwrap_or_default()).collect();
        let parts: Vec<Vec<(f64, f64)>> = raw.into_iter().map(|part| part.into_iter().map(|(x, y, _)| (y, x)).collect()).collect();
        if parts.iter().flatten().any(|(lat, lon)| !in_degrees(*lon, *lat)) {
            return Err(NO_CRS.to_string());
        }
        items.push(Item { shape, parts, heights, values });
    }
    let numeric = numeric.iter().zip(&filled).map(|(n, f)| *n && *f).collect();
    let layer_name = root["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(name).to_string();
    Ok(vec![LayerData { name: layer_name, epsg: Some(epsg), fields, numeric, items }])
}

/// Слои из байтов файла. Точки пересчитываются в WGS84, объект, чья
/// точка не пересчиталась, пропускается. Слой без системы координат
/// с точкой вне градусов - ошибка [`NO_CRS`].
#[cfg(feature = "import")]
pub fn read(bytes: Vec<u8>, name: &str) -> Result<Vec<LayerData>, String> {
    let ds = terrio::memory::open_vector_bytes(bytes, name, &Default::default()).map_err(|e| e.to_string())?;
    let wgs = SpatialRef::from_epsg(4326).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for layer in &ds.layers {
        let crs = SpatialRef::from_layer(layer);
        let epsg = crs.authority().filter(|(a, _)| a.eq_ignore_ascii_case("EPSG")).map(|(_, c)| c);
        let to_wgs = if crs.is_unknown() { None } else { Transformer::new(&crs, &wgs).ok() };
        let count = layer.schema.fields().len();
        let mut numeric = vec![true; count];
        let mut filled = vec![false; count];
        let mut items = Vec::with_capacity(layer.features.len());
        for f in &layer.features {
            let mut raw = Vec::new();
            for (n, v) in f.attributes.iter().enumerate().take(count) {
                match v {
                    FieldValue::Null => {}
                    FieldValue::Integer(_) | FieldValue::Float(_) => filled[n] = true,
                    _ => {
                        filled[n] = true;
                        numeric[n] = false;
                    }
                }
            }
            let shape = f.geometry.as_ref().map_or(Shape::None, |g| parts(g, &mut raw));
            let raw = if let Some(t) = &to_wgs {
                let Some(converted) = convert_parts(raw, shape, !crs.is_geographic(), |x, y| t.transform(x, y).ok()) else { continue };
                converted
            } else { raw };
            let heights = raw.iter().map(|part| part.iter().map(|p| p.2).collect::<Option<Vec<f64>>>().unwrap_or_default()).collect();
            let parts: Vec<Ring> = raw.into_iter().map(|part| part.into_iter().map(|(x, y, _)| (y, x)).collect()).collect();
            if to_wgs.is_none() && parts.iter().flatten().any(|(lat, lon)| !in_degrees(*lon, *lat)) {
                return Err(NO_CRS.to_string());
            }
            items.push(Item { shape, parts, heights, values: f.attributes.iter().map(text).collect() });
        }
        let numeric = numeric.iter().zip(&filled).map(|(n, f)| *n && *f).collect();
        out.push(LayerData { name: layer.name.clone(), epsg, fields: layer.schema.fields().iter().map(|d| d.name.clone()).collect(), numeric, items });
    }
    Ok(out)
}

#[cfg(all(test,feature="import"))]
#[test]
fn editor_package() -> Result<(), String> {
    let mut layer = LayerData {
        name: "polygons".into(), epsg: Some(4326),
        fields: vec!["px_model".into(), "px_height".into()],
        numeric: vec![false, true],
        items: vec![Item {
            shape: Shape::Polygon,
            parts: vec![vec![(58.,56.),(58.,56.1),(58.1,56.1),(58.1,56.)],
                        vec![(58.01,56.01),(58.02,56.01),(58.02,56.02)]],
            heights: Vec::new(), values: vec!["flat|3|90|3".into(),"9".into()]
        }]
    };
    let poly = layer.clone();
    layer.name = "points".into();
    layer.items[0].shape=Shape::Point;
    layer.items[0].parts=vec![vec![(58.,56.)]];
    let bytes = to_gpkg(&[poly, layer])?;
    let result=read(bytes, "marks.gpkg")?;
    assert_eq!(result.len(),2);
    let restored=result.iter().find(|l|l.name=="polygons").ok_or("no polygon layer")?;
    assert_eq!(restored.items[0].parts.len(),2);
    assert!(restored.items[0].values.iter().any(|v|v=="flat|3|90|3"));
    Ok(())
}

#[cfg(test)]
mod rustgis_013 {
    use super::*;
    use serde_json::json;

    #[test]
    fn engineering_is_not_wgs84() {
        let mut pt = json!({"type":"Point","coordinates":[20,30]});
        assert!(read_geojson_value(&pt, "degrees").is_ok());
        pt["crs"] = json!({"type":"name","properties":{"name":"ENGINEERING"}});
        assert_eq!(read_geojson_value(&pt, "local").err().as_deref(), Some(LOCAL_METRES));
        pt["crs"]["properties"]["name"] = json!("unregistered");
        assert!(read_geojson_value(&pt, "unknown").is_err());
    }

    #[test]
    fn wrangel_z_and_hole() -> Result<(), String> {
        let outer = json!([[176,70,0],[-176,70,105],[-176,73,109],[176,73,100],[176,70,0]]);
        let hole = json!([[179,71,3],[179,72,4],[-179,72,5],[-179,71,6],[179,71,3]]);
        let mut part = read_geojson_value(&json!({"type":"Polygon","coordinates":[outer,hole]}), "island")?;
        let layer = &mut part[0];
        let item = &mut layer.items[0];
        item.parts.swap(0,1);
        item.heights.swap(0,1);
        let back = read_geojson(&to_geojson(layer), "copy")?;
        let item = &back[0].items[0];
        assert_eq!(item.heights, [vec![0.,105.,109.,100.],vec![3.,4.,5.,6.]]);
        assert_eq!(item.parts[0][1], (70.,-176.));
        assert_eq!(polygons(&item.parts)[0].1.len(), 1);
        Ok(())
    }
}
