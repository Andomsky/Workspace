//! Волосы. В данных модели от причёски лежат только линии прядей: место, нормаль, ширина и тень.
//! Здесь из них собираются ленты и жгуты, когда причёску выбрали. Прядь это выпуклая лента с острым
//! концом, по три точки в ряд; коса и дреды это жгуты. Ёжик и афро хранятся готовой поверхностью.

use crate::roots::{Baldness, Roots};
use glam::{Vec2, Vec3};
use std::collections::HashMap;

/// Пиксель рисунка волос, 4 мм. То же число в инструменты/модель/hair.py.
const PIXEL: f32 = 0.04;

/// Точка причёски: где она у нейтрального человека и за какие точки тела держится.
#[derive(Clone)]
pub struct HairPoint {
    pub rest: Vec3,
    pub near: [u16; 4],
    pub pull: [f32; 4],
    /// Насколько точно повторяет кожу: 1 у корней, 0 на концах длинных прядей.
    pub follow: f32,
    /// Вектор от кожи, для густоты.
    pub out: Vec3,
    pub tangent: Vec3,
    /// Доля от корня, оттенок пряди, тень в складках, доля движения вместе с головой.
    pub look: [u8; 4],
    /// Место на развёртке пряди в пикселях: поперёк и вдоль. У ёжика и афро развёртки нет, там нули.
    pub uv: Vec2,
}

#[derive(Clone)]
pub struct Hair {
    pub points: Vec<HairPoint>,
    pub triangles: Vec<u16>,
    /// Сколько углов треугольников набралось к концу каждой пряди. Первые `firm` прядей рисуем всегда.
    pub ends: Vec<u32>,
    pub firm: usize,
}

impl Hair {
    /// Сколько углов рисовать, если волос только такая доля: пряди в данных лежат вперемешку.
    pub fn corners(&self, share: f32) -> u32 {
        let loose = self.ends.len().saturating_sub(self.firm + 1);
        let last = self.firm + (loose as f32 * share.clamp(0.0, 1.0)).round() as usize;
        self.ends.get(last).copied().unwrap_or(self.triangles.len() as u32)
    }
}

/// Одна причёска в сжатом виде: какие у неё пряди и облака.
pub struct Cut {
    pub strands: std::ops::Range<usize>,
    pub cloud: std::ops::Range<usize>,
    pub corners: std::ops::Range<usize>,
    /// Сколько первых прядей это сама причёска: коса, пучок, хвост.
    pub firm: usize,
    /// Держатся ли они прямо за кожу, как косички и дреды: такие на лысине не растут.
    pub rooted: Rooted,
    /// Карта мест, где растут волосы, и насколько закрашена кожа: у причёски вокруг них (щетина), у бороды под ними.
    pub map: usize,
    pub shade: f32,
}

/// За что держится сама причёска. Коса, пучок и хвост собраны со всей головы и остаются и у лысого. Косички вдоль
/// головы (`Along`) начинаются там, где волосы ещё есть, а дреды и отдельные косы (`Single`) выпадают целиком.
#[derive(Clone, Copy, PartialEq)]
pub enum Rooted {
    Gathered,
    Along,
    Single,
}

impl Rooted {
    pub fn of(style: &str) -> Rooted {
        match style {
            "cornrows" | "fulani" => Rooted::Along,
            "suku" | "knots" | "boxbraids" | "locs" | "longlocs" | "warrior" => Rooted::Single,
            _ => Rooted::Gathered,
        }
    }
}

/// Выше этого начинается пучок на макушке: он держится не за кожу под собой.
const BUN: f32 = 8.47;

impl Cut {
    /// Одна краска на коже, без прядей: бритая голова или щетина.
    pub fn is_bare(&self) -> bool {
        self.strands.is_empty() && self.cloud.is_empty()
    }
}

/// Все причёски, бороды и усы.
pub struct Salon {
    pub hair: HashMap<String, Cut>,
    pub beards: HashMap<String, Cut>,
    pub moustaches: HashMap<String, Cut>,
    pub roots: Roots,
    /// Сколько рядов, сколько сторон у жгута (0 у ленты), оттенок и выпуклость; первый ряд пряди.
    pub strands: Vec<([u8; 4], usize)>,
    pub rest: Vec<Vec3>,
    pub up: Vec<Vec3>,
    /// Ширина и тень в каждом ряду.
    pub look: Vec<[u8; 2]>,
    pub cloud: Vec<(Vec3, [u8; 2])>,
    pub cloud_triangles: Vec<u16>,
    /// За какие точки кожи и туники можно держаться.
    pub skin: Vec<u16>,
}

impl Salon {
    /// Собирает причёску. `rest` это нейтральный человек, `curl` завиток его волос, 0..1.
    /// Прядей, у которых корни на лысине, уже нет. Коса и пучок остаются: их собрали из того, что есть (`Rooted`).
    pub fn weave(&self, cut: &Cut, rest: &[Vec3], curl: f32, bald: Baldness) -> Hair {
        let mut out = Hair { points: vec![], triangles: self.cloud_triangles[cut.corners.clone()].to_vec(), ends: vec![], firm: cut.firm };
        let points: Vec<Vec3> = self.cloud[cut.cloud.clone()].iter().map(|c| c.0).collect();
        let normals = crate::shape::normals(&points, &self.cloud_triangles[cut.corners.clone()]);
        for (i, (p, [shade, ao])) in self.cloud[cut.cloud.clone()].iter().enumerate() {
            let hold = self.hold(rest, *p);
            // Направления у облака нет, берём вниз по голове: от него зависит только блик.
            let tangent = normals[i].cross((*p - Vec3::new(0.0, 8.38, 0.10)).cross(normals[i])).normalize_or(Vec3::NEG_Y);
            // Где волос не осталось, облако уходит под кожу. Чуть раньше, чем кончаются корни: край
            // лысины рисует кожа, а не крупные треугольники облака.
            let sunk = 1.0 - ((bald.kept(*p) - 0.35) / 0.60).clamp(0.0, 1.0);
            out.points.push(HairPoint { rest: *p - (*p - rest[hold.near[0] as usize]) * sunk - crate::roots::way(*p) * 0.06 * sunk, tangent, look: [102, *shade, *ao, steady(*p)], uv: Vec2::ZERO, ..hold });
        }
        out.ends.push(out.triangles.len() as u32);
        // Женщины не лысеют, у них волосы только редеют: косичек от этого меньше не становится.
        let bare = Baldness(genofond_core::Balding { thin: 0.0, ..bald.0 });
        for (k, ([rows, sides, shade, arch], first)) in self.strands[cut.strands.clone()].iter().enumerate() {
            // Тугие кудри пышнее прямых волос, поэтому прядей им нужно на четверть меньше.
            let dice = (k as f32 * 0.618_034).fract();
            let bushy = *sides == 0 && dice > 1.0 - 0.25 * curl;
            let mut line = *first..first + *rows as usize;
            if k < cut.firm && self.rest[*first].y < BUN {
                match cut.rooted {
                    Rooted::Gathered => {}
                    Rooted::Single => if bare.kept(self.rest[*first]) < 0.5 { line.end = line.start },
                    Rooted::Along => line.start = line.clone().find(|r| bare.kept(self.rest[*r]) > 0.5).unwrap_or(line.end),
                }
            }
            if line.len() > 3 && (k < cut.firm || !bushy && bald.kept(self.rest[*first]) > dice.max(0.4)) {
                self.strand(&mut out, rest, line, *sides as usize, *shade, *arch as f32 / 200.0, (k * 16 % 4000 + 8) as f32, curl);
            }
            out.ends.push(out.triangles.len() as u32);
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn strand(&self, out: &mut Hair, skin: &[Vec3], rows: std::ops::Range<usize>, sides: usize, shade: u8, arch: f32, column: f32, curl: f32) {
        let raw: Vec<Row> = rows.map(|r| Row { place: self.rest[r], up: self.up[r], width: self.look[r][0] as f32 / 400.0, ao: self.look[r][1] as f32 }).collect();
        // Стянутые пряди (1) гладкие при любом завитке, вьются только свободные (0).
        let rows = match sides {
            0 if curl > 0.02 => curled(&smoothed(&raw), curl, column),
            0 | 1 => smoothed(&raw),
            _ => raw,
        };
        let (line, n): (Vec<Vec3>, usize) = (rows.iter().map(|r| r.place).collect(), rows.len());
        let first = out.points.len() as u16;
        let ribbon = sides < 2;
        let across = if ribbon { 3 } else { sides + 1 };
        // Края ленты темнее хребта, между прядями видна тень. У плоских волосков бороды она слабее.
        let edge = 1.0 - 1.27 * arch.min(0.32);
        let whole: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>().max(1e-4);
        let mut gone = 0.0;
        for r in 0..n {
            if r > 0 {
                gone += line[r - 1].distance(line[r]);
            }
            let tangent = (line[(r + 1).min(n - 1)] - line[r.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
            let side = tangent.cross(rows[r].up).normalize_or(Vec3::X);
            let up = side.cross(tangent);
            let (half, ao) = (rows[r].width / 2.0, rows[r].ao);
            let mut hold = self.hold(skin, line[r]);
            if ribbon {
                hold.out = rows[r].up * hold.out.dot(rows[r].up).max(0.0);        // густота поднимает прядь ровно вверх
            }
            let share = (gone / whole * 255.0) as u8;
            for k in 0..across {
                let (shift, u, dark) = if ribbon {
                    let x = k as f32 - 1.0;                              // -1 левый край, 0 хребет, 1 правый
                    (side * x * half + up * half * arch * (1.0 - 2.0 * x.abs()), x * half / PIXEL, if x == 0.0 { 1.0 } else { edge })
                } else {
                    let a = k as f32 * std::f32::consts::TAU / sides as f32;
                    ((up * a.cos() + tangent.cross(up) * a.sin()) * half, a * half / PIXEL, 1.0)
                };
                out.points.push(HairPoint {
                    rest: line[r] + shift, tangent, look: [share, shade, (ao * dark) as u8, steady(line[r])],
                    uv: Vec2::new(column + u, 1.0 + gone / PIXEL), ..hold.clone()
                });
            }
        }
        for r in 0..n as u16 - 1 {
            for k in 0..across as u16 - 1 {
                let (a, b) = (first + r * across as u16 + k, first + (r + 1) * across as u16 + k);
                out.triangles.extend(if ribbon { [a, a + 1, b + 1, a, b + 1, b] } else { [a, b + 1, b, a, a + 1, b + 1] });
            }
        }
    }

    /// Привязывает место к четырём ближайшим точкам кожи.
    fn hold(&self, skin: &[Vec3], p: Vec3) -> HairPoint {
        let mut best = [(f32::MAX, 0u16); 4];
        for &i in &self.skin {
            let d = skin[i as usize].distance_squared(p);
            if d < best[3].0 {
                best[3] = (d, i);
                best.sort_by(|a, b| a.0.total_cmp(&b.0));
            }
        }
        let far = best.map(|b| b.0.sqrt());
        let weight = far.map(|d| 1.0 / (d + 0.02).powi(2));
        let sum: f32 = weight.iter().sum();
        let from = p - skin[best[0].1 as usize];
        HairPoint {
            rest: p, near: best.map(|b| b.1), pull: weight.map(|w| w / sum), follow: (1.15 - far[0] / 0.9).clamp(0.0, 1.0),
            out: from.clamp_length_max(0.35), tangent: Vec3::NEG_Y, look: [0; 4], uv: Vec2::ZERO,
        }
    }
}

/// Ряд пряди: место, нормаль, ширина и тень.
#[derive(Clone, Copy)]
struct Row {
    place: Vec3,
    up: Vec3,
    width: f32,
    ao: f32,
}

/// Где прядь круто поворачивает, вставляет между рядами ещё один, на плавной кривой через соседей:
/// кудри и волны выходят круглыми, а прямые пряди остаются простыми.
fn smoothed(rows: &[Row]) -> Vec<Row> {
    let n = rows.len();
    let step = |r: usize| (rows[r + 1].place - rows[r].place).normalize_or_zero();
    let turns = |r: usize| r > 0 && r + 1 < n && step(r - 1).dot(step(r)) < 0.94;     // круче 20°
    let mut out = vec![rows[0]];
    for r in 0..n - 1 {
        if turns(r) || turns(r + 1) {
            let (a, b) = (rows[r], rows[r + 1]);
            let (before, after) = (rows[r.saturating_sub(1)].place, rows[(r + 2).min(n - 1)].place);
            out.push(Row { place: (9.0 * (a.place + b.place) - before - after) / 16.0, up: (a.up + b.up).normalize_or(a.up), width: (a.width + b.width) / 2.0, ao: (a.ao + b.ao) / 2.0 });
        }
        out.push(rows[r + 1]);
    }
    out
}

/// Завиток: прядь идёт волной, а чем он туже, тем больше похожа на штопор. Кудри, которые
/// уложены в самой причёске, не трогаем.
fn curled(rows: &[Row], curl: f32, seed: f32) -> Vec<Row> {
    let steps: Vec<f32> = rows.windows(2).map(|w| w[0].place.distance(w[1].place)).collect();
    let whole = steps.iter().sum::<f32>().max(1e-4);
    let bent = rows.windows(3).filter(|w| (w[1].place - w[0].place).normalize_or_zero().dot((w[2].place - w[1].place).normalize_or_zero()) < 0.94).count();
    if bent * 3 > rows.len() {
        return rows.to_vec();
    }
    let wave = (0.80 - 0.42 * curl).min(whole * 0.6);
    let n = ((whole / wave * 6.0) as usize + 1).clamp(rows.len(), rows.len().max(44));
    let size = (0.010 + 0.062 * curl.powf(0.65)).min(whole * 0.12);
    let smooth = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let helix = smooth(0.35, 0.80, curl);
    let (mut k, mut start) = (0, 0.0);
    (0..n).map(|r| {
        let t = r as f32 / (n - 1) as f32;
        while k + 2 < rows.len() && start + steps[k] < t * whole {
            start += steps[k];
            k += 1;
        }
        let f = ((t * whole - start) / steps[k].max(1e-6)).clamp(0.0, 1.0);
        let (a, b) = (&rows[k], &rows[k + 1]);
        let up = a.up.lerp(b.up, f).normalize_or(a.up);
        let side = (b.place - a.place).cross(up).normalize_or(Vec3::X);
        let turn = seed * 2.4 + t * whole / wave * std::f32::consts::TAU;
        let grown = size * smooth(0.02, 0.30, t);                       // у корня волосы прямые
        Row {
            place: a.place.lerp(b.place, f) + (side * turn.sin() + up * helix * 0.8 * (1.0 + turn.cos())) * grown,
            up, width: a.width + (b.width - a.width) * f, ao: a.ao + (b.ao - a.ao) * f,
        }
    }).collect()
}

/// Оставляет точки не ближе `gap` друг к другу: волосам не нужна каждая точка века и ноздри.
pub fn thinned(points: &[Vec3], from: Vec<u16>, gap: f32) -> Vec<u16> {
    let mut kept: Vec<u16> = vec![];
    for i in from {
        if kept.iter().all(|&k| points[k as usize].distance_squared(points[i as usize]) > gap * gap) {
            kept.push(i);
        }
    }
    kept
}

/// Ниже шеи волосы держатся уже не за голову, а за спину.
fn steady(p: Vec3) -> u8 {
    (((p.y - 5.5) / 1.1).clamp(0.0, 1.0) * 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;

    /// Причёска не закрывает глаза и рот, как бы сильно волосы ни вились. Кончики усов рот задеть могут.
    #[test]
    fn hair_leaves_the_face_open() {
        let m = Model::load();
        for (kind, set) in [("причёска", &m.salon.hair), ("борода", &m.salon.beards), ("усы", &m.salon.moustaches)] {
            for (name, cut) in set {
                for curl in [0.0, 0.5, 1.0] {
                    let hair = m.salon.weave(cut, &m.rest, curl, Baldness::default());
                    let over = |x: f32, y: f32, a: f32, b: f32| hair.points.iter().filter(|p| p.rest.z > 1.0 && ((p.rest.x.abs() - x) / a).powi(2) + ((p.rest.y - y) / b).powi(2) < 1.0).count();
                    assert!(over(0.289, 7.392, 0.13, 0.07) == 0, "{kind} {name}, завиток {curl}: перед глазами {} точек", over(0.289, 7.392, 0.13, 0.07));
                    let mouth = over(0.0, 6.70, 0.16, 0.03);
                    if mouth > 0 { println!("{kind} {name}, завиток {curl}: перед ртом {mouth} точек из {}", hair.points.len()); }
                    assert!(mouth <= 30, "{kind} {name}, завиток {curl}: перед ртом {mouth} точек");
                }
            }
        }
    }

    /// Чем туже завиток, тем извилистее свободные пряди, а стянутые остаются гладкими.
    #[test]
    fn curl_bends_loose_strands_only() {
        let m = Model::load();
        let path = |name: &str, curl: f32| -> f32 {
            let h = m.salon.weave(&m.salon.hair[name], &m.rest, curl, Baldness::default());
            // На одну прядь: у тугих кудрей самих прядей меньше.
            let drawn = h.ends.windows(2).filter(|w| w[1] > w[0]).count() as f32;
            h.points.windows(4).filter(|w| w[3].uv.y > w[0].uv.y).map(|w| w[0].tangent.angle_between(w[3].tangent)).sum::<f32>() / drawn
        };
        for name in ["long", "crop", "bob", "shoulder"] {
            let steps = [0.0, 0.25, 0.5, 0.75, 1.0].map(|c| path(name, c));
            assert!(steps.windows(2).all(|w| w[1] > w[0]) && steps[4] > 3.0 * steps[0], "{name}: {steps:?}");
        }
        let still = path("bun", 1.0) / path("bun", 0.0);
        assert!(still < 1.35, "пучок от завитка меняется в {still:.2} раза");
    }

    /// Лысеет любая причёска: косички и дреды на темени выпадают, а пучок, собранный со всей головы, остаётся.
    #[test]
    fn braids_on_the_scalp_fall_out_too() {
        let m = Model::load();
        let bald = Baldness(genofond_core::Balding { front: 1.0, crown: 1.0, thin: 0.0 });
        let corners = |name: &str, bald: Baldness| m.salon.weave(&m.salon.hair[name], &m.rest, 0.0, bald).triangles.len() as f32;
        for name in m.salon.hair.keys().filter(|name| Rooted::of(name) != Rooted::Gathered) {
            let left = corners(name, bald) / corners(name, Baldness::default());
            assert!((0.05..0.90).contains(&left), "{name}: осталось {left:.2}");
            let thin = Baldness(genofond_core::Balding { front: 0.0, crown: 0.0, thin: 1.0 });
            assert_eq!(corners(name, thin), corners(name, Baldness::default()), "{name}: у женщин косичек не меньше");
        }
        let crown = m.salon.weave(&m.salon.hair["topknot"], &m.rest, 0.0, bald);
        assert!(crown.points.iter().any(|p| p.rest.y > 8.55), "пучок на макушке остаётся");
    }
}
