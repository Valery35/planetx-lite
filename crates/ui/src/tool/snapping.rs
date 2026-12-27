// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0
//! Привязка в метрической окрестности точки.
type Point = (f64, f64);
pub(super) struct Snap {
    point: Point,
    sx: f64,
    radius: f64,
    best: (u8, f64, Point),
    edges: Vec<(f64, f64, f64, f64)>,
}
impl Snap {
    pub(super) fn new(point: Point, radius: f64) -> Self {
        Self {
            point,
            sx: 111320. * point.0.to_radians().cos().max(1e-6),
            radius,
            best: (3, radius, point),
            edges: Vec::new(),
        }
    }
    fn offer(&mut self, rank: u8, x: f64, y: f64, p: Option<Point>) {
        let d = x.hypot(y);
        if d <= self.radius && (rank, d) < (self.best.0, self.best.1) {
            self.best = (
                rank,
                d,
                p.unwrap_or((
                    self.point.0 + y / 111320.,
                    (self.point.1 + x / self.sx + 180.).rem_euclid(360.) - 180.,
                )),
            );
        }
    }
    pub(super) fn part(&mut self, pts: &[Point], closed: bool) {
        let mut prev: Option<Point> = None;
        for &p in pts.iter().chain(pts.first().filter(|_| closed)) {
            let x = ((p.1 - self.point.1 + 180.).rem_euclid(360.) - 180.) * self.sx;
            let y = (p.0 - self.point.0) * 111320.;
            self.offer(0, x, y, Some(p));
            let Some((a, b)) = prev.replace((x, y)) else {
                continue;
            };
            let (u, v) = (x - a, y - b);
            if self.best.0 == 0 || u.abs() > 180. * self.sx || (u == 0. && v == 0.) {
                continue;
            }
            let t = -(a * u + b * v) / (u * u + v * v);
            if !(0.0..=1.).contains(&t) || (a + u * t).hypot(b + v * t) > self.radius {
                continue;
            }
            self.offer(2, a + u * t, b + v * t, None);
            for i in 0..self.edges.len() {
                let (c, d, e, f) = self.edges[i];
                let det = u * f - v * e;
                if det.abs() < 1e-10 {
                    continue;
                }
                let t = ((c - a) * f - (d - b) * e) / det;
                let w = ((c - a) * v - (d - b) * u) / det;
                if (0.0..=1.).contains(&t) && (0.0..=1.).contains(&w) {
                    self.offer(1, a + u * t, b + v * t, None);
                }
            }
            if self.edges.len() < 64 {
                self.edges.push((a, b, u, v));
            }
        }
    }
    pub(super) fn result(&self) -> Point {
        self.best.2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn priority() {
        let mut s = Snap::new((0.00001, 0.00001), 3.);
        s.part(&[(0., -1.), (0., 1.)], false);
        assert!(s.result().0.abs() < 1e-10);
        s.part(&[(-1., 0.), (1., 0.)], false);
        assert!(s.result().1.abs() < 1e-10);
        s.part(&[(0.00002, 0.)], false);
        assert_eq!(s.result(), (0.00002, 0.));
    }
}
