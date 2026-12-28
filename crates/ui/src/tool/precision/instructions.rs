// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0
//! Короткие команды относительно одной опорной точки.
use super::super::solid::{KINDS, Model};
use super::{Figure, Lang, Mode, Precision, Ruler, egui, tr};

impl Precision {
    fn parse_command(&self) -> Option<(Self, Model)> {
        let text = self.command.to_lowercase().replace(',', ".");
        let mut words = text
            .split(|c: char| c.is_whitespace() || matches!(c, '×' | 'х' | 'x' | '*'))
            .filter(|w| !w.is_empty());
        let (fig, mut name, count) = match words.next()? {
            "дом" | "building" | "house" | "здание" => ("rectangle", "flat", 3),
            "куб" | "cube" => ("rectangle", "flat", 1),
            "сфера" | "sphere" | "шар" => ("circle", "sphere", 1),
            "цилиндр" | "cylinder" => ("circle", "flat", 2),
            "конус" | "cone" => ("circle", "cone", 2),
            "пирамида" | "pyramid" => ("rectangle", "pyramid", 3),
            "мачта" | "mast" => ("point", "mast", 2),
            "круг" | "circle" => ("circle", "", 1),
            "прямоугольник" | "rectangle" => ("rectangle", "", 2),
            "эллипс" | "ellipse" => ("ellipse", "", 2),
            "сектор" | "sector" => ("sector", "", 3),
            "отрезок" | "segment" => ("segment", "", 2),
            "стена" | "wall" => ("segment", "wall", 3),
            "труба" | "pipe" => ("segment", "pipe", 4),
            _ => return None,
        };
        let mut tokens: Vec<_> = words.collect();
        let roof = tokens.len() == 6 && name == "flat" && count == 3;
        if roof {
            name = match tokens.remove(3) {
                "двускатная" | "gable" => "gabled",
                "вальмовая" | "hip" => "hipped",
                "односкатная" | "shed" => "skillion",
                "мансардная" | "mansard" => "mansard",
                _ => return None,
            };
        }
        if tokens.len() != count + if roof { 2 } else { 0 } {
            return None;
        }
        let args: Vec<f64> = tokens
            .iter()
            .map(|t| t.parse())
            .collect::<Result<_, _>>()
            .ok()?;
        for (i, &v) in args.iter().enumerate() {
            let angle = (i == 4 && roof) || (i == 1 && matches!(fig, "segment" | "sector"));
            if !(if angle { 0.0..=360. } else { 0.01..=10000. }).contains(&v) {
                return None;
            }
        }
        let length = args[0];
        let width = if matches!(fig, "rectangle" | "ellipse") && count > 1 {
            args[1]
        } else {
            length
        };
        let bearing = if matches!(fig, "segment" | "sector") {
            args[1]
        } else {
            0.
        };
        let sweep = if fig == "sector" { args[2] } else { 90. };
        if sweep >= 360. {
            return None;
        }
        let height = if name == "sphere" {
            2. * length
        } else if fig == "circle" && count == 2 {
            args[1]
        } else if count >= 3 {
            args[2]
        } else {
            length
        };
        let rise = if roof || name == "pipe" {
            args[3]
        } else if name == "mast" {
            args[1]
        } else {
            3.
        };
        let az = if roof { args[4] } else { 90. };
        let index = KINDS.iter().position(|k| *k == name)?;
        let figure = match fig {
            "circle" => Figure::Circle,
            "ellipse" => Figure::Ellipse,
            "sector" => Figure::Sector,
            "segment" => Figure::Segment,
            _ => Figure::Rectangle,
        };
        Some((
            Self {
                length,
                width,
                bearing,
                sweep,
                figure,
                ..Default::default()
            },
            Model {
                index,
                height,
                rise,
                az,
                floors: (height / 3.).round().clamp(1., 300.) as usize,
                ..Default::default()
            },
        ))
    }

    pub(in crate::tool) fn describe(
        &mut self,
        ui: &mut egui::Ui,
        lang: Lang,
        r: &mut Ruler,
        m: &mut Model,
    ) -> bool {
        let mut built = false;
        ui.collapsing(tr(lang, "Create from description"), |ui| {
            ui.weak(tr(lang, "Circle 50 · Cube 20 · Mast 30 0.5"));
            ui.weak(tr(lang, "House 40×15×9 · Sector 100 90 60"));
            let input = ui.add(
                egui::TextEdit::singleline(&mut self.command)
                    .hint_text(tr(lang, "House 40×15×9 gable 3 90")),
            );
            if input.changed() {
                self.invalid = false;
            }
            if r.points.len() != 1 {
                ui.label(tr(lang, "Select one anchor point"));
                return;
            }
            if ui.button(tr(lang, "Create from description")).clicked()
                || (input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
            {
                if let Some((spec, model)) = self.parse_command() {
                    if KINDS[model.index] == "mast" {
                        r.mode = Mode::Point;
                    } else {
                        r.points = spec.build(r.points[0]);
                        r.mode = if spec.figure == Figure::Segment {
                            Mode::Path
                        } else {
                            Mode::Polygon
                        };
                    }
                    r.finished = true;
                    r.holes.clear();
                    *m = model;
                    built = true;
                }
                self.invalid = !built;
            }
            if self.invalid {
                ui.label(tr(lang, "Check command and dimensions"));
            }
        });
        built
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_dimensions() -> Result<(), &'static str> {
        let mut p = Precision {
            command: "Дом 40×15×9 двускатная 3 90".into(),
            ..Default::default()
        };
        let (spec, m) = p.parse_command().ok_or("command")?;
        assert_eq!(
            (spec.length, spec.width, m.height, m.rise, m.az),
            (40., 15., 9., 3., 90.)
        );
        assert_eq!(KINDS[m.index], "gabled");
        for bad in ["дом 9", "sector 40 90 360", "circle NaN", "mast 20 -1"] {
            p.command = bad.into();
            assert!(p.parse_command().is_none());
        }
        Ok(())
    }
}
