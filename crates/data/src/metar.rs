// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Последняя сводка METAR/SPECI каждой станции в выгрузке NOAA AWC.

use std::collections::BTreeMap;
use std::io::Read;

use crate::csv::{Table, number};

pub const URL: &str = "https://aviationweather.gov/data/cache/metars.cache.csv.gz";
pub const WEB_URL: &str =
    "https://raw.githubusercontent.com/Valery35/planetx-live/data/weather/metars.cache.csv.gz";
pub const CREDIT: (&str, &str) = (
    "METAR/SPECI: NOAA Aviation Weather Center",
    "https://aviationweather.gov/data/api/",
);
pub const COLOR: [u8; 3] = [40, 190, 225];
const LIMIT: usize = 8 << 20;

pub struct Station {
    pub id: String,
    pub lat: f64,
    pub lon: f64,
    pub utc: String,
    pub temp: Option<f64>,
    pub dew: Option<f64>,
    pub wind: Option<f64>,
    pub gust: Option<f64>,
    pub direction: String,
    pub pressure: Option<f64>,
    pub altimeter: Option<f64>,
    pub report: String,
}

pub fn parse(bytes: &[u8]) -> Result<Vec<Station>, String> {
    let mut inflated = Vec::new();
    let bytes = if bytes.starts_with(&[0x1f, 0x8b]) {
        flate2::read::GzDecoder::new(bytes)
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut inflated)
            .map_err(|e| e.to_string())?;
        inflated.as_slice()
    } else {
        bytes
    };
    if bytes.len() > LIMIT {
        return Err("METAR file too large".into());
    }
    let table = Table::parse(std::str::from_utf8(bytes).map_err(|e| e.to_string())?);
    let col = |key| {
        table
            .column(key)
            .ok_or_else(|| format!("Missing METAR column {key}"))
    };
    let (id, utc, lat, lon, raw) = (
        col("station_id")?,
        col("observation_time")?,
        col("latitude")?,
        col("longitude")?,
        col("raw_text")?,
    );
    struct Report<'a> {
        time: &'a str,
        corrected: bool,
        cells: &'a [String],
        lat: f64,
        lon: f64,
    }
    let corrected_col = table.column("corrected");
    let mut latest = BTreeMap::<&str, Report>::new();
    for row in &table.rows {
        let (Some(id), Some(time)) = (row.get(id), row.get(utc)) else {
            continue;
        };
        let (Some(lat), Some(lon)) = (number(row.get(lat)), number(row.get(lon))) else {
            continue;
        };
        if id.is_empty()
            || time.is_empty()
            || !(-90.0..=90.0).contains(&lat)
            || !(-180.0..=180.0).contains(&lon)
        {
            continue;
        }
        let corrected = corrected_col
            .and_then(|n| row.get(n))
            .is_some_and(|s| s.eq_ignore_ascii_case("true"));
        if latest
            .get(id.as_str())
            .is_none_or(|prev| (time.as_str(), corrected) > (prev.time, prev.corrected))
        {
            latest.insert(
                id,
                Report {
                    time,
                    corrected,
                    cells: row,
                    lat,
                    lon,
                },
            );
        }
    }
    if latest.is_empty() {
        return Err("Empty METAR station feed".into());
    }
    Ok(latest
        .into_iter()
        .map(|(id, report)| {
            let Report {
                time: utc,
                cells: row,
                lat,
                lon,
                ..
            } = report;
            let value = |key| number(table.column(key).and_then(|n| row.get(n)));
            let wind = |key| value(key).map(|v| v * 1852.0 / 3600.0);
            Station {
                id: id.into(),
                lat,
                lon,
                utc: utc.into(),
                temp: value("temp_c"),
                dew: value("dewpoint_c"),
                wind: wind("wind_speed_kt"),
                gust: wind("wind_gust_kt"),
                direction: table
                    .column("wind_dir_degrees")
                    .and_then(|n| row.get(n))
                    .cloned()
                    .unwrap_or_default(),
                pressure: value("sea_level_pressure_mb"),
                altimeter: value("altim_in_hg").map(|v| v * 33.8638867),
                report: row.get(raw).cloned().unwrap_or_default(),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_recent_valid_report_per_station() -> Result<(), String> {
        let data = b"station_id,observation_time,latitude,longitude,raw_text,corrected,wind_speed_kt\nABCD,2026-12-10T10:00:00Z,1,2,old,,\nABCD,2026-12-10T11:00:00Z,1,2,new,,\nABCD,2026-12-10T11:00:00Z,1,2,COR,TRUE,10\nNONE,2026-12-10T11:00:00Z,NaN,20,bad,,\n";
        let stations = parse(data)?;
        assert_eq!(stations.len(), 1);
        assert_eq!(stations[0].report, "COR");
        assert!(stations[0].wind.is_some_and(|s| (s - 5.1444).abs() < 0.001));
        assert_eq!(stations[0].temp, None);
        Ok(())
    }
}
