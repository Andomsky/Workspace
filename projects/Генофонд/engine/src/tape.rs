//! Портновский сантиметр: мерит стоящего человека так же, как мерили живых людей в ANSUR II, и говорит, бывает ли такое тело.
//!
//! Каждую меру сравниваем со средним человеком того же пола, роста и веса. Разброс живых и то, как меры связаны друг с другом (длинные
//! ноги идут вместе с длинными руками), лежат в `данные/обмеры.json`, их считает `инструменты/обмеры.py`. Из них выходит одно число:
//! насколько всё тело вместе далеко от среднего. У живых людей оно почти всегда меньше `Living::rare`.

use crate::model::Model;
use crate::pose::{self, Motion};
use crate::shape::{self, Shape};
use crate::waist::{hull, perimeter};
use genofond_core::{Group, Person, Sex, Slider, units};
use glam::{Vec2, Vec3};
use serde::Deserialize;

/// Что меряем, в том же порядке, что в `данные/обмеры.json`. Всё в миллиметрах.
pub const MEASURES: [&str; 22] = [
    "плечи", "дельты", "клетка ширина", "клетка глубина", "талия ширина", "талия глубина", "таз ширина", "ягодицы глубина", "шея обхват", "бицепс обхват", "предплечье обхват",
    "бедро обхват", "икра обхват", "плечевая кость", "предплечье", "кисть", "стопа", "нога", "поясница", "клетка высота", "скат плеч", "сосок над полом",
];

/// Насколько меры взрослых расходятся при одном росте и весе и как связаны.
#[derive(Deserialize)]
pub struct Living {
    pub spread: Vec<f32>,
    /// Обратная матрица связей между мерами, делёнными на свой разброс.
    pub inverse: Vec<Vec<f32>>,
    /// Насколько далеки от среднего половина, 99%, 99,9% живых людей и самый необычный из них.
    pub far: [f32; 4],
}

#[derive(Deserialize)]
pub struct Table {
    pub names: Vec<String>,
    pub male: Living,
    pub female: Living,
}

impl Table {
    pub fn load() -> Table {
        let table: Table = serde_json::from_str(include_str!("../../данные/обмеры.json")).expect("обмеры читаются");
        assert!(table.names.iter().map(|n| n.as_str()).eq(MEASURES), "порядок мер в обмерах другой");
        table
    }

    pub fn of(&self, sex: Sex) -> &Living {
        if sex == Sex::Male { &self.male } else { &self.female }
    }
}

/// Насколько тело отличается от среднего человека того же роста и веса.
pub struct Odd {
    /// Каждая мера, в обычных отклонениях живых людей.
    pub each: [f32; 22],
    /// Всё тело вместе (расстояние Махаланобиса).
    pub whole: f32,
}

struct Tape<'a> {
    model: &'a Model,
    shape: &'a Shape,
    points: Vec<Vec3>,
    /// Сколько миллиметров в единице модели.
    mm: f32,
    /// Треугольники кожи туловища и головы, и отдельно вместе с руками.
    trunk: Vec<[usize; 3]>,
}

impl Tape<'_> {
    /// Среднее место кожи около этой точки нейтрального тела.
    fn at(&self, spot: [f32; 3]) -> Vec3 {
        let rest = &self.model.rest;
        let mut near: Vec<(f32, usize)> = self.trunk.iter().flatten().map(|i| (rest[*i].distance_squared(spot.into()), *i)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.dedup();
        near.iter().take(4).map(|(_, i)| self.points[*i]).sum::<Vec3>() / 4.0
    }

    /// Разрез туловища на этой высоте.
    fn cut(&self, y: f32) -> Vec<Vec2> {
        let mut out = vec![];
        for t in &self.trunk {
            for k in 0..3 {
                let (a, b) = (self.points[t[k]], self.points[t[(k + 1) % 3]]);
                if (a.y - y) * (b.y - y) < 0.0 {
                    let q = a.lerp(b, (y - a.y) / (b.y - a.y));
                    out.push(Vec2::new(q.x, q.z));
                }
            }
        }
        out
    }

    /// Ширина и глубина разреза в миллиметрах.
    fn size(&self, y: f32) -> Vec2 {
        let cut = self.cut(y);
        let (low, high) = cut.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        (high - low) * self.mm
    }

    fn joint(&self, bones: &[glam::Mat4], name: &str, end: usize) -> Vec3 {
        let b = self.model.bone_index(name);
        bones[b].transform_point3(self.shape.points[self.model.joints + 2 * b + end])
    }

    /// Обхват руки или ноги поперёк кости.
    fn around(&self, bone: &str, share: f32) -> f32 {
        let i = self.model.joints + 2 * self.model.bone_index(bone);
        let (from, to) = (self.shape.points[i], self.shape.points[i + 1]);
        let (at, along) = (from.lerp(to, share), (to - from).normalize());
        let (side, ahead) = along.any_orthonormal_pair();
        let skin = self.model.part("skin");
        let mut cut = vec![];
        // Руку меряем только по руке: у очень полных бок лежит к ней вплотную.
        let arm = bone.contains("arm");
        let ours = |i: u16| !arm || self.model.fat_places[i as usize][4] > 60;
        for t in self.model.triangles[skin.start as usize..skin.end as usize].chunks_exact(3).filter(|t| t.iter().all(|i| ours(*i))) {
            for k in 0..3 {
                let (a, b) = (self.shape.points[t[k] as usize] - at, self.shape.points[t[(k + 1) % 3] as usize] - at);
                let (da, db) = (a.dot(along), b.dot(along));
                if da * db < 0.0 {
                    let q = a.lerp(b, da / (da - db));
                    if q.length() < 1.35 { cut.push(Vec2::new(q.dot(side), q.dot(ahead))); }
                }
            }
        }
        perimeter(&hull(cut)) * self.mm
    }
}

/// Все меры человека в миллиметрах.
pub fn measure(model: &Model, p: &Person) -> [f32; 22] {
    let shape = Shape::new(model, p);
    let bones = pose::bones(model, &shape, Motion { undressed: true, ..Default::default() });
    let skin = model.part("skin");
    let skin = &model.triangles[skin.start as usize..skin.end as usize];
    let mut points = vec![Vec3::ZERO; model.rest.len()];
    let mut done = vec![false; points.len()];
    for i in skin.iter().map(|i| *i as usize) {
        if !std::mem::replace(&mut done[i], true) { points[i] = shape.stand(model, &bones, i); }
    }
    let arm = |i: usize| model.fat_places[i][4] > 60 && model.rest[i].y > -3.0;
    let trunk = skin.chunks_exact(3).map(|t| [t[0], t[1], t[2]].map(|i| i as usize)).filter(|t| t.iter().all(|&i| model.rest[i].y > -1.6 && !arm(i))).collect();
    let mm = shape.height_cm * 10.0 / skin.iter().map(|i| points[*i as usize].y).fold(0.0, f32::max);
    let t = Tape { model, shape: &shape, points, mm, trunk };
    let joint = |name: &str, end: usize| t.joint(&bones, name, end);
    let (shoulder, elbow, wrist, finger) = (joint("upperarm_l", 0), joint("lowerarm_l", 0), joint("hand_l", 0), joint("middle_03_l", 1));
    let (nipple, navel) = (t.at([0.86, 4.05, 1.30]).y, t.at([0.0, 2.08, 1.27]).y);
    let (rib, crest) = (t.at([1.28, 2.55, 0.35]).y, t.at([1.30, 1.95, 0.30]).y);
    // Ярёмная ямка и седьмой позвонок: на нейтральном теле они стоят на высотах 5,42 и 6,05 (`STAND` в skeleton.py).
    let (notch, nape) = (t.at([0.0, 5.42, 0.72]).y, t.at([0.0, 6.05, -0.30]).y);
    let deltoid = skin.iter().map(|i| *i as usize).filter(|&i| arm(i) && t.points[i].y < shoulder.y + 0.4 && t.points[i].y > shoulder.y - 1.4).map(|i| t.points[i].x.abs()).fold(0.0, f32::max);
    let (chest, waist) = (t.size(nipple), t.size(navel));
    let hips = (0..14).map(|k| t.size(joint("thigh_l", 0).y + 0.08 * (k as f32 - 8.0))).fold(Vec2::ZERO, |a, b| a.max(b));
    // Поперёк шеи, а не по горизонтали: шея наклонена вперёд, и ровный срез был бы на 5% длиннее.
    let throat = (3..10).map(|k| if k < 5 { t.around("neck_01", 0.2 * k as f32) } else { t.around("neck_02", 0.2 * k as f32 - 1.0) }).fold(f32::MAX, f32::min);
    let crotch = skin.iter().map(|i| *i as usize).filter(|&i| model.rest[i].x.abs() < 0.06 && (-1.0..0.2).contains(&model.rest[i].y)).map(|i| t.points[i].y).fold(f32::MAX, f32::min);
    let foot = { let toes = skin.iter().map(|i| *i as usize).filter(|&i| model.rest[i].y < -7.5 && model.rest[i].x > 0.0).map(|i| shape.points[i].z); toes.clone().fold(f32::MIN, f32::max) - toes.fold(f32::MAX, f32::min) };
    [
        2.0 * shoulder.x * mm, 2.0 * deltoid * mm, chest.x, chest.y, waist.x, waist.y, hips.x, hips.y, throat, t.around("upperarm_l", 0.60), t.around("lowerarm_l", 0.25),
        t.around("thigh_l", 0.18), t.around("calf_l", 0.33), shoulder.distance(elbow) * mm, elbow.distance(wrist) * mm, wrist.distance(finger) * mm, foot * mm, crotch * mm,
        (rib - crest) * mm, (notch - rib) * mm, (nape - shoulder.y) * mm, nipple * mm,
    ]
}

/// Средний человек того же пола, роста, веса и возраста: ни костей, ни мышц, ни жира своего у него нет.
pub fn plain(model: &Model, p: &Person) -> Person {
    let mut out = Person { sex: p.sex, age: p.age, weight: p.weight, muscle: p.muscle, ancestry: [1.0 / 3.0; 3], ..Default::default() };
    out.set(Slider::Height, p.get(Slider::Height));
    let cm = units::height_cm(p);
    for _ in 0..3 {
        let own = units::height_cm(&out);
        out.set(Slider::Height, (out.get(Slider::Height) + (cm - own) * 1.6).clamp(0.0, 100.0));
    }
    let kg = shape::weight_kg(model, p, cm);
    shape::set_weight_kg(model, &mut out, kg);
    out
}

/// Насколько этот взрослый не похож на живых людей.
pub fn odd(model: &Model, table: &Table, p: &Person) -> Odd {
    let living = table.of(p.sex);
    let (own, usual) = (measure(model, p), measure(model, &plain(model, p)));
    let each: [f32; 22] = std::array::from_fn(|k| (own[k] - usual[k]) / living.spread[k]);
    let whole = (0..22).map(|i| (0..22).map(|j| each[i] * living.inverse[i][j] * each[j]).sum::<f32>()).sum::<f32>().max(0.0).sqrt();
    Odd { each, whole }
}

/// Ползунки тела, кроме роста.
pub fn body(s: Slider) -> bool {
    matches!(s.info().group, Group::Body | Group::Fat | Group::Muscles) && s != Slider::Height
}

#[cfg(test)]
mod tests {
    use super::*;
    use genofond_core::random::Random;

    /// Слова владельца, 29.12: «проверяй пропорции», «верх прям монстр». Сколько ползунков ни выкрути, такое тело бывает у живых людей.
    #[test]
    fn no_sliders_make_a_body_unlike_any_living_one() {
        let (model, table) = (Model::load(), Table::load());
        for seed in 0..60 {
            let mut dice = Random::new(seed);
            let mut p = Person { sex: if seed % 2 == 0 { Sex::Male } else { Sex::Female }, age: 28.0, weight: dice.range(30.0, 58.0), muscle: 45.0, ..Default::default() };
            p.ancestry = std::array::from_fn(|k| (k as u64 == seed / 2 % 3) as u8 as f32);
            for s in Slider::ALL.into_iter().filter(|s| body(*s)) {
                if dice.range(0.0, 1.0) < 0.35 { p.set(s, if dice.next() % 2 == 0 { 0.0 } else { 100.0 }); }
            }
            let odd = odd(&model, &table, &p);
            // Самый необычный из 4082 живых мужчин 10,2, из 1986 женщин 8,2.
            assert!(odd.whole < 9.0, "{:?} {seed}: тело на {:.1} от среднего, {:?}", p.sex, odd.whole, MEASURES.iter().zip(odd.each).filter(|m| m.1.abs() > 2.5).collect::<Vec<_>>());
        }
    }

    /// Слова владельца, 30.12: «проверь предельную анатомическую правдоподобную допустимость пропорций рук и ног (длины от плеча до локтя и от
    /// локтя до кисти, от ягодиц до колен и от колен до стоп)». Края сняты с 6068 живых взрослых того же роста и веса (ANSUR II): каждый
    /// отрезок и отношения соседних отрезков не дальше, чем у самого необычного из них. Два процента сверху это разница в том, где мерили:
    /// живых по костным точкам под кожей, а наших между суставами.
    #[test]
    fn arms_and_legs_keep_human_proportions() {
        let model = Model::load();
        let parts = |p: &Person| {
            let shape = Shape::new(&model, p);
            let joint = |name: &str, end: usize| shape.points[model.joints + 2 * model.bone_index(name) + end];
            let long = |a: &str, b: &str| joint(a, 0).distance(joint(b, 0)) / shape.points.iter().map(|q| q.y).fold(0.0, f32::max);
            let hand = long("hand_l", "middle_01_l") + [1, 2, 3].map(|k| { let n = format!("middle_0{k}_l"); joint(&n, 0).distance(joint(&n, 1)) }).iter().sum::<f32>() / shape.points.iter().map(|q| q.y).fold(0.0, f32::max);
            let (upper, fore, thigh, shin) = (long("upperarm_l", "lowerarm_l"), long("lowerarm_l", "hand_l"), long("thigh_l", "calf_l"), long("calf_l", "foot_l"));
            [upper, fore, hand, thigh, shin, upper + fore, thigh + shin, fore / upper, hand / fore, shin / thigh, (upper + fore) / (thigh + shin)]
        };
        let names = ["плечо", "предплечье", "кисть", "бедро", "голень", "рука", "нога", "предплечье к плечу", "кисть к предплечью", "голень к бедру", "рука к ноге"];
        let living = [[
            (0.885, 1.106), (0.868, 1.155), (0.875, 1.158), (0.831, 1.183), (0.880, 1.160), (0.909, 1.109), (0.913, 1.108), (0.853, 1.186), (0.820, 1.235), (0.794, 1.248), (0.900, 1.118),
        ], [
            (0.884, 1.105), (0.825, 1.160), (0.869, 1.177), (0.872, 1.168), (0.887, 1.132), (0.882, 1.103), (0.909, 1.094), (0.843, 1.173), (0.846, 1.219), (0.803, 1.205), (0.899, 1.092),
        ]];
        let mut dice = Random::new(77);
        for (k, sex) in [Sex::Male, Sex::Female].into_iter().enumerate() {
            for people in 0..3 {
                let usual = Person { sex, age: 28.0, weight: 45.0, ancestry: std::array::from_fn(|i| (i == people) as u8 as f32), ..Default::default() };
                let own = parts(&usual);
                for _ in 0..24 {
                    let mut p = usual.clone();
                    let mut set = String::new();
                    for s in [Slider::ArmLength, Slider::Forearm, Slider::HandSize, Slider::FingerLength, Slider::LegLength, Slider::FootSize, Slider::TorsoLength, Slider::SexLook, Slider::Shoulders, Slider::NeckLength] {
                        if dice.range(0.0, 1.0) < 0.6 {
                            let v = if dice.next() % 2 == 0 { 0.0 } else { 100.0 };
                            p.set(s, v);
                            set += &format!("{}={v} ", s.info().id);
                        }
                    }
                    for (i, (now, was)) in parts(&p).iter().zip(own).enumerate() {
                        let (share, (least, most)) = (now / was, living[k][i]);
                        assert!((least - 0.005..most + 0.005).contains(&share), "{sex:?}: {} в {share:.3} раза от обычного, у живых {least}…{most}, {set}", names[i]);
                    }
                }
            }
        }
    }

    /// Кисть и ступня как у живых людей того же роста и веса (ANSUR II, 6068 человек), и палец гнётся в костяшке, а не в перепонке, как
    /// было в MakeHuman. Подъём на середине ступни не ниже людского: раньше женская стопа была плоской, как ласта.
    #[test]
    fn hands_and_feet_match_living_people() {
        let model = Model::load();
        let skin = model.part("skin");
        let mut ids = model.triangles[skin.start as usize..skin.end as usize].to_vec();
        ids.sort_unstable();
        ids.dedup();
        let own = |i: usize, name: &str| model.bone[i].iter().zip(model.weight[i]).filter(|(b, _)| model.bones[**b as usize].name.starts_with(name)).map(|(_, w)| w as f32 / 255.0).sum::<f32>();
        // Кисть, ладонь у костяшек, ступня, её ширина и подъём, в сантиметрах при росте 177 и 164.
        for (sex, tall, want) in [(Sex::Male, 177.0, [19.3, 8.7, 27.0, 10.0, 6.9]), (Sex::Female, 164.0, [17.9, 7.7, 24.4, 9.0, 6.2])] {
            for age in [26.0, 70.0] {
                let shape = Shape::new(&model, &Person { sex, age, weight: 47.0, ..Default::default() });
                let joint = |name: &str, end: usize| shape.points[model.joints + 2 * model.bone_index(name) + end];
                let top = ids.iter().map(|&i| shape.points[i as usize].y).fold(f32::MIN, f32::max);
                let cm = tall / (top - shape.barefoot);
                let (wrist, knuckle) = (joint("hand_l", 0), joint("middle_01_l", 0));
                let hand = wrist.distance(knuckle) + [1, 2, 3].map(|k| joint(&format!("middle_0{k}_l"), 0).distance(joint(&format!("middle_0{k}_l"), 1))).iter().sum::<f32>();
                let bend = wrist.distance(knuckle) / hand;
                assert!((0.42..0.50).contains(&bend), "{sex:?} {age}: средний палец гнётся на {bend:.2} длины кисти, а костяшка на 0,45");
                let along = (knuckle - wrist).normalize();
                let across = { let a = joint("index_01_l", 0) - joint("pinky_01_l", 0); (a - along * a.dot(along)).normalize() };
                let palm: Vec<f32> = ids.iter().map(|&i| i as usize).filter(|&i| model.rest[i].x > 0.0 && own(i, "hand") + own(i, "index") + own(i, "middle") + own(i, "ring") + own(i, "pinky") > 0.9)
                    .map(|i| shape.points[i] - wrist).filter(|q| (q.dot(along) - knuckle.distance(wrist) + 0.02).abs() < 0.06).map(|q| q.dot(across)).collect();
                let foot: Vec<Vec3> = ids.iter().map(|&i| i as usize).filter(|&i| model.rest[i].y < -7.2 && model.rest[i].x > 0.0).map(|i| shape.points[i]).collect();
                let range = |v: &[f32]| v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min);
                let heel = foot.iter().map(|q| q.z).fold(f32::MAX, f32::min);
                let long = foot.iter().map(|q| q.z).fold(f32::MIN, f32::max) - heel;
                let at = |from: f32, to: f32| foot.iter().filter(|q| (heel + from * long..heel + to * long).contains(&q.z)).copied().collect::<Vec<_>>();
                let wide = range(&at(0.6, 0.85).iter().map(|q| q.x).collect::<Vec<_>>());
                let rise = at(0.495, 0.56).iter().map(|q| q.y - shape.barefoot).fold(f32::MIN, f32::max);
                let toes = at(0.93, 1.0).iter().map(|q| q.y - shape.barefoot).fold(f32::MAX, f32::min) * cm;
                assert!(toes < 0.6, "{sex:?} {age}: пальцы ног висят над полом на {toes:.1} см");
                for ((name, have), want) in ["кисть", "ладонь", "ступня", "ширина ступни", "подъём"].iter().zip([hand, range(&palm), long, wide, rise]).zip(want) {
                    let have = have * cm;
                    assert!((have / want - 1.0).abs() < 0.07, "{sex:?} {age}: {name} {have:.1} см, а у живых {want}");
                }
            }
        }
    }

    /// Обычные жители разные ровно настолько, насколько разные живые люди.
    #[test]
    fn villagers_differ_as_much_as_living_people() {
        let (model, table) = (Model::load(), Table::load());
        let mut far: Vec<f32> = (0..200).map(|seed| Random::new(seed).person()).filter(|p| (20.0..55.0).contains(&p.age)).take(60).map(|p| odd(&model, &table, &p).whole).collect();
        far.sort_by(f32::total_cmp);
        let half = far[far.len() / 2];
        assert!((3.4..5.2).contains(&half), "у половины жителей {half:.1}, у живых 4,5");
        assert!(far[far.len() - 1] < 11.0, "самый необычный житель {:.1}, у живых 10,2", far[far.len() - 1]);
    }
}
