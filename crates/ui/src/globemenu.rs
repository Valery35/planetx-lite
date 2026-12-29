// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Меню правой кнопки на глобусе, перенос `ui/globemenu.py` модуля.
//!
//! Открывается щелчком правой кнопки без протяжки. Сверху - координаты
//! точки, щелчок копирует их. Пока рисуется фигура - пункты рисования.
//! Над меткой - её название и «Свойства…». Над землёй - метка и линейка
//! от неё, перелёт и облёт, маршрут, «Сведения о точке». Над моделью на пути
//! или при камере следом - «Камера следом», `model_track_items` модуля.

use eframe::egui;

use crate::i18n::{Lang, tr};

/// Что выбрали в меню.
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Example(usize, usize, i32),
    CopyCoords(String),
    RemoveVertex(usize),
    Finish,
    Continue,
    Save,
    Clear,
    Properties(Vec<usize>),
    AddPlacemark,
    CopyBuilding,
    Measure,
    FlyHere,
    Spin,
    WhatHere,
    /// «Начало маршрута» и «Конец маршрута», `route_items` модуля.
    RouteFrom,
    RouteTo,
    /// «Камера следом» за моделью на пути: номер или None - отпустить.
    Follow(Option<usize>),
    /// «Камера следом» за живым объектом: строка и ключ или None.
    FollowLive(Option<(crate::live::Kind, String)>),
    /// «Полёт»: вид самолёта `data::flightsim`.
    FlyFrom(&'static str),
    /// Номер листа из «Номенклатуры листа» - в буфер обмена.
    CopySheet(String),
    /// «Все номера в окне…».
    SheetsWindow,
    /// Свой пункт «Открыть в браузере»: адрес-шаблон.
    OpenLink(String),
    InteractivePanorama,
    /// «Добавить или изменить сайты…».
    EditLinks,
    /// «Видимость…».
    Viewshed,
    Trees,
    /// «Инсоляция…».
    Insolation,
    /// «Тени…».
    Shadows,
    /// «Изменения местности…» и «Классификация…».
    Changes,
    Classes,
    /// «Похожие области…».
    Similar,
    /// «Трассировка…».
    Trace,
    /// «Выделение объектов…».
    Objects,
    /// «Распознавание…», модуль 1.38.
    Recognize,
    Spectral,
    Emit,
    /// Окно «Данные JAXA» по участку.
    Jaxa,
    /// «Старые карты «Это Место»…».
    Etomesto,
    /// Поиск в региональных каталогах.
    Regional,
    /// «Исторические карты Рамсея…».
    Rumsey,
    /// «Космоснимки…».
    Sentinel,
    /// «Облака точек лидара».
    Lidar,
    /// «Снимки OpenAerialMap…».
    Oam,
    /// «Уклон и экспозиция…» подменю «Анализ участка».
    SlopeHere,
    /// «Затопление…», «Сток воды…», «Уровень моря…» подменю «Анализ
    /// участка».
    Flood,
    Flow,
    SeaLevel,
    /// «Архив снимков Wayback…».
    Wayback,
    /// «Земляные работы…» подменю «Анализ участка».
    Earthwork,
    /// «Орбита и след» спутника: номер NORAD или None - снять.
    SatPath(Option<i64>),
    /// «Камера следом» за спутником: номер NORAD или None - отпустить.
    SatFollow(Option<i64>),
    /// «Горизонтали вида в Мои слои», `view_contours` модуля.
    ViewContours,
}

/// Рисование под меню: вершина под курсором, завершено ли, можно ли
/// сохранить, точка ли это.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drawing {
    pub vertex: Option<usize>,
    pub finished: bool,
    pub can_save: bool,
    pub point: bool,
}

/// Открытое меню: место на экране, точка земли, метка под курсором.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobeMenu {
    pub at: egui::Pos2,
    pub point: Option<(f64, f64)>,
    /// Координаты точки словами, 6 знаков, без высоты.
    pub coords: String,
    pub place: Option<(Vec<usize>, String)>,
    pub drawing: Option<Drawing>,
    /// Модель на пути под курсором или та, за которой идёт камера:
    /// номер, название, идёт ли камера следом.
    pub mover: Option<(usize, String, bool)>,
    /// Живой объект под курсором или тот, за которым идёт камера: строка,
    /// ключ, подпись, идёт ли камера следом, `live_items` модуля.
    pub live: Option<(crate::live::Kind, String, String, bool)>,
    /// Листы карт в точке: номер и система с масштабом, `sheet_items`.
    pub sheets: Vec<(String, String)>,
    /// Свои пункты «Открыть в браузере»: название и шаблон, `link_items`.
    pub links: Vec<(String, String)>,
    /// Спутник под курсором или выбранный: номер NORAD, название,
    /// показаны ли виток и след, идёт ли камера следом,
    /// `satellite_items` модуля.
    pub satellite: Option<(i64, String, bool, bool)>,
    /// На глобусе Земля: пункты служб Земли.
    pub earth: bool,
    /// У тела есть высоты: подменю «Анализ участка».
    pub relief: bool,
    /// В программе открыт свой растр: классы по его каналам есть и у страницы.
    pub rasters: bool,
    /// Горизонтали включены: пункт «Горизонтали вида в Мои слои», как
    /// у модуля при включённых горизонталях.
    pub contours: bool,
}

impl GlobeMenu {
    /// Меню. Возвращает выбор и открыто ли оно ещё.
    pub fn show(&self, ctx: &egui::Context, lang: Lang) -> (Option<Choice>, bool) {
        let mut choice = None;
        let mut copy = false;
        let mut follow = None;
        // Область - меню: подменю открываются наведением справа, как
        // у контекстного меню egui. Простая область делала из подменю
        // всплывающее окно по щелчку: оно ложилось поверх своего меню,
        // а у меню ниже середины окна не открывалось, 30 октября 2026 года.
        let area = egui::Area::new(egui::Id::unique("planetx-globe-menu")).kind(egui::UiKind::Menu).order(egui::Order::Foreground).fixed_pos(self.at).show(ctx, |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                // Пункты - строки меню без рамок во всю ширину, как
                // у контекстного меню egui.
                egui::containers::menu::menu_style(ui.style_mut());
                ui.set_min_width(200.0);
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                    let mut pick = |ui: &mut egui::Ui, text: &str, c: Choice| {
                        if ui.button(text).clicked() {
                            choice = Some(c);
                        }
                    };
                    if self.point.is_some() {
                        if ui.button(&self.coords).on_hover_text(tr(lang, "Copy the coordinates to the clipboard.")).clicked() {
                            copy = true;
                        }
                        ui.separator();
                    }
                    if let Some(d) = self.drawing {
                        if let Some(v) = d.vertex {
                            pick(ui, tr(lang, "Delete vertex"), Choice::RemoveVertex(v));
                        }
                        if !d.point {
                            if d.finished {
                                pick(ui, tr(lang, "Continue drawing"), Choice::Continue);
                            } else {
                                pick(ui, tr(lang, "Finish drawing"), Choice::Finish);
                            }
                        }
                        ui.add_enabled_ui(d.can_save, |ui| pick(ui, tr(lang, "Save"), Choice::Save));
                        pick(ui, tr(lang, "Clear"), Choice::Clear);
                    } else if let Some((path, name)) = &self.place {
                        ui.add_enabled(false, egui::Button::new(name.as_str()));
                        pick(ui, tr(lang, "Properties…"), Choice::Properties(path.clone()));
                    }
                    if self.drawing.is_none()
                        && let Some((number, name, path, followed)) = &self.satellite
                    {
                        ui.separator();
                        ui.add_enabled(false, egui::Button::new(name.as_str()));
                        let mut on = *path;
                        if ui.checkbox(&mut on, tr(lang, "Orbit and ground track")).clicked() {
                            follow = Some(Choice::SatPath(on.then_some(*number)));
                        }
                        let mut on = *followed;
                        if ui.checkbox(&mut on, tr(lang, "Camera follows")).clicked() {
                            follow = Some(Choice::SatFollow(on.then_some(*number)));
                        }
                    }
                    if self.drawing.is_none()
                        && let Some((kind, key, label, followed)) = &self.live
                    {
                        ui.separator();
                        ui.add_enabled(false, egui::Button::new(label.as_str()));
                        let mut on = *followed;
                        if ui.checkbox(&mut on, tr(lang, "Camera follows")).clicked() {
                            follow = Some(Choice::FollowLive(on.then(|| (*kind, key.clone()))));
                        }
                    }
                    if self.drawing.is_none()
                        && let Some((index, name, followed)) = &self.mover
                    {
                        ui.separator();
                        let title = if name.is_empty() { tr(lang, "Model") } else { name.as_str() };
                        ui.add_enabled(false, egui::Button::new(title));
                        let mut on = *followed;
                        if ui.checkbox(&mut on, tr(lang, "Camera follows")).clicked() {
                            follow = Some(Choice::Follow(on.then_some(*index)));
                        }
                    }
                    if self.point.is_some() {
                        ui.separator();
                        if self.drawing.is_none() {
                            pick(ui, tr(lang, "Add placemark"), Choice::AddPlacemark);
                            if self.earth {
                                ui.menu_button(tr(lang, "Model examples"), |ui| {
                                    let key = egui::Id::unique("planetx-examples");
                                    let mut params = ui.data(|d| d.get_temp::<(usize,i32)>(key)).unwrap_or((1,0));
                                    ui.add(egui::Slider::new(&mut params.0, 1..=16).text(tr(lang, "Variant")));
                                    ui.add(egui::Slider::new(&mut params.1, -180..=180).text(tr(lang, "Clockwise, °")));
                                    ui.data_mut(|d| d.insert_temp(key, params));
                                    ui.separator();
                                    for (index, name) in crate::examples::NAMES.iter().enumerate() {
                                        pick(ui, tr(lang, name), Choice::Example(index,params.0,params.1));
                                    }
                                });
                            }
                            pick(ui,tr(lang,"Edit a building copy"),Choice::CopyBuilding);
                            pick(ui, tr(lang, "Measure distance"), Choice::Measure);
                            ui.separator();
                        }
                        pick(ui, tr(lang, "Fly to"), Choice::FlyHere);
                        pick(ui, tr(lang, "Orbit around"), Choice::Spin);
                        if self.drawing.is_none() {
                            ui.separator();
                            pick(ui, tr(lang, "Route start"), Choice::RouteFrom);
                            pick(ui, tr(lang, "Route end"), Choice::RouteTo);
                            // «Полёт», `flightsim` модуля.
                            ui.menu_button(tr(lang, "Flight"), |ui| {
                                if ui.button(tr(lang, "Fighter")).on_hover_text(tr(lang, "Up to 2000 km/h, start at 900 km/h, sharp bank.")).clicked() {
                                    follow = Some(Choice::FlyFrom(data::flightsim::FIGHTER));
                                }
                                if ui.button(tr(lang, "Propeller plane")).on_hover_text(tr(lang, "Up to 340 km/h, start at 250 km/h, smooth.")).clicked() {
                                    follow = Some(Choice::FlyFrom(data::flightsim::LIGHT));
                                }
                            });
                        }
                        if self.drawing.is_none() && self.earth {
                            ui.separator();
                            pick(ui, tr(lang, "Point details"), Choice::WhatHere);
                        }
                        // Окна расчёта и снимков у точки - одной группой,
                        // исторические карты - другой, как у модуля.
                        // «Анализ участка» - подменю `relief_items` модуля
                        // у тела с высотами. Название - как у Google Earth,
                        // решение автора от 28 октября 2026 года. Все
                        // функции в одном месте, гидрология за разделителем,
                        // как в модуле 1.21.
                        if self.drawing.is_none() {
                            ui.separator();
                            if self.relief {
                                ui.menu_button(tr(lang, "Area analysis"), |ui| {
                                    let mut item = |ui: &mut egui::Ui, text: &'static str, tip: &'static str, c: Choice| {
                                        if ui.button(tr(lang, text)).on_hover_text(tr(lang, tip)).clicked() {
                                            follow = Some(c);
                                        }
                                    };
                                    item(ui, "Slope and aspect…", "Slope and aspect of a square around the point by the heights, a summary, peaks and pits.", Choice::SlopeHere);
                                    item(ui, "Viewshed…", "Visibility and radio visibility in a circle or polygon.", Choice::Viewshed);
                                    if self.earth {
                                        if crate::canopy::available() {
                                            item(ui, "3D trees…", "Illustrative trees from CHMv2.", Choice::Trees);
                                        }
                                        item(ui, "Insolation…", "Hours of direct sun per day around the point.", Choice::Insolation);
                                        item(ui, "Shadows…", "Where it is shadow and where sun at the moment of the time slider - by the terrain, the shadows follow the slider.", Choice::Shadows);
                                        // Одно окно «Распознавание» вместо «Классификации»,
                                        // «Выделения объектов», «Трассировки» и «Похожих
                                        // областей», модуль 1.40: они - задачи окна.
                                        item(ui, "Recognition…", "Classes of the area in one window: own samples, image colours, similar to a sample, forests, fields, water, overgrown fields. The source - Sentinel-2 images of the area, the globe basemap, an opened raster or AlphaEarth.", Choice::Recognize);
                                        item(ui, "Changes of the terrain…", "Where the terrain changed between two years 2017-2025 - by AlphaEarth embeddings, a 10 m cell.", Choice::Changes);
                                        item(ui, "JAXA data…", "JAXA Earth monthly sets over the area - land and sea temperature, NDVI, chlorophyll, precipitation, soil moisture, aerosol: the series by months, month rasters and the trend map.", Choice::Jaxa);
                                        item(ui, "Minerals by spectrum…","Spectrum of a pixel of a multi-band raster and the nearest references of the USGS library, classes of the area by the angle between spectra.", Choice::Spectral);
                                        if !cfg!(target_arch = "wasm32") {
                                            item(ui, "EMIT minerals…", "NASA mineral maps from images of the EMIT spectrometer, pixel 60 m, arid regions since 2022. Files by an Earthdata key.", Choice::Emit);
                                        }
                                    }
                                    ui.separator();
                                    item(ui, "Earthwork…", "Cut and fill of the area to a level pad: volumes, colours and a difference raster.", Choice::Earthwork);
                                    item(ui, "Flooding…", "Water from the point up to the given level, area, volume and depths.", Choice::Flood);
                                    item(ui, "Water flow…", "Flow line, catchment and river network around the point.", Choice::Flow);
                                    item(ui, "Sea level…", "Raising and lowering the sea level over the whole globe.", Choice::SeaLevel);
                                });
                            }
                            if self.earth && self.contours && ui.button(tr(lang, crate::edition::to_layers("Contours of the view to My layers"))).on_hover_text(tr(lang, crate::edition::to_layers_tip("Contour lines of the visible area become a layer of «My layers» with the elev field of heights. The heights are loaded first."))).clicked() {
                                follow = Some(Choice::ViewContours);
                            }
                            if self.earth {
                                pick(ui, tr(lang, "Satellite images…"), Choice::Sentinel);
                                pick(ui, tr(lang, "Lidar point clouds"), Choice::Lidar);
                                pick(ui, tr(lang, "Regional catalogs…"), Choice::Regional);
                                // Карты Рамсея (IIIF), «Это место» и поиск
                                // OpenAerialMap не отдают данные странице,
                                // у неё этих пунктов нет.
                                if !cfg!(target_arch = "wasm32") {
                                    pick(ui, tr(lang, "OpenAerialMap imagery…"), Choice::Oam);
                                    pick(ui, tr(lang, "Wayback imagery archive…"), Choice::Wayback);
                                    ui.separator();
                                    pick(ui, tr(lang, "Rumsey historical maps…"), Choice::Rumsey);
                                    pick(ui, tr(lang, "Eto Mesto old maps…"), Choice::Etomesto);
                                }
                            }
                        }
                        // «Открыть в браузере» и «Номенклатура листа», link_items
                        // и sheet_items модуля, только на Земле.
                        if self.earth {
                            ui.separator();
                            ui.menu_button(tr(lang, "Panoramas"), |ui| {
                                for (name, template) in data::menulinks::PANORAMAS {
                                    if ui.button(tr(lang, name)).clicked() {
                                        follow = Some(Choice::OpenLink(template.to_owned()));
                                    }
                                }
                                ui.separator();
                                if ui.button(tr(lang, "Interactive viewer…")).clicked() {
                                    follow = Some(Choice::InteractivePanorama);
                                }
                            });
                            ui.menu_button(tr(lang, "Open in browser"), |ui| {
                                for (name, template) in &self.links {
                                    if ui.button(name.as_str()).clicked() {
                                        follow = Some(Choice::OpenLink(template.clone()));
                                    }
                                }
                                if !self.links.is_empty() {
                                    ui.separator();
                                }
                                if ui.button(tr(lang, "Add or edit sites…")).clicked() {
                                    follow = Some(Choice::EditLinks);
                                }
                            });
                            if self.drawing.is_none() {
                                ui.menu_button(tr(lang, "Map sheet designation"), |ui| {
                                    for (number, label) in &self.sheets {
                                        if ui.button(format!("{number}    {label}")).clicked() {
                                            follow = Some(Choice::CopySheet(number.clone()));
                                        }
                                    }
                                    ui.separator();
                                    if ui.button(tr(lang, "All numbers in a window…")).clicked() {
                                        follow = Some(Choice::SheetsWindow);
                                    }
                                });
                            }
                        }
                    }
                });
            });
        });
        if copy {
            choice = Some(Choice::CopyCoords(self.coords.clone()));
        }
        if follow.is_some() {
            choice = follow;
        }
        // Нажатие вне меню и его подменю закрывает меню. Подменю - свои
        // области того же слоя поверх всего, их нажатие меню не закрывает.
        let pressed_at = ctx.input(|i| i.pointer.interact_pos().filter(|_| i.pointer.any_pressed()));
        let outside = pressed_at.is_some_and(|p| !area.response.rect.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l.order != egui::Order::Foreground));
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let open = choice.is_none() && !outside && !escape;
        (choice, open)
    }
}
