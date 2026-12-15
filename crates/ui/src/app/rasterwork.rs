// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Калькулятор и чтение окна TIFF. Результат не подменяет рельеф глобуса.
use super::*;
use data::rasterwork::{Area, Input as Source};
use std::sync::mpsc::{self, Receiver};

enum Output {
    Raster(String, Vec<u8>),
    Cloud(String, data::cloud::Cloud),
    #[cfg(target_arch = "wasm32")]
    Cancelled,
}
type ResultJob = Result<Output, String>;
type SelectedRaster = (String, Source, Area, (usize, usize, usize));

#[derive(Default)]
pub(super) struct Panel {
    pub(super) open: bool,
    input: Option<SelectedRaster>,
    formula: String,
    cog: bool,
    analysis_cog: bool,
    job: Option<Receiver<ResultJob>>,
    message: String,
    output: Option<(String, Arc<Vec<u8>>)>,
    #[cfg(target_arch = "wasm32")]
    picked: Option<Receiver<(String, Vec<u8>)>>,
}

impl Panel {
    pub(super) fn pick_vpc(&mut self, ctx: &egui::Context) {
        if self.job.is_some() {
            self.open = true;
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("VPC", &["vpc"])
            .pick_file()
        {
            self.route(&path, ctx);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let (tx, rx) = mpsc::channel();
            self.job = Some(rx);
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let _ = tx.send(Self::web_vpc().await);
                ctx.request_repaint();
            });
        }
    }

    #[cfg(target_arch = "wasm32")]
    async fn web_vpc() -> ResultJob {
        let Some(files) = rfd::AsyncFileDialog::new()
            .add_filter("VPC + LAS / LAZ", &["vpc", "las", "laz"])
            .pick_files()
            .await
        else {
            return Ok(Output::Cancelled);
        };
        let mut catalogs = files
            .iter()
            .filter(|f| f.file_name().to_ascii_lowercase().ends_with(".vpc"));
        let catalog = catalogs
            .next()
            .ok_or("Выберите VPC вместе с плитками LAS или LAZ")?;
        if catalogs.next().is_some() {
            return Err("Выберите один VPC".into());
        }
        let list = data::vpc::entries(&catalog.read().await)?;
        let mut tiles = std::collections::BTreeMap::new();
        for f in &files {
            if tiles.insert(f.file_name(), f).is_some() {
                return Err(format!("Повтор имени файла {}", f.file_name()));
            }
        }
        let mut out = data::cloud::Cloud::default();
        for (i, path) in list.iter().enumerate() {
            let name = path.rsplit('/').next().unwrap_or_default();
            let file = tiles
                .remove(name)
                .ok_or_else(|| format!("Нет уникального файла {path}"))?;
            let budget = (CLOUD_POINTS as usize - out.points.len()) / (list.len() - i);
            let tile = data::cloud::read(file.read().await, name, budget as u64)?;
            data::vpc::append(&mut out, tile, budget);
        }
        if out.points.is_empty() {
            return Err("Нет точек VPC".into());
        }
        Ok(Output::Cloud(catalog.file_name(), out))
    }

    pub(super) fn encode_analysis(&self, bytes: &[u8]) -> Result<Vec<u8>, String> {
        Source::Memory(Arc::new(bytes.to_vec())).process(None, "", self.analysis_cog)
    }

    fn set(&mut self, name: String, src: Source) {
        self.output = None;
        self.message.clear();
        self.open = true;
        self.input = match src.size() {
            Ok((w, h, b)) => Some((
                name,
                src,
                Area {
                    x: 0,
                    y: 0,
                    width: w.min(1024),
                    height: h.min(1024),
                },
                (w, h, b),
            )),
            Err(e) => {
                self.message = e;
                None
            }
        };
        self.formula.clear();
    }

    fn start(&mut self, ctx: &egui::Context, run: impl FnOnce() -> ResultJob + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.message.clear();
        let ctx = ctx.clone();
        let task = move || {
            let _ = tx.send(run());
            ctx.request_repaint();
        };
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(task);
        #[cfg(target_arch = "wasm32")]
        task();
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn route(&mut self, path: &std::path::Path, ctx: &egui::Context) -> bool {
        if !path.is_file() {
            return false;
        }
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".vpc") {
            if self.job.is_some() {
                self.open = true;
                return true;
            }
            let file = path.to_owned();
            self.start(ctx, move || {
                data::vpc::read(&file, CLOUD_POINTS as usize).map(|c| Output::Cloud(name, c))
            });
            return true;
        }
        if lower.ends_with(".tif") || lower.ends_with(".tiff") {
            let src = Source::File(path.to_owned());
            if src.size().is_ok_and(|(w, h, b)| {
                w.saturating_mul(h).saturating_mul(b) > data::grid::MAX_PIXELS
            }) {
                self.set(name, src);
                return true;
            }
        }
        false
    }

    fn pick(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = ctx;
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("GeoTIFF / COG", &["tif", "tiff"])
                .pick_file()
            {
                self.set(
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    Source::File(path),
                );
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let (tx, rx) = mpsc::channel();
            self.picked = Some(rx);
            let ctx = ctx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if let Some(f) = rfd::AsyncFileDialog::new()
                    .add_filter("GeoTIFF / COG", &["tif", "tiff"])
                    .pick_file()
                    .await
                {
                    let _ = tx.send((f.file_name(), f.read().await));
                    ctx.request_repaint();
                }
            });
        }
    }

    fn form(&mut self, ui: &mut egui::Ui, lang: Lang, sources: &[crate::aefclass::Raster]) {
        ui.horizontal(|ui| {
            if ui.button(tr(lang, "Choose TIFF…")).clicked() {
                self.pick(ui.ctx());
            }
            if !sources.is_empty() {
                ui.menu_button(tr(lang, "Open rasters"), |ui| {
                    for (n, b) in sources {
                        if ui.button(n).clicked() {
                            self.set(n.clone(), Source::Memory(b.clone()));
                            ui.close();
                        }
                    }
                });
            }
        });
        if let Some((name, src, a, (w, h, b))) = &mut self.input {
            ui.label(format!("{name} · {w} × {h} · B1 … B{b}"));
            ui.label(tr(lang, "Pixel window from upper left (origin 0, 0)"));
            ui.horizontal(|ui| {
                for (key, v) in [
                    ("X", &mut a.x),
                    ("Y", &mut a.y),
                    ("Width|pixels", &mut a.width),
                    ("Height", &mut a.height),
                ] {
                    ui.label(tr(lang, key));
                    ui.add(egui::DragValue::new(v));
                }
            });
            if ui.button(tr(lang, "Whole raster")).clicked() {
                match src.size() {
                    Ok((width, height, _)) => {
                        *a = Area {
                            x: 0,
                            y: 0,
                            width,
                            height,
                        }
                    }
                    Err(e) => self.message = e,
                }
            }
            ui.separator();
            ui.label(tr(lang, "Band expression or leave empty to crop"));
            ui.horizontal(|ui| {
                for (key, formula) in [
                    ("NDVI", "(B8-B4)/(B8+B4)"),
                    ("NDWI", "(B3-B8)/(B3+B8)"),
                    ("NBR", "(B8-B12)/(B8+B12)"),
                ] {
                    if ui.button(key).clicked() {
                        self.formula = formula.into();
                    }
                }
                if ui.button(tr(lang, "Clear")).clicked() {
                    self.formula.clear();
                }
            });
            ui.weak(tr(
                lang,
                "B1, B2… are file positions. Adjust the preset to your band order.",
            ));
            ui.add(
                egui::TextEdit::singleline(&mut self.formula)
                    .hint_text("where(B2 > 0, B1 / B2, 0)")
                    .desired_width(f32::INFINITY),
            );
            let mut run = false;
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.cog, false, "GeoTIFF");
                ui.selectable_value(&mut self.cog, true, "COG");
                run = ui.button(tr(lang, "Run on window")).clicked();
            });
            if run {
                let (src, area, formula, cog) = (src.clone(), *a, self.formula.clone(), self.cog);
                let stem = std::path::Path::new(name)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy();
                let file = format!(
                    "{stem}_{}_{x}_{y}{}.tif",
                    if formula.trim().is_empty() {
                        "crop"
                    } else {
                        "calc"
                    },
                    if cog { ".cog" } else { "" },
                    x = a.x,
                    y = a.y
                );
                self.output = None;
                self.start(ui.ctx(), move || {
                    src.process(Some(area), &formula, cog)
                        .map(|bytes| Output::Raster(file, bytes))
                });
            }
        }
    }
}

#[test]
fn analysis_roundtrip() -> Result<(), String> {
    let grid = data::geotiff::LatLonGrid {
        north: 58.,
        west: 56.,
        dlon: 0.01,
        dlat: 0.01,
        cols: 3,
        rows: 2,
    };
    let bytes =
        data::geotiff::write_float(&grid, &[0., -2., f64::NAN, 1., 2., 3.]).ok_or("TIFF")?;
    let mut panel = Panel::default();
    panel.set("sample.tif".into(), Source::Memory(Arc::new(bytes.clone())));
    assert!(panel.input.is_some());
    egui::__run_test_ui(|ui| panel.form(ui, Lang::RU, &[]));
    for cog in [true, false] {
        panel.analysis_cog = cog;
        let out = data::grid::Grid::read(panel.encode_analysis(&bytes)?, "out.tif")?;
        assert_eq!(&out.values[..2], &[0., -2.]);
        assert!(out.values[2].is_nan());
        assert_eq!(out.epsg, Some(4326));
    }
    Ok(())
}

impl LiteApp {
    pub(super) fn raster_window(&mut self, ctx: &egui::Context, now: f64) {
        #[cfg(target_arch = "wasm32")]
        if let Some((name, b)) = self
            .raster_work
            .picked
            .as_ref()
            .and_then(|r| r.try_recv().ok())
        {
            self.raster_work.set(name, Source::Memory(Arc::new(b)));
            self.raster_work.picked = None;
        }
        if let Some(rx) = &self.raster_work.job {
            let done = match rx.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err(tr(self.lang, "Calculation interrupted").into()))
                }
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(r) = done {
                self.raster_work.job = None;
                match r {
                    Err(e) => {
                        self.raster_work.message = e;
                        self.raster_work.open = true;
                    }
                    #[cfg(target_arch = "wasm32")]
                    Ok(Output::Cancelled) => {}
                    Ok(Output::Cloud(name, c)) => {
                        self.show_cloud(&c, &name, Some(now));
                    }
                    Ok(Output::Raster(name, b)) => {
                        self.raster_work.output = Some((name, Arc::new(b)));
                        self.raster_work.open = true;
                    }
                }
            }
        }
        if !self.raster_work.open {
            return;
        }
        let lang = self.lang;
        let sources = self.open_rasters();
        let panel = &mut self.raster_work;
        let mut open = true;
        let mut add = false;
        let mut terrain = false;
        egui::Window::new(tr(lang, "Raster calculator and crop…"))
            .open(&mut open)
            .default_width(430.0)
            .resizable(true)
            .vscroll(true)
            .show(ctx, |ui| {
                if panel.job.is_some() {
                    ui.spinner();
                } else {
                    panel.form(ui, lang, &sources);
                }
                if let Some((name, bytes)) = &panel.output {
                    ui.separator();
                    ui.label(name);
                    ui.horizontal(|ui| {
                        if ui.button(tr(lang, "Save raster…")).clicked() {
                            match crate::export::save_bytes(name, ("GeoTIFF", "tif"), bytes) {
                                Ok(Some(s)) => panel.message = s,
                                Ok(None) => {}
                                Err(e) => panel.message = e,
                            }
                        }
                        add = ui.button(tr(lang, "Use for classification")).clicked();
                        if data::rasterclass::feature_bands(bytes) == Some(1) {
                            terrain = ui.button(tr(lang, "Use as terrain")).clicked();
                        }
                    });
                }
                if !panel.message.is_empty() {
                    ui.label(&panel.message);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(tr(lang, "Site analysis files"));
                    ui.selectable_value(&mut panel.analysis_cog, false, "GeoTIFF");
                    ui.selectable_value(&mut panel.analysis_cog, true, "COG");
                });
            });
        panel.open = open;
        if (add || terrain)
            && let Some((n, b)) = panel.output.clone()
        {
            let result = if terrain {
                self.open_relief(&b, &n, Some(now))
            } else {
                self.open_bands(&b, &n, Some(now))
            };
            if let Err(e) = result {
                self.raster_work.message = e;
            } else {
                self.raster_work.open = false;
            }
        }
    }
}
