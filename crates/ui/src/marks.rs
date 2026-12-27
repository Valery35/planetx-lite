// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Метки открытой сцены на глобусе.
//!
//! Сцена `.planetx`, KML или KMZ читается крейтом `scene`. Видимые метки
//! становятся объектами `scene::features::Shape`: пути и многоугольники
//! садятся на рельеф и уходят в видеокарту сетками `render::FeatureMesh`,
//! точки рисует система надписей, как в модуле. Записанный тур - позы
//! камеры, его путь не рисуется.
//!
//! Сетки садятся на высоты, которые есть на момент сборки. Пришли новые
//! высоты - сетки собираются заново, не чаще раза в [`REBUILD_PAUSE`].

use globe_core::navigation::Pose;
use render::{FeatureMesh, PictureMesh};
use scene::overlays;

use crate::pictures;
use scene::features::{self, Kind, Shape};
use scene::kml::{self, Folder, Item, Place};
use scene::when::{self, Time};
use terrain::HeightStore;

/// Путь строки «Временные метки»: первая строка корня.
pub const TEMPORARY: [usize; 1] = [0];

/// Пауза между пересадками сеток на новые высоты, секунды.
pub const REBUILD_PAUSE: f64 = 0.5;

/// Точка метки для системы надписей: название, широта, долгота, цвет
/// подписи и цвет значка (IconStyle, без него - жёлтый, как значок
/// строки в «Моих метках»).
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub color: [u8; 4],
    pub icon: [u8; 4],
}

/// Открытый файл: дерево меток и поза камеры сцены.
pub struct Opened {
    pub tree: Folder,
    pub pose: Option<Pose>,
    pub name: String,
    /// Тело сцены `.planetx`, у прочих файлов None - тело не меняется.
    /// «sky» - вид неба.
    pub body: Option<String>,
    /// Взгляд сцены неба: прямое восхождение, склонение, поле зрения.
    pub sky: Option<[f64; 3]>,
    /// Строки слоёв сцены: ключ каталога и включена ли.
    pub extras: Vec<(String, bool)>,
    /// Вся сцена `.planetx`: вид, время и слои хозяина. У прочих файлов
    /// None.
    pub scene: Option<scene::scene::Scene>,
}

/// Открыть сцену `.planetx`, KML или KMZ из байтов файла. name - имя
/// файла, по нему различается сцена.
pub fn open(bytes: &[u8], name: &str) -> Result<Opened, String> {
    let lower = name.to_lowercase();
    #[cfg(feature = "addins")]
    if lower.ends_with(".csv") {
        // Точки CSV читает встроенный аддин в песочнице.
        let points = addin_host::Addin::load(addin_host::CSV_POINTS).and_then(|mut a| a.read_points(bytes))?;
        let mut tree = Folder::new(name);
        for (n, p) in points.iter().enumerate() {
            let label = if p.name.is_empty() { format!("{} {}", name, n + 1) } else { p.name.clone() };
            tree.children.push(Item::Place(Place::new(&label, Kind::Point, vec![(p.lat, p.lon)])));
        }
        let all: Vec<(f64, f64)> = points.iter().map(|p| (p.lat, p.lon)).collect();
        return Ok(Opened { tree, pose: fit_points(&all, 45.0, 1.6), name: name.to_string(), body: None, sky: None, extras: Vec::new(), scene: None });
    }
    if lower.ends_with(".gpkg") {
        let layers = data::layers::read(bytes.to_vec(), name)?;
        let tree = crate::gpkg::folder(layers, name);
        let points: Vec<(f64, f64)> = timed_shapes(&tree).iter().flat_map(|(s, _)| s.points.iter().copied()).collect();
        // Камера - к охвату всех объектов.
        let pose = fit_points(&points, 45.0, 1.6);
        return Ok(Opened { tree, pose, name: name.to_string(), body: None, sky: None, extras: Vec::new(), scene: None });
    }
    if lower.ends_with(".planetx") {
        let (scene, places) = scene::scene::read_scene(bytes).map_err(|e| format!("{e:?}"))?;
        let [lat, lon, distance, heading, tilt] = scene.camera;
        // Корень дерева меток - название папки сцены, как `ui/scene.py`
        // модуля, без него - название сцены.
        let root = if scene.places.is_empty() { &scene.name } else { &scene.places };
        let tree = if places.is_empty() { Folder::new(root) } else { kml::read_file(&places, root).map_err(|e| format!("{e:?}"))? };
        let title = if scene.name.is_empty() { name.to_string() } else { scene.name.clone() };
        return Ok(Opened {
            tree,
            pose: Some(Pose::new(lat, lon, distance, heading, tilt)),
            name: title,
            sky: scene.sky(),
            extras: scene.extras(),
            body: Some(scene.body.clone()),
            scene: Some(scene),
        });
    }
    let tree = kml::read_file(bytes, name).map_err(|e| format!("{e:?}"))?;
    let pose = tree.view.map(|v| Pose::new(v[0], v[1], v[2], v[3], v[4]));
    Ok(Opened { tree, pose, name: name.to_string(), body: None, sky: None, extras: Vec::new(), scene: None })
}

/// Папка по пути номеров детей, пустой путь - корень.
fn folder_at_mut<'a>(folder: &'a mut Folder, path: &[usize]) -> Option<&'a mut Folder> {
    match path.split_first() {
        None => Some(folder),
        Some((first, rest)) => match folder.children.get_mut(*first)? {
            Item::Folder(f) => folder_at_mut(f, rest),
            _ => None,
        },
    }
}

/// Объект глобуса по метке KML.
pub fn shape_of(place: &Place) -> Shape {
    let mut s = Shape::new(place.kind, place.points.clone());
    s.color = place.color;
    s.width = place.width;
    s.fill = place.fill;
    s.name = place.name.clone();
    s.height = place.height;
    s.extrude = place.extrude;
    s.icon = place.icon.clone();
    s.alts = place.alts.clone();
    s.flow = place.flow;
    s.mode = place.mode.clone();
    s.holes = place.holes.clone();
    s.icon_scale = place.icon_scale;
    s.label_color = place.label_color;
    s.label_scale = place.label_scale;
    s.icon_heading = place.icon_heading;
    s.highlight = place.highlight.clone();
    s.model = crate::tool::solid::metadata(place).to_owned();
    s
}

/// Видимые метки дерева: папка со снятым флажком скрывает всё внутри.
/// Записанные туры не рисуются.
pub fn visible_shapes(folder: &Folder) -> Vec<Shape> {
    timed_shapes(folder).into_iter().map(|(s, _)| s).collect()
}

/// Видимые метки дерева с их временем.
pub fn timed_shapes(folder: &Folder) -> Vec<(Shape, Option<Time>)> {
    let mut out = Vec::new();
    collect(folder, &mut out);
    out
}

fn collect(folder: &Folder, out: &mut Vec<(Shape, Option<Time>)>) {
    for item in &folder.children {
        match item {
            Item::Folder(f) if f.visible => collect(f, out),
            Item::Place(p) if p.visible && p.tour.is_none() && !p.points.is_empty() => {
                out.push((shape_of(p), p.time.clone()));
            }
            _ => {}
        }
    }
}

/// Объекты в окне шкалы времени: метки вне окна скрыты, путь
/// с промежутком времени вырос на долю, прошедшую к концу окна. Без
/// окна - все.
pub fn in_window(shapes: &[(Shape, Option<Time>)], window: Option<(f64, f64)>) -> Vec<Shape> {
    shapes
        .iter()
        .filter(|(_, t)| window.is_none_or(|(lo, hi)| when::visible(t.as_ref(), lo, hi)))
        .map(|(s, t)| match window {
            Some((_, hi)) => features::grown(s, when::share(t.as_ref(), hi)).into_owned(),
            None => s.clone(),
        })
        .collect()
}

/// Сетка объекта для видеокарты, None у точки без стойки.
pub fn mesh(shape: &Shape, heights: &HeightStore) -> Option<FeatureMesh> {
    let geo = features::geometry(shape)?;
    let heights_at = |lats: &[f64], lons: &[f64]| -> Vec<f64> {
        let points: Vec<(f64, f64)> = lats.iter().copied().zip(lons.iter().copied()).collect();
        heights.heights_at(&points, true)
    };
    let geo = crate::tool::solid::geometry(shape, geo, &heights_at);
    let xyz = features::vertices(&geo, shape.height, Some(&heights_at), features::altitude_mode(shape), None, 1.0);
    let (center, offsets) = features::centered(&xyz);
    Some(FeatureMesh { side: render::Side::Both,
        center,
        offsets,
        lines: geo.lines,
        fill: geo.triangles,
        walls: geo.wall,
        line_color: shape.color,
        fill_color: shape.fill.or_else(|| (!shape.model.is_empty()).then_some(shape.color)),
        width: shape.width as f32,
    })
}

/// Ближе этого расстояния перелёт к точке без вида не подходит, метры,
/// как поиск места модуля.
pub const POINT_DISTANCE: f64 = 3000.0;

/// Поза для перелёта к метке, как `place_stop` модуля: вид метки,
/// без него точка с [`POINT_DISTANCE`], путь и многоугольник целиком
/// в кадре. None у метки без точек.
pub fn place_pose(place: &Place, fov_y: f64, aspect: f64) -> Option<Pose> {
    if let Some(v) = place.view {
        return Some(Pose::new(v[0], v[1], v[2], v[3], v[4]));
    }
    fit_points(&place.points, fov_y, aspect)
}

/// Поза над точками: одна точка - с [`POINT_DISTANCE`], несколько -
/// их охват целиком в кадре, взгляд отвесный.
pub fn fit_points(points: &[(f64, f64)], fov_y: f64, aspect: f64) -> Option<Pose> {
    match points {
        [] => None,
        [(lat, lon)] => Some(Pose::new(*lat, *lon, POINT_DISTANCE, 0.0, 0.0)),
        _ => {
            let south = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
            let north = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
            let lons: Vec<f64> = points.iter().map(|p| p.1).collect();
            let (west, east) = globe_core::flight::lon_span(&lons);
            let (lat, lon, d) = globe_core::flight::fit_view(west, south, east, north, fov_y, aspect);
            Some(Pose::new(lat, lon, d.max(POINT_DISTANCE), 0.0, 0.0))
        }
    }
}

/// Поза для перелёта к папке: её вид, без него - охват её меток.
pub fn folder_pose(folder: &Folder, fov_y: f64, aspect: f64) -> Option<Pose> {
    if let Some(v) = folder.view {
        return Some(Pose::new(v[0], v[1], v[2], v[3], v[4]));
    }
    let mut places = Vec::new();
    all_places(folder, &mut places);
    match places.as_slice() {
        [one] => place_pose(one, fov_y, aspect),
        _ => fit_points(&places.iter().flat_map(|p| p.points.iter().copied()).collect::<Vec<_>>(), fov_y, aspect),
    }
}

fn all_places<'a>(folder: &'a Folder, out: &mut Vec<&'a Place>) {
    for item in &folder.children {
        match item {
            Item::Folder(f) => all_places(f, out),
            Item::Place(p) if p.tour.is_none() => out.push(p),
            _ => {}
        }
    }
}

/// Строка дерева по пути номеров детей от корня.
pub fn item_at<'a>(folder: &'a Folder, path: &[usize]) -> Option<&'a Item> {
    let (first, rest) = path.split_first()?;
    let item = folder.children.get(*first)?;
    match (item, rest.is_empty()) {
        (_, true) => Some(item),
        (Item::Folder(f), false) => item_at(f, rest),
        _ => None,
    }
}

/// Строка дерева для правки по пути номеров детей от корня.
fn item_at_mut<'a>(folder: &'a mut Folder, path: &[usize]) -> Option<&'a mut Item> {
    let (last, parent) = path.split_last()?;
    folder_at_mut(folder, parent)?.children.get_mut(*last)
}

/// Флажок строки: видимость метки, папки или наложения.
/// Название строки дерева.
fn item_name(item: &Item) -> &str {
    match item {
        Item::Folder(f) => &f.name,
        Item::Place(p) => &p.name,
        Item::Overlay(o) => &o.name,
    }
}

fn visible_mut(item: &mut Item) -> &mut bool {
    match item {
        Item::Folder(f) => &mut f.visible,
        Item::Place(p) => &mut p.visible,
        Item::Overlay(o) => &mut o.visible,
    }
}

/// Флажки дерева как у модуля (`ui/panel.py` `_fill`, `_update_checks`,
/// `core/placetree.radio_states`), решение автора от 6 ноября 2026 года.
/// Прежде флажки шли по правилам KML: папка детям флажок не передавала,
/// снятая скрывала отмеченных детей, «частично» не было, и флажки
/// «Моих меток» вели себя иначе, чем у «Моих слоёв».
///
/// Метка рисуется по своему флажку. Флажок обычной папки - сумма детей:
/// все, никого или часть (None), щелчок ставит или снимает всех. Пустая
/// папка и папка без раскрытия (checkHideChildren) держат свой флажок,
/// у второй он переходит на всё содержимое. Папка-переключатель отмечена,
/// пока виден ребёнок, снятая гасит всех, отмеченная включает первого.
/// Состояние флажка строки: Some(вкл), None - отмечена часть детей.
pub fn check_state(item: &Item) -> Option<bool> {
    match item {
        Item::Folder(f) => folder_state(f, 0),
        Item::Place(p) => Some(p.visible),
        Item::Overlay(o) => Some(o.visible),
    }
}

/// Состояние флажка папки, skip первых детей не считаются: у корня это
/// «Временные метки» со своим флажком.
pub fn folder_state(folder: &Folder, skip: usize) -> Option<bool> {
    let kids = folder.children.get(skip..).unwrap_or_default();
    if kids.is_empty() || !folder.expandable {
        return Some(folder.visible);
    }
    if folder.radio {
        return Some(kids.iter().any(|k| check_state(k) != Some(false)));
    }
    let mut states = kids.iter().map(check_state);
    let first = states.next().flatten();
    if first.is_some() && states.all(|s| s == first) { first } else { None }
}

/// Поставить или снять флажок строки со всем, что она передаёт детям.
pub fn set_checked(item: &mut Item, on: bool) {
    match item {
        Item::Folder(f) => set_folder(f, on, 0),
        Item::Place(p) => p.visible = on,
        Item::Overlay(o) => o.visible = on,
    }
}

fn set_folder(folder: &mut Folder, on: bool, skip: usize) {
    folder.visible = on;
    let expandable = folder.expandable;
    let radio = folder.radio;
    let Some(kids) = folder.children.get_mut(skip..) else {
        return;
    };
    if radio && expandable && !kids.is_empty() {
        if !on {
            kids.iter_mut().for_each(|k| set_checked(k, false));
        } else if !kids.iter().any(|k| check_state(k) != Some(false))
            && let Some(first) = kids.first_mut()
        {
            set_checked(first, true);
        }
        return;
    }
    kids.iter_mut().for_each(|k| set_checked(k, on));
}

/// Снятая папка из файла гасит своё содержимое, как её показывает
/// Google Earth: с флажками модуля отмеченные дети снятой папки иначе
/// появились бы на глобусе. Только при открытии и вставке.
pub fn hide_inside_hidden(folder: &mut Folder) {
    if !folder.visible {
        folder.children.iter_mut().for_each(|k| set_checked(k, false));
        return;
    }
    for child in &mut folder.children {
        if let Item::Folder(f) = child {
            hide_inside_hidden(f);
        }
    }
}

/// Флажки папок по детям, снизу вверх: папка видна, пока в ней что-то
/// видно. Такой флажок уходит и в KML: снятая папка в Google Earth
/// скрыла бы отмеченных детей. skip - как у [`folder_state`].
pub fn sync_folders(folder: &mut Folder, skip: usize) {
    for child in folder.children.iter_mut().skip(skip) {
        if let Item::Folder(f) = child {
            sync_folders(f, 0);
        }
    }
    if folder.expandable && folder.children.len() > skip {
        folder.visible = folder_state(folder, skip) != Some(false);
    }
}

/// Папка-переключатель: включён ребёнок number - соседи гаснут.
pub fn radio_keep(folder: &mut Folder, number: usize) {
    if !folder.radio {
        return;
    }
    for (i, child) in folder.children.iter_mut().enumerate() {
        if i != number {
            *visible_mut(child) = false;
        }
    }
}

/// Что сделали в панели.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Сменился флажок строки по этому пути.
    Toggled(Vec<usize>),
    /// Двойной щелчок - перелёт к строке.
    Fly(Vec<usize>),
    /// Кнопка тура: тур по папке или записанный тур метки.
    Tour(Vec<usize>),
    /// Удалить строку.
    Remove(Vec<usize>),
    /// Начать переименование строки.
    /// Окно «Выдавливание» папки.
    Extrude(Vec<usize>),
    /// Окно «Батиметрия по промерам» папки.
    Sounding(Vec<usize>),
    StartRename(Vec<usize>),
    /// Новое название строки.
    Rename(Vec<usize>, String),
    /// Переименование отменено.
    CancelRename,
    /// Перетащили строки: откуда, куда, в папку или перед строкой.
    Move(Vec<Vec<usize>>, Vec<usize>, bool),
    /// Сохранить строку как KML или KMZ, пустой путь - все «Мои метки».
    SaveKml(Vec<usize>),
    /// Сохранить строку сценой с текущей камерой.
    SaveScene(Vec<usize>),
    /// Метки папки по пути, пустой путь - все «Мои метки», - тремя
    /// слоями «Моих слоёв»: точки, линии, многоугольники.
    ToLayers(Vec<usize>),
    #[cfg(feature = "import")]
    SaveGpkg(Vec<usize>),
    /// Очистить «Мои метки».
    Clear,
    /// Открыть файл в «Мои метки».
    Open,
    /// Окно свойств метки: название, описание, цвет, вершины на глобусе.
    Properties(Vec<usize>),
    /// Новая папка в папке по пути, пустой путь - в корне.
    NewFolder(Vec<usize>),
    /// Профиль высот пути.
    Profile(Vec<usize>),
    /// Разрез вниз вдоль пути.
    Section(Vec<usize>),
    /// Сохранить вид глобуса меткой в папке по пути.
    SaveView(Vec<usize>),
    /// Копировать строку текстом KML в буфер обмена.
    Copy(Vec<usize>),
    /// Вырезать строку: копия и удаление.
    Cut(Vec<usize>),
    /// Вставить скопированное в папку по пути.
    Paste(Vec<usize>),
    /// Сортировать папку от А до Я.
    Sort(Vec<usize>),
    /// Вид строки - текущая камера: «Снимок вида метки» и «папки».
    ViewSnapshot(Vec<usize>),
    /// Подменю «Добавить» папки по пути.
    Add(Vec<usize>, AddWhat),
    /// Новая папка сразу после строки.
    NewFolderAfter(Vec<usize>),
    /// Окно свойств папки.
    FolderProperties(Vec<usize>),
    /// Окно свойств наложения: картинки, фото, картинки на экране, модели.
    OverlayProperties(Vec<usize>),
    /// Картинка на поверхности - копией слоем-картинкой «Моих слоёв»,
    /// «Картинки на поверхности в проект QGIS» модуля.
    OverlayToLayers(Vec<usize>),
    /// Окно «Сетевая ссылка» папки-ссылки.
    LinkProperties(Vec<usize>),
    /// «Загрузить заново» папки-ссылки.
    ReloadLink(Vec<usize>),
    /// «Водосбор метки» пути или многоугольника.
    Catchment(Vec<usize>),
    /// «Линии стока от метки…» пути или многоугольника.
    FlowLines(Vec<usize>),
    /// «Космоснимки…» пути или многоугольника: участок - метка.
    Sentinel(Vec<usize>),
    /// «Разрез модели…» пути.
    ModelSection(Vec<usize>),
    /// «Стенка разреза модели» пути и «Вырез модели» многоугольника.
    ModelPart(Vec<usize>, crate::subsurface::PlacePart),
    /// «Сохранить в «Мои метки»» строки «Временные метки».
    TempSave,
    /// «Очистить «Временные метки»…».
    TempClear,
    /// Общее меню нескольких строк: копировать, показать или скрыть,
    /// удалить.
    CopyMany(Vec<Vec<usize>>),
    GroupMany(Vec<Vec<usize>>),
    ShowMany(Vec<Vec<usize>>, bool),
    RemoveMany(Vec<Vec<usize>>),
}

/// Пункт подменю «Добавить», `_add_menu` модуля.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddWhat {
    Folder,
    Point,
    Line,
    Polygon,
    RecordedTour,
    Ground,
    Photo,
    Screen,
    Model,
    Link,
}

/// Вид строки для меню.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowKind {
    Folder,
    Place,
    /// Путь: у него и профиль высот.
    Path,
    /// Многоугольник: у него водосбор и линии стока.
    Polygon,
    Overlay,
    /// Папка - сетевая ссылка: в меню «Загрузить заново».
    LinkFolder,
    /// Строка «Временные метки»: не удаляется и не переносится.
    Temporary,
}

/// Название корня «Мои метки».
pub fn root_name(lang: crate::i18n::Lang) -> &'static str {
    crate::i18n::tr(lang, "My Places")
}

/// Пункт меню: нажат - действие и меню закрывается.
fn item(ui: &mut eframe::egui::Ui, text: &str, action: Action, actions: &mut Vec<Action>) {
    if ui.button(text).clicked() {
        actions.push(action);
        ui.close();
    }
}

/// Подменю «Добавить» папки по пути, как `_add_menu` модуля.
fn add_menu(ui: &mut eframe::egui::Ui, lang: crate::i18n::Lang, path: &[usize], actions: &mut Vec<Action>) {
    use crate::i18n::tr;
    ui.menu_button(tr(lang, "Add"), |ui| {
        for (what, text) in [
            (AddWhat::Folder, "Folder|add"),
            (AddWhat::Point, "Placemark|add"),
            (AddWhat::Line, "Path|add"),
            (AddWhat::Polygon, "Polygon|add"),
            (AddWhat::RecordedTour, "Recorded tour"),
            (AddWhat::Ground, "Ground overlay|add"),
            (AddWhat::Photo, "Photo"),
            (AddWhat::Screen, "Screen overlay|add"),
            (AddWhat::Model, "3D model…"),
            (AddWhat::Link, "Network link…"),
        ] {
            item(ui, tr(lang, text), Action::Add(path.to_vec(), what), actions);
        }
    });
}

/// Меню правой кнопки строки, как `_menu` модуля: порядок меню папки
/// Google Earth, у метки сверху «Подлететь». Пунктов QGIS у Lite нет.
/// many - выбранные строки, если их несколько и эта среди них: тогда
/// меню общее для всех.
fn row_menu(response: &eframe::egui::Response, lang: crate::i18n::Lang, path: &[usize], tour: bool, kind: RowKind, many: &[Vec<usize>], actions: &mut Vec<Action>) {
    use crate::i18n::{tr, trf};
    response.context_menu(|ui| {
        let p = || path.to_vec();
        if many.len() > 1 {
            item(ui, tr(lang, "Copy"), Action::CopyMany(many.to_vec()), actions);
            item(ui,tr(lang,"Group selected"),Action::GroupMany(many.to_vec()),actions);
            item(ui, tr(lang, "Show selected"), Action::ShowMany(many.to_vec(), true), actions);
            item(ui, tr(lang, "Hide selected"), Action::ShowMany(many.to_vec(), false), actions);
            item(ui, &trf(lang, "Delete selected ({count})", &[("count", &many.len().to_string())]), Action::RemoveMany(many.to_vec()), actions);
            return;
        }
        if kind == RowKind::Temporary {
            // Строка не удаляется и не переименовывается.
            add_menu(ui, lang, path, actions);
            item(ui, tr(lang, "Paste"), Action::Paste(p()), actions);
            ui.separator();
            item(ui, tr(lang, "Save to My Places"), Action::TempSave, actions);
            item(ui, tr(lang, "Clear Temporary Places…"), Action::TempClear, actions);
            ui.separator();
            item(ui, tr(lang, "Save as KML…"), Action::SaveKml(p()), actions);
            item(ui, tr(lang, "Play tour"), Action::Tour(p()), actions);
            return;
        }
        if kind == RowKind::LinkFolder {
            item(ui, tr(lang, "Reload"), Action::ReloadLink(p()), actions);
        }
        item(ui, tr(lang, "Fly to"), Action::Fly(p()), actions);
        if matches!(kind, RowKind::Folder | RowKind::LinkFolder) {
            add_menu(ui, lang, path, actions);
            ui.separator();
            item(ui, tr(lang, "Cut"), Action::Cut(p()), actions);
            item(ui, tr(lang, "Copy"), Action::Copy(p()), actions);
            item(ui, tr(lang, "Paste"), Action::Paste(p()), actions);
            item(ui, tr(lang, "Delete"), Action::Remove(p()), actions);
            ui.separator();
            item(ui, tr(lang, "Open KML or KMZ…"), Action::Open, actions);
            item(ui, tr(lang, "Save as KML…"), Action::SaveKml(p()), actions);
            item(ui, tr(lang, crate::edition::to_layers("Placemarks to My layers")), Action::ToLayers(p()), actions);
            #[cfg(feature = "import")]
            item(ui, tr(lang, "Save as GeoPackage…"), Action::SaveGpkg(p()), actions);
            ui.separator();
            item(ui, tr(lang, "Snapshot folder view"), Action::ViewSnapshot(p()), actions);
            item(ui, tr(lang, "Sort A-Z"), Action::Sort(p()), actions);
            ui.separator();
            item(ui, tr(lang, "Extrusion…"), Action::Extrude(p()), actions);
            item(ui, tr(lang, "Bathymetry from soundings…"), Action::Sounding(p()), actions);
            ui.separator();
            item(ui, tr(lang, "Play tour"), Action::Tour(p()), actions);
            let props = if kind == RowKind::LinkFolder { Action::LinkProperties(p()) } else { Action::FolderProperties(p()) };
            item(ui, tr(lang, "Properties…"), props, actions);
            return;
        }
        if tour {
            item(ui, tr(lang, "Play tour"), Action::Tour(p()), actions);
        } else if kind == RowKind::Path {
            item(ui, tr(lang, "Tour along the path"), Action::Tour(p()), actions);
            item(ui, tr(lang, "Elevation profile"), Action::Profile(p()), actions);
            item(ui, tr(lang, "Section down…"), Action::Section(p()), actions);
            item(ui, tr(lang, "Model section…"), Action::ModelSection(p()), actions);
            item(ui, tr(lang, "Model section wall"), Action::ModelPart(p(), crate::subsurface::PlacePart::Section), actions);
        } else if kind == RowKind::Polygon {
            item(ui, tr(lang, "Model cut"), Action::ModelPart(p(), crate::subsurface::PlacePart::Cut), actions);
        }
        // Участок по контуру метки. У точки - меню на глобусе.
        if matches!(kind, RowKind::Path | RowKind::Polygon) {
            item(ui, tr(lang, "Satellite images…"), Action::Sentinel(p()), actions);
            item(ui, tr(lang, "Catchment of the placemark"), Action::Catchment(p()), actions);
            item(ui, tr(lang, "Flow lines from the placemark…"), Action::FlowLines(p()), actions);
        }
        item(ui, tr(lang, "Snapshot view"), Action::ViewSnapshot(p()), actions);
        if kind == RowKind::Overlay {
            item(ui, tr(lang, crate::edition::to_layers("Copy to My layers")), Action::OverlayToLayers(p()), actions);
        }
        let props = if kind == RowKind::Overlay { Action::OverlayProperties(p()) } else { Action::Properties(p()) };
        item(ui, tr(lang, "Properties…"), props, actions);
        item(ui, tr(lang, "New folder"), Action::NewFolderAfter(p()), actions);
        item(ui, tr(lang, "Cut"), Action::Cut(p()), actions);
        item(ui, tr(lang, "Copy"), Action::Copy(p()), actions);
        item(ui, tr(lang, "Paste"), Action::Paste(path[..path.len().saturating_sub(1)].to_vec()), actions);
        item(ui, tr(lang, "Delete"), Action::Remove(p()), actions);
    });
}
/// Состояние дерева в панели: выделенная строка и переименование.
#[derive(Debug, Default)]
pub struct TreeState {
    /// Выделенная строка, как текущая строка списка модуля.
    pub selected: Option<Vec<usize>>,
    /// Строка, которая переименовывается: путь и новое название.
    pub renaming: Option<(Vec<usize>, String)>,
    /// Выбранные строки Ctrl и Shift, как `selected_keys` модуля. Действуют,
    /// пока среди них есть текущая строка `selected`.
    pub chosen: Vec<Vec<usize>>,
    /// Выбранные строки кадра для подсветки.
    marked: std::collections::HashSet<Vec<usize>>,
    /// Показанные строки этого и прошлого кадра: диапазон Shift.
    rows: Vec<Vec<usize>>,
    shown: Vec<Vec<usize>>,
}

impl TreeState {
    /// Выбранные строки: несколько или одна текущая.
    pub fn picked(&self) -> Vec<Vec<usize>> {
        match &self.selected {
            Some(p) if self.chosen.contains(p) => self.chosen.clone(),
            Some(p) => vec![p.clone()],
            None => Vec::new(),
        }
    }

    fn is_picked(&self, path: &[usize]) -> bool {
        self.selected.as_deref() == Some(path) || self.marked.contains(path)
    }

    /// Щелчок по строке: простой выбирает её одну, ctrl добавляет или
    /// снимает, shift выбирает показанные строки от текущей до неё.
    pub fn click(&mut self, path: &[usize], ctrl: bool, shift: bool) {
        if shift
            && let Some(from) = self.selected.as_ref().and_then(|s| self.shown.iter().position(|r| r == s))
            && let Some(to) = self.shown.iter().position(|r| r == path)
        {
            self.chosen = self.shown.get(from.min(to)..=from.max(to)).unwrap_or(&[]).to_vec();
            return;
        }
        if ctrl {
            let mut set = self.picked();
            match set.iter().position(|p| p == path) {
                Some(i) => {
                    set.remove(i);
                    self.selected = set.last().cloned();
                }
                None => {
                    set.push(path.to_vec());
                    self.selected = Some(path.to_vec());
                }
            }
            self.chosen = set;
            return;
        }
        self.chosen.clear();
        self.selected = Some(path.to_vec());
    }
}

/// Название строки: подпись или поле переименования. Enter или щелчок
/// мимо - новое название, Esc - отмена. Щелчок выделяет строку, двойной
/// щелчок - перелёт, правая кнопка - меню. Протяжка переносит строку:
/// строка остаётся на месте, у указателя - её название, как в списке
/// модуля. Курсор над строкой обычный, ладошка - только у глобуса.
fn row_name(
    ui: &mut eframe::egui::Ui,
    text: &str,
    path: &[usize],
    (tour, kind): (bool, RowKind),
    lang: crate::i18n::Lang,
    state: &mut TreeState,
    actions: &mut Vec<Action>,
) {
    use eframe::egui;
    if let Some((at, name)) = state.renaming.as_mut().filter(|(at, _)| at.as_slice() == path) {
        let edit = ui.add(egui::TextEdit::singleline(name).desired_width(ui.available_width().max(80.0)));
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            actions.push(Action::CancelRename);
        } else if edit.lost_focus() {
            actions.push(Action::Rename(at.clone(), name.clone()));
        } else if !edit.has_focus() {
            edit.request_focus();
        }
        return;
    }
    // Фон выделения - под текстом: место под него занимается до подписи.
    let background = ui.painter().add(egui::Shape::Noop);
    let temporary = kind == RowKind::Temporary;
    let rich = if temporary { egui::RichText::new(text).strong() } else { egui::RichText::new(text) };
    let sense = if temporary { egui::Sense::click() } else { egui::Sense::click_and_drag() };
    let mut label = ui.add(egui::Label::new(rich).truncate().selectable(false).sense(sense));
    if temporary {
        label = label.on_hover_text(crate::i18n::tr(lang, "New placemarks, paths and measurements go here while this row is selected. When the program closes, the contents can be moved to My Places or deleted. A placemark to keep at once is dragged to My Places."));
    } else {
        state.rows.push(path.to_vec());
    }
    if label.hovered() || label.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
    }
    if state.is_picked(path) {
        let rect = label.rect.expand2(egui::vec2(3.0, 1.0));
        ui.painter().set(background, egui::Shape::rect_filled(rect, 2.0, crate::theme::pal().select));
    }
    if label.clicked() {
        // Клавиши - на момент отпускания кнопки, из её события: к кадру
        // щелчка Ctrl уже могут отпустить.
        let keys = ui.input(|i| {
            i.events.iter().rev().find_map(|e| match e {
                egui::Event::PointerButton { pressed: false, modifiers, .. } => Some(*modifiers),
                _ => None,
            }).unwrap_or(i.modifiers)
        });
        state.click(path, keys.command && !temporary, keys.shift && !temporary);
    } else if (label.secondary_clicked() || label.drag_started()) && !state.is_picked(path) {
        state.click(path, false, false);
    }
    if label.drag_started() {
        egui::DragAndDrop::set_payload(ui.ctx(), state.picked());
    }
    if label.dragged()
        && let Some(at) = ui.ctx().pointer_interact_pos()
    {
        // Название переносимой строки у указателя.
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("marks-drag-ghost"));
        let painter = ui.ctx().layer_painter(layer);
        let galley = painter.layout_no_wrap(text.to_string(), egui::FontId::proportional(13.0), crate::theme::pal().text);
        let rect = egui::Rect::from_min_size(at + egui::vec2(14.0, 6.0), galley.size()).expand(3.0);
        painter.rect_filled(rect, 2.0, crate::theme::pal().plate);
        painter.galley(rect.min + egui::vec2(3.0, 3.0), galley, crate::theme::pal().text);
    }
    if label.double_clicked() {
        actions.push(Action::Fly(path.to_vec()));
    }
    let many = if state.marked.contains(path) { state.chosen.as_slice() } else { &[] };
    row_menu(&label, lang, path, tour, kind, many, actions);
}

/// Строка принимает перетащенную: линия над строкой - перед ней,
/// рамка папки - в неё.
fn drop_target(ui: &eframe::egui::Ui, row: &eframe::egui::Response, path: &[usize], into: bool, actions: &mut Vec<Action>) {
    use eframe::egui;
    let Some(dragged) = row.dnd_hover_payload::<Vec<Vec<usize>>>() else {
        return;
    };
    if dragged.iter().any(|d| path.starts_with(d)) {
        return;
    }
    let stroke = egui::Stroke::new(2.0, crate::theme::pal().accent);
    if into {
        ui.painter().rect_stroke(row.rect, 2.0, stroke, egui::StrokeKind::Inside);
    } else {
        ui.painter().hline(row.rect.x_range(), row.rect.top(), stroke);
    }
    if let Some(from) = row.dnd_release_payload::<Vec<Vec<usize>>>() {
        actions.push(Action::Move((*from).clone(), path.to_vec(), into));
    }
}

/// Меню пустого места под списком, как у модуля: папка в конец «Моих
/// меток». height - высота пустого места.
pub fn empty_ui(ui: &mut eframe::egui::Ui, height: f32, lang: crate::i18n::Lang, actions: &mut Vec<Action>) {
    use crate::i18n::tr;
    let size = eframe::egui::vec2(ui.available_width(), height);
    let (_, response) = ui.allocate_exact_size(size, eframe::egui::Sense::click());
    response.context_menu(|ui| {
        item(ui, tr(lang, "New folder"), Action::NewFolder(Vec::new()), actions);
        item(ui, tr(lang, "Open KML or KMZ…"), Action::Open, actions);
        item(ui, tr(lang, "Paste"), Action::Paste(Vec::new()), actions);
    });
}

/// Строка «Временные метки» своим корнем под «Моими метками», значок
/// часов, полужирное название, как `_temp_holder` модуля.
fn temporary_ui(ui: &mut eframe::egui::Ui, folder: &mut Folder, lang: crate::i18n::Lang, state: &mut TreeState, actions: &mut Vec<Action>) {
    use eframe::egui;
    let id = ui.make_persistent_id("marks-temporary");
    let header = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let (_, head, _) = header
        .show_header(ui, |ui| {
            if crate::theme::tristate(ui, folder_state(folder, 0)).changed() {
                actions.push(Action::Toggled(TEMPORARY.to_vec()));
            }
            crate::theme::clock_icon(ui);
            row_name(ui, &folder.name, &TEMPORARY, (true, RowKind::Temporary), lang, state, actions);
        })
        .body(|ui| tree_ui(ui, folder, &mut TEMPORARY.to_vec(), 0, lang, state, actions));
    drop_target(ui, &head.response, &TEMPORARY, true, actions);
}

/// Корень «Мои метки» со звездой, флажком всего дерева и меню: открыть
/// файл, тур, очистить. Внутри - дерево [`tree_ui`], ниже - «Временные
/// метки», если они есть: temporary - первая строка корня это они.
pub fn root_ui(
    ui: &mut eframe::egui::Ui,
    root: &mut Folder,
    temporary: bool,
    lang: crate::i18n::Lang,
    state: &mut TreeState,
    actions: &mut Vec<Action>,
) {
    use eframe::egui;
    state.shown = std::mem::take(&mut state.rows);
    let many = state.selected.as_ref().is_some_and(|s| state.chosen.contains(s));
    state.marked = if many { state.chosen.iter().cloned().collect() } else { Default::default() };
    let id = ui.make_persistent_id("marks-root");
    let header = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let (_, head, _) = header
        .show_header(ui, |ui| {
            if crate::theme::tristate(ui, folder_state(root, usize::from(temporary))).changed() {
                actions.push(Action::Toggled(Vec::new()));
            }
            crate::theme::star(ui);
            let label = ui.add(
                egui::Label::new(egui::RichText::new(root_name(lang)).strong()).selectable(false).sense(egui::Sense::click()),
            );
            // Курсор обычный, как над строками дерева.
            if label.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
            }
            // Корень выделяется, как строка: его тур, меню, вставка.
            if label.clicked() || label.secondary_clicked() {
                state.selected = Some(Vec::new());
            }
            if state.selected.as_deref() == Some(&[][..]) {
                ui.painter().rect_stroke(label.rect.expand(2.0), 2.0, egui::Stroke::new(1.0, crate::theme::pal().select), egui::StrokeKind::Outside);
            }
            // Меню корня, как у модуля.
            label.context_menu(|ui| {
                use crate::i18n::tr;
                add_menu(ui, lang, &[], actions);
                ui.separator();
                item(ui, tr(lang, "Play tour"), Action::Tour(Vec::new()), actions);
                item(ui, tr(lang, "Sort A-Z"), Action::Sort(Vec::new()), actions);
                item(ui, tr(lang, "Open KML or KMZ…"), Action::Open, actions);
                item(ui, tr(lang, "Save as KML…"), Action::SaveKml(Vec::new()), actions);
                item(ui, tr(lang, crate::edition::to_layers("Placemarks to My layers")), Action::ToLayers(Vec::new()), actions);
                #[cfg(feature = "import")]
                item(ui, tr(lang, "Save as GeoPackage…"), Action::SaveGpkg(Vec::new()), actions);
                item(ui, tr(lang, "Copy"), Action::Copy(Vec::new()), actions);
                item(ui, tr(lang, "Paste"), Action::Paste(Vec::new()), actions);
                ui.separator();
                item(ui, tr(lang, "Clear My Places…"), Action::Clear, actions);
            });
        })
        .body(|ui| tree_ui(ui, root, &mut Vec::new(), usize::from(temporary), lang, state, actions));
    // Брошенная на корень строка ложится в конец «Моих меток».
    drop_target(ui, &head.response, &[], true, actions);
    if temporary && let Some(Item::Folder(folder)) = root.children.first_mut() {
        temporary_ui(ui, folder, lang, state, actions);
    }
}

/// Дерево меток в панели: флажки и названия, папки со значком
/// раскрываются, у строк - меню правой кнопки. skip - сколько первых
/// строк папки не показывать.
pub fn tree_ui(
    ui: &mut eframe::egui::Ui,
    folder: &mut Folder,
    path: &mut Vec<usize>,
    skip: usize,
    lang: crate::i18n::Lang,
    state: &mut TreeState,
    actions: &mut Vec<Action>,
) {
    use eframe::egui;
    for (i, item) in folder.children.iter_mut().enumerate().skip(skip) {
        path.push(i);
        match item {
            Item::Folder(f) => {
                let id = ui.make_persistent_id(("marks-folder", path.clone()));
                // Папка сцены раскрыта, вложенные - свёрнуты, как у модуля.
                let header = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, path.len() == 1);
                let (_, head, _) = header
                    .show_header(ui, |ui| {
                        if crate::theme::tristate(ui, folder_state(f, 0)).changed() {
                            actions.push(Action::Toggled(path.clone()));
                        }
                        crate::theme::folder_icon(ui);
                        let kind = if f.link.trim().is_empty() { RowKind::Folder } else { RowKind::LinkFolder };
            row_name(ui, &f.name, path, (true, kind), lang, state, actions);
                    })
                    .body(|ui| tree_ui(ui, f, path, 0, lang, state, actions));
                drop_target(ui, &head.response, path, true, actions);
            }
            Item::Place(p) => {
                let row = ui.horizontal(|ui| {
                    if crate::theme::tristate(ui, Some(p.visible)).changed() {
                        actions.push(Action::Toggled(path.clone()));
                    }
                    let icon = if p.tour.is_some() {
                        crate::theme::RowIcon::Tour
                    } else {
                        match p.kind {
                            Kind::Point => crate::theme::RowIcon::Point,
                            Kind::Line => crate::theme::RowIcon::Line,
                            Kind::Polygon => crate::theme::RowIcon::Polygon,
                        }
                    };
                    let rgba = |c: [u8; 4]| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
                    crate::theme::row_icon(ui, icon, rgba(p.color), p.fill.map(rgba));
                    let name = if p.name.is_empty() { "-" } else { p.name.as_str() };
                    let kind = match p.kind {
                        Kind::Line => RowKind::Path,
                        Kind::Polygon => RowKind::Polygon,
                        _ => RowKind::Place,
                    };
                    row_name(ui, name, path, (p.tour.is_some(), kind), lang, state, actions);
                    if p.tour.is_some() && crate::timeline::icon_button(ui, crate::timeline::Icon::Play).clicked() {
                        actions.push(Action::Tour(path.clone()));
                    }
                });
                drop_target(ui, &row.response, path, false, actions);
            }
            Item::Overlay(o) => {
                let row = ui.horizontal(|ui| {
                    if crate::theme::tristate(ui, Some(o.visible)).changed() {
                        actions.push(Action::Toggled(path.clone()));
                    }
                    let icon = match o.kind() {
                        overlays::Kind::Ground => crate::theme::RowIcon::Ground,
                        overlays::Kind::Photo => crate::theme::RowIcon::Photo,
                        overlays::Kind::Screen => crate::theme::RowIcon::Screen,
                        overlays::Kind::Model => crate::theme::RowIcon::Model,
                    };
                    crate::theme::row_icon(ui, icon, crate::theme::pal().text, None);
                    let name = if o.name.is_empty() { "-" } else { o.name.as_str() };
                    row_name(ui, name, path, (false, RowKind::Overlay), lang, state, actions);
                });
                drop_target(ui, &row.response, path, false, actions);
            }
        }
        path.pop();
    }
}

/// Метки открытой сцены: дерево, объекты, сетки, точки.
#[derive(Default)]
pub struct Marks {
    /// Дерево меток открытого файла.
    pub tree: Option<Folder>,
    /// Видимые по флажкам метки с временем.
    timed: Vec<(Shape, Option<Time>)>,
    /// Окно шкалы времени, None - шкала закрыта.
    window: Option<(f64, f64)>,
    /// Метки кадра: видимые и в окне шкалы.
    pub(crate) shapes: Vec<Shape>,
    /// Видимые по флажкам наложения-картинки с временем.
    timed_overlays: Vec<(kml::Overlay, Option<Time>)>,
    /// Папка каждого наложения, карты одной папки сменяют друг друга.
    overlay_groups: Vec<usize>,
    /// Наложения кадра: видимые и в окне шкалы.
    overlays: Vec<kml::Overlay>,
    /// Версия высот и время последней сборки сеток.
    built: Option<(u64, f64)>,
    /// Сетки нужно собрать заново.
    dirty: bool,
    /// Номера видимых наложений в окне шкалы.
    shown_overlays: Vec<usize>,
    /// Номер набора наложений, [`Marks::overlays_version`].
    overlays_version: u64,
    /// Название открытого файла.
    pub name: String,
    /// Первая строка корня - «Временные метки», [`TEMPORARY`].
    pub temporary: bool,
}

impl Marks {
    /// Показать метки дерева tree.
    pub fn set(&mut self, mut tree: Folder, name: &str) {
        hide_inside_hidden(&mut tree);
        self.tree = Some(tree);
        self.temporary = false;
        self.name = name.to_string();
        self.refresh();
    }

    /// Корень «Мои метки», как у модуля: открытые сцены и файлы лежат
    /// в нём папками. root - название корня на языке интерфейса.
    pub fn root(&mut self, root: &str) -> &mut Folder {
        self.tree.get_or_insert_with(|| Folder::new(root))
    }

    /// Положить открытое дерево папкой в конец «Моих меток». Папка без
    /// названия получает название файла.
    pub fn add(&mut self, mut tree: Folder, name: &str, root: &str) {
        if tree.name.trim().is_empty() {
            tree.name = name.to_string();
        }
        hide_inside_hidden(&mut tree);
        self.root(root).children.push(Item::Folder(tree));
        self.name = name.to_string();
        self.refresh();
    }

    /// Завести «Временные метки» первой строкой корня, как
    /// `temporary_key` модуля: это папка дерева, поэтому путь, перенос,
    /// вставка и тур у неё те же, что у других папок. Панель показывает
    /// её своим корнем, хранилище - отдельно. root - название корня.
    pub fn set_temporary(&mut self, mut folder: Folder, root: &str) {
        hide_inside_hidden(&mut folder);
        self.root(root).children.insert(0, Item::Folder(folder));
        self.temporary = true;
        self.refresh();
    }

    /// Путь - строка «Временные метки».
    pub fn is_temporary(&self, path: &[usize]) -> bool {
        self.temporary && path == TEMPORARY
    }

    /// Номер первой своей строки корня: «Временные метки» всегда первые.
    pub fn first_index(&self) -> usize {
        usize::from(self.temporary)
    }

    /// Папка «Временные метки».
    pub fn temporary_folder(&self) -> Option<&Folder> {
        match self.tree.as_ref()?.children.first()? {
            Item::Folder(f) if self.temporary => Some(f),
            _ => None,
        }
    }

    /// Сколько строк лежит прямо во «Временных метках».
    pub fn temporary_count(&self) -> usize {
        self.temporary_folder().map_or(0, |f| f.children.len())
    }

    /// Содержимое «Временных меток» - в конец «Моих меток»,
    /// `save_temporary` модуля. Возвращает количество строк.
    pub fn save_temporary(&mut self) -> usize {
        if !self.temporary {
            return 0;
        }
        let Some(tree) = self.tree.as_mut() else {
            return 0;
        };
        let items = match tree.children.first_mut() {
            Some(Item::Folder(f)) => std::mem::take(&mut f.children),
            _ => return 0,
        };
        let count = items.len();
        tree.children.extend(items);
        self.refresh();
        count
    }

    /// Удалить содержимое «Временных меток». Возвращает количество строк.
    pub fn clear_temporary(&mut self) -> usize {
        if !self.temporary {
            return 0;
        }
        let count = match self.tree.as_mut().and_then(|t| t.children.first_mut()) {
            Some(Item::Folder(f)) => std::mem::take(&mut f.children).len(),
            _ => 0,
        };
        self.refresh();
        count
    }

    /// Сколько меток и папок в «Моих метках» без «Временных меток».
    pub fn own_count(&self) -> usize {
        fn walk(items: &[Item]) -> usize {
            items.iter().map(|i| 1 + if let Item::Folder(f) = i { walk(&f.children) } else { 0 }).sum()
        }
        self.tree.as_ref().map_or(0, |t| walk(t.children.get(self.first_index()..).unwrap_or(&[])))
    }

    /// Последняя добавленная папка - открытая последней сцена.
    pub fn last(&self) -> Option<&Folder> {
        match self.tree.as_ref()?.children.last()? {
            Item::Folder(f) => Some(f),
            _ => None,
        }
    }

    /// Новая строка item в конец папки по пути folder, пустой путь -
    /// корень. Строка не папки - в папку, где она лежит. Возвращает путь
    /// новой строки. root - название корня на языке интерфейса.
    pub fn insert(&mut self, folder: &[usize], mut item: Item, root: &str) -> Vec<usize> {
        if let Item::Folder(f) = &mut item {
            hide_inside_hidden(f);
        }
        let tree = self.root(root);
        let mut path = folder.to_vec();
        if !path.is_empty() && !matches!(item_at(tree, &path), Some(Item::Folder(_))) {
            path.pop();
        }
        if folder_at_mut(tree, &path).is_none() {
            path.clear();
        }
        let mut at = 0;
        if let Some(target) = folder_at_mut(tree, &path) {
            target.children.push(item);
            at = target.children.len() - 1;
        }
        path.push(at);
        self.refresh();
        path
    }

    /// Точки метки по рабочему номеру, где бы она ни лежала.
    pub fn points_of(&self, uid: u64) -> Option<Vec<(f64, f64)>> {
        fn walk(folder: &Folder, uid: u64) -> Option<&Place> {
            folder.children.iter().find_map(|item| match item {
                Item::Folder(f) => walk(f, uid),
                Item::Place(p) if p.uid.0 == uid => Some(p),
                _ => None,
            })
        }
        walk(self.tree.as_ref()?, uid).map(|p| p.points.clone())
    }

    /// Метка по пути или None.
    pub fn place(&self, path: &[usize]) -> Option<&Place> {
        match item_at(self.tree.as_ref()?, path)? {
            Item::Place(p) => Some(p),
            _ => None,
        }
    }

    /// Заменить метку по пути. false - метки там нет.
    pub fn set_place(&mut self, path: &[usize], place: Place) -> bool {
        let Some(Item::Place(slot)) = self.tree.as_mut().and_then(|t| item_at_mut(t, path)) else {
            return false;
        };
        *slot = place;
        self.refresh();
        true
    }

    /// Наложение по пути или None.
    pub fn overlay(&self, path: &[usize]) -> Option<&kml::Overlay> {
        match item_at(self.tree.as_ref()?, path)? {
            Item::Overlay(o) => Some(o),
            _ => None,
        }
    }

    /// Заменить наложение по пути. false - наложения там нет.
    pub fn set_overlay(&mut self, path: &[usize], overlay: kml::Overlay) -> bool {
        let Some(Item::Overlay(slot)) = self.tree.as_mut().and_then(|t| item_at_mut(t, path)) else {
            return false;
        };
        *slot = overlay;
        self.refresh();
        true
    }

    /// Папка по пути или None.
    pub fn folder(&self, path: &[usize]) -> Option<&Folder> {
        match item_at(self.tree.as_ref()?, path)? {
            Item::Folder(f) => Some(f),
            _ => None,
        }
    }

    /// Изменить папку по пути: f правит её, потом объекты собираются
    /// заново. false - папки там нет.
    pub fn edit_folder(&mut self, path: &[usize], f: impl FnOnce(&mut Folder)) -> bool {
        let Some(Item::Folder(folder)) = self.tree.as_mut().and_then(|t| item_at_mut(t, path)) else {
            return false;
        };
        f(folder);
        self.refresh();
        true
    }

    /// Точки всех меток папки по пути - рамка Region «Скрывать дальше».
    pub fn folder_points(&self, path: &[usize]) -> Vec<(f64, f64)> {
        fn walk(folder: &Folder, out: &mut Vec<(f64, f64)>) {
            for child in &folder.children {
                match child {
                    Item::Folder(f) => walk(f, out),
                    Item::Place(p) => out.extend(p.points.iter().copied()),
                    Item::Overlay(o) => out.extend(o.overlay.corners.iter().copied()),
                }
            }
        }
        let mut out = Vec::new();
        if let Some(Item::Folder(f)) = self.tree.as_ref().and_then(|t| item_at(t, path)) {
            walk(f, &mut out);
        }
        out
    }

    /// Сортировать папку по пути от А до Я, как `sort_plan` модуля:
    /// папки и метки вместе, без учёта регистра.
    pub fn sort(&mut self, path: &[usize]) -> bool {
        let Some(tree) = self.tree.as_mut() else {
            return false;
        };
        let folder = if path.is_empty() {
            tree
        } else {
            match item_at_mut(tree, path) {
                Some(Item::Folder(f)) => f,
                _ => return false,
            }
        };
        // «Временные метки» остаются первыми.
        if let Some(rows) = folder.children.get_mut(usize::from(path.is_empty() && self.temporary)..) {
            rows.sort_by_cached_key(|c| item_name(c).to_lowercase());
        }
        self.refresh();
        true
    }

    /// Вид строки - поза камеры, «Снимок вида метки» и «папки» модуля.
    pub fn set_view(&mut self, path: &[usize], view: Option<scene::lookat::View>) -> bool {
        let Some(item) = self.tree.as_mut().and_then(|t| item_at_mut(t, path)) else {
            return false;
        };
        match item {
            Item::Folder(f) => f.view = view,
            Item::Place(p) => p.view = view,
            Item::Overlay(o) => o.view = view,
        }
        self.refresh();
        true
    }

    /// Вставить строку в папку folder на место index. Возвращает её путь.
    pub fn insert_at(&mut self, folder: &[usize], index: usize, item: Item, root: &str) -> Vec<usize> {
        let at = self.insert(folder, item, root);
        // Новая строка встала в конец папки: переносится на index.
        let last = at.last().copied().unwrap_or(0);
        if index < last {
            let mut to = folder.to_vec();
            to.push(index);
            if self.move_to(&at, &to, false) {
                return to;
            }
        }
        at
    }

    /// Цвета для ползунка непрозрачности, как `_item_colors` модуля:
    /// у метки линия или значок и заливка, у картинки её цвет. Строка
    /// по пути и всё содержимое папки, папки без цветов пропускаются.
    pub fn colors_of(&self, path: &[usize]) -> Vec<(Vec<usize>, Vec<Option<scene::Rgba>>)> {
        fn walk(item: &Item, path: &mut Vec<usize>, out: &mut Vec<(Vec<usize>, Vec<Option<scene::Rgba>>)>) {
            match item {
                Item::Place(p) => out.push((path.clone(), vec![Some(p.color), p.fill])),
                Item::Overlay(o) => out.push((path.clone(), vec![Some(o.overlay.color), None])),
                Item::Folder(f) => {
                    for (i, child) in f.children.iter().enumerate() {
                        path.push(i);
                        walk(child, path, out);
                        path.pop();
                    }
                }
            }
        }
        let mut out = Vec::new();
        let Some(tree) = self.tree.as_ref() else {
            return out;
        };
        if path.is_empty() {
            for (i, child) in tree.children.iter().enumerate() {
                walk(child, &mut vec![i], &mut out);
            }
        } else if let Some(item) = item_at(tree, path) {
            walk(item, &mut path.to_vec(), &mut out);
        }
        out
    }

    /// Новые цвета объектов из [`Marks::colors_of`].
    pub fn set_colors(&mut self, colors: &[(Vec<usize>, Vec<Option<scene::Rgba>>)]) {
        let Some(tree) = self.tree.as_mut() else {
            return;
        };
        for (path, c) in colors {
            match item_at_mut(tree, path) {
                Some(Item::Place(p)) => {
                    if let Some(Some(line)) = c.first() {
                        p.color = *line;
                    }
                    p.fill = c.get(1).copied().flatten();
                }
                Some(Item::Overlay(o)) => {
                    if let Some(Some(color)) = c.first() {
                        o.overlay.color = *color;
                    }
                }
                _ => {}
            }
        }
        self.refresh();
    }

    /// Названия всех меток и папок дерева, для номера новой метки.
    pub fn names(&self) -> Vec<String> {
        fn walk(folder: &Folder, out: &mut Vec<String>) {
            for child in &folder.children {
                match child {
                    Item::Folder(f) => {
                        out.push(f.name.clone());
                        walk(f, out);
                    }
                    Item::Place(p) => out.push(p.name.clone()),
                    Item::Overlay(o) => out.push(o.name.clone()),
                }
            }
        }
        let mut out = Vec::new();
        if let Some(tree) = &self.tree {
            walk(tree, &mut out);
        }
        out
    }

    /// Удалить строку по пути. false - строки нет.
    pub fn remove(&mut self, path: &[usize]) -> bool {
        if self.is_temporary(path) {
            return false;
        }
        let (Some(tree), Some((last, parent))) = (self.tree.as_mut(), path.split_last()) else {
            return false;
        };
        let Some(folder) = folder_at_mut(tree, parent) else {
            return false;
        };
        if *last >= folder.children.len() {
            return false;
        }
        folder.children.remove(*last);
        self.refresh();
        true
    }

    /// Строки без вложенных в другие выбранные и без «Временных меток»,
    /// в порядке дерева: папка идёт вместе с содержимым.
    fn top_paths(&self, paths: &[Vec<usize>]) -> Vec<Vec<usize>> {
        let mut out: Vec<Vec<usize>> = paths
            .iter()
            .filter(|p| !p.is_empty() && !self.is_temporary(p) && !paths.iter().any(|q| !q.is_empty() && !self.is_temporary(q) && q.len() < p.len() && p.starts_with(q)))
            .cloned()
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// Удалить выбранные строки, `remove_many` модуля. Возвращает
    /// количество удалённых.
    pub fn remove_many(&mut self, paths: &[Vec<usize>]) -> usize {
        let tops = self.top_paths(paths);
        let Some(tree) = self.tree.as_mut() else {
            return 0;
        };
        let mut count = 0;
        // С конца: пути строк выше остаются верными.
        for path in tops.iter().rev() {
            if let Some((last, parent)) = path.split_last()
                && let Some(folder) = folder_at_mut(tree, parent)
                && *last < folder.children.len()
            {
                folder.children.remove(*last);
                count += 1;
            }
        }
        self.refresh();
        count
    }

    /// Показать или скрыть выбранные строки, `set_visible_many` модуля.
    pub fn set_visible_many(&mut self, paths: &[Vec<usize>], on: bool) {
        if let Some(tree) = self.tree.as_mut() {
            for path in paths {
                if let Some(item) = item_at_mut(tree, path) {
                    *visible_mut(item) = on;
                }
            }
        }
        self.refresh();
    }

    /// Выбранные строки папкой для копирования, `export_keys` модуля.
    pub fn export_many(&self, paths: &[Vec<usize>]) -> Option<Folder> {
        let tree = self.tree.as_ref()?;
        let mut folder = Folder::new("PlanetX");
        folder.children = self.top_paths(paths).iter().filter_map(|p| item_at(tree, p).cloned()).collect();
        Some(folder)
    }

    /// Переименовать строку по пути. Пустое название не ставится.
    pub fn rename(&mut self, path: &[usize], name: &str) -> bool {
        if self.is_temporary(path) {
            return false;
        }
        let name = name.trim();
        let Some(tree) = self.tree.as_mut() else {
            return false;
        };
        if name.is_empty() {
            return false;
        }
        let slot = match item_at_mut(tree, path) {
            Some(Item::Folder(f)) => &mut f.name,
            Some(Item::Place(p)) => &mut p.name,
            Some(Item::Overlay(o)) => &mut o.name,
            None => return false,
        };
        *slot = name.to_string();
        self.refresh();
        true
    }

    /// Перенести строку from: into - в конец папки to, иначе - перед
    /// строкой to. Папка не переносится в саму себя и в свою вложенную.
    pub fn move_to(&mut self, from: &[usize], to: &[usize], into: bool) -> bool {
        self.move_many(&[from.to_vec()], to, into)
    }

    /// Перенести выбранные строки в порядке дерева, `move_many` модуля:
    /// into - в конец папки to, иначе - перед строкой to. Папка не
    /// переносится в саму себя и в свою вложенную.
    pub fn move_many(&mut self, from: &[Vec<usize>], to: &[usize], into: bool) -> bool {
        let tops = self.top_paths(from);
        let Some(tree) = self.tree.as_mut() else {
            return false;
        };
        if tops.is_empty() || tops.iter().any(|p| to.starts_with(p) || item_at(tree, p).is_none()) {
            return false;
        }
        // Цель проверяется до того, как строка вынута: строка не теряется.
        let target_ok = if into {
            to.is_empty() || matches!(item_at(tree, to), Some(Item::Folder(_)))
        } else {
            item_at(tree, to).is_some()
        };
        if !target_ok {
            return false;
        }
        let mut to = to.to_vec();
        let mut items = Vec::new();
        // С конца: пути строк выше остаются верными.
        for path in tops.iter().rev() {
            let Some((last, parent)) = path.split_last() else {
                continue;
            };
            let Some(folder) = folder_at_mut(tree, parent) else {
                continue;
            };
            if *last >= folder.children.len() {
                continue;
            }
            items.push(folder.children.remove(*last));
            // Строки после вынутой сдвинулись на одну вверх.
            let depth = parent.len();
            if to.len() > depth && to[..depth] == *parent && to[depth] > *last {
                to[depth] -= 1;
            }
        }
        items.reverse();
        let placed = if into {
            folder_at_mut(tree, &to).map(|f| f.children.extend(items))
        } else {
            match to.split_last() {
                Some((index, dest)) => folder_at_mut(tree, dest).map(|f| {
                    let at = (*index).min(f.children.len());
                    f.children.splice(at..at, items);
                }),
                None => None,
            }
        };
        self.refresh();
        placed.is_some()
    }

    /// Что сохраняется по пути: пустой путь - все «Мои метки», папка -
    /// она сама, метка или наложение - папка с ним одним под его
    /// названием.
    pub fn export_tree(&self, path: &[usize]) -> Option<Folder> {
        let tree = self.tree.as_ref()?;
        if path.is_empty() {
            // «Временные метки» в файл «Моих меток» не входят.
            let mut own = tree.clone();
            own.children.drain(..self.first_index().min(own.children.len()));
            return Some(own);
        }
        let item = item_at(tree, path)?;
        let name = match item {
            Item::Folder(f) => return Some(f.clone()),
            Item::Place(p) => p.name.clone(),
            Item::Overlay(o) => o.name.clone(),
        };
        let mut folder = Folder::new(&name);
        folder.children.push(item.clone());
        Some(folder)
    }

    /// Очистить «Мои метки»: корень остаётся пустым, «Временные метки» -
    /// как были.
    pub fn clear(&mut self) {
        let keep = self.first_index();
        if let Some(tree) = self.tree.as_mut() {
            tree.children.truncate(keep);
            tree.visible = true;
        }
        self.name.clear();
        self.refresh();
    }

    /// Объекты заново по флажкам дерева. Снятый флажок корня скрывает всё.
    pub fn refresh(&mut self) {
        // Флажки папок - по детям, как у модуля.
        let skip = self.first_index();
        if let Some(tree) = self.tree.as_mut() {
            sync_folders(tree, skip);
        }
        // Снятый флажок корня «Временные метки» не скрывает: у них свой.
        let only_temporary = self.tree.as_ref().filter(|t| !t.visible && self.temporary).map(|t| {
            let mut folder = Folder::new("");
            folder.children.extend(t.children.first().cloned());
            folder
        });
        let shown = only_temporary.as_ref().or(self.tree.as_ref().filter(|t| t.visible));
        self.timed = shown.map(timed_shapes).unwrap_or_default();
        self.shapes = in_window(&self.timed, self.window);
        self.timed_overlays = shown.map(pictures::timed_overlays).unwrap_or_default();
        self.overlay_groups = shown.map(pictures::overlay_groups).unwrap_or_default();
        self.shown_overlays = pictures::shown_indices(&self.timed_overlays, &self.overlay_groups, self.window);
        self.overlays = self.picked_overlays();
        self.overlays_version += 1;
        self.dirty = true;
        self.built = None;
    }

    fn picked_overlays(&self) -> Vec<kml::Overlay> {
        self.shown_overlays.iter().filter_map(|i| self.timed_overlays.get(*i)).map(|(o, _)| o.clone()).collect()
    }

    /// Окно шкалы времени. Возвращает, сменились ли метки кадра.
    pub fn set_window(&mut self, window: Option<(f64, f64)>) -> bool {
        if window == self.window {
            return false;
        }
        self.window = window;
        self.shapes = in_window(&self.timed, window);
        // Наложения и модели пересобираются, только когда сменился их
        // набор: при показе шкалы окно меняется каждый кадр.
        let shown = pictures::shown_indices(&self.timed_overlays, &self.overlay_groups, window);
        if shown != self.shown_overlays {
            self.shown_overlays = shown;
            self.overlays = self.picked_overlays();
            self.overlays_version += 1;
        }
        self.dirty = true;
        true
    }

    /// Номер набора наложений кадра: меняется, когда наложения или
    /// высоты под ними надо собрать заново.
    pub fn overlays_version(&self) -> u64 {
        self.overlays_version
    }

    /// Охват шкалы по временам видимых меток и наложений.
    pub fn extent(&self) -> Option<(f64, f64)> {
        when::extent(self.timed.iter().map(|(_, t)| t.as_ref()).chain(self.timed_overlays.iter().map(|(_, t)| t.as_ref())))
    }

    /// Все наложения-картинки дерева, видимые и скрытые.
    pub fn all_overlays(&self) -> Vec<&kml::Overlay> {
        self.tree.as_ref().map(Folder::overlays).unwrap_or_default()
    }

    /// Наложения кадра: видимые и в окне шкалы.
    pub fn overlays(&self) -> &[kml::Overlay] {
        &self.overlays
    }

    /// Сетки картинок кадра на поверхности и фото.
    pub fn picture_meshes(&self, heights: &HeightStore) -> Vec<PictureMesh> {
        self.overlays
            .iter()
            .filter_map(|o| {
                let key = pictures::key_of(o);
                match o.kind() {
                    overlays::Kind::Ground => pictures::ground_mesh(o, &key, heights),
                    overlays::Kind::Photo => pictures::photo_mesh(o, &key),
                    _ => None,
                }
            })
            .collect()
    }

    /// Щелчок по флажку строки path, `_places_toggled` модуля: отмеченная
    /// строка снимается, снятая и отмеченная частично - ставится вместе
    /// с детьми. В папке-переключателе включённый ребёнок гасит соседей,
    /// а свой щелчок его не гасит. Объекты собираются заново.
    pub fn toggled(&mut self, path: &[usize]) {
        let skip = self.first_index();
        if let Some(tree) = self.tree.as_mut() {
            match path.split_last() {
                None => {
                    let on = folder_state(tree, skip) != Some(true);
                    set_folder(tree, on, skip);
                }
                Some((last, parent)) => {
                    let radio = folder_at_mut(tree, parent).is_some_and(|f| f.radio && f.expandable);
                    let state = item_at(tree, path).map(check_state);
                    let on = state != Some(Some(true));
                    if let (false, Some(item)) = (radio && !on, item_at_mut(tree, path)) {
                        set_checked(item, on);
                    }
                    if on
                        && radio
                        && let Some(folder) = folder_at_mut(tree, parent)
                    {
                        radio_keep(folder, *last);
                    }
                }
            }
        }
        self.refresh();
    }

    /// Время строки по пути: время вида метки или её время.
    pub fn time_of(&self, path: &[usize]) -> Option<Time> {
        match item_at(self.tree.as_ref()?, path)? {
            Item::Place(p) => p.view_time.clone().or_else(|| p.time.clone()),
            Item::Overlay(o) => o.time.clone(),
            Item::Folder(_) => None,
        }
    }

    /// Остановки тура строки: папка - её отмеченные метки, метка -
    /// её записанный тур. Название тура и остановки.
    pub fn tour_of(&self, path: &[usize], fov_y: f64, aspect: f64) -> Option<(String, Vec<scene::tour::Stop>)> {
        let tree = self.tree.as_ref()?;
        if path.is_empty() {
            return Some((tree.name.clone(), crate::tours::folder_stops(tree, fov_y, aspect)));
        }
        match item_at(tree, path)? {
            Item::Folder(f) => Some((f.name.clone(), crate::tours::folder_stops(f, fov_y, aspect))),
            // Путь без записанного тура - тур вдоль пути, как «Тур по
            // пути» модуля.
            Item::Place(p) => {
                let stop = crate::tours::recorded_stop(p).or_else(|| crate::tours::place_stop(p, true, fov_y, aspect))?;
                Some((p.name.clone(), vec![stop]))
            }
            Item::Overlay(_) => None,
        }
    }

    /// Поза для перелёта к строке по пути.
    pub fn pose_of(&self, path: &[usize], fov_y: f64, aspect: f64) -> Option<Pose> {
        match item_at(self.tree.as_ref()?, path)? {
            Item::Folder(f) => folder_pose(f, fov_y, aspect),
            Item::Place(p) => place_pose(p, fov_y, aspect),
            Item::Overlay(o) => o.view.map(|v| Pose::new(v[0], v[1], v[2], v[3], v[4])),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty()
    }

    /// Пришли новые высоты и прошла пауза [`REBUILD_PAUSE`]: сетки меток
    /// и наложения этого кадра собираются заново.
    pub fn heights_due(&self, version: u64, now: f64) -> bool {
        self.built.is_some_and(|(v, at)| v != version && now - at >= REBUILD_PAUSE)
    }

    /// Сетки кадра, если их пора собрать: метки сменились или пришли
    /// новые высоты и прошла пауза [`REBUILD_PAUSE`]. None - прежние
    /// сетки годны.
    pub fn meshes(&mut self, heights: &HeightStore, now: f64) -> Option<Vec<FeatureMesh>> {
        let version = heights.version();
        let due = self.built.is_none() || self.heights_due(version, now);
        if !(self.dirty || due) {
            return None;
        }
        if due {
            self.overlays_version += 1;
        }
        self.dirty = false;
        self.built = Some((version, now));
        Some(self.shapes.iter().filter_map(|s| mesh(s, heights)).collect())
    }

    /// Точки меток для надписей.
    pub fn points(&self) -> Vec<Point> {
        self.shapes
            .iter()
            .filter(|s| s.kind == Kind::Point)
            .filter_map(|s| {
                let (lat, lon) = *s.points.first()?;
                Some(Point {
                    name: s.name.clone(),
                    lat,
                    lon,
                    color: s.label_color.unwrap_or([255, 255, 255, 245]),
                    icon: s.color,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::{open, visible_shapes};
    use scene::features::Kind;

    const KML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<kml xmlns="http://www.opengis.net/kml/2.2"><Document><name>Тест</name>
<Placemark><name>Точка</name><Point><coordinates>56.2,58.0</coordinates></Point></Placemark>
<Folder><name>Скрытая</name><visibility>0</visibility>
<Placemark><name>Путь</name><LineString><coordinates>56.2,58.0 56.3,58.1</coordinates></LineString></Placemark>
</Folder>
<Placemark><name>Поле</name><Polygon><outerBoundaryIs><LinearRing><coordinates>56,58 56.1,58 56.1,58.1 56,58</coordinates></LinearRing></outerBoundaryIs></Polygon></Placemark>
</Document></kml>"#;

    #[test]
    fn hidden_folder_hides_its_marks() {
        let opened = open(KML.as_bytes(), "test.kml").unwrap();
        let shapes = visible_shapes(&opened.tree);
        let kinds: Vec<Kind> = shapes.iter().map(|s| s.kind).collect();
        assert_eq!(kinds, [Kind::Point, Kind::Polygon]);
        assert!(opened.pose.is_none());
    }

    #[test]
    fn hidden_folder_unchecked_and_checked() {
        let mut marks = super::Marks::default();
        let opened = open(KML.as_bytes(), "test.kml").unwrap();
        marks.set(opened.tree, "test.kml");
        assert_eq!(marks.points().len(), 1);
        // Флажок скрытой папки поставлен - путь виден.
        if let Some(scene::kml::Item::Folder(f)) = marks.tree.as_mut().and_then(|t| t.children.get_mut(1)) {
            f.visible = true;
        }
        marks.toggled(&[1]);
        assert_eq!(super::visible_shapes(marks.tree.as_ref().unwrap()).len(), 3);
    }

    fn point(name: &str) -> scene::kml::Item {
        scene::kml::Item::Place(scene::kml::Place::new(name, Kind::Point, vec![(58.0, 56.0)]))
    }

    /// Видимость меток дерева по порядку обхода.
    fn shown(marks: &super::Marks) -> Vec<String> {
        super::visible_shapes(marks.tree.as_ref().unwrap()).into_iter().map(|s| s.name).collect()
    }

    /// Корень с папкой «П» из двух меток и меткой «в» рядом.
    fn folder_marks() -> super::Marks {
        let mut marks = super::Marks::default();
        let mut folder = scene::kml::Folder::new("П");
        folder.children = vec![point("а"), point("б")];
        let mut root = scene::kml::Folder::new("Мои метки");
        root.children = vec![scene::kml::Item::Folder(folder), point("в")];
        marks.set(root, "");
        marks
    }

    fn state(marks: &super::Marks, path: &[usize]) -> Option<bool> {
        let tree = marks.tree.as_ref().unwrap();
        if path.is_empty() { super::folder_state(tree, marks.first_index()) } else { super::check_state(super::item_at(tree, path).unwrap()) }
    }

    /// Флажки как у модуля, замечание автора от 6 ноября 2026 года:
    /// флажок папки ставит и снимает детей, папка показывает их сумму.
    /// На прежних правилах KML снятая метка оставляла папку отмеченной,
    /// а отмеченная папка не включала снятых детей.
    #[test]
    fn folder_check_follows_children() {
        let mut marks = folder_marks();
        assert_eq!(state(&marks, &[0]), Some(true));
        // Снята одна метка - папка отмечена частично, другая видна.
        marks.toggled(&[0, 0]);
        assert_eq!(state(&marks, &[0]), None);
        assert_eq!(state(&marks, &[]), None);
        assert_eq!(shown(&marks), ["б", "в"]);
        // Щелчок по частично отмеченной папке ставит всех.
        marks.toggled(&[0]);
        assert_eq!(shown(&marks), ["а", "б", "в"]);
        // Снятая папка снимает детей, сняты оба - папка пуста.
        marks.toggled(&[0]);
        assert_eq!((state(&marks, &[0, 0]), state(&marks, &[0, 1]), state(&marks, &[0])), (Some(false), Some(false), Some(false)));
        assert_eq!(shown(&marks), ["в"]);
        // Отмечен ребёнок снятой папки - он виден.
        marks.toggled(&[0, 1]);
        assert_eq!(shown(&marks), ["б", "в"]);
        // Корень снимает и ставит всё.
        marks.toggled(&[0]);
        marks.toggled(&[]);
        assert!(shown(&marks).is_empty());
        marks.toggled(&[]);
        assert_eq!(shown(&marks), ["а", "б", "в"]);
    }

    #[test]
    fn closed_folder_passes_its_check_inside() {
        let mut marks = folder_marks();
        if let Some(scene::kml::Item::Folder(f)) = marks.tree.as_mut().unwrap().children.get_mut(0) {
            f.expandable = false;
        }
        marks.toggled(&[0]);
        assert_eq!(state(&marks, &[0]), Some(false));
        assert_eq!(shown(&marks), ["в"]);
        marks.toggled(&[0]);
        assert_eq!(shown(&marks), ["а", "б", "в"]);
    }

    /// Папка-переключатель, `radio_states` модуля.
    #[test]
    fn radio_folder_checks() {
        let mut marks = folder_marks();
        if let Some(scene::kml::Item::Folder(f)) = marks.tree.as_mut().unwrap().children.get_mut(0) {
            f.radio = true;
        }
        // Включённый ребёнок гасит соседа, свой щелчок его не гасит.
        marks.toggled(&[0]);
        assert_eq!(shown(&marks), ["в"]);
        marks.toggled(&[0, 1]);
        assert_eq!(shown(&marks), ["б", "в"]);
        marks.toggled(&[0, 0]);
        assert_eq!(shown(&marks), ["а", "в"]);
        marks.toggled(&[0, 0]);
        assert_eq!(shown(&marks), ["а", "в"]);
        // Флажок папки не трёхпозиционный: снятый гасит всех, поставленный
        // включает первого.
        assert_eq!(state(&marks, &[0]), Some(true));
        marks.toggled(&[0]);
        assert_eq!(shown(&marks), ["в"]);
        marks.toggled(&[0]);
        assert_eq!(shown(&marks), ["а", "в"]);
    }

    /// Снятая папка из KML гасит отмеченных детей при открытии: без этого
    /// с флажками модуля они появились бы на глобусе.
    #[test]
    fn hidden_folder_from_file_stays_hidden() {
        let mut marks = super::Marks::default();
        marks.add(open(KML.as_bytes(), "test.kml").unwrap().tree, "test.kml", "Мои метки");
        assert_eq!(state(&marks, &[0, 1]), Some(false));
        assert_eq!(state(&marks, &[0, 1, 0]), Some(false));
        assert_eq!(state(&marks, &[0]), None);
        assert_eq!(shown(&marks).len(), 2);
    }

    /// «Временные метки» держат свой флажок, корень их не считает.
    #[test]
    fn root_check_skips_temporary() {
        let mut marks = with_temporary();
        marks.toggled(&[]);
        assert_eq!(state(&marks, &[]), Some(false));
        assert_eq!(state(&marks, &super::TEMPORARY), Some(true));
        marks.toggled(&super::TEMPORARY);
        assert_eq!(state(&marks, &super::TEMPORARY), Some(false));
        marks.toggled(&[]);
        assert_eq!(state(&marks, &[]), Some(true));
        assert_eq!(state(&marks, &super::TEMPORARY), Some(false));
    }

    #[test]
    fn radio_folder_keeps_one_child() {
        let mut folder = scene::kml::Folder::new("Снимки");
        folder.radio = true;
        for n in ["a", "b", "c"] {
            folder.children.push(scene::kml::Item::Place(scene::kml::Place::new(n, Kind::Point, vec![(0.0, 0.0)])));
        }
        super::radio_keep(&mut folder, 1);
        let shown: Vec<bool> = folder
            .children
            .iter()
            .map(|i| matches!(i, scene::kml::Item::Place(p) if p.visible))
            .collect();
        assert_eq!(shown, [false, true, false]);
    }

    #[test]
    fn fly_targets() {
        let point = scene::kml::Place::new("т", Kind::Point, vec![(58.0, 56.0)]);
        let pose = super::place_pose(&point, 45.0, 1.6).unwrap();
        assert_eq!((pose.lat, pose.lon, pose.distance), (58.0, 56.0, super::POINT_DISTANCE));
        let line = scene::kml::Place::new("п", Kind::Line, vec![(58.0, 56.0), (58.5, 57.0)]);
        let pose = super::place_pose(&line, 45.0, 1.6).unwrap();
        assert!((pose.lat - 58.25).abs() < 1e-9 && pose.distance > 50_000.0);
        let mut viewed = point.clone();
        viewed.view = Some([1.0, 2.0, 3000.0, 10.0, 20.0]);
        assert_eq!(super::place_pose(&viewed, 45.0, 1.6).unwrap().heading, 10.0);
        let empty = scene::kml::Place::new("п", Kind::Line, vec![]);
        assert!(super::place_pose(&empty, 45.0, 1.6).is_none());
    }

    /// Сцены копятся папками в «Моих метках», удаление и очистка
    /// убирают их метки с глобуса, снятый флажок корня скрывает всё.
    #[test]
    fn my_places_add_remove_clear() {
        let mut marks = super::Marks::default();
        let first = open(KML.as_bytes(), "a.kml").unwrap();
        marks.add(first.tree, "a.kml", "Мои метки");
        let second = open(KML.as_bytes(), "b.kml").unwrap();
        marks.add(second.tree, "b.kml", "Мои метки");
        let root = marks.tree.as_ref().unwrap();
        assert_eq!(root.name, "Мои метки");
        assert_eq!(root.children.len(), 2);
        assert_eq!(marks.points().len(), 2);
        assert_eq!(marks.last().unwrap().name, "Тест");
        // Метка внутри второй сцены.
        assert!(marks.remove(&[1, 0]));
        assert_eq!(marks.points().len(), 1);
        assert!(!marks.remove(&[5]));
        assert!(!marks.remove(&[]));
        // Щелчки по корню: частично отмеченный сначала ставит всё.
        while state(&marks, &[]) != Some(false) {
            marks.toggled(&[]);
        }
        assert!(marks.points().is_empty());
        marks.clear();
        assert!(marks.tree.as_ref().unwrap().children.is_empty());
        assert!(marks.tree.as_ref().unwrap().visible);
        assert!(marks.points().is_empty());
    }

    fn names(folder: &scene::kml::Folder) -> Vec<String> {
        folder
            .children
            .iter()
            .map(|i| match i {
                scene::kml::Item::Folder(f) => format!("[{}]", f.name),
                scene::kml::Item::Place(p) => p.name.clone(),
                scene::kml::Item::Overlay(o) => o.name.clone(),
            })
            .collect()
    }

    /// Переименование и перетаскивание строк «Моих меток».
    #[test]
    fn rename_and_move() {
        let mut marks = super::Marks::default();
        marks.add(open(KML.as_bytes(), "a.kml").unwrap().tree, "a.kml", "Мои метки");
        marks.add(open(KML.as_bytes(), "b.kml").unwrap().tree, "b.kml", "Мои метки");
        assert!(marks.rename(&[0], "  Первая  "));
        assert!(!marks.rename(&[0], "   "));
        assert!(!marks.rename(&[9], "x"));
        let root = || marks.tree.as_ref().unwrap();
        assert_eq!(names(root()), ["[Первая]", "[Тест]"]);
        // Точка второй сцены - перед первой сценой.
        assert!(marks.move_to(&[1, 0], &[0], false));
        assert_eq!(names(marks.tree.as_ref().unwrap()), ["Точка", "[Первая]", "[Тест]"]);
        // Вторая сцена - внутрь первой, в конец.
        assert!(marks.move_to(&[2], &[1], true));
        let root = marks.tree.as_ref().unwrap();
        assert_eq!(names(root), ["Точка", "[Первая]"]);
        let Some(scene::kml::Item::Folder(first)) = root.children.get(1) else { panic!("нет папки") };
        assert_eq!(names(first).last().unwrap(), "[Тест]");
        // Папка - не в саму себя и не в свою вложенную, не в метку.
        assert!(!marks.move_to(&[1], &[1], true));
        assert!(!marks.move_to(&[1], &[1, 3], true));
        assert!(!marks.move_to(&[1], &[0], true));
        // Строка в корень - в конец «Моих меток».
        assert!(marks.move_to(&[0], &[], true));
        assert_eq!(names(marks.tree.as_ref().unwrap()), ["[Первая]", "Точка"]);
        // Вниз по тому же уровню: перед строкой после неё.
        marks.add(open(KML.as_bytes(), "c.kml").unwrap().tree, "c.kml", "Мои метки");
        assert!(marks.move_to(&[0], &[2], false));
        assert_eq!(names(marks.tree.as_ref().unwrap()), ["Точка", "[Первая]", "[Тест]"]);
    }

    /// Дерево с «Временными метками» и двумя строками корня.
    fn with_temporary() -> super::Marks {
        let mut marks = super::Marks::default();
        let mut first = scene::kml::Folder::new("Своё");
        first.children.push(scene::kml::Item::Place(scene::kml::Place::new("в папке", Kind::Point, vec![(58.0, 56.0)])));
        marks.set(scene::kml::Folder::new("Мои метки"), "");
        marks.insert(&[], scene::kml::Item::Folder(first), "Мои метки");
        marks.insert(&[], scene::kml::Item::Place(scene::kml::Place::new("б", Kind::Point, vec![(58.0, 56.0)])), "Мои метки");
        marks.set_temporary(scene::kml::Folder::new("Временные метки"), "Мои метки");
        marks
    }

    /// Новое ложится в выделенную папку, строка не удаляется,
    /// не переименовывается и не переносится, остаётся первой.
    #[test]
    fn temporary_row_stays_first() {
        let mut marks = with_temporary();
        assert_eq!(marks.first_index(), 1);
        let at = marks.insert(&super::TEMPORARY, scene::kml::Item::Place(scene::kml::Place::new("а", Kind::Point, vec![(58.0, 56.0)])), "Мои метки");
        assert_eq!(at, [0, 0]);
        // Выделена метка папки: новая ложится рядом с ней.
        let beside = marks.insert(&at, scene::kml::Item::Place(scene::kml::Place::new("в", Kind::Point, vec![(58.0, 56.0)])), "Мои метки");
        assert_eq!(beside, [0, 1]);
        assert_eq!(marks.temporary_count(), 2);
        assert!(!marks.remove(&super::TEMPORARY));
        assert!(!marks.rename(&super::TEMPORARY, "x"));
        assert!(!marks.move_to(&super::TEMPORARY, &[1], true));
        assert!(marks.sort(&[]));
        assert_eq!(names(marks.tree.as_ref().unwrap())[0], "[Временные метки]");
    }

    /// «Очистить «Мои метки»» и файл «Моих меток» их не трогают,
    /// снятый флажок корня их не скрывает.
    #[test]
    fn temporary_stays_apart_from_my_places() {
        let mut marks = with_temporary();
        marks.insert(&super::TEMPORARY, scene::kml::Item::Place(scene::kml::Place::new("а", Kind::Point, vec![(58.0, 56.0)])), "Мои метки");
        assert_eq!(marks.own_count(), 3);
        assert_eq!(names(&marks.export_tree(&[]).unwrap()), ["[Своё]", "б"]);
        marks.tree.as_mut().unwrap().visible = false;
        marks.toggled(&[]);
        assert_eq!(marks.points().len(), 1);
        marks.tree.as_mut().unwrap().visible = true;
        marks.clear();
        assert_eq!(marks.own_count(), 0);
        assert_eq!(marks.temporary_count(), 1);
    }

    /// «Сохранить в «Мои метки»» и «Очистить «Временные метки»».
    #[test]
    fn temporary_save_and_clear() {
        let mut marks = with_temporary();
        let a = scene::kml::Item::Place(scene::kml::Place::new("а", Kind::Point, vec![(58.0, 56.0)]));
        marks.insert(&super::TEMPORARY, a.clone(), "Мои метки");
        assert_eq!(marks.save_temporary(), 1);
        assert_eq!(marks.temporary_count(), 0);
        assert_eq!(names(marks.tree.as_ref().unwrap()), ["[Временные метки]", "[Своё]", "б", "а"]);
        marks.insert(&super::TEMPORARY, a, "Мои метки");
        assert_eq!(marks.clear_temporary(), 1);
        assert_eq!(marks.temporary_count(), 0);
        assert_eq!(marks.own_count(), 4);
    }

    /// Несколько строк: перенос в порядке дерева, вложенная идёт с папкой.
    #[test]
    fn many_rows_move_and_remove() {
        let mut marks = with_temporary();
        assert!(marks.move_many(&[vec![1], vec![1, 0], vec![2]], &super::TEMPORARY, true));
        assert_eq!(marks.temporary_count(), 2);
        assert_eq!(marks.own_count(), 0);
        let Some(scene::kml::Item::Folder(temp)) = marks.tree.as_ref().unwrap().children.first() else { panic!("нет папки") };
        assert_eq!(names(temp), ["[Своё]", "б"]);
        assert!(!marks.move_many(&[vec![0, 0]], &[0, 0], true));
        assert_eq!(marks.remove_many(&[vec![0, 1], vec![0, 0], super::TEMPORARY.to_vec()]), 2);
        assert_eq!(marks.temporary_count(), 0);
        // Перед строкой, которая стоит после вынутых.
        let mut marks = with_temporary();
        marks.insert(&[], scene::kml::Item::Place(scene::kml::Place::new("в", Kind::Point, vec![(58.0, 56.0)])), "Мои метки");
        assert!(marks.move_many(&[vec![1], vec![2]], &[3], false));
        assert_eq!(names(marks.tree.as_ref().unwrap()), ["[Временные метки]", "[Своё]", "б", "в"]);
        marks.set_visible_many(&[vec![2], vec![3]], false);
        assert_eq!(marks.points().len(), 1);
        assert_eq!(names(&marks.export_many(&[vec![3], vec![2]]).unwrap()), ["б", "в"]);
    }

    /// Выбор строк: простой щелчок, ctrl, shift по показанным строкам.
    #[test]
    fn rows_are_chosen_by_ctrl_and_shift() {
        let mut state = super::TreeState { shown: vec![vec![1], vec![2], vec![3], vec![4]], ..Default::default() };
        state.click(&[1], false, false);
        assert_eq!(state.picked(), [vec![1]]);
        state.click(&[3], true, false);
        assert_eq!(state.picked(), [vec![1], vec![3]]);
        state.click(&[3], true, false);
        assert_eq!(state.picked(), [vec![1]]);
        state.click(&[4], false, true);
        assert_eq!(state.picked(), [vec![1], vec![2], vec![3], vec![4]]);
        // Выделение со стороны, например новая метка: только она.
        state.selected = Some(vec![9]);
        assert_eq!(state.picked(), [vec![9]]);
    }

    /// Высоты пришли - наложения этого кадра собираются заново, через
    /// паузу и только при другой версии высот.
    #[test]
    fn new_heights_rebuild_after_the_pause() {
        let mut marks = super::Marks::default();
        assert!(!marks.heights_due(1, 100.0));
        marks.built = Some((1, 10.0));
        assert!(!marks.heights_due(1, 100.0));
        assert!(!marks.heights_due(2, 10.0 + super::REBUILD_PAUSE / 2.0));
        assert!(marks.heights_due(2, 10.0 + super::REBUILD_PAUSE));
    }

    #[test]
    fn broken_file_is_an_error() {
        assert!(open(b"<kml><Placemark>", "bad.kml").is_err() || visible_shapes(&open(b"<kml><Placemark>", "bad.kml").unwrap().tree).is_empty());
        assert!(open(b"PK\x03\x04garbage", "bad.planetx").is_err());
    }
}
