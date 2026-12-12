// PlanetX Lite. Copyright (C) 2026 ООО «Информ++». Apache-2.0.
//! CHMv2 · WRI / Meta. Исходные блоки по 512 пикселей с AWS.
use crate::cogread::HeaderRead;
use data::cog::{self, CogHeader};
use eframe::egui;
use globe_core::lod::TileKey;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

#[cfg(target_arch = "wasm32")]
const ROOT: &str = match option_env!("PLANETX_CHMV2_ROOT") {
    Some(url) => url,
    None => "",
};
pub fn available() -> bool {
    ROOT.starts_with("https://")
}
#[cfg(not(target_arch = "wasm32"))]
const ROOT: &str =
    "https://dataforgood-fb-data.s3.amazonaws.com/forests/v2/global/dinov3_global_chm_v2_ml3/chm/";
type Request = Box<dyn net::Request>;
struct Read {
    header: Arc<CogHeader>,
    request: Request,
    index: usize,
    len: usize,
}
use crate::analysis::SiteEdit;
use crate::i18n::{Lang, tr};

#[derive(Clone, Copy)]
pub struct Site {
    pub lat: f64,
    pub lon: f64,
    rect: bool,
    radius: f64,
    width: f64,
    length: f64,
    low: f64,
    cone: bool,
    scale: f64,
}

impl Site {
    pub fn new(lat: f64, lon: f64) -> Self {
        Self {
            lat,
            lon,
            rect: false,
            radius: 150.,
            width: 300.,
            length: 300.,
            low: 2.,
            cone: false,
            scale: 100.,
        }
    }
    pub fn reach(self) -> f64 {
        if self.rect {
            self.width.max(self.length) / 2.
        } else {
            self.radius
        }
    }
    fn contains(self, u: f64, v: f64) -> bool {
        let x =
            ((v - self.lon + 180.).rem_euclid(360.) - 180.) * self.lat.to_radians().cos() * 111320.;
        let y = (u - self.lat) * 111320.;
        if self.rect {
            x.abs() <= self.width / 2. && y.abs() <= self.length / 2.
        } else {
            x.hypot(y) <= self.radius
        }
    }
    fn dialog(
        &mut self,
        ctx: &egui::Context,
        lang: Lang,
        polygon: &mut Option<SiteEdit>,
    ) -> Option<bool> {
        let mut open = true;
        let mut action = None;
        egui::Window::new(tr(lang, "3D trees…"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(380.)
            .show(ctx, |ui| {
                ui.label(format!("{:.5}°, {:.5}° · CHMv2", self.lat, self.lon));
                ui.separator();
                egui::Grid::new("tree-site")
                    .spacing([14., 8.])
                    .show(ui, |ui| {
                        ui.label(tr(lang, "Plot geometry"));
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(
                                    polygon.is_none() && !self.rect,
                                    tr(lang, "Circle"),
                                )
                                .clicked()
                            {
                                *polygon = None;
                                self.rect = false;
                            }
                            if ui
                                .selectable_label(
                                    polygon.is_none() && self.rect,
                                    tr(lang, "Rectangle"),
                                )
                                .clicked()
                            {
                                *polygon = None;
                                self.rect = true;
                            }
                            if ui
                                .selectable_label(polygon.is_some(), tr(lang, "Polygon"))
                                .clicked()
                                && polygon.is_none()
                            {
                                *polygon = Some(SiteEdit::new(self.lat, self.lon, 0.3, 2.));
                            }
                        });
                        ui.end_row();
                        let field =
                            |ui: &mut egui::Ui, title, value: &mut f64, min: f64, max: f64| {
                                ui.label(tr(lang, title));
                                ui.add(
                                    egui::DragValue::new(value)
                                        .range(min..=max)
                                        .speed(if min == 0. { 0.1 } else { 1. })
                                        .suffix(tr(lang, " m")),
                                );
                                ui.end_row();
                            };
                        if let Some(editor) = polygon.as_mut() {
                            ui.label(tr(lang, "Area|site"));
                            editor.row(ui, lang);
                            ui.end_row();
                        } else if self.rect {
                            field(ui, "East–west width", &mut self.width, 20., 2000.);
                            field(ui, "North–south length", &mut self.length, 20., 2000.);
                        } else {
                            field(ui, "Radius", &mut self.radius, 10., 1000.);
                        }
                        ui.label(tr(lang, "Crown shape"));
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.cone, false, tr(lang, "Rounded"));
                            ui.selectable_value(&mut self.cone, true, tr(lang, "Conical"));
                        });
                        ui.end_row();
                        field(ui, "Assumed crown base", &mut self.low, 0., 100.);
                        ui.label(tr(lang, "Crown width, % of estimate"));
                        ui.add(
                            egui::DragValue::new(&mut self.scale)
                                .range(25.0..=200.0)
                                .suffix(" %"),
                        );
                        ui.end_row();
                    });
                ui.weak(tr(
                    lang,
                    "Trees at or below the assumed crown base are skipped.",
                ));
                let problem = polygon.as_ref().and_then(|e| e.problem(lang));
                let mut target = *self;
                if let Some(e) = polygon.as_ref() {
                    if let Some(hint) = e.hint(lang) {
                        ui.label(hint);
                    }
                    if problem.is_none() {
                        (target.lat, target.lon) = e.site.centre();
                        target.rect = false;
                        target.radius = e.site.reach().max(10.);
                    }
                }
                let valid =
                    problem.is_none() && area(target.lat, target.lon, target.reach()).is_some();
                if let Some(msg) = problem {
                    ui.label(msg);
                } else if !valid {
                    ui.label(tr(lang, "Reduce the site or move closer to the equator."));
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(valid, egui::Button::new(tr(lang, "Build")))
                        .clicked()
                    {
                        *self = target;
                        action = Some(true);
                    }
                    if ui.button(tr(lang, "Cancel")).clicked() {
                        action = Some(false);
                    }
                });
            });
        if open { action } else { Some(false) }
    }
}

impl Canopy {
    pub fn edit(&mut self, ctx: &egui::Context, lang: Lang) -> Option<Site> {
        let accept = self.draft.as_mut()?.dialog(ctx, lang, &mut self.editor)?;
        let edit = self.editor.take();
        if accept {
            self.ring = edit.map(|e| e.site.ring);
        }
        self.draft.take().filter(|_| accept)
    }
}

#[derive(Default)]
pub struct Canopy {
    headers: HashMap<String, HeaderRead>,
    pending: HashMap<TileKey, Read>,
    pub blocks: HashMap<TileKey, Vec<u8>>,
    failed: HashSet<TileKey>,
    shown: HashMap<TileKey, (u64, u16)>,
    pub editor: Option<SiteEdit>,
    ring: Option<Vec<(f64, f64)>>,
    pub draft: Option<Site>,
    pub local: Option<Site>,
    pub active: bool,
    pub crowns: bool,
}
fn location((z, x, y): TileKey) -> (String, usize, u32, u32) {
    let n = 1 << (z - 10);
    (
        format!(
            "{}/{}.tif",
            ROOT.trim_end_matches('/'),
            net::quadkey((10, x / n, y / n))
        ),
        (16 - z) as usize,
        (x % n) * 512,
        (y % n) * 512,
    )
}
pub fn pixel(lat: f64, lon: f64, z: u32) -> (TileKey, usize) {
    let n = f64::from(1u32 << z);
    let x = (lon + 180.).rem_euclid(360.) / 360. * n;
    let y = (1. - lat.to_radians().tan().asinh() / std::f64::consts::PI) * 0.5 * n;
    (
        (z, x.floor() as u32, y.floor() as u32),
        (y.fract() * 512.) as usize * 512 + (x.fract() * 512.) as usize,
    )
}
pub const STOPS: [(f64, [u8; 3]); 8] = [
    (0.0, [243, 239, 227]),
    (2.0, [215, 232, 168]),
    (5.0, [145, 204, 123]),
    (10.0, [61, 164, 108]),
    (15.0, [3, 118, 104]),
    (20.0, [9, 80, 101]),
    (30.0, [37, 54, 93]),
    (50.0, [52, 29, 72]),
];

fn color(h: u8) -> [u8; 4] {
    if h == 0 {
        return [0; 4];
    }
    let mut c = [0, 0, 0, 255];
    for pair in STOPS.windows(2) {
        let [(a, p), (b, q)] = [pair[0], pair[1]];
        if f64::from(h.min(50)) <= b {
            for i in 0..3 {
                c[i] = (p[i] as f64
                    + (f64::from(q[i]) - f64::from(p[i])) * (f64::from(h.min(50)) - a) / (b - a))
                    .round() as u8;
            }
            break;
        }
    }
    c
}
fn picture(v: &[u8]) -> Vec<u8> {
    let palette: Vec<_> = (0..=255).map(color).collect();
    let mut out = Vec::with_capacity(256 * 256 * 4);
    for pair in v.as_chunks::<1024>().0 {
        for i in (0..512).step_by(2) {
            let h = pair[i]
                .max(pair[i + 1])
                .max(pair[i + 512])
                .max(pair[i + 513]);
            out.extend(palette[h as usize]);
        }
    }
    out
}
pub fn area(lat: f64, lon: f64, radius: f64) -> Option<Vec<TileKey>> {
    let dy = radius / 110000.;
    if lat.abs() + dy >= 85.0511 {
        return None;
    }
    let dx = dy / (lat.abs() + dy).to_radians().cos();
    let a = pixel(lat + dy, lon - dx, 16).0;
    let b = pixel(lat - dy, lon + dx, 16).0;
    let count = (65536 + b.1 - a.1) % 65536 + 1;
    if u64::from(count) * u64::from(b.2 - a.2 + 1) > 100 {
        return None;
    }
    Some(
        (0..count)
            .flat_map(|i| (a.2..=b.2).map(move |y| (16, (a.1 + i) % 65536, y)))
            .collect(),
    )
}

impl Canopy {
    pub fn busy(&self) -> bool {
        !self.pending.is_empty() || self.headers.values().any(|h| h.result().is_none())
    }
    pub fn under(&self, lat: f64, lon: f64) -> Option<(u8, u32)> {
        (12..=16).rev().find_map(|z| {
            let (k, i) = pixel(lat, lon, z);
            Some((*self.blocks.get(&k)?.get(i)?, z))
        })
    }
    pub fn load(&mut self, keys: &[TileKey], request: &dyn Fn(u64) -> Request) {
        for h in self.headers.values_mut() {
            h.step(request);
        }
        self.pending.retain(|&key, r| {
            let Some(bytes) = r.request.take() else {
                return true;
            };
            let (_, level, x, y) = location(key);
            let raw = bytes.ok().filter(|v| v.len() == r.len).and_then(|v| {
                cog::read_window(&r.header, level, x, y, 512, 512, &|idx| {
                    (r.index == idx).then_some(v.as_slice())
                })
                .ok()
            });
            if let Some(raw) = raw {
                self.blocks
                    .insert(key, raw.data().iter().map(|&x| x as u8).collect());
            } else {
                self.failed.insert(key);
            }
            false
        });
        for &k in keys {
            if self.blocks.contains_key(&k)
                || self.failed.contains(&k)
                || self.pending.contains_key(&k)
            {
                continue;
            }
            if self.pending.len() >= 6 {
                break;
            }
            let (url, level, x, y) = location(k);
            if !self.headers.contains_key(&url)
                && self
                    .headers
                    .values()
                    .filter(|h| h.result().is_none())
                    .count()
                    >= 4
            {
                continue;
            }
            let h = self
                .headers
                .entry(url.clone())
                .or_insert_with(|| HeaderRead::with_prefix(&url, 131072, request));
            let Some(header) = h.result() else {
                continue;
            };
            let Ok(header) = header else {
                self.failed.insert(k);
                continue;
            };
            let plan = cog::window_plan(header, level, x, y, 512, 512).unwrap_or_default();
            if header.epsg != Some(3857) || plan.len() != 1 {
                self.failed.insert(k);
                continue;
            }
            let t = &plan[0];
            let len = (t.range.end - t.range.start) as usize;
            // ureq читает до EOF, поэтому предел на байт выше.
            // Фактический размер блока проверяется строго при приёме.
            let ask = request(len as u64 + 1);
            ask.send(
                &url,
                &[(
                    "Range",
                    &format!("bytes={}-{}", t.range.start, t.range.end - 1),
                )],
                None,
            );
            self.pending.insert(
                k,
                Read {
                    header: header.clone(),
                    request: ask,
                    index: t.index,
                    len,
                },
            );
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        draw: &[TileKey],
        maps: &[TileKey],
        request: &dyn Fn(u64) -> Request,
        globe: &mut render::Globe,
        version: u64,
        heights: data::viewshed::Heights,
    ) -> Vec<(TileKey, Option<Vec<u8>>)> {
        let mut visible = HashSet::new();
        if self.crowns {
            let area = self
                .local
                .and_then(|site| area(site.lat, site.lon, site.reach()));
            for &(z, x, y) in draw {
                if z >= 16 {
                    let key = (16, x >> (z - 16), y >> (z - 16));
                    if area.as_ref().is_none_or(|a| a.contains(&key)) {
                        visible.insert(key);
                    }
                }
            }
        }
        let mut keys: Vec<_> = visible.iter().copied().collect();
        keys.extend_from_slice(maps);
        self.load(&keys, request);
        self.shown.retain(|k, _| {
            if visible.contains(k) {
                true
            } else {
                globe.set_subsurface(&format!("chm{k:?}"), None);
                false
            }
        });
        for &k in &visible {
            if !self.blocks.contains_key(&k) {
                continue;
            }
            let mut mask = 0;
            for j in -1..=1 {
                for i in -1..=1 {
                    mask = mask * 2 + u16::from(self.blocks.contains_key(&near(k, i, j)));
                }
            }
            if self.shown.get(&k) == Some(&(version, mask)) {
                continue;
            }
            let m = mesh(k, &self.blocks, heights, self.local, self.ring.as_deref());
            globe.set_subsurface(&format!("chm{k:?}"), m.as_ref());
            self.shown.insert(k, (version, mask));
        }
        if self.blocks.len() > 128 {
            let wanted: HashSet<_> = keys.iter().copied().collect();
            self.blocks.retain(|k, _| wanted.contains(k));
        }
        if self.headers.len() > 32 {
            let wanted: HashSet<_> = keys.iter().map(|k| location(*k).0).collect();
            self.headers.retain(|u, _| wanted.contains(u));
        }
        if self.failed.len() > 512 {
            self.failed.retain(|k| keys.contains(k));
        }
        maps.iter()
            .filter_map(|k| {
                if self.failed.contains(k) {
                    Some((*k, None))
                } else {
                    Some((*k, Some(picture(self.blocks.get(k)?))))
                }
            })
            .collect()
    }
    pub fn reset(&mut self) {
        for v in self.shown.values_mut() {
            v.0 = u64::MAX;
        }
    }
}
fn near(k: TileKey, i: i32, j: i32) -> TileKey {
    (
        16,
        (k.1 as i32 + i).rem_euclid(65536) as u32,
        (k.2 as i32 + j) as u32,
    )
}
fn mesh(
    k: TileKey,
    blocks: &HashMap<TileKey, Vec<u8>>,
    heights: data::viewshed::Heights,
    local: Option<Site>,
    ring: Option<&[(f64, f64)]>,
) -> Option<render::SubMesh> {
    use globe_core::{DVec3, ellipsoid::Ellipsoid};
    let earth = Ellipsoid::wgs84();
    let coords = |x: f64, y: f64| {
        let lat = ((1. - 2. * (k.2 as f64 + y) / 65536.) * std::f64::consts::PI)
            .sinh()
            .atan()
            .to_degrees();
        (lat, (k.1 as f64 + x) * 360. / 65536. - 180.)
    };
    let (a, b) = coords(0.5, 0.5);
    let center = earth.geodetic_to_ecef(a, b, 0.);
    let mut m = render::SubMesh {
        center,
        ..Default::default()
    };
    let mut start = 0u32;
    let mut vertex = |pos: DVec3, normal: DVec3, c: [u8; 4]| {
        m.vertices.push(render::SubVertex {
            offset: (pos - center).as_vec3().to_array(),
            normal: normal.as_vec3().to_array(),
            color: c,
        })
    };
    if let Some(site) = local {
        let mut points = vec![];
        let mut sizes = vec![];
        let raw = &blocks[&k];
        for y in (0..512).step_by(8) {
            for x in (0..512).step_by(8) {
                let mut best = (0, 0, 0);
                for j in y..y + 8 {
                    for i in x..x + 8 {
                        let h = raw[j * 512 + i];
                        if h > best.0 {
                            best = (h, i, j);
                        }
                    }
                }
                if best.0 < 3 {
                    continue;
                }
                let (u, v) = coords((best.1 as f64 + 0.5) / 512., (best.2 as f64 + 0.5) / 512.);
                if f64::from(best.0) > site.low && site.contains(u, v) {
                    points.push((u, v));
                    sizes.push(best.0);
                }
            }
        }
        if let Some(r) = ring {
            let mask = data::site::inside(&points, r);
            (points, sizes) = points
                .into_iter()
                .zip(sizes)
                .zip(mask)
                .filter_map(|(tree, inside)| inside.then_some(tree))
                .unzip();
        }
        if points.is_empty() {
            return None;
        }
        let ground = heights(&points);
        for (((u, v), h), g) in points.into_iter().zip(sizes).zip(ground) {
            let p = earth.geodetic_to_ecef(u, v, g);
            let up = earth.geodetic_to_ecef(u, v, g + 1.) - p;
            let east = DVec3::Z.cross(up).normalize();
            let north = up.cross(east);
            let width = (h as f64 * 0.22).min(4.18 * u.to_radians().cos()) * site.scale / 100.;
            let bottom = site.low / f64::from(h);
            let level = |t: f64| bottom + (1. - bottom) * t;
            let crown = if site.cone {
                [(0., bottom), (1., level(0.06)), (0., 1.)]
            } else {
                [(0., bottom), (0.8, level(0.18)), (1., level(0.48))]
            };
            let rounded = [crown[0], crown[1], crown[2], (0.7, level(0.84)), (0., 1.)];
            for (rings, c) in [
                (&[(0.09, 0.), (0.06, level(0.38))][..], [101, 76, 46, 255]),
                (if site.cone { &crown[..] } else { &rounded[..] }, color(h)),
            ] {
                for (r, &(w, z)) in rings.iter().enumerate() {
                    for i in 0..8 {
                        let (s, t) = (f64::from(i) * std::f64::consts::FRAC_PI_4).sin_cos();
                        let d = east * t + north * s;
                        vertex(
                            p + up * h as f64 * z + d * w * width,
                            (d * w + up * (z - level(0.45))).normalize(),
                            c,
                        );
                        if r > 0 {
                            let a = start + 8 * (r as u32 - 1) + i;
                            let b = start + 8 * (r as u32 - 1) + (i + 1) % 8;
                            m.indices.extend([a, b, a + 8, b, b + 8, a + 8]);
                        }
                    }
                }
                start += rings.len() as u32 * 8;
            }
        }
    } else {
        let mut grid = vec![0u8; 130 * 130];
        for y in -1i32..129 {
            for x in -1i32..129 {
                if let Some(raw) = blocks.get(&near(k, x.div_euclid(128), y.div_euclid(128))) {
                    let at = (y.rem_euclid(128) * 4 * 512 + x.rem_euclid(128) * 4) as usize;
                    grid[((y + 1) * 130 + x + 1) as usize] = (0..4)
                        .flat_map(|j| raw[at + j * 512..at + j * 512 + 4].iter())
                        .copied()
                        .max()?;
                }
            }
        }
        let mut points = vec![];
        let mut hs = vec![];
        for j in 0..129 {
            for i in 0..129 {
                let n = j * 130 + i;
                hs.push(
                    [n, n + 1, n + 130, n + 131]
                        .iter()
                        .map(|&idx| f64::from(grid[idx]))
                        .sum::<f64>()
                        / 4.,
                );
                points.push(coords(i as f64 / 128., j as f64 / 128.));
            }
        }
        let xyz: Vec<_> = heights(&points)
            .into_iter()
            .zip(points)
            .zip(&hs)
            .map(|((g, (lat, lon)), h)| earth.geodetic_to_ecef(lat, lon, g + h.max(0.1)))
            .collect();
        for j in 0..129 {
            for i in 0..129 {
                let n = j * 129 + i;
                let dx = xyz[n + usize::from(i < 128)] - xyz[n - usize::from(i > 0)];
                let dy = xyz[n + 129 * usize::from(j < 128)] - xyz[n - 129 * usize::from(j > 0)];
                vertex(
                    xyz[n],
                    dy.cross(dx).normalize_or_zero(),
                    color(hs[n].round() as u8),
                );
                if j < 128 && i < 128 {
                    for tri in [[n, n + 129, n + 1], [n + 1, n + 129, n + 130]] {
                        if tri.iter().any(|&a| hs[a] > 0.) {
                            m.indices.extend(tri.map(|idx| idx as u32));
                        }
                    }
                }
            }
        }
    }
    (!m.indices.is_empty()).then_some(m)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canopy_shapes() -> Result<(), &'static str> {
        let k = (16, 43802, 20129);
        let mut b = HashMap::new();
        b.insert(k, vec![10; 512 * 512]);
        let ground = |p: &[(f64, f64)]| vec![200.; p.len()];
        for center in [None, Some(Site::new(56.845, 60.614))] {
            let m = mesh(k, &b, &ground, center, None).ok_or("missing canopy_shapes result")?;
            assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
        }
        let mut site = Site::new(56.845, 60.614);
        assert_eq!(site.reach(), 150.);
        site.rect = true;
        site.width = 60.;
        site.length = 100.;
        site.cone = true;
        site.low = 6.;
        assert!(site.contains(site.lat + 0.0004, site.lon));
        assert!(!site.contains(site.lat, site.lon + 0.0006));
        assert!(mesh(k, &b, &ground, Some(site), None).is_some());
        site.low = 10.;
        assert!(mesh(k, &b, &ground, Some(site), None).is_none());
        assert_eq!(&picture(&b[&k])[..4], &[61, 164, 108, 255]);
        Ok(())
    }
    #[test]
    #[ignore]
    #[cfg(not(target_arch = "wasm32"))]
    fn live_canopy() -> Result<(), &'static str> {
        let request = |limit: u64| -> Request {
            Box::new(net::native::Requests::with_limit(
                std::sync::Arc::new(|| {}),
                limit,
            ))
        };
        let mut state = Canopy::default();
        let keys = [(16, 43802, 20129), (14, 10950, 5032), (12, 2737, 1258)];
        for _ in 0..1500 {
            state.load(&keys, &request);
            if !state.busy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        assert_eq!(state.blocks.len(), 3, "{:?}", state.failed);
        let data = &state.blocks[&keys[0]];
        println!(
            "heights {} {}",
            data.iter().map(|&x| u64::from(x)).sum::<u64>(),
            data.iter().max().ok_or("missing live_canopy result")?
        );
        assert_eq!(data.iter().map(|&h| u64::from(h)).sum::<u64>(), 1188589);
        if let Ok(path) = std::env::var("PLANETX_CHMV2_REFERENCE") {
            assert_eq!(data.as_slice(), std::fs::read(path).map_err(|_| "cannot read reference")?.as_slice());
        }
        Ok(())
    }
}
