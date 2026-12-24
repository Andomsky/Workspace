//! Основа лица по частям. Нос от одного народа и глаза от другого должны жить на одном лице,
//! поэтому граница между частями широкая: соседние места подстраиваются, как у настоящего метиса.

use crate::shape::head_share;
use genofond_core::{Part, Person};
use glam::Vec3;
use std::collections::HashMap;

/// Где на нейтральном лице находится часть: центр и насколько далеко тянется её влияние.
const PLACES: [(Part, [f32; 3], [f32; 3]); 5] = [
    (Part::Eyes, [0.29, 7.38, 1.20], [0.27, 0.17, 0.40]),
    (Part::Brows, [0.27, 7.64, 1.32], [0.44, 0.15, 0.40]),
    (Part::Nose, [0.00, 7.10, 1.48], [0.24, 0.31, 0.42]),
    (Part::Mouth, [0.00, 6.72, 1.42], [0.32, 0.20, 0.42]),
    (Part::Ears, [0.86, 7.18, 0.38], [0.17, 0.36, 0.30]),
];
/// Доля основы всего лица в каждой точке головы: она связывает части между собой.
const COMMON: f32 = 0.22;

/// Сдвиг и растяжение головы целиком внутри формы народа.
struct Frame {
    shift: Vec3,
    stretch: Vec3,
    centre: Vec3,
}

pub struct Blend {
    /// Доли частей в порядке `Part::WITH_BASE`. На теле вся доля у телосложения.
    weights: Vec<[f32; 7]>,
    head: Vec<f32>,
    frames: HashMap<String, Frame>,
}

impl Blend {
    pub fn new(rest: &[Vec3], bone: &[[u8; 4]], weight: &[[u8; 4]], head_bone: usize, shapes: &HashMap<String, Vec<Vec3>>) -> Blend {
        let smooth = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        let head: Vec<f32> = (0..rest.len())
            .map(|i| smooth(5.85, 6.35, rest[i].y) * smooth(1.6, 1.2, rest[i].x.abs()))
            .collect();
        let weights = rest.iter().zip(&head).map(|(p, h)| {
            let p = Vec3::new(p.x.abs(), p.y, p.z);
            let mut w = [0.0; 7];
            for (part, centre, reach) in PLACES {
                let d = ((p - Vec3::from(centre)) / Vec3::from(reach)).length();
                w[index(part)] = (-d * d * 0.9).exp();
            }
            w[index(Part::Face)] = COMMON;
            let sum: f32 = w.iter().sum();
            w.iter_mut().for_each(|v| *v *= h / sum);
            w[index(Part::Body)] = 1.0 - h;
            w
        }).collect();
        // Народы отличаются и ростом, поэтому голова внутри формы сдвинута целиком. Отделяем это от черт лица.
        let ids: Vec<usize> = (0..rest.len()).filter(|&i| rest[i].y > 6.4 && head_share(bone, weight, i, head_bone) > 0.9).collect();
        let centre = ids.iter().map(|&i| rest[i]).sum::<Vec3>() / ids.len() as f32;
        let frames = shapes.iter().filter(|(name, _)| name.starts_with("african") || name.starts_with("asian")).map(|(name, shape)| {
            let shift = ids.iter().map(|&i| shape[i]).sum::<Vec3>() / ids.len() as f32;
            let (top, bottom) = ids.iter().fold((Vec3::ZERO, Vec3::ZERO), |(t, b), &i| {
                let d = rest[i] - centre;
                (t + d * (shape[i] - shift), b + d * d)
            });
            (name.clone(), Frame { shift, stretch: top / bottom, centre })
        }).collect();
        Blend { weights, head, frames }
    }

    /// Прибавляет к точкам форму народа `kind` с долями по частям. `k` это сила пола и возраста.
    pub fn add(&self, points: &mut [Vec3], rest: &[Vec3], name: &str, shape: &[Vec3], shares: &[f32; 7], k: f32) {
        let (body, face) = (shares[index(Part::Body)], shares[index(Part::Face)]);
        if shares.iter().all(|s| (s - body).abs() < 1e-4) {
            if (body * k).abs() > 1e-4 {
                points.iter_mut().zip(shape).for_each(|(p, d)| *p += *d * body * k);
            }
            return;
        }
        let f = &self.frames[name];
        for (i, p) in points.iter_mut().enumerate() {
            let h = self.head[i];
            if h < 1e-3 {
                *p += shape[i] * body * k;
                continue;
            }
            // Доля своей части вместе с соседними.
            let local: f32 = self.weights[i].iter().zip(shares).take(6).map(|(w, s)| w * s).sum::<f32>() / h;
            let stretch = f.stretch * (rest[i] - f.centre);
            let own = shape[i] - f.shift - stretch;
            *p += (shape[i] * body * (1.0 - h) + (f.shift * body + stretch * face + own * local) * h) * k;
        }
    }
}

/// Доли одного народа по частям: негроидная или монголоидная минус европеоидная.
pub fn shares(p: &Person, people: usize) -> [f32; 7] {
    Part::WITH_BASE.map(|part| {
        let base = p.base(part);
        base[people] - base[2]
    })
}

fn index(part: Part) -> usize {
    Part::WITH_BASE.iter().position(|p| *p == part).expect("у части есть основа")
}
