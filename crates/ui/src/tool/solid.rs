// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0
//! Параметры проектных объектов, общие с модулем QGIS.
mod works;
use super::{Lang, Mode, Ruler, egui, tr};
use scene::features::{Geometry, Kind, Shape};
use scene::kml::Place;
use std::f64::consts::PI;

pub(super) const KINDS: [&str; 18] = [
    "", "flat", "gabled", "hipped", "skillion", "mansard", "pyramid", "cone", "sphere", "slope",
    "wall", "pipe", "mast", "bridge", "dam", "pit", "placer", "channel",
];

pub(crate) fn metadata(p: &Place) -> &str {
    p.data
        .iter()
        .flatten()
        .find(|(k, _)| k == "px_model")
        .map_or("", |(_, v)| v)
}

pub(crate) fn grade(text: &str) -> Option<(f64, f64)> {
    let m = Model::decode(text, 0.)?;
    match KINDS[m.index] {
        "slope" => Some((m.rise, m.az)),
        "flat" => Some((0., 0.)),
        _ => None,
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct Model {
    pub(super) index: usize,
    pub(super) height: f64,
    pub(super) rise: f64,
    pub(super) az: f64,
    pub(super) floors: usize,
    pub(super) section: works::Section,
}
impl Default for Model {
    fn default() -> Self {
        Self {
            index: 0,
            height: 9.,
            rise: 3.,
            az: 90.,
            floors: 3,
            section: Default::default(),
        }
    }
}
impl Model {
    fn decode(text: &str, height: f64) -> Option<Self> {
        let mut it = text.split('|');
        let name = it.next()?;
        let index = KINDS.iter().position(|k| *k == name)?;
        if index >= 13 {
            return works::Section::decode(index, height, it);
        }
        let rise = it.next()?.parse().ok()?;
        let az = it.next()?.parse().ok()?;
        let floors = it.next()?.parse().ok()?;
        (it.next().is_none()
            && (0.01..=10000.).contains(&rise)
            && (0.0..=360.).contains(&az)
            && (1..=300).contains(&floors))
        .then_some(Self {
            index,
            height,
            rise,
            az,
            floors,
            ..Default::default()
        })
    }
    pub(super) fn read(p: &Place) -> Self {
        Self::decode(metadata(p), p.height).unwrap_or_default()
    }
    fn allowed(i: usize, k: Kind, cut: bool) -> bool {
        i == 0
            || match k {
                Kind::Point => i == 12,
                Kind::Line => matches!(i, 10 | 11) || (!cut && matches!(i, 13 | 14 | 16 | 17)),
                Kind::Polygon => matches!(i, 1 | 9) || (!cut && (i < 10 || i == 15)),
            }
    }
    pub(super) fn apply(&self, p: &mut Place) {
        if let Some(data) = &mut p.data {
            data.retain(|(k, _)| k != "px_model");
            if data.is_empty() {
                p.data = None;
            }
        }
        if self.index == 0
            || !Self::allowed(
                self.index,
                p.kind,
                p.holes.as_ref().is_some_and(|h| !h.is_empty()) || p.points.len() > 256,
            )
        {
            return;
        }
        p.height = self.height;
        p.mode = "relativeToGround".into();
        p.extrude = true;
        let s = if self.index >= 13 {
            self.section.encode(self.index)
        } else {
            format!(
                "{}|{}|{}|{}",
                KINDS[self.index], self.rise, self.az, self.floors
            )
        };
        p.data
            .get_or_insert_with(Vec::new)
            .push(("px_model".into(), s));
    }
    pub(super) fn sync_kind(&mut self, r: &Ruler) -> (Kind, bool) {
        let kind = match r.mode {
            Mode::Point => Kind::Point,
            Mode::Path | Mode::Line => Kind::Line,
            _ => Kind::Polygon,
        };
        let cut = !r.holes.is_empty() || r.points.len() > 256;
        if !Self::allowed(self.index, kind, cut) {
            self.index = 0;
        }
        (kind, cut)
    }
    pub(super) fn ui(&mut self, ui: &mut egui::Ui, lang: Lang, r: &Ruler) {
        let names = [
            tr(lang, "No model"),
            tr(lang, "Flat roof / prism"),
            tr(lang, "Gable roof"),
            tr(lang, "Hip roof"),
            tr(lang, "Shed roof"),
            tr(lang, "Mansard roof"),
            tr(lang, "Pyramid"),
            tr(lang, "Cone"),
            tr(lang, "Sphere"),
            tr(lang, "Sloping platform"),
            tr(lang, "Wall"),
            tr(lang, "Pipeline"),
            tr(lang, "Mast"),
            tr(lang, "Bridge / ramp"),
            tr(lang, "Embankment dam"),
            tr(lang, "Open pit"),
            tr(lang, "Gold placer"),
            tr(lang, "Open channel"),
        ];
        let (kind, cut) = self.sync_kind(r);
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr(lang, "3D object"));
            egui::ComboBox::from_id_salt("px-object")
                .selected_text(names[self.index])
                .show_ui(ui, |ui| {
                    for (i, label) in names.into_iter().enumerate() {
                        if Self::allowed(i, kind, cut) {
                            ui.selectable_value(&mut self.index, i, label);
                        }
                    }
                });
        });
        if self.index == 0 && !cut {
            ui.horizontal_wrapped(|ui| {
                for i in [13, 14, 17, 16, 15, 1, 2, 12] {
                    if Self::allowed(i, kind, cut) && ui.button(names[i]).clicked() {
                        self.index = i;
                    }
                }
            });
        }
        if cut && kind == Kind::Polygon {
            ui.weak(tr(lang, "Use a flat roof for cutouts"));
        }
        let i = self.index;
        if i >= 13 {
            self.section_ui(ui, lang, r);
            return;
        }
        if i == 0 {
            return;
        }
        egui::Grid::new("px-model").num_columns(2).show(ui, |ui| {
            if (1..=5).contains(&i) {
                ui.label(tr(lang, "Floors"));
                if ui
                    .add(egui::DragValue::new(&mut self.floors).range(1..=300))
                    .changed()
                {
                    self.height = self.floors as f64 * 3.;
                }
                ui.end_row();
            }
            ui.label(tr(lang, "Object height, m"));
            ui.add(
                egui::DragValue::new(&mut self.height)
                    .speed(0.1)
                    .range(-10000.0..=100000.),
            );
            ui.end_row();
            if matches!(i, 2..=5 | 9 | 11 | 12) {
                ui.label(match i {
                    9 => tr(lang, "Platform grade, %"),
                    11 | 12 => tr(lang, "Section radius, m"),
                    _ => tr(lang, "Roof rise, m"),
                });
                ui.add(
                    egui::DragValue::new(&mut self.rise)
                        .speed(0.05)
                        .range(0.01..=10000.),
                );
                ui.end_row();
            }
            if matches!(i, 2..=5 | 9) {
                ui.label(if i == 9 {
                    tr(lang, "Uphill bearing, °")
                } else {
                    tr(lang, "Ridge bearing, °")
                });
                ui.add(egui::DragValue::new(&mut self.az).range(0.0..=360.));
                ui.end_row();
            }
        });
    }
}

struct Frame {
    lat: f64,
    lon: f64,
    sx: f64,
}
impl Frame {
    fn xy(&self, (lat, lon): (f64, f64)) -> [f64; 2] {
        [
            ((lon - self.lon + 180.).rem_euclid(360.) - 180.) * self.sx,
            (self.lat - lat) * 111320.,
        ]
    }
    fn ll(&self, [x, y]: [f64; 2]) -> (f64, f64) {
        (self.lat - y / 111320., self.lon + x / self.sx)
    }
    fn strips(&self, rows: Vec<Vec<([f64; 2], f64)>>, caps: bool) -> Geometry {
        let n = rows[0].len() as u32;
        let last = (rows.len() as u32 - 1) * n;
        let mut lines = vec![];
        let mut triangles = vec![];
        for i in 0..last + n {
            let j = if (i + 1) % n == 0 { i + 1 - n } else { i + 1 };
            if i < last {
                triangles.extend([i, j, j + n, i, j + n, i + n]);
            }
            if i < n || i >= last {
                lines.extend([i, j]);
            }
        }
        if caps {
            for i in 1..n - 1 {
                triangles.extend([0, i, i + 1, last, last + i, last + i + 1]);
            }
        }
        let (ring, alts) = rows
            .into_iter()
            .flatten()
            .map(|(p, h)| (self.ll(p), h))
            .unzip();
        Geometry {
            ring,
            lines,
            triangles,
            wall: vec![],
            stem: false,
            alts: Some(alts),
        }
    }
}

pub(crate) fn geometry(
    s: &Shape,
    mut g: Geometry,
    terrain: scene::features::HeightsAt<'_>,
) -> Geometry {
    let Some(m) = Model::decode(&s.model, s.height) else {
        return g;
    };
    if !s.extrude
        || g.alts.is_some()
        || m.index == 0
        || !Model::allowed(
            m.index,
            s.kind,
            s.points.len() > 256 || s.holes.as_ref().is_some_and(|h| !h.is_empty()),
        )
    {
        return g;
    }
    let Some(&(lat, lon)) = s.points.first() else {
        return g;
    };
    let frame = Frame {
        lat,
        lon,
        sx: 111320. * lat.to_radians().cos().max(1e-6),
    };
    if m.index >= 13 {
        return m.works_mesh(&s.points, terrain).unwrap_or_else(|_| {
            g.triangles.clear();
            g.wall.clear();
            g
        });
    }
    let xy: Vec<_> = s.points.iter().map(|&p| frame.xy(p)).collect();
    let (lats, lons): (Vec<_>, Vec<_>) = g.ring.iter().copied().unzip();
    let ground = terrain(&lats, &lons);
    if ground.is_empty() || ground.len() != g.ring.len() {
        return g;
    }
    let base = ground[0];
    let z = base + s.height;
    let (sin, cos) = m.az.to_radians().sin_cos();
    let n = xy.len();
    if matches!(m.index, 11 | 12) {
        let mut rows = vec![];
        let mast = m.index == 12;
        for i in 0..if mast { 2 } else { n } {
            let (x, y, dx, dy, h) = if mast {
                (0., 0., 0., -1., base + i as f64 * s.height)
            } else {
                let [a, b] = xy[i.saturating_sub(1)];
                let [c, d] = xy[(i + 1).min(n - 1)];
                let len = (c - a).hypot(d - b);
                if len < 1e-6 {
                    return g;
                }
                (xy[i][0], xy[i][1], (c - a) / len, (d - b) / len, z)
            };
            rows.push(
                (0..16)
                    .map(|j| {
                        let (v, u) = (j as f64 * PI / 8.).sin_cos();
                        if mast {
                            ([u * m.rise, v * m.rise], h)
                        } else {
                            ([x - u * m.rise * dy, y + u * m.rise * dx], h + v * m.rise)
                        }
                    })
                    .collect(),
            );
        }
        return frame.strips(rows, true);
    }
    if matches!(m.index, 6..=8) && n >= 3 {
        let cx = xy.iter().map(|p| p[0]).sum::<f64>() / n as f64;
        let cy = xy.iter().map(|p| p[1]).sum::<f64>() / n as f64;
        let levels = if m.index == 8 { 16 } else { 1 };
        let rows = (0..=levels)
            .map(|i| {
                let a = PI * i as f64 / levels as f64;
                let r = if levels > 1 { a.sin() } else { 1. - i as f64 };
                let h = base + s.height * (1. - a.cos()) / 2.;
                xy.iter()
                    .map(|&[x, y]| ([cx + (x - cx) * r, cy + (y - cy) * r], h))
                    .collect()
            })
            .collect();
        return frame.strips(rows, levels == 1);
    }
    let mut alts: Vec<_> = g
        .ring
        .iter()
        .zip(&ground)
        .map(|(&p, &h)| match m.index {
            10 => h + s.height,
            9 => {
                let [x, y] = frame.xy(p);
                z + m.rise / 100. * (x * sin - y * cos)
            }
            _ => z,
        })
        .collect();
    alts.extend(ground);
    g.ring.extend_from_within(..);
    if matches!(m.index, 2..=5)
        && let Some(tri) = data::buildings::Roof::designed(&xy, KINDS[m.index], m.az, m.rise)
    {
        g.triangles.clear();
        for (p, h) in tri.into_iter().flatten() {
            g.triangles.push(g.ring.len() as u32);
            g.ring.push(frame.ll(p));
            alts.push(z + h);
        }
    }
    g.alts = Some(alts);
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roofs_and_solids() -> Result<(), &'static str> {
        for (i, name) in KINDS.iter().enumerate().take(13).skip(1) {
            let k = match i {
                12 => Kind::Point,
                10 | 11 => Kind::Line,
                _ => Kind::Polygon,
            };
            let mut points = vec![(58., 56.), (58., 56.001), (58.0002, 56.001), (58.0002, 56.)];
            if i == 12 {
                points.truncate(1);
            }
            let mut s = Shape::new(k, points);
            s.extrude = true;
            s.fill = Some([255, 0, 0, 255]);
            s.height = 9.;
            s.model = format!("{name}|3|90|3");
            let g = scene::features::geometry(&s).ok_or("missing geometry")?;
            let mesh = geometry(&s, g, &|lats, _| vec![100.; lats.len()]);
            let alts = mesh.alts.ok_or("missing heights")?;
            assert_eq!(alts.len(), mesh.ring.len());
            assert!(
                mesh.lines
                    .iter()
                    .chain(&mesh.wall)
                    .chain(&mesh.triangles)
                    .all(|&id| (id as usize) < alts.len())
            );
            assert!(alts.iter().all(|z| z.is_finite()));
            if (2..=5).contains(&i) {
                let top = alts.into_iter().fold(f64::NEG_INFINITY, f64::max);
                assert!((top - 112.).abs() < 1e-4, "{name}: {top}");
            }
        }
        Ok(())
    }
}
