// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Локальные смещения в метрах от первой точки на эллипсоиде.
mod instructions;
mod operations;
use super::solid::Model;
use super::{Lang, Mode, Ruler, egui, geodesic, tr};

type Point = (f64, f64);

#[derive(Clone, Copy, PartialEq, Default)]
enum Figure {
    #[default]
    Rectangle,
    Ellipse,
    Sector,
    Circle,
    Segment,
}

pub(super) struct Precision {
    pub(super) pointer: usize,
    pub(super) dimensions: bool,
    edge_length: f64,
    edge_angle: f64,
    copies: usize,
    command: String,
    invalid: bool,
    figure: Figure,
    length: f64,
    width: f64,
    bearing: f64,
    sweep: f64,
    vertex: usize,
    operand: Option<Ruler>,
    east: f64,
    north: f64,
    rotation: f64,
    scale: f64,
    offset: f64,
    buffer: f64,
    tolerance: f64,
    status: Option<&'static str>,
}

impl Default for Precision {
    fn default() -> Self {
        Self {
            pointer: 0,
            dimensions: false,
            edge_length: 50.,
            edge_angle: 0.,
            copies: 1,
            command: String::new(),
            invalid: false,
            figure: Figure::Rectangle,
            length: 60.0,
            width: 18.0,
            bearing: 0.0,
            sweep: 90.0,
            vertex: 0,
            operand: None,
            east: 0.0,
            north: 0.0,
            rotation: 0.0,
            scale: 1.0,
            offset: 5.0,
            buffer: 10.0,
            tolerance: 1.0,
            status: None,
        }
    }
}

impl Precision {
    fn build(&self, center: Point) -> Vec<Point> {
        let project = |angle, distance| geodesic::project(center.0, center.1, angle, distance);
        let offset = |along: f64, right: f64| {
            project(
                self.bearing + right.atan2(along).to_degrees(),
                along.hypot(right),
            )
        };
        let a = self.length / 2.0;
        let b = self.width / 2.0;
        match self.figure {
            Figure::Rectangle => vec![offset(a, -b), offset(a, b), offset(-a, b), offset(-a, -b)],
            Figure::Ellipse => (0..128)
                .map(|i| {
                    let t = std::f64::consts::TAU * f64::from(i) / 128.0;
                    offset(a * t.cos(), b * t.sin())
                })
                .collect(),
            Figure::Circle => geodesic::ring(center.0, center.1, self.length),
            Figure::Sector => {
                let count = (self.sweep / 3.0).ceil().max(2.0) as usize;
                let arc = (0..=count).map(|i| {
                    let angle = self.bearing + self.sweep * (i as f64 / count as f64 - 0.5);
                    project(angle, self.length)
                });
                std::iter::once(center).chain(arc).collect()
            }
            Figure::Segment => vec![center, project(self.bearing, self.length)],
        }
    }

    pub(super) fn reset_operand(&mut self) {
        self.operand = None;
        self.status = None;
    }

    pub(super) fn gesture(&self, r: &mut Ruler, start: &Ruler, index: usize, target: Point) {
        let Some(&from) = start.points.get(index) else {
            return;
        };
        let center = if self.pointer == 1 {
            from
        } else {
            start.points[self.vertex.saturating_sub(1).min(start.points.len() - 1)]
        };
        let length = geodesic::length(&[center, from]);
        let dest = geodesic::length(&[center, target]);
        if self.pointer != 1 && (length < 0.01 || dest < 0.01) {
            return;
        }
        let angle = geodesic::bearing(center, target);
        let mut spec = Self::default();
        match self.pointer {
            1 => {
                spec.east = angle.to_radians().sin() * dest;
                spec.north = angle.to_radians().cos() * dest;
            }
            2 => spec.rotation = angle - geodesic::bearing(center, from),
            3 => spec.scale = dest / length,
            _ => return,
        }
        r.points.clone_from(&start.points);
        r.holes.clone_from(&start.holes);
        spec.transform(center, &mut r.points);
        for h in &mut r.holes {
            spec.transform(center, h);
        }
    }

    fn transform(&self, pivot: Point, points: &mut [Point]) {
        let azimuth = self.east.atan2(self.north).to_degrees();
        let delta = self.east.hypot(self.north);
        let origin = if delta == 0.0 {
            pivot
        } else {
            geodesic::project(pivot.0, pivot.1, azimuth, delta)
        };
        for point in points {
            let distance = geodesic::length(&[pivot, *point]) * self.scale;
            *point = if distance == 0.0 {
                origin
            } else {
                let bearing = geodesic::bearing(pivot, *point) + self.rotation;
                geodesic::project(origin.0, origin.1, bearing, distance)
            };
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        lang: Lang,
        ruler: &mut Ruler,
        new: bool,
    ) -> bool {
        let mut built = false;
        ui.collapsing(tr(lang, "Precision drawing"), |ui| {
            if self.operand.is_some() {
                ui.label(tr(lang, "Draw polygon B"));
            }
            let modes = [
                tr(lang, "Edit vertices"),
                tr(lang, "Move by vertex"),
                tr(lang, "Rotate around selected vertex"),
                tr(lang, "Scale about selected vertex"),
                tr(lang, "Freehand drawing"),
            ];
            egui::ComboBox::from_label(tr(lang, "Mouse mode"))
                .selected_text(modes[self.pointer])
                .show_ui(ui, |ui| {
                    for (i, label) in modes.iter().enumerate().take(if new { 5 } else { 4 }) {
                        ui.selectable_value(&mut self.pointer, i, *label);
                    }
                });
            let count = ruler.points.len();
            if count == 0 {
                ui.label(tr(lang, "Click the centre or start on the globe."));
                return;
            }
            self.vertex = self.vertex.clamp(1, count);
            ui.horizontal(|ui| {
                ui.label(tr(lang, "Vertex"));
                ui.add(egui::DragValue::new(&mut self.vertex).range(1..=count));
            });
            let point = &mut ruler.points[self.vertex - 1];
            ui.horizontal(|ui| {
                ui.label(tr(lang, "Latitude"));
                ui.add(
                    egui::DragValue::new(&mut point.0)
                        .speed(0.000001)
                        .fixed_decimals(7)
                        .range(-90.0..=90.0),
                );
            });
            ui.horizontal(|ui| {
                ui.label(tr(lang, "Longitude"));
                ui.add(
                    egui::DragValue::new(&mut point.1)
                        .speed(0.000001)
                        .fixed_decimals(7)
                        .range(-180.0..=180.0),
                );
            });
            ui.checkbox(&mut self.dimensions, tr(lang, "Dimensions on map"));
            if matches!(ruler.mode, Mode::Polygon | Mode::Path) {
                ui.collapsing(tr(lang, "Length and bearing"), |ui| {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut self.edge_length)
                                .range(0.01..=1e6)
                                .speed(0.1)
                                .suffix(tr(lang, " m")),
                        );
                        ui.add(
                            egui::DragValue::new(&mut self.edge_angle)
                                .range(0.0..=360.0)
                                .suffix("°"),
                        );
                    });
                    if ui.button(tr(lang, "Set next edge")).clicked() {
                        let (lat, lon) = ruler.points[self.vertex - 1];
                        let p = geodesic::project(lat, lon, self.edge_angle, self.edge_length);
                        if self.vertex < count {
                            ruler.points[self.vertex] = p;
                        } else if ruler.mode == Mode::Polygon && ruler.finished {
                            ruler.points[0] = p;
                        } else {
                            ruler.points.push(p);
                        }
                    }
                });
            }
            if !ruler.parts.is_empty() {
                ui.label(tr(lang, "Parts will be saved as separate places"));
            }
            ui.collapsing(tr(lang, "Transform around selected vertex"), |ui| {
                for (title, value, range) in [
                    (tr(lang, "East offset (m)"), &mut self.east, -1e6..=1e6),
                    (tr(lang, "North offset (m)"), &mut self.north, -1e6..=1e6),
                    (tr(lang, "Rotation (°)"), &mut self.rotation, -360.0..=360.0),
                    (tr(lang, "Scale factor"), &mut self.scale, 0.001..=1000.0),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(title);
                        ui.add(egui::DragValue::new(value).speed(0.01).range(range));
                    });
                }
                if new && ruler.mode != Mode::Circle {
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "Number of copies"));
                        ui.add(egui::DragValue::new(&mut self.copies).range(1..=100));
                    });
                    let step = self.east.hypot(self.north);
                    if ui
                        .add_enabled(
                            step > 0.,
                            egui::Button::new(tr(lang, "Make translated copies")),
                        )
                        .clicked()
                    {
                        let bearing = self.east.atan2(self.north).to_degrees();
                        ruler.parts = (1..=self.copies)
                            .map(|i| {
                                let shift = |p: &Point| {
                                    geodesic::project(p.0, p.1, bearing, step * i as f64)
                                };
                                crate::ruler::Part {
                                    points: ruler.points.iter().map(shift).collect(),
                                    holes: ruler
                                        .holes
                                        .iter()
                                        .map(|h| h.iter().map(shift).collect())
                                        .collect(),
                                }
                            })
                            .collect();
                    }
                }
                if ui.button(tr(lang, "Apply transform")).clicked() {
                    let pivot = ruler.points[self.vertex - 1];
                    self.transform(pivot, &mut ruler.points);
                    for hole in &mut ruler.holes {
                        self.transform(pivot, hole);
                    }
                }
            });
            if count >= 2 && matches!(ruler.mode, Mode::Path | Mode::Polygon) {
                built = self.operations(ui, lang, ruler, new);
            }
            if !new || count != 1 {
                return;
            }
            let options = [
                (Figure::Rectangle, tr(lang, "Rectangle")),
                (Figure::Ellipse, tr(lang, "Ellipse")),
                (Figure::Circle, tr(lang, "Circle")),
                (Figure::Sector, tr(lang, "Sector")),
                (Figure::Segment, tr(lang, "Segment")),
            ];
            ui.horizontal_wrapped(|ui| {
                for (figure, name) in options {
                    ui.selectable_value(&mut self.figure, figure, name);
                }
            });
            let radius = matches!(self.figure, Figure::Circle | Figure::Sector);
            let mut field = |name: &str, value: &mut f64, min, max| {
                ui.horizontal(|ui| {
                    ui.label(name);
                    ui.add(
                        egui::DragValue::new(value)
                            .speed(0.1)
                            .range(min..=max)
                            .max_decimals(3),
                    );
                });
            };
            let label = if radius {
                tr(lang, "Radius (m)")
            } else {
                tr(lang, "Length (m)")
            };
            field(label, &mut self.length, 0.01, 1_000_000.0);
            if matches!(self.figure, Figure::Rectangle | Figure::Ellipse) {
                field(tr(lang, "Width (m)"), &mut self.width, 0.01, 1_000_000.0);
            }
            if self.figure != Figure::Circle {
                field(tr(lang, "Axis bearing (°)"), &mut self.bearing, 0.0, 360.0);
            }
            if self.figure == Figure::Sector {
                field(tr(lang, "Opening angle (°)"), &mut self.sweep, 0.01, 359.99);
            }
            if ui.button(tr(lang, "Build shape")).clicked() {
                ruler.points = self.build(ruler.points[0]);
                ruler.mode = if self.figure == Figure::Segment {
                    Mode::Path
                } else {
                    Mode::Polygon
                };
                ruler.finished = true;
                built = true;
            }
        });
        built
    }
}

#[derive(Default)]
pub(super) struct History {
    past: Vec<(Ruler, Model)>,
    future: Vec<(Ruler, Model)>,
    current: Option<(Ruler, Model)>,
}

impl History {
    pub(super) fn observe(&mut self, ruler: &Ruler, model: &Model) {
        if let Some((old, old_model)) = &self.current
            && old_model == model
            && old.mode == ruler.mode
            && old.finished == ruler.finished
            && old.parts == ruler.parts
            && old.holes == ruler.holes
            && old.points == ruler.points
        {
            return;
        }
        if let Some(last) = self.current.replace((ruler.clone(), model.clone())) {
            self.future.clear();
            self.past.push(last);
            if self.past.len() > 64 {
                self.past.remove(0);
            }
        }
    }

    fn step(&mut self, ruler: &mut Ruler, model: &mut Model, redo: bool) {
        let (source, dest) = if redo {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        if let Some((mut next, appearance)) = source.pop() {
            next.cursor = ruler.cursor;
            dest.push((
                std::mem::replace(ruler, next),
                std::mem::replace(model, appearance),
            ));
            self.current = Some((ruler.clone(), model.clone()));
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        lang: Lang,
        ruler: &mut Ruler,
        model: &mut Model,
    ) {
        let shortcut = |key| {
            !ui.ctx().egui_wants_keyboard_input()
                && ui.input(|i| i.modifiers.command && i.key_pressed(key))
        };
        let undo = shortcut(egui::Key::Z);
        let redo = shortcut(egui::Key::Y);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.past.is_empty(), egui::Button::new(tr(lang, "Undo")))
                .clicked()
                || undo
            {
                self.step(ruler, model, false);
            }
            if ui
                .add_enabled(!self.future.is_empty(), egui::Button::new(tr(lang, "Redo")))
                .clicked()
                || redo
            {
                self.step(ruler, model, true);
            }
        });
    }
}
