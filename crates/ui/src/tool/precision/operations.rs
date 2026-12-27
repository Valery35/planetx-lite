// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Локальная азимутальная проекция с началом в первой вершине.
use super::{Lang, Mode, Point, Precision, Ruler, egui, geodesic, tr};
use geo::{BooleanOps, Buffer, ChaikinSmoothing, Coord, LineString, Polygon, Simplify, Validation};

#[derive(Clone, Copy)]
enum Operation {
    Check,
    Union,
    Difference,
    Repair,
    Split,
    Parallel(f64),
    Intersection,
    Remember,
    Smooth,
    Simplify(f64),
    Buffer(f64),
    Arc,
}

fn parallel(line: &LineString, distance: f64) -> Option<LineString> {
    let mut normals = Vec::new();
    for pair in line.0.windows(2) {
        let x = pair[1].x - pair[0].x;
        let y = pair[1].y - pair[0].y;
        let length = x.hypot(y);
        if length < 1e-8 {
            return None;
        }
        normals.push((-y / length, x / length));
    }
    let mut out = vec![];
    for (i, p) in line.0.iter().enumerate() {
        let &(a, b) = normals.get(i.saturating_sub(1))?;
        let &(u, v) = normals.get(i).or_else(|| normals.last())?;
        let denom = 1. + a * u + b * v;
        if denom < 0.02 {
            return None;
        }
        out.push(Coord {
            x: p.x + distance * (a + u) / denom,
            y: p.y + distance * (b + v) / denom,
        });
    }
    Some(LineString::new(out))
}

fn arc(line: &LineString) -> Option<LineString> {
    let [a, b, c] = line.0.as_slice() else {
        return None;
    };
    let (x, y) = (b.x - a.x, b.y - a.y);
    let (u, v) = (c.x - a.x, c.y - a.y);
    let det = 2.0 * (x * v - y * u);
    let m = x * x + y * y;
    let n = u * u + v * v;
    if det.abs() <= 1e-10 * m.max(n) {
        return None;
    }
    let cx = a.x + (m * v - n * y) / det;
    let cy = a.y + (n * x - m * u) / det;
    let radius = (a.x - cx).hypot(a.y - cy);
    let angle = |p: &Coord| (p.y - cy).atan2(p.x - cx);
    let mut points = Vec::new();
    for (from, to) in [(a, b), (b, c)] {
        let start = angle(from);
        let turn =
            ((angle(to) - start) * det.signum()).rem_euclid(std::f64::consts::TAU) * det.signum();
        let steps = (turn.abs().to_degrees() / 3.0).ceil().max(1.0) as usize;
        points.push(*from);
        for i in 1..steps {
            let t = start + turn * i as f64 / steps as f64;
            points.push(Coord {
                x: cx + radius * t.cos(),
                y: cy + radius * t.sin(),
            });
        }
    }
    points.push(*c);
    Some(LineString::new(points))
}

fn apply(
    ruler: &mut Ruler,
    op: Operation,
    lang: Lang,
    operand: Option<&Ruler>,
) -> Result<(), &'static str> {
    let invalid = tr(lang, "Invalid or degenerate geometry");
    let limit = tr(lang, "Use a local extent below 500 km");
    let origin = *ruler.points.first().ok_or(invalid)?;
    let local = |points: &[Point]| -> Result<LineString, &'static str> {
        let mut coords = Vec::new();
        for &point in points {
            let distance = geodesic::length(&[origin, point]);
            if !distance.is_finite() || distance > 500_000.0 {
                return Err(limit);
            }
            let angle = geodesic::bearing(origin, point).to_radians();
            coords.push(Coord {
                x: distance * angle.sin(),
                y: distance * angle.cos(),
            });
        }
        Ok(LineString::new(coords))
    };
    let polygon = |r: &Ruler| -> Result<Polygon, &'static str> {
        let holes = r
            .holes
            .iter()
            .map(|h| local(h))
            .collect::<Result<Vec<_>, _>>()?;
        let poly = Polygon::new(local(&r.points)?, holes);
        if (!matches!(op, Operation::Repair) && !poly.is_valid()) || poly.exterior().0.len() < 4 {
            return Err(invalid);
        }
        Ok(poly)
    };
    let global = |line: &LineString, closed: bool| -> Result<Vec<Point>, &'static str> {
        let mut result = Vec::new();
        for p in line
            .0
            .iter()
            .take(line.0.len().saturating_sub(usize::from(closed)))
        {
            let distance = p.x.hypot(p.y);
            if !distance.is_finite() || distance > 500_000.0 {
                return Err(limit);
            }
            result.push(geodesic::project(
                origin.0,
                origin.1,
                p.x.atan2(p.y).to_degrees(),
                distance,
            ));
        }
        Ok(result)
    };
    let mut extra = Vec::new();
    let mut single = |mut polygons: geo::MultiPolygon| {
        let main = polygons.0.pop().ok_or(invalid)?;
        for p in polygons.0 {
            if !p.is_valid() {
                return Err(invalid);
            }
            extra.push(crate::ruler::Part {
                points: global(p.exterior(), true)?,
                holes: p
                    .interiors()
                    .iter()
                    .map(|h| global(h, true))
                    .collect::<Result<Vec<_>, _>>()?,
            });
        }
        Ok(main)
    };
    let result = if ruler.mode == Mode::Polygon {
        let b = polygon(ruler)?;
        match op {
            Operation::Check | Operation::Remember => return Ok(()),
            Operation::Repair => single(b.union(&geo::MultiPolygon::new(vec![])))?,
            Operation::Smooth => b.chaikin_smoothing(1),
            Operation::Simplify(tolerance) => b.simplify(tolerance),
            Operation::Buffer(distance) => single(b.buffer(distance))?,
            Operation::Arc => return Err(invalid),
            _ => {
                let a = polygon(operand.ok_or(tr(lang, "First draw polygon A"))?)?;
                single(match op {
                    Operation::Split => {
                        let mut pieces = a.difference(&b);
                        let inside = a.intersection(&b);
                        if pieces.0.is_empty() || inside.0.is_empty() {
                            return Err(invalid);
                        }
                        pieces.0.extend(inside.0);
                        pieces
                    }
                    Operation::Union => a.union(&b),
                    Operation::Intersection => a.intersection(&b),
                    _ => a.difference(&b),
                })?
            }
        }
    } else {
        let line = local(&ruler.points)?;
        if !line.is_valid() {
            return Err(invalid);
        }
        if let Operation::Buffer(distance) = op {
            single(line.buffer(distance))?
        } else {
            let path = match op {
                Operation::Check => return Ok(()),
                Operation::Smooth => line.chaikin_smoothing(1),
                Operation::Simplify(tolerance) => line.simplify(tolerance),
                Operation::Parallel(d) => parallel(&line, d).ok_or(invalid)?,
                Operation::Arc => arc(&line).ok_or(invalid)?,
                _ => return Err(invalid),
            };
            if !path.is_valid() || path.0.len() < 2 {
                return Err(invalid);
            }
            ruler.points = global(&path, false)?;
            ruler.finished = true;
            return Ok(());
        }
    };
    if !result.is_valid() || result.exterior().0.len() < 4 {
        return Err(invalid);
    }
    let holes = result
        .interiors()
        .iter()
        .map(|h| global(h, true))
        .collect::<Result<Vec<_>, _>>()?;
    ruler.points = global(result.exterior(), true)?;
    ruler.parts.extend(extra);
    ruler.holes = holes;
    ruler.mode = Mode::Polygon;
    ruler.finished = true;
    Ok(())
}

impl Precision {
    pub(super) fn operations(
        &mut self,
        ui: &mut egui::Ui,
        lang: Lang,
        ruler: &mut Ruler,
        new: bool,
    ) -> bool {
        let mut op = None;
        ui.collapsing(tr(lang, "Geometry operations"), |ui| {
            if new && ruler.mode == Mode::Polygon && ruler.points.len() >= 3 {
                if ui.button(tr(lang, "Remember polygon A")).clicked() {
                    op = Some(Operation::Remember);
                }
                if self.operand.is_some() {
                    for (title, action) in [
                        (tr(lang, "Split A along B"), Operation::Split),
                        (tr(lang, "Union A + B"), Operation::Union),
                        (tr(lang, "Intersection A ∩ B"), Operation::Intersection),
                        (tr(lang, "Difference A − B"), Operation::Difference),
                    ] {
                        if ui.button(title).clicked() {
                            op = Some(action);
                        }
                    }
                }
            }
            if ruler.mode == Mode::Polygon && ui.button(tr(lang, "Repair outline")).clicked() {
                op = Some(Operation::Repair);
            }
            if ruler.mode == Mode::Path {
                ui.horizontal(|ui| {
                    ui.label(tr(lang, "Left offset, m"));
                    ui.add(egui::DragValue::new(&mut self.offset).range(-1e5..=1e5));
                    if ui.button(tr(lang, "Parallel line")).clicked() {
                        op = Some(Operation::Parallel(self.offset));
                    }
                });
            }
            if ui.button(tr(lang, "Check geometry")).clicked() {
                op = Some(Operation::Check);
            }
            if ruler.points.len() == 3
                && ruler.mode == Mode::Path
                && ui.button(tr(lang, "Arc through three points")).clicked()
            {
                op = Some(Operation::Arc);
            }
            if ui.button(tr(lang, "Smooth")).clicked() {
                op = Some(Operation::Smooth);
            }
            ui.horizontal(|ui| {
                ui.label(tr(lang, "Tolerance (m)"));
                ui.add(egui::DragValue::new(&mut self.tolerance).range(0.001..=100000.0));
                if ui.button(tr(lang, "Simplify")).clicked() {
                    op = Some(Operation::Simplify(self.tolerance));
                }
            });
            let path = ruler.mode == Mode::Path;
            if new || !path {
                ui.horizontal_wrapped(|ui| {
                    ui.label(if path {
                        tr(lang, "Corridor width (m)")
                    } else {
                        tr(lang, "Buffer distance (m)")
                    });
                    let min = if path { 0.01 } else { -100000.0 };
                    ui.add(egui::DragValue::new(&mut self.buffer).range(min..=100000.0));
                    if ui
                        .button(if path {
                            tr(lang, "Corridor")
                        } else {
                            tr(lang, "Buffer")
                        })
                        .clicked()
                    {
                        op = Some(Operation::Buffer(if path {
                            self.buffer / 2.0
                        } else {
                            self.buffer
                        }));
                    }
                });
            }
            if let Some(message) = self.status {
                ui.label(message);
            }
        });
        if let Some(action) = op {
            let mut work = ruler.clone();
            let result = apply(&mut work, action, lang, self.operand.as_ref()).and_then(|_| {
                if !new && !work.parts.is_empty() {
                    return Err(tr(lang, "Result needs multiple rings"));
                }
                *ruler = work;
                Ok(())
            });
            if result.is_ok() && matches!(action, Operation::Remember) {
                self.operand = Some(ruler.clone());
                ruler.clear();
            }
            self.status = match result {
                Err(error) => Some(error),
                Ok(()) if matches!(action, Operation::Check) => Some(tr(lang, "Valid geometry")),
                Ok(()) => None,
            };
            return result.is_ok();
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::super::History;
    use super::*;

    #[test]
    fn rectangle_dimensions_and_history() {
        let tool = Precision {
            bearing: 32.0,
            ..Default::default()
        };
        let mut ruler = Ruler::new(Mode::Polygon);
        let mut history = History::default();
        let mut model = super::super::Model::default();
        ruler.add(58.01, 179.99999);
        history.observe(&ruler, &model);
        ruler.points = tool.build(ruler.points[0]);
        history.observe(&ruler, &model);
        assert!((geodesic::length(&ruler.points[0..2]) - 18.0).abs() < 0.001);
        assert!((geodesic::length(&ruler.points[1..3]) - 60.0).abs() < 0.001);
        history.step(&mut ruler, &mut model, false);
        assert_eq!(ruler.points.len(), 1);
        history.step(&mut ruler, &mut model, true);
        assert_eq!(ruler.points.len(), 4);
    }

    #[test]
    fn courtyard_and_invalid_polygon() -> Result<(), &'static str> {
        let center = (58.0, 56.0);
        let mut outer = Ruler::new(Mode::Polygon);
        outer.points = Precision::default().build(center);
        let mut inner = Ruler::new(Mode::Polygon);
        inner.points = Precision {
            length: 20.0,
            width: 8.0,
            ..Default::default()
        }
        .build(center);
        apply(&mut inner, Operation::Difference, Lang::EN, Some(&outer))?;
        assert_eq!(inner.holes.len(), 1);
        outer.points.swap(1, 2);
        let original = outer.points.clone();
        assert!(apply(&mut outer, Operation::Check, Lang::EN, None).is_err());
        assert_eq!(outer.points, original);
        apply(&mut outer, Operation::Repair, Lang::EN, None)?;
        assert_eq!(outer.parts.len(), 1);
        let mut a = Ruler::new(Mode::Polygon);
        a.points = Precision::default().build(center);
        let mut b = Ruler::new(Mode::Polygon);
        b.points = Precision {
            width: 50.,
            length: 5.,
            ..Default::default()
        }
        .build(center);
        apply(&mut b, Operation::Split, Lang::EN, Some(&a))?;
        assert_eq!(b.parts.len(), 2);
        let mut path = Ruler::new(Mode::Path);
        path.points = a.points[..2].to_vec();
        apply(&mut path, Operation::Parallel(5.), Lang::EN, None)?;
        assert!((geodesic::length(&[a.points[0], path.points[0]]) - 5.).abs() < 0.001);
        Ok(())
    }
}
