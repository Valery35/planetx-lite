// PlanetX Lite. Copyright (C) 2026 ООО «Информ++». Apache-2.0.
//! Прямое солнце в просветах CHMv2. Высоты крон не меняют нормаль земли.
use super::{GRID, grid_axes, layout};
pub const TREE_REACH: f64 = 150.;

#[derive(Clone, Debug, PartialEq)]
pub struct CrownShade {
    pub clearance: f64,
    receiver: Vec<f64>,
    limits: Vec<(f64, f64)>,
    step: f64,
    stride: usize,
    n: usize,
    pad: usize,
    size: usize,
    highest: f64,
}

impl CrownShade {
    pub fn new(
        lat: f64,
        lon: f64,
        reach: f64,
        terrain: &[f64],
        sample: crate::viewshed::Heights,
        clearance: f64,
    ) -> Option<Self> {
        let (cell, margin, n) = layout(reach);
        if n == 0 || terrain.len() != GRID * GRID || !(0.0..=100.0).contains(&clearance) {
            return None;
        }
        let stride = (cell / 2.).ceil() as usize;
        let step = cell / stride as f64;
        let pad = (TREE_REACH / step).ceil() as usize;
        let size = (n - 1) * stride + 1 + 2 * pad;
        if size > 3500 || pad > margin * stride {
            return None;
        }
        let (ys, xs) = grid_axes(lat, lon, step, size, super::EARTH_RADIUS);
        let index = |i: usize| {
            (margin as f64 + ((i as f64 - pad as f64) / stride as f64).round_ties_even()) as usize
        };
        let mut limits = Vec::with_capacity(size * size);
        let mut highest = f64::NEG_INFINITY;
        for (i, y) in ys.into_iter().enumerate() {
            let points: Vec<_> = xs.iter().map(|&x| (y, x)).collect();
            let trees = sample(&points);
            if trees.len() != size {
                return None;
            }
            for (j, h) in trees.into_iter().enumerate() {
                if !h.is_finite() {
                    return None;
                }
                let base = *terrain.get(index(i) * GRID + index(j))?;
                let top = if h > clearance {
                    base + h
                } else {
                    f64::NEG_INFINITY
                };
                highest = highest.max(top);
                limits.push((base + clearance, top));
            }
        }
        let receiver: Vec<_> = (margin..margin + n)
            .flat_map(|i| {
                terrain[i * GRID + margin..i * GRID + margin + n]
                    .iter()
                    .copied()
            })
            .collect();
        highest -= receiver.iter().copied().fold(f64::INFINITY, f64::min);
        Some(Self {
            clearance,
            receiver,
            limits,
            step,
            stride,
            n,
            pad,
            size,
            highest,
        })
    }

    pub fn shade(&self, [e, n, u]: [f64; 3], lit: &[bool]) -> Vec<bool> {
        let mut blocked = vec![false; lit.len()];
        if u <= 0. || self.highest <= 0. || !lit.iter().any(|&v| v) {
            return blocked;
        }
        let level = e.hypot(n).max(1e-12);
        let slope = u / level;
        let length = TREE_REACH.min(self.highest / slope);
        for i in 0..=(length / self.step).ceil() as usize {
            let d = i as f64 * self.step;
            let near = (d - self.step / 2.).max(0.);
            if near > length {
                break;
            }
            let far = (d + self.step / 2.).min(TREE_REACH);
            let offset =
                |v: f64| (self.pad as f64 + (i as f64 * v / level).round_ties_even()) as usize;
            let start = offset(n) * self.size + offset(e);
            for (k, &sunlit) in lit.iter().enumerate() {
                if !sunlit || blocked[k] {
                    continue;
                }
                let (bottom, top) =
                    self.limits[start + (k / self.n * self.size + k % self.n) * self.stride];
                let base = self.receiver[k];
                blocked[k] = top >= base + near * slope && bottom <= base + far * slope;
            }
        }
        blocked
    }
}
