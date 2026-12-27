// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Видимость из точки по рельефу. Перенос `core/viewshed.py` модуля.
//!
//! Образец - «Показать зону видимости» у метки Google Earth. Из точки
//! наблюдения расходятся лучи по азимутам с равным шагом, вдоль каждого
//! луча - точки через шаг расчёта. Высоты берутся функцией heights по
//! списку точек (широта, долгота), настоящие, без масштаба вида. Глаз
//! стоит на высоте observer над рельефом. Точка луча видна, если угол на
//! неё с поправкой на кривизну тела не ниже наибольшего угла на рельеф
//! перед ней. Цель поднята на target над рельефом. Кривизна - опускание
//! d² / (2·R'), R' = R / (1 - k), k - коэффициент рефракции: у Земли
//! [`REFRACTION`], принятый в геодезии, у тел без плотной атмосферы 0.
//!
//! Шаг и количество лучей подобраны так, чтобы клетка у края круга была
//! не крупнее шага: лучей не меньше 2πr / шаг. Лучей не больше
//! [`MAX_RAYS`], точек на луче не больше [`MAX_STEPS`].
//!
//! Картинка тайла глобуса ([`tile_rgba`]) берёт для каждого пикселя
//! ближайший луч и шаг.

/// Коэффициент рефракции Земли.
pub const REFRACTION: f64 = 0.13;
pub const MAX_RAYS: usize = 4096;
pub const MAX_STEPS: usize = 1024;
/// Шагов на радиус круга, шаг расчёта - радиус / STEPS.
pub const STEPS: usize = 500;
/// Тайлов высот под кругом.
pub const MAX_TILES: usize = 64;
/// Пикселей тайла высот на сторону.
pub const TILE: usize = 256;
pub const VISIBLE: [u8; 3] = [40, 200, 60];
pub const HIDDEN: [u8; 3] = [200, 40, 40];
pub const CANOPY: [u8; 3] = [161, 83, 227];
pub const FRESNEL: [u8; 3] = [235, 190, 35];
pub const RADIO_STEPS: usize = 120;
pub const LIGHT_MHZ: f64 = 299.792458;
/// Непрозрачность раскраски поверх снимка.
pub const OPACITY: f64 = 0.45;
/// Большая полуось WGS84 - радиус тела по умолчанию.
pub const EARTH_RADIUS: f64 = 6378137.0;
/// Самый подробный уровень тайлов высот, глубже счёт номеров не идёт.
const LEVEL_LIMIT: u32 = 30;
/// Предел широты сетки Меркатора, градусы.
const MAX_LAT: f64 = 85.05112878;

/// Точка на расстоянии distance метров по азимуту bearing (градусы) от
/// точки (lat, lon) на сфере радиуса radius. Долгота от -180 до 180.
pub fn destination(lat: f64, lon: f64, bearing: f64, distance: f64, radius: f64) -> (f64, f64) {
    let phi = lat.to_radians();
    let theta = bearing.to_radians();
    let delta = distance / radius;
    let sin_phi2 = phi.sin() * delta.cos() + phi.cos() * delta.sin() * theta.cos();
    let phi2 = sin_phi2.clamp(-1.0, 1.0).asin();
    let lam2 = lon.to_radians() + (theta.sin() * delta.sin() * phi.cos()).atan2(delta.cos() - phi.sin() * sin_phi2);
    (phi2.to_degrees(), (lam2.to_degrees() + 180.0).rem_euclid(360.0) - 180.0)
}

/// Точки по азимутам bearings на расстояниях distances: для каждого
/// азимута все расстояния подряд, широта и долгота.
pub fn destinations(lat: f64, lon: f64, bearings: &[f64], distances: &[f64], radius: f64) -> Vec<(f64, f64)> {
    bearings.iter().flat_map(|&b| distances.iter().map(move |&d| destination(lat, lon, b, d, radius))).collect()
}

/// Расстояние по дуге (м) и азимут (градусы 0-360) от точки (lat, lon)
/// к точке (lat2, lon2), сфера радиуса radius.
pub fn distance_bearing(lat: f64, lon: f64, lat2: f64, lon2: f64, radius: f64) -> (f64, f64) {
    let phi1 = lat.to_radians();
    let phi2 = lat2.to_radians();
    let dlam = lon2.to_radians() - lon.to_radians();
    let a = ((phi2 - phi1) / 2.0).sin().powi(2) + phi1.cos() * phi2.cos() * (dlam / 2.0).sin().powi(2);
    let dist = 2.0 * radius * a.clamp(0.0, 1.0).sqrt().asin();
    let y = dlam.sin() * phi2.cos();
    let x = phi1.cos() * phi2.sin() - phi1.sin() * phi2.cos() * dlam.cos();
    (dist, y.atan2(x).to_degrees().rem_euclid(360.0))
}

/// Широты и долготы рамки круга: (юг, север, запад, восток). Рамка через
/// 180° долготы заменяется всем поясом -180..180.
pub fn circle_box(lat: f64, lon: f64, radius_m: f64, radius: f64) -> (f64, f64, f64, f64) {
    let dlat = (radius_m / radius).to_degrees();
    let cos = (lat.abs() + dlat).min(89.9).to_radians().cos();
    let dlon = (dlat / cos.max(1e-6)).min(180.0);
    let (mut west, mut east) = (lon - dlon, lon + dlon);
    if west < -180.0 || east > 180.0 {
        (west, east) = (-180.0, 180.0);
    }
    ((lat - dlat).max(-90.0), (lat + dlat).min(90.0), west, east)
}

/// Номер тайла уровня z, в котором лежит точка, как `lonlat_to_tile`
/// модуля: широта за MAX_LAT прижимается к краю сетки, долгота 180 -
/// в последнем столбце.
fn lonlat_to_tile(lat: f64, lon: f64, z: u32) -> (i64, i64) {
    let n = 1i64 << z.min(LEVEL_LIMIT);
    let lat = lat.clamp(-MAX_LAT, MAX_LAT);
    let x = ((lon + 180.0) / 360.0 * n as f64).floor() as i64;
    let merc = lat.to_radians().tan().asinh();
    let y = ((1.0 - merc / std::f64::consts::PI) / 2.0 * n as f64).floor() as i64;
    (x.clamp(0, n - 1), y.clamp(0, n - 1))
}

/// Уровень и тайлы высот под кругом: (уровень, ключи (уровень, x, y)).
/// Уровень - тот, у которого пиксель не крупнее шага cell, но не глубже
/// max_level и не мельче, чем нужно, чтобы тайлов было не больше
/// [`MAX_TILES`].
pub fn height_tiles(lat: f64, lon: f64, radius_m: f64, cell: f64, radius: f64, max_level: u32) -> (u32, Vec<(u32, u32, u32)>) {
    let ground = 2.0 * std::f64::consts::PI * radius * lat.to_radians().cos() / TILE as f64;
    let top = max_level.min(LEVEL_LIMIT);
    let wanted = (ground.max(1e-9) / cell).log2().ceil();
    // Нечисло - самый мелкий уровень, бесконечность - предел.
    let mut level = if wanted.is_nan() { 0 } else { wanted.clamp(0.0, f64::from(top)) as u32 };
    let (south, north, west, east) = circle_box(lat, lon, radius_m, radius);
    loop {
        let (x0, y0) = lonlat_to_tile(north, west, level);
        let (x1, y1) = lonlat_to_tile(south, east.min(179.999999), level);
        let count = (x1 - x0 + 1).max(0) * (y1 - y0 + 1).max(0);
        if count <= MAX_TILES as i64 || level == 0 {
            let mut keys = Vec::new();
            for x in x0..=x1 {
                for y in y0..=y1 {
                    keys.push((level, x as u32, y as u32));
                }
            }
            return (level, keys);
        }
        level -= 1;
    }
}

/// Количество лучей и шагов и настоящий шаг для круга radius_m метров
/// при желаемом шаге cell.
pub fn layout(radius_m: f64, cell: f64) -> (usize, usize, f64) {
    let steps = (radius_m / cell).ceil().max(8.0).min(MAX_STEPS as f64) as usize;
    let step = radius_m / steps as f64;
    let rays = (2.0 * std::f64::consts::PI * radius_m / step).ceil().max(360.0).min(MAX_RAYS as f64) as usize;
    (rays, steps, step)
}

/// Высота глаза и цели и величины тела для [`compute`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    /// Глаз над рельефом, метры.
    pub observer: f64,
    /// Цель над рельефом, метры.
    pub target: f64,
    /// Коэффициент рефракции: [`REFRACTION`] у Земли, 0 у других тел.
    pub refraction: f64,
    /// Радиус тела, метры.
    pub radius: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self { observer: 2.0, target: 0.0, refraction: REFRACTION, radius: EARTH_RADIUS }
    }
}

/// Функция настоящих высот списка точек (широта, долгота), по высоте
/// на точку.
pub type Heights<'a> = &'a dyn Fn(&[(f64, f64)]) -> Vec<f64>;

/// Видимость из точки: visible - лучи × шаги подряд, луч за лучом.
#[derive(Debug, Clone, PartialEq)]
pub struct Viewshed {
    pub ring: Option<Vec<(f64, f64)>>,
    pub lat: f64,
    pub lon: f64,
    pub radius_m: f64,
    /// Шаг расчёта вдоль луча, метры.
    pub step: f64,
    pub rays: usize,
    pub steps: usize,
    pub visible: Vec<bool>,
    pub radio: Option<Vec<u8>>,
    pub crowns: Option<Vec<bool>>,
}

impl Viewshed {
    /// Видимость шагов луча ray, пусто - луча нет.
    pub fn ray(&self, ray: usize) -> &[bool] {
        self.visible.get(ray * self.steps..(ray + 1) * self.steps).unwrap_or(&[])
    }

    /// Доля видимой площади круга. Шаг j - кольцо площадью
    /// пропорционально его радиусу.
    pub fn shares_in_site(&self) -> Option<(f64,f64)> {
        self.ring.as_ref()?;
        let (_, grid) = raster(self, EARTH_RADIUS);
        let mut total = 0;
        let mut seen = 0;
        let mut clear = 0;
        for v in grid {
            if v == 255 { continue; }
            total += 1;
            if v > 0 { seen += 1; }
            if v == 1 || v == 2 { clear += 1; }
        }
        (total > 0).then(|| (f64::from(seen)/f64::from(total), f64::from(clear)/f64::from(total)))
    }

    pub fn share(&self) -> f64 {
        if self.ring.is_some() { return self.shares_in_site().map_or(0.,|s|s.0); }
        let weights: f64 = (1..=self.steps).map(|j| j as f64).sum();
        let seen: f64 = self.visible.iter().enumerate().filter(|(_, v)| **v).map(|(i, _)| (i % self.steps.max(1) + 1) as f64).sum();
        let total = weights * self.rays as f64;
        if total > 0.0 { seen / total } else { 0.0 }
    }

    /// Класс в точке: 255 вне круга, 2 - задета зона Френеля.
    pub fn classes(&self, points: &[(f64, f64)], radius: f64) -> Vec<u8> {
        let (rays, steps) = (self.rays.max(1) as i64, self.steps.max(1) as i64);
        let mask = self.ring.as_ref().map(|r|crate::site::inside(points,r));
        points.iter().enumerate().map(|(i,&(lat, lon))| {
            if mask.as_ref().is_some_and(|m|!m[i]) {return 255;}
            let (dist, az) = distance_bearing(self.lat, self.lon, lat, lon, radius);
            if dist > self.radius_m { return 255; }
            let ray = ((az / 360.0 * rays as f64).round_ties_even() as i64).rem_euclid(rays);
            let index = (dist / self.step).round_ties_even() as i64 - 1;
            if index < 0 { return 1; }
            let k = (ray * steps + index.min(steps - 1)) as usize;
            if self.crowns.as_ref().is_some_and(|s|s[k]) { return 3; }
            self.radio.as_ref().and_then(|r| r.get(k)).copied()
                .unwrap_or_else(|| u8::from(self.visible.get(k).copied().unwrap_or(false)))
        }).collect()
    }

    pub fn at(&self, points: &[(f64, f64)], radius: f64) -> Vec<(bool, bool)> {
        self.classes(points, radius).into_iter().map(|v| (matches!(v, 1..=3), v != 255)).collect()
    }
}

/// Видимость из точки (lat, lon) в круге radius_m метров с желаемым
/// шагом cell. heights - настоящие высоты списка точек (широта,
/// долгота), по высоте на точку. None - радиус круга или тела не
/// положителен, или высот вернулось не столько, сколько точек.
pub fn compute(lat: f64, lon: f64, radius_m: f64, cell: f64, heights: Heights, params: &Params) -> Option<Viewshed> {
    optical(lat, lon, radius_m, cell, heights, params, None)
}

/// Пересечение прямой с пологом отмечаем отдельно от рельефа.
pub fn optical(lat: f64, lon: f64, radius_m: f64, cell: f64, heights: Heights, params: &Params, canopy: Option<(Heights, f64)>) -> Option<Viewshed> {
    optical_with_roofs(lat, lon, radius_m, cell, heights, params, canopy, None)
}

#[allow(clippy::too_many_arguments)]
pub fn optical_with_roofs(lat: f64, lon: f64, radius_m: f64, cell: f64, heights: Heights, params: &Params, canopy: Option<(Heights, f64)>, roofs: Option<&RadioRoofs>) -> Option<Viewshed> {
    let radius = params.radius;
    if !(radius_m.is_finite() && radius_m > 0.0 && radius.is_finite() && radius > 0.0) {
        return None;
    }
    let (rays, steps, step) = layout(radius_m, cell);
    let bearings: Vec<f64> = (0..rays).map(|i| i as f64 * 360.0 / rays as f64).collect();
    let dist: Vec<f64> = (1..=steps).map(|j| j as f64 * step).collect();
    let points = destinations(lat, lon, &bearings, &dist, radius);
    let ground = heights(&points);
    if ground.len() != points.len() {
        return None;
    }
    let eye = *heights(&[(lat, lon)]).first()? + params.observer;
    let bent = 2.0 * radius / (1.0 - params.refraction);
    let trees = canopy.map(|(sample, _)| sample(&points));
    let low = canopy.map_or(0., |(_,c)| c);
    if trees.as_ref().is_some_and(|v|v.len()!=points.len() || v.iter().any(|h| !h.is_finite())) {return None;}
    let mut crowns = trees.as_ref().map(|_|Vec::with_capacity(points.len()));
    let source = if let Some((sample,_))=canopy {
        let h = *sample(&[(lat,lon)]).first()?;
        if !h.is_finite() { return None; }
        h > low && params.observer >= low && params.observer <= h
    } else {false};
    let obstacles = roofs.map(|r| r.heights(&points));
    let buried = roofs.is_some_and(|r| r.heights(&[(lat,lon)])[0] > params.observer);
    let mut visible = Vec::with_capacity(points.len());
    for ray in ground.chunks(steps) {
        // Наибольший угол на рельеф перед точкой, у первой точки впереди
        // ничего нет.
        let mut before = f64::NEG_INFINITY;
        let mut intervals = Vec::new();
        for (h, d) in ray.iter().zip(&dist) {
            let drop = d * d / bent;
            let top = obstacles.as_ref().map_or(0., |r|r[visible.len()]);
            let slope_ground = (h + top - drop - eye) / d;
            let slope_target = (h + params.target - drop - eye) / d;
            if let (Some(mask), Some(t)) = (&mut crowns, &trees) {
                let height = t[visible.len()];
                if height > low {
                    intervals.push(((h + low - drop - eye) / d, (h + height - drop - eye) / d));
                }
                mask.push(slope_target >= before && (source || intervals.iter().any(|&(a,b)| a<=slope_target && slope_target<=b)));
            }
            visible.push(!buried && params.target >= top && slope_target >= before);
            before = before.max(slope_ground);
        }
    }
    Some(Viewshed { lat, lon, radius_m, step, rays, steps, visible, crowns, ring: None, radio: None })
}

/// Тайлы зданий вокруг передатчика. При слишком большой рамке возвращает None.
pub fn radio_building_tiles(lat: f64, lon: f64, reach: f64) -> Option<Vec<(u32, u32, u32)>> {
    let level = crate::buildings::LEVEL;
    let (south, north, west, east) = circle_box(lat, lon, reach, EARTH_RADIUS);
    let (x0, y0) = lonlat_to_tile(north, west, level);
    let (x1, y1) = lonlat_to_tile(south, east, level);
    if (x1 - x0 + 1) * (y1 - y0 + 1) > MAX_TILES as i64 { return None; }
    Some((x0..=x1).flat_map(|x| (y0..=y1).map(move |y| (level, x as u32, y as u32))).collect())
}

/// Растр высот крыш над землёй, по контурам и дворам зданий.
pub struct RadioRoofs {
    lat0: f64,
    lon0: f64,
    dy: f64,
    dx: f64,
    side: usize,
    values: Vec<f64>,
}

impl RadioRoofs {
    pub fn new(lat: f64, lon: f64, reach: f64) -> Self {
        let side = (2.0 * reach).ceil().clamp(1.0, 1024.0) as usize;
        let dy = (2.0 * reach / (EARTH_RADIUS * side as f64)).to_degrees();
        let dx = dy / lat.to_radians().cos().max(1e-6);
        Self { lat0: lat - dy * side as f64 / 2.0, lon0: lon - dx * side as f64 / 2.0,
               dy, dx, side, values: vec![0.0; side * side] }
    }

    /// Растеризация проектного ската по высотам его трёх вершин.
    pub fn triangle(&mut self, points: [(f64, f64, f64); 3]) {
        let p = points.map(|(lat,lon,h)| (
            ((lon-self.lon0+180.).rem_euclid(360.)-180.)/self.dx,
            (lat-self.lat0)/self.dy, h));
        let [(a,b,h),(c,d,i),(e,f,j)] = p;
        let area = (c-a)*(f-b)-(e-a)*(d-b);
        if area.abs()<1e-12 || h.max(i).max(j)<=0. {return;}
        let xmax=(a.max(c).max(e).ceil() as usize).min(self.side);
        let ymax=(b.max(d).max(f).ceil() as usize).min(self.side);
        for row in b.min(d).min(f) as usize..ymax {
            for col in a.min(c).min(e) as usize..xmax {
                let x=col as f64+0.5-a;
                let y=row as f64+0.5-b;
                let u=(x*(f-b)-y*(e-a))/area;
                let v=((c-a)*y-(d-b)*x)/area;
                if u>=0. && v>=0. && u+v<=1. {
                    let z=&mut self.values[row*self.side+col];
                    *z=z.max(h+u*(i-h)+v*(j-h));
                }
            }
        }
    }

    pub fn wall(&mut self, a:(f64,f64), b:(f64,f64), h:f64) {
        let dx=(b.1-a.1)/self.dx;
        let dy=(b.0-a.0)/self.dy;
        let n=((2.*dx.abs().max(dy.abs())).ceil() as usize).clamp(1,self.side*8);
        for k in 0..=n {
            let t=k as f64/n as f64;
            let x=(a.1-self.lon0)/self.dx+t*dx;
            let y=(a.0-self.lat0)/self.dy+t*dy;
            if x>=0. && y>=0. && x<self.side as f64 && y<self.side as f64 {
                let v=&mut self.values[y as usize*self.side+x as usize];
                *v=v.max(h);
            }
        }
    }

    pub fn add(&mut self, fp: &crate::buildings::Footprint) {
        let mut outlines = vec![Vec::new(); fp.height.len()];
        let mut visited = vec![false; fp.latlon.len()];
        for k in 0..fp.latlon.len() {
            if visited[k] { continue; }
            let mut ring = Vec::new();
            let mut i = k;
            while !visited[i] {
                visited[i] = true;
                let [lat, lon] = fp.latlon[i];
                ring.push(((lat - self.lat0) / self.dy, (lon - self.lon0) / self.dx));
                i = fp.next[i];
            }
            outlines[fp.owner[k]].push(ring);
        }
        for (rings, h) in outlines.iter().zip(&fp.height) {
            let Some(outer) = rings.first() else { continue; };
            let [y0, x0, y1, x1] = outer.iter().fold(
                [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY],
                |[y0,x0,y1,x1], &(y,x)| [y0.min(y),x0.min(x),y1.max(y),x1.max(x)]);
            let start = |v: f64| (v.floor() as usize).min(self.side);
            let end = |v: f64| (v.ceil() as usize).min(self.side);
            for row in start(y0)..end(y1) {
                for col in start(x0)..end(x1) {
                    let (y, x) = (row as f64 + 0.5, col as f64 + 0.5);
                    let inside = rings.iter().fold(false, |inside, ring|
                        ring.iter().zip(ring.iter().cycle().skip(1)).fold(inside, |hit, (&(a,b), &(c,d))|
                            hit ^ ((a > y) != (c > y) && x < b + (y-a)*(d-b)/(c-a))));
                    if inside {
                        let value = &mut self.values[row * self.side + col];
                        *value = value.max(*h);
                    }
                }
            }
        }
    }

    pub fn heights(&self, points: &[(f64, f64)]) -> Vec<f64> {
        points.iter().map(|&(lat, lon)| {
            let y = (lat - self.lat0) / self.dy;
            let x = (lon - self.lon0) / self.dx;
            if x >= 0.0 && y >= 0.0 && x < self.side as f64 && y < self.side as f64 {
                self.values[y as usize * self.side + x as usize]
            } else { 0.0 }
        }).collect()
    }
}

/// Радиовидимость с просветом 60 % первой зоны Френеля.
pub fn compute_radio(lat: f64, lon: f64, reach: f64, heights: Heights, roofs: Option<Heights>, params: &Params, mhz: f64) -> Option<Viewshed> {
    radio_with_canopy(lat, lon, reach, heights, roofs, params, mhz, None)
}

/// Кроны проверяются отдельно от препятствий с известным основанием.
#[allow(clippy::too_many_arguments)]
pub fn radio_with_canopy(lat: f64, lon: f64, reach: f64, heights: Heights, roofs: Option<Heights>, params: &Params, mhz: f64, canopy: Option<(Heights, f64)>) -> Option<Viewshed> {
    if !(reach.is_finite() && reach > 0.0 && params.radius.is_finite() && params.radius > 0.0 && mhz.is_finite() && mhz > 0.0) {
        return None;
    }
    let (rays, steps, step) = layout(reach, reach / RADIO_STEPS as f64);
    let bearings: Vec<_> = (0..rays).map(|i| i as f64 * 360.0 / rays as f64).collect();
    let dist: Vec<_> = (1..=steps).map(|i| step * i as f64).collect();
    let points = destinations(lat, lon, &bearings, &dist, params.radius);
    let ground = heights(&points);
    let trees = canopy.map(|(sample, _)| sample(&points));
    let low = canopy.map_or(0.0, |(_, h)| h);
    if trees.as_ref().is_some_and(|t| t.len() != points.len() || t.iter().any(|v| !v.is_finite())) { return None; }
    let at_source = if let Some((sample, _)) = canopy {
        let h = *sample(&[(lat, lon)]).first()?;
        if !h.is_finite() { return None; }
        h > low && params.observer >= low && params.observer <= h
    } else { false };
    let building = roofs.map(|sample| sample(&points));
    if ground.len() != points.len() || building.as_ref().is_some_and(|r| r.len() != points.len()) { return None; }
    let eye = heights(&[(lat, lon)]).first()? + params.observer;
    let buried = roofs.and_then(|r| r(&[(lat, lon)]).first().copied()).is_some_and(|h| h > params.observer);
    let bend = 2.0 * params.radius / (1.0 - params.refraction);
    let wave = 0.36 * LIGHT_MHZ / mhz;
    let mut top = Vec::with_capacity(ground.len());
    let mut ends = Vec::with_capacity(ground.len());
    let mut classes = Vec::with_capacity(ground.len());
    for ray in 0..rays {
        let mut skyline = f64::NEG_INFINITY;
        for (i, &d) in dist.iter().enumerate() {
            let idx = ray * steps + i;
            let g = ground[idx];
            let obstruction = g + building.as_ref().map_or(0.0, |r| r[idx]);
            let correction = eye + d * d / bend;
            let slope = (g + params.target - correction) / d;
            top.push(obstruction - correction);
            ends.push(slope);
            classes.push(u8::from(!buried && obstruction <= g + params.target && slope >= skyline));
            if classes[idx] == 1 && (at_source || trees.as_ref().is_some_and(|t| t[idx] > low && params.target >= low && params.target <= t[idx])) {
                classes[idx] = 3;
            }
            skyline = skyline.max(top[idx] / d);
        }
    }
    let angle = std::f64::consts::TAU / rays as f64;
    for (i, &d) in dist.iter().enumerate().take(steps - 1) {
        let max_cross = (wave * d.min(reach / 4.0)).sqrt();
        let limit = ((max_cross / d).min(1.0).asin() / angle).ceil().min((rays / 4) as f64) as isize;
        for offset in -limit..=limit {
            let turn = offset as f64 * angle;
            let along = d * turn.cos();
            if along <= 0.0 { continue; }
            let cross2 = (d * turn.sin()).powi(2);
            for (j, &distance) in dist.iter().enumerate().skip(i + 1) {
                let squared = wave * along * (1.0 - along / distance) - cross2;
                if squared <= 0.0 { continue; }
                let vertical = squared.sqrt();
                for ray in 0..rays {
                    let k = ray * steps + j;
                    let obstacle = (ray as isize - offset).rem_euclid(rays as isize) as usize * steps + i;
                    if matches!(classes[k], 1 | 3) && ends[k] * along < top[obstacle] + vertical {
                        classes[k] = 2;
                    } else if classes[k] == 1 && let Some(t) = &trees && t[obstacle] > low {
                        let center = ends[k] * along + eye + d * d / bend - ground[obstacle];
                        if center + vertical >= low && center - vertical <= t[obstacle] {
                            classes[k] = 3;
                        }
                    }
                }
            }
        }
    }
    let visible = classes.iter().map(|&c| c != 0).collect();
    Some(Viewshed { lat, lon, radius_m: reach, step, rays, steps, visible, crowns: None, ring: None, radio: Some(classes) })
}

/// Видимость сеткой широт и долгот для GeoTIFF, `raster` модуля: байты -
/// 1 видно, 0 скрыто, 255 вне круга, строки с севера. Шаг - шаг расчёта.
pub fn raster(result: &Viewshed, radius: f64) -> (crate::geotiff::LatLonGrid, Vec<u8>) {
    let (south, north, west, east) = circle_box(result.lat, result.lon, result.radius_m, radius);
    let dlat = (result.step / radius).to_degrees();
    let dlon = dlat / result.lat.to_radians().cos().max(0.01);
    let rows = ((north - south) / dlat).ceil().max(1.0) as usize;
    let cols = ((east - west) / dlon).ceil().max(1.0) as usize;
    let grid = crate::geotiff::LatLonGrid { north: north - 0.5 * dlat, west: west + 0.5 * dlon, dlat, dlon, cols, rows };
    let points: Vec<(f64, f64)> = (0..rows).flat_map(|r| (0..cols).map(move |c| (grid.north - r as f64 * dlat, grid.west + c as f64 * dlon))).collect();
    let values = result.classes(&points, radius);
    (grid, values)
}

/// Картинка тайла: видимое зелёное, скрытое красное, вне круга
/// прозрачно. RGBA с премноженной альфой, пиксель на точку points.
pub fn tile_rgba(viewshed: &Viewshed, points: &[(f64, f64)], radius: f64) -> Vec<[u8; 4]> {
    let alpha = (OPACITY * 255.0).round() as u8;
    let paint = |rgb: [u8; 3]| {
        let c = |v: u8| (f64::from(v) * OPACITY).round_ties_even() as u8;
        [c(rgb[0]), c(rgb[1]), c(rgb[2]), alpha]
    };
    viewshed
        .classes(points, radius)
        .into_iter()
        .map(|value| match value {
            0 => paint(HIDDEN),
            1 => paint(VISIBLE),
            2 => paint(FRESNEL),
            3 => paint(CANOPY),
            _ => [0; 4],
        })
        .collect()
}

#[cfg(test)]
#[test]
fn design_changes_visibility() -> Result<(), &'static str> {
    let terrain=|p:&[(f64,f64)]| vec![0.;p.len()];
    let params=Params{observer:10.,target:2.,..Params::default()};
    let mut grid=RadioRoofs::new(0.,0.,200.);
    grid.triangle([(0.0004,-0.0006,30.),(0.0004,0.0006,30.),(0.0009,0.,45.)]);
    let tops=|p:&[(f64,f64)]|grid.heights(p);
    let before=optical(0.,0.,200.,2.,&terrain,&params,None).ok_or("before")?;
    let after=optical_with_roofs(0.,0.,200.,2.,&terrain,&params,None,Some(&grid)).ok_or("after")?;
    assert!(after.share()<before.share());
    let radio=|roofs|compute_radio(0.,0.,200.,&terrain,roofs,&params,2400.).ok_or("radio");
    assert!(radio(Some(&tops))?.share()<radio(None)?.share());
    Ok(())
}

#[cfg(test)]
#[test]
fn proposed_height_adds_obstacles_without_demolishing_existing_ones() {
    let mut grid = RadioRoofs::new(0., 0., 200.);
    for (z, expected) in [(15., 15.), (9., 15.), (20., 20.)] {
        grid.triangle([(-0.001, -0.001, z), (-0.001, 0.001, z), (0.001, 0., z)]);
        assert!((grid.heights(&[(0., 0.)])[0] - expected).abs() < 1e-5);
    }
}
