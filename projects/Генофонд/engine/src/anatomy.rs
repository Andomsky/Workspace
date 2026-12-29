//! Что видно под кожей туловища. Кожа обтягивает скелет и мышцы, а жир их прячет: чем толще его слой над костью, тем
//! она незаметнее. Сам рельеф (рёбра, ключицы, лопатки, кубики) лежит картой в данных модели, её рисует
//! `инструменты/модель/anatomy.py`. Здесь считаем, насколько она видна в каждой точке этого человека.

use crate::model::Model;
use crate::shape::trained;
use genofond_core::{Aging, Person, Sex, training};
use glam::Vec3;

/// Предел обоих чисел: в вершине на каждое один байт.
pub const MOST: f32 = 2.5;

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Толщина жира под кожей туловища, в сантиметрах; на руках, ногах и голове ноль. `thin`: доля формы «худой», `gained`:
/// куда и на сколько сдвинул кожу лишний жир.
pub fn padding(model: &Model, p: &Person, thin: f32, gained: &[Vec3]) -> Vec<f32> {
    let sex = (p.sex == Sex::Female) as usize;
    let old = Aging::of(p).shrink.min(1.0);
    model.under.iter().zip(gained).zip(&model.rest_normals).map(|((under, gained), out)| {
        if under[2] == 0 {
            return 0.0;
        }
        (under[sex] as f32 / 50.0 * (1.0 - 1.16 * thin) * (1.0 - 0.35 * old) + 10.0 * gained.dot(*out).max(0.0)).max(0.06)
    }).collect()
}

/// Насколько видны кости и мышцы в каждой точке под таким слоем жира.
pub fn seen(model: &Model, p: &Person, fat: &[f32]) -> Vec<[f32; 2]> {
    // Силу мышц видно с юности, рёбра у детей мягче и спрятаны глубже.
    let (grown, child) = (ramp(13.0, 19.0, p.age), 0.45 + 0.55 * ramp(8.0, 17.0, p.age));
    let (own, shift) = ((p.muscle - 50.0) / 50.0, training::shift(p));
    let old = Aging::of(p).shrink.min(1.0);
    model.under.iter().zip(fat).enumerate().map(|(i, (under, fat))| {
        let share = under[2] as f32 / 255.0;
        if share == 0.0 {
            return [0.0; 2];
        }
        let strong = (own + trained(model, &shift, i)).clamp(-1.0, 1.35);
        let strong = if strong < 0.0 { 1.0 + 0.45 * strong } else { 1.0 + 1.1 * strong };
        let bones = (-(fat / 0.40).powf(1.4)).exp() * child;
        let muscles = (-(fat / 1.25).powf(1.5)).exp() * strong * grown * (1.0 - 0.45 * old);
        [bones * share, muscles * share]
    }).collect()
}
