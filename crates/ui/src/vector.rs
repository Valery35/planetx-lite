// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Векторная основа OpenFreeMap: группы раздела «Слои», линии поверх
//! снимка и классы подписей, как `geo_tree` в `ui/panel.py` и наложение
//! `net/overlay.py` модуля.
//!
//! Векторные тайлы те же, что у подписей, и идут через тот же загрузчик.
//! Тайл разбирается один раз при приходе. Картинки линий тайлов кадра
//! рисуются с пределом времени на кадр: на странице нет потоков, а долгая
//! пауза кадра под Wayland закрывала окно программы.
//!
//! В ту же картинку тайла под линиями ложатся карты картинками
//! (crate::maps): своя картинка наложения у тайла одна, как картинка
//! стопки слоёв _overlay_stack модуля.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use data::lines::{self, Group};
use data::contours;
use data::linesets::{self, Line};
use data::rastermaps;
use data::places::Kind;
use crate::maps::Kind as MapKind;
use globe_core::lod::TileKey;

/// Строка группы векторной основы, `VECTOR_GROUPS` модуля.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Row {
    Borders,
    Places,
    WaterNames,
    Roads,
    RoadRefs,
    Railways,
    Airports,
    Rivers,
    Water,
    Peaks,
    Parks,
}

impl Row {
    pub const ALL: [Row; 11] = [
        Row::Borders,
        Row::Places,
        Row::WaterNames,
        Row::Roads,
        Row::RoadRefs,
        Row::Railways,
        Row::Airports,
        Row::Rivers,
        Row::Water,
        Row::Peaks,
        Row::Parks,
    ];

    /// Ключ строки в настройках, как у модуля.
    pub fn key(self) -> &'static str {
        match self {
            Row::Borders => "borders",
            Row::Places => "places",
            Row::WaterNames => "water_names",
            Row::Roads => "roads",
            Row::RoadRefs => "road_refs",
            Row::Railways => "railways",
            Row::Airports => "airports",
            Row::Rivers => "rivers",
            Row::Water => "water",
            Row::Peaks => "peaks",
            Row::Parks => "parks",
        }
    }

    pub fn from_key(key: &str) -> Option<Row> {
        Row::ALL.into_iter().find(|r| r.key() == key)
    }

    /// Группа линий строки.
    pub fn lines(self) -> Option<Group> {
        match self {
            Row::Borders => Some(Group::Borders),
            Row::Roads => Some(Group::Roads),
            Row::Railways => Some(Group::Railways),
            Row::Airports => Some(Group::Airports),
            Row::Rivers => Some(Group::Rivers),
            Row::Water => Some(Group::Water),
            Row::Parks => Some(Group::Parks),
            _ => None,
        }
    }

    /// Классы подписей строки, `LABEL_KINDS` модуля.
    pub fn kinds(self) -> &'static [Kind] {
        match self {
            Row::Places => &[Kind::Country, Kind::Capital, Kind::City, Kind::State, Kind::Town, Kind::Village, Kind::Suburb],
            Row::WaterNames => &[Kind::Water, Kind::River],
            Row::Peaks => &[Kind::Peak],
            Row::RoadRefs => &[Kind::RoadRef],
            Row::Parks => &[Kind::Park],
            Row::Airports => &[Kind::Airport],
            _ => &[],
        }
    }
}

/// Строка группы: строка, название, подсказка.
pub type TreeRow = (Row, &'static str, &'static str);
/// Группа: название, подсказка, строки.
pub type TreeGroup = (&'static str, &'static str, &'static [TreeRow]);

/// Группы раздела «Слои»: название, подсказка и строки - название
/// и подсказка, `geo_tree` модуля. Тексты - ключи перевода.
pub const TREE: [TreeGroup; 3] = [
    (
        "Borders and names",
        "Borders of countries and regions, rivers and lakes, labels on the globe.",
        &[
            (Row::Borders, "Borders", "Borders of countries bright yellow, borders of regions thin white. Sea borders are not drawn."),
            (Row::Places, "Settlements", "Names of countries, regions, cities, towns and villages. Smaller places appear when zooming in."),
            (Row::WaterNames, "Water names", "Names of seas, lakes and reservoirs, in light blue italics."),
            // Реки и водоёмы - в границах и названиях, решение автора
            // от 26 октября 2026 года, по умолчанию выключены.
            (Row::Rivers, "Rivers", "Narrow rivers as blue lines. They appear from about 600 m per pixel."),
            (Row::Water, "Lakes and reservoirs", "Shores of lakes, reservoirs and wide rivers outlined in blue. Reservoirs are cut into pieces in the data, and the outline runs along the cuts too."),
        ],
    ),
    (
        "Transport",
        "Roads, their numbers, railways and airports.",
        &[
            (Row::Roads, "Roads", "Motorways yellow, main roads light yellow, the rest thin white. Over a city the roads cover the basemap with a dense mesh."),
            (Row::RoadRefs, "Road numbers", "Plates with numbers of motorways and main roads. They are labelled from a height below 1000 km."),
            (Row::Railways, "Railways", "A light line with a dark dash. They disappear together with motorways when zooming out. Station and access tracks are not drawn."),
            (Row::Airports, "Airports", "Names of airports with a square icon, runways when zooming in. They are labelled from a height below 1000 km."),
        ],
    ),
    (
        "Nature",
        "Peaks and protected areas.",
        &[
            (Row::Peaks, "Peaks", "Peaks and volcanoes with their height in metres, a triangle icon. They are labelled from a height below 400 km."),
            (Row::Parks, "Reserves and national parks", "Nature reserves, national parks and wildlife refuges, a green outline and a name. Names are seen below 3000 km, the outline together with motorways."),
        ],
    ),
];

/// Строки по умолчанию: границы и населённые пункты, как у модуля
/// (`base.py`).
pub const DEFAULT: [Row; 2] = [Row::Borders, Row::Places];

/// Разобранных векторных тайлов в памяти не больше стольких.
const KEEP_TILES: usize = 3000;

/// Локальные слои можно показать, пока границы из сети ещё в пути.
struct Drawn {
    uploaded: bool,
    waiting_for_base: bool,
}

/// Векторная основа: включённые строки, разобранные тайлы и картинки
/// линий тайлов глобуса.
pub struct VectorBase {
    /// Включённые строки.
    pub rows: BTreeSet<Row>,
    /// Группы раздела «Слои», которые видны: в них что-то включено или
    /// было включено до «Убрать с глобуса», как у модуля.
    pub seen: BTreeSet<usize>,
    tiles: HashMap<TileKey, Arc<lines::Tile>>,
    /// Пришедшие, ещё не разобранные тайлы: разбор идёт в бюджете кадра,
    /// как подготовка картинок в пуле потоков у модуля.
    raw: HashMap<TileKey, Arc<Vec<u8>>>,
    drawn: HashMap<TileKey, Drawn>,
    /// Картинки в работе у рабочих потоков.
    pending: HashSet<TileKey>,
    /// Готовые картинки, которые ждут загрузки в видеокарту.
    ready: Vec<Done>,
    /// Номер набора групп: ответ потока под прежние группы отбрасывается.
    generation: u64,
    /// Карты под линиями снизу вверх: ключ строки и вид.
    maps: Vec<(&'static str, MapKind)>,
    /// Непрозрачность карт по ключу, без записи - 1.
    opacity: HashMap<&'static str, f32>,
    /// Тайлы карт: пришедшие и уже раскрашенные.
    rasters: HashMap<(&'static str, TileKey), Raster>,
    /// Картинки горизонталей по тайлам уровней до `contours::LEVEL`.
    contour_pics: HashMap<TileKey, Option<Picture>>,
    /// Уровень тайла высот горизонталей тайла, решённый при первом
    /// запросе, как `ContourSource.levels` модуля.
    contour_levels: HashMap<TileKey, u32>,
    /// Цифры подписей горизонталей.
    glyphs: Option<Arc<contours::Glyphs>>,
    /// Наборы линий слоёв каталога над картами, под линиями основы.
    sets: Vec<Arc<Vec<Line>>>,
    /// Слои расчёта над картами: картинка тайла считается по готовому
    /// результату без сети, как `ResultTiles` модуля.
    painters: Vec<(&'static str, Painter)>,
    #[cfg(not(target_arch = "wasm32"))]
    pool: Option<Pool>,
}

/// Картинка тайла глобуса по результату расчёта: RGBA 256 × 256
/// с премноженной альфой или None - тайл вне результата.
pub type Painter = Arc<dyn Fn(TileKey) -> Option<Vec<u8>> + Send + Sync>;

/// Тайл карты: пришедший RGBA или картинка слоя, None - рисовать нечего.
#[derive(Clone)]
enum Raster {
    Raw(Arc<Vec<u8>>),
    Ready(Option<Arc<Vec<u8>>>),
}

/// Тайл карты для тайла глобуса key: свой или предок на глубшем уровне
/// карты, глубина и клетка доли.
fn raster_of(key: TileKey, max_level: u32) -> (TileKey, u32, (u32, u32)) {
    let (z, x, y) = key;
    let depth = z.saturating_sub(max_level);
    let cells = 1u32 << depth.min(31);
    ((z - depth, x >> depth, y >> depth), depth, (x % cells, y % cells))
}

/// Векторный тайл для задания: ещё байты или уже разобранный.
enum Source {
    Raw(Arc<Vec<u8>>),
    Tile(Arc<lines::Tile>),
}

/// Задание рабочего потока: картинка тайла key из тайлов sources.
struct Job {
    waiting_for_base: bool,
    generation: u64,
    key: TileKey,
    groups: HashSet<Group>,
    sources: Vec<(TileKey, Source)>,
    /// Карты снизу вверх: ключ, вид, тайл карты, глубина, клетка, тайл.
    maps: Vec<MapPart>,
    /// Наборы линий слоёв каталога.
    sets: Vec<Arc<Vec<Line>>>,
    /// Слои расчёта.
    painters: Vec<Painter>,
}

/// Картинка слоя RGBA 256 × 256 с премноженной альфой.
type Picture = Arc<Vec<u8>>;
/// Клетка доли предка: столбец и строка.
type Cell = (u32, u32);
/// Раскрашенный тайл карты: (ключ карты, тайл) и картинка.
type Painted = ((&'static str, TileKey), Option<Picture>);

/// Карта в задании: ключ, вид, тайл карты, глубина и клетка доли, тайл.
struct MapPart {
    id: &'static str,
    kind: MapKind,
    source: TileKey,
    depth: u32,
    cell: Cell,
    raster: Raster,
    /// Горизонтали: тайл картинки и соседи тайла высот.
    contour: Option<ContourPart>,
    /// Непрозрачность карты.
    opacity: f32,
}

/// Задание горизонталей: тайл картинки, тайл высот, пришедшие соседи
/// тайла высот, цифры подписей, цвета.
struct ContourPart {
    key: TileKey,
    around: Vec<(TileKey, Arc<Vec<u8>>)>,
    glyphs: Option<Arc<contours::Glyphs>>,
    palette: contours::Palette,
}

/// Готовая картинка и разобранные по дороге тайлы.
struct Done {
    waiting_for_base: bool,
    /// Поколение набора групп. На странице работа идёт без потоков
    /// и устаревших результатов не бывает.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    generation: u64,
    key: TileKey,
    decoded: Vec<(TileKey, Arc<lines::Tile>)>,
    /// Раскрашенные по дороге тайлы карт.
    painted: Vec<Painted>,
    /// Картинки горизонталей по тайлам.
    contours: Vec<(TileKey, Option<Picture>)>,
    picture: Option<Vec<u8>>,
}

/// Разобрать и нарисовать задание.
fn work(job: Job) -> Done {
    let mut decoded = Vec::new();
    let mut tiles: HashMap<TileKey, Arc<lines::Tile>> = HashMap::new();
    for (k, s) in job.sources {
        let tile = match s {
            Source::Tile(t) => t,
            Source::Raw(bytes) => {
                let t = Arc::new(lines::decode(&bytes, &job.groups).unwrap_or_default());
                decoded.push((k, t.clone()));
                t
            }
        };
        tiles.insert(k, tile);
    }
    let top = if job.groups.is_empty() { None } else { lines::draw(job.key, &|k| tiles.get(&k).cloned(), &job.groups) };
    let refs: Vec<&[Line]> = job.sets.iter().map(|s| s.as_slice()).collect();
    let middle = if refs.is_empty() { None } else { linesets::draw(job.key, &refs) };
    let computed: Vec<Vec<u8>> = job.painters.iter().filter_map(|p| p(job.key)).filter(|r| r.len() == (lines::TILE_SIZE * lines::TILE_SIZE * 4) as usize).collect();
    if job.maps.is_empty() && middle.is_none() && computed.is_empty() {
        return Done { waiting_for_base: job.waiting_for_base, generation: job.generation, key: job.key, decoded, painted: Vec::new(), contours: Vec::new(), picture: top };
    }
    let mut painted = Vec::new();
    let mut drawn_contours = Vec::new();
    let mut layers: Vec<(Picture, u32, Cell, f32)> = Vec::new();
    for MapPart { id, kind, source, depth, cell, raster, contour, opacity } in job.maps {
        let ready = match (raster, contour) {
            (Raster::Ready(r), _) => r,
            (Raster::Raw(rgba), Some(c)) => {
                let r = contour_picture(&rgba, source, &c).map(Arc::new);
                drawn_contours.push((c.key, r.clone()));
                r
            }
            (Raster::Raw(rgba), None) => {
                let r = kind.picture(&rgba, source).map(Arc::new);
                painted.push(((id, source), r.clone()));
                r
            }
        };
        if let Some(r) = ready {
            layers.push((r, depth, cell, opacity));
        }
    }
    let mut pieces: Vec<rastermaps::Piece<'_>> = layers.iter().map(|(r, depth, cell, opacity)| rastermaps::Piece { rgba: r, depth: *depth, cell: *cell, opacity: *opacity }).collect();
    for r in &computed {
        pieces.push(rastermaps::Piece { rgba: r, depth: 0, cell: (0, 0), opacity: 1.0 });
    }
    for t in [&middle, &top].into_iter().flatten() {
        pieces.push(rastermaps::Piece { rgba: t, depth: 0, cell: (0, 0), opacity: 1.0 });
    }
    let picture = rastermaps::compose(&pieces);
    Done { waiting_for_base: job.waiting_for_base, generation: job.generation, key: job.key, decoded, painted, contours: drawn_contours, picture }
}

/// Картинка горизонталей тайла c.key по тайлу высот source в записи
/// Terrarium, как `contours_prepare` модуля: глубже уровня тайла высот -
/// сглаженный предок, пересчитанный кубически, соседи - пришедшие тайлы.
fn contour_picture(rgba: &[u8], source: TileKey, c: &ContourPart) -> Option<Vec<u8>> {
    let mut heights = contours::terrarium(rgba);
    if c.key.0 > source.0 {
        let around: HashMap<TileKey, &Arc<Vec<u8>>> = c.around.iter().map(|(k, v)| (*k, v)).collect();
        let neighbor = |k: TileKey| around.get(&k).map(|v| contours::terrarium(v));
        heights = contours::upsample(&heights, source, c.key, Some(&neighbor), true);
    }
    let out = contours::contour_rgba(&heights, c.key.0, c.key.2, globe_core::ellipsoid::EARTH.a, None, c.glyphs.as_deref(), c.palette, true);
    out.as_chunks::<4>().0.iter().any(|p| p[3] > 0).then_some(out)
}

/// Заданий у рабочих потоков сразу, как `MAX_JOBS` наложения модуля.
pub const MAX_JOBS: usize = 6;
/// Картинок в видеокарту за кадр: в ускоренном туре готовых приходило
/// много сразу, и кадр затягивался на их загрузке.
pub const UPLOADS: usize = 4;
/// Рабочих потоков линий.
#[cfg(not(target_arch = "wasm32"))]
const THREADS: usize = 2;

/// Рабочие потоки: как потоки QGIS, в которых модуль рисует картинки
/// наложения, главный поток получает готовое.
#[cfg(not(target_arch = "wasm32"))]
struct Pool {
    jobs: std::sync::mpsc::Sender<Job>,
    done: std::sync::mpsc::Receiver<Done>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Pool {
    fn new() -> Option<Self> {
        let (jobs, rx) = std::sync::mpsc::channel::<Job>();
        let (tx, done) = std::sync::mpsc::channel::<Done>();
        let rx = Arc::new(std::sync::Mutex::new(rx));
        for n in 0..THREADS {
            let (rx, tx) = (rx.clone(), tx.clone());
            std::thread::Builder::new()
                .name(format!("planetx-lines-{n}"))
                .spawn(move || {
                    loop {
                        let job = match rx.lock() {
                            Ok(r) => r.recv(),
                            Err(_) => return,
                        };
                        let Ok(job) = job else {
                            return;
                        };
                        if tx.send(work(job)).is_err() {
                            return;
                        }
                    }
                })
                .ok()?;
        }
        Some(Self { jobs, done })
    }
}

impl Default for VectorBase {
    fn default() -> Self {
        Self::new(DEFAULT.into_iter().collect())
    }
}

impl VectorBase {
    pub fn new(rows: BTreeSet<Row>) -> Self {
        let mut out = Self { rows: BTreeSet::new(), seen: BTreeSet::new(), tiles: HashMap::new(),
            raw: HashMap::new(),
            drawn: HashMap::new(),
            pending: HashSet::new(),
            ready: Vec::new(),
            generation: 0,
            maps: Vec::new(),
            opacity: HashMap::new(),
            rasters: HashMap::new(),
            contour_pics: HashMap::new(),
            contour_levels: HashMap::new(),
            glyphs: None,
            sets: Vec::new(),
            painters: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            pool: Pool::new(),
        };
        out.set_rows(rows);
        out
    }

    /// Новые включённые строки. Картинки линий рисуются заново.
    /// Возвращает, сменились ли группы линий.
    pub fn set_rows(&mut self, rows: BTreeSet<Row>) -> bool {
        let before = self.line_groups();
        self.rows = rows;
        for (n, (_, _, group)) in TREE.iter().enumerate() {
            if group.iter().any(|(r, _, _)| self.rows.contains(r)) {
                self.seen.insert(n);
            }
        }
        let changed = before != self.line_groups();
        if changed {
            // Тайлы разобраны под прежние группы: запрашиваются заново,
            // их отдаёт кэш загрузчика.
            self.drawn.clear();
            self.tiles.clear();
            self.raw.clear();
            self.pending.clear();
            self.ready.clear();
            self.generation += 1;
        }
        changed
    }

    /// Группы линий включённых строк.
    pub fn line_groups(&self) -> HashSet<Group> {
        self.rows.iter().filter_map(|r| r.lines()).collect()
    }

    /// Классы подписей включённых строк.
    pub fn label_kinds(&self) -> HashSet<Kind> {
        self.rows.iter().flat_map(|r| r.kinds().iter().copied()).collect()
    }

    /// Цвета карты id в точках (широта, долгота) с премноженной альфой,
    /// как их рисует глобус: по самому подробному готовому тайлу карты
    /// у точки. Нет тайла - прозрачно. Так строка карты витрины ложится
    /// картинкой рамки вида в «Мои слои».
    pub fn sample_map(&self, id: &str, points: &[(f64, f64)]) -> Vec<[u8; 4]> {
        let mut levels: Vec<u32> = self.rasters.iter().filter(|((k, _), r)| *k == id && matches!(r, Raster::Ready(Some(_)))).map(|((_, key), _)| key.0).collect();
        levels.sort_unstable_by(|a, b| b.cmp(a));
        levels.dedup();
        let side = lines::TILE_SIZE as usize;
        points
            .iter()
            .map(|&(lat, lon)| {
                let (u, v) = mercator_share(lat, lon);
                levels
                    .iter()
                    .find_map(|&z| {
                        let n = f64::from(1u32 << z.min(30));
                        let (fx, fy) = (u * n, v * n);
                        let key = (z, (fx.floor() as u32).min((n as u32).saturating_sub(1)), (fy.floor() as u32).min((n as u32).saturating_sub(1)));
                        let Some(Raster::Ready(Some(rgba))) = self.rasters.get(&(id, key)) else {
                            return None;
                        };
                        let col = (((fx - fx.floor()) * side as f64) as usize).min(side - 1);
                        let row = (((fy - fy.floor()) * side as f64) as usize).min(side - 1);
                        let at = (row * side + col) * 4;
                        rgba.get(at..at + 4).map(|p| [p[0], p[1], p[2], p[3]])
                    })
                    .unwrap_or([0; 4])
            })
            .collect()
    }

    /// Горизонтали включены: меню глобуса предлагает горизонтали вида
    /// слоем, как пункт модуля при включённых горизонталях.
    pub fn contours_on(&self) -> bool {
        self.maps.iter().any(|(_, k)| matches!(k, MapKind::Contours(_)))
    }

    /// Новые карты под линиями снизу вверх. Картинки тайлов рисуются
    /// заново, разобранные векторные тайлы остаются. Возвращает, сменился
    /// ли набор.
    pub fn set_maps(&mut self, maps: Vec<(&'static str, MapKind)>) -> bool {
        if maps == self.maps {
            return false;
        }
        let keep: HashSet<&'static str> = maps.iter().map(|(k, _)| *k).collect();
        self.rasters.retain(|(k, _), _| keep.contains(k));
        self.contour_pics.clear();
        self.maps = maps;
        self.drawn.clear();
        self.pending.clear();
        self.ready.clear();
        self.generation += 1;
        true
    }

    /// Новые наборы линий слоёв каталога. Картинки тайлов рисуются
    /// заново. Возвращает, сменился ли набор.
    pub fn set_line_sets(&mut self, sets: Vec<Arc<Vec<Line>>>) -> bool {
        if sets.len() == self.sets.len() && sets.iter().zip(&self.sets).all(|(a, b)| Arc::ptr_eq(a, b)) {
            return false;
        }
        self.sets = sets;
        self.drawn.clear();
        self.pending.clear();
        self.ready.clear();
        self.generation += 1;
        true
    }

    /// Новые слои расчёта. Картинки тайлов рисуются заново. Возвращает,
    /// сменился ли набор.
    pub fn set_painters(&mut self, painters: Vec<(&'static str, Painter)>) -> bool {
        let same = painters.len() == self.painters.len() && painters.iter().zip(&self.painters).all(|(a, b)| a.0 == b.0 && Arc::ptr_eq(&a.1, &b.1));
        if same {
            return false;
        }
        self.painters = painters;
        self.drawn.clear();
        self.pending.clear();
        self.ready.clear();
        self.generation += 1;
        true
    }

    /// Цифры подписей горизонталей.
    pub fn set_glyphs(&mut self, glyphs: Arc<contours::Glyphs>) {
        self.glyphs = Some(glyphs);
    }

    /// Тайл высот горизонталей тайла pkey: уровень решён при первом
    /// запросе (note_contour_levels), без решения - уровень съёмки.
    fn contour_source(&self, pkey: TileKey) -> TileKey {
        let level = self.contour_levels.get(&pkey).copied().unwrap_or(contours::SOURCE_LEVEL.min(pkey.0));
        contours::ancestor(pkey, level)
    }

    /// Решить уровень тайла высот горизонталей тайлов кадра draw, как
    /// `ContourSource.level_of` модуля. sea - наибольшая высота под тайлом
    /// по тайлу уровня `contours::SEA_LEVEL` и мельче, если он есть.
    pub fn note_contour_levels(&mut self, draw: &[TileKey], sea: &dyn Fn(TileKey) -> Option<f64>) {
        if !self.maps.iter().any(|(_, k)| matches!(k, MapKind::Contours(_))) {
            return;
        }
        for key in draw {
            let (pkey, _, _) = raster_of(*key, contours::LEVEL);
            self.contour_levels.entry(pkey).or_insert_with(|| contours::source_level(pkey, sea(pkey), contours::SOURCE_LEVEL));
        }
        if self.contour_levels.len() > KEEP_TILES {
            self.contour_levels.clear();
        }
    }

    /// Карты под линиями с видом, как они на глобусе.
    pub fn map_list(&self) -> &[(&'static str, MapKind)] {
        &self.maps
    }

    /// Непрозрачность карты id, `active_opacity` модуля. Сменилась -
    /// картинки тайлов собираются заново.
    pub fn set_opacity(&mut self, id: &'static str, opacity: f32) -> bool {
        let value = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 1.0 };
        if (self.opacity_of(id) - value).abs() < 1e-3 {
            return false;
        }
        self.opacity.insert(id, value);
        self.drawn.clear();
        self.generation += 1;
        true
    }

    /// Непрозрачность карты id.
    pub fn opacity_of(&self, id: &str) -> f32 {
        self.opacity.get(id).copied().unwrap_or(1.0)
    }

    /// Ключи карт под линиями.
    pub fn map_keys(&self) -> Vec<&'static str> {
        self.maps.iter().map(|(k, _)| *k).collect()
    }

    /// Есть что рисовать: линии или карты.
    fn active(&self) -> bool {
        !self.maps.is_empty() || !self.sets.is_empty() || !self.painters.is_empty() || !self.line_groups().is_empty()
    }

    /// Тайлы карт, нужные картинкам тайлов кадра draw: ключ карты, тайл,
    /// приоритет.
    pub fn maps_wanted(&self, draw: &[TileKey]) -> Vec<(&'static str, TileKey, f64)> {
        let mut out = Vec::new();
        let mut seen: HashSet<(&'static str, TileKey)> = HashSet::new();
        for key in draw {
            if self.complete(key) {
                continue;
            }
            for (id, kind) in &self.maps {
                if let MapKind::Contours(_) = kind {
                    let (pkey, _, _) = raster_of(*key, contours::LEVEL);
                    if self.contour_pics.contains_key(&pkey) {
                        continue;
                    }
                    let source = self.contour_source(pkey);
                    // Сам тайл высот, за ним - его соседи для шва.
                    for (n, near) in std::iter::once(source).chain(neighbours(source)).enumerate() {
                        if !self.rasters.contains_key(&(*id, near)) && seen.insert((*id, near)) {
                            out.push((*id, near, 50.0 - f64::from(near.0) - if n == 0 { 0.0 } else { 0.5 }));
                        }
                    }
                    continue;
                }
                // Мельче первого уровня карты и вне охвата службы тайлы не просятся.
                if !kind.wants(*key) {
                    continue;
                }
                let (source, _, _) = raster_of(*key, kind.max_level());
                if !self.rasters.contains_key(&(*id, source)) && seen.insert((*id, source)) {
                    out.push((*id, source, 50.0 - f64::from(source.0)));
                }
            }
        }
        out
    }

    /// Пришедший тайл карты id: RGBA 256 × 256 или None - тайла нет.
    pub fn add_map(&mut self, id: &'static str, key: TileKey, rgba: Option<Vec<u8>>) {
        if !self.maps.iter().any(|(k, _)| *k == id) {
            return;
        }
        let raster = match rgba {
            Some(r) if r.len() == (lines::TILE_SIZE * lines::TILE_SIZE * 4) as usize => Raster::Raw(Arc::new(r)),
            _ => Raster::Ready(None),
        };
        self.rasters.insert((id, key), raster);
    }

    /// Векторные тайлы, нужные картинкам линий тайлов кадра draw.
    pub fn wanted(&self, draw: &[TileKey]) -> Vec<(TileKey, f64)> {
        let groups = self.line_groups();
        if groups.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<(TileKey, f64)> = Vec::new();
        let mut seen: HashSet<TileKey> = HashSet::new();
        for key in draw {
            if self.complete(key) {
                continue;
            }
            for source in lines::sources(*key, &groups) {
                if !self.tiles.contains_key(&source) && !self.raw.contains_key(&source) && seen.insert(source) {
                    out.push((source, 50.0 - f64::from(source.0)));
                }
            }
        }
        out
    }

    /// Пришедший векторный тайл: байты общие с подписями, None - тайла
    /// нет или он не векторный, он пуст и снова не просится.
    pub fn add(&mut self, key: TileKey, bytes: Option<Arc<Vec<u8>>>) {
        match bytes {
            Some(b) => {
                self.raw.insert(key, b);
            }
            None => {
                self.tiles.insert(key, Arc::new(lines::Tile::default()));
            }
        }
    }
    /// Нарисовать картинки линий тайлов кадра draw, пока не вышло время
    /// budget в секундах, и положить их в видеокарту. Картинка,
    /// вытесненная видеокартой, рисуется снова.
    pub fn step(&mut self, draw: &[TileKey], budget: f64, globe: &mut render::Globe) {
        let groups = self.line_groups();
        self.drawn.retain(|k, tile| !tile.uploaded || globe.has_overlay(*k));
        if !self.active() {
            return;
        }
        let start = web_time::Instant::now();
        // Готовое от рабочих потоков.
        #[cfg(not(target_arch = "wasm32"))]
        let (threaded, dones): (bool, Vec<Done>) = match &self.pool {
            Some(pool) => {
                self.ready.extend(pool.done.try_iter());
                let n = self.ready.len().min(UPLOADS);
                (true, self.ready.drain(..n).collect())
            }
            None => (false, Vec::new()),
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            for done in dones {
                self.pending.remove(&done.key);
                if done.generation != self.generation {
                    continue;
                }
                for (k, t) in done.decoded {
                    self.raw.remove(&k);
                    self.tiles.insert(k, t);
                }
                for (k, r) in done.painted {
                    self.rasters.insert(k, Raster::Ready(r));
                }
                self.contour_pics.extend(done.contours);
                self.finish(globe, done.key, done.picture, done.waiting_for_base);
            }
        }
        #[cfg(target_arch = "wasm32")]
        let threaded = false;
        for key in draw {
            if self.complete(key) || self.pending.contains(key) {
                continue;
            }
            let mut sources = job_sources(*key, &groups);
            let waiting_for_base = !sources.iter().all(|s| self.tiles.contains_key(s) || self.raw.contains_key(s));
            if waiting_for_base {
                if self.sets.is_empty() || self.drawn.contains_key(key) {
                    continue;
                }
                sources.clear();
            }
            let mut maps = Vec::with_capacity(self.maps.len());
            for (id, kind) in &self.maps {
                if let MapKind::Contours(palette) = kind {
                    let (pkey, depth, cell) = raster_of(*key, contours::LEVEL);
                    let source = self.contour_source(pkey);
                    if let Some(pic) = self.contour_pics.get(&pkey) {
                        maps.push(MapPart { id, kind: *kind, source, depth, cell, raster: Raster::Ready(pic.clone()), contour: None, opacity: self.opacity_of(id) });
                    } else if let Some(r) = self.rasters.get(&(*id, source)) {
                        let around = neighbours(source)
                            .filter_map(|k| match self.rasters.get(&(*id, k)) {
                                Some(Raster::Raw(b)) => Some((k, b.clone())),
                                _ => None,
                            })
                            .collect();
                        let contour = Some(ContourPart { key: pkey, around, glyphs: self.glyphs.clone(), palette: *palette });
                        maps.push(MapPart { id, kind: *kind, source, depth, cell, raster: r.clone(), contour, opacity: self.opacity_of(id) });
                    }
                    continue;
                }
                if !kind.wants(*key) {
                    continue;
                }
                let (source, depth, cell) = raster_of(*key, kind.max_level());
                if let Some(r) = self.rasters.get(&(*id, source)) {
                    maps.push(MapPart { id, kind: *kind, source, depth, cell, raster: r.clone(), contour: None, opacity: self.opacity_of(id) });
                }
            }
            // Карты мельче своего первого уровня и вне охвата в тайле не нужны.
            if maps.len() < self.maps.iter().filter(|(_, k)| k.wants(*key)).count() {
                continue;
            }
            let job = Job {
                waiting_for_base,
                maps,
                sets: self.sets.clone(),
                painters: self.painters.iter().map(|(_, p)| p.clone()).collect(),
                generation: self.generation,
                key: *key,
                groups: if waiting_for_base { HashSet::new() } else { groups.clone() },
                sources: sources
                    .iter()
                    .filter_map(|s| match (self.tiles.get(s), self.raw.get(s)) {
                        (Some(t), _) => Some((*s, Source::Tile(t.clone()))),
                        (None, Some(b)) => Some((*s, Source::Raw(b.clone()))),
                        _ => None,
                    })
                    .collect(),
            };
            if threaded {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(pool) = &self.pool {
                    if self.pending.len() >= MAX_JOBS {
                        break;
                    }
                    if pool.jobs.send(job).is_ok() {
                        self.pending.insert(*key);
                    }
                }
                continue;
            }
            // Без потоков, на странице, - в бюджете кадра.
            let done = work(job);
            for (k, t) in done.decoded {
                self.raw.remove(&k);
                self.tiles.insert(k, t);
            }
            for (k, r) in done.painted {
                self.rasters.insert(k, Raster::Ready(r));
            }
            self.contour_pics.extend(done.contours);
            self.finish(globe, done.key, done.picture, done.waiting_for_base);
            if start.elapsed().as_secs_f64() > budget {
                break;
            }
        }
        if self.tiles.len() > KEEP_TILES {
            let keep: HashSet<TileKey> = draw.iter().flat_map(|k| lines::sources(*k, &groups)).collect();
            self.tiles.retain(|k, _| keep.contains(k));
            self.raw.retain(|k, _| keep.contains(k));
        }
        if self.contour_pics.len() > KEEP_TILES {
            let keep: HashSet<TileKey> = draw.iter().map(|k| raster_of(*k, contours::LEVEL).0).collect();
            self.contour_pics.retain(|k, _| keep.contains(k));
        }
        if self.rasters.len() > KEEP_TILES {
            let keep: HashSet<(&'static str, TileKey)> =
                draw.iter().flat_map(|k| self.maps.iter().map(|(id, kind)| (*id, raster_of(*k, kind.max_level()).0))).collect();
            self.rasters.retain(|k, _| keep.contains(k));
        }
    }

    /// Картинка тайла готова: в видеокарту, если на ней что-то есть.
    fn finish(&mut self, globe: &mut render::Globe, key: TileKey, picture: Option<Vec<u8>>, waiting_for_base: bool) {
        if let Some(rgba) = &picture {
            globe.set_overlay(key, lines::TILE_SIZE, lines::TILE_SIZE, rgba);
        }
        self.drawn.insert(key, Drawn { uploaded: picture.is_some(), waiting_for_base });
    }

    fn complete(&self, key: &TileKey) -> bool {
        self.drawn.get(key).is_some_and(|tile| !tile.waiting_for_base)
    }

    /// Все картинки линий готовы для тайлов draw.
    pub fn ready(&self, draw: &[TileKey]) -> bool {
        !self.active() || draw.iter().all(|k| self.complete(k))
    }

    /// Строки и группы в текст настроек.
    pub fn to_text(&self) -> String {
        let rows: Vec<&str> = self.rows.iter().map(|r| r.key()).collect();
        let seen: Vec<String> = self.seen.iter().map(usize::to_string).collect();
        format!("{};{}", rows.join(","), seen.join(","))
    }

    /// Строки и группы из текста настроек, чужое пропускается.
    pub fn from_text(text: &str) -> Self {
        let (rows, seen) = text.split_once(';').unwrap_or((text, ""));
        let mut out = Self::new(rows.split(',').filter_map(Row::from_key).collect());
        out.seen.extend(seen.split(',').filter_map(|s| s.parse::<usize>().ok()).filter(|n| *n < TREE.len()));
        out
    }
}

/// Векторные тайлы, которых ждёт картинка тайла key. Без групп линий -
/// никаких: их тогда никто не просит ([`VectorBase::wanted`]), и карты,
/// линии слоёв и слои расчёта ждали бы вечно. Так было до 30 октября
/// 2026 года - при выключенной векторной основе предпросмотр уклона,
/// видимости и инсоляции не появлялся.
fn job_sources(key: TileKey, groups: &HashSet<Group>) -> Vec<TileKey> {
    if groups.is_empty() { Vec::new() } else { lines::sources(key, groups) }
}

/// Восемь соседей тайла key того же уровня, по долготе через край.
/// Цвет top поверх low, оба с премноженной альфой.
pub fn over(top: [u8; 4], low: [u8; 4]) -> [u8; 4] {
    let keep = 255 - u16::from(top[3]);
    std::array::from_fn(|i| (u16::from(top[i]) + (u16::from(low[i]) * keep + 127) / 255).min(255) as u8)
}

/// Доли Web Mercator (u слева направо, v сверху вниз) точки (широта,
/// долгота), долгота приводится к -180..180.
fn mercator_share(lat: f64, lon: f64) -> (f64, f64) {
    let lon = (lon + 180.0).rem_euclid(360.0) - 180.0;
    let lat = lat.clamp(-85.0511, 85.0511).to_radians();
    let u = (lon + 180.0) / 360.0;
    let v = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0;
    (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0))
}

fn neighbours(key: TileKey) -> impl Iterator<Item = TileKey> {
    let (z, x, y) = key;
    let n = 1i64 << z.min(30);
    (-1i64..=1).flat_map(move |dy| (-1i64..=1).map(move |dx| (dx, dy))).filter(|d| *d != (0, 0)).filter_map(move |(dx, dy)| {
        let yy = i64::from(y) + dy;
        (0..n).contains(&yy).then(|| (z, (i64::from(x) + dx).rem_euclid(n) as u32, yy as u32))
    })
}

#[cfg(test)]
mod tests {
    use super::{Row, VectorBase, job_sources};
    use data::places::Kind;

    /// Без групп линий картинка тайла не ждёт векторных тайлов: их никто
    /// не просит. Прежде ждала - и слои расчёта не появлялись.
    #[test]
    fn no_line_groups_wait_for_nothing() {
        let v = VectorBase::from_text(";0");
        assert!(v.line_groups().is_empty());
        assert!(v.wanted(&[(12, 3000, 1200)]).is_empty());
        assert!(job_sources((12, 3000, 1200), &v.line_groups()).is_empty());
        let w = VectorBase::default();
        assert!(!job_sources((12, 3000, 1200), &w.line_groups()).is_empty());
    }

    #[test]
    fn local_overlay_still_requests_the_missing_base() {
        let mut v = VectorBase::default();
        let tile = (8, 255, 55);
        v.drawn.insert(tile, super::Drawn { uploaded: true, waiting_for_base: true });
        assert!(!v.wanted(&[tile]).is_empty());
        assert!(!v.ready(&[tile]));
        v.drawn.insert(tile, super::Drawn { uploaded: true, waiting_for_base: false });
        assert!(v.wanted(&[tile]).is_empty());
        assert!(v.ready(&[tile]));
    }

    #[test]
    fn map_colours_come_from_the_deepest_ready_tile() {
        use super::{Raster, mercator_share};
        use std::sync::Arc;
        let mut v = VectorBase::default();
        let side = (data::lines::TILE_SIZE * data::lines::TILE_SIZE) as usize;
        // Тайл уровня 0 - весь мир синий, тайл уровня 1 с Пермью - красный.
        v.rasters.insert(("temperature", (0, 0, 0)), Raster::Ready(Some(Arc::new([0, 0, 200, 255].repeat(side)))));
        let (u, w) = mercator_share(58.0, 56.25);
        let key = (1, (u * 2.0) as u32, (w * 2.0) as u32);
        v.rasters.insert(("temperature", key), Raster::Ready(Some(Arc::new([200, 0, 0, 255].repeat(side)))));
        v.rasters.insert(("other", (0, 0, 0)), Raster::Ready(None));
        let got = v.sample_map("temperature", &[(58.0, 56.25), (-40.0, -120.0)]);
        assert_eq!(got, [[200, 0, 0, 255], [0, 0, 200, 255]]);
        // Карта без готовых тайлов - прозрачно.
        assert_eq!(v.sample_map("other", &[(58.0, 56.25)]), [[0; 4]]);
        // Долгота за 180 приводится к своей.
        assert_eq!(v.sample_map("temperature", &[(58.0, 56.25 + 360.0)]), [[200, 0, 0, 255]]);
        // Сведение: прозрачное сверху не закрывает нижнее, плотное закрывает.
        assert_eq!(super::over([0; 4], [10, 20, 30, 255]), [10, 20, 30, 255]);
        assert_eq!(super::over([200, 0, 0, 255], [10, 20, 30, 255]), [200, 0, 0, 255]);
        assert_eq!(super::over([100, 0, 0, 128], [0, 0, 200, 255]), [100, 0, 100, 255]);
    }

    #[test]
    fn defaults_and_text_round_trip() {
        let v = VectorBase::default();
        assert!(v.label_kinds().contains(&Kind::City));
        assert!(!v.label_kinds().contains(&Kind::RoadRef));
        assert_eq!(v.seen.iter().copied().collect::<Vec<_>>(), [0]);
        let mut w = VectorBase::default();
        w.set_rows([Row::Roads, Row::RoadRefs].into());
        let back = VectorBase::from_text(&w.to_text());
        assert_eq!(back.rows, w.rows);
        // Группа «Границы и названия» видна и после снятия флажков.
        assert_eq!(back.seen.iter().copied().collect::<Vec<_>>(), [0, 1]);
    }
}
