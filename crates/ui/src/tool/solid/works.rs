// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0
//! Эскизы по оси или бровке. Все операции с сечениями в местных метрах.
use super::{Frame, Geometry, KINDS, Lang, Model, Ruler, egui, tr};
use geo::{Area, Contains, Polygon, Validation};
type Pt = [f64; 2];
type Row = Vec<(Pt, f64)>;
type Result<T> = std::result::Result<T, &'static str>;
const BRIDGE: usize = 13;
const DAM: usize = 14;
const PIT: usize = 15;
const PLACER: usize = 16;
const BAD: &str = "Check the outline, bends and dimensions.";
const NARROW: &str = "The benches do not fit. Reduce the depth or berm width.";
const SIZE: &str = "Use a local site within 20 km of the first vertex.";

// Уклоны в долях горизонтального заложения на метр высоты.
#[derive(Clone, PartialEq)]
pub(in crate::tool) struct Section {
    width: f64,
    end: f64,
    slab: f64,
    spacing: f64,
    left: f64,
    right: f64,
    hydro: Hydro,
    benches: usize,
    berm: f64,
    cover: f64,
    grade: f64,
    raised: bool,
}
impl Default for Section {
    fn default() -> Self {
        Self {
            hydro: Hydro::default(),
            width: 12.,
            end: 9.,
            slab: 1.,
            spacing: 30.,
            left: 1.,
            right: 1.,
            benches: 3,
            berm: 3.,
            cover: 0.,
            grade: 0.,
            raised: true,
        }
    }
}
impl Section {
    pub(super) fn encode(&self, i: usize) -> String {
        let h = &self.hydro;
        format!(
            "{}|v1|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            KINDS[i],
            self.width,
            self.end,
            self.slab,
            self.spacing,
            self.left,
            self.right,
            self.benches,
            self.berm,
            self.cover,
            self.grade,
            u8::from(self.raised),
            h.slope,
            h.roughness,
            h.depth,
            h.flow,
            u8::from(h.inverse),
            h.crest,
            h.head,
            h.coefficient
        )
    }
    pub(super) fn decode<'a>(
        index: usize,
        height: f64,
        mut it: impl Iterator<Item = &'a str>,
    ) -> Option<Model> {
        if it.next()? != "v1" {
            return None;
        }
        let mut number = |lo: f64, hi: f64| {
            it.next()?
                .parse::<f64>()
                .ok()
                .filter(|v| (lo..=hi).contains(v))
        };
        let width = number(0.1, 5000.)?;
        let end = number(0., 5000.)?;
        let slab = number(0.01, 100.)?;
        let spacing = number(0., 5000.)?;
        let left = number(0., 20.)?;
        let right = number(0., 20.)?;
        let n = number(1., 100.)?;
        let berm = number(0., 1000.)?;
        let cover = number(0., 5000.)?;
        let grade = number(0., 100000.)?;
        let flag = |x: f64| match x {
            0. => Some(false),
            1. => Some(true),
            _ => None,
        };
        let raised = flag(number(0., 1.)?)?;
        let hydro = Hydro {
            slope: number(0., 1000.)?,
            roughness: number(0., 1.)?,
            depth: number(0., 5000.)?,
            flow: number(0., 1e9)?,
            inverse: flag(number(0., 1.)?)?,
            crest: number(0., 20000.)?,
            head: number(0., 5000.)?,
            coefficient: number(0., 100.)?,
        };
        if it.next().is_some() || n.fract() != 0. || !(0.0..=5000.).contains(&height) {
            return None;
        }
        Some(Model {
            index,
            height,
            section: Self {
                hydro,
                width,
                end,
                slab,
                spacing,
                left,
                right,
                benches: n as usize,
                berm,
                cover,
                grade,
                raised,
            },
            ..Model::default()
        })
    }
}

fn sub(a: Pt, b: Pt) -> Pt {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: Pt, b: Pt) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn offset(p: Pt, v: Pt, d: f64) -> Pt {
    [p[0] + d * v[0], p[1] + d * v[1]]
}
fn norm(v: Pt) -> f64 {
    v[0].hypot(v[1])
}
fn polygon(p: &[Pt]) -> Polygon {
    Polygon::new(p.to_vec().into(), vec![])
}

struct Plan {
    frame: Frame,
    points: Vec<Pt>,
    normals: Vec<Pt>,
    stations: Vec<f64>,
    length: f64,
}
impl Plan {
    fn new(ll: &[(f64, f64)], closed: bool) -> Result<Self> {
        let &(lat, lon) = ll.first().ok_or(BAD)?;
        let n = ll.len();
        if n < if closed { 3 } else { 2 } || n > 256 {
            return Err(BAD);
        }
        if lat.abs() > 89. || !lon.is_finite() {
            return Err(SIZE);
        }
        let frame = Frame {
            lat,
            lon,
            sx: 111320. * lat.to_radians().cos(),
        };
        let points: Vec<_> = ll.iter().map(|&p| frame.xy(p)).collect();
        if points
            .iter()
            .any(|&p| !norm(p).is_finite() || norm(p) > 20000.)
        {
            return Err(SIZE);
        }
        let mut stations = vec![0.];
        let mut length = 0.;
        let mut sides = vec![];
        for i in 0..if closed { n } else { n - 1 } {
            let v = sub(points[(i + 1) % n], points[i]);
            let d = norm(v);
            if d < 0.01 {
                return Err(BAD);
            }
            length += d;
            stations.push(length);
            sides.push([-v[1] / d, v[0] / d]);
        }
        let mut normals = vec![];
        for i in 0..n {
            let a = sides[if i == 0 && !closed {
                0
            } else {
                (i + n - 1) % n
            }];
            let b = sides[i.min(sides.len() - 1)];
            let den = 1. + dot(a, b);
            if den < 0.08 {
                return Err(BAD);
            }
            normals.push([(a[0] + b[0]) / den, (a[1] + b[1]) / den]);
        }
        Ok(Self {
            frame,
            points,
            normals,
            stations,
            length,
        })
    }
    fn parallel(&self, d: f64) -> Vec<Pt> {
        self.points
            .iter()
            .zip(&self.normals)
            .map(|(&p, &v)| offset(p, v, d))
            .collect()
    }
    fn forward(&self, p: &[Pt], closed: bool) -> bool {
        let n = p.len();
        (0..if closed { n } else { n - 1 }).all(|i| {
            let j = (i + 1) % n;
            dot(sub(p[j], p[i]), sub(self.points[j], self.points[i])) > 0.
        })
    }
    fn check(&self, m: &Model) -> Result<()> {
        let s = &m.section;
        if m.index == PIT {
            let outer = polygon(&self.points);
            if !outer.is_valid() || m.height <= 0. {
                return Err(BAD);
            }
            let bottom = self.parallel(outer.signed_area().signum() * s.inset(m.height));
            let poly = polygon(&bottom);
            if !self.forward(&bottom, true) || !poly.is_valid() || !outer.contains(&poly) {
                return Err(NARROW);
            }
        } else {
            if m.index == BRIDGE && s.spacing > 0. && self.length / s.spacing > 501. {
                return Err("Increase pier spacing or set it to zero.");
            }
            if m.index != BRIDGE && (m.height <= 0. || m.index == PLACER && s.end <= 0.) {
                return Err(BAD);
            }
            let extra = if matches!(m.index, DAM | CHANNEL) {
                m.height
            } else {
                0.
            };
            let mut a = self.parallel(-s.width / 2. - s.left * extra);
            let mut b = self.parallel(s.width / 2. + s.right * extra);
            if !self.forward(&a, false) || !self.forward(&b, false) {
                return Err(BAD);
            }
            b.reverse();
            a.extend(b);
            if !polygon(&a).is_valid() {
                return Err(BAD);
            }
        }
        Ok(())
    }
}
impl Section {
    fn inset(&self, depth: f64) -> f64 {
        depth * self.left + self.berm * (self.benches - 1) as f64
    }
}

fn edge_lines(mesh: &mut Geometry, n: usize) {
    for i in n..mesh.ring.len() {
        mesh.lines.extend([(i - n) as u32, i as u32]);
    }
}

fn add_mesh(g: &mut Geometry, h: Geometry) {
    let k = g.ring.len() as u32;
    g.ring.extend(h.ring);
    g.alts
        .get_or_insert_with(Vec::new)
        .extend(h.alts.unwrap_or_default());
    g.lines.extend(h.lines.into_iter().map(|i| i + k));
    g.triangles.extend(h.triangles.into_iter().map(|i| i + k));
}

impl Model {
    fn pit(&self, p: &Plan, ground: &[f64]) -> Result<Geometry> {
        let s = &self.section;
        let top = if s.raised {
            ground.iter().copied().fold(f64::NEG_INFINITY, f64::max) + self.height + 1.
        } else {
            ground[0]
        };
        let sign = polygon(&p.points).signed_area().signum();
        let mut rows: Vec<Row> = vec![];
        let mut ring = |d: f64, z: f64| -> Result<()> {
            let pts = p.parallel(sign * d);
            if !p.forward(&pts, true) || !polygon(&pts).is_valid() {
                return Err(NARROW);
            }
            rows.push(pts.into_iter().map(|a| (a, top - z)).collect());
            Ok(())
        };
        ring(0., 0.)?;
        for i in 1..=s.benches {
            let z = self.height * i as f64 / s.benches as f64;
            let d = z * s.left + (i - 1) as f64 * s.berm;
            ring(d, z)?;
            if i < s.benches && s.berm > 0. {
                ring(d + s.berm, z)?
            }
        }
        let n = p.points.len();
        let mut g = p.frame.strips(rows, false);
        let start = g.ring.len() - n;
        let floor: Vec<_> = p
            .parallel(sign * s.inset(self.height))
            .into_iter()
            .map(|[a, b]| (a, b))
            .collect();
        let tri = scene::features::triangulate(&floor);
        if tri.len() != 3 * (n - 2) {
            return Err(NARROW);
        }
        g.triangles
            .extend(tri.into_iter().map(|i| i + start as u32));
        for k in (n..start).step_by(n) {
            for i in 0..n {
                g.lines.extend([(k + i) as u32, (k + (i + 1) % n) as u32]);
            }
        }
        Ok(g)
    }

    pub(super) fn works_mesh(
        &self,
        ll: &[(f64, f64)],
        terrain: scene::features::HeightsAt<'_>,
    ) -> Result<Geometry> {
        let p = Plan::new(ll, self.index == PIT)?;
        p.check(self)?;
        let (ys, xs): (Vec<_>, Vec<_>) = ll.iter().copied().unzip();
        let ground = terrain(&ys, &xs);
        if ground.len() != ll.len() || ground.iter().any(|v| !v.is_finite()) {
            return Err(BAD);
        }
        if self.index == PIT {
            return self.pit(&p, &ground);
        }
        let s = &self.section;
        let peak = ground.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut rows: Vec<Row> = vec![];
        let mut piers = vec![];
        let w = s.width / 2.;
        let lift = if s.raised {
            self.height.max(s.end) + s.cover + 1.
        } else {
            0.
        };
        let deck =
            |t: f64| (ground[0] + self.height) * (1. - t) + (ground[ll.len() - 1] + s.end) * t;
        for (i, &at) in p.points.iter().enumerate() {
            let a = p.normals[i];
            let t = p.stations[i] / p.length;
            let h = ground[i];
            let row = match self.index {
                BRIDGE => {
                    let z = deck(t);
                    vec![(-w, z), (w, z), (w, z - s.slab), (-w, z - s.slab)]
                }
                DAM => {
                    let z = peak + self.height;
                    vec![
                        (-w, z),
                        (w, z),
                        (w + s.right * (z - h), h),
                        (-w - s.left * (z - h), h),
                    ]
                }
                PLACER => {
                    let z = h + lift - s.cover;
                    let d = self.height * (1. - t) + s.end * t;
                    vec![(-w, z), (w, z), (w, z - d), (-w, z - d)]
                }
                CHANNEL => {
                    let z = ground[0] - self.height - p.stations[i] * s.hydro.slope / 1000.
                        + if s.raised {
                            self.height + 1. + p.length * s.hydro.slope / 1000.
                        } else {
                            0.
                        };
                    vec![
                        (-w - s.left * self.height, z + self.height),
                        (-w, z),
                        (w, z),
                        (w + s.right * self.height, z + self.height),
                    ]
                }
                _ => return Err(BAD),
            };
            rows.push(
                row.into_iter()
                    .map(|(x, z)| (offset(at, a, x), z))
                    .collect(),
            );
        }
        if self.index == BRIDGE && s.spacing > 0. {
            let count = (p.length / s.spacing).ceil() as usize;
            for i in 1..count {
                let t = i as f64 / count as f64;
                let d = t * p.length;
                let j = p
                    .stations
                    .partition_point(|&v| v < d)
                    .clamp(1, ll.len() - 1);
                let v = sub(p.points[j], p.points[j - 1]);
                let c = offset(p.points[j - 1], v, (d - p.stations[j - 1]) / norm(v));
                piers.push((c, deck(t) - s.slab));
            }
        }
        if matches!(self.index, DAM | CHANNEL) {
            let mut a: Vec<_> = rows
                .iter()
                .map(|r| r[if self.index == DAM { 3 } else { 0 }].0)
                .collect();
            let mut b: Vec<_> = rows
                .iter()
                .map(|r| r[if self.index == DAM { 2 } else { 3 }].0)
                .collect();
            if !p.forward(&a, false) || !p.forward(&b, false) {
                return Err(BAD);
            }
            b.reverse();
            a.extend(b);
            if !polygon(&a).is_valid() {
                return Err(BAD);
            }
        }
        let mut g = p.frame.strips(rows, self.index != CHANNEL);
        if self.index == CHANNEL {
            // Открытая поверхность без крышки между бровками.
            g.triangles = g
                .triangles
                .as_chunks::<6>().0.iter()
                .enumerate()
                .filter(|(i, _)| i % 4 != 3)
                .flat_map(|(_, v)| v.iter().copied())
                .collect();
        }
        edge_lines(&mut g, 4);
        if !piers.is_empty() {
            let (ys, xs): (Vec<_>, Vec<_>) = piers.iter().map(|(c, _)| p.frame.ll(*c)).unzip();
            let feet = terrain(&ys, &xs);
            if feet.len() != piers.len() {
                return Err(BAD);
            }
            for ((c, z), bottom) in piers.into_iter().zip(feet) {
                if !bottom.is_finite() || z <= bottom {
                    continue;
                }
                let radius = (s.width / 12.).min(s.spacing / 5.);
                let rings = [bottom, z]
                    .into_iter()
                    .map(|h| {
                        (0..12)
                            .map(|k| {
                                let a = k as f64 * std::f64::consts::TAU / 12.;
                                (offset(c, [a.cos(), a.sin()], radius), h)
                            })
                            .collect()
                    })
                    .collect();
                add_mesh(&mut g, p.frame.strips(rings, true));
            }
        }
        Ok(g)
    }

    pub(in crate::tool) fn section_ok(&self, r: &Ruler) -> bool {
        self.index < BRIDGE || self.layout(r).is_ok()
    }
    fn layout(&self, r: &Ruler) -> Result<Plan> {
        let f = r.figure(false).ok_or(BAD)?;
        if !Model::allowed(self.index, f.kind, !r.holes.is_empty()) {
            return Err(BAD);
        }
        let p = Plan::new(&f.points, self.index == PIT)?;
        p.check(self)?;
        Ok(p)
    }
}

const CHANNEL: usize = 17;
#[derive(Clone, PartialEq, Default)]
struct Hydro {
    slope: f64,
    roughness: f64,
    depth: f64,
    flow: f64,
    inverse: bool,
    crest: f64,
    head: f64,
    coefficient: f64,
}
struct Flow {
    depth: f64,
    area: f64,
    velocity: f64,
    q: f64,
    froude: f64,
}
impl Section {
    fn uniform(&self, d: f64) -> Option<Flow> {
        let h = &self.hydro;
        if !(d > 0.
            && self.width > 0.
            && self.left >= 0.
            && self.right >= 0.
            && h.roughness > 0.
            && h.slope > 0.)
        {
            return None;
        }
        let area = d * (self.width + d * (self.left + self.right) / 2.);
        let perimeter = self.width + d * (self.left.hypot(1.) + self.right.hypot(1.));
        let velocity = (area / perimeter).powf(2. / 3.) * (h.slope / 1000.).sqrt() / h.roughness;
        let top = self.width + d * (self.left + self.right);
        let q = velocity * area;
        let froude = velocity / (9.80665 * area / top).sqrt();
        (q.is_finite() && froude.is_finite()).then_some(Flow {
            depth: d,
            area,
            velocity,
            q,
            froude,
        })
    }
    fn solve(&self, bank: f64) -> Option<Flow> {
        let h = &self.hydro;
        if !h.inverse {
            return if h.depth <= bank {
                self.uniform(h.depth)
            } else {
                None
            };
        }
        if !h.flow.is_finite() || h.flow <= 0. || self.uniform(bank)?.q < h.flow {
            return None;
        }
        let (mut lo, mut hi) = (0., bank);
        for _ in 0..64 {
            let mid = (lo + hi) / 2.;
            if self.uniform(mid)?.q < h.flow {
                lo = mid
            } else {
                hi = mid
            }
        }
        self.uniform(hi)
    }
}
impl Hydro {
    fn spill(&self, length: f64) -> Option<f64> {
        let q = self.coefficient * self.crest * self.head.powf(1.5);
        (self.coefficient > 0.
            && self.crest > 0.
            && self.crest <= length
            && self.head >= 0.
            && q.is_finite())
        .then_some(q)
    }
}

fn field(
    ui: &mut egui::Ui,
    lang: Lang,
    label: &'static str,
    value: &mut f64,
    lo: f64,
    hi: f64,
    step: f64,
) {
    ui.label(tr(lang, label));
    ui.add(egui::DragValue::new(value).speed(step).range(lo..=hi));
    ui.end_row();
}
fn result(ui: &mut egui::Ui, lang: Lang, key: &'static str, value: f64) {
    ui.horizontal(|ui| {
        ui.label(tr(lang, key));
        ui.strong(format!("{value:.3}"));
    });
}

impl Model {
    pub(super) fn section_ui(&mut self, ui: &mut egui::Ui, lang: Lang, r: &Ruler) {
        let i = self.index;
        let s = &mut self.section;
        self.height = self
            .height
            .clamp(if i == BRIDGE { 0. } else { 0.01 }, 5000.);
        ui.weak(tr(lang,match i{
   BRIDGE=>"Draw the axis from start to end. Heights are relative to the terrain at each end.",
   DAM=>"Draw the crest. Height is measured above the highest axis vertex.",
   PIT=>"Draw the upper rim. The first vertex sets its elevation.",
   PLACER=>"Draw the pay streak axis. Thickness varies linearly along it.",
   _=>"Draw downstream. The bed descends from the first bank elevation.",
  }));
        egui::Grid::new("works-dimensions")
            .num_columns(2)
            .show(ui, |ui| {
                if i != PIT {
                    field(
                        ui,
                        lang,
                        match i {
                            DAM => "Crest width, m",
                            CHANNEL => "Bed width, m",
                            BRIDGE => "Deck width, m",
                            _ => "Pay width, m",
                        },
                        &mut s.width,
                        0.1,
                        5000.,
                        0.1,
                    )
                }
                field(
                    ui,
                    lang,
                    match i {
                        BRIDGE => "Start height, m",
                        DAM => "Crest rise, m",
                        PIT => "Pit depth, m",
                        PLACER => "Start thickness, m",
                        _ => "Bank height, m",
                    },
                    &mut self.height,
                    if i == BRIDGE { 0. } else { 0.01 },
                    5000.,
                    0.1,
                );
                if matches!(i, BRIDGE | PLACER) {
                    field(
                        ui,
                        lang,
                        if i == BRIDGE {
                            "End height, m"
                        } else {
                            "End thickness, m"
                        },
                        &mut s.end,
                        0.,
                        5000.,
                        0.1,
                    );
                }
                if i == BRIDGE {
                    field(ui, lang, "Deck thickness, m", &mut s.slab, 0.01, 100., 0.05);
                    field(
                        ui,
                        lang,
                        "Max span, m (0 disables piers)",
                        &mut s.spacing,
                        0.,
                        5000.,
                        1.,
                    );
                }
                if matches!(i, DAM | CHANNEL | PIT) {
                    field(
                        ui,
                        lang,
                        if i == PIT { "Batter H/V" } else { "Left H/V" },
                        &mut s.left,
                        0.,
                        20.,
                        0.05,
                    );
                    if i != PIT {
                        field(ui, lang, "Right H/V", &mut s.right, 0., 20., 0.05)
                    }
                }
                if i == PIT {
                    ui.label(tr(lang, "Bench count"));
                    ui.add(egui::DragValue::new(&mut s.benches).range(1..=100));
                    ui.end_row();
                    field(ui, lang, "Berm width, m", &mut s.berm, 0., 1000., 0.1);
                }
                if i == PLACER {
                    field(ui, lang, "Overburden, m", &mut s.cover, 0., 5000., 0.1);
                    field(
                        ui,
                        lang,
                        "Gold grade, g/m³",
                        &mut s.grade,
                        0.,
                        100000.,
                        0.01,
                    );
                }
                if i == CHANNEL {
                    field(
                        ui,
                        lang,
                        "Bed slope, ‰",
                        &mut s.hydro.slope,
                        0.,
                        1000.,
                        0.01,
                    )
                }
            });
        if matches!(i, PIT | PLACER | CHANNEL) {
            ui.checkbox(&mut s.raised, tr(lang, "Lift model for viewing"));
            ui.weak(tr(lang, "Display only. Terrain stays unchanged."));
        }
        let layout = self.layout(r);
        let length = layout.as_ref().map_or(0., |p| p.length);
        if let Err(msg) = layout.as_ref() {
            ui.colored_label(ui.visuals().warn_fg_color, tr(lang, msg));
        } else if i != PIT {
            result(ui, lang, "Axis length, m", length)
        }
        let s = &mut self.section;
        if i == PIT {
            result(ui, lang, "Bench height, m", self.height / s.benches as f64);
            result(ui, lang, "Inset to floor, m", s.inset(self.height));
            if let Ok(p) = &layout {
                result(
                    ui,
                    lang,
                    "Floor area, m²",
                    polygon(&p.parallel(
                        polygon(&p.points).signed_area().signum() * s.inset(self.height),
                    ))
                    .unsigned_area(),
                );
            }
        }
        if i == BRIDGE && s.spacing > 0. && length > 0. {
            let spans = (length / s.spacing).ceil();
            result(ui, lang, "Equal span, m", length / spans);
        }
        if i == PLACER && length > 0. {
            let volume = length * s.width * (self.height + s.end) / 2.;
            result(ui, lang, "Pay volume, m³", volume);
            if s.grade > 0. {
                result(ui, lang, "Contained gold, kg", volume * s.grade / 1000.)
            }
            ui.weak(tr(
                lang,
                "Axis estimate at uniform grade. No recovery or reserve classification.",
            ));
        }
        self.diagram(ui);
    }
    pub(in crate::tool) fn water(&self) -> bool {
        matches!(self.index, DAM | CHANNEL)
    }
    pub(in crate::tool) fn water_ui(&mut self, ui: &mut egui::Ui, lang: Lang, r: &Ruler) {
        let i = self.index;
        if self.water() {
            let length = match self.layout(r) {
                Ok(plan) => plan.length,
                Err(msg) => {
                    ui.colored_label(ui.visuals().warn_fg_color, tr(lang, msg));
                    if i == DAM { return; }
                    0.
                }
            };
            let s = &mut self.section;
            ui.strong(tr(
                lang,
                if i == DAM {
                    "Free overflow"
                } else {
                    "Uniform flow · Manning"
                },
            ));
            let h = &mut s.hydro;
            if i == CHANNEL {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut h.inverse, false, tr(lang, "Find flow"));
                    ui.selectable_value(&mut h.inverse, true, tr(lang, "Find depth"));
                });
            }
            egui::Grid::new("water-values")
                .num_columns(2)
                .show(ui, |ui| {
                    if i == CHANNEL {
                        field(ui, lang, "Manning n", &mut h.roughness, 0., 1., 0.001);
                        if h.inverse {
                            field(ui, lang, "Target flow, m³/s", &mut h.flow, 0., 1e9, 0.1)
                        } else {
                            field(ui, lang, "Water depth, m", &mut h.depth, 0., 5000., 0.01)
                        }
                    } else {
                        field(
                            ui,
                            lang,
                            "Effective length, m",
                            &mut h.crest,
                            0.,
                            20000.,
                            0.1,
                        );
                        field(ui, lang, "Energy head, m", &mut h.head, 0., 5000., 0.01);
                        field(
                            ui,
                            lang,
                            "Coefficient C, m½/s",
                            &mut h.coefficient,
                            0.,
                            100.,
                            0.01,
                        );
                    }
                });
            if i == CHANNEL {
                if let Some(f) = s.solve(self.height) {
                    result(ui, lang, "Flow, m³/s", f.q);
                    result(ui, lang, "Normal depth, m", f.depth);
                    result(ui, lang, "Area, m²", f.area);
                    result(ui, lang, "Mean velocity, m/s", f.velocity);
                    result(ui, lang, "Froude number", f.froude);
                    result(ui, lang, "Freeboard, m", self.height - f.depth);
                } else if let Some(f) = s.uniform(self.height) {
                    result(ui, lang, "Bankfull flow, m³/s", f.q);
                    ui.weak(tr(lang, "Enter a positive value within the banks."));
                } else {
                    ui.weak(tr(lang, "Set a positive slope and roughness."));
                }
            } else if let Some(q) = s.hydro.spill(length) {
                result(ui, lang, "Flow, m³/s", q);
            } else {
                ui.weak(tr(
                    lang,
                    "Enter SI coefficient and effective length within the axis.",
                ));
            }
            ui.weak(tr(
                lang,
                "Preliminary only. No backwater, submergence or flood routing.",
            ));
        }
        self.diagram(ui);
    }

    fn diagram(&self, ui: &mut egui::Ui) {
        let s = &self.section;
        let d = self.height;
        let w = s.width / 2.;
        let mut water = None;
        let path = match self.index {
            BRIDGE => vec![
                (0., d),
                (s.width, s.end),
                (s.width, s.end - s.slab),
                (0., d - s.slab),
                (0., d),
            ],
            DAM => vec![
                (-w - s.left * d, 0.),
                (-w, d),
                (w, d),
                (w + s.right * d, 0.),
            ],
            PIT => {
                let mut pts = vec![(0., 0.)];
                for k in 1..=s.benches {
                    let z = d * k as f64 / s.benches as f64;
                    let x = z * s.left + s.berm * (k - 1) as f64;
                    pts.push((x, -z));
                    if k < s.benches {
                        pts.push((x + s.berm, -z))
                    }
                }
                pts
            }
            PLACER => vec![
                (0., 0.),
                (s.width, 0.),
                (s.width, -s.end),
                (0., -d),
                (0., 0.),
            ],
            _ => {
                if let Some(f) = s.solve(d) {
                    water = Some([
                        (-w - s.left * f.depth, f.depth),
                        (w + s.right * f.depth, f.depth),
                    ])
                }
                vec![
                    (-w - s.left * d, d),
                    (-w, 0.),
                    (w, 0.),
                    (w + s.right * d, d),
                ]
            }
        };
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().clamp(100., 300.), 80.),
            egui::Sense::hover(),
        );
        let paint = ui.painter();
        paint.rect_filled(rect, 4., egui::Color32::from_rgb(24, 38, 53));
        let r = rect.shrink(9.);
        let grid = egui::Stroke::new(1., egui::Color32::from_rgb(39, 57, 74));
        for j in 1..8 {
            let x = rect.left() + rect.width() * j as f32 / 8.;
            paint.line_segment([egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())], grid);
        }
        for j in 1..4 {
            let y = rect.top() + rect.height() * j as f32 / 4.;
            paint.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], grid);
        }
        let (mut x0, mut x1, mut y0, mut y1) = (0_f64, 0_f64, 0_f64, 0_f64);
        for &(x, y) in &path {
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        let at = |(x, y): (f64, f64)| {
            egui::pos2(
                r.left() + r.width() * ((x - x0) / (x1 - x0).max(0.001)) as f32,
                r.bottom() - r.height() * ((y - y0) / (y1 - y0).max(0.001)) as f32,
            )
        };
        if let Some([a, b]) = water {
            let blue = egui::Color32::from_rgb(77, 205, 245);
            paint.add(egui::Shape::convex_polygon(
                vec![at(a), at(b), at((w, 0.)), at((-w, 0.))],
                blue.gamma_multiply(0.4),
                egui::Stroke::NONE,
            ));
            paint.line_segment([at(a), at(b)], (2., blue));
        }
        paint.add(egui::Shape::line(
            path.into_iter().map(at).collect(),
            (2., egui::Color32::from_rgb(249, 194, 103)),
        ));
    }
}
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    use scene::{
        features::Kind,
        kml::{Folder, Item, Place, read_kml, write_kml},
    };
    fn model(index: usize) -> Model {
        Model {
            index,
            height: 10.,
            ..Default::default()
        }
    }
    #[test]
    fn flow_and_inverse() {
        let mut s = Section {
            width: 4.,
            left: 0.,
            right: 0.,
            ..Default::default()
        };
        s.hydro = Hydro {
            roughness: 0.025,
            slope: 2.5,
            depth: 2.,
            ..Default::default()
        };
        let f = s.solve(3.).unwrap();
        // A=8, P=8, R=1, sqrt(0.0025)=0.05.
        assert_eq!((f.area, f.q, f.velocity), (8., 16., 2.));
        s.hydro.inverse = true;
        s.hydro.flow = 16.;
        assert!((s.solve(3.).unwrap().depth - 2.).abs() < 1e-10);
        assert!(s.solve(1.).is_none());
        s.left = 1.;
        s.right = 2.;
        let f = s.uniform(2.).unwrap();
        assert_eq!(f.area, 14.);
        s.hydro.flow = f.q;
        assert!((s.solve(3.).unwrap().depth - 2.).abs() < 1e-10);
        s.hydro.slope = 0.;
        assert!(s.solve(3.).is_none());
        s.hydro.roughness = 0.;
        assert!(s.uniform(2.).is_none());
    }
    #[test]
    fn spillway() {
        let mut h = Hydro {
            crest: 10.,
            head: 4.,
            coefficient: 1.6,
            ..Default::default()
        };
        assert_eq!(h.spill(12.), Some(128.));
        assert!(h.spill(9.).is_none());
        h.head = 0.;
        assert_eq!(h.spill(10.), Some(0.));
        h.head = -1.;
        assert!(h.spill(10.).is_none());
    }
    fn ll(x: f64, y: f64) -> (f64, f64) {
        (
            -y / 111320.,
            (359.9996 + x / 111320.).rem_euclid(360.) - 180.,
        )
    }
    fn flat(ys: &[f64], _: &[f64]) -> Vec<f64> {
        vec![100.; ys.len()]
    }
    #[test]
    fn pit_offsets_and_floor() {
        let mut p = vec![ll(0., 0.), ll(100., 0.), ll(100., 80.), ll(0., 80.)];
        let mut m = model(PIT);
        m.section.benches = 2;
        m.section.berm = 5.;
        m.section.raised = false;
        for _ in 0..2 {
            let g = m.works_mesh(&p, &flat).unwrap();
            let z = g.alts.unwrap();
            assert_eq!([z[0], z[4], z[8], z[12]], [100., 95., 95., 90.]);
            let floor = Plan::new(&g.ring[12..], true).unwrap();
            assert!((polygon(&floor.points).unsigned_area() - 3500.).abs() < 0.01);
            p.reverse();
        }
        m.height = 50.;
        assert!(m.works_mesh(&p, &flat).is_err());
    }
    #[test]
    fn profiles() {
        let p = [ll(0., 0.), ll(100., 0.)];
        let mut m = model(BRIDGE);
        m.section.end = 15.;
        let g = m.works_mesh(&p, &flat).unwrap();
        assert_eq!(g.ring.len(), 8 + 3 * 24);
        let z = g.alts.unwrap();
        assert_eq!((z[0], z[4], z[8]), (110., 115., 100.));
        let mut dam = model(DAM);
        dam.section.left = 2.;
        let g = dam.works_mesh(&p, &flat).unwrap();
        assert_eq!(g.alts.unwrap()[..4], [110., 110., 100., 100.]);
        assert!(((g.ring[3].0 - g.ring[2].0).abs() * 111320. - 42.).abs() < 1e-5);
        let mut m = model(PLACER);
        m.section.cover = 4.;
        m.section.end = 2.;
        m.section.raised = false;
        let z = m.works_mesh(&p, &flat).unwrap().alts.unwrap();
        assert_eq!((z[0], z[2], z[6]), (96., 86., 94.));
        let mut c = model(CHANNEL);
        c.section.hydro.slope = 5.;
        c.section.raised = false;
        let g = c.works_mesh(&p, &flat).unwrap();
        assert_eq!(g.triangles.len(), 18);
        let z = g.alts.unwrap();
        assert!((z[1] - z[5] - 0.5).abs() < 1e-7);
        assert!(m.works_mesh(&[p[0], p[0]], &flat).is_err());
    }
    #[test]
    fn inspector_pages_preserve_the_draft() {
        use crate::tool::{Page, Tool};
        let scene = read_kml(include_bytes!("../../app/works-180.kml"), "test").unwrap();
        assert_eq!(scene.children.len(), 6);
        for item in scene.children {
            let Item::Place(p) = item else {panic!("place")};
            let m = Model::read(&p);
            assert!(m.index >= BRIDGE && p.alts.is_none());
            let mut tool = Tool::edit(vec![0], &p);
            assert!(m.section_ok(&tool.ruler), "{}", p.name);
            let ctx = egui::Context::default();
            for page in [Page::Model,Page::Water,Page::Nodes,Page::Style,Page::Model] {
                tool.page = page;
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    ui.set_max_width(300.);
                    ui.set_max_height(420.);
                    assert!(tool.edit_body(ui,Lang::RU,&[]).is_none());
                });
                out.textures_delta.clear();
                let want = if page == Page::Water && !matches!(m.index,DAM|CHANNEL) {Page::Model} else {page};
                assert_eq!(tool.page,want);
                assert!(Model::read(&tool.preview().unwrap()) == m, "{} {page:?}",p.name);
            }
        }
    }

    #[test]
    fn kml_round_trip_on_globe() {
        for i in BRIDGE..=CHANNEL {
            let mut m = model(i);
            m.section.hydro = Hydro {
                roughness: 0.031,
                slope: 2.,
                depth: 1.4,
                flow: 15.,
                inverse: true,
                crest: 14.,
                head: 1.,
                coefficient: 1.6,
            };
            let mut p = if i == PIT {
                Place::new(
                    "pit",
                    Kind::Polygon,
                    vec![ll(0., 0.), ll(100., 0.), ll(100., 80.), ll(0., 80.)],
                )
            } else {
                Place::new(
                    "axis",
                    Kind::Line,
                    vec![ll(0., 0.), ll(100., 0.), ll(160., 40.)],
                )
            };
            m.apply(&mut p);
            let mut f = Folder::new("test");
            f.children.push(Item::Place(p));
            let back = read_kml(write_kml(&f).as_bytes(), "test").unwrap();
            let Item::Place(p) = &back.children[0] else {
                panic!("place")
            };
            assert!(Model::read(p) == m);
            let again = crate::tool::Tool::edit(vec![0], p).preview().unwrap();
            assert!(Model::read(&again) == m);
            let s = crate::marks::shape_of(&again);
            let g = super::super::geometry(&s, scene::features::geometry(&s).unwrap(), &flat);
            assert!(!g.triangles.is_empty());
            assert_eq!(g.alts.as_ref().unwrap().len(), g.ring.len());
            assert!(
                g.triangles
                    .iter()
                    .chain(&g.lines)
                    .all(|&k| (k as usize) < g.ring.len())
            );
            let xyz = scene::features::vertices(
                &g,
                s.height,
                Some(&flat),
                scene::features::altitude_mode(&s),
                None,
                1.,
            );
            assert!(
                xyz.iter()
                    .all(|v| v.is_finite() && (*v - xyz[0]).length() < 300.)
            );
        }
    }
}
