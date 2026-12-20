// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Public observation services. Queries are bounded around the view centre.
use eframe::egui;
use serde_json::Value;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum Feed {
    Gbif,
    Flora,
    Birds,
    Mammals,
    Fish,
    Insects,
    Fungi,
    Gulls,
    FlowUs,
    StageUs,
    Tides,
    Cyclones,
    DustPm,
}

pub struct Source {
    pub id: &'static str,
    pub title: &'static str,
    pub tip: &'static str,
    pub credit: (&'static str, &'static str),
    pub url: &'static str,
    pub color: [u8; 3],
    pub step: f64,
    pub category: crate::layers::Category,
    kind: &'static str,
}

pub struct Point {
    pub lat: f64,
    pub lon: f64,
    pub title: String,
    pub fields: Vec<(String, String)>,
    pub time: Option<f64>,
    pub color: [u8; 3],
}
fn field(r: &Value, path: &str) -> String {
    match r.pointer(path) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}
pub fn cones(bytes: &[u8]) -> Result<Vec<data::linesets::Line>, String> {
    let doc: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in doc["features"].as_array().ok_or("invalid forecast area")? {
        let g = &r["geometry"];
        let polygons = match g["type"].as_str() {
            Some("Polygon") => std::slice::from_ref(&g["coordinates"]),
            Some("MultiPolygon") => g["coordinates"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default(),
            _ => continue,
        };
        for poly in polygons {
            let mut rings = Vec::new();
            for ring in poly.as_array().into_iter().flatten() {
                let coords: Vec<_> = ring
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| Some((p[1].as_f64()?, p[0].as_f64()?)))
                    .collect();
                if coords.len() >= 4 {
                    rings.push(coords)
                }
            }
            if !rings.is_empty() {
                out.push(data::linesets::Line::polygon(
                    rings.remove(0),
                    rings,
                    [236, 140, 51, 190],
                    1.0,
                    [246, 145, 49, 64],
                ));
            }
        }
    }
    Ok(out)
}

impl Feed {
    pub fn paths(self, points: &[Point], span: Option<(f64, f64)>) -> Vec<data::linesets::Line> {
        let mut groups = std::collections::BTreeMap::new();
        for p in points {
            if !data::quakes::in_window(p.time, span) {
                continue;
            }
            let get = |name: &str| {
                p.fields
                    .iter()
                    .find(|(k, _)| k == name)
                    .map_or("", |(_, v)| v.as_str())
            };
            let (id, t) = if self == Feed::Gulls {
                (get("animal").to_string(), p.time)
            } else {
                (
                    format!("{}/{}", get("basin"), p.title),
                    get("lead_h").parse::<f64>().ok(),
                )
            };
            if let Some(t) = t {
                groups.entry(id).or_insert_with(Vec::new).push((t, p));
            }
        }
        let mut out = Vec::new();
        for group in groups.values_mut() {
            group.sort_by(|a, b| a.0.total_cmp(&b.0));
            for pair in group.windows(2) {
                let (t, a) = pair[0];
                let (u, b) = pair[1];
                if u <= t || (a.lon - b.lon).abs() > 180. || (self == Feed::Gulls && u - t > 86400.)
                {
                    continue;
                }
                let [r, g, blue] = a.color;
                out.push(data::linesets::Line::new(
                    vec![(a.lat, a.lon), (b.lat, b.lon)],
                    [r, g, blue, 255],
                    2.,
                ));
            }
        }
        out
    }

    pub fn source(self) -> Source {
        let gbif = |id, title, url, color| Source {
            id,
            title,
            url,
            color,
            tip: "Up to 200 records near the map centre below 15 km. Select a point for the date, record and photo links. Zoom in to narrow the search.",
            credit: ("GBIF", "https://www.gbif.org/"),
            step: 0.025,
            category: crate::layers::Category::Life,
            kind: "gbif",
        };
        match self {
            Self::Gbif => gbif(
                "gbif",
                "GBIF · All observations",
                concat!(
                    "https://api.gbif.org/v1/occurrence/search?",
                    "hasCoordinate=true&hasGeospatialIssue=false&limit=200",
                    ""
                ),
                [51, 201, 97],
            ),
            Self::Flora => gbif(
                "flora",
                "GBIF · Plants",
                concat!(
                    "https://api.gbif.org/v1/occurrence/search?",
                    "hasCoordinate=true&hasGeospatialIssue=false&limit=200",
                    "&taxonKey=6"
                ),
                [67, 181, 79],
            ),
            Self::Birds => gbif(
                "birds",
                "GBIF · Birds",
                concat!(
                    "https://api.gbif.org/v1/occurrence/search?",
                    "hasCoordinate=true&hasGeospatialIssue=false&limit=200",
                    "&taxonKey=212"
                ),
                [255, 202, 63],
            ),
            Self::Mammals => gbif(
                "mammals",
                "GBIF · Mammals",
                concat!(
                    "https://api.gbif.org/v1/occurrence/search?",
                    "hasCoordinate=true&hasGeospatialIssue=false&limit=200",
                    "&taxonKey=359"
                ),
                [235, 141, 74],
            ),
            Self::Fish => gbif(
                "fish",
                "GBIF · Ray-finned fish",
                concat!(
                    "https://api.gbif.org/v1/occurrence/search?",
                    "hasCoordinate=true&hasGeospatialIssue=false&limit=200",
                    "&taxonKey=204"
                ),
                [65, 182, 232],
            ),
            Self::Insects => gbif(
                "insects",
                "GBIF · Insects",
                concat!(
                    "https://api.gbif.org/v1/occurrence/search?",
                    "hasCoordinate=true&hasGeospatialIssue=false&limit=200",
                    "&taxonKey=216"
                ),
                [208, 235, 51],
            ),
            Self::Fungi => gbif(
                "fungi",
                "GBIF · Fungi",
                concat!(
                    "https://api.gbif.org/v1/occurrence/search?",
                    "hasCoordinate=true&hasGeospatialIssue=false&limit=200",
                    "&taxonKey=5"
                ),
                [203, 121, 241],
            ),
            Self::Gulls => Source {
                id: "gulls",
                title: "Gull migration · GPS",
                tip: "GPS fixes for gull L907124, up to 200 observations from LBBG_ADULT. Use the timeline.",
                credit: (
                    "LBBG_ADULT · GBIF",
                    "https://www.gbif.org/dataset/df50c722-070a-4c6a-a260-3a186ce72fe1",
                ),
                url: "https://api.gbif.org/v1/occurrence/search?hasCoordinate=true&hasGeospatialIssue=false&limit=200&datasetKey=df50c722-070a-4c6a-a260-3a186ce72fe1&organismID=L907124",
                color: [248, 159, 36],
                step: 0.0,
                category: crate::layers::Category::Life,
                kind: "gbif",
            },
            Self::FlowUs => Source {
                id: "flow_us",
                title: "River discharge · US",
                tip: "Up to 200 latest USGS readings near the centre below 150 km. Check the station date and units.",
                credit: ("USGS", "https://waterdata.usgs.gov/"),
                url: "https://api.waterdata.usgs.gov/ogcapi/v1/collections/latest-continuous/items?f=json&limit=200&parameter_code=00060",
                color: [46, 170, 255],
                step: 1.0,
                category: crate::layers::Category::Water,
                kind: "flow_us",
            },
            Self::StageUs => Source {
                id: "stage_us",
                title: "River stage · US",
                tip: "Up to 200 latest USGS readings near the centre below 150 km. Check the station date and units.",
                credit: ("USGS", "https://waterdata.usgs.gov/"),
                url: "https://api.waterdata.usgs.gov/ogcapi/v1/collections/latest-continuous/items?f=json&limit=200&parameter_code=00065",
                color: [25, 212, 190],
                step: 1.0,
                category: crate::layers::Category::Water,
                kind: "flow_us",
            },
            Self::Tides => Source {
                id: "tides",
                title: "Tide stations · NOAA",
                tip: "Select a tidal station for NOAA water levels and tide predictions.",
                credit: ("NOAA CO-OPS", "https://tidesandcurrents.noaa.gov/"),
                url: "https://api.tidesandcurrents.noaa.gov/mdapi/prod/webapi/stations.json?type=waterlevels",
                color: [70, 180, 255],
                step: 0.0,
                category: crate::layers::Category::Water,
                kind: "tides",
            },
            Self::Cyclones => Source {
                id: "cyclones",
                title: "Tropical cyclones · forecast",
                tip: "Forecast positions and wind speed from active advisories. The layer is empty when there are no storms.",
                credit: (
                    "NHC / JTWC · Esri",
                    "https://www.arcgis.com/home/item.html?id=248e7b5827a34b248647afb012c58787",
                ),
                url: "https://services9.arcgis.com/RHVPKKiFTONKtxq3/arcgis/rest/services/Active_Hurricanes_v1/FeatureServer/0/query?where=1%3D1&outFields=*&outSR=4326&f=geojson",
                color: [255, 87, 48],
                step: 0.0,
                category: crate::layers::Category::Weather,
                kind: "cyclones",
            },
            Self::DustPm => Source {
                id: "dust_pm",
                title: "Air sensors · PM2.5 / PM10",
                tip: "Outdoor citizen sensors below 30 km. Concentrations in µg/m³.",
                credit: ("Sensor.Community", "https://sensor.community/"),
                url: "https://data.sensor.community/airrohr/v1/filter/box=",
                color: [237, 165, 46],
                step: 0.1,
                category: crate::layers::Category::Gases,
                kind: "dust_pm",
            },
        }
    }
    pub fn urls(self, lat: f64, lon: f64, distance: f64) -> Vec<String> {
        let s = self.source();
        if self == Feed::Cyclones {
            return vec![s.url.to_owned(), s.url.replace("/0/query", "/4/query")];
        }
        if s.step == 0.0 {
            return vec![s.url.to_owned()];
        }
        let max = match s.kind {
            "gbif" => 15000.,
            "dust_pm" => 30000.,
            _ => 150000.,
        };
        if distance > max {
            return vec![];
        }
        let h = if distance > s.step * 100000. {
            s.step
        } else {
            s.step / 4.
        };
        let x = (((lon + 180.).rem_euclid(360.) - 180.) / h).floor() * h + h / 2.;
        let y = (lat / h).floor() * h + h / 2.;
        let (south, north) = ((y - h).max(-90.), (y + h).min(90.));
        let (w, e) = (x - h, x + h);
        let mut boxes = vec![(w.max(-180.), e.min(180.))];
        if w < -180. {
            boxes.push((w + 360., 180.))
        }
        if e > 180. {
            boxes.push((-180., e - 360.))
        }
        boxes
            .into_iter()
            .map(|(a, b)| {
                let url = s.url;
                match s.kind {
                    "gbif" => format!(
                        "{url}&decimalLatitude={south:.6},{north:.6}&decimalLongitude={a:.6},{b:.6}"
                    ),
                    "dust_pm" => format!("{url}{south:.6},{a:.6},{north:.6},{b:.6}"),
                    _ => format!("{url}&bbox={a:.6},{south:.6},{b:.6},{north:.6}"),
                }
            })
            .collect()
    }
    pub fn parse(self, all: &[Vec<u8>]) -> Result<Vec<Point>, String> {
        let s = self.source();
        type Schema = (
            &'static str,
            &'static str,
            &'static str,
            &'static str,
            &'static [(&'static str, &'static str)],
        );
        let (root, y, x, name, cols): Schema = match s.kind {
            "gbif" => (
                "/results",
                "/decimalLatitude",
                "/decimalLongitude",
                "/scientificName",
                &[
                    ("gbif_id", "/key"),
                    ("species", "/species"),
                    ("date", "/eventDate"),
                    ("accuracy_m", "/coordinateUncertaintyInMeters"),
                    ("observer", "/recordedBy"),
                    ("license", "/license"),
                    ("dataset", "/datasetKey"),
                    ("animal", "/organismID"),
                    ("photo", "/media/0/identifier"),
                    ("photo_by", "/media/0/creator"),
                    ("photo_lic", "/media/0/license"),
                ],
            ),
            "flow_us" => (
                "/features",
                "/geometry/coordinates/1",
                "/geometry/coordinates/0",
                "/properties/monitoring_location_id",
                &[
                    ("date", "/properties/time"),
                    ("value", "/properties/value"),
                    ("units", "/properties/unit_of_measure"),
                    ("status", "/properties/approval_status"),
                    ("parameter", "/properties/parameter_code"),
                ],
            ),
            "cyclones" => (
                "/features",
                "/geometry/coordinates/1",
                "/geometry/coordinates/0",
                "/properties/STORMNAME",
                &[
                    ("issue", "/properties/ADVDATE"),
                    ("valid", "/properties/VALIDTIME"),
                    ("lead_h", "/properties/TAU"),
                    ("wind_kt", "/properties/MAXWIND"),
                    ("gust_kt", "/properties/GUST"),
                    ("basin", "/properties/BASIN"),
                    ("source", "/properties/STORMSRC"),
                ],
            ),
            "tides" => (
                "/stations",
                "/lat",
                "/lng",
                "/name",
                &[
                    ("station", "/id"),
                    ("tide_type", "/tideType"),
                    ("state", "/state"),
                ],
            ),
            "dust_pm" => (
                "",
                "/location/latitude",
                "/location/longitude",
                "/sensor/id",
                &[
                    ("date", "/timestamp"),
                    ("sensor", "/sensor/sensor_type/name"),
                    ("country", "/location/country"),
                ],
            ),

            _ => return Err("unknown feed".into()),
        };
        let mut points: Vec<Point> = Vec::new();
        let mut index = std::collections::BTreeMap::<String, usize>::new();
        for bytes in all {
            let doc: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
            let rows = doc
                .pointer(root)
                .and_then(Value::as_array)
                .ok_or("invalid feed")?;
            for r in rows {
                let (Ok(lat), Ok(lon)) = (field(r, y).parse::<f64>(), field(r, x).parse::<f64>())
                else {
                    continue;
                };
                if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
                    continue;
                }
                let title = field(r, name);
                let mut fields: Vec<_> = cols
                    .iter()
                    .map(|(k, path)| (k.to_string(), field(r, path)))
                    .collect();
                match s.kind {
                    "gbif" => {
                        if s.id == "gulls" && field(r, "/organismID") != "L907124" {
                            continue;
                        }
                        fields.retain(|(k, v)| k != "photo" || v.starts_with("https://"));
                        fields.push((
                            "record".into(),
                            format!("https://www.gbif.org/occurrence/{}", field(r, "/key")),
                        ));
                    }
                    "flow_us" => fields.push((
                        "graph".into(),
                        format!("https://waterdata.usgs.gov/monitoring-location/{title}/"),
                    )),
                    "tides" => {
                        if r["tidal"] != true {
                            continue;
                        }
                        let id = field(r, "/id");
                        fields.push((
                            "levels".into(),
                            format!("https://tidesandcurrents.noaa.gov/waterlevels.html?id={id}"),
                        ));
                        fields.push((
                            "forecast".into(),
                            format!(
                                "https://tidesandcurrents.noaa.gov/noaatidepredictions.html?id={id}"
                            ),
                        ));
                    }
                    "dust_pm" => {
                        if field(r, "/location/indoor") != "0" {
                            continue;
                        }
                        let mut found = false;
                        for v in r["sensordatavalues"].as_array().into_iter().flatten() {
                            let key = match v["value_type"].as_str() {
                                Some("P1") => "pm10",
                                Some("P2") => "pm25",
                                _ => continue,
                            };
                            let value = field(v, "/value");
                            if !value.is_empty() {
                                fields.push((key.into(), value));
                                found = true
                            }
                        }
                        if !found {
                            continue;
                        }
                    }
                    _ => {}
                }
                let time = fields
                    .iter()
                    .find(|(k, _)| k == "date")
                    .and_then(|(_, v)| scene::when::parse(v));
                let point = Point {
                    lat,
                    lon,
                    title,
                    fields,
                    time,
                    color: s.color,
                };
                if matches!(s.kind, "dust_pm" | "flow_us") {
                    if let Some(&i) = index.get(&point.title) {
                        if point.fields[0].1 > points[i].fields[0].1 {
                            points[i] = point
                        }
                        continue;
                    }
                    index.insert(point.title.clone(), points.len());
                }
                points.push(point);
            }
        }
        Ok(points)
    }
}

#[derive(Default)]
pub struct Filter {
    active: (String, u16),
    edit: Option<(String, u16)>,
    pub suffix: String,
}

impl Filter {
    pub fn open(&mut self) {
        self.edit = Some(self.active.clone());
    }
    pub fn show(&mut self, ctx: &egui::Context, lang: crate::i18n::Lang) {
        use crate::i18n::tr;
        let Some((name, year)) = &mut self.edit else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        egui::Window::new(tr(lang, "Species and year · GBIF"))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(tr(lang, "Scientific name"));
                ui.add(
                    egui::TextEdit::singleline(name)
                        .hint_text("Parus major")
                        .char_limit(120),
                );
                ui.horizontal(|ui| {
                    ui.label(tr(lang, "Observation year"));
                    ui.add(
                        egui::DragValue::new(year)
                            .range(0..=9999)
                            .custom_formatter(|v, _| {
                                if v == 0.0 {
                                    "—".to_string()
                                } else {
                                    format!("{v:.0}")
                                }
                            }),
                    );
                });
                ui.horizontal(|ui| {
                    if ui.button(tr(lang, "Reset")).clicked() {
                        name.clear();
                        *year = 0;
                    }
                    apply = ui.button(tr(lang, "Apply")).clicked();
                });
            });
        if apply {
            self.active = (name.trim().to_string(), *year);
            self.suffix.clear();
            if !self.active.0.is_empty() {
                use std::fmt::Write;
                self.suffix.push_str("&scientificName=");
                for b in self.active.0.bytes() {
                    if b.is_ascii_alphanumeric() {
                        self.suffix.push(char::from(b));
                    } else {
                        let _ = write!(self.suffix, "%{b:02X}");
                    }
                }
            }
            if *year > 0 {
                self.suffix.push_str(&format!("&year={year}"));
            }
        }
        if apply || !open {
            self.edit = None;
        }
    }
}

#[derive(Default)]
pub struct TideReadings {
    station: String,
    next: f64,
    pending: Vec<Box<dyn net::Request>>,
}

impl TideReadings {
    pub fn step(
        &mut self,
        points: &mut [Point],
        view: (f64, f64, f64),
        now: f64,
        request: &dyn Fn(u64) -> Box<dyn net::Request>,
    ) -> bool {
        let (lat, lon, height) = view;
        if height > 100000.0 {
            return false;
        }
        let distance = |p: &Point| {
            let dx = ((p.lon - lon + 180.).rem_euclid(360.) - 180.) * lat.to_radians().cos();
            dx.hypot(p.lat - lat)
        };
        let Some(p) = points
            .iter_mut()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        else {
            return false;
        };
        if distance(p) > 1.0 {
            return false;
        }
        let Some(id) = p
            .fields
            .iter()
            .find(|(k, _)| k == "station")
            .map(|(_, v)| v.clone())
        else {
            return false;
        };
        if id != self.station {
            self.pending.clear();
            self.station = id.clone();
            self.next = now + 0.6;
        }
        if now >= self.next {
            self.pending.clear();
            for params in [
                "product=water_level&date=latest",
                "product=predictions&date=today&interval=hilo",
            ] {
                let ask = request(1 << 18);
                ask.start(&format!("https://api.tidesandcurrents.noaa.gov/api/prod/datagetter?{params}&station={id}&datum=MLLW&time_zone=gmt&units=metric&format=json"));
                self.pending.push(ask);
            }
            self.next = now + 600.;
        }
        self.pending.retain(|ask| {
            let Some(answer) = ask.take() else {
                return true;
            };
            if let Ok(bytes) = answer
                && let Ok(doc) = serde_json::from_slice::<Value>(&bytes)
            {
                add_readings(p, &id, &doc);
            }
            false
        });
        !self.pending.is_empty() || self.next - now <= 0.61
    }
}
fn add_readings(p: &mut Point, id: &str, doc: &Value) {
    let mut set = |key: &str, v: String| {
        p.fields.retain(|(k, _)| k != key);
        p.fields.push((key.into(), v));
    };
    if field(doc, "/metadata/id") == id
        && let Some(row) = doc["data"].as_array().and_then(|a| a.last())
    {
        set("obs_utc", field(row, "/t"));
        set("m_mllw", field(row, "/v"));
    }
    if let Some(predictions) = doc["predictions"].as_array() {
        set(
            "hilo_utc_m",
            predictions
                .iter()
                .map(|r| {
                    format!(
                        "{} {} {}",
                        field(r, "/t"),
                        field(r, "/type"),
                        field(r, "/v")
                    )
                })
                .collect::<Vec<_>>()
                .join(" / "),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn observations_tide_and_track() -> Result<(), String> {
        let src = br#"{"stations":[{"tidal":true,"id":"8518750","lat":40.7,"lng":-74.0}]}"#;
        let mut points = Feed::Tides.parse(&[src.to_vec()])?;
        let p = &mut points[0];
        let doc = serde_json::json!({"metadata":{"id":"8518750"},"data":[{"t":"2026-12-20 15:30","v":"0.284"}]});
        add_readings(p, "8518750", &doc);
        assert!(p.fields.contains(&("m_mllw".into(), "0.284".into())));
        let src=br#"{"results":[
            {"organismID":"L907124","decimalLatitude":1,"decimalLongitude":2,"eventDate":"2025-01-11T13:04:07Z"},
            {"organismID":"L907124","decimalLatitude":1,"decimalLongitude":3,"eventDate":"2025-01-11T15:04:07Z"},
            {"organismID":"other","decimalLatitude":2,"decimalLongitude":4,"eventDate":"2025-01-11T17:04:07Z"}
        ]}"#;
        let fixes = Feed::Gulls.parse(&[src.to_vec()])?;
        assert_eq!(fixes.len(), 2);
        assert_eq!(Feed::Gulls.paths(&fixes, None).len(), 1);
        assert!(Feed::Gulls.paths(&fixes, Some((0., 1.))).is_empty());
        let area=br#"{"features":[{"geometry":{"type":"Polygon","coordinates":[[[10,1],[11,1],[10,2],[10,1]]]}}]}"#;
        assert_eq!(cones(area)?[0].points[0], (1., 10.));
        Ok(())
    }
    #[test]
    fn bounded_queries_and_licence() -> Result<(), String> {
        assert_eq!(Feed::Gbif.urls(0., 179.9999, 1000.).len(), 2);
        assert!(Feed::Gbif.urls(0., 0., 50000.).is_empty());
        let sample = br#"{"results":[{"key":42,"decimalLatitude":56.84,"decimalLongitude":60.6,"license":"CC0"},{"decimalLatitude":999,"decimalLongitude":0}]}"#;
        let points = Feed::Gbif.parse(&[sample.to_vec()])?;
        assert_eq!(points.len(), 1);
        assert!(points[0].fields.contains(&("license".into(), "CC0".into())));
        assert!(
            Feed::Cyclones
                .parse(&[br#"{"features":[]}"#.to_vec()])?
                .is_empty()
        );
        Ok(())
    }
}
