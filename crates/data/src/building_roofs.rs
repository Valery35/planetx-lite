// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Профили крыш из PlanetX Pro: контур режется по пересечениям плоскостей.
use super::{P, area, ear_clip, orient};
use crate::mvt::Value;
use std::collections::HashMap;

type Plane = [f64; 3];
type Groups = Vec<Vec<Plane>>;
type Point = (P, f64);
pub type Triangle = [Point; 3];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Shape {
    #[default]
    Flat,
    Gabled,
    Hipped,
    HalfHipped,
    Saltbox,
    Gambrel,
    Mansard,
    Skillion,
    Round,
    Bellcast,
    Butterfly,
    Crosspitched,
    Sawtooth,
    Dome,
    Onion,
    Cone,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Roof {
    shape: Shape,
    direction: Option<f64>,
    height: Option<f64>,
}

impl Roof {
    pub(super) fn from_attrs(attrs: &HashMap<String, Value>) -> Self {
        use Shape::*;
        let name = attrs
            .get("roof_shape")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase()
            .replace(['-', ' '], "_");
        let shape = match name.as_str() {
            "gabled" | "pitched" | "gabled_height_moved" | "gabled_irregular" | "double_saltbox" | "quadruple_saltbox" => Gabled,
            "hipped" | "side_hipped" | "hipped_and_gabled" | "pyramidal" | "pyramid" => Hipped,
            "half_hipped" | "side_half_hipped" => HalfHipped,
            "saltbox" => Saltbox,
            "gambrel" => Gambrel,
            "mansard" => Mansard,
            "skillion" | "lean_to" | "monopitch" | "shed" => Skillion,
            "round" => Round,
            "bellcast_gable" => Bellcast,
            "butterfly" => Butterfly,
            "crosspitched" => Crosspitched,
            "sawtooth" => Sawtooth,
            "dome" | "spherical" => Dome,
            "onion" => Onion,
            "cone" => Cone,
            _ => Flat,
        };
        let number = |key| {
            attrs
                .get(key)
                .and_then(|v| {
                    v.as_str()
                        .map_or_else(|| Some(super::number(Some(v))), |s| s.replace(',', ".").parse().ok())
                })
                .filter(|v| v.is_finite())
        };
        Self {
            shape,
            direction: number("roof_direction"),
            height: number("roof_height"),
        }
    }

    pub(super) fn surface(self, ring: &[P], scale: f64, wall: f64) -> Option<(f64, Vec<Triangle>)> {
        if area(ring).abs() * scale * scale > 2000.0 {
            return None;
        }
        self.profile(ring, scale, wall)
    }

    /// Явный выбор автора проекта. Ограничение площади только для тайлов.
    pub fn designed(ring: &[P], name: &str, az: f64, rise: f64) -> Option<Vec<Triangle>> {
        let attrs = HashMap::from([("roof_shape".into(), Value::Str(name.into()))]);
        let roof = Self { direction: Some(az - 90.), height: Some(rise), ..Self::from_attrs(&attrs) };
        roof.profile(ring, 1., rise).map(|(_, triangles)| triangles)
    }

    fn profile(self, ring: &[P], scale: f64, wall: f64) -> Option<(f64, Vec<Triangle>)> {
        use Shape::*;
        if self.shape == Flat || ring.len() < 3 || ring.len() > 256 || scale <= 0.0 {
            return None;
        }
        let radial_shape = matches!(self.shape, Dome | Onion | Cone);
        let frame = Frame::new(ring, if radial_shape { None } else { self.direction });
        let (l, w) = (frame.l, frame.w);
        if l <= 0.25 || w <= 0.25 {
            return None;
        }
        let teeth = ((2.0 * w * scale / 8.0).round_ties_even() as usize).clamp(1, 64);
        let half = l.min(w) * scale;
        let pitch = 30_f64.to_radians().tan();
        let default = match self.shape {
            Round | Dome | Onion => half,
            Sawtooth => pitch * w * scale / teeth as f64,
            _ => pitch * half,
        }
        .min(0.5 * wall);
        let rise = self
            .height
            .filter(|h| *h > 0.0)
            .map_or(if default >= 0.5 { default } else { 0.0 }, |h| h.min(wall));
        if rise <= 0.0 {
            return None;
        }
        let mut triangles = if radial_shape {
            radial(ring, &frame, self.shape)
        } else {
            let skeleton = (self.shape == Hipped && ring.len() > 4).then(|| straight_skeleton(ring)).flatten();
            match skeleton {
                Some(triangles) => triangles,
                None => profiled(ring, &frame, self.shape, scale, teeth)?,
            }
        };
        if triangles.is_empty() {
            return None;
        }
        for (_, h) in triangles.iter_mut().flatten() {
            *h *= rise;
        }
        Some((rise, triangles))
    }
}

struct Frame {
    u: P,
    v: P,
    center: P,
    l: f64,
    w: f64,
}

fn dot(p: P, q: P) -> f64 {
    p[0] * q[0] + p[1] * q[1]
}
fn perpendicular(p: P) -> P {
    [-p[1], p[0]]
}

impl Frame {
    fn new(ring: &[P], direction: Option<f64>) -> Self {
        let bounds = |axis| {
            ring.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], &p| {
                let s = dot(p, axis);
                [lo.min(s), hi.max(s)]
            })
        };
        let axes = |degrees: f64| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            [cos, sin]
        };
        let u = if let Some(direction) = direction {
            axes(direction)
        } else {
            let mut best = ([1.0, 0.0], f64::INFINITY);
            for deg in (0..180).step_by(2) {
                let u = axes(f64::from(deg));
                let [lo, hi] = bounds(perpendicular(u));
                if hi - lo < best.1 - 1e-9 {
                    best = (u, hi - lo);
                }
            }
            best.0
        };
        let v = perpendicular(u);
        let [a, b] = bounds(u);
        let [c, d] = bounds(v);
        let center = [0, 1].map(|i| u[i] * (a + b) / 2.0 + v[i] * (c + d) / 2.0);
        Self {
            u,
            v,
            center,
            l: (b - a) / 2.0,
            w: (d - c) / 2.0,
        }
    }
    fn local(&self, p: P) -> P {
        let rel = [p[0] - self.center[0], p[1] - self.center[1]];
        [dot(rel, self.u), dot(rel, self.v)]
    }
    fn world(&self, p: P) -> P {
        [0, 1].map(|i| self.center[i] + self.u[i] * p[0] + self.v[i] * p[1])
    }
}

fn profile(shape: Shape, l: f64, w: f64, scale: f64, teeth: usize) -> Groups {
    use Shape::*;
    let gable = vec![[0.0, -1.0 / w, 1.0], [0.0, 1.0 / w, 1.0]];
    match shape {
        Gabled => vec![gable],
        Hipped | HalfHipped => {
            let end = l / w + if shape == HalfHipped { 0.5 } else { 0.0 };
            vec![[gable, vec![[-1.0 / w, 0.0, end], [1.0 / w, 0.0, end]]].concat()]
        }
        Saltbox => {
            let r = w / 3.0;
            vec![vec![[0.0, -1.0 / (w - r), w / (w - r)], [0.0, 1.0 / (w + r), w / (w + r)]]]
        }
        Gambrel | Mansard => {
            let mut planes = Vec::new();
            for sign in [-1.0, 1.0] {
                planes.extend([[0.0, sign * 1.8 / w, 1.8], [0.0, sign * 0.6 / w, 1.0]]);
                if shape == Mansard {
                    planes.extend([[sign * 1.8 / w, 0.0, 1.8 * l / w], [sign * 0.6 / w, 0.0, 0.4 + 0.6 * l / w]]);
                }
            }
            vec![planes]
        }
        Skillion => vec![vec![[0.0, 0.5 / w, 0.5]]],
        Round => vec![
            (0..8)
                .map(|i| {
                    let v0 = -w + w * f64::from(i) / 4.0;
                    let v1 = v0 + w / 4.0;
                    let height = |v: f64| (1.0 - (v / w).powi(2)).max(0.0).sqrt();
                    let slope = (height(v1) - height(v0)) / (v1 - v0);
                    [0.0, slope, height(v0) - slope * v0]
                })
                .collect(),
        ],
        Bellcast => {
            let side = |s| [[0.0, s * 0.8 / (0.7 * w), 1.0], [0.0, s * 0.2 / (0.3 * w), 0.2 / 0.3]];
            side(-1.0).into_iter().flat_map(|p| side(1.0).map(|q| vec![p, q])).collect()
        }
        Butterfly => vec![vec![[0.0, -1.0 / w, 0.0]], vec![[0.0, 1.0 / w, 0.0]]],
        Crosspitched => vec![gable, vec![[-1.0 / l, 0.0, 1.0], [1.0 / l, 0.0, 1.0]]],
        Sawtooth => {
            let width = 2.0 * w / teeth as f64;
            let glass = (0.02 / scale).min(0.1 * width);
            (0..teeth)
                .map(|i| {
                    let start = -w + i as f64 * width;
                    let run = if i == 0 { width } else { width - glass };
                    let mut group = vec![[0.0, -1.0 / run, (start + width) / run]];
                    if i > 0 {
                        group.push([0.0, 1.0 / glass, -start / glass]);
                    }
                    group
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

fn value([a, b, c]: Plane, p: P) -> f64 {
    a * p[0] + b * p[1] + c
}
fn lerp(p: P, q: P, t: f64) -> P {
    [0, 1].map(|i| p[i] + t * (q[i] - p[i]))
}

fn creases(groups: &Groups, shape: Shape, frame: &Frame) -> Vec<Plane> {
    let planes: Vec<_> = groups.iter().flatten().copied().collect();
    let pairs: Vec<_> = if shape == Shape::Sawtooth {
        groups.windows(2).flat_map(|g| [(g[0][0], g[1][1]), (g[1][0], g[1][1])]).collect()
    } else {
        planes
            .iter()
            .enumerate()
            .flat_map(|(i, &p)| planes[i + 1..].iter().map(move |&q| (p, q)))
            .collect()
    };
    let mut lines: Vec<Plane> = Vec::new();
    for (p, q) in pairs {
        let [a, b, c] = [0, 1, 2].map(|i| p[i] - q[i]);
        let norm = a.hypot(b);
        if norm < 1e-9 || c.abs() >= a.abs() * frame.l + b.abs() * frame.w {
            continue;
        }
        let sign = if a < -1e-9 || (a.abs() <= 1e-9 && b < 0.0) { -1.0 } else { 1.0 };
        let line = [a, b, c].map(|x| x * sign / norm);
        if !lines.iter().any(|q| (0..3).all(|i| (line[i] - q[i]).abs() < 1e-6)) {
            lines.push(line);
        }
    }
    lines
}

fn cut_piece(piece: &[P], line: Plane, side: f64) -> Vec<P> {
    let mut out = Vec::new();
    for (&p, &q) in piece.iter().zip(piece.iter().cycle().skip(1)) {
        let (sp, sq) = (side * value(line, p), side * value(line, q));
        if sp >= 0.0 {
            out.push(p);
        }
        if sp * sq < 0.0 {
            out.push(lerp(p, q, sp / (sp - sq)));
        }
    }
    out
}

fn profiled(ring: &[P], frame: &Frame, shape: Shape, scale: f64, teeth: usize) -> Option<Vec<Triangle>> {
    let groups = profile(shape, frame.l, frame.w, scale, teeth);
    let lines = creases(&groups, shape, frame);
    let local: Vec<_> = ring.iter().map(|&p| frame.local(p)).collect();
    let height = |p| {
        groups
            .iter()
            .map(|g| g.iter().map(|&plane| value(plane, p)).fold(f64::INFINITY, f64::min))
            .fold(0.0, f64::max)
            .clamp(0.0, 1.0)
    };
    let mut pieces: Vec<_> = ear_clip(ring).into_iter().map(|t| t.map(|i| local[i]).to_vec()).collect();
    for line in &lines {
        pieces = pieces
            .iter()
            .flat_map(|p| [cut_piece(p, *line, 1.0), cut_piece(p, *line, -1.0)])
            .filter(|p| p.len() >= 3 && area(p).abs() > 1e-9)
            .collect();
        if pieces.len() > 12_000 {
            return None;
        }
    }
    if pieces.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for p in pieces {
        for pair in p[1..].windows(2) {
            if orient(p[0], pair[0], pair[1]).abs() > 1e-9 {
                out.push([p[0], pair[0], pair[1]].map(|q| (frame.world(q), height(q))));
            }
        }
    }
    for (&p, &q) in local.iter().zip(local.iter().cycle().skip(1)) {
        let mut stops = vec![0.0, 1.0];
        for &line in &lines {
            let (a, b) = (value(line, p), value(line, q));
            if a * b < 0.0 {
                stops.push(a / (a - b));
            }
        }
        stops.sort_by(f64::total_cmp);
        stops.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        for t in stops.windows(2) {
            let (a, b) = (lerp(p, q, t[0]), lerp(p, q, t[1]));
            let (h, k) = (height(a), height(b));
            let (a, b) = (frame.world(a), frame.world(b));
            if k > 1e-9 {
                out.push([(a, 0.0), (b, k), (b, 0.0)]);
            }
            if h > 1e-9 {
                out.push([(a, 0.0), (a, h), (b, k)]);
            }
        }
    }
    Some(out)
}

fn radial(ring: &[P], frame: &Frame, shape: Shape) -> Vec<Triangle> {
    let perimeter: f64 = ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(p, q)| (p[0] - q[0]).hypot(p[1] - q[1]))
        .sum();
    let mut outer = Vec::new();
    for (&p, &q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        let count = (48.0 * (p[0] - q[0]).hypot(p[1] - q[1]) / perimeter).round_ties_even().max(1.0) as usize;
        outer.extend((0..count).map(|k| lerp(p, q, k as f64 / count as f64)));
    }
    let profile = match shape {
        Shape::Dome => (0..=12)
            .map(|i| {
                let (h, r) = (f64::from(i) * std::f64::consts::FRAC_PI_2 / 12.0).sin_cos();
                (r, h)
            })
            .collect(),
        Shape::Onion => vec![
            (1.0, 0.0),
            (0.8, 0.0),
            (0.9, 0.18),
            (0.9, 0.35),
            (0.8, 0.47),
            (0.6, 0.59),
            (0.5, 0.65),
            (0.2, 0.82),
            (0.0, 1.0),
        ],
        _ => vec![(1.0, 0.0), (0.0, 1.0)],
    };
    let radius = frame.l.min(frame.w);
    let point = |p: P, (r, h): (f64, f64)| {
        let v = [p[0] - frame.center[0], p[1] - frame.center[1]];
        let d = v[0].hypot(v[1]);
        let round = (1.5 * h).min(1.0);
        let s = r * (1.0 - round + round * radius / if d == 0.0 { 1.0 } else { d });
        ([0, 1].map(|i| frame.center[i] + v[i] * s), h)
    };
    let mut out = Vec::new();
    for pair in profile.windows(2) {
        for (&p, &q) in outer.iter().zip(outer.iter().cycle().skip(1)) {
            let (a, b, c, d) = (point(p, pair[0]), point(q, pair[0]), point(q, pair[1]), point(p, pair[1]));
            out.push([a, b, c]);
            if pair[1].0 > 1e-9 {
                out.push([a, c, d]);
            }
        }
    }
    out
}

fn straight_skeleton(ring: &[P]) -> Option<Vec<Triangle>> {
    let sk = geo_straight_skeleton::Skeleton::build(&[ring.to_vec()]).ok()?;
    let (min, max) = ring.iter().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(lo, hi), p| {
        ([0, 1].map(|i| lo[i].min(p[i])), [0, 1].map(|i| hi[i].max(p[i])))
    });
    let tolerance = 1e-7 * (max[0] - min[0]).max(max[1] - min[1]);
    if sk
        .vertices
        .iter()
        .any(|v| v.iter().any(|x| !x.is_finite()) || (0..2).any(|i| v[i] < min[i] - tolerance || v[i] > max[i] + tolerance))
    {
        return None;
    }
    let peak = sk.vertices.iter().map(|v| v[2]).fold(0.0, f64::max);
    if peak <= 0.0 {
        return None;
    }
    let mut triangles = Vec::new();
    for face in sk.faces {
        let xy: Vec<_> = face.vertices.iter().map(|&i| [sk.vertices[i][0], sk.vertices[i][1]]).collect();
        for tri in ear_clip(&xy) {
            triangles.push(tri.map(|i| (xy[i], (sk.vertices[face.vertices[i]][2] / peak).clamp(0.0, 1.0))));
        }
    }
    let covered: f64 = triangles.iter().map(|t| orient(t[0].0, t[1].0, t[2].0).abs() / 2.0).sum();
    let expected = area(ring).abs();
    ((covered - expected).abs() <= 1e-6 * expected).then_some(triangles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitched_roof_requires_a_known_shape() -> Result<(), &'static str> {
        let ring = [[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
        assert!(Roof::from_attrs(&HashMap::new()).surface(&ring, 1.0, 10.0).is_none());
        for shape in ["", "  ", "unknown", "mixed"] {
            let attrs = HashMap::from([("roof_shape".into(), Value::Str(shape.into()))]);
            assert!(Roof::from_attrs(&attrs).surface(&ring, 1.0, 10.0).is_none());
        }
        let gabled = HashMap::from([("roof_shape".into(), Value::Str("gabled".into()))]);
        let (rise, triangles) = Roof::from_attrs(&gabled).surface(&ring, 1.0, 10.0).ok_or("missing gabled roof")?;
        assert!((rise - 3.0 * 30_f64.to_radians().tan()).abs() < 1e-9);
        assert!(triangles.iter().flatten().any(|(_, h)| (*h - rise).abs() < 1e-9));
        let attrs = HashMap::from([("roof_shape".into(), Value::Str("flat".into()))]);
        assert!(Roof::from_attrs(&attrs).surface(&ring, 1.0, 10.0).is_none());
        Ok(())
    }

    #[test]
    fn concave_hipped_roof_stays_inside_outline() -> Result<(), &'static str> {
        let ring = [[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [4.0, 4.0], [4.0, 10.0], [0.0, 10.0]];
        let faces = straight_skeleton(&ring).ok_or("missing skeleton")?;
        for &(p, h) in faces.iter().flatten() {
            assert!(p[0] <= 4.0 + 1e-7 || p[1] <= 4.0 + 1e-7);
            assert!((0.0..=1.0).contains(&h));
        }
        Ok(())
    }

    #[test]
    fn shaped_roofs_produce_finite_geometry() -> Result<(), &'static str> {
        let ring = [[0.0, 0.0], [24.0, 0.0], [24.0, 18.0], [0.0, 18.0]];
        for shape in [
            Shape::Hipped,
            Shape::HalfHipped,
            Shape::Saltbox,
            Shape::Gambrel,
            Shape::Mansard,
            Shape::Skillion,
            Shape::Round,
            Shape::Bellcast,
            Shape::Butterfly,
            Shape::Crosspitched,
            Shape::Sawtooth,
            Shape::Dome,
            Shape::Onion,
            Shape::Cone,
        ] {
            let (rise, mesh) = Roof { shape, ..Roof::default() }.surface(&ring, 1.0, 20.0).ok_or("missing shaped roof")?;
            assert!(
                mesh.iter()
                    .flatten()
                    .all(|(p, h)| p.iter().all(|x| x.is_finite()) && (0.0..=rise).contains(h)),
                "{shape:?}"
            );
            assert!(mesh.iter().flatten().any(|(_, h)| *h > 0.0), "{shape:?}");
        }
        Ok(())
    }
}
