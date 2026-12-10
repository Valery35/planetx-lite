// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Действия программы для строки «Поиск» и Ctrl+K, перенос
//! `ui/commands.py` модуля.
//!
//! Слои, каталог, окна, инструменты панели значков и демо находятся по
//! названию или по другому слову и выполняются из подсказки или по Enter.
//! Подсказка - `scene::searchbar::Suggestion` вида Action, ключ -
//! [`Command`], приписка note - что сделает действие: «включить»,
//! «открыть окно». Слова не показываются и не переводятся: в них русские
//! и английские названия и близкие слова, как у модуля. Действий QGIS,
//! тел глобуса и слоёв, которых у Lite нет, здесь нет.

use scene::searchbar::Suggestion;

use crate::i18n::{Lang, tr};
use crate::layers::Extra;

/// Действие строки «Поиск».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Layer(Extra),
    Catalog,
    Ruler,
    Place,
    SaveView,
    Snapshot,
    CopyView,
    Record,
    Time,
    Identify,
    Properties,
    Sources,
    About,
    SceneSave,
    SceneOpen,
    /// Выгрузка вида файлом GLB.
    ExportGltf,
    /// Выгрузка вида набором 3D Tiles.
    ExportTiles,
    Fullscreen,
    Share,
    /// Окно «Снимки событий».
    Events,
    /// Окно «Треки».
    Tracks,
    /// Окно «Аддины».
    Addins,
    /// Окно «Помощник».
    Assistant,
    /// «Моё место» по геолокации страницы.
    MyLocation,
    /// Демо: раздел и номер в разделе `crate::demos::MENU`.
    Demo(usize, usize),
    /// «Горизонтали вида в Мои слои», `here:contours` модуля.
    ViewContours,
}

impl Command {
    /// Ключ подсказки, как у модуля: «layer:air», «tool:ruler».
    pub fn key(self) -> String {
        match self {
            Self::Layer(e) => format!("layer:{}", e.key()),
            Self::Catalog => "open:gallery".into(),
            Self::Ruler => "tool:ruler".into(),
            Self::Place => "tool:place".into(),
            Self::SaveView => "tool:save_view".into(),
            Self::Snapshot => "tool:snapshot".into(),
            Self::CopyView => "tool:copy_view".into(),
            Self::Record => "tool:record".into(),
            Self::Time => "tool:time".into(),
            Self::Identify => "tool:identify".into(),
            Self::Properties => "tool:properties".into(),
            Self::Sources => "tool:sources".into(),
            Self::About => "tool:about".into(),
            Self::SceneSave => "tool:scene_save".into(),
            Self::SceneOpen => "tool:scene_open".into(),
            Self::ExportGltf => "tool:export_gltf".into(),
            Self::ExportTiles => "tool:export_tiles".into(),
            Self::Fullscreen => "tool:fullscreen".into(),
            Self::Share => "tool:share".into(),
            Self::Events => "open:events".into(),
            Self::Tracks => "open:tracks".into(),
            Self::Addins => "open:addins".into(),
            Self::Assistant => "tool:assistant".into(),
            Self::MyLocation => "tool:my_location".into(),
            Self::Demo(s, d) => format!("demo:{s}:{d}"),
            Self::ViewContours => "here:contours".into(),
        }
    }

    /// Действие по ключу подсказки.
    pub fn from_key(key: &str) -> Option<Self> {
        let mut all: Vec<Command> = Extra::all().into_iter().map(Command::Layer).collect();
        all.extend([
            Command::Catalog,
            Command::Ruler,
            Command::Place,
            Command::SaveView,
            Command::Snapshot,
            Command::CopyView,
            Command::Record,
            Command::Time,
            Command::Identify,
            Command::Properties,
            Command::Sources,
            Command::About,
            Command::SceneSave,
            Command::SceneOpen,
            Command::ExportGltf,
            Command::ExportTiles,
            Command::Fullscreen,
            Command::Share,
            Command::Events,
            Command::Tracks,
            Command::Addins,
            Command::Assistant,
            Command::MyLocation,
            Command::ViewContours,
        ]);
        for (s, section) in crate::demos::MENU.iter().enumerate() {
            all.extend((0..section.demos.len()).map(|d| Command::Demo(s, d)));
        }
        all.into_iter().find(|c| c.key() == key)
    }
}

/// Что сейчас включено: от этого «включить» или «выключить».
#[derive(Debug, Clone, Default)]
pub struct Now {
    pub extras: std::collections::BTreeSet<Extra>,
    pub recording: bool,
    /// Шкала времени доступна и открыта.
    pub time: Option<bool>,
    pub identify: bool,
    /// Горизонтали включены: команда «Горизонтали вида в Мои слои».
    pub contours: bool,
}

/// Другие слова слоёв, `WORDS` модуля.
fn layer_words(extra: Extra) -> &'static [&'static str] {
    match extra {
        Extra::Stars => &["звёзды", "небо", "млечный путь", "stars", "milky way"],
        Extra::Air => &["атмосфера", "воздух", "дымка", "гало", "atmosphere", "haze", "air"],
        Extra::Sun => &["ночь", "день", "освещение", "тень", "огни городов", "sun", "night", "city lights"],
        Extra::Grid => &["сетка", "градусы", "экватор", "graticule", "grid"],
        Extra::Geoid => &["геоид", "фигура земли", "egm2008", "geoid"],
        Extra::Paleo => &["палеогеография", "палеокарта", "древние материки", "пангея", "paleogeography", "paleomap", "pangaea"],
        Extra::Cutaway => &["разрез земли", "разрез", "ядро", "мантия", "кора", "cutaway", "core", "mantle", "crust"],
        Extra::Plugged(n) => crate::registry::get(n).map_or(&[], |e| e.words()),
        Extra::Map(_) | Extra::Dots(_) => key_words(extra.key()),
    }
}

/// Слова слоёв каталога по ключу, `WORDS` модуля.
fn key_words(key: &str) -> &'static [&'static str] {
    match key {
        "glim" => &["литология", "литологическая карта", "породы", "типы пород", "glim", "lithology", "rock types"],
        "emag" => &["магнитные аномалии", "магнитка", "аэромагнитка", "магниторазведка", "emag", "magnetic anomaly"],
        "gravity" => &["сила тяжести", "гравитация", "гравиметрия", "аномалии силы тяжести", "xgm2019e", "gravity", "free-air"],
        "bouguer" => &["буге", "аномалия буге", "аномалии буге", "bouguer"],
        "iscgem" => &["исторические землетрясения", "землетрясения 1904", "каталог землетрясений", "iscgem", "historical earthquakes"],
        "seafloor_age" => &["возраст дна", "возраст океанического дна", "возраст коры", "спрединг", "seafloor age", "ocean age"],
        "heatflow" => &["тепловой поток", "геотермия", "теплопоток", "heat flow", "geothermal"],
        "worldcover" => &["покрытие земель", "растительность", "лес", "пашня", "застройка", "землепользование", "worldcover", "land cover"],
        "ftw_2025" => &["границы полей", "поля", "пашня 2025", "fields of the world", "field boundaries"],
        "ftw_2024" => &["границы полей 2024", "поля 2024", "пашня 2024", "field boundaries 2024"],
        "water_transitions" => &["изменения воды", "исчезнувшие озёра", "новые водохранилища", "обмеление", "water change", "water transitions"],
        "soil_clay" => &["глина", "почвы", "почва", "гранулометрия", "soilgrids", "clay", "soil"],
        "soil_sand" => &["песок", "песчаные почвы", "sand"],
        "soil_soc" => &["органический углерод", "гумус", "углерод почвы", "soil carbon", "soc"],
        "soil_ph" => &["кислотность", "ph", "кислые почвы", "soil ph", "acidity"],
        "sea_marks" => &["морские знаки", "буи", "маяки", "фарватер", "openseamap", "sea marks", "buoys"],
        "hiking" => &["пешие маршруты", "тропы", "туризм", "походы", "hiking", "trails"],
        "cycling" => &["велосипед", "веломаршруты", "cycling", "bike routes"],
        "temperature" => &["температура", "жара", "temperature"],
        "mtb" => &["горный велосипед", "маунтинбайк", "mtb", "mountain bike"],
        "slopes" => &["горные лыжи", "горнолыжные трассы", "лыжни", "лыжи", "ski slopes", "pistes"],
        "riding" => &["конные маршруты", "лошади", "riding", "horse"],
        "metar" => &["метеостанции", "погода", "наблюдения", "metar", "speci", "weather stations"],
        "quakes" => &["землетрясения", "сейсмика", "очаги", "earthquakes"],
        "volcanoes" => &["вулканы", "вулкан", "извержения", "gvp", "volcanoes", "volcano"],
        "fires" => &["пожары", "огонь", "fires", "firms"],
        "plates" => &["тектоника", "плиты", "plates", "tectonics"],
        "faults" => &["разломы", "активные разломы", "сбросы", "надвиги", "сдвиги", "gem", "faults", "active faults"],
        "cables" => &["подводные кабели", "кабели", "submarine cables"],
        "deposits" => &["полезные ископаемые", "руды", "рудники", "usgs", "mrds", "minerals", "deposits"],
        "magpoles" => &["магнитный полюс", "магнитные полюса", "компас", "геомагнетизм", "igrf", "magnetic pole", "compass"],
        "magdecl" => &["склонение", "изогоны", "линии склонения", "агона", "магнитное склонение", "declination", "isogonic"],
        "platemotion" => &["скорости плит", "движение плит", "дрейф", "дрейф континентов", "morvel", "plate motion"],
        "plants" => &["электростанции", "энергетика", "тэц", "гэс", "аэс", "power plants"],
        "osm_mines" => &["шахты", "карьеры", "mines", "quarries"],
        "infra_osm" => &["лэп", "электросети", "подстанции", "трубопроводы", "газопровод", "нефтепровод", "power lines", "pipelines"],
        _ => &[],
    }
}

/// Подсказки всех действий на языке интерфейса, `build` модуля.
pub fn actions(lang: Lang, now: &Now) -> Vec<Suggestion> {
    let mut out = Vec::new();
    let mut add = |c: Command, title: &str, note: &str, words: &[&str]| {
        out.push(Suggestion::action(&c.key(), title, note, words));
    };
    let on_off = |on: bool| if on { tr(lang, "turn off") } else { tr(lang, "turn on") };
    for extra in Extra::all().into_iter().filter(|e| !e.desktop_only()) {
        let on = now.extras.contains(&extra);
        add(Command::Layer(extra), tr(lang, extra.name()), on_off(on), layer_words(extra));
    }
    add(
        Command::Catalog,
        tr(lang, "Add data"),
        tr(lang, "open the catalogue"),
        &["витрина", "каталог", "gallery", "карты и слои", "add data"],
    );
    let open = tr(lang, "open the window");
    let run = tr(lang, "run");
    add(Command::Ruler, tr(lang, "Ruler"), open, &["измерить", "расстояние", "площадь", "длина", "ruler", "measure"]);
    add(
        Command::Place,
        tr(lang, "New placemark"),
        open,
        &["метка", "путь", "многоугольник", "круг", "нарисовать", "placemark", "path", "polygon"],
    );
    add(Command::SaveView, tr(lang, "Save view"), run, &["закладка", "вид", "bookmark"]);
    add(Command::Snapshot, tr(lang, "View snapshot"), open, &["скриншот", "картинка", "png", "screenshot"]);
    add(
        Command::CopyView,
        tr(lang, "Copy the view to the clipboard"),
        run,
        &["копия экрана", "копия вида", "скриншот", "буфер обмена", "copy", "clipboard", "screenshot"],
    );
    add(
        Command::Record,
        tr(lang, "Record a flight"),
        if now.recording { tr(lang, "stop") } else { tr(lang, "start") },
        &["тур", "запись", "облёт", "tour", "record"],
    );
    if let Some(open_now) = now.time {
        add(
            Command::Time,
            tr(lang, "Time slider"),
            if open_now { tr(lang, "close") } else { tr(lang, "open") },
            &["время", "дата", "time", "timeline"],
        );
    }
    add(Command::Identify, tr(lang, "Identify features"), on_off(now.identify), &["опрос", "сведения", "identify"]);
    add(
        Command::Properties,
        tr(lang, "View properties"),
        open,
        &["настройки", "рельеф", "подписи", "язык", "settings", "properties"],
    );
    add(
        Command::Sources,
        tr(lang, "Data sources"),
        open,
        &["подложка", "основа", "рельеф", "dem", "sources", "basemap"],
    );
    add(Command::About, tr(lang, "About"), open, &["версия", "about", "version"]);
    add(
        Command::Events,
        tr(lang, "Event imagery"),
        open,
        &["снимки событий", "землетрясение", "наводнение", "ураган", "пожар", "vantor", "maxar", "planet", "disaster", "earthquake", "flood"],
    );
    add(
        Command::Tracks,
        tr(lang, "Tracks"),
        open,
        &["треки", "трек", "gps", "время", "самосвалы", "движение", "tracks", "track", "gps", "motion"],
    );
    if cfg!(feature = "addins") {
        add(
            Command::Addins,
            tr(lang, "Add-ins"),
            open,
            &["аддины", "аддин", "расширения", "плагины", "модули", "буфер", "add-ins", "addins", "plugins", "extensions"],
        );
    }
    add(
        Command::Assistant,
        tr(lang, "Assistant"),
        open,
        &["помощник", "ии", "ai", "чат", "claude", "модель", "assistant", "chat", "llm"],
    );
    if crate::gps::Gps::available() {
        add(
            Command::MyLocation,
            tr(lang, "My location"),
            run,
            &["моё место", "мое место", "где я", "gps", "геолокация", "трек", "my location", "where am i", "gps", "location"],
        );
    }
    if now.contours {
        add(Command::ViewContours, tr(lang, crate::edition::to_layers("Contours of the view to My layers")), run, &["горизонтали", "изолинии", "рельеф", "contours", "isolines"]);
    }
    add(Command::SceneSave, tr(lang, "Save Scene"), open, &["сцена", "scene"]);
    add(Command::SceneOpen, tr(lang, "Open Scene"), open, &["сцена", "scene"]);
    add(Command::ExportGltf, tr(lang, "Export to glTF"), open, &["выгрузить", "выгрузка", "gltf", "glb", "export", "3d"]);
    add(Command::ExportTiles, tr(lang, "Export to 3D Tiles"), open, &["выгрузить", "выгрузка", "3d tiles", "tileset", "cesium", "export"]);
    // У страницы полный экран - средствами браузера.
    if !cfg!(target_arch = "wasm32") {
        add(
            Command::Fullscreen,
            tr(lang, "Full screen"),
            run,
            &["полный экран", "весь экран", "показ", "презентация", "f11", "fullscreen", "full screen", "presentation"],
        );
    }
    add(
        Command::Share,
        tr(lang, "Share view"),
        open,
        &["html", "страница", "браузер", "отправить", "share", "web", "page", "browser"],
    );
    for (s, section) in crate::demos::MENU.iter().enumerate() {
        for (d, demo) in section.demos.iter().enumerate() {
            add(Command::Demo(s, d), tr(lang, demo.en), tr(lang, "open the demo"), &["демо", "пример", "demo"]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::{Command, Now, actions};
    use crate::i18n::Lang;
    use scene::searchbar as sb;

    #[test]
    fn keys_round_trip_and_words_find() {
        let now = Now { time: Some(false), ..Now::default() };
        for s in actions(Lang::EN, &now) {
            assert!(Command::from_key(&s.key).is_some(), "{}", s.key);
        }
        let found = sb::suggestions("измерить", &[], &[], sb::LIMIT, &actions(Lang::RU, &now));
        assert_eq!(Command::from_key(&found[0].key), Some(Command::Ruler));
        let found = sb::suggestions("самосвалы", &[], &[], sb::LIMIT, &actions(Lang::RU, &now));
        assert!(found.iter().any(|s| matches!(Command::from_key(&s.key), Some(Command::Demo(..)))));
    }
}
