// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Инструменты глобуса: линейка, новая метка и правка метки. Перенос
//! окон `ui/measure.py` (`RulerDialog`), `ui/draw.py` (`PlaceDialog`)
//! и вершин `ui/handles.py` (`DrawVertices`, `PropVertices`) модуля.
//!
//! Точки ставит один механизм ([`crate::ruler::Ruler`]): щелчок по
//! глобусу добавляет точку, перетаскивание двигает Землю, за курсором
//! тянется резинка. Вершина хватается в [`GRAB_PIXELS`] логических
//! пикселей и перетаскивается по рельефу. Кружок в середине отрезка
//! ставит новую вершину. Щелчок по первой вершине замыкает фигуру, по
//! последней - завершает путь ([`scene::editing`]). Backspace и Delete
//! убирают последнюю точку. Ctrl+Z и Ctrl+Y меняют шаг истории.
//!
//! Фигура инструмента рисуется поверх глобуса плоско, в пикселях
//! экрана, как резинка модуля: линии по дугам между вершинами,
//! полупрозрачная заливка, кружки вершин и середин, у линейки - длины
//! отрезков.

mod snapping;
mod precision;
pub(crate) mod solid;

use eframe::egui;
use globe_core::DVec3;
use globe_core::navigation::{Navigator, ground_under};
use scene::editing::{self, Click, Picked, Pixel};
use scene::features::{self, Kind};
use scene::kml::Place;
use scene::{geodesic, measure, placetree};

use crate::i18n::{Lang, tr, trf};
use crate::ruler::{Mode, Row, Ruler, Values, shown};

/// Логических пикселей вокруг вершины, в них она хватается.
pub const GRAB_PIXELS: f64 = 8.0;
/// Сдвиг мыши от точки нажатия, логические пиксели, после которого
/// нажатие на вершину - перетаскивание, а не щелчок, `CLICK_PIXELS`
/// модуля (`ui/handles.py`).
pub const CLICK_PIXELS: f32 = 4.0;
/// Цвет линейки, как у Google Earth: жёлтый.
pub const RULER_COLOR: [u8; 4] = [255, 214, 0, 255];
pub const RULER_FILL: [u8; 4] = [255, 214, 0, 50];
/// Цвета новой метки по умолчанию, `DEFAULT_COLOR` модуля.
pub const POINT_COLOR: [u8; 4] = [255, 214, 0, 255];
pub const LINE_COLOR: [u8; 4] = [255, 214, 0, 255];
pub const POLYGON_COLOR: [u8; 4] = [255, 255, 255, 255];
/// Прозрачность заливки многоугольника, `DEFAULT_FILL` модуля.
pub const FILL_ALPHA: u8 = 60;
pub const DEFAULT_WIDTH: f64 = 2.0;
/// Точек дуги на отрезок фигуры на экране.
pub const ARC_POINTS: usize = 32;

/// Для чего инструмент.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Purpose {
    Ruler,
    /// Новая метка.
    Place,
    /// Правка метки «Моих меток» по пути.
    Edit(Vec<usize>),
}

/// Что окно инструмента просит у окна глобуса.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Новая метка в «Мои метки».
    Add(Place),
    AddMany(Vec<Place>),
    /// Метка по пути заменяется.
    Update(Vec<usize>, Place),
    /// Профиль высот линии или пути линейки.
    Profile,
    /// Измерение линейки: окно глобуса спрашивает название, как
    /// «Сохранить измерение» модуля.
    Measure(Place),
}

// Вкладка хранится отдельно от истории редактирования геометрии.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Page { Model, Nodes, Water, Style }

/// Инструмент: точки, окно и вершины на глобусе.
pub struct Tool {
    trace: Option<egui::Pos2>,
    start_shape: Option<Ruler>,
    snap_radius: f64,
    page: Page,
    solid_model: solid::Model,
    precision: precision::Precision,
    history: precision::History,
    pub purpose: Purpose,
    pub ruler: Ruler,
    pub open: bool,
    pub name: String,
    /// Название с номером, поставленное само: сменой вида оно меняется,
    /// своё название - нет.
    auto_name: String,
    pub description: String,
    pub color: egui::Color32,
    pub width: f64,
    pub fill: bool,
    /// Единицы длины и площади линейки, номера в [`measure::LENGTH_UNITS`]
    /// и [`measure::AREA_UNITS`].
    pub length_unit: usize,
    pub area_unit: usize,
    /// Метка до правки: остальные её свойства.
    original: Option<Place>,
    /// Перетаскиваемая вершина.
    drag: Option<usize>,
    /// Вершина, на которой нажата кнопка, и сдвинулась ли мышь.
    pressed: Option<(usize, bool)>,
    /// Точка нажатия на вершину, логические пиксели окна.
    press_at: Option<egui::Pos2>,
    /// «Сохранить» из меню на глобусе: окно сохраняет, как по кнопке.
    pub save_request: bool,
    /// Поля окна свойств метки сверх названия, цвета и толщины, у правки.
    pub props: Option<crate::placeprops::PlaceFields>,
    /// Вершины не правятся: у 3D-пути высоты у каждой вершины, как
    /// `globemenu.editable` модуля.
    pub fixed: bool,
    /// Вид глобуса сейчас для «Снимок текущего вида».
    pub current_view: [f64; 5],
    /// 3D-линейка: точки ставятся на крыши и стены зданий.
    pub solid_on: bool,
    /// Здания кадра: шар отбора и треугольники. Ставит окно глобуса.
    pub targets: Vec<SolidTile>,
    /// Точки 3D-линейки в ECEF, вместе с точками линейки.
    solid: Vec<DVec3>,
}

/// Тайл зданий для луча 3D-линейки: середина, радиус, треугольники.
pub type SolidTile = (DVec3, f64, Vec<scene::measure3d::Triangle>);

/// Точка луча на здании, если он встречает его раньше земли.
fn solid_hit(targets: &[SolidTile], origin: DVec3, direction: DVec3, ground: Option<DVec3>) -> Option<DVec3> {
    let mut best: Option<f64> = None;
    for (center, radius, triangles) in targets {
        if scene::measure3d::ray_sphere(origin, direction, *center, *radius)
            && let Some(t) = scene::measure3d::ray_triangles(origin, direction, triangles)
            && best.is_none_or(|b| t < b)
        {
            best = Some(t);
        }
    }
    let point = origin + direction * best?;
    ground.is_none_or(|g| (point - origin).length() <= (g - origin).length() + 0.5).then_some(point)
}

/// Вид линейки или метки по номеру вкладки.
const RULER_MODES: [Mode; 4] = [Mode::Line, Mode::Path, Mode::Polygon, Mode::Circle];
const PLACE_MODES: [Mode; 4] = [Mode::Point, Mode::Path, Mode::Polygon, Mode::Circle];

fn rgba(c: [u8; 4]) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

fn color_of(mode: Mode) -> egui::Color32 {
    rgba(match mode {
        Mode::Point => POINT_COLOR,
        Mode::Line | Mode::Path => LINE_COLOR,
        Mode::Polygon | Mode::Circle => POLYGON_COLOR,
    })
}

impl Tool {
    /// Линейка.
    pub fn ruler() -> Self {
        Self::with(Purpose::Ruler, Mode::Line, rgba(RULER_COLOR))
    }

    /// Закрытый инструмент: окно глобуса снимает прежний.
    pub fn closed() -> Self {
        let mut tool = Self::ruler();
        tool.open = false;
        tool
    }

    pub fn building(points:Vec<(f64,f64)>, holes:Vec<Vec<(f64,f64)>>,height:f64)->Self{
        let mut tool=Self::place(Mode::Polygon);
        tool.ruler.points=points;
        tool.ruler.holes=holes;
        tool.ruler.finished=true;
        tool.solid_model=solid::Model{index:1,height,floors:(height/3.).round().clamp(1.,300.) as usize,..Default::default()};
        tool
    }

    /// Новая метка вида mode.
    pub fn place(mode: Mode) -> Self {
        Self::with(Purpose::Place, mode, color_of(mode))
    }

    /// Правка метки по пути: её точки - вершины, рисование завершено.
    pub fn edit(path: Vec<usize>, place: &Place) -> Self {
        let mode = match place.kind {
            Kind::Point => Mode::Point,
            Kind::Line => Mode::Path,
            Kind::Polygon => Mode::Polygon,
        };
        let [r, g, b, a] = place.color;
        let mut tool = Self::with(Purpose::Edit(path), mode, egui::Color32::from_rgba_unmultiplied(r, g, b, a));
        let props = crate::placeprops::PlaceFields::new(place);
        // У облёта вершины - опорные позы пути, позы между ними следуют.
        tool.ruler.points = match &props.tour_keys {
            Some(keys) => crate::placeprops::PlaceFields::tour_points(place, keys),
            None => place.points.clone(),
        };
        tool.ruler.holes = place.holes.clone().unwrap_or_default();
        tool.fixed = place.alts.is_some();
        tool.props = Some(props);
        tool.ruler.finished = true;
        tool.name = place.name.clone();
        tool.description = place.description.clone();
        tool.width = place.width;
        tool.fill = place.fill.is_some();
        tool.solid_model = solid::Model::read(place);
        tool.original = Some(place.clone());
        tool
    }

    fn with(purpose: Purpose, mode: Mode, color: egui::Color32) -> Self {
        Self {
            purpose,
            trace: None,
            start_shape: None,
            snap_radius: 0.,
            page: Page::Model,
            solid_model: solid::Model::default(),
            precision: precision::Precision::default(),
            history: precision::History::default(),
            ruler: Ruler::new(mode),
            open: true,
            name: String::new(),
            auto_name: String::new(),
            description: String::new(),
            color,
            width: DEFAULT_WIDTH,
            fill: true,
            length_unit: 0,
            area_unit: 0,
            original: None,
            drag: None,
            pressed: None,
            press_at: None,
            save_request: false,
            props: None,
            fixed: false,
            current_view: [0.0, 0.0, 1.0e7, 0.0, 0.0],
            solid_on: false,
            targets: Vec::new(),
            solid: Vec::new(),
        }
    }

    /// Название с номером для нового объекта, как «Моя метка 3». Своё
    /// название, введённое вручную, сменой вида не затирается.
    fn reset_name(&mut self, lang: Lang, names: &[String]) {
        if self.purpose != Purpose::Place {
            return;
        }
        let text = self.name.trim();
        if !text.is_empty() && text != self.auto_name {
            return;
        }
        let base = match self.ruler.mode {
            Mode::Point => tr(lang, "My placemark"),
            Mode::Path | Mode::Line => tr(lang, "My path"),
            Mode::Polygon => tr(lang, "My polygon"),
            Mode::Circle => tr(lang, "My circle"),
        };
        self.auto_name = placetree::numbered_name(base, names);
        self.name = self.auto_name.clone();
    }

    fn rgba(&self) -> [u8; 4] {
        self.color.to_srgba_unmultiplied()
    }

    /// Метка из фигуры инструмента или None.
    fn place_of(&self, description: String) -> Option<Place> {
        let figure = self.ruler.figure(false)?;
        let mut place = self.original.clone().unwrap_or_else(|| Place::new("", figure.kind, Vec::new()));
        place.kind = figure.kind;
        place.points = figure.points;
        place.holes = (figure.kind == Kind::Polygon && !self.ruler.holes.is_empty())
            .then(|| self.ruler.holes.clone());
        place.name = self.name.trim().to_string();
        place.description = description;
        let [r, g, b, a] = self.rgba();
        place.color = [r, g, b, a];
        place.width = self.width;
        place.fill = (figure.kind == Kind::Polygon && self.fill).then_some([r, g, b, FILL_ALPHA]);
        if let Some(props) = &self.props {
            if self.fixed {
                place.points = self.original.as_ref().map(|p| p.points.clone()).unwrap_or_default();
            }
            let points = place.points.clone();
            props.apply(&mut place, &points);
        }
        // Точки на зданиях стоят на своих высотах.
        if self.solid_on && self.solid.len() == place.points.len() {
            let e = globe_core::ellipsoid::Ellipsoid::wgs84();
            place.alts = Some(self.solid.iter().map(|p| e.ecef_to_geodetic(*p).2).collect());
            place.mode = "absolute".to_string();
        }
        if self.purpose == Purpose::Ruler {
            place.color = RULER_COLOR;
            place.fill = (figure.kind == Kind::Polygon).then_some(RULER_FILL);
        }
        if self.purpose != Purpose::Ruler && !self.fixed && !self.solid_on && place.tour.is_none() {
            self.solid_model.apply(&mut place);
        }
        Some(place)
    }

    /// Название окна свойств метки в панели свойств.
    pub fn edit_title(&self, lang: Lang) -> String {
        let name = self.original.as_ref().map(|p| p.name.as_str()).filter(|n| !n.is_empty()).unwrap_or(tr(lang, "Untitled"));
        trf(lang, "Properties: {name}", &[("name", name)])
    }

    /// Метка правки до правки.
    pub fn original(&self) -> Option<&Place> {
        self.original.as_ref()
    }

    /// Метка с правками окна для показа на глобусе, как `preview`
    /// окна свойств модуля.
    pub fn drafts(&self, place: Place) -> Vec<Place> {
        let mut out=vec![place];
        for (i,part) in self.ruler.parts.iter().enumerate() {
            let mut copy=out[0].clone();
            copy.points=part.points.clone();
            copy.holes=(!part.holes.is_empty()).then(||part.holes.clone());
            copy.name=format!("{} · {}",copy.name,i+2);
            out.push(copy);
        }
        out
    }

    pub fn preview(&self) -> Option<Place> {
        self.place_of(self.description.clone())
    }

    /// Тело окна свойств метки в панели свойств, как встроенное окно
    /// `PlaceProperties` модуля.
    pub fn edit_body(&mut self, ui: &mut egui::Ui, lang: Lang, names: &[String]) -> Option<Action> {
        self.place_body(ui, lang, names)
    }

    /// Окно инструмента. names - названия «Моих меток» для номера,
    /// heights - высоты точек для длины по рельефу и готовы ли они.
    /// Окно свойств метки стоит в панели свойств, здесь его нет.
    pub fn window(
        &mut self,
        ctx: &egui::Context,
        lang: Lang,
        names: &[String],
        heights: Option<(&measure::HeightsAt<'_>, bool)>,
    ) -> Option<Action> {
        if matches!(self.purpose, Purpose::Edit(_)) {
            return None;
        }
        if self.purpose == Purpose::Place && self.auto_name.is_empty() && self.name.is_empty() {
            self.reset_name(lang, names);
        }
        let title = match self.purpose {
            Purpose::Ruler => tr(lang, "Ruler").to_string(),
            _ => tr(lang, "New placemark").to_string(),
        };
        let mut open = self.open;
        let mut action = None;
        egui::Window::new(title)
            .id(egui::Id::unique("planetx-tool"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::RIGHT_TOP)
            .default_pos(ctx.content_rect().right_top() + egui::vec2(-crate::navpad::WIDTH - 2.0 * crate::navpad::MARGIN - 8.0, 60.0))
            .show(ctx, |ui| {
                ui.set_max_width(300.0);
                match self.purpose {
                    Purpose::Ruler => action = self.ruler_body(ui, lang, names, heights),
                    _ => {
                        action = self.place_body(ui, lang, names);
                    }
                }
            });
        // Окно закрывают крестик и кнопки OK и «Отмена».
        self.open &= open;
        action
    }

    /// Вкладки видов. Смена вида убирает точки.
    fn tabs(&mut self, ui: &mut egui::Ui, lang: Lang, modes: &[Mode; 4], names: &[String]) {
        let title = |m: Mode| match m {
            Mode::Point => tr(lang, "Placemark"),
            Mode::Line => tr(lang, "Line"),
            Mode::Path => tr(lang, "Path"),
            Mode::Polygon => tr(lang, "Polygon"),
            Mode::Circle => tr(lang, "Circle"),
        };
        ui.horizontal(|ui| {
            for mode in modes {
                if ui.selectable_label(self.ruler.mode == *mode, title(*mode)).clicked() && self.ruler.mode != *mode {
                    self.ruler.set_mode(*mode);
                    if self.purpose == Purpose::Place {
                        self.color = color_of(*mode);
                        self.reset_name(lang, names);
                    }
                }
            }
        });
    }

    fn ruler_body(
        &mut self,
        ui: &mut egui::Ui,
        lang: Lang,
        names: &[String],
        heights: Option<(&measure::HeightsAt<'_>, bool)>,
    ) -> Option<Action> {
        self.tabs(ui, lang, &RULER_MODES, names);
        ui.separator();
        self.solid.truncate(self.ruler.points.len());
        let values = self.ruler.values(true, heights);
        egui::Grid::new("planetx-ruler-rows").num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
            for row in shown(self.ruler.mode) {
                ui.label(row_title(lang, *row, self.ruler.mode));
                let value = row.value(&values);
                if *row == Row::Heading {
                    ui.label(value.map_or_else(|| "-".to_string(), |v| format!("{v:.1}°")));
                    ui.end_row();
                    continue;
                }
                let (units, index) = if row.is_area() {
                    (&measure::AREA_UNITS[..], &mut self.area_unit)
                } else {
                    (&measure::LENGTH_UNITS[..], &mut self.length_unit)
                };
                let code = units.get(*index).map_or("m", |u| u.0);
                let approx = *row == Row::Ground && !values.ground_ready;
                ui.label(value.map_or_else(
                    || "-".to_string(),
                    |v| format!("{}{}", if approx { "≈" } else { "" }, measure::number(measure::convert(v, code, units))),
                ));
                egui::ComboBox::from_id_salt(("planetx-ruler-unit", row.is_area()))
                    .selected_text(unit_name(lang, code))
                    .show_ui(ui, |ui| {
                        for (i, (c, _)) in units.iter().enumerate() {
                            ui.selectable_value(index, i, unit_name(lang, c));
                        }
                    });
                ui.end_row();
            }
        });
        if matches!(self.ruler.mode, Mode::Path | Mode::Polygon) {
            if ui.checkbox(&mut self.solid_on, tr(lang, "On buildings")).on_hover_text(tr(lang, "3D measuring: a point lies on the roof or wall of a building, the path goes in straight segments, the area of a polygon is true at any slope. Needs the 3D buildings row.")).changed() {
                self.ruler.clear();
                self.solid.clear();
            }
            if self.solid_on {
                ui.label(self.solid_text(lang));
            }
        }
        ui.label(egui::RichText::new(self.hint(lang)).weak());
        let mut action = None;
        // Кнопки - как у окна «Линейка» модуля: «Профиль высот»,
        // «Сохранить», «Очистить». «Сохранить» спрашивает название.
        ui.horizontal(|ui| {
            let can = self.ruler.figure(false).is_some();
            if matches!(self.ruler.mode, Mode::Line | Mode::Path)
                && ui.add_enabled(self.ruler.points.len() > 1, egui::Button::new(tr(lang, "Elevation profile"))).clicked()
            {
                action = Some(Action::Profile);
            }
            if ui.add_enabled(can, egui::Button::new(tr(lang, "Save"))).on_hover_text(tr(lang, "Put the shape into My Places with the measurement.")).clicked() || (can && std::mem::take(&mut self.save_request)) {
                let base = match self.ruler.mode {
                    Mode::Line => tr(lang, "Line"),
                    Mode::Path | Mode::Point => tr(lang, "Path"),
                    Mode::Polygon => tr(lang, "Polygon"),
                    Mode::Circle => tr(lang, "Circle"),
                };
                self.name = placetree::numbered_name(base, names);
                let text = summary(lang, &self.ruler.values(false, heights), self.ruler.mode, self.length_unit, self.area_unit);
                action = self.place_of(text).map(Action::Measure);
                self.ruler.clear();
                self.name.clear();
            }
            if ui.button(tr(lang, "Clear")).on_hover_text(tr(lang, "Remove the points.")).clicked() {
                self.ruler.clear();
                self.solid.clear();
            }
        });
        action
    }

    /// Меры 3D-линейки строкой.
    fn solid_text(&self, lang: Lang) -> String {
        if self.ruler.mode == Mode::Path {
            return trf(lang, "3D length {value} m.", &[("value", &format!("{:.2}", scene::measure3d::path_length(&self.solid)))]);
        }
        let (perimeter, area, tilt) = scene::measure3d::polygon(&globe_core::ellipsoid::Ellipsoid::wgs84(), &self.solid);
        trf(lang, "3D perimeter {perimeter} m, area {area} m², slope {tilt}°.", &[("perimeter", &format!("{perimeter:.2}")), ("area", &format!("{area:.2}")), ("tilt", &format!("{tilt:.1}"))])
    }

    fn place_body(&mut self, ui: &mut egui::Ui, lang: Lang, names: &[String]) -> Option<Action> {
        if !self.fixed && self.drag.is_none() && !ui.input(|i| i.pointer.primary_down()) {
            self.history.observe(&self.ruler,&self.solid_model);
        }
        if !self.fixed {
            let previous = self.ruler.mode;
            self.history.show(ui, lang, &mut self.ruler,&mut self.solid_model);
            if previous != self.ruler.mode {
                self.reset_name(lang, names);
            }
        }
        if self.purpose == Purpose::Place {
            self.tabs(ui, lang, &PLACE_MODES, names);
            ui.separator();
        }
        let editable = !self.fixed && self.props.as_ref().is_none_or(|p| p.tour_keys.is_none());
        let models = editable && !self.solid_on;
        if models { self.solid_model.sync_kind(&self.ruler); }
        if !editable { self.page = Page::Style; }
        else if !models && matches!(self.page, Page::Model | Page::Water) { self.page = Page::Nodes; }
        else if self.page == Page::Water && !self.solid_model.water() { self.page = Page::Model; }
        if editable {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                for (page, label, show) in [
                    (Page::Model, "Model", models),
                    (Page::Nodes, "Vertices", true),
                    (Page::Water, "Water", models && self.solid_model.water()),
                    (Page::Style, "Properties", true),
                ] {
                    if show { ui.selectable_value(&mut self.page, page, tr(lang, label)); }
                }
            });
            ui.separator();
        }
        let h = if self.purpose == Purpose::Place {
            ui.ctx().content_rect().height() - 230.
        } else { ui.available_height() - 46. };
        egui::ScrollArea::vertical().id_salt(("px-page", self.page, self.solid_model.index))
            .max_height(h.max(75.)).show(ui, |ui| {
            match self.page {
                Page::Model => {
                    self.solid_model.ui(ui, lang, &self.ruler);
                    if self.solid_model.index == 0 { ui.weak(self.hint(lang)); }
                }
                Page::Water => self.solid_model.water_ui(ui, lang, &self.ruler),
                Page::Nodes => {
                    ui.weak(self.hint(lang));
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "Snap to places and layers, m"));
                        ui.add(egui::DragValue::new(&mut self.snap_radius).speed(0.1).range(0.0..=1000.))
                            .on_hover_text(tr(lang,"Vertices, intersections and edges. 0 disables snapping."));
                    });
                    if self.precision.show(ui, lang, &mut self.ruler, self.purpose == Purpose::Place) {
                        self.reset_name(lang, names);
                    }
                    if self.purpose == Purpose::Place && self.precision.describe(ui, lang, &mut self.ruler, &mut self.solid_model) {
                        self.reset_name(lang, names);
                    }
                }
                Page::Style => {
                    egui::Grid::new("planetx-place-rows").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                        ui.label(tr(lang, "Name"));
                        ui.add(egui::TextEdit::singleline(&mut self.name).hint_text(tr(lang, "Untitled")))
                            .on_hover_text(tr(lang, "Name in My Places and the label of the point on the globe."));
                        ui.end_row();
                        if matches!(self.purpose, Purpose::Edit(_)) {
                            ui.label(tr(lang, "Description"));
                            ui.add(egui::TextEdit::multiline(&mut self.description).desired_rows(3));
                            ui.end_row();
                        }
                        ui.label(tr(lang, "Color"));
                        ui.color_edit_button_srgba(&mut self.color)
                            .on_hover_text(tr(lang, "Colour of the line and outline. The fill of a polygon is the same colour, semi-transparent."));
                        ui.end_row();
                        if self.ruler.mode != Mode::Point {
                            ui.label(tr(lang, "Width"));
                            ui.add(egui::DragValue::new(&mut self.width).range(1.0..=10.0).speed(0.1).fixed_decimals(1))
                                .on_hover_text(tr(lang, "Width of the line and outline in screen pixels. It does not depend on the scale."));
                            ui.end_row();
                        }
                        if matches!(self.ruler.mode, Mode::Polygon | Mode::Circle) && self.props.is_none() {
                            ui.label(tr(lang, "Fill"));
                            ui.checkbox(&mut self.fill, "");
                            ui.end_row();
                        }
                    });
                    let current = self.current_view;
                    if let Some(props) = &mut self.props {
                        props.ui(ui, lang, current);
                    }
                }
            }
        });
        ui.separator();
        let mut action = None;
        ui.horizontal(|ui| {
            let can = self.ruler.figure(false).is_some() && self.solid_model.section_ok(&self.ruler);
            let save = if matches!(self.purpose, Purpose::Edit(_)) { tr(lang, "OK") } else { tr(lang, "Save") };
            let requested = std::mem::take(&mut self.save_request);
            if ui.add_enabled(can, egui::Button::new(save)).on_hover_text(tr(lang, "Write the object to My Places.")).clicked() || (can && requested) {
                let place = self.place_of(self.description.clone());
                match (&self.purpose, place) {
                    (Purpose::Edit(path), Some(place)) => {
                        action = Some(Action::Update(path.clone(), place));
                        self.open = false;
                    }
                    (_, Some(place)) => {
                        action = Some(if self.ruler.parts.is_empty(){Action::Add(place)}
                            else {Action::AddMany(self.drafts(place))});
                        self.history = precision::History::default();
                        self.precision.reset_operand();
                        self.ruler.clear();
                        self.name.clear();
                        self.auto_name.clear();
                    }
                    _ => {}
                }
            }
            if self.purpose == Purpose::Place && ui.button(tr(lang, "Clear")).on_hover_text(tr(lang, "Remove the points.")).clicked() {
                self.ruler.clear();
            }
            if matches!(self.purpose, Purpose::Edit(_)) && ui.button(tr(lang, "Cancel")).clicked() {
                self.open = false;
            }
        });
        action
    }

    /// Подсказка под вкладками, как у модуля.
    fn hint(&self, lang: Lang) -> &'static str {
        if self.ruler.finished {
            return tr(lang, "Vertices are dragged with the mouse. A circle in the middle of a segment adds a vertex.");
        }
        match self.ruler.mode {
            Mode::Point => tr(lang, "A click on the globe places the placemark. The placemark is dragged with the mouse."),
            Mode::Line => tr(lang, "Two clicks on the globe set the ends of the line. Points are dragged with the mouse."),
            Mode::Path => tr(lang, "Mark the points of the path with clicks on the globe. A click on the last point finishes the path, on the first one closes the shape."),
            Mode::Polygon => tr(lang, "Mark the vertices of the polygon with clicks on the globe. A click on the first vertex finishes drawing."),
            Mode::Circle => tr(lang, "The first click on the globe sets the centre of the circle, the second one a point of the circle. Both points are dragged with the mouse."),
        }
    }

    /// Мышь и клавиши инструмента над глобусом. rect - место глобуса,
    /// ppp - пикселей кадра на логический пиксель. true - мышь занята
    /// инструментом (тянется вершина), навигации она не достаётся.
    pub fn input_layers(&mut self, ctx: &egui::Context, response: &egui::Response,
        rect: egui::Rect, ppp: f64, nav: &Navigator, sources: (&crate::marks::Marks, &crate::datalayers::DataLayers)) -> bool {
        let drag = self.drag;
        let before = self.ruler.points.len();
        let busy = self.input(ctx, response, rect, ppp, nav);
        if self.snap_radius > 0. && !self.fixed && !self.solid_on {
            let at = if drag.is_some() && self.drag.is_none() && response.drag_stopped() {
                drag
            } else if response.clicked() && !busy && (self.ruler.points.len() > before || self.ruler.mode == Mode::Point) {
                self.ruler.points.len().checked_sub(1)
            } else {None};
            if self.precision.pointer==0 && let Some(i) = at && let Some(p) = self.ruler.points.get_mut(i) {
                let mut snap = snapping::Snap::new(*p,self.snap_radius);
                for s in &sources.0.shapes {
                    if self.original.as_ref().is_some_and(|o|o.name==s.name && o.kind==s.kind) {continue;}
                    snap.part(&s.points,s.kind==Kind::Polygon);
                    for h in s.holes.iter().flatten(){snap.part(h,true);}
                }
                for l in sources.1.list.iter().filter(|l|l.visible){
                    for (_,item) in l.data.items.iter().enumerate().filter(|(n,_)|l.on(*n)){
                        for part in &item.parts{
                            snap.part(part,item.shape==data::layers::Shape::Polygon);
                        }
                    }
                }
                *p=snap.result();
            }
        }
        busy
    }

    pub fn input(&mut self, ctx: &egui::Context, response: &egui::Response, rect: egui::Rect, ppp: f64, nav: &Navigator) -> bool {
        if self.fixed {
            return false;
        }
        let to_px = |p: egui::Pos2| (f64::from(p.x - rect.min.x) * ppp, f64::from(p.y - rect.min.y) * ppp);
        let ground = |p: egui::Pos2| {
            let (px, py) = to_px(p);
            let point = ground_under(&nav.camera, px, py, nav.pose.terrain.as_ref())?;
            let (lat, lon, _) = nav.camera.ellipsoid.ecef_to_geodetic(point);
            Some((lat, lon))
        };
        let (pressed, down, released, pos, keys) = ctx.input(|i| {
            let keys = i.key_pressed(egui::Key::Backspace) || i.key_pressed(egui::Key::Delete);
            (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.primary_released(), i.pointer.interact_pos(), keys)
        });
        if keys && !ctx.egui_wants_keyboard_input() {
            self.ruler.remove_last();
        }
        // Щелчок по окну или меню над глобусом глобусу не достаётся.
        let on_globe = pos.is_some_and(|p| rect.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l == response.layer_id));
        self.ruler.cursor = response.hover_pos().and_then(ground);
        if self.precision.pointer==4 && self.purpose==Purpose::Place && matches!(self.ruler.mode,Mode::Polygon|Mode::Path) && !self.ruler.finished {
            if pressed && on_globe && let Some(p)=pos && let Some((lat,lon))=ground(p){
                self.ruler.add(lat,lon);
                self.trace=Some(p);
            }
            if let Some(last)=self.trace {
                if !down {
                    self.trace=None;
                    if self.ruler.points.len()>=if self.ruler.mode==Mode::Polygon{3}else{2}{self.ruler.finish();}
                }else if let Some(p)=pos && last.distance(p)>5. && self.ruler.points.len()<4000 && let Some((lat,lon))=ground(p){
                    self.ruler.add(lat,lon);
                    self.trace=Some(p);
                }
                return true;
            }
        } else {self.trace=None;}
        let radius = GRAB_PIXELS * ppp;
        if pressed && on_globe && let Some(p) = pos {
            let (px, py) = to_px(p);
            let (vertices, middles) = self.handles(nav);
            self.press_at = Some(p);
            match editing::pick(&vertices, &middles, px, py, radius) {
                Some(Picked::Vertex(i)) => {
                    self.start_shape = (1..=3).contains(&self.precision.pointer).then(||self.ruler.clone());
                    self.drag = Some(i);
                    self.pressed = Some((i, false));
                }
                Some(Picked::Middle(i)) => {
                    // Кружок середины ставит новую вершину и тянет её.
                    if let Some((lat, lon)) = ground(p) {
                        self.ruler.insert(i + 1, lat, lon);
                        self.drag = Some(i + 1);
                        self.pressed = Some((i + 1, true));
                    }
                }
                None => {}
            }
        }
        if let Some(index) = self.drag {
            if down {
                let far = pos.zip(self.press_at).is_some_and(|(p, at)| p.distance(at) > CLICK_PIXELS);
                let moved = self.pressed.is_some_and(|(_, m)| m) || far;
                if moved && let Some((lat, lon)) = pos.and_then(ground) {
                    if let Some(start)=&self.start_shape {
                        self.precision.gesture(&mut self.ruler,start,index,(lat,lon));
                    } else {
                        self.ruler.move_to(index, lat, lon);
                    }
                    if let Some((_, m)) = &mut self.pressed {
                        *m = true;
                    }
                }
                return true;
            }
            self.drag = None;
            self.start_shape = None;
            if let Some((index, false)) = self.pressed.take() {
                // Щелчок по вершине без перетаскивания.
                match editing::click_result(self.ruler.mode.drawing(), self.ruler.points.len(), index, self.ruler.finished) {
                    Some(Click::Close) => {
                        if self.ruler.mode == Mode::Path {
                            self.ruler.mode = Mode::Polygon;
                        }
                        self.ruler.finish();
                    }
                    Some(Click::Finish) => self.ruler.finish(),
                    None => {}
                }
            }
            return true;
        }
        if released {
            self.pressed = None;
        }
        if self.solid_on {
            if keys {
                self.solid.pop();
            }
            if response.clicked() && on_globe && let Some(p) = pos {
                let (px, py) = to_px(p);
                let (origin, direction) = nav.camera.ray(px, py);
                let under = ground_under(&nav.camera, px, py, nav.pose.terrain.as_ref());
                if let Some(point) = solid_hit(&self.targets, origin, direction, under).or(under) {
                    let (lat, lon, _) = nav.camera.ellipsoid.ecef_to_geodetic(point);
                    self.ruler.add(lat, lon);
                    self.solid.push(point);
                }
            }
            return false;
        }
        if response.clicked() && on_globe && let Some((lat, lon)) = pos.and_then(ground) {
            if self.ruler.mode == Mode::Point && !self.ruler.points.is_empty() {
                self.ruler.move_to(0, lat, lon);
            } else {
                self.ruler.add(lat, lon);
            }
        }
        false
    }

    /// Точка (широта, долгота) на рельефе в ECEF.
    fn ecef(nav: &Navigator, (lat, lon): (f64, f64)) -> DVec3 {
        let h = nav.pose.terrain.as_ref().map_or(0.0, |t| t(lat, lon));
        nav.camera.ellipsoid.geodetic_to_ecef(lat, lon, h)
    }

    /// Точка экрана, кадровые пиксели, и видна ли: перед камерой и на
    /// обращённой к глазу стороне Земли.
    fn pixel(nav: &Navigator, p: (f64, f64)) -> Pixel {
        let point = Self::ecef(nav, p);
        let (px, front) = nav.camera.project(point);
        let facing = (nav.camera.eye - point).dot(point.normalize_or_zero()) > 0.0;
        ([px.x, px.y], front && facing)
    }

    /// Вершины и середины отрезков в пикселях кадра. Середины - только
    /// когда рисование завершено.
    fn handles(&self, nav: &Navigator) -> (Vec<Pixel>, Vec<Pixel>) {
        let vertices = self.ruler.points.iter().map(|p| Self::pixel(nav, *p)).collect();
        let closed = matches!(self.ruler.mode, Mode::Polygon);
        let middles = if self.ruler.finished && !matches!(self.ruler.mode, Mode::Point | Mode::Circle) {
            measure::segment_midpoints(&self.ruler.points, closed).into_iter().map(|p| Self::pixel(nav, p)).collect()
        } else {
            Vec::new()
        };
        (vertices, middles)
    }

    /// Фигура, вершины и подписи отрезков поверх глобуса.
    pub fn paint(&self, painter: &egui::Painter, rect: egui::Rect, ppp: f64, nav: &Navigator, lang: Lang, elevations: data::viewshed::Heights) {
        let to_screen = |p: [f64; 2]| rect.min + egui::vec2((p[0] / ppp) as f32, (p[1] / ppp) as f32);
        let color = if self.purpose == Purpose::Ruler { rgba(RULER_COLOR) } else { self.color };
        let stroke = egui::Stroke::new(self.width as f32, color);
        for part in &self.ruler.parts {
            if let [point]=part.points.as_slice() {
                let (p,visible)=Self::pixel(nav,*point);
                if visible{painter.circle_filled(to_screen(p),4.,color);}
            }
        }
        if let Some(figure) = self.ruler.figure(true) {
            let closed = figure.kind == Kind::Polygon;
            let mut pairs: Vec<((f64, f64), (f64, f64))> = figure.points.windows(2).map(|w| (w[0], w[1])).collect();
            if closed
                && figure.points.len() >= 3
                && let (Some(a), Some(b)) = (figure.points.last(), figure.points.first())
            {
                pairs.push((*a, *b));
            }
            if closed {
                let fill_alpha = if self.purpose == Purpose::Ruler { RULER_FILL[3] } else if self.fill { FILL_ALPHA } else { 0 };
                let mut rings = vec![figure.points.clone()];
                for hole in &self.ruler.holes {
                    pairs.extend(hole.iter().copied().zip(hole.iter().copied().cycle().skip(1)));
                    rings.push(hole.clone());
                }
                let pixels: Vec<Pixel> = rings.iter().flatten().map(|p| Self::pixel(nav, *p)).collect();
                if fill_alpha > 0 && pixels.iter().all(|p| p.1) {
                    let [r, g, b, _] = color.to_srgba_unmultiplied();
                    let fill = egui::Color32::from_rgba_unmultiplied(r, g, b, fill_alpha);
                    let mut mesh = egui::Mesh::default();
                    for (p, _) in &pixels {
                        mesh.colored_vertex(to_screen(*p), fill);
                    }
                    let indices = if rings.len() == 1 {
                        features::triangulate(&features::plane(&figure.points))
                    } else {
                        features::holed_triangles(&rings)
                    };
                    for tri in indices.as_chunks::<3>().0 {
                        mesh.add_triangle(tri[0], tri[1], tri[2]);
                    }
                    painter.add(egui::Shape::mesh(mesh));
                }
            }
            for (a, b) in pairs {
                let arc = features::densify(&[a, b], false, geodesic::length(&[a, b]) / ARC_POINTS as f64 + 1e-6, ARC_POINTS + 1);
                let pixels: Vec<Pixel> = arc.iter().map(|p| Self::pixel(nav, *p)).collect();
                for w in pixels.windows(2) {
                    if w[0].1 && w[1].1 {
                        painter.line_segment([to_screen(w[0].0), to_screen(w[1].0)], stroke);
                    }
                }
                if self.precision.dimensions && figure.points.len()<=100 {
                    let distance=geodesic::length(&[a,b]);
                    if distance>0.01 && let Some(mid)=measure::segment_midpoints(&[a,b],false).first(){
                        let (p,visible)=Self::pixel(nav,*mid);
                        if visible {
                            let mut label=format!("{distance:.2}{} · {:.1}°",tr(lang," m"),geodesic::bearing(a,b).rem_euclid(360.));
                            if let [za,zb]=elevations(&[a,b]).as_slice() && za.is_finite() && zb.is_finite(){
                                label.push_str(&format!(" · {:+.1}%",(zb-za)*100./distance));
                            }
                            painter.text(to_screen(p),egui::Align2::CENTER_BOTTOM,label,egui::FontId::proportional(12.),color);
                        }
                    }
                }
                if self.purpose == Purpose::Ruler && !closed && figure.points.len() > 2 {
                    // Длина отрезка у его середины, как подписи линейки модуля.
                    if let Some(mid) = measure::segment_midpoints(&[a, b], false).first() {
                        let (p, visible) = Self::pixel(nav, *mid);
                        if visible {
                            let code = measure::LENGTH_UNITS.get(self.length_unit).map_or("m", |u| u.0);
                            let text = format!(
                                "{} {}",
                                measure::number(measure::convert(geodesic::length(&[a, b]), code, &measure::LENGTH_UNITS)),
                                unit_short(lang, code)
                            );
                            painter.text(to_screen(p), egui::Align2::CENTER_BOTTOM, text, egui::FontId::proportional(12.0), color);
                        }
                    }
                }
            }
        }
        let (vertices, middles) = self.handles(nav);
        for (p, visible) in middles {
            if visible {
                painter.circle(to_screen(p), 3.5, egui::Color32::from_white_alpha(160), egui::Stroke::new(1.0, egui::Color32::from_gray(40)));
            }
        }
        for (i, (p, visible)) in vertices.into_iter().enumerate() {
            if visible {
                let r = if self.drag == Some(i) { 6.0 } else { 5.0 };
                painter.circle(to_screen(p), r, egui::Color32::WHITE, egui::Stroke::new(1.5, egui::Color32::from_gray(30)));
            }
        }
    }
}

/// Название строки величины.
fn row_title(lang: Lang, row: Row, mode: Mode) -> &'static str {
    match row {
        Row::Length if matches!(mode, Mode::Line | Mode::Path) => tr(lang, "Map length"),
        Row::Length => tr(lang, "Length"),
        Row::Ground => tr(lang, "Ground length"),
        Row::Heading => tr(lang, "Heading"),
        Row::Perimeter => tr(lang, "Perimeter"),
        Row::Area => tr(lang, "Area"),
        Row::Radius => tr(lang, "Radius"),
    }
}

/// Название единицы для списка.
fn unit_name(lang: Lang, code: &str) -> &'static str {
    match code {
        "km" => tr(lang, "Kilometres"),
        "mi" => tr(lang, "Miles"),
        "nmi" => tr(lang, "Nautical miles"),
        "m2" => tr(lang, "Square metres"),
        "ha" => tr(lang, "Hectares"),
        "km2" => tr(lang, "Square kilometres"),
        "mi2" => tr(lang, "Square miles"),
        _ => tr(lang, "Metres"),
    }
}

/// Краткое название единицы для текста измерения.
fn unit_short(lang: Lang, code: &str) -> &'static str {
    match code {
        "km" => tr(lang, "km"),
        "mi" => tr(lang, "mi"),
        "nmi" => tr(lang, "nmi"),
        "m2" => tr(lang, "m²"),
        "ha" => tr(lang, "ha"),
        "km2" => tr(lang, "km²"),
        "mi2" => tr(lang, "sq mi"),
        _ => tr(lang, "m"),
    }
}

/// Текст измерения для «Моих меток», `summary` модуля: «Длина на карте
/// 1.25 км, длина по рельефу 1.27 км».
pub fn summary(lang: Lang, values: &Values, mode: Mode, length_unit: usize, area_unit: usize) -> String {
    let mut parts: Vec<String> = Vec::new();
    for row in shown(mode) {
        let Some(value) = row.value(values) else {
            continue;
        };
        let mut title = row_title(lang, *row, mode).to_string();
        if !parts.is_empty() {
            let mut chars = title.chars();
            title = chars.next().map(|c| c.to_lowercase().chain(chars).collect()).unwrap_or_default();
        }
        if *row == Row::Heading {
            parts.push(format!("{title} {value:.1}°"));
            continue;
        }
        let (units, index) = if row.is_area() { (&measure::AREA_UNITS[..], area_unit) } else { (&measure::LENGTH_UNITS[..], length_unit) };
        let code = units.get(index).map_or("m", |u| u.0);
        parts.push(format!("{title} {} {}", measure::number(measure::convert(value, code, units)), unit_short(lang, code)));
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::summary;
    use crate::i18n::Lang;
    use crate::ruler::{Mode, Values};

    #[test]
    fn summary_text() {
        let v = Values { length: Some(1250.0), ground: Some(1270.0), heading: Some(45.04), ..Values::default() };
        assert_eq!(summary(Lang::EN, &v, Mode::Line, 1, 0), "Map length 1.25 km, ground length 1.27 km, heading 45.0°");
        let v = Values { perimeter: Some(400.0), area: Some(10_000.0), ..Values::default() };
        assert_eq!(summary(Lang::EN, &v, Mode::Polygon, 0, 1), "Perimeter 400.00 m, area 1.00 ha");
    }
}

#[cfg(test)]
mod solid_tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;

    #[test]
    fn roof_before_ground_is_taken_and_ground_before_roof_is_not() {
        let roof = [DVec3::new(-5.0, -5.0, 20.0), DVec3::new(5.0, -5.0, 20.0), DVec3::new(0.0, 5.0, 20.0)];
        let targets = vec![(DVec3::new(0.0, 0.0, 20.0), 10.0, vec![roof])];
        let eye = DVec3::new(0.0, 0.0, 100.0);
        let hit = solid_hit(&targets, eye, DVec3::NEG_Z, Some(DVec3::ZERO)).expect("крыша");
        assert!((hit.z - 20.0).abs() < 1e-9);
        // Земля ближе здания: луч упирается в неё.
        assert!(solid_hit(&targets, eye, DVec3::NEG_Z, Some(DVec3::new(0.0, 0.0, 50.0))).is_none());
        assert!(solid_hit(&targets, eye, DVec3::Z, Some(DVec3::ZERO)).is_none());
    }
}

#[cfg(test)]
mod wrangel_test {
    use super::*;
    use globe_core::{DMat3, camera::Camera, ellipsoid::Ellipsoid, navigation::Pose};
    use scene::kml::{Folder, Item};

    #[test]
    fn clicks_across_dateline_survive_my_places() {
        let ctx = egui::Context::default();
        let mut camera = Camera::new(Ellipsoid::wgs84(), DVec3::ZERO, DMat3::IDENTITY);
        camera.width = 800;
        camera.height = 600;
        let nav = Navigator::new(camera, Pose::new(71.3, 180.0, 1150000.0, 0.0, 0.0));
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let mut tool = Tool::place(Mode::Polygon);
        let ring = [(70.0, 176.0), (70.0, -176.0), (72.6, -176.0), (72.6, 176.0)];
        let mut frame = |events| {
            let raw = egui::RawInput { screen_rect: Some(rect), events, ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| {
                let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                tool.input(&ctx, &response, rect, 1.0, &nav);
            });
            out.textures_delta.clear();
        };
        frame(Vec::new());
        for pos in ring.iter().chain(ring.first()) {
            let ([x, y], visible) = Tool::pixel(&nav, *pos);
            assert!(visible);
            let at = egui::pos2(x as f32, y as f32);
            for pressed in [true, false] {
                frame(vec![egui::Event::PointerMoved(at), egui::Event::PointerButton {
                    pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
                }]);
            }
        }
        assert!(tool.ruler.finished);
        let mut root = Folder::new("Wrangel");
        root.children.extend(tool.preview().map(Item::Place));
        let back = crate::places::to_text(&root).ok().and_then(|s| crate::places::from_text(&s));
        let place = back.as_ref().and_then(|f| f.children.first());
        assert!(matches!(place, Some(Item::Place(p)) if p.kind == Kind::Polygon && p.points.len() == 4 &&
            p.points.iter().zip(ring).all(|(p, q)| (p.0-q.0).abs()<0.001 && (p.1-q.1).abs()<0.001)));
    }
}
