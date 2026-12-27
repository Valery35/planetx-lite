// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Расчёты у точки: «Видимость…» и «Инсоляция…» меню на
//! глобусе. Перенос `ui/viewshed.py`, `ui/insolation.py` и расчётной
//! части `ui/globe/tools.py` модуля.
//!
//! «Построить» сначала просит тайлы высот под кругом и ждёт их не дольше
//! [`WAIT`] секунд, потом считает по тем высотам, что есть. Инсоляция
//! снимает высоты узлов сетки и считается частями в бюджете кадра,
//! у страницы WebAssembly потоков нет. Готовый результат - слой над
//! картами: картинку тайла считает [`painter`] без сети, как
//! `ResultTiles` модуля.
//!
//! Флажка «Учитывать здания» модуля пока нет: слоя зданий у Lite нет.
//!
//! Окна - на общем каркасе анализа участка ([`crate::analysis`]):
//! «Построить», «OK» и «Отмена». Инсоляция считается по участку
//! многоугольником в круге, накрывающем его, вне многоугольника часов
//! нет. Видимость - в круге радиуса из окна, контур сохранённого расчёта
//! - этот круг, как у модуля.

use std::sync::Arc;

use eframe::egui;
use globe_core::lod::TileKey;

use data::insolation::{self, Insolation};
use data::shadows::{self, Horizon, Shadows};
use data::viewshed::{self, Viewshed};

use crate::analysis::{self, Button, ResultLayer, Saved, SiteEdit};
use crate::i18n::{Lang, tr, trf};

/// Участок инсоляции по умолчанию и наибольший, километры, `SIDE`
/// и `MOST` окна модуля.
const INSOLATION_SIDE: f64 = 10.0;
const INSOLATION_MOST: f64 = 40.0;
/// Участок теней по умолчанию и наибольший, километры, `SIDE` и `MOST`
/// окна «Тени» модуля.
const SHADOWS_SIDE: f64 = 3.0;
const SHADOWS_MOST: f64 = 40.0;
/// Сдвиг момента, после которого карта теней строится заново, секунды.
const MOMENT_STEP: f64 = 30.0;
/// Вершин круга видимости в «Моих метках», как у модуля.
const CIRCLE_POINTS: usize = 72;

/// Ожидание высот, секунды: дальше расчёт идёт по тем, что есть.
pub const WAIT: f64 = 30.0;
/// Время расчёта за кадр, секунды, `CALC_BUDGET` модуля.
pub const BUDGET: f64 = 0.004;
/// Узлов сетки инсоляции за проход, `HEIGHT_CHUNK` модуля.
pub const HEIGHT_CHUNK: usize = 20000;
/// Сторона картинки тайла.
const SIZE: usize = 256;

/// Что считается.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Viewshed,
    Insolation,
    /// Тени на момент шкалы времени, окно «Тени» модуля.
    Shadows,
}

/// Готовый слой.
#[derive(Clone)]
pub enum Layer {
    Viewshed(Arc<Viewshed>),
    Insolation(Arc<Insolation>),
    Shadows(Arc<Shadows>),
}

/// Ход расчёта.
enum Stage {
    /// Ждём тайлы высот.
    Heights,
    /// Снимаем высоты узлов сетки инсоляции.
    Nodes { points: Vec<(f64, f64)>, heights: Vec<f64> },
    /// Инсоляция считается частями.
    Work(Box<insolation::Work>),
}

struct Job {
    lat: f64,
    lon: f64,
    radius_m: f64,
    keys: Vec<TileKey>,
    started: f64,
    missing: bool,
    stage: Stage,
    /// Видимость: глаз и цель над рельефом. Инсоляция: начало первых
    /// и последних суток UTC.
    a: f64,
    b: f64,
    /// Участок инсоляции.
    ring: Option<Vec<(f64, f64)>>,
    frequency: Option<f64>,
    trees: Option<(crate::canopy::Canopy, Vec<TileKey>, f64)>,
    building_keys: Vec<TileKey>,
    roofs: Option<viewshed::RadioRoofs>,
}

/// Видимость из точки - на общем слое вида окон анализа, как
/// `ViewshedOwner` модуля. Инсоляция и тени - на своих слоях.
impl crate::analysis::SiteTool for Calc {
    fn id(&self) -> &'static str {
        match self.kind {
            Kind::Viewshed => "viewshed",
            Kind::Insolation => "insolation",
            Kind::Shadows => "shadows",
        }
    }
    fn shown(&self) -> bool {
        self.layer.is_some()
    }
    fn painter(&self) -> Option<crate::vector::Painter> {
        self.layer.as_ref().map(painter)
    }
    fn drop_result(&mut self) {
        if self.layer.take().is_some() {
            self.changed = true;
        }
    }
}

struct Scenario {
    layer: Layer,
    note: String,
    horizon: Option<Arc<Horizon>>,
}

/// Окно расчёта и его слой.
pub struct Calc {
    pub kind: Kind,
    pub open: bool,
    point: (f64, f64),
    place: String,
    observer: f64,
    target: f64,
    radius_km: f64,
    radio: bool,
    frequency: f64,
    trees: bool,
    clearance: f64,
    scenarios: [Option<Scenario>;2],
    scenario_key: String,
    active_design: bool,
    planned: bool,
    include_buildings: bool,
    first: (i64, u32, u32),
    last: (i64, u32, u32),
    status: String,
    job: Option<Job>,
    pub layer: Option<Layer>,
    /// Слой сменился: картинки тайлов рисуются заново.
    pub changed: bool,
    /// Участок инсоляции и теней на глобусе.
    pub site: Option<SiteEdit>,
    /// Расчёт по «OK» для «Моих меток», забирает окно глобуса.
    pub saved: Option<Saved>,
    /// Горизонт участка теней: карта на момент строится по нему.
    horizon: Option<Arc<Horizon>>,
    /// Момент теней, секунды UTC: правый край шкалы времени или часы.
    moment: f64,
}

fn sun_note(lang: Lang, h: f64) -> String {
    format!("{} · CHMv2 · WRI / Meta · CC BY 4.0",
        trf(lang, "Crowns within 150 m of each node are opaque above {h} m.", &[("h", &h.to_string())]))
}

impl Calc {
    pub fn new(kind: Kind, lat: f64, lon: f64, place: String, now_unix: f64) -> Self {
        let today = civil_from_days((now_unix / insolation::DAY).floor() as i64);
        let site = match kind {
            Kind::Viewshed => None,
            Kind::Insolation => Some(SiteEdit::new(lat, lon, INSOLATION_SIDE, INSOLATION_MOST)),
            Kind::Shadows => Some(SiteEdit::new(lat, lon, SHADOWS_SIDE, SHADOWS_MOST)),
        };
        Self {
            kind,
            open: true,
            point: (lat, lon),
            place,
            observer: 2.0,
            target: 0.0,
            radius_km: 10.0,
            radio: false,
            frequency: 900.0,
            trees: false,
            clearance: 0.0,
            scenarios: [None,None],
            scenario_key: String::new(),
            active_design:true,
            planned: true,
            include_buildings: true,
            first: today,
            last: today,
            status: String::new(),
            job: None,
            layer: None,
            changed: false,
            site,
            saved: None,
            horizon: None,
            moment: now_unix,
        }
    }

    /// Момент теней: правый край шкалы времени или часы компьютера.
    /// Карта на момент строится заново без загрузки высот, `at` модуля.
    pub fn set_moment(&mut self, lang: Lang, moment: f64) {
        if self.kind != Kind::Shadows || !moment.is_finite() {
            return;
        }
        let moved = (moment - self.moment).abs() >= MOMENT_STEP;
        self.moment = moment;
        if moved && let Some(h) = self.horizon.clone() {
            self.show_shadows(lang, &h);
        }
    }

    /// Карта теней горизонта h на момент окна и строка итога.
    fn show_shadows(&mut self, lang: Lang, h: &Arc<Horizon>) {
        let result = h.at(self.moment);
        self.status = if result.elevation <= 0.0 {
            tr(lang, "The sun is below the horizon, the whole area is in shadow.").to_string()
        } else {
            trf(lang, "Sun on {share} of the area, the sun is {elevation}° above the horizon. The grid step is {step} m.", &[("share", &format!("{:.0}%", 100.0 * result.share())), ("elevation", &format!("{:.1}", result.elevation)), ("step", &format!("{:.0}", h.cell))])
        };
        if let Some(c) = &h.crowns {
            self.status.push_str(&format!(" {} {}", tr(lang, "Purple indicates crown shadows."), sun_note(lang, c.clearance)));
        }
        self.layer = Some(Layer::Shadows(Arc::new(result)));
        self.changed = true;
    }

    /// Новая точка в открытом окне: участок - квадрат у неё, слой
    /// остаётся до «Построить».
    pub fn set_point(&mut self, lat: f64, lon: f64, place: String) {
        self.point = (lat, lon);
        if self.kind==Kind::Viewshed { self.site = None; }
        self.place = place;
        self.status.clear();
        self.open = true;
        if let Some(s) = &mut self.site {
            s.move_to(lat, lon);
        }
    }

    /// Идёт расчёт.
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// Участок окна на глобусе, пока окно открыто.
    pub fn site_edit(&mut self) -> Option<&mut SiteEdit> {
        if self.open { self.site.as_mut() } else { None }
    }

    pub fn set_radio(&mut self, on: bool) {
        self.radio = on;
    }

    fn build(&mut self, lang: Lang, now: f64, shapes: &[scene::features::Shape]) {
        let (keys, a, b, lat, lon, radius_m, ring) = match self.kind {
            Kind::Viewshed => {
                let (lat, lon) = self.point;
                let mut radius_m = self.radius_km * 1000.0;
                let mut ring = None;
                if let Some(editor) = &self.site {
                    if let Some(msg) = editor.problem(lang) { self.status = msg; return; }
                    radius_m = editor.site.ring.iter().map(|&(y,x)|
                        viewshed::distance_bearing(lat,lon,y,x,viewshed::EARTH_RADIUS).0
                    ).fold(10.,f64::max);
                    if radius_m > 100000. {
                        self.status=tr(lang,"Site beyond 100 km from point.").into();
                        return;
                    }
                    ring = Some(editor.site.ring.clone());
                }
                let cell = radius_m / if self.radio { viewshed::RADIO_STEPS } else { viewshed::STEPS } as f64;
                (viewshed::height_tiles(lat, lon, radius_m, cell, viewshed::EARTH_RADIUS, terrain::MAX_LEVEL).1, self.observer, self.target, lat, lon, radius_m, ring)
            }
            Kind::Insolation | Kind::Shadows => {
                let Some(site) = &self.site else {
                    return;
                };
                if let Some(problem) = site.problem(lang) {
                    self.status = problem;
                    return;
                }
                // Круг, накрывающий участок, как у модуля.
                let (lat, lon) = site.site.centre();
                let radius_m = site.site.reach().max(100.0);
                let (cell, margin, _) = insolation::layout(radius_m);
                let keys = viewshed::height_tiles(lat, lon, margin as f64 * cell + radius_m, cell, viewshed::EARTH_RADIUS, terrain::MAX_LEVEL).1;
                (keys, day_start(self.first), day_start(self.last), lat, lon, radius_m, Some(site.site.ring.clone()))
            }
        };
        let frequency = (self.kind == Kind::Viewshed && self.radio).then_some(self.frequency);
        let (building_keys, mut roofs) = if frequency.is_some() && self.include_buildings {
            let Some(keys) = viewshed::radio_building_tiles(lat, lon, radius_m) else {
                self.status = tr(lang, "Reduce the radius to load the building tiles.").into();
                return;
            };
            (keys, Some(viewshed::RadioRoofs::new(lat, lon, radius_m)))
        } else {
            (Vec::new(), None)
        };
        if self.planned {
            let reach = if self.kind==Kind::Viewshed {radius_m} else {
                let (cell, margin, _) = insolation::layout(radius_m);
                radius_m + cell * margin as f64
            };
            for s in shapes.iter().filter(|s| !s.model.is_empty() && s.extrude) {
                let grid=roofs.get_or_insert_with(||viewshed::RadioRoofs::new(lat,lon,reach));
                if s.model.starts_with("wall|") {
                    for pair in s.points.windows(2) {grid.wall(pair[0],pair[1],s.height);}
                    continue;
                }
                let Some(geo)=scene::features::geometry(s) else{continue;};
                let mesh=crate::tool::solid::geometry(s,geo,&|ys,_|vec![0.;ys.len()]);
                let Some(z)=mesh.alts else{continue;};
                for ids in mesh.triangles.as_chunks::<3>().0{
                    grid.triangle(std::array::from_fn(|i|{
                        let k=ids[i] as usize;
                        (mesh.ring[k].0,mesh.ring[k].1,z[k])
                    }));
                }
            }
        }
        let trees = if self.trees && crate::canopy::available() {
            let buffer = if self.kind==Kind::Viewshed {0.} else {insolation::TREE_REACH+3.};
            let Some(area) = crate::canopy::area(lat, lon, radius_m + buffer) else {
                self.status = tr(lang, "Reduce the CHMv2 radius. Limit 100 blocks up to 85° latitude.").into();
                return;
            };
            Some((Default::default(), area, self.clearance))
        } else { None };
        let key=format!("{lat:?}|{lon:?}|{radius_m:?}|{a:?}|{b:?}|{frequency:?}|{ring:?}|{}|{}|{}",self.include_buildings,self.trees,self.clearance);
        if key!=self.scenario_key {
            self.scenarios=[None,None];
            self.scenario_key=key;
        }
        self.active_design=self.planned;
        self.scenarios[usize::from(self.active_design)]=None;
        self.job = Some(Job { trees, lat, lon, radius_m, keys, started: now, missing: false, stage: Stage::Heights, a, b, ring, frequency, building_keys, roofs });
    }

    fn capture(&mut self) {
        if let Some(layer)=self.layer.clone(){
            self.scenarios[usize::from(self.active_design)]=Some(Scenario{
                layer,note:self.status.clone(),horizon:self.horizon.clone(),
            });
        }
    }

    pub fn wanted_buildings(&self) -> &[TileKey] {
        self.job.as_ref().map_or(&[], |j| &j.building_keys)
    }

    pub fn add_radio_buildings(&mut self, key: TileKey, bytes: Option<&[u8]>) {
        let Some(job) = &mut self.job else { return; };
        let Some(i) = job.building_keys.iter().position(|&k| k == key) else { return; };
        if let Some(data) = bytes {
            let Ok(parsed) = data::buildings::footprints(key, data) else { return; };
            if let (Some(grid), Some(fp)) = (&mut job.roofs, parsed) {
                grid.add(&fp);
            }
        }
        job.building_keys.swap_remove(i);
    }

    /// Готовый слой - расчётом для «Моих меток», `_viewshed_done`
    /// и `_insolation_done` модуля.
    fn save(&mut self, lang: Lang) {
        let Some(layer) = &self.layer else {
            return;
        };
        let stamp = clock_now();
        let (title, ring, result) = match layer {
            Layer::Viewshed(v) => {
                let (grid, values) = viewshed::raster(v, viewshed::EARTH_RADIUS);
                let rgba = values
                    .iter()
                    .map(|v| match *v {
                        1 => paint(viewshed::VISIBLE, viewshed::OPACITY),
                        0 => paint(viewshed::HIDDEN, viewshed::OPACITY),
                        2 => paint(viewshed::FRESNEL, viewshed::OPACITY),
                        3 => paint(viewshed::CANOPY, viewshed::OPACITY),
                        _ => [0; 4],
                    })
                    .collect();
                let tiff = data::geotiff::write_byte(&grid, &values).unwrap_or_default();
                let radio = v.radio.is_some();
                let title = if radio { "Radio visibility" } else { "Viewshed" };
                let name = trf(lang, if radio { "Radio visibility {time}" } else { "Viewshed {time}" }, &[("time", &analysis::clock(stamp))]);
                let [hr, hg, hb] = viewshed::HIDDEN;
                let [vr, vg, vb] = viewshed::VISIBLE;
                let mut classes = vec![(0.0, [hr, hg, hb, 255], tr(lang, "Hidden").to_string()), (1.0, [vr, vg, vb, 255], tr(lang, "Visible").to_string())];
                if radio {
                    let [r,g,b] = viewshed::FRESNEL;
                    classes.push((2.0, [r,g,b,255], tr(lang, "Fresnel obstruction").to_string()));
                }
                if values.contains(&3) {
                    let [r,g,b] = viewshed::CANOPY;
                    classes.push((3.0, [r,g,b,255], tr(lang, "Possible CHMv2 crown overlap").to_string()));
                }
                let look = analysis::Look::Classes(classes);
                (tr(lang, title), v.ring.clone().unwrap_or_else(||circle(v.lat, v.lon, v.radius_m)), ResultLayer { name, grid, rgba, tiff, stem: "viewshed".into(), summary: String::new(), look: Some((look, viewshed::OPACITY)) })
            }
            Layer::Insolation(r) => {
                let (grid, hours) = r.raster(insolation::EARTH_RADIUS);
                let top = r.top();
                let rgba = hours.iter().map(|h| if h.is_finite() { paint(stop_color((h / top).clamp(0.0, 1.0)), insolation::OPACITY) } else { [0; 4] }).collect();
                let tiff = data::geotiff::write_float(&grid, &hours).unwrap_or_default();
                let name = trf(lang, "Insolation {time}, h per day", &[("time", &analysis::clock(stamp))]);
                let summary = analysis::stats_text(lang, tr(lang, "Sun hours"), &hours, tr(lang, " h"));
                let look = analysis::ramp_of(&insolation::STOPS, 0.0, top);
                (tr(lang, "Insolation"), r.ring.clone().unwrap_or_default(), ResultLayer { name, grid, rgba, tiff, stem: "insolation".into(), summary, look: Some((look, insolation::OPACITY)) })
            }
            Layer::Shadows(s) => {
                let (grid, values) = s.raster();
                let rgba = values
                    .iter()
                    .map(|v| match *v {
                        shadows::SUN => shadows::SUN_RGBA,
                        shadows::CROWN => shadows::CROWN_RGBA,
                        shadows::SHADE => shadows::SHADE_RGBA,
                        _ => [0; 4],
                    })
                    .collect();
                let tiff = data::geotiff::write_byte(&grid, &values).unwrap_or_default();
                let name = trf(lang, "Shadows {moment} UTC", &[("moment", &moment_text(s.moment))]);
                let mut classes = vec![(f64::from(shadows::SHADE), shadows::SHADE_RGBA, tr(lang, "Shade").to_string()), (f64::from(shadows::SUN), shadows::SUN_RGBA, tr(lang, "Sun").to_string())];
                if s.shade.is_some() {
                    classes.push((f64::from(shadows::CROWN), shadows::CROWN_RGBA, tr(lang, "Crown shadow").to_string()));
                }
                let look = analysis::Look::Classes(classes);
                (tr(lang, "Shadows"), s.horizon.ring.clone().unwrap_or_default(), ResultLayer { name, grid, rgba, tiff, stem: "shadows".into(), summary: String::new(), look: Some((look, 1.0)) })
            }
        };
        self.saved = Some(Saved { title: title.to_string(), ring, layers: vec![result], extra: Vec::new(), session: None });
    }

    /// Убрать слой и расчёт.
    fn clear(&mut self) {
        self.scenarios=[None,None];
        self.job = None;
        self.horizon = None;
        if self.layer.take().is_some() {
            self.changed = true;
        }
        self.status.clear();
    }

    /// Шаг расчёта. has - есть ли тайл высот, heights - настоящие высоты
    /// точек. Возвращает тайлы высот, которых ждёт расчёт.
    pub fn step(&mut self, lang: Lang, now: f64, has: &dyn Fn(TileKey) -> bool, heights: viewshed::Heights, request: &dyn Fn(u64) -> Box<dyn net::Request>) -> Vec<TileKey> {
        let Some(job) = &mut self.job else {
            return Vec::new();
        };
        let started = web_time::Instant::now();
        if let Some((tiles, keys, _)) = &mut job.trees {
            let loading = tiles.blocks.len() != keys.len();
            tiles.load(keys, request);
            if loading && tiles.blocks.len() == keys.len() {
                job.started = now;
            }
            if tiles.busy() && now - job.started < 90. {
                self.status = format!("CHMv2  {} / {}", tiles.blocks.len(), keys.len());
                return Vec::new();
            }
            if tiles.blocks.len() != keys.len() {
                self.job = None;
                self.status = tr(lang, "Incomplete CHMv2 coverage. Calculation stopped.").into();
                return Vec::new();
            }
        }
        match &mut job.stage {
            Stage::Heights => {
                let missing: Vec<TileKey> = job.keys.iter().copied().filter(|k| !has(*k)).collect();
                if !missing.is_empty() && now - job.started < WAIT {
                    let done = (job.keys.len() - missing.len()).to_string();
                    self.status = trf(lang, "Loading heights: {done} of {total}", &[("done", &done), ("total", &job.keys.len().to_string())]);
                    return missing;
                }
                if !job.building_keys.is_empty() && now - job.started < WAIT {
                    self.status = tr(lang, "Loading building tiles…").into();
                    return Vec::new();
                }
                job.missing = !missing.is_empty();
                match self.kind {
                    Kind::Viewshed => {
                        let params = viewshed::Params { observer: job.a, target: job.b, ..viewshed::Params::default() };
                        let cell = job.radius_m / viewshed::STEPS as f64;
                        let sample = |points: &[(f64, f64)]| points.iter().map(|&(y,x)| {
                            job.trees.as_ref().and_then(|(tiles,_,_)| tiles.under(y,x)).map_or(f64::NAN, |(h,_)| f64::from(h))
                        }).collect();
                        let canopy = job.trees.as_ref().map(|(_,_,low)| (&sample as viewshed::Heights, *low));
                        let result = if let Some(mhz) = job.frequency {
                            let tops = |points: &[(f64, f64)]| job.roofs.as_ref().map_or_else(
                                || vec![0.0; points.len()], |r| r.heights(points));
                            viewshed::radio_with_canopy(job.lat, job.lon, job.radius_m, heights, Some(&tops), &params, mhz, canopy)
                        } else {
                            viewshed::optical_with_roofs(job.lat, job.lon, job.radius_m, cell, heights, &params, canopy, job.roofs.as_ref())
                        };
                        let ring = job.ring.take();
                        let base = job.trees.as_ref().map(|(_,_,h)| *h);
                        let incomplete_buildings = !job.building_keys.is_empty();
                        let missing = job.missing;
                        self.job = None;
                        match result {
                            Some(mut r) => {
                                r.ring = ring;
                                let shares = r.shares_in_site();
                                if r.ring.is_some() && shares.is_none() {
                                    self.layer=None;
                                    self.status=tr(lang,"No grid points in the area.").into();
                                    return vec![];
                                }
                                let share = format!("{:.0}%", 100.0 * shares.map_or_else(||r.share(),|s|s.0));
                                let step = format!("{:.1}", r.step);
                                self.status = trf(lang, "{share} of the site is visible. Grid step: {step} m.", &[("share", &share), ("step", &step)]);
                                if missing {
                                    self.status = format!("{} {}", self.status, tr(lang, "Not all heights are loaded, the computation used less detailed ones."));
                                }
                                if r.radio.is_some() {
                                    self.status.push(' ');
                                    self.status.push_str(tr(lang, "Green: clear zone. Yellow: Fresnel obstruction. Red: blocked line."));
                                }
                                if let Some(h) = base {
                                    self.status.push_str(&format!(" {} {h} m · CHMv2 · WRI / Meta · CC BY 4.0", tr(lang, "Purple: possible overlap above the assumed crown base.")));
                                }
                                if let Some(mask) = &r.crowns {
                                    let seen: f64 = r.visible.iter().zip(mask).enumerate()
                                        .filter(|(_, (visible, blocked))| **visible && !**blocked)
                                        .map(|(i, _)| (1 + i % r.steps) as f64).sum();
                                    let share = shares.map_or_else(||200.0 * seen / (r.steps * (r.steps + 1) * r.rays) as f64, |s|100.*s.1);
                                    self.status.push(' ');
                                    self.status.push_str(&trf(lang, "Visible without crown overlap: {share}.", &[("share", &format!("{share:.1}%"))]));
                                }
                                if incomplete_buildings {
                                    self.status.push(' ');
                                    self.status.push_str(tr(lang, "Some building tiles did not load."));
                                }
                                self.status = format!("{} {}", self.status, analysis::built_text(lang, clock_now()));
                                self.layer = Some(Layer::Viewshed(Arc::new(r)));
                                self.capture();
                            }
                            None => {
                                self.status = tr(lang, "This body has no heights.").to_string();
                                self.layer = None;
                            }
                        }
                        self.changed = true;
                    }
                    Kind::Insolation | Kind::Shadows => {
                        let points = insolation::grid_points(job.lat, job.lon, job.radius_m, insolation::EARTH_RADIUS);
                        job.stage = Stage::Nodes { heights: Vec::with_capacity(points.len()), points };
                    }
                }
            }
            Stage::Nodes { points, heights: got } => {
                while got.len() < points.len() && started.elapsed().as_secs_f64() < BUDGET * 2.0 {
                    let end = (got.len() + HEIGHT_CHUNK).min(points.len());
                    let part = points.get(got.len()..end).unwrap_or(&[]);
                    let mut sample = heights(part);
                    if let Some(grid) = &job.roofs {
                        for (z,h) in sample.iter_mut().zip(grid.heights(part)) { *z += h; }
                    }
                    got.extend(sample);
                    if got.len() < end {
                        // Высот вернулось меньше точек: расчёт невозможен.
                        self.job = None;
                        self.status = tr(lang, "This body has no heights.").to_string();
                        return Vec::new();
                    }
                }
                if got.len() < points.len() {
                    let share = format!("{:.0}%", 100.0 * got.len() as f64 / points.len().max(1) as f64);
                    self.status = trf(lang, "Heights of the grid nodes: {share}", &[("share", &share)]);
                    return Vec::new();
                }
                let work = match self.kind {
                    Kind::Shadows => insolation::Work::horizon(job.lat, job.lon, job.radius_m, got, insolation::EARTH_RADIUS),
                    _ => insolation::Work::new(job.lat, job.lon, job.radius_m, got, job.a, job.b, insolation::EARTH_RADIUS),
                };
                match work {
                    Some(mut w) => {
                        if let Some((tiles, _, low)) = &job.trees {
                            let sample = |points: &[(f64, f64)]| points.iter().map(|&(y,x)|
                                tiles.under(y,x).map_or(f64::NAN, |(h,_)| f64::from(h))).collect();
                            w.crowns = insolation::CrownShade::new(job.lat, job.lon, job.radius_m, got, &sample, *low);
                            if w.crowns.is_none() {
                                self.job = None;
                                self.status = tr(lang, "Incomplete CHMv2 coverage. Calculation stopped.").into();
                                return Vec::new();
                            }
                        }
                        job.stage = Stage::Work(Box::new(w));
                    }
                    None => {
                        self.job = None;
                        self.status = tr(lang, "This body has no heights.").to_string();
                    }
                }
            }
            Stage::Work(work) => {
                let mut share = 0.0;
                let mut done = false;
                while started.elapsed().as_secs_f64() < BUDGET {
                    match work.step() {
                        insolation::Step::Going(s) => share = s,
                        insolation::Step::Done => {
                            done = true;
                            break;
                        }
                    }
                }
                if !done {
                    let text = if self.kind == Kind::Shadows { "Computing the horizon: {share}" } else { "Computing insolation: {share}" };
                    self.status = trf(lang, text, &[("share", &format!("{:.0}%", 100.0 * share))]);
                    return Vec::new();
                }
                let missing = job.missing;
                let ring = job.ring.take();
                let clearance = work.crowns.as_ref().map(|c| c.clearance);
                if self.kind == Kind::Shadows {
                    let (lat, lon, radius_m) = (job.lat, job.lon, job.radius_m);
                    let horizon = self.job.take().and_then(|j| match j.stage {
                        Stage::Work(w) => Horizon::from_work(*w, lat, lon, radius_m, insolation::EARTH_RADIUS, ring),
                        _ => None,
                    });
                    if let Some(h) = horizon.map(Arc::new) {
                        self.horizon = Some(h.clone());
                        self.show_shadows(lang, &h);
                        self.capture();
                        if missing {
                            self.status = format!("{} {}", self.status, tr(lang, "Not all heights are loaded, the computation used less detailed ones."));
                        }
                        self.status = format!("{} {}", self.status, analysis::built_text(lang, clock_now()));
                    }
                    return Vec::new();
                }
                let result = self.job.take().and_then(|j| match j.stage {
                    Stage::Work(w) => w.into_result(),
                    _ => None,
                });
                if let Some(mut r) = result {
                    r.ring = ring;
                    let low = r.hours.iter().copied().fold(f64::INFINITY, f64::min);
                    let high = r.hours.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    self.status = trf(
                        lang,
                        "Over {days} days direct sun shines from {low} to {high} h per day. The grid step is {step} m.",
                        &[("days", &r.days.to_string()), ("low", &format!("{low:.1}")), ("high", &format!("{high:.1}")), ("step", &format!("{:.0}", r.cell))],
                    );
                    let summary = analysis::stats_text(lang, tr(lang, "Sun hours"), &r.hours, tr(lang, " h"));
                    if !summary.is_empty() {
                        self.status = format!("{} {summary}", self.status);
                    }
                    if missing {
                        self.status = format!("{} {}", self.status, tr(lang, "Not all heights are loaded, the computation used less detailed ones."));
                    }
                    self.status = format!("{} {}", self.status, analysis::built_text(lang, clock_now()));
                    if let Some(low) = clearance {
                        self.status.push_str(&format!(" {}", sun_note(lang, low)));
                    }
                    self.layer = Some(Layer::Insolation(Arc::new(r)));
                    self.capture();
                    self.changed = true;
                }
            }
        }
        Vec::new()
    }

    /// Окно. now - секунды кадра для начала расчёта.
    pub fn show(&mut self, ctx: &egui::Context, lang: Lang, now: f64, shapes: &[scene::features::Shape]) {
        if !self.open {
            return;
        }
        if let Some(text) = self.site.as_mut().and_then(|s| s.shared_note(lang)) {
            self.status = text.to_string();
        }
        let mut open = true;
        let mut pressed = None;
        let title = match self.kind {
            Kind::Viewshed if self.radio => tr(lang, "Radio visibility"),
            Kind::Viewshed => tr(lang, "Viewshed from a point"),
            Kind::Insolation => tr(lang, "Insolation"),
            Kind::Shadows => tr(lang, "Shadows"),
        };
        egui::Window::new(title).id(egui::Id::unique(("planetx-calc", self.kind as u8))).open(&mut open).collapsible(false).resizable(false).min_width(360.0).show(ctx, |ui| {
            egui::Grid::new(("planetx-calc-form", self.kind as u8)).num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label(tr(lang, "Point"));
                ui.label(&self.place);
                ui.end_row();
                match self.kind {
                    Kind::Viewshed => {
                        ui.label(tr(lang, "Observer height"));
                        ui.add(egui::DragValue::new(&mut self.observer).range(0.0..=10000.0).speed(0.5).fixed_decimals(1).suffix(tr(lang, " m")))
                            .on_hover_text(tr(lang, "Height of the eye or mast above the terrain at the point. A higher value sees farther and fewer places stay hidden behind the terrain."));
                        ui.end_row();
                        ui.label(tr(lang, "Target height"));
                        ui.add(egui::DragValue::new(&mut self.target).range(0.0..=10000.0).speed(0.5).fixed_decimals(1).suffix(tr(lang, " m")))
                            .on_hover_text(tr(lang, "Height above the terrain of what has to be seen, for example a mast or a building. At zero the ground itself is checked."));
                        ui.end_row();
                        ui.label(tr(lang,"Polygon"));
                        let mut polygon = self.site.is_some();
                        if ui.checkbox(&mut polygon,"").changed() {
                            self.site = polygon.then(||SiteEdit::new(self.point.0,self.point.1,1.,200.));
                        }
                        ui.end_row();
                        if let Some(site) = &mut self.site {
                            ui.label(tr(lang,"Area|site"));
                            site.row(ui,lang);
                            ui.end_row();
                        } else {
                        ui.label(tr(lang, "Radius"));
                        ui.add(egui::DragValue::new(&mut self.radius_km).range(0.1..=100.0).speed(0.1).fixed_decimals(1).suffix(tr(lang, " km")))
                            .on_hover_text(tr(lang, "Radius of the computed circle. A larger radius gives a coarser step, the step is about one five-hundredth of the radius."));
                        ui.end_row();
                        }
                        ui.label(tr(lang, "Radio visibility"));
                        ui.checkbox(&mut self.radio, "");
                        ui.end_row();
                        if self.radio {
                            ui.label(tr(lang, "Frequency"));
                            ui.add(egui::DragValue::new(&mut self.frequency).range(30.0..=100000.0).speed(1.0).suffix(tr(lang, " MHz")));
                            ui.end_row();
                            ui.label(tr(lang, "Wavelength"));
                            ui.label(format!("{:.4}{}", viewshed::LIGHT_MHZ / self.frequency, tr(lang, " m")));
                            ui.end_row();
                            ui.label(tr(lang, "Include OpenFreeMap buildings"));
                            ui.checkbox(&mut self.include_buildings, "");
                            ui.end_row();
                        }
                    }
                    Kind::Insolation => {
                        ui.label(tr(lang, "First day"));
                        if date_edit(ui, &mut self.first).on_hover_text(tr(lang, "The first day of the period. The result is the mean number of hours of direct sunlight per day over the period.")).changed() && self.last < self.first {
                            self.last = self.first;
                        }
                        ui.end_row();
                        ui.label(tr(lang, "Last day"));
                        if date_edit(ui, &mut self.last).on_hover_text(tr(lang, "The last day of the period, inclusive. A long period is computed over 15 evenly spaced days.")).changed() && self.first > self.last {
                            self.first = self.last;
                        }
                        ui.end_row();
                        if let Some(site) = &mut self.site {
                            ui.label(tr(lang, "Area|site"));
                            site.row(ui, lang);
                            ui.end_row();
                        }
                    }
                    Kind::Shadows => {
                        ui.label(tr(lang, "Moment"));
                        ui.label(trf(lang, "{moment} UTC", &[("moment", &moment_text(self.moment))])).on_hover_text(tr(
                            lang,
                            "The moment is the right handle of the time slider, without the slider - the computer clock. After «Build» the shadows follow the slider: move the handle or start the playback.",
                        ));
                        ui.end_row();
                        if let Some(site) = &mut self.site {
                            ui.label(tr(lang, "Area|site"));
                            site.row(ui, lang);
                            ui.end_row();
                        }
                    }
                }
                ui.label(tr(lang, "After construction (design objects)"));
                ui.checkbox(&mut self.planned, "");
                ui.end_row();
                if crate::canopy::available() {
                    ui.label(tr(lang, "Check CHMv2 crowns on bare terrain"));
                    ui.checkbox(&mut self.trees, "");
                    ui.end_row();
                }
                if self.trees {
                    ui.label(tr(lang, "Assumed crown base"));
                    ui.add(egui::DragValue::new(&mut self.clearance).range(0.0..=100.0).speed(0.1).suffix(tr(lang, " m")));
                    ui.end_row();
                }
            });
            ui.add_space(4.0);
            let hint = self.site.as_ref().and_then(|s| s.hint(lang));
            ui.add(egui::Label::new(hint.unwrap_or(&self.status)).wrap());
            ui.add_space(4.0);
            if self.job.is_none() && self.scenarios.iter().all(Option::is_some) {
                ui.horizontal(|ui|{
                    ui.label(if self.active_design {tr(lang,"After construction")}else{tr(lang,"Before construction")});
                    if ui.button(tr(lang,"Show other scenario")).clicked()
                        && let Some(other)=&self.scenarios[usize::from(!self.active_design)] {
                        self.active_design = !self.active_design;
                        self.planned=self.active_design;
                        self.layer=Some(other.layer.clone());
                        self.status.clone_from(&other.note);
                        self.horizon.clone_from(&other.horizon);
                        if let Some(h)=self.horizon.clone(){self.show_shadows(lang,&h);}
                        self.changed=true;
                    }
                });
            }
            let build_tip = match self.kind {
                Kind::Viewshed => tr(lang, "What is seen from the point in the circle - a layer on the globe."),
                Kind::Insolation => tr(lang, "Hours of direct sun per day in the area - a layer on the globe. Mountain shadows are taken from a distance of at least half the area and at least 5 km."),
                Kind::Shadows => tr(lang, "Where it is shadow and where sun at the moment of the time slider - by the terrain, the shadows follow the slider. Mountain shadows are taken from a distance of at least half the area and at least 5 km."),
            };
            pressed = analysis::buttons(ui, lang, self.layer.is_some() && self.job.is_none(), build_tip);
        });
        match pressed {
            Some(Button::Build) => self.build(lang, now, shapes),
            Some(Button::Ok) => {
                self.save(lang);
                self.clear();
                self.open = false;
            }
            Some(Button::Cancel) => {
                self.clear();
                self.open = false;
            }
            None => {}
        }
        // Крестик - как «Отмена», `reject` модуля.
        if !open {
            self.clear();
            self.open = false;
        }
        // Участок сменился: прежний слой построен не по нему.
        if let Some(site) = &mut self.site
            && std::mem::take(&mut site.changed)
            && self.job.is_none()
            && self.layer.is_some()
        {
            self.status = tr(lang, "The area has changed. Press «Build» to compute it again.").to_string();
        }
        if self.job.is_some() {
            ctx.request_repaint();
        }
    }
}

/// Поле даты: день, месяц, год. Возвращает ответ последнего поля
/// с отметкой изменения любого.
pub fn date_edit(ui: &mut egui::Ui, date: &mut (i64, u32, u32)) -> egui::Response {
    ui.horizontal(|ui| {
        let (mut year, mut month, mut day) = *date;
        let a = ui.add(egui::DragValue::new(&mut day).range(1..=31).custom_formatter(|v, _| format!("{v:02}")));
        ui.label(".");
        let b = ui.add(egui::DragValue::new(&mut month).range(1..=12).custom_formatter(|v, _| format!("{v:02}")));
        ui.label(".");
        let mut c = ui.add(egui::DragValue::new(&mut year).range(1950..=2050));
        day = day.min(month_days(year, month));
        if a.changed() || b.changed() || c.changed() {
            *date = (year, month, day);
            c.mark_changed();
        }
        c
    })
    .inner
}

/// Суток в месяце.
fn month_days(year: i64, month: u32) -> u32 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Номер суток от 1970-01-01 по дате, алгоритм Хиннанта.
pub fn days_from_civil(date: (i64, u32, u32)) -> i64 {
    let (y, m, d) = date;
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Дата по номеру суток от 1970-01-01.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

/// Начало суток даты, секунды UTC.
fn day_start(date: (i64, u32, u32)) -> f64 {
    days_from_civil(date) as f64 * insolation::DAY
}

/// Дата и время UTC момента unix «ДД.ММ.ГГГГ ЧЧ:ММ», `moment_text` модуля.
pub fn moment_text(unix: f64) -> String {
    let (y, m, d) = civil_from_days((unix / insolation::DAY).floor() as i64);
    format!("{d:02}.{m:02}.{y} {}", analysis::clock(unix).get(..5).unwrap_or_default())
}

/// Часы компьютера, секунды UTC.
pub fn clock_now() -> f64 {
    web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// Цвет без премножения с непрозрачностью opacity, для картинки
/// в «Моих метках».
fn paint(rgb: [u8; 3], opacity: f64) -> [u8; 4] {
    [rgb[0], rgb[1], rgb[2], (opacity * 255.0).round() as u8]
}

/// Круг radius_m метров вокруг точки - CIRCLE_POINTS вершин, контур
/// расчёта видимости, как у модуля.
fn circle(lat: f64, lon: f64, radius_m: f64) -> Vec<(f64, f64)> {
    let reach = radius_m / data::site::METERS_PER_DEGREE;
    let scale = lat.to_radians().cos().max(0.01);
    (0..CIRCLE_POINTS)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / CIRCLE_POINTS as f64;
            (lat + reach * a.cos(), lon + reach * a.sin() / scale)
        })
        .collect()
}

/// Широты строк и долготы столбцов центров пикселей тайла.
pub fn tile_axes(key: TileKey) -> (Vec<f64>, Vec<f64>) {
    let (z, x, y) = key;
    let n = f64::from(1u32 << z.min(30));
    let lats = (0..SIZE).map(|r| (std::f64::consts::PI * (1.0 - 2.0 * (f64::from(y) + (r as f64 + 0.5) / SIZE as f64) / n)).sinh().atan().to_degrees()).collect();
    let lons = (0..SIZE).map(|c| (f64::from(x) + (c as f64 + 0.5) / SIZE as f64) / n * 360.0 - 180.0).collect();
    (lats, lons)
}

/// Картинка тайлов слоя. Тайл вне рамки круга - None без расчёта.
pub fn painter(layer: &Layer) -> crate::vector::Painter {
    let layer = layer.clone();
    let (lat, lon, radius_m) = match &layer {
        Layer::Viewshed(v) => (v.lat, v.lon, v.radius_m),
        Layer::Insolation(r) => (r.lat, r.lon, r.radius_m),
        Layer::Shadows(s) => (s.horizon.lat, s.horizon.lon, s.horizon.radius_m),
    };
    let (south, north, west, east) = viewshed::circle_box(lat, lon, radius_m, viewshed::EARTH_RADIUS);
    Arc::new(move |key: TileKey| {
        let (lats, lons) = tile_axes(key);
        let (top, bottom) = (lats.first().copied()?, lats.last().copied()?);
        let (left, right) = (lons.first().copied()?, lons.last().copied()?);
        if bottom > north || top < south || left > east || right < west {
            return None;
        }
        let points: Vec<(f64, f64)> = lats.iter().flat_map(|&la| lons.iter().map(move |&lo| (la, lo))).collect();
        let pixels = match &layer {
            Layer::Viewshed(v) => viewshed::tile_rgba(v, &points, viewshed::EARTH_RADIUS),
            Layer::Insolation(r) => insolation::tile_rgba(r, &points, insolation::EARTH_RADIUS),
            Layer::Shadows(s) => shadows::tile_rgba(s, &points, insolation::EARTH_RADIUS),
        };
        pixels.iter().any(|p| p[3] > 0).then(|| pixels.concat())
    })
}

/// Шкала инсоляции на глобусе: часы прямого света в сутки от 0 до top.
/// Шкала лежит в слое окон: открытые окна анализа её накрывают, а не она их.
pub fn legend(ctx: &egui::Context, lang: Lang, top: f64, at: egui::Pos2) {
    egui::Area::new(egui::Id::unique("planetx-insolation-legend")).order(egui::Order::Middle).fixed_pos(at).interactable(false).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.label(tr(lang, "Direct sun, h per day"));
            let (rect, _) = ui.allocate_exact_size(egui::vec2(180.0, 12.0), egui::Sense::hover());
            let painter = ui.painter();
            let steps = 60;
            for i in 0..steps {
                let share = (i as f64 + 0.5) / f64::from(steps);
                let rgb = stop_color(share);
                let x0 = rect.left() + rect.width() * i as f32 / steps as f32;
                let x1 = rect.left() + rect.width() * (i + 1) as f32 / steps as f32;
                painter.rect_filled(egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2(x1 + 0.5, rect.bottom())), 0.0, egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
            }
            ui.horizontal(|ui| {
                ui.set_width(180.0);
                let text = |share: f64| format!("{}", (share * top * 10.0).round() / 10.0);
                ui.label(text(0.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(text(1.0));
                    ui.centered_and_justified(|ui| ui.label(text(0.5)));
                });
            });
        });
    });
}

/// Цвет шкалы `insolation::STOPS` на доле share.
fn stop_color(share: f64) -> [u8; 3] {
    let stops = insolation::STOPS;
    let mut out = stops.last().map_or([0; 3], |s| s.1);
    for w in stops.windows(2) {
        let (a, b) = (w[0], w[1]);
        if share <= b.0 {
            let t = ((share - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
            for (c, slot) in out.iter_mut().enumerate() {
                *slot = (f64::from(a.1[c]) + t * (f64::from(b.1[c]) - f64::from(a.1[c]))).round() as u8;
            }
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_days_round_trip() {
        assert_eq!(days_from_civil((1970, 1, 1)), 0);
        assert_eq!(days_from_civil((2026, 10, 24)), 20750);
        assert_eq!(civil_from_days(20750), (2026, 10, 24));
        assert_eq!(civil_from_days(days_from_civil((2024, 2, 29))), (2024, 2, 29));
    }

    #[test]
    fn insolation_with_area_paints_its_tile() {
        let flat = |p: &[(f64, f64)]| vec![0.0; p.len()];
        let day = days_from_civil((2026, 6, 21)) as f64 * insolation::DAY;
        let result = insolation::compute(58.0, 56.25, 1000.0, &flat, day, day, insolation::EARTH_RADIUS);
        assert!(result.is_some());
        let Some(mut r) = result else { return };
        r.ring = Some(data::site::square_ring(58.0, 56.25, 1500.0));
        let p = painter(&Layer::Insolation(Arc::new(r)));
        // Тайл уровня 14 с точкой.
        let z = 14u32;
        let n = f64::from(1u32 << z);
        let x = ((56.25 + 180.0) / 360.0 * n) as u32;
        let y = ((1.0 - 58.0f64.to_radians().tan().asinh() / std::f64::consts::PI) / 2.0 * n) as u32;
        let tile = p((z, x, y));
        assert!(tile.is_some_and(|t| t.chunks(4).any(|px| px[3] > 0)));
    }

    #[test]
    fn polygon_masks_both_modes() {
        let mut v = Viewshed { lat: 0., lon: 0., radius_m: 100., step: 10., rays: 4, steps: 10,
            visible: vec![true; 40], radio: None, crowns: None,
            ring: Some(vec![(0.,0.0001),(0.0003,0.0006),(-0.0003,0.0006)]) };
        let points=[(0.,0.),(0.,0.0004)];
        assert_eq!(v.classes(&points,viewshed::EARTH_RADIUS),[255,1]);
        v.radio=Some(vec![2;40]);
        assert_eq!(v.classes(&points,viewshed::EARTH_RADIUS),[255,2]);
        assert_eq!(v.shares_in_site(),Some((1.,1.)));
    }

    #[test]
    fn painter_skips_far_tiles() {
        let v = Viewshed { lat: 59.0, lon: 30.0, radius_m: 1000.0, step: 2.0, rays: 4, steps: 2, visible: vec![true; 8], radio: None, crowns: None, ring: None };
        let p = painter(&Layer::Viewshed(Arc::new(v)));
        // Тайл уровня 2 у Австралии далеко от круга.
        assert!(p((2, 3, 2)).is_none());
    }
}
