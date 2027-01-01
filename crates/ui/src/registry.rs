// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Реестр слоёв каталога: одна функция - свой файл и одна строка в [`ALL`],
//! без правки центра. Правило 2 раздела «Как снять перегруз» `doc/PLAN.md`,
//! решение автора от 7 ноября 2026 года.
//!
//! Строка реестра - описание слоя ([`Entry`]): ключ настроек, название,
//! подсказка, раздел каталога, слова поиска команд, источник, легенда.
//! Включённый флажком слой - его состояние ([`Layer`]): шаг кадра,
//! картинка тайлов над картами, рисунок поверх глобуса, загрузка, подпись
//! источника. Окно обходит включённые слои реестра в каждой из этих точек
//! и не знает их по именам. Слой каталога - вариант
//! [`crate::layers::Extra::Plugged`] с номером строки реестра.

use std::sync::Arc;

use data::buildings::TileKey;
use eframe::egui;
use globe_core::DVec3;
use globe_core::camera::Camera;

use crate::i18n::Lang;
use crate::identify::Feature;
use crate::layers::Category;
use crate::thumbs::Recipe;
use crate::vector::Painter;

/// Пришедший тайл зданий: ключ и байты MVT, None - пустой тайл.
pub type Tile = (TileKey, Option<Arc<Vec<u8>>>);

/// Что нужно слою в кадре.
pub struct Ctx<'a> {
    pub lang: Lang,
    /// Время кадра, секунды.
    pub now: f64,
    /// Правый бегунок открытой шкалы времени, без шкалы - None.
    pub moment: Option<f64>,
    /// Точка взгляда (широта, долгота), высота глаза и ширина вида, метры.
    pub view: (f64, f64, f64, f64),
    /// Запрос в сеть с пределом ответа в байтах.
    pub request: &'a dyn Fn(u64) -> Box<dyn net::Request>,
    /// Камера кадра.
    pub camera: &'a Camera,
    /// Высота поверхности глобуса в точке (широта, долгота), метры.
    pub ground: &'a dyn Fn(f64, f64) -> f64,
}

/// Расстояние в пикселях от пикселя (px, py) до точки глобуса p, если
/// точка перед камерой и ближе radius.
pub fn gap(camera: &Camera, p: DVec3, px: f64, py: f64, radius: f64) -> Option<f64> {
    let (q, front) = camera.project(p);
    let gap = (q.x - px).hypot(q.y - py);
    (front && gap <= radius).then_some(gap)
}

/// Что нужно слою, когда его включают флажком.
pub struct Make<'a> {
    pub lang: Lang,
    /// Папка данных программы, у страницы - None.
    pub data_dir: Option<&'a std::path::Path>,
    /// Запрос в сеть с пределом ответа в байтах.
    pub request: &'a dyn Fn(u64) -> Box<dyn net::Request>,
}

/// Итог шага кадра.
#[derive(Debug, Default)]
pub struct Stepped {
    /// Сообщение в строку состояния.
    pub message: Option<String>,
    /// Картинка тайлов сменилась - картинки тайлов собираются заново.
    pub painters: bool,
    /// Следующий кадр не позже стольких миллисекунд: слой движется.
    pub tick: Option<u64>,
    /// Линии слоя сменились - наборы линий собираются заново.
    pub lines: bool,
}

/// Описание слоя каталога - строка реестра.
pub trait Entry: Sync {
    /// Ключ в настройках, он же строка в сохранённых флажках.
    fn key(&self) -> &'static str;
    /// Название строки, текст для перевода.
    fn name(&self) -> &'static str;
    /// Подсказка строки, текст для перевода.
    fn tip(&self) -> &'static str;
    /// Раздел каталога «Добавить данные».
    fn category(&self) -> Category;
    /// Источник - вторая строка карточки каталога.
    fn source(&self) -> &'static str;
    /// Другие слова слоя для строки «Поиск», `WORDS` модуля.
    fn words(&self) -> &'static [&'static str] {
        &[]
    }
    /// Превью карточки каталога, без него - подложка.
    fn legend(&self) -> Option<Recipe> {
        None
    }
    /// Место строки: из строк с одним местом включена только одна, новая
    /// снимает прежнюю. None - строк сколько угодно.
    fn slot(&self) -> Option<u8> {
        None
    }
    /// Строки нет у страницы: служба не отдаёт данные браузеру.
    fn desktop_only(&self) -> bool {
        false
    }
    /// Новое состояние слоя: флажок включён. Второе - сообщение в строку
    /// состояния.
    fn make(&self, cx: &Make<'_>) -> (Box<dyn Layer>, Option<String>);
}

/// Состояние включённого слоя.
pub trait Layer {
    fn atmosphere(&mut self, _: &egui::Context, _: Lang, _: bool) -> Option<(String, Vec<u8>)> {
        None
    }
    /// Шаг кадра: загрузка, движение.
    fn step(&mut self, cx: &Ctx<'_>) -> Stepped;
    /// Картинка тайлов над картами, без неё - None.
    fn painter(&self) -> Option<Painter> {
        None
    }
    /// Линии слоя в картинке наложения тайлов, как разломы «Недр».
    fn lines(&self) -> Option<Arc<Vec<data::linesets::Line>>> {
        None
    }
    /// Рисунок поверх глобуса в кадре. view - широта, долгота точки
    /// взгляда и ширина вида в метрах.
    fn paint(&self, _painter: &egui::Painter, _rect: egui::Rect, _ppp: f64, _camera: &Camera, _view: (f64, f64, f64)) {}
    /// Шкала в панели шкал вида: заголовок и цвета.
    fn legend(&self, _lang: Lang) -> Option<(String, data::gibs::Colormap)> {
        None
    }
    /// Идёт загрузка: снимок окна ждёт.
    fn busy(&self) -> bool {
        false
    }
    /// Подпись источника внизу вида: название и адрес.
    fn attribution(&self) -> Option<(&'static str, &'static str)> {
        None
    }
    /// Группа окна «Объекты» у точки щелчка (широта, долгота).
    fn identify(&self, _lang: Lang, _lat: f64, _lon: f64) -> Option<(String, Vec<Feature>)> {
        None
    }
    /// Подписи у точек глобуса: текст и точка. Окно рисует их без
    /// наложения вместе с подписями живых объектов.
    fn labels(&self) -> &[(String, DVec3)] {
        &[]
    }
    /// Точка у подписи: цвет и сторона в пикселях. None - подпись без точки.
    fn dot(&self) -> Option<([u8; 3], f32)> {
        None
    }
    /// Группа окна «Объекты» у пикселя щелчка (x, y, пикселей на точку).
    fn pick(&self, _lang: Lang, _camera: &Camera, _pixel: (f64, f64, f64)) -> Option<(String, Vec<Feature>)> {
        None
    }
    /// Объект слоя у пикселя щелчка без инструмента: его точка глобуса.
    /// Окно открывает «Объекты» у этой точки.
    fn hit(&self, _camera: &Camera, _pixel: (f64, f64, f64)) -> Option<DVec3> {
        None
    }
    /// Окно «Объекты» открыто щелчком: его группы. Слой может дозапросить
    /// сведения.
    fn clicked(&mut self, _lang: Lang, _groups: &[(String, Vec<Feature>)], _request: &dyn Fn(u64) -> Box<dyn net::Request>) {}
    /// Дополнить группы открытого окна «Объекты» пришедшими сведениями.
    fn enrich(&self, _lang: Lang, _groups: &mut [(String, Vec<Feature>)]) {}
    /// 3D-здания слоя: их строит, рисует, мерит линейкой и выгружает окно.
    fn buildings(&self) -> Option<&crate::buildings::Buildings> {
        None
    }
    fn buildings_mut(&mut self) -> Option<&mut crate::buildings::Buildings> {
        None
    }
    /// Свои тайлы зданий: нужные ключи и пришедшие за кадр тайлы. None -
    /// тайлы векторной основы общим загрузчиком окна.
    fn building_tiles(&mut self, _keys: &[TileKey], _now: f64, _request: &dyn Fn(u64) -> Box<dyn net::Request>) -> Option<Vec<Tile>> {
        None
    }
    /// Слой снят: убрать его сетки из видеокарты.
    fn clear(&mut self, _globe: &mut render::Globe) {}
    /// Живые объекты слоя: их точки, модели и камеру следом ведёт окно.
    fn live(&self) -> Option<&crate::live::Live> {
        None
    }
    fn live_mut(&mut self) -> Option<&mut crate::live::Live> {
        None
    }
    /// Спутники слоя: их точки, выбор, виток и камеру следом ведёт окно.
    fn satellites(&self) -> Option<&crate::satellites::Satellites> {
        None
    }
    fn satellites_mut(&mut self) -> Option<&mut crate::satellites::Satellites> {
        None
    }
}

/// Слои реестра по порядку строк каталога. Новый слой - одна строка.
/// Строка стоит под признаком своей темы (`crates/ui/Cargo.toml`):
/// сборка без темы её не показывает. Википедия и здания - ядро просмотра.
pub static ALL: &[&dyn Entry] = &[
    #[cfg(feature = "earth")]
    &crate::mining::ENTRY,
    #[cfg(feature = "live")]
    &crate::currents::ENTRY,
    #[cfg(feature = "live")]
    &crate::weather::ENTRIES[0],
    #[cfg(feature = "live")]
    &crate::weather::ENTRIES[1],
    #[cfg(feature = "live")]
    &crate::weather::ENTRIES[2],
    #[cfg(feature = "live")]
    &crate::weather::ENTRIES[3],
    #[cfg(feature = "live")]
    &crate::weather::ENTRIES[4],
    #[cfg(feature = "live")]
    &crate::geosfp::ENTRIES[0],
    #[cfg(feature = "live")]
    &crate::geosfp::ENTRIES[1],
    #[cfg(feature = "live")]
    &crate::geosfp::ENTRIES[2],
    #[cfg(feature = "live")]
    &crate::geosfp::ENTRIES[3],
    #[cfg(feature = "live")]
    &crate::geosfp::ENTRIES[4],
    #[cfg(feature = "live")]
    &crate::geosfp::ENTRIES[5],
    #[cfg(feature = "live")]
    &crate::geosfp::ENTRIES[6],
    #[cfg(feature = "live")]
    &crate::geosfp::ENTRIES[7],
    #[cfg(feature = "live")]
    &crate::geosfp::ENTRIES[8],
    #[cfg(feature = "earth")]
    &crate::jaxa::ENTRIES[0],
    #[cfg(feature = "earth")]
    &crate::jaxa::ENTRIES[1],
    #[cfg(feature = "earth")]
    &crate::jaxa::ENTRIES[2],
    #[cfg(feature = "earth")]
    &crate::jaxa::ENTRIES[3],
    #[cfg(feature = "earth")]
    &crate::jaxa::ENTRIES[4],
    #[cfg(feature = "earth")]
    &crate::jaxa::ENTRIES[5],
    #[cfg(feature = "earth")]
    &crate::jaxa::ENTRIES[6],
    &crate::wiki::ENTRY,
    &crate::buildings::ENTRY,
    &crate::overture::ENTRY,
    #[cfg(feature = "earth")]
    &crate::munis::ENTRY,
    #[cfg(feature = "live")]
    &crate::live::ENTRIES[0],
    #[cfg(feature = "live")]
    &crate::live::ENTRIES[1],
    #[cfg(feature = "live")]
    &crate::live::ENTRIES[2],
    #[cfg(feature = "live")]
    &crate::satellites::ENTRY,
];

/// Строка реестра номер n.
pub fn get(n: usize) -> Option<&'static dyn Entry> {
    ALL.get(n).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::Extra;

    #[test]
    fn registry_rows_are_catalog_rows_with_their_keys() {
        let keys: Vec<&str> = ALL.iter().map(|e| e.key()).collect();
        let mut unique = keys.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), keys.len(), "ключи реестра повторяются: {keys:?}");
        for (n, e) in ALL.iter().enumerate() {
            // Ключ настроек прежний: сохранённый флажок находит строку.
            assert_eq!(Extra::from_key(e.key()), Some(Extra::Plugged(n)));
            assert_eq!(Extra::Plugged(n).name(), e.name());
            // Название и подсказка переведены.
            let ru = Lang::from_code("ru").unwrap_or(Lang::EN);
            assert_ne!(crate::i18n::tr(ru, e.name()), e.name(), "нет перевода «{}»", e.name());
            assert_ne!(crate::i18n::tr(ru, e.tip()), e.tip(), "нет перевода подсказки «{}»", e.name());
            assert!(!e.source().is_empty());
        }
        // Ключи прежние: сохранённые флажки и сцены находят строки.
        let mut kept = vec!["wiki", "buildings", "overture"];
        if cfg!(feature = "earth") {
            kept.extend(["mining", "munis", "jaxa_lst", "jaxa_sst", "jaxa_ndvi", "jaxa_chla", "jaxa_precip", "jaxa_smc", "jaxa_aod"]);
        }
        if cfg!(feature = "live") {
            kept.extend(["currents", "weather_temperature", "weather_wind", "weather_aurora", "vessels", "aircraft", "trains", "satellites"]);
        }
        for key in kept {
            assert!(matches!(Extra::from_key(key), Some(Extra::Plugged(_))), "{key}");
        }
    }
}
