// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Чтение участка, вычисления по каналам и экспорт с общей маской.
use std::sync::Arc;
use terrio::formats::RasterDriver;
use terrio::ops::calc::{CalcInput, CalcNodata, CalcOptions, Expr, calc};
use terrio::raster::RasterData;
use terrio::{DataType, LazyRaster, RasterWriteOptions, Window, WindowOptions};

#[derive(Clone)]
pub enum Input {
    Memory(Arc<Vec<u8>>),
    #[cfg(not(target_arch = "wasm32"))]
    File(std::path::PathBuf),
}

#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Input {
    fn open(&self) -> Result<LazyRaster, String> {
        match self {
            Self::Memory(bytes) => LazyRaster::from_tiff_shared_bytes(bytes.clone()),
            #[cfg(not(target_arch = "wasm32"))]
            Self::File(path) => {
                if !path.is_file() {
                    return Err(format!("{}: файл не найден", path.display()));
                }
                LazyRaster::open_tiff(path.to_str().ok_or("Путь к TIFF не в UTF-8")?)
            }
        }
        .map_err(err)?
        .ok_or_else(|| "Не удалось открыть TIFF по частям".into())
    }

    pub fn size(&self) -> Result<(usize, usize, usize), String> {
        let s = self.open()?;
        Ok((s.width(), s.height(), s.band_count()))
    }

    /// Пустая формула оставляет исходные каналы без пересчёта.
    pub fn process(&self, area: Option<Area>, formula: &str, cog: bool) -> Result<Vec<u8>, String> {
        let mut src = self.open()?;
        let w = area.map_or_else(
            || Window::full(src.width(), src.height()),
            |a| Window::new(a.x, a.y, a.width, a.height),
        );
        if w.width == 0 || w.height == 0 || !w.fits(src.width(), src.height()) {
            return Err("Участок за границей растра".into());
        }
        let formula = formula.trim();
        let mut bands = Vec::new();
        if !formula.is_empty() {
            if formula.len() > 1024 {
                return Err("Формула длиннее 1024 байт".into());
            }
            for name in Expr::parse(formula).map_err(err)?.names() {
                if let Some(b) = name.strip_prefix('B').and_then(|n| n.parse::<usize>().ok()) {
                    if b == 0 || b > src.band_count() {
                        return Err(format!("Нет канала {name}"));
                    }
                    if !bands.contains(&b) {
                        bands.push(b);
                    }
                }
            }
            if bands.is_empty() {
                return Err("Укажите канал B1, B2 и т. д.".into());
            }
        } else {
            bands.extend(1..=src.band_count());
        }
        let used = bands.len();
        let alpha = src.alpha_band();
        if let Some(a) = alpha
            && !bands.contains(&a)
        {
            bands.push(a);
        }
        let n = w.width.saturating_mul(w.height);
        if n.saturating_mul(bands.len()) > crate::grid::MAX_PIXELS {
            return Err("Слишком много значений. Уменьшите участок или число каналов".into());
        }
        let mut valid = src
            .read_mask(w, None)
            .map_err(err)?
            .unwrap_or_else(|| vec![255; n]);
        if valid.len() != n {
            return Err("Неверный размер маски".into());
        }
        let mut ds = src
            .read_window(
                w,
                &WindowOptions {
                    bands: bands.clone(),
                    overview: None,
                },
            )
            .map_err(err)?;
        if ds.raster.bands != bands.len() || ds.raster.cols != w.width || ds.raster.rows != w.height
        {
            return Err("Не совпадают размеры окна".into());
        }
        for (i, &band) in bands.iter().enumerate() {
            let missing = ds.band_nodata(i + 1).map(|v| {
                if ds.raster.data_type == DataType::F32 {
                    f64::from(v as f32)
                } else {
                    v
                }
            });
            for (p, m) in valid.iter_mut().enumerate() {
                let v = ds.raster.data.get_f64(i * n + p);
                if !v.is_finite() || Some(v) == missing || (Some(band) == alpha && v <= 0.0) {
                    *m = 0;
                }
            }
        }
        if !formula.is_empty() {
            // До вычитания переводим целые числа в вещественные, иначе B1-B2
            // у беззнакового снимка может переполниться.
            let gt = ds.geo_transform();
            ds.raster.data = RasterData::F64(ds.raster.data.to_f64_vec());
            ds.raster.data_type = DataType::F64;
            let args: Vec<_> = bands[..used]
                .iter()
                .enumerate()
                .map(|(i, b)| CalcInput {
                    name: format!("B{b}"),
                    ds: &ds,
                    band: i + 1,
                })
                .collect();
            let opts = CalcOptions {
                calc: vec![formula.into()],
                output_type: Some(DataType::F32),
                hide_nodata: true,
                nodata: CalcNodata::Value(f64::NAN),
                ..Default::default()
            };
            ds = calc(&args, &opts).map_err(err)?;
            ds.set_geo_transform(gt);
            for (i, m) in valid.iter_mut().enumerate() {
                if *m == 0 || !ds.raster.data.get_f64(i).is_finite() {
                    *m = 0;
                    ds.raster.data.set_f64(i, f64::NAN);
                }
            }
        }
        let opts = RasterWriteOptions {
            driver: Some(if cog {
                RasterDriver::Cog
            } else {
                RasterDriver::GTiff
            }),
            mask: Some(valid),
            compression: Some("DEFLATE".into()),
            ..Default::default()
        };
        terrio::memory::write_raster_bytes(&ds, "result.tif", &opts).map_err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn masks_and_windows() -> Result<(), String> {
        let src = Input::Memory(Arc::new(
            include_bytes!("../tests/fixtures/mask-strip.tif").to_vec(),
        ));
        for cog in [false, true] {
            for formula in ["", "(B1-B2)/(B1+B2)", "B2-B1", "B1/(B1-B1)"] {
                let bytes = src.process(
                    Some(Area {
                        x: 1,
                        y: 0,
                        width: 4,
                        height: 3,
                    }),
                    formula,
                    cog,
                )?;
                let mut out = Input::Memory(Arc::new(bytes)).open()?;
                assert_eq!((out.width(), out.height()), (4, 3));
                assert!((out.geo_transform()[0] - 60.01).abs() < 1e-8);
                assert_eq!(out.geotiff_epsg(), Some(4326));
                let w = Window::full(4, 3);
                let m = out.read_mask(w, None).map_err(err)?.ok_or("маски нет")?;
                if formula == "B1/(B1-B1)" {
                    assert!(m.iter().all(|v| *v == 0));
                    continue;
                }
                assert_eq!(m, [0, 255, 255, 255, 255, 0, 255, 255, 255, 255, 255, 0]);
                let d = out.read_window(w, &Default::default()).map_err(err)?;
                let expected = match formula {
                    "" => 2.0,
                    "B2-B1" => 15.0,
                    _ => -15.0 / 19.0,
                };
                assert!((d.raster.get(0, 0, 1) - expected).abs() < 1e-6);
            }
        }
        assert!(src.process(None, "B3", false).is_err());
        Ok(())
    }
}
