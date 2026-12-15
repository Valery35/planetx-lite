// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Растр из байтов файла, одинаково для обеих сборок.
//!
//! С признаком `import` (PlanetX Lite) растр читает terrio - GeoTIFF,
//! COG, LERC и прочие его форматы. Без него (RustPlanetX) - свой разбор
//! [`crate::cog`]: TIFF с полосами или тайлами, как его выгружает RustGIS командой
//! `share.exportRaster` с `cog`. Система координат - по коду EPSG
//! из ключей GeoTIFF ([`crate::crs`]).
//!
//! Файл считается враждебным: растр больше [`crate::grid::MAX_PIXELS`]
//! точек не берётся.

use crate::crs::SpatialRef;

/// Растр в памяти: все каналы, привязка GDAL, система координат.
pub struct RasterFile {
    pub cols: usize,
    pub rows: usize,
    pub bands: usize,
    /// Привязка GDAL: x0, шаг x, поворот, y0, поворот, шаг y.
    pub transform: [f64; 6],
    pub nodata: Option<f64>,
    pub crs: SpatialRef,
    /// Подписи каналов, пусто - подписи нет.
    labels: Vec<String>,
    #[cfg(feature = "import")]
    data: terrio::RasterDataset,
    #[cfg(feature = "import")]
    mask: Option<Vec<u8>>,
    /// Значения каналов по строкам.
    #[cfg(not(feature = "import"))]
    values: Vec<Vec<f64>>,
}

impl RasterFile {
    /// Общая маска TIFF действует на все каналы, независимо от их NoData.
    pub(crate) fn masked(&self, row: usize, col: usize) -> bool {
        if row >= self.rows || col >= self.cols {
            return true;
        }
        #[cfg(feature = "import")]
        {
            self.mask.as_ref().is_some_and(|m| m[row * self.cols + col] == 0)
        }
        #[cfg(not(feature = "import"))]
        {
            false
        }
    }

    /// Значение канала band. NaN за границей растра и под маской.
    pub fn get(&self, band: usize, row: usize, col: usize) -> f64 {
        if band >= self.bands || self.masked(row, col) {
            return f64::NAN;
        }
        #[cfg(feature = "import")]
        {
            self.data.raster.get(band as isize, row as isize, col as isize)
        }
        #[cfg(not(feature = "import"))]
        {
            self.values.get(band).and_then(|v| v.get(row * self.cols + col)).copied().unwrap_or(f64::NAN)
        }
    }

    /// Номера каналов отсчитываются от нуля. Для многоканальных
    /// источников явное отсутствие маски не наследует маску первого канала.
    pub fn band_nodata(&self, band: usize) -> Option<f64> {
        if band >= self.bands {
            return None;
        }
        #[cfg(feature = "import")]
        {
            let value = self.data.band_nodata.get(band).copied()
                .unwrap_or_else(|| self.data.has_nodata.then_some(self.data.raster.nodata));
            stored_nodata(&self.data, value)
        }
        #[cfg(not(feature = "import"))]
        {
            self.nodata
        }
    }

    /// Подпись канала band: описание канала файла, пусто - подписи нет.
    pub fn label(&self, band: usize) -> String {
        self.labels.get(band).cloned().unwrap_or_default()
    }

    fn checked(cols: usize, rows: usize) -> Result<(), String> {
        if cols == 0 || rows == 0 || cols.saturating_mul(rows) > crate::grid::MAX_PIXELS {
            return Err(format!("растр {cols} × {rows} не берётся"));
        }
        Ok(())
    }
}

// Метка TIFF содержит десятичный текст, пиксель хранит округлённый Float32.
// Сравниваем точно в разрядности источника, без допуска для соседних высот.
#[cfg(feature = "import")]
fn stored_nodata(data: &terrio::RasterDataset, value: Option<f64>) -> Option<f64> {
    value.map(|v| if data.raster.data_type == terrio::DataType::F32 { f64::from(v as f32) } else { v })
}

#[cfg(feature = "import")]
impl RasterFile {
    /// Растр из байтов файла. name - имя файла, по нему terrio узнаёт
    /// формат.
    pub fn open(bytes: Vec<u8>, name: &str) -> Result<Self, String> {
        // Полное чтение TIFF через open_raster_bytes теряет отдельную маску.
        // Оконный доступ позволяет также проверить размер до распаковки.
        let (data, mask) = if matches!(bytes.get(..4), Some(b"II*\0" | b"MM\0*" | b"II+\0" | b"MM\0+")) {
            use terrio::memory::{OpenedRasterBytes, open_raster_lazy_bytes_or_whole};
            match open_raster_lazy_bytes_or_whole(bytes, name).map_err(|e| e.to_string())? {
                OpenedRasterBytes::Whole(data) => (*data, None),
                OpenedRasterBytes::Lazy(mut src) => {
                    Self::checked(src.width(), src.height())?;
                    let window = terrio::Window::full(src.width(), src.height());
                    let mask = src.read_mask(window, None).map_err(|e| e.to_string())?;
                    let data = src.read_window(window, &Default::default()).map_err(|e| e.to_string())?;
                    (data, mask)
                }
            }
        } else {
            (terrio::memory::open_raster_bytes(bytes, name).map_err(|e| e.to_string())?, None)
        };
        let (cols, rows, bands) = (data.raster.cols, data.raster.rows, data.raster.bands);
        Self::checked(cols, rows)?;
        if mask.as_ref().is_some_and(|m| m.len() != cols * rows) {
            return Err("Размер маски не совпадает с размером растра".into());
        }
        let labels = (0..bands).map(|b| data.band_metadata.get(b).and_then(|m| m.description.clone()).unwrap_or_default()).collect();
        let (transform, nodata, crs) = (data.geo_transform(), stored_nodata(&data, data.nodata()), SpatialRef::from_terrio(data.crs()));
        Ok(Self { cols, rows, bands, transform, nodata, crs, labels, data, mask })
    }
}

#[cfg(not(feature = "import"))]
impl RasterFile {
    /// Растр из байтов файла GeoTIFF с полосами или тайлами. name не участвует: формат
    /// один.
    pub fn open(bytes: Vec<u8>, _name: &str) -> Result<Self, String> {
        use crate::cog::{CogHeader, Parsed, read_window_sample};
        let header = match CogHeader::parse_local(&bytes).map_err(|e| e.to_string())? {
            Parsed::Header(h) => h,
            Parsed::NeedMore(_) => return Err("растр: файл обрезан".into()),
        };
        let level = header.levels.first().ok_or("растр: нет изображения")?;
        let (cols, rows) = (level.width as usize, level.height as usize);
        Self::checked(cols, rows)?;
        let transform = header.geotransform.ok_or("у растра нет привязки")?;
        let bands = usize::from(level.samples.max(1));
        let tile = |i: usize| -> Option<&[u8]> {
            let start = usize::try_from(*level.tile_offsets.get(i)?).ok()?;
            let len = usize::try_from(*level.tile_byte_counts.get(i)?).ok()?;
            bytes.get(start..start.checked_add(len)?)
        };
        let mut values = Vec::with_capacity(bands);
        for band in 0..level.samples.max(1) {
            let grid = read_window_sample(&header, 0, 0, 0, level.width, level.height, band, &tile).map_err(|e| e.to_string())?;
            values.push(grid.data().to_vec());
        }
        let crs = header.epsg.and_then(SpatialRef::from_epsg).unwrap_or_else(SpatialRef::unknown);
        Ok(Self { cols, rows, bands, transform, nodata: header.nodata, crs, labels: Vec::new(), values })
    }
}
