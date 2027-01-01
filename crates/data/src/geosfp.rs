// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2027 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! NASA GMAO GEOS-FP. Время GrADS и глобальные срезы DAP2.
use crate::{gibs::Day, weather::Grid};

const ROOT: &str = "https://opendap.nccs.nasa.gov/dods/GEOS-5/fp/0.25_deg";
const AER: &str = "tavg3_2d_aer_Nx";
const ROWS: usize = 721;
const COLS: usize = 1152;

pub fn index() -> String {
    format!("{ROOT}/fcast/{AER}/")
}

pub fn dataset(key: &str, issue: Option<&str>) -> String {
    let set = match key {
        "tqv" if issue.is_some() => "tavg1_2d_slv_Nx",
        "tqv" => "inst3_2d_asm_Nx",
        "prectot" => "tavg3_2d_smp_Nx",
        _ => AER,
    };
    match issue {
        None => format!("{ROOT}/assim/{set}"),
        Some(run) => format!("{ROOT}/fcast/{set}/{set}.{run}"),
    }
}

fn issued(run: &str) -> Option<i64> {
    if run.len() != 11 || !run.get(..8)?.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let day = Day::parse(&format!(
        "{}-{}-{}",
        run.get(..4)?,
        run.get(4..6)?,
        run.get(6..8)?
    ))?;
    Some(
        day.seconds() as i64
            + match run.get(8..)? {
                "_00" => 0,
                "_12" => 43200,
                _ => return None,
            },
    )
}

pub fn runs(text: &str) -> Vec<String> {
    let mut list: Vec<_> = text
        .split("tavg3_2d_aer_Nx.")
        .skip(1)
        .filter_map(|s| s.split_once(".das").map(|p| p.0))
        .filter(|s| issued(s).is_some())
        .map(str::to_owned)
        .collect();
    list.sort_unstable_by(|a, b| b.cmp(a));
    list.dedup();
    list
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub index: i64,
    pub utc: i64,
}
impl Frame {
    pub fn label(self) -> String {
        format!(
            "{} {:02}:{:02} UTC",
            Day::from_seconds(self.utc as f64).text(),
            self.utc / 3600 % 24,
            self.utc / 60 % 60
        )
    }
}
fn start(s: &str) -> Option<i64> {
    let (clock, date) = s.split_once('z')?;
    let (h, m) = clock.split_once(':').unwrap_or((clock, "0"));
    let hour: i64 = h.parse().ok()?;
    let minute: i64 = m.parse().ok()?;
    if !(0..24).contains(&hour) || !(0..60).contains(&minute) {
        return None;
    }
    let pos = date.find(|c: char| c.is_ascii_alphabetic())?;
    let d: u32 = date.get(..pos)?.parse().ok()?;
    let month = "jan feb mar apr may jun jul aug sep oct nov dec"
        .split_whitespace()
        .position(|v| Some(v) == date.get(pos..pos + 3))?
        + 1;
    let year = date.get(pos + 3..)?;
    if year.len() != 4 || d > 31 {
        return None;
    }
    let day = Day::parse(&format!("{year}-{month:02}-{d:02}"))?;
    Some(day.seconds() as i64 + hour * 3600 + minute * 60)
}

pub fn frames(text: &str, key: &str, issue: Option<&str>) -> Option<Vec<Frame>> {
    let block = |name: &str| {
        text.lines()
            .skip_while(|line| line.trim_end_matches([' ', '{']).trim() != name)
            .skip(1)
            .take_while(|l| !l.contains('}'))
            .collect::<Vec<_>>()
            .join("\n")
    };
    if block(key).is_empty() {
        return None;
    }
    let time = block("time");
    let attr = |name: &str| time.split_once(name)?.1.split('"').nth(1);
    let base = start(&attr("grads_min")?.to_ascii_lowercase())?;
    let count: i64 = attr("grads_size")?.parse().ok()?;
    let hourly = issue.is_some() && key == "tqv";
    if !(1..1_000_000).contains(&count)
        || attr("grads_step")? != if hourly { "60mn" } else { "180mn" }
    {
        return None;
    }
    if let Some(run) = issue {
        let first = issued(run)? + 5400;
        let step = if hourly { 3600 } else { 10800 };
        return (0..40)
            .map(|i| {
                let utc = first + i * 10800;
                let index = (utc - base).div_euclid(step);
                ((utc - base) % step == 0 && (0..count).contains(&index))
                    .then_some(Frame { index, utc })
            })
            .collect();
    }
    Some(
        ((count - 240).max(0)..count)
            .map(|index| Frame {
                index,
                utc: base + 10800 * index,
            })
            .collect(),
    )
}

fn vector<'a>(data: &mut &'a [u8], count: usize, width: usize) -> Option<&'a [u8]> {
    let (head, rest) = data.split_at_checked(8)?;
    if !head
        .as_chunks::<4>()
        .0
        .iter()
        .all(|n| *n == (count as u32).to_be_bytes())
    {
        return None;
    }
    let (v, tail) = rest.split_at_checked(count * width)?;
    *data = tail;
    Some(v)
}
pub fn decode(bytes: &[u8], key: &str, frame: Frame) -> Option<Grid> {
    let pos = bytes.windows(6).position(|s| s == b"Data:\n")?;
    let header = std::str::from_utf8(bytes.get(..pos)?)
        .ok()?
        .replace(' ', "");
    if !header.contains(&format!("Float32{key}[time=1][lat=721][lon=1152];")) {
        return None;
    }
    let mut data = bytes.get(pos + 6..)?;
    let raw = vector(&mut data, ROWS * COLS, 4)?;
    let day = f64::from_be_bytes(vector(&mut data, 1, 8)?.try_into().ok()?);
    if !day.is_finite() || (day - 719164.0 - frame.utc as f64 / 86400.0).abs() > 1e-6 {
        return None;
    }
    for (len, first, step) in [(ROWS, -90., 0.25), (COLS, -180., 0.3125)] {
        for (i, v) in vector(&mut data, len, 8)?
            .as_chunks::<8>()
            .0
            .iter()
            .enumerate()
        {
            if f64::from_be_bytes(*v) != first + i as f64 * step {
                return None;
            }
        }
    }
    if !data.is_empty() {
        return None;
    }
    let mut values = Vec::with_capacity(COLS * ROWS);
    for row in raw.as_chunks::<{ COLS * 4 }>().0.iter().rev() {
        for v in row.as_chunks::<4>().0 {
            let x = f32::from_be_bytes(*v);
            values.push(if !(0.0..1e14).contains(&x) {
                f32::NAN
            } else if key == "prectot" {
                x * 3600.
            } else {
                x
            });
        }
    }
    if !values.iter().any(|x| x.is_finite()) {
        return None;
    }
    Some(Grid {
        values,
        rows: ROWS,
        cols: COLS,
        west: -180.,
        north: 90.,
        step: 0.25,
        run: frame.utc as f64,
        hour: 0,
        vectors: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forecast() {
        let text = "time {\n String grads_min \"00:30z01jan2027\";\n String grads_step \"60mn\";\n String grads_size \"119\";\n}\ntqv {\n Float32 missing_value 1e15;\n}";
        let f = frames(text, "tqv", Some("20270101_00")).unwrap_or_default();
        assert_eq!(f.len(), 40);
        assert_eq!(f.last().map(|v| v.index), Some(118));
        assert_eq!(
            f.last().map(|v| v.label()),
            Some("2027-01-05 22:30 UTC".to_string())
        );
        assert!(frames(&text.replace("119", "118"), "tqv", Some("20270101_00")).is_none());
        assert!(decode(b"Data:\n", "tqv", Frame { utc: 0, index: 0 }).is_none());
        assert_eq!(
            runs("tavg3_2d_aer_Nx.20270101_06.das tavg3_2d_aer_Nx.20270101_12.das"),
            ["20270101_12"]
        );
    }
}
