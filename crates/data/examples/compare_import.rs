// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Локальная сверка импорта. PLANETX_DEMO указывает папку примеров.
//! Вывод содержит путь, медиану трёх чтений в мкс, размеры и контрольную сумму.
//! GRID_DUMP задаёт существующую папку для выгрузки значений Float32 LE.

use data::{grid::Grid, layers};
use std::time::Instant;
fn main() -> Result<(), String> {
    let dir = std::path::PathBuf::from(std::env::var_os("PLANETX_DEMO").ok_or("PLANETX_DEMO")?);
    for name in [
        "quarry/quarry_dem.tif",
        "brienz/brienzersee_bed.tif",
        "subsurface/roof_01.tif",
        "haul/haul_kachkanar.gpkg",
        "vegas/vegas_loop.gpkg",
        "subsurface/perm_subsurface.gpkg",
    ] {
        let bytes = std::fs::read(dir.join(name)).map_err(|e| e.to_string())?;
        let mut times = Vec::new();
        let mut signature = String::new();
        for n in 0..4 {
            let buffer = bytes.clone();
            let start = Instant::now();
            let (elapsed, result) = if name.ends_with("tif") {
                let g = Grid::read(buffer, name)?;
                let elapsed = start.elapsed();
                if n == 0
                    && let Some(target) = std::env::var_os("GRID_DUMP")
                {
                    let path =
                        std::path::PathBuf::from(target).join(name.replace("/", "_") + ".raw");
                    std::fs::write(
                        path,
                        g.values
                            .iter()
                            .flat_map(|x| x.to_le_bytes())
                            .collect::<Vec<_>>(),
                    )
                    .map_err(|e| e.to_string())?;
                }
                let hash = g.values.iter().fold(0u64, |acc, v| {
                    acc.wrapping_mul(16777619) ^ u64::from(v.to_bits())
                });
                (
                    elapsed,
                    format!(
                        "{}x{} {:?} {hash:016x} {:?}",
                        g.width,
                        g.height,
                        g.epsg,
                        g.stats()
                    ),
                )
            } else {
                let ls = layers::read(buffer, name)?;
                let elapsed = start.elapsed();
                let hash = ls.iter().map(layers::to_geojson).fold(0u64, |acc, json| {
                    json.bytes()
                        .fold(acc, |h, b| h.wrapping_mul(16777619) ^ u64::from(b))
                });
                (
                    elapsed,
                    format!(
                        "{} {} {hash:016x}",
                        ls.len(),
                        ls.iter().map(|l| l.items.len()).sum::<usize>()
                    ),
                )
            };
            if n > 0 {
                times.push(elapsed.as_micros());
                assert_eq!(signature, result);
            }
            signature = result;
        }
        times.sort();
        println!("{name};{};{signature}", times[1]);
    }
    Ok(())
}
