// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2027 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Слои GEOS-FP. Скорость задаёт минимальный интервал между готовыми кадрами.
use crate::{
    i18n::{Lang, tr},
    registry::{Ctx, Layer, Make, Stepped},
};
use data::{
    geosfp::{self as nasa, Frame},
    weather::{self, Field, Grid},
};
use eframe::egui;
use std::sync::Arc;

pub const TITLE: &str = "NASA GEOS-FP atmosphere";
pub const TIP: &str = "Select a date or animate a period in the last 30 days or the five-day forecast. Times are UTC.";
pub struct Entry(&'static str, &'static str, Field);
const fn aerosol(key: &'static str, ramp: &'static [weather::Stop]) -> Field {
    Field {
        key,
        units: "AOD 550 nm",
        ramp,
        clear: Some(0.0001),
        scale: 1.,
        lines: &[],
    }
}
pub static ENTRIES: [Entry; 9] = [
    Entry(
        "geos_duexttau",
        "Mineral dust, GEOS-FP",
        aerosol(
            "duexttau",
            &[
                (0., [246, 249, 253, 0]),
                (0.05 * 1.00, [255, 227, 155, 185]),
                (0.25 * 1.00, [246, 149, 53, 235]),
                (0.5 * 1.00, [201, 67, 25, 255]),
                (1.00, [101, 16, 48, 255]),
            ],
        ),
    ),
    Entry(
        "geos_ssexttau",
        "Sea salt, GEOS-FP",
        aerosol(
            "ssexttau",
            &[
                (0., [246, 249, 253, 0]),
                (0.05 * 0.25, [255, 227, 155, 185]),
                (0.25 * 0.25, [246, 149, 53, 235]),
                (0.5 * 0.25, [201, 67, 25, 255]),
                (0.25, [101, 16, 48, 255]),
            ],
        ),
    ),
    Entry(
        "geos_totexttau",
        "Total aerosols, GEOS-FP",
        aerosol(
            "totexttau",
            &[
                (0., [246, 249, 253, 0]),
                (0.05 * 1.50, [255, 227, 155, 185]),
                (0.25 * 1.50, [246, 149, 53, 235]),
                (0.5 * 1.50, [201, 67, 25, 255]),
                (1.50, [101, 16, 48, 255]),
            ],
        ),
    ),
    Entry(
        "geos_bcexttau",
        "Black carbon, GEOS-FP",
        aerosol(
            "bcexttau",
            &[
                (0., [246, 249, 253, 0]),
                (0.05 * 0.10, [255, 227, 155, 185]),
                (0.25 * 0.10, [246, 149, 53, 235]),
                (0.5 * 0.10, [201, 67, 25, 255]),
                (0.10, [101, 16, 48, 255]),
            ],
        ),
    ),
    Entry(
        "geos_ocexttau",
        "Organic carbon, GEOS-FP",
        aerosol(
            "ocexttau",
            &[
                (0., [246, 249, 253, 0]),
                (0.05 * 0.50, [255, 227, 155, 185]),
                (0.25 * 0.50, [246, 149, 53, 235]),
                (0.5 * 0.50, [201, 67, 25, 255]),
                (0.50, [101, 16, 48, 255]),
            ],
        ),
    ),
    Entry(
        "geos_suexttau",
        "Sulfates, GEOS-FP",
        aerosol(
            "suexttau",
            &[
                (0., [246, 249, 253, 0]),
                (0.05 * 0.50, [255, 227, 155, 185]),
                (0.25 * 0.50, [246, 149, 53, 235]),
                (0.5 * 0.50, [201, 67, 25, 255]),
                (0.50, [101, 16, 48, 255]),
            ],
        ),
    ),
    Entry(
        "geos_niexttau",
        "Nitrates, GEOS-FP",
        aerosol(
            "niexttau",
            &[
                (0., [246, 249, 253, 0]),
                (0.05 * 0.50, [255, 227, 155, 185]),
                (0.25 * 0.50, [246, 149, 53, 235]),
                (0.5 * 0.50, [201, 67, 25, 255]),
                (0.50, [101, 16, 48, 255]),
            ],
        ),
    ),
    Entry(
        "geos_tqv",
        "Column water vapor, GEOS-FP",
        Field {
            key: "tqv",
            units: "kg/m²",
            lines: &[],
            scale: 1.,
            clear: None,
            ramp: &[
                (0., [252, 240, 197, 255]),
                (20., [100, 203, 195, 255]),
                (45., [39, 114, 180, 255]),
                (70., [62, 16, 113, 255]),
            ],
        },
    ),
    Entry(
        "geos_prectot",
        "Precipitation rate, GEOS-FP",
        Field {
            key: "prectot",
            ..weather::PRECIPITATION
        },
    ),
];

impl crate::registry::Entry for Entry {
    fn key(&self) -> &'static str {
        self.0
    }
    fn name(&self) -> &'static str {
        self.1
    }
    // NCCS does not include Access-Control-Allow-Origin on DAP2 responses.
    fn desktop_only(&self) -> bool {
        true
    }
    fn category(&self) -> crate::layers::Category {
        crate::layers::Category::Geos
    }
    fn source(&self) -> &'static str {
        "NASA GMAO / GEOS-FP"
    }
    fn tip(&self) -> &'static str {
        TIP
    }
    fn legend(&self) -> Option<crate::thumbs::Recipe> {
        weather::legend(&self.2).map(|m| crate::thumbs::Recipe::Ramp(m.colors))
    }
    fn make(&self, _: &Make<'_>) -> (Box<dyn Layer>, Option<String>) {
        let row = ENTRIES
            .iter()
            .find(|r| r.0 == self.0)
            .unwrap_or(&ENTRIES[0]);
        (Box::new(Player::new(row, false)), None)
    }
}

#[derive(Clone, Copy)]
enum Fetch {
    Index,
    Dates,
    Grid(Frame),
}
struct Player {
    row: &'static Entry,
    forecast: bool,
    issues: Vec<String>,
    run: Option<String>,
    frames: Vec<Frame>,
    first: usize,
    last: usize,
    pos: usize,
    playing: bool,
    speed: f64,
    next: f64,
    opacity: f64,
    ask: Option<(Fetch, Box<dyn net::Request>)>,
    fail: bool,
    retries: u8,
    retry_at: f64,
    cache: std::collections::VecDeque<Arc<Grid>>,
    shown: Option<Arc<Grid>>,
    changed: bool,
}
impl Player {
    fn new(row: &'static Entry, forecast: bool) -> Self {
        Self {
            row,
            forecast,
            issues: vec![],
            run: None,
            frames: vec![],
            first: 0,
            last: 0,
            pos: 0,
            playing: false,
            speed: 1.,
            next: 0.,
            opacity: 0.75,
            ask: None,
            fail: false,
            retries: 0,
            retry_at: 0.,
            cache: Default::default(),
            shown: None,
            changed: true,
        }
    }
    fn receive(&mut self, what: Fetch, bytes: &[u8]) -> bool {
        let key = self.row.2.key;
        match what {
            Fetch::Index => {
                self.issues = nasa::runs(&String::from_utf8_lossy(bytes));
                self.issues.truncate(6);
                self.issues.reverse();
                self.run = self.issues.pop();
                self.run.is_some()
            }
            Fetch::Dates => {
                let Some(frames) =
                    nasa::frames(&String::from_utf8_lossy(bytes), key, self.run.as_deref())
                else {
                    return false;
                };
                self.frames = frames;
                self.last = self.frames.len() - 1;
                if !self.forecast {
                    self.pos = self.last;
                    self.first = self.last.saturating_sub(7)
                }
                true
            }
            Fetch::Grid(frame) => {
                let Some(grid) = nasa::decode(bytes, key, frame) else {
                    return false;
                };
                if self.cache.len() >= 40 {
                    self.cache.pop_front();
                }
                self.cache.push_back(Arc::new(grid));
                true
            }
        }
    }
    fn advance(&mut self, cx: &Ctx<'_>) {
        if self.fail || cx.now < self.retry_at {
            return;
        }
        if let Some((what, ask)) = &self.ask {
            let Some(result) = ask.take() else { return };
            let what = *what;
            self.ask = None;
            if !result.is_ok_and(|bytes| self.receive(what, &bytes)) {
                self.retries += 1;
                if self.retries < 3 {
                    self.retry_at = cx.now + f64::from(self.retries);
                    return;
                }
                if matches!(what, Fetch::Dates) && !self.issues.is_empty() {
                    self.run = self.issues.pop()
                } else {
                    self.fail = true;
                    self.playing = false;
                    return;
                }
            }
            self.retries = 0;
        }
        let key = self.row.2.key;
        let url = nasa::dataset(key, self.run.as_deref());
        let (what, path) = if self.forecast && self.run.is_none() {
            (Fetch::Index, nasa::index())
        } else if self.frames.is_empty() {
            (Fetch::Dates, format!("{url}.das"))
        } else {
            let Some(frame) = self.frames.get(self.pos).copied() else {
                return;
            };
            if let Some(grid) = self.cache.iter().find(|g| g.run == frame.utc as f64) {
                if self.shown.as_ref().is_none_or(|old| old.run != grid.run) {
                    self.shown = Some(grid.clone());
                    self.changed = true;
                    self.next = cx.now + 1. / self.speed;
                }
                if !self.playing {
                    return;
                }
                let next = if self.pos >= self.last {
                    self.first
                } else {
                    self.pos + 1
                };
                if cx.now >= self.next {
                    self.pos = next;
                    return;
                }
                let Some(ahead) = self.frames.get(next).copied() else {
                    return;
                };
                if self.cache.iter().any(|g| g.run == ahead.utc as f64) {
                    return;
                }
                return self.request(
                    cx,
                    Fetch::Grid(ahead),
                    &format!("{url}.dods?{key}[{}][0:720][0:1151]", ahead.index),
                );
            }
            (
                Fetch::Grid(frame),
                format!("{url}.dods?{key}[{}][0:720][0:1151]", frame.index),
            )
        };
        self.request(cx, what, &path)
    }
    fn request(&mut self, cx: &Ctx<'_>, what: Fetch, url: &str) {
        let ask = (cx.request)(8 << 20);
        ask.start(url);
        self.ask = Some((what, ask))
    }
    fn export(&self) -> Option<(String, Vec<u8>)> {
        let grid = self.shown.as_ref()?;
        let spec = data::geotiff::LatLonGrid {
            north: grid.north,
            west: grid.west,
            dlat: grid.step,
            dlon: 0.3125,
            cols: grid.cols,
            rows: grid.rows,
        };
        let values: Vec<_> = grid
            .values
            .iter()
            .map(|&v| {
                if v.is_finite() {
                    f64::from(v)
                } else {
                    data::geotiff::NODATA
                }
            })
            .collect();
        Some((
            format!(
                "{}_{}",
                self.row.0,
                weather::valid_text(grid).replace([' ', ':'], "-")
            ),
            data::geotiff::write_float(&spec, &values)?,
        ))
    }
}

fn picker(ui: &mut egui::Ui, label: &str, frames: &[Frame], pos: &mut usize) {
    egui::ComboBox::from_label(label)
        .selected_text(frames.get(*pos).map_or_else(String::new, |f| f.label()))
        .show_ui(ui, |ui| {
            for (i, f) in frames.iter().enumerate() {
                ui.selectable_value(pos, i, f.label());
            }
        });
}

impl Layer for Player {
    fn step(&mut self, cx: &Ctx<'_>) -> Stepped {
        self.advance(cx);
        Stepped {
            painters: std::mem::take(&mut self.changed),
            tick: (self.busy() || self.playing).then_some(40),
            lines: false,
            message: None,
        }
    }
    fn busy(&self) -> bool {
        !self.fail && (self.ask.is_some() || self.shown.is_none() || self.retries > 0)
    }
    fn painter(&self) -> Option<crate::vector::Painter> {
        let grid = self.shown.clone()?;
        let field = &self.row.2;
        let opacity = self.opacity;
        Some(Arc::new(move |tile| {
            weather::rectangular_tile(field, &grid, tile, 0.3125, opacity)
        }))
    }
    fn attribution(&self) -> Option<(&'static str, &'static str)> {
        Some(("NASA GMAO / GEOS-FP", "https://gmao.gsfc.nasa.gov/"))
    }
    fn legend(&self, lang: Lang) -> Option<(String, data::gibs::Colormap)> {
        Some((
            format!(
                "{} · {} UTC",
                tr(lang, self.row.1),
                weather::valid_text(self.shown.as_ref()?)
            ),
            weather::legend(&self.row.2)?,
        ))
    }
    fn atmosphere(
        &mut self,
        ctx: &egui::Context,
        lang: Lang,
        linked: bool,
    ) -> Option<(String, Vec<u8>)> {
        let mut save = false;
        egui::Window::new(tr(lang, self.row.1))
            .id(egui::Id::unique(self.row.0))
            .default_pos(egui::pos2(320., 96.))
            .resizable(false)
            .show(ctx, |ui| {
                if ui
                    .checkbox(&mut self.forecast, tr(lang, "Five-day forecast"))
                    .changed()
                {
                    let mut fresh = Self::new(self.row, self.forecast);
                    fresh.speed = self.speed;
                    fresh.opacity = self.opacity;
                    *self = fresh;
                }
                if let Some(run) = &self.run {
                    ui.label(format!("{} {} UTC", tr(lang, "Forecast run"), run));
                }
                if ui
                    .add(egui::Slider::new(&mut self.opacity, 0.0..=1.0).text(tr(lang, "Opacity")))
                    .changed()
                {
                    self.changed = true
                }
                if self.fail {
                    ui.label(tr(lang, "GEOS-FP data unavailable."));
                    if ui.button(tr(lang, "Retry")).clicked() {
                        self.fail = false;
                        self.retries = 0;
                    }
                    return;
                }
                if self.frames.is_empty() {
                    ui.spinner();
                    return;
                }
                let prev = (self.first, self.last, self.pos);
                picker(ui, tr(lang, "First frame"), &self.frames, &mut self.first);
                picker(ui, tr(lang, "Last frame"), &self.frames, &mut self.last);
                if self.last < self.first {
                    if prev.0 != self.first {
                        self.last = self.first
                    } else {
                        self.first = self.last
                    }
                }
                picker(ui, tr(lang, "Frame time"), &self.frames, &mut self.pos);
                if self.pos != prev.2 {
                    self.first = self.first.min(self.pos);
                    self.last = self.last.max(self.pos);
                    self.playing = false
                }
                self.pos = self.pos.clamp(self.first, self.last);
                ui.add(
                    egui::Slider::new(&mut self.speed, 0.25..=5.)
                        .text(tr(lang, "Frames per second")),
                );
                if ui
                    .add_enabled(
                        self.first < self.last,
                        egui::Button::new(tr(lang, if self.playing { "Pause" } else { "Play" })),
                    )
                    .clicked()
                {
                    self.playing = !self.playing;
                    if self.playing && self.pos == self.last {
                        self.pos = self.first
                    }
                }
                if let Some(grid) = &self.shown {
                    ui.label(format!(
                        "{} UTC · {}",
                        weather::valid_text(grid),
                        self.row.2.units
                    ));
                    if ui
                        .add_enabled(
                            self.frames
                                .get(self.pos)
                                .is_some_and(|f| f.utc as f64 == grid.run),
                            egui::Button::new(if linked {
                                tr(lang, "Add raster to RustGIS")
                            } else {
                                tr(lang, "Save GeoTIFF")
                            }),
                        )
                        .clicked()
                    {
                        save = true
                    }
                } else {
                    ui.spinner();
                }
            });
        if save { self.export() } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forecast_controls_in_both_hosts() {
        let mut player = Player::new(&ENTRIES[0], true);
        assert!(player.receive(Fetch::Index, b"tavg3_2d_aer_Nx.20270101_00.das"));
        assert!(player.receive(
            Fetch::Dates,
            br#"time {
 String grads_min "22:30z31dec2026";
 String grads_step "180mn";
 String grads_size "41";
}
duexttau {
 Float32 missing_value 1e15;
}"#
        ));
        assert_eq!((player.first, player.pos, player.last), (0, 0, 39));
        assert_eq!(player.frames.last().map(|f| f.index), Some(40));
        let ctx = egui::Context::default();
        for linked in [false, true] {
            let mut output = ctx.run_pass(egui::RawInput::default(), |ctx| {
                assert!(player.atmosphere(ctx, Lang::EN, linked).is_none());
            });
            output.textures_delta.clear();
        }
        player.retries = 1;
        assert!(player.busy());
    }
}
