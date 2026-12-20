// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Слои точек и линий каталога: землетрясения USGS, вулканы GVP, пожары
//! FIRMS, активные разломы GEM, границы плит PB2002, подводные кабели OSM.
//! Перенос `_set_quakes`, `_place_quakes` (`ui/globe/earthdata.py`),
//! `_identify_quakes` (`ui/globe/identify.py`), `_identify_faults`,
//! `_identify_plates`, `_identify_cables` (`ui/globe/resources.py`)
//! и тех же частей вулканов и пожаров модуля.
//!
//! Сводка просится при включении строки, точки рисуются кругами
//! с тёмным ободком на рельефе, цвет и размер - по правилам слоя. Точки
//! вне промежутка шкалы времени не видны. Линии ложатся в картинку
//! наложения тайлов глобуса. Щелчок «Определить объекты» даёт ближайшие
//! точки и ближайшую линию группами окна «Объекты».

use std::sync::Arc;

use data::deposits::{self as deposit, Deposit};
use data::faults::{self, Fault};
use data::fires::{self, Fire};
use data::iscgem;
use data::linesets::Line;
use data::plants::{self, Plant};
use data::plates::{self, Boundary, Cable, Plate};
use data::quakes::{self, Quake};
use data::volcanoes::{self, Volcano};
use globe_core::DVec3;
use globe_core::navigation::Navigator;

use crate::i18n::{Lang, tr, trf};
use crate::identify::Feature;
use crate::observations::{Feed,Point};

/// Слой точек.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Layer {
    Quakes,
    Metar,
    Observation(Feed),
    Volcanoes,
    Fires,
    Faults,
    Plates,
    Cables,
    Plants,
    Deposits,
    /// Магнитные полюса, линии склонения, скорости плит: рисует
    /// [`crate::geophysics`], здесь - только сводки.
    MagPoles,
    MagDecl,
    PlateMotion,
    /// Исторические землетрясения каталога ISC-GEM, `core/iscgem.py`.
    Iscgem,
    /// Шахты и карьеры OSM: данные кладёт загрузчик Overpass
    /// ([`crate::overpass`]), сводок нет.
    OsmMines,
    /// ЛЭП, кабели, трубопроводы и подстанции OSM, тоже Overpass.
    InfraOsm,
}

/// Подпись источника ЛЭП OSM.
pub const INFRA_ATTRIBUTION: (&str, &str) = ("Power lines: © OpenStreetMap contributors", "https://www.openstreetmap.org/copyright");
/// Сторона квадрата подстанции, пиксели, `SUBSTATION_SIZE` модуля.
const SUBSTATION_SIZE: f32 = 7.0;

/// Непрозрачность кругов, выбор помощника.
const ALPHA: f32 = 0.9;
/// Сдвиг глубины точек к глазу в долях глубины кадра. При 3e-4 горы
/// Тибета с высоты 9000 км срезали низ кругов. Обратная сторона Земли
/// дальше на доли в сотые, она остаётся закрытой. Выбор помощника.
pub const LIFT: f32 = 2e-3;
/// Подсказка пожаров, карты витрины модуля.
const FIRES_TIP: &str = "Fire spots of the last 24 hours from VIIRS images of the NOAA-20 satellite, the NASA FIRMS feed. The color and size of a dot show the radiative power.";
/// Ближайших точек в окне «Объекты», `QUAKES_NEAR` модуля.
const NEAR: usize = 20;

impl Layer {
    pub const ALL: [Layer; 28] = [Layer::Metar,
        Layer::Observation(Feed::Gbif),
        Layer::Observation(Feed::Flora),
        Layer::Observation(Feed::Birds),
        Layer::Observation(Feed::Mammals),
        Layer::Observation(Feed::Fish),
        Layer::Observation(Feed::Insects),
        Layer::Observation(Feed::Fungi),
        Layer::Observation(Feed::Gulls),
        Layer::Observation(Feed::FlowUs),
        Layer::Observation(Feed::StageUs),
        Layer::Observation(Feed::Tides),
        Layer::Observation(Feed::Cyclones),
        Layer::Observation(Feed::DustPm),
        Layer::Quakes, Layer::Volcanoes, Layer::Fires, Layer::Faults, Layer::Plates, Layer::Cables, Layer::Plants, Layer::Deposits, Layer::MagPoles, Layer::MagDecl, Layer::PlateMotion, Layer::Iscgem, Layer::OsmMines, Layer::InfraOsm];

    pub fn key(self) -> &'static str {
        match self {
            Layer::Observation(f) => f.source().id,
            Layer::Metar => "metar",
            Layer::Quakes => "quakes",
            Layer::Volcanoes => "volcanoes",
            Layer::Fires => "fires",
            Layer::Faults => "faults",
            Layer::Plates => "plates",
            Layer::Cables => "cables",
            Layer::Plants => "plants",
            Layer::Deposits => "deposits",
            Layer::MagPoles => "magpoles",
            Layer::MagDecl => "magdecl",
            Layer::PlateMotion => "platemotion",
            Layer::Iscgem => "iscgem",
            Layer::OsmMines => "osm_mines",
            Layer::InfraOsm => "infra_osm",
        }
    }

    pub fn from_key(key: &str) -> Option<Layer> {
        Self::ALL.into_iter().find(|l| l.key() == key)
    }

    /// Строки каталога после карт, порядок `LAYERS` витрины модуля.
    /// Пожары - карта витрины группы «Планета огня», они стоят перед
    /// темами огня отдельно.
    pub const CATALOG: [Layer; 27] = [Layer::Metar,
        Layer::Observation(Feed::Gbif),
        Layer::Observation(Feed::Flora),
        Layer::Observation(Feed::Birds),
        Layer::Observation(Feed::Mammals),
        Layer::Observation(Feed::Fish),
        Layer::Observation(Feed::Insects),
        Layer::Observation(Feed::Fungi),
        Layer::Observation(Feed::Gulls),
        Layer::Observation(Feed::FlowUs),
        Layer::Observation(Feed::StageUs),
        Layer::Observation(Feed::Tides),
        Layer::Observation(Feed::Cyclones),
        Layer::Observation(Feed::DustPm),
        Layer::Quakes, Layer::Iscgem, Layer::Plates, Layer::Faults, Layer::PlateMotion, Layer::Volcanoes, Layer::MagPoles, Layer::MagDecl, Layer::Deposits, Layer::OsmMines, Layer::Plants, Layer::InfraOsm, Layer::Cables];

    /// Раздел каталога «Добавить данные».
    pub fn category(self) -> crate::layers::Category {
        use crate::layers::Category;
        match self {
            Layer::Observation(f) => f.source().category,
            Layer::Metar => Category::Weather,
            Layer::Fires => Category::Fire,
            Layer::Cables | Layer::Plants | Layer::InfraOsm => Category::Infra,
            _ => Category::Depths,
        }
    }

    /// Превью карточки каталога: цвета шкалы слоя.
    pub fn legend(self) -> Option<crate::thumbs::Recipe> {
        use crate::thumbs::Recipe;
        let ramp = |c: Vec<[u8; 3]>| Some(Recipe::Ramp(c));
        match self {
            Layer::Observation(f) => ramp(vec![f.source().color]),
            Layer::Metar => ramp(vec![data::metar::COLOR]),
            Layer::Fires => ramp(data::fires::FRP_STOPS.iter().map(|s| s.1).collect()),
            Layer::Quakes | Layer::Iscgem => ramp(data::quakes::DEPTH_STOPS.iter().map(|s| s.1).collect()),
            Layer::Deposits | Layer::OsmMines => ramp(data::deposits::GROUPS.iter().map(|g| g.2).collect()),
            Layer::Plants => ramp(data::plants::FUELS.iter().map(|f| f.2).collect()),
            _ => data::thumbs::colors(self.key()).map(|c| Recipe::Ramp(c.to_vec())),
        }
    }

    /// Место на глобусе: пожары - карта витрины, одна из карт места 0.
    pub fn slot(self) -> Option<u8> {
        (self == Layer::Fires).then_some(0)
    }

    /// Адреса сводок слоя: у месторождений их три, у каталога ISC-GEM -
    /// по одному на отрезок лет до прошлого года, как `periods` модуля.
    pub fn urls(self) -> Vec<String> {
        if self == Layer::Iscgem {
            let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
            let year = data::geomag::year_of(now).floor() as i32;
            return iscgem::periods(year - 1).iter().map(|(a, b)| iscgem::query_url(a, b)).collect();
        }
        self.fixed_urls().iter().map(|u| u.to_string()).collect()
    }

    /// Постоянные адреса сводок слоя.
    fn fixed_urls(self) -> &'static [&'static str] {
        match self {
            Layer::Observation(_) | Layer::Iscgem | Layer::OsmMines | Layer::InfraOsm => &[],
            Layer::Quakes => &[quakes::FEED],
            #[cfg(not(target_arch = "wasm32"))]
            Layer::Metar => &[data::metar::URL],
            #[cfg(target_arch = "wasm32")]
            Layer::Metar => &[data::metar::WEB_URL],
            // У страницы - копии planetx-live: у служб нет CORS.
            #[cfg(not(target_arch = "wasm32"))]
            Layer::Volcanoes => &[volcanoes::URL],
            #[cfg(target_arch = "wasm32")]
            Layer::Volcanoes => &[volcanoes::URL_WEB],
            #[cfg(not(target_arch = "wasm32"))]
            Layer::Fires => &[fires::FEED],
            #[cfg(target_arch = "wasm32")]
            Layer::Fires => &[fires::FEED_WEB],
            Layer::Faults => &[faults::URL],
            Layer::Plates => &[plates::PLATES_URL],
            Layer::Cables => &[plates::CABLES_URL],
            // У страницы архив S3 без CORS - таблица с GitHub.
            #[cfg(not(target_arch = "wasm32"))]
            Layer::Plants => &[plants::URL],
            #[cfg(target_arch = "wasm32")]
            Layer::Plants => &[plants::WEB_URL],
            Layer::Deposits => &[deposit::MRDS_URL, deposit::MAJOR_URL, deposit::MINFAC_URL],
            Layer::MagPoles => &[data::geomag::IGRF_URL, data::geomag::POLES_URL],
            Layer::MagDecl => &[data::geomag::IGRF_URL],
            Layer::PlateMotion => &[data::platemotion::URL],
        }
    }

    /// Предел ответа сводки, байты: файл разломов около 11 МБ, архив
    /// MRDS - 25 МБ, вулканов - около 2 МБ.
    pub fn bytes(self) -> u64 {
        // Таблица электростанций у страницы - около 12 МБ.
        if matches!(self, Layer::Faults | Layer::Deposits | Layer::Plants) { 32 << 20 } else { 8 << 20 }
    }

    pub fn attribution(self) -> (&'static str, &'static str) {
        match self {
            Layer::Observation(f) => f.source().credit,
            Layer::Metar => data::metar::CREDIT,
            Layer::Quakes => quakes::ATTRIBUTION,
            Layer::Volcanoes => volcanoes::ATTRIBUTION,
            Layer::Fires => fires::ATTRIBUTION,
            Layer::Faults => faults::ATTRIBUTION,
            Layer::Plates => plates::PLATES_ATTRIBUTION,
            Layer::Cables => plates::CABLES_ATTRIBUTION,
            Layer::Plants => plants::ATTRIBUTION,
            Layer::Deposits => deposit::ATTRIBUTION,
            Layer::MagPoles => ("Magnetic poles: NOAA NCEI, IGRF-14", "https://www.ncei.noaa.gov/products/wandering-geomagnetic-poles"),
            Layer::MagDecl => ("Declination: IGRF-14, IAGA", "https://www.ncei.noaa.gov/products/international-geomagnetic-reference-field"),
            Layer::PlateMotion => data::platemotion::ATTRIBUTION,
            Layer::Iscgem => iscgem::ATTRIBUTION,
            Layer::OsmMines => data::mining::OSM_ATTRIBUTION,
            Layer::InfraOsm => INFRA_ATTRIBUTION,
        }
    }

    /// Подсказка строки, `layer_names` и `map_names` модуля.
    pub fn tip(self) -> &'static str {
        match self {
            Layer::Quakes => {
                "Earthquakes of magnitude 4.5 and above over the last 30 days from the USGS feed. A circle marks the epicentre on the surface. The focus is seen at its depth in the removed sector of the Earth cutaway row. The colour shows the focus depth, the size shows the magnitude. The feed is loaded when the row is switched on."
            }
            Layer::Volcanoes => {
                "About 1200 volcanoes that erupted in the last 12 thousand years after the Global Volcanism Program list of the Smithsonian Institution. The colour is the time of the last eruption, the size is the volcano height. A click on a dot shows the volcano type, the year of the last eruption, the tectonic setting and the volcano page on the GVP site. The first switch-on downloads about 2 MB."
            }
            Layer::Observation(f) => f.source().tip,
            Layer::Metar => "Latest METAR and SPECI observations from aviation weather stations. Select a dot to see the UTC observation time and reported weather. Reopen the layer to reload the feed.",
            Layer::Fires => FIRES_TIP,
            Layer::Faults => {
                "About 13.7 thousand active faults of the world from the GEM Global Active Faults database compiled from regional catalogues. The colour shows the kind of slip. It is a normal fault, a reverse fault or thrust, a strike-slip fault, a spreading ridge and a fold. A click on a line shows the name, the kind of slip, the slip rate in mm/yr, the dip and the source catalogue. The first switch-on downloads about 11 MB."
            }
            Layer::Plates => {
                "Lithospheric plate boundaries after the PB2002 model. Red - plates moving apart at ridges and rifts, green - plates sliding along transform faults, blue - plates converging in subduction and collision zones. Plate names show as labels. The Features window shows the boundary type and the plate speed."
            }
            Layer::Cables => {
                "Submarine communication lines (turquoise) and power cables (purple) from OpenStreetMap, visible from any altitude. OSM holds part of the world's cables, most of them in the Atlantic and near Europe. A click on a line shows the name, owner and a link to the OpenStreetMap object."
            }
            Layer::Plants => {
                "About 35 thousand power plants of the world from the WRI Global Power Plant Database, data as of 2021. Colour is the fuel, size is the capacity. A click on a dot shows the name, capacity, commissioning year and owner. Some plants are placed wrongly in the database. The first use downloads about 4 MB."
            }
            Layer::Deposits => {
                "Mineral deposits, mines and occurrences of USGS - the MRDS database, about 300 thousand points, most of them in the USA, 3 thousand major deposits of the world and 6.5 thousand mines and plants of the world with the operator and capacity. The colour is the commodity group, a large point is a major deposit, mine or plant. A click on a point shows the name, commodities, type and a link to the USGS record. The first switch-on downloads about 25 MB."
            }
            Layer::MagPoles => {
                "The north and south magnetic poles - the points where a compass needle stands vertical - for the year of the time slider and their path since 1590 after NOAA NCEI. The slider opens by itself, its handle moves the poles over the years. A click on the globe in the Identify features mode shows the declination, inclination and field intensity at the point for the same year after the gufm1 and IGRF-14 models, from 1590 to 2030."
            }
            Layer::MagDecl => {
                "Lines of equal magnetic declination, the angle between the compass needle and the north, every 10° for the year of the time scale after the IGRF-14 model from 1900 and the gufm1 model from 1590, gufm1 is downloaded on first display. Red lines are east declination, blue lines west, the green line zero. The lines meet at the magnetic poles."
            }
            Layer::Iscgem => "Strong earthquakes of the world from 1904 to 2024 from the ISC-GEM catalogue - about 74 thousand events of magnitude 5 and above, with locations, depths and magnitudes recomputed in one way. A circle sits at the epicentre, at its depth - in the removed sector of the Earth cutaway, the colour shows the depth and the size the magnitude. The time slider range selects the events. A click on a circle shows the place, date, magnitude and the USGS event page. The first use downloads the catalogue in parts, about 13 MB.",
            Layer::OsmMines => "Mines, shafts and quarries from OpenStreetMap with names and the commodity. They load for the place of the view when the camera is below 150 km. The colour is the commodity group, as for the deposits. A click on a point shows the name, operator and a link to the OpenStreetMap object.",
            Layer::InfraOsm => "Power lines by voltage, substations, cables and gas, oil and water pipelines from OpenStreetMap. They load for the place in view when the camera is below 150 km. A click on a line shows the voltage, substance, operator and a link to the OpenStreetMap object.",
            Layer::PlateMotion => {
                "Arrows of lithospheric plate motion after the NNR-MORVEL56 model, the speed relative to the mean motion of all plates. The arrow grows with the speed, the number at its start is mm/yr. The Pacific plate moves north-west at about 70 mm/yr, the Eurasian plate at about 25. The Features window shows the plate, speed and direction at the point."
            }
        }
    }

    /// Источник второй строкой каталога, `SOURCES` модуля.
    pub fn source(self) -> &'static str {
        match self {
            Layer::Observation(f) => f.source().credit.0,
            Layer::Metar => "NOAA Aviation Weather Center",
            Layer::Quakes => "USGS",
            Layer::Volcanoes => "Smithsonian GVP",
            Layer::Fires => "NASA FIRMS, 24 hours",
            Layer::Faults => "GEM Global Active Faults",
            Layer::Plates => "PB2002",
            Layer::Cables => "OpenStreetMap",
            Layer::Plants => "WRI",
            Layer::Deposits => "USGS",
            Layer::MagPoles => "NOAA NCEI, IGRF-14",
            Layer::MagDecl => "IGRF-14",
            Layer::PlateMotion => "NNR-MORVEL56",
            Layer::Iscgem => "ISC-GEM, 1904-2024",
            Layer::OsmMines | Layer::InfraOsm => "OpenStreetMap",
        }
    }

    /// Название строки и группы окна «Объекты».
    pub fn name(self) -> &'static str {
        match self {
            Layer::Observation(f) => f.source().title,
            Layer::Metar => "Weather stations",
            Layer::Quakes => "Earthquakes",
            Layer::Volcanoes => "Volcanoes",
            Layer::Fires => "Fires",
            Layer::Faults => "Active faults",
            Layer::Plates => "Plate boundaries",
            Layer::Cables => "Submarine cables",
            Layer::Plants => "Power plants",
            Layer::Deposits => "Mineral deposits",
            Layer::MagPoles => "Magnetic poles",
            Layer::MagDecl => "Declination lines",
            Layer::PlateMotion => "Plate motion",
            Layer::Iscgem => "Historical earthquakes",
            Layer::OsmMines => "OSM mines and quarries",
            Layer::InfraOsm => "OSM power lines, cables and pipelines",
        }
    }

    /// Название группы окна «Объекты».
    fn group(self) -> &'static str {
        match self {
            Layer::Plates => "Plate boundary",
            l => l.name(),
        }
    }
}

/// Названия видов смещения, `fault_names` модуля.
pub fn fault_name(kind: &str) -> &'static str {
    match kind {
        "normal" => "Normal faults",
        "reverse" => "Reverse faults, thrusts, subduction",
        "strike" => "Strike-slip faults",
        "ridge" => "Spreading ridges",
        "fold" => "Folds",
        _ => "Kind of slip not given",
    }
}

/// Названия видов топлива электростанций, `fuel_names` модуля.
pub fn fuel_name(n: usize) -> &'static str {
    ["Coal", "Gas", "Oil", "Nuclear", "Hydro", "Wind", "Sun", "Biomass, waste, geothermal", "Other"].get(n).copied().unwrap_or("Other")
}

/// Названия групп полезных ископаемых, `deposit_group_names` модуля.
pub fn deposit_group(n: usize) -> &'static str {
    [
        "Precious metals",
        "Base metals",
        "Iron and alloy metals",
        "Rare metals, lithium, aluminum",
        "Coal, uranium, geothermal",
        "Diamonds and gems",
        "Industrial and construction",
    ]
    .get(n)
    .copied()
    .unwrap_or("Other")
}

/// Названия групп и классов границ плит, `_plate_names` модуля.
fn plate_name(code: &str) -> &'static str {
    match code {
        "divergent" => "Plates moving apart",
        "transform" => "Plates sliding",
        "convergent" => "Plates converging",
        "OSR" => "Oceanic spreading ridge",
        "CRB" => "Continental rift",
        "OTF" => "Oceanic transform fault",
        "CTF" => "Continental transform fault",
        "SUB" => "Subduction zone",
        "OCB" => "Oceanic convergent boundary",
        "CCB" => "Continental collision",
        _ => "",
    }
}

/// Число без лишних нулей, как `{:g}` Python для обычных величин.
fn short(v: f64) -> String {
    let text = format!("{v:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Данные слоя.
pub enum Data {
    Quakes(Vec<Quake>),
    Observations(Vec<Point>, Vec<Line>),
    Metar(Vec<data::metar::Station>),
    Volcanoes(Vec<Volcano>),
    Fires(Vec<Fire>),
    Faults(Vec<Fault>, Arc<Vec<Line>>),
    Plates(Vec<Boundary>, Arc<Vec<Line>>, Vec<Plate>),
    Cables(Vec<Cable>, Arc<Vec<Line>>),
    Plants(Vec<Plant>),
    Deposits(Vec<Deposit>),
    /// Модель IGRF и таблицы полюсов (у строки линий склонения их нет).
    Magnetic(Arc<data::geomag::Model>, Option<Arc<data::geomag::Poles>>),
    Motion(Arc<data::platemotion::Motion>),
    /// Шахты и карьеры OSM записями месторождений, `to_deposits` модуля.
    Mines(Vec<Deposit>),
    /// Линии OSM, их рисунок и подстанции.
    Infra(Vec<data::infra::Item>, Arc<Vec<Line>>, Vec<data::infra::Item>),
}

/// Названия классов ЛЭП и трубопроводов, `infra_names` модуля.
pub fn infra_name(style: &str) -> &'static str {
    match style {
        "v500" => "Power line 500 kV and above",
        "v220" => "Power line 220-330 kV",
        "v110" => "Power line 110-150 kV",
        "v35" => "Power line below 110 kV or without voltage",
        "cable" => "Power cable",
        "telecom" => "Communication line",
        "gas" => "Gas pipeline",
        "oil" => "Oil or product pipeline",
        "water" => "Water, heat, sewage",
        _ => "Pipeline, substance not given",
    }
}

/// Цвет и толщина класса ЛЭП, кабеля или трубопровода.
fn infra_style(style: &str) -> ([u8; 3], f32) {
    use data::infra::{CABLES, PIPE_WIDTH, SUBSTANCES, VOLTAGES};
    if let Some((_, _, color, width)) = VOLTAGES.iter().find(|v| v.0 == style) {
        return (*color, *width as f32);
    }
    if let Some((_, color, width)) = CABLES.iter().find(|c| c.0 == style) {
        return (*color, *width as f32);
    }
    let color = SUBSTANCES.iter().find(|s| s.0 == style).or(SUBSTANCES.last()).map_or([128; 3], |s| s.2);
    (color, PIPE_WIDTH as f32)
}

/// Данные строки ЛЭП OSM по объектам Overpass.
pub fn infra_data(items: Vec<data::infra::Item>) -> Data {
    let (subs, lines): (Vec<_>, Vec<_>) = data::infra::unique(items).into_iter().partition(|i| i.kind == data::infra::Kind::Substation);
    let drawn = lines
        .iter()
        .map(|i| {
            let (c, w) = infra_style(i.style);
            Line::new(i.points.clone(), [c[0], c[1], c[2], 255], w)
        })
        .collect();
    Data::Infra(lines, Arc::new(drawn), subs)
}

/// Названия видов шахт OSM, `mine_kind_names` модуля.
fn mine_kind(kind: &str) -> &'static str {
    match kind {
        "mine" => "Mine",
        "shaft" => "Mine shaft",
        "quarry" => "Quarry",
        _ => "",
    }
}

/// Итог разбора сводок.
type Parsed = Result<Data, String>;
/// Запрос сводки и пришедший ответ.
type Ask = (Box<dyn net::Request>, Option<Vec<u8>>);

/// Состояние слоя: сводки идут (запросы и пришедшие ответы по порядку
/// адресов), разбираются, разобраны или не пришли.
pub enum State {
    Asking(Vec<Ask>),
    /// Разбор в рабочем потоке программы: месторождения разбираются
    /// около 2 с.
    #[cfg(not(target_arch = "wasm32"))]
    Parsing(std::sync::mpsc::Receiver<Parsed>),
    Ready(Data),
    Failed(String),
}

/// Точка для отрисовки и выбора: место, цвет, размер, время, номер
/// записи.
struct Dot {
    lat: f64,
    lon: f64,
    color: [u8; 3],
    size: f32,
    time: Option<f64>,
}

impl Data {
    fn parse(layer: Layer, all: &[Vec<u8>]) -> Parsed {
        let bytes: &[u8] = all.first().map_or(&[], |b| b.as_slice());
        Ok(match layer {
            Layer::Observation(Feed::Cyclones) if all.len() == 2 => {
                Data::Observations(Feed::Cyclones.parse(&all[..1])?, crate::observations::cones(&all[1])?)
            }
            Layer::Observation(f) => Data::Observations(f.parse(all)?, Vec::new()),
            Layer::Metar => Data::Metar(data::metar::parse(bytes)?),
            Layer::Quakes => Data::Quakes(quakes::parse(bytes)),
            Layer::Volcanoes => Data::Volcanoes(volcanoes::parse(bytes)?),
            Layer::Fires => Data::Fires(fires::parse(&String::from_utf8_lossy(bytes))),
            Layer::Faults => {
                let (f, l) = faults::parse(bytes)?;
                Data::Faults(f, Arc::new(l))
            }
            Layer::Plates => {
                let (b, l, p) = plates::parse_plates(bytes)?;
                Data::Plates(b, Arc::new(l), p)
            }
            Layer::Cables => {
                let (c, l, _) = plates::parse_cables(bytes)?;
                Data::Cables(c, Arc::new(l))
            }
            Layer::Plants => Data::Plants(plants::parse(bytes)?),
            Layer::Deposits => Data::Deposits(deposit::parse(all.first().map(Vec::as_slice), all.get(1).map(Vec::as_slice), all.get(2).map(Vec::as_slice))?),
            Layer::MagPoles | Layer::MagDecl => {
                let model = data::geomag::parse_igrf(&String::from_utf8_lossy(bytes))?;
                let poles = match all.get(1) {
                    Some(b) => Some(Arc::new(data::geomag::parse_poles(&String::from_utf8_lossy(b))?)),
                    None => None,
                };
                Data::Magnetic(Arc::new(model), poles)
            }
            Layer::PlateMotion => Data::Motion(Arc::new(data::platemotion::read(&String::from_utf8_lossy(bytes))?)),
            // Части каталога по отрезкам лет - одним списком.
            Layer::Iscgem => Data::Quakes(all.iter().flat_map(|b| iscgem::parse(b)).collect()),
            // Объекты кладёт загрузчик Overpass.
            Layer::OsmMines => Data::Mines(Vec::new()),
            Layer::InfraOsm => infra_data(Vec::new()),
        })
    }

    /// Линии слоя линий.
    fn lines(&self) -> Option<&Arc<Vec<Line>>> {
        match self {
            Data::Faults(_, l) | Data::Plates(_, l, _) | Data::Cables(_, l) | Data::Infra(_, l, _) => Some(l),
            _ => None,
        }
    }

    fn dots(&self) -> Vec<Dot> {
        match self {
            Data::Observations(points, _) => points.iter().map(|p| Dot {
                lat: p.lat, lon: p.lon, color: p.color, size: 7.0, time: p.time,
            }).collect(),
            Data::Metar(stations) => stations.iter().map(|s| Dot {
                lat: s.lat, lon: s.lon, color: data::metar::COLOR, size: 6.0,
                time: scene::when::parse(&s.utc),
            }).collect(),
            Data::Quakes(q) => q.iter().map(|e| Dot { lat: e.lat, lon: e.lon, color: quakes::depth_color(e.depth), size: quakes::size(e.mag) as f32, time: e.time }).collect(),
            Data::Volcanoes(v) => v
                .iter()
                .map(|e| Dot { lat: e.lat, lon: e.lon, color: volcanoes::PERIODS[volcanoes::period_of(e.last)].2, size: volcanoes::size(e.elevation) as f32, time: None })
                .collect(),
            Data::Fires(f) => f.iter().map(|e| Dot { lat: e.lat, lon: e.lon, color: fires::color(e.frp), size: fires::size(e.frp) as f32, time: e.time }).collect(),
            Data::Plants(p) => p.iter().map(|e| Dot { lat: e.lat, lon: e.lon, color: plants::FUELS[e.fuel.min(plants::FUELS.len() - 1)].2, size: plants::size(e.capacity) as f32, time: None }).collect(),
            Data::Deposits(d) | Data::Mines(d) => d.iter().map(|e| Dot { lat: e.lat, lon: e.lon, color: deposit::color(e.group), size: e.size() as f32, time: None }).collect(),
            Data::Infra(_, _, subs) => subs
                .iter()
                .filter_map(|s| {
                    let (lat, lon) = *s.points.first()?;
                    Some(Dot { lat, lon, color: infra_style(s.style).0, size: SUBSTATION_SIZE, time: None })
                })
                .collect(),
            Data::Faults(..) | Data::Plates(..) | Data::Cables(..) | Data::Magnetic(..) | Data::Motion(_) => Vec::new(),
        }
    }

    /// Поля записи n окна «Объекты»: название и строки, как
    /// `_quakes_near`, `_identify_volcanoes` и `_identify_fires` модуля.
    fn feature(&self, lang: Lang, n: usize) -> Option<Feature> {
        let row = |a: &'static str, b: String| (tr(lang, a).to_string(), b);
        Some(match self {
            Data::Quakes(q) => {
                let e = q.get(n)?;
                let mut values = vec![row("Magnitude", format!("{:.1}", e.mag)), row("Focus depth", trf(lang, "{value} km", &[("value", &format!("{:.0}", e.depth))]))];
                if let Some(t) = e.time {
                    values.push(row("Time, UTC", scene::when::text(t)));
                }
                if !e.url.is_empty() {
                    values.push(row("USGS page", e.url.clone()));
                }
                (if e.place.is_empty() { format!("M {:.1}", e.mag) } else { e.place.clone() }, values)
            }
            Data::Observations(points, _) => {
                let p = points.get(n)?;
                (p.title.clone(), p.fields.clone())
            }
            Data::Metar(stations) => {
                let s = stations.get(n)?;
                let mut values = vec![row("Time, UTC", s.utc.clone())];
                for (key, value) in [("Temperature (°C)", s.temp), ("Dew point (°C)", s.dew),
                    ("Wind (m/s)", s.wind), ("Gust (m/s)", s.gust),
                    ("Sea level pressure (hPa)", s.pressure), ("Altimeter setting (hPa)", s.altimeter)] {
                    if let Some(v) = value {
                        values.push(row(key, format!("{v:.1}")));
                    }
                }
                if !s.direction.is_empty() {
                    values.push(row("Wind direction", s.direction.clone()));
                }
                values.push(row("METAR/SPECI", s.report.clone()));
                (s.id.clone(), values)
            }
            Data::Volcanoes(v) => {
                let e = v.get(n)?;
                let mut values = Vec::new();
                if !e.kind.is_empty() {
                    values.push(row("Type", e.kind.clone()));
                }
                let last = match e.last {
                    Some(y) if y.round() <= 0.0 => trf(lang, "{year} BCE", &[("year", &format!("{:.0}", -y.round()))]),
                    Some(y) => format!("{:.0}", y.round()),
                    None => tr(lang, "date unknown").to_string(),
                };
                values.push(row("Last eruption", last));
                if let Some(h) = e.elevation {
                    values.push(row("Height", trf(lang, "{value} m", &[("value", &format!("{h:.0}"))])));
                }
                for (name, value) in [("Country", &e.country), ("Setting", &e.setting), ("Confidence", &e.evidence)] {
                    if !value.is_empty() {
                        values.push(row(name, value.clone()));
                    }
                }
                values.push(row("Dataset", "Global Volcanism Program".into()));
                if !e.number.is_empty() {
                    values.push(row("Source", format!("{}{}", volcanoes::PAGE, e.number)));
                }
                (e.name.clone(), values)
            }
            Data::Fires(f) => {
                let e = f.get(n)?;
                let mut values = vec![row("Radiative power", trf(lang, "{value} MW", &[("value", &format!("{:.1}", e.frp))]))];
                if let Some(t) = e.time {
                    values.push(row("Image time, UTC", scene::when::text(t)));
                }
                if !e.confidence.is_empty() {
                    values.push(row("Confidence", e.confidence.clone()));
                }
                values.push(row("Image", tr(lang, if e.night { "night" } else { "day" }).to_string()));
                (format!("{:.4}, {:.4}", e.lat, e.lon), values)
            }
            Data::Faults(f, _) => {
                let e = f.get(n)?;
                let mut values = vec![row("Kind of slip", tr(lang, fault_name(e.kind)).to_string())];
                if !e.slip_type.is_empty() {
                    values.push(row("Database entry", e.slip_type.clone()));
                }
                if let Some(r) = e.rate {
                    values.push(row("Slip rate", trf(lang, "{value} mm/yr", &[("value", &short(r))])));
                }
                if let Some(d) = e.dip {
                    let mut dip = format!("{}°", short(d));
                    if !e.dip_dir.is_empty() {
                        dip += &format!(" ({})", e.dip_dir);
                    }
                    values.push(row("Dip", dip));
                }
                if !e.catalog.is_empty() {
                    values.push(row("Catalogue", e.catalog.clone()));
                }
                values.push(row("Dataset", "GEM Global Active Faults".into()));
                (if e.name.is_empty() { tr(lang, "Untitled").to_string() } else { e.name.clone() }, values)
            }
            Data::Plates(b, _, _) => {
                let e = b.get(n)?;
                let name = plate_name(&e.code);
                let values = vec![
                    row("Type", if name.is_empty() { e.code.clone() } else { tr(lang, name).to_string() }),
                    row("Plates", e.pair.clone()),
                    row("Speed", trf(lang, "{value} mm/yr", &[("value", &format!("{:.0}", e.speed.round_ties_even()))])),
                ];
                (tr(lang, plate_name(plates::group(&e.code).unwrap_or(""))).to_string(), values)
            }
            Data::Cables(c, _) => {
                let e = c.get(n)?;
                let kind = if e.kind == "power" { "Power cable" } else { "Communication line" };
                let mut values = vec![row("Kind", tr(lang, kind).to_string())];
                if !e.operator.is_empty() {
                    values.push(row("Owner", e.operator.clone()));
                }
                if let Some(kv) = plates::kilovolts(&e.voltage) {
                    values.push(row("Voltage", trf(lang, "{value} kV", &[("value", &short(kv))])));
                }
                values.push(row("OSM object", format!("https://www.openstreetmap.org/{}", e.osm)));
                (if e.name.is_empty() { tr(lang, "Untitled").to_string() } else { e.name.clone() }, values)
            }
            Data::Plants(p) => {
                let e = p.get(n)?;
                let mut values = vec![
                    row("Capacity", trf(lang, "{value} MW", &[("value", &short((e.capacity * 10.0).round_ties_even() / 10.0))])),
                    row("Fuel", format!("{} ({})", tr(lang, fuel_name(e.fuel)), e.fuel_name)),
                ];
                for (name, value) in [("Commissioning year", &e.year), ("Owner", &e.owner), ("Country", &e.country)] {
                    if !value.is_empty() {
                        values.push(row(name, value.clone()));
                    }
                }
                values.push(row("Dataset", "WRI Global Power Plant Database".into()));
                if !e.url.is_empty() {
                    values.push(row("Source", e.url.clone()));
                }
                (e.name.clone(), values)
            }
            Data::Deposits(d) => {
                let e = d.get(n)?;
                let f = e.fields();
                let field = |k: usize| f.get(k).copied().unwrap_or("");
                let mut values = vec![row("Commodities", field(2).to_string()), row("Group", tr(lang, deposit_group(e.group)).to_string())];
                for (k, name) in [(3, "Type"), (4, "Status or model"), (6, "Operator"), (7, "Capacity (year of data)"), (1, "Country")] {
                    if !field(k).is_empty() {
                        values.push(row(name, field(k).to_string()));
                    }
                }
                if field(8) == "A" {
                    values.push(row("Site", tr(lang, "approximate, by district").to_string()));
                }
                let source = if e.major {
                    tr(lang, "Major mineral deposits of the world, USGS OFR 2005-1294").to_string()
                } else if e.facility {
                    tr(lang, "World mines and plants, USGS mineral operations").to_string()
                } else {
                    "USGS MRDS".to_string()
                };
                values.push(row("Dataset", source));
                if !field(5).is_empty() {
                    values.push(row("USGS record", format!("{}{}", deposit::MRDS_PAGE, field(5))));
                }
                (if field(0).is_empty() { format!("{:.4}, {:.4}", e.lat, e.lon) } else { field(0).to_string() }, values)
            }
            Data::Mines(d) => {
                let e = d.get(n)?;
                let f = e.fields();
                let field = |k: usize| f.get(k).copied().unwrap_or("");
                let mut values = vec![row("Commodities", field(2).to_string()), row("Group", tr(lang, deposit_group(e.group)).to_string())];
                let kind = mine_kind(field(3));
                if !kind.is_empty() {
                    values.push(row("Type", tr(lang, kind).to_string()));
                }
                if !field(6).is_empty() {
                    values.push(row("Operator", field(6).to_string()));
                }
                if let Some(page) = data::mining::osm_page(field(9)) {
                    values.push(row("OSM object", page));
                }
                (if field(0).is_empty() { format!("{:.4}, {:.4}", e.lat, e.lon) } else { field(0).to_string() }, values)
            }
            Data::Infra(_, _, subs) => infra_feature(lang, subs.get(n)?),
            // Поле и скорость плиты в точке - у crate::geophysics.
            Data::Magnetic(..) | Data::Motion(_) => return None,
        })
    }

    /// Поля линии n окна «Объекты»: у ЛЭП OSM номер - в списке линий,
    /// у прочих слоёв линий - как у точек.
    fn line_feature(&self, lang: Lang, n: usize) -> Option<Feature> {
        match self {
            Data::Infra(lines, _, _) => Some(infra_feature(lang, lines.get(n)?)),
            _ => self.feature(lang, n),
        }
    }
}
/// Слои точек на глобусе.
#[derive(Default)]
pub struct Dots {
    layers: Vec<(Layer, State)>,
    /// Набор для видеокарты изменился.
    pub dirty: bool,
}

impl Dots {
    /// Включить слой: запросы сводок новыми запросами request, если
    /// сводок ещё нет.
    pub fn enable(&mut self, layer: Layer, request: &dyn Fn() -> Box<dyn net::Request>) {
        if self.layers.iter().any(|(l, s)| *l == layer && !matches!(s, State::Failed(_))) {
            return;
        }
        self.layers.retain(|(l, _)| *l != layer);
        if matches!(layer, Layer::Observation(_)) {
            self.layers.push((layer, State::Ready(Data::Observations(Vec::new(),Vec::new()))));
            self.dirty = true;
            return;
        }
        let asks = layer
            .urls()
            .iter()
            .map(|url| {
                let r = request();
                r.start(url.as_str());
                (r, None)
            })
            .collect();
        self.layers.push((layer, State::Asking(asks)));
    }

    /// Данные слоя, которые кладёт свой загрузчик: шахты и ЛЭП OSM.
    pub fn set_data(&mut self, layer: Layer, data: Data) {
        if let Some((_, state)) = self.layers.iter_mut().find(|(l, _)| *l == layer) {
            *state = State::Ready(data);
            self.dirty = true;
        }
    }

    /// Загружаем сводку по рамке после остановки камеры.
    pub fn query(&mut self, layer: Layer, urls: &[String], request: &dyn Fn(u64) -> Box<dyn net::Request>) {
        if let Some((_, state)) = self.layers.iter_mut().find(|(l, _)| *l == layer) {
            *state = State::Asking(urls.iter().map(|url| {
                let ask = request(layer.bytes());
                ask.start(url);
                (ask, None)
            }).collect());
            self.dirty = true;
        }
    }

    pub fn disable(&mut self, layer: Layer) {
        let before = self.layers.len();
        self.layers.retain(|(l, _)| *l != layer);
        self.dirty |= before != self.layers.len();
    }

    /// Посты NOAA, которые можно дополнить показаниями.
    pub fn tide_stations(&mut self) -> Option<&mut [Point]> {
        self.layers.iter_mut().find_map(|(layer,state)| match (layer,state) {
            (Layer::Observation(Feed::Tides),State::Ready(Data::Observations(p,_))) => Some(p.as_mut_slice()),
            _=>None,
        })
    }

    pub fn keys(&self) -> Vec<Layer> {
        self.layers.iter().map(|(l, _)| *l).collect()
    }

    /// Сводка идёт или разбирается.
    pub fn busy(&self) -> bool {
        self.layers.iter().any(|(_, s)| match s {
            State::Asking(_) => true,
            #[cfg(not(target_arch = "wasm32"))]
            State::Parsing(_) => true,
            _ => false,
        })
    }

    /// Принять пришедшие сводки. Возвращает текст ошибки слоя, если
    /// сводка не пришла или не разобрана.
    pub fn poll(&mut self, lang: Lang) -> Option<String> {
        let mut error = None;
        for (layer, state) in &mut self.layers {
            let parsed: Option<Parsed> = match state {
                State::Asking(asks) => {
                    let mut failed = None;
                    for (request, got) in asks.iter_mut() {
                        if got.is_none()
                            && let Some(answer) = request.take()
                        {
                            match answer {
                                Ok(b) => *got = Some(b),
                                Err(e) => failed = Some(e),
                            }
                        }
                    }
                    match failed {
                        Some(e) => Some(Err(e)),
                        None if asks.iter().all(|(_, g)| g.is_some()) => {
                            let all: Vec<Vec<u8>> = asks.iter_mut().filter_map(|(_, g)| g.take()).collect();
                            let layer = *layer;
                            #[cfg(not(target_arch = "wasm32"))]
                            {
                                // Разбор - в рабочем потоке, итог - в следующих кадрах.
                                let (tx, rx) = std::sync::mpsc::channel();
                                let spawned = std::thread::Builder::new().name("planetx-dots".into()).spawn(move || {
                                    let _ = tx.send(Data::parse(layer, &all));
                                });
                                match spawned {
                                    Ok(_) => {
                                        *state = State::Parsing(rx);
                                        None
                                    }
                                    Err(e) => Some(Err(e.to_string())),
                                }
                            }
                            #[cfg(target_arch = "wasm32")]
                            Some(Data::parse(layer, &all))
                        }
                        None => None,
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                State::Parsing(rx) => match rx.try_recv() {
                    Ok(p) => Some(p),
                    Err(std::sync::mpsc::TryRecvError::Empty) => None,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err("parse stopped".into())),
                },
                _ => None,
            };
            if let Some(parsed) = parsed {
                *state = match parsed {
                    Ok(d) => State::Ready(d),
                    Err(e) => {
                        error = Some(trf(lang, "{layer}: not received: {error}", &[("layer", tr(lang, layer.name())), ("error", &e)]));
                        State::Failed(e)
                    }
                };
                self.dirty = true;
            }
        }
        error
    }

    /// Охват времени наблюдений на глобусе.
    pub fn observation_span(&self) -> Option<(f64, f64)> {
        self.layers.iter().filter_map(|(_, state)| match state {
            State::Ready(Data::Observations(points, _)) => Some(points),
            _ => None,
        }).flatten().filter_map(|p| p.time).map(|t| (t, t))
            .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
    }

    pub fn line_sets(&self, span: Option<(f64, f64)>) -> Vec<Arc<Vec<Line>>> {
        self.layers
            .iter()
            .filter_map(|(layer, s)| match (layer, s) {
                (Layer::Observation(f @ (Feed::Gulls | Feed::Cyclones)), State::Ready(Data::Observations(points, areas))) => {
                    let mut lines = areas.clone();
                    lines.extend(f.paths(points, span));
                    Some(Arc::new(lines))
                }
                (_, State::Ready(d)) => d.lines().cloned(),
                _ => None,
            })
            .collect()
    }

    /// Модель поля и таблицы полюсов включённых строк полюсов и линий
    /// склонения: модель, полюса, если строка полюсов включена, и включены
    /// ли линии склонения.
    pub fn magnetic(&self) -> Option<(Arc<data::geomag::Model>, Option<Arc<data::geomag::Poles>>, bool)> {
        let mut model = None;
        let mut poles = None;
        let mut decl = false;
        for (layer, state) in &self.layers {
            if let State::Ready(Data::Magnetic(m, p)) = state {
                model = Some(m.clone());
                if *layer == Layer::MagDecl {
                    decl = true;
                } else {
                    poles = p.clone();
                }
            }
        }
        model.map(|m| (m, poles, decl))
    }

    /// Очаги строки layer, если она включена и данные пришли: свежие
    /// USGS или исторические ISC-GEM.
    pub fn quakes(&self, layer: Layer) -> Option<&[Quake]> {
        self.layers.iter().find_map(|(l, s)| match s {
            State::Ready(Data::Quakes(q)) if *l == layer => Some(q.as_slice()),
            _ => None,
        })
    }

    /// Скорости плит включённой строки.
    pub fn motion(&self) -> Option<Arc<data::platemotion::Motion>> {
        self.layers.iter().find_map(|(_, s)| match s {
            State::Ready(Data::Motion(m)) => Some(m.clone()),
            _ => None,
        })
    }

    /// Названия плит включённой строки «Границы плит»: название,
    /// широта, долгота.
    pub fn plate_names(&self) -> Vec<(String, f64, f64)> {
        self.layers
            .iter()
            .filter_map(|(_, s)| match s {
                State::Ready(Data::Plates(_, _, p)) => Some(p),
                _ => None,
            })
            .flatten()
            .map(|p| (p.name.clone(), p.lat, p.lon))
            .collect()
    }

    /// Облака точек для видеокарты: точки на рельефе height, в окне
    /// времени span.
    pub fn meshes(&self, ellipsoid: &globe_core::ellipsoid::Ellipsoid, height: &dyn Fn(f64, f64) -> f64, span: Option<(f64, f64)>) -> Vec<render::PointsMesh> {
        self.layers
            .iter()
            .filter_map(|(_, s)| match s {
                State::Ready(d) => Some(d),
                _ => None,
            })
            .filter_map(|data| {
                let dots: Vec<Dot> = data.dots().into_iter().filter(|d| quakes::in_window(d.time, span)).collect();
                if dots.is_empty() {
                    return None;
                }
                let points: Vec<DVec3> = dots.iter().map(|d| ellipsoid.geodetic_to_ecef(d.lat, d.lon, height(d.lat, d.lon))).collect();
                let center = points.iter().fold(DVec3::ZERO, |a, p| a + *p) / points.len() as f64;
                Some(render::PointsMesh { side: render::Side::Both,
                    center,
                    offsets: points.iter().map(|p| (*p - center).as_vec3().to_array()).collect(),
                    colors: dots.iter().map(|d| d.color).collect(),
                    size: 4.0,
                    sizes: dots.iter().map(|d| d.size).collect(),
                    dot: Some(render::Dot { alpha: ALPHA, lift: LIFT, space: false }),
                })
            })
            .collect()
    }

    /// Объекты строки layer в рамке bbox (запад, юг, восток, север) и в окне
    /// шкалы span - слоями «Моих слоёв», «В проект QGIS…» строки витрины
    /// модуля (`active_export`): линии и точки с полями окна «Объекты»,
    /// цвет - полем color, как на глобусе. Пусто - строка не загружена или
    /// в рамке объектов нет.
    pub fn export(&self, lang: Lang, layer: Layer, bbox: [f64; 4], span: Option<(f64, f64)>) -> Vec<data::layers::LayerData> {
        let Some(data) = self.layers.iter().find(|(l, _)| *l == layer).and_then(|(_, s)| if let State::Ready(d) = s { Some(d) } else { None }) else {
            return Vec::new();
        };
        let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
        let mut out = Vec::new();
        if let Some(lines) = data.lines() {
            let items: Vec<Exported> = lines
                .iter()
                .enumerate()
                .filter(|(_, l)| l.points.len() >= 2 && l.points.iter().any(|p| in_box(*p, bbox)))
                .filter_map(|(n, l)| Some((data.line_feature(lang, n)?, l.points.clone(), hex([l.color[0], l.color[1], l.color[2]]))))
                .collect();
            out.extend(feature_layer(tr(lang, "Lines"), data::layers::Shape::Line, items));
        }
        let dots = data.dots();
        let items: Vec<Exported> = dots
            .iter()
            .enumerate()
            .filter(|(_, d)| in_box((d.lat, d.lon), bbox) && quakes::in_window(d.time, span))
            .filter_map(|(n, d)| Some((data.feature(lang, n)?, vec![(d.lat, d.lon)], hex(d.color))))
            .collect();
        out.extend(feature_layer(tr(lang, "Points"), data::layers::Shape::Point, items));
        out
    }

    /// Точки у пикселя (px, py) кадра в радиусе radius пикселей кадра -
    /// группы окна «Объекты», не больше NEAR ближайших в группе. Линия -
    /// ближайшая к точке at под пикселем в том же радиусе.
    pub fn identify(&self, lang: Lang, nav: &Navigator, at: (f64, f64), pixel: (f64, f64), radius: f64, span: Option<(f64, f64)>) -> Vec<(String, Vec<Feature>)> {
        let (px, py) = pixel;
        let height = |lat: f64, lon: f64| nav.pose.terrain.as_ref().map_or(0.0, |t| t(lat, lon));
        let mut out = Vec::new();
        for (layer, state) in &self.layers {
            let State::Ready(data) = state else {
                continue;
            };
            if let Some(lines) = data.lines() {
                // Допуск в метрах - radius пикселей кадра у точки at.
                let p = nav.camera.ellipsoid.geodetic_to_ecef(at.0, at.1, height(at.0, at.1));
                let scale = 2.0 * (nav.camera.fov_y.to_radians() / 2.0).tan() / f64::from(nav.camera.height.max(1));
                let metres = radius * (nav.camera.eye - p).length() * scale;
                if let Some(feature) = data::linesets::nearest(lines, at.0, at.1, metres).and_then(|n| data.line_feature(lang, n)) {
                    out.push((tr(lang, layer.group()).to_string(), vec![feature]));
                }
                // У ЛЭП OSM есть и точки - подстанции.
                if !matches!(data, Data::Infra(..)) {
                    continue;
                }
            }
            let mut near: Vec<(f64, usize)> = data
                .dots()
                .iter()
                .enumerate()
                .filter(|(_, d)| quakes::in_window(d.time, span))
                .filter_map(|(n, d)| {
                    let p = nav.camera.ellipsoid.geodetic_to_ecef(d.lat, d.lon, height(d.lat, d.lon));
                    let (pixel, front) = nav.camera.project(p);
                    let facing = (nav.camera.eye - p).dot(p.normalize_or_zero()) > 0.0;
                    let gap = (pixel.x - px).hypot(pixel.y - py);
                    (front && facing && gap <= radius).then_some((gap, n))
                })
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let features: Vec<Feature> = near.iter().take(NEAR).filter_map(|(_, n)| data.feature(lang, *n)).collect();
            if !features.is_empty() {
                out.push((tr(lang, layer.name()).to_string(), features));
            }
        }
        out
    }
}

/// Объект для выгрузки: название и поля, точки, цвет «#rrggbb».
type Exported = (Feature, Vec<(f64, f64)>, String);

/// Точка (широта, долгота) в рамке (запад, юг, восток, север). Восток
/// меньше запада - рамка через линию перемены дат.
fn in_box((lat, lon): (f64, f64), bbox: [f64; 4]) -> bool {
    let [west, south, east, north] = bbox;
    let lon_in = if west <= east { (west..=east).contains(&lon) } else { lon >= west || lon <= east };
    (south..=north).contains(&lat) && lon_in
}

/// Слой name объектов вида shape: название и поля окна «Объекты»,
/// геометрия, цвет «#rrggbb». Поля - name, поля объектов по первому
/// появлению и color. None - объектов нет.
fn feature_layer(name: &str, shape: data::layers::Shape, items: Vec<Exported>) -> Option<data::layers::LayerData> {
    if items.is_empty() {
        return None;
    }
    let mut fields = vec!["name".to_string()];
    for ((_, values), _, _) in &items {
        for (key, _) in values {
            if !fields.contains(key) {
                fields.push(key.clone());
            }
        }
    }
    fields.push("color".to_string());
    let rows = items
        .into_iter()
        .map(|((title, values), points, color)| {
            let row: Vec<String> = fields
                .iter()
                .map(|f| match f.as_str() {
                    "name" => title.clone(),
                    "color" => color.clone(),
                    _ => values.iter().find(|(k, _)| k == f).map(|(_, v)| v.clone()).unwrap_or_default(),
                })
                .collect();
            data::layers::Item { shape, parts: vec![points], heights: Vec::new(), values: row }
        })
        .collect::<Vec<_>>();
    let numeric = (0..fields.len()).map(|n| rows.iter().map(|i: &data::layers::Item| i.values[n].trim()).filter(|v| !v.is_empty()).all(|v| v.parse::<f64>().is_ok()) && rows.iter().any(|i| !i.values[n].trim().is_empty())).collect();
    Some(data::layers::LayerData { name: name.to_string(), epsg: Some(4326), fields, numeric, items: rows })
}

/// Поля ЛЭП, трубопровода или подстанции OSM, `nearest_infra` модуля.
fn infra_feature(lang: Lang, item: &data::infra::Item) -> Feature {
    use data::infra::Kind;
    let row = |a: &'static str, b: String| (tr(lang, a).to_string(), b);
    let kind = match item.kind {
        Kind::Line => "Power line",
        Kind::Pipe => "Pipeline",
        Kind::Substation => "Substation",
        Kind::Cable => "Power cable",
        Kind::Telecom => "Communication line",
    };
    let mut values = vec![row("View", tr(lang, kind).to_string()), row("Class", tr(lang, infra_name(item.style)).to_string())];
    if let Some(kv) = item.voltage.filter(|v| v.is_finite()) {
        values.push(row("Voltage", trf(lang, "{value} kV", &[("value", &short(kv))])));
    }
    for (name, value) in [("Substance", &item.substance), ("Location", &item.location), ("Owner", &item.operator)] {
        if !value.is_empty() {
            values.push(row(name, value.clone()));
        }
    }
    values.push(row("OSM object", format!("https://www.openstreetmap.org/{}", item.osm)));
    (if item.name.is_empty() { tr(lang, "Untitled").to_string() } else { item.name.clone() }, values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observations_export_preserves_records_across_dateline() -> Result<(), String> {
        let layer = Layer::Observation(Feed::Gbif);
        let sample = br#"{"results":[
          {"key":123,"decimalLatitude":0,"decimalLongitude":179.99,"license":"CC0","eventDate":"2025-01-03T00:00:00Z"},
          {"key":456,"decimalLatitude":0,"decimalLongitude":-179.99,"license":"CC BY","eventDate":"2025-01-04T00:00:00Z"},
          {"key":789,"decimalLatitude":0,"decimalLongitude":0,"license":"CC0"}
        ]}"#;
        let data = Data::parse(layer, &[sample.to_vec()])?;
        let dots = Dots {layers:vec![(layer,State::Ready(data))],dirty:true};
        let bbox = [170.,-10.,-170.,10.];
        let saved = dots.export(Lang::RU,layer,bbox,None);
        let field = |key: &str| saved[0].fields.iter().position(|k| k == key).ok_or("missing field");
        let (id, licence) = (field("gbif_id")?, field("license")?);
        let records = saved[0].items.iter().map(|item| {
            (item.values[id].as_str(),item.values[licence].as_str())
        }).collect::<Vec<_>>();
        assert_eq!(records,vec![("123","CC0"),("456","CC BY")]);
        let (lo,hi) = dots.observation_span().ok_or("missing times")?;
        assert_eq!(hi-lo,86400.);
        assert_eq!(dots.export(Lang::RU,layer,bbox,Some((lo,lo+10.)))[0].items.len(),1);
        Ok(())
    }

    #[test]
    fn export_takes_objects_in_the_view_frame_and_time_window() {
        let quake = |lat: f64, lon: f64, mag: f64, time: f64| Quake { lat, lon, depth: 10.0, mag, time: Some(time), place: format!("M{mag}"), url: String::new() };
        let quakes = vec![quake(58.0, 56.2, 4.5, 1000.0), quake(58.1, 56.3, 5.0, 5000.0), quake(10.0, 10.0, 6.0, 1000.0)];
        let fault = |name: &str| Fault { kind: "other", name: name.into(), slip_type: String::new(), rate: None, dip: None, dip_dir: String::new(), catalog: String::new() };
        let lines = vec![Line::new(vec![(57.9, 56.0), (58.2, 56.4)], [200, 40, 40, 255], 2.0), Line::new(vec![(0.0, 0.0), (1.0, 1.0)], [0; 4], 2.0)];
        let dots = Dots { layers: vec![(Layer::Quakes, State::Ready(Data::Quakes(quakes))), (Layer::Faults, State::Ready(Data::Faults(vec![fault("Пермский"), fault("Далёкий")], Arc::new(lines))))], dirty: false };
        let bbox = [55.0, 57.0, 57.0, 59.0];
        // В рамке две точки, в окне шкалы до 2000 с - одна.
        let all = dots.export(Lang::RU, Layer::Quakes, bbox, None);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].items.len(), 2);
        assert_eq!(all[0].fields.first().map(String::as_str), Some("name"));
        assert_eq!(all[0].fields.last().map(String::as_str), Some("color"));
        assert_eq!(dots.export(Lang::RU, Layer::Quakes, bbox, Some((0.0, 2000.0)))[0].items.len(), 1);
        // Разломы - линией с полями разлома и цветом.
        let faults = dots.export(Lang::RU, Layer::Faults, bbox, None);
        assert_eq!(faults.len(), 1);
        assert_eq!(faults[0].items.len(), 1);
        assert_eq!(faults[0].items[0].shape, data::layers::Shape::Line);
        assert_eq!(faults[0].items[0].values[0], "Пермский");
        assert_eq!(faults[0].items[0].values.last().map(String::as_str), Some("#c82828"));
        // Рамка через линию перемены дат и незагруженная строка.
        assert!(in_box((0.0, 179.5), [170.0, -1.0, -170.0, 1.0]) && !in_box((0.0, 0.0), [170.0, -1.0, -170.0, 1.0]));
        assert!(dots.export(Lang::RU, Layer::Volcanoes, bbox, None).is_empty());
    }

    /// Каталог показывает каждый слой точек ровно раз: пожары отдельно,
    /// остальные таблицей [`Layer::CATALOG`].
    #[test]
    fn catalog_rows_cover_every_layer_once() {
        let mut rows: Vec<&str> = Layer::CATALOG.iter().map(|l| l.key()).collect();
        rows.push(Layer::Fires.key());
        rows.sort_unstable();
        let mut all: Vec<&str> = Layer::ALL.iter().map(|l| l.key()).collect();
        all.sort_unstable();
        assert_eq!(rows, all);
        // Место 0 - только у пожаров.
        assert!(Layer::ALL.iter().all(|l| (l.slot() == Some(0)) == (*l == Layer::Fires)));
    }
}