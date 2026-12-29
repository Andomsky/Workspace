//! Линейка: мерит лицо и тело в миллиметрах и не даёт ползункам вместе выйти за анатомию.
//! По одному ползунки безобидны, но они складываются: ширину носа меняют и сам нос, и ноздри,
//! и ширина головы. Поэтому следим за итоговым размером, а не за каждым ползунком.

use crate::model::Morph;
use crate::shape::AGING;
use genofond_core::race::{Floor, LIMIT};
use genofond_core::{COUNT, Group, Person, Race, Size, Slider};
use glam::Vec3;

/// Размер это сумма координат нескольких точек с весами.
struct Rule {
    size: Size,
    terms: Vec<(usize, Vec3)>,
    /// Сколько миллиметров добавляет каждый ползунок на нижнем и верхнем краю.
    by_slider: Vec<[f32; 2]>,
}

pub struct Ruler {
    rules: Vec<Rule>,
    /// Какую часть хода раса даёт каждому ползунку на нижнем и верхнем краю: считать это заново на каждого человека дорого.
    ends: Vec<[f32; 2]>,
}

/// Точки лица (левая половина): переносица, под носом, подбородок и так далее.
const NASION: [f32; 3] = [0.0, 7.39, 1.41];
const SUBNASAL: [f32; 3] = [0.0, 6.93, 1.50];
const CHIN_LOW: [f32; 3] = [0.0, 6.30, 1.25];
const CHIN_FRONT: [f32; 3] = [0.0, 6.42, 1.42];
const CHEEK: [f32; 3] = [0.70, 7.12, 0.70];
const JAW: [f32; 3] = [0.62, 6.52, 0.45];
const TEMPLE: [f32; 3] = [0.60, 7.62, 0.95];
const NOSTRIL: [f32; 3] = [0.17, 7.00, 1.38];
const NOSE_TIP: [f32; 3] = [0.0, 7.02, 1.59];
const NOSE_SIDE: [f32; 3] = [0.33, 7.12, 1.20];
const EYE_INNER: [f32; 3] = [0.145, 7.36, 1.28];
const EYE_OUTER: [f32; 3] = [0.445, 7.375, 1.12];
const MOUTH_CORNER: [f32; 3] = [0.215, 6.75, 1.36];
const MOUTH_LINE: [f32; 3] = [0.0, 6.73, 1.44];
const CROWN: [f32; 3] = [0.0, 8.45, 0.50];
const CROWN_SIDE: [f32; 3] = [0.62, 8.08, 0.45];
const FOREHEAD: [f32; 3] = [0.0, 7.95, 1.30];
const BROW: [f32; 3] = [0.25, 7.58, 1.34];
const CHEEK_SIDE: [f32; 3] = [0.55, 6.82, 0.95];
const CHEEK_FRONT: [f32; 3] = [0.40, 7.02, 1.14];
/// Точки тела, тоже слева: самое широкое место бёдер, талия, клетка под подмышкой, грудина и спина напротив неё.
const HIP: [f32; 3] = [1.75, 0.40, 0.25];
const WAIST: [f32; 3] = [1.30, 2.35, 0.30];
const CHEST: [f32; 3] = [1.50, 3.80, 0.30];
const NECK: [f32; 3] = [0.56, 5.80, 0.15];
const STERNUM: [f32; 3] = [0.25, 4.20, 1.40];
const SPINE: [f32; 3] = [0.25, 4.20, -0.80];
/// На сколько миллиметров плечо ниже шеи на каждый миллиметр ширины: у живых людей скат 19–20 градусов.
const FALL: f32 = 0.35;

/// Части лица и сколько крайностей помещается в каждой: корень из суммы квадратов ползунков, 1 это один ползунок на самом краю.
/// Числа сняты с четырёх тысяч случайных жителей (`how_far_ordinary_faces_go`): дальше первого не заходит почти никто, а второго
/// не бывает совсем. Раньше на каждую часть приходилось по 2, вместе выходило четыре с половиной, и лица получались страшные.
const PARTS: [(Group, [f32; 2]); 5] = [(Group::Face, [1.25, 1.6]), (Group::Eyes, [1.25, 1.6]), (Group::Brows, [1.05, 1.35]), (Group::Nose, [1.30, 1.6]), (Group::Mouth, [1.50, 1.75])];
/// То же для лица целиком.
const WHOLE: [f32; 2] = [2.2, 2.6];
/// Скелет: туловище с шеей и плечами, руки с ногами. Край каждого ползунка тут это три обычных отклонения у живых людей, и несколько
/// таких сразу ни у кого не бывает.
const TRUNK: ([Slider; 18], [f32; 2]) = {
    use Slider::*;
    ([Shoulders, ShoulderSlope, NeckLength, NeckWidth, NeckForward, HeadForward, Nape, ChestWidth, ChestDepth, TorsoVshape, Sternum, BackCurve, TorsoLength, Waist, WaistHeight, Hips, SexLook, BoneThick], [1.35, 1.6])
};
const LIMBS: ([Slider; 8], [f32; 2]) = {
    use Slider::*;
    ([LegLength, ArmLength, Forearm, HandSize, FingerLength, FingerWidth, FootSize, LegStance], [1.15, 1.4])
};
const SKELETON: [f32; 2] = [1.55, 1.8];

/// Меняет ли ползунок форму лица. Цвет, рисунок ресниц, косоглазие и складочки крайностью не считаются.
fn shapes(s: Slider) -> bool {
    use Slider::*;
    s.info().role != genofond_core::Role::Color && !matches!(s, SkinAging | AgeSag | AgeDroop | Lashes | LashSet | Squint | SquintKind | SquintEye | EyeBags | Dimples | LaughLines)
}

/// Крайности складываются свободно до `free`, дальше всё медленнее и до `most` не доходят. Один ползунок сам по себе не ослабляется.
fn together(v: &mut [f32; COUNT], ours: &[usize], [free, most]: [f32; 2]) {
    let size = ours.iter().map(|s| v[*s] * v[*s]).sum::<f32>().sqrt();
    if size > free {
        let k = (free + (most - free) * ((size - free) / (most - free)).tanh()) / size;
        ours.iter().for_each(|s| v[*s] *= k);
    }
}

impl Ruler {
    /// `joint`: номер точки, которая стоит в суставе с таким именем.
    pub fn new(rest: &[Vec3], skin: &[u16], masks: &[[u8; 4]], sliders: &[[Morph; 2]], joint: impl Fn(&str) -> usize) -> Ruler {
        let mut left: Vec<usize> = skin.iter().map(|i| *i as usize).filter(|&i| rest[i].x > -0.02).collect();
        left.sort_unstable();
        left.dedup();
        let (face, body): (Vec<usize>, Vec<usize>) = left.into_iter().partition(|&i| rest[i].y > 6.0);
        // Среднее по четырём ближайшим точкам: одна точка могла бы оказаться неподвижной.
        let near = |at: [f32; 3], axis: Vec3| -> Vec<(usize, Vec3)> {
            let mut ids = if at[1] > 6.0 { face.clone() } else { body.clone() };
            ids.sort_by(|a, b| rest[*a].distance_squared(at.into()).total_cmp(&rest[*b].distance_squared(at.into())));
            ids[..4].iter().map(|&i| (i, axis * 25.0)).collect()
        };
        let mut ear: Vec<usize> = face.iter().copied().filter(|&i| masks[i][2] > 150).collect();
        ear.sort_by(|a, b| rest[*a].y.total_cmp(&rest[*b].y));
        let ends = |ids: &[usize], sign: f32| ids.iter().map(|&i| (i, Vec3::Y * sign * 100.0 / ids.len() as f32)).collect::<Vec<_>>();
        let (x, y, z) = (Vec3::X * 2.0, Vec3::Y, Vec3::Z);
        // Сустав: в отличие от кожи, это одна точка.
        let bone = |name: &str, axis: Vec3| vec![(joint(name), axis * 100.0)];
        let (arm, elbow, hand) = (rest[joint("upperarm_l")], rest[joint("lowerarm_l")], rest[joint("hand_l")]);
        let (upper, lower, reach) = ((elbow - arm).normalize(), (hand - elbow).normalize(), (hand - arm).normalize());
        let rule = |size, parts: Vec<Vec<(usize, Vec3)>>| {
            let terms: Vec<(usize, Vec3)> = parts.concat();
            let mut points: Vec<usize> = terms.iter().map(|t| t.0).collect();
            points.sort_unstable();
            points.dedup();
            // Точки в регулировке идут по порядку номеров.
            let effect = |morph: &Morph| points.iter().filter_map(|i| morph.binary_search_by_key(i, |m| m.0 as usize).ok().map(|k| terms.iter().filter(|t| t.0 == *i).map(|t| t.1.dot(morph[k].1)).sum::<f32>())).sum::<f32>();
            // Старение идёт отдельно, поверх готового лица, и держится своими пределами. Жир и мышцы кладёт вес и сила, а не ползунок.
            let apart = |s: &Slider| AGING.contains(s) || matches!(s.info().group, Group::Fat | Group::Muscles) && terms.iter().all(|t| rest[t.0].y < 6.0);
            let by_slider = Slider::ALL.iter().zip(sliders).map(|(s, [low, high])| if apart(s) { [0.0; 2] } else { [effect(low), effect(high)] }).collect();
            Rule { size, by_slider, terms }
        };
        let mut ruler = Ruler { ends: vec![], rules: vec![
            rule(Size::FaceHeight, vec![near(NASION, y), near(CHIN_LOW, -y)]),
            rule(Size::HeadWidth, vec![near(TEMPLE, x)]),
            rule(Size::CheekWidth, vec![near(CHEEK, x)]),
            rule(Size::JawWidth, vec![near(JAW, x)]),
            rule(Size::ChinForward, vec![near(CHIN_FRONT, z), near(SUBNASAL, -z)]),
            rule(Size::NoseHeight, vec![near(NASION, y), near(SUBNASAL, -y)]),
            rule(Size::NoseWidth, vec![near(NOSTRIL, x)]),
            rule(Size::NoseForward, vec![near(NOSE_TIP, z), near(NOSE_SIDE, -z)]),
            rule(Size::TipUp, vec![near(NOSE_TIP, y), near(NOSTRIL, -y)]),
            rule(Size::EyeLength, vec![near(EYE_OUTER, Vec3::X), near(EYE_INNER, -Vec3::X)]),
            rule(Size::EyeTilt, vec![near(EYE_OUTER, y), near(EYE_INNER, -y)]),
            rule(Size::EyeSpacing, vec![near(EYE_INNER, x)]),
            rule(Size::MouthWidth, vec![near(MOUTH_CORNER, x)]),
            rule(Size::EarLength, vec![ends(&ear[ear.len() - 5..], 1.0), ends(&ear[..5], -1.0)]),
            rule(Size::EarUp, vec![ends(&ear, 1.0), near(CHEEK, -y)]),
            rule(Size::Crown, vec![near(CROWN, y), near(NASION, -y)]),
            rule(Size::CrownWidth, vec![near(CROWN_SIDE, x)]),
            rule(Size::ForeheadForward, vec![near(FOREHEAD, z), near(NASION, -z)]),
            rule(Size::BrowForward, vec![near(BROW, z), near(FOREHEAD, -z)]),
            rule(Size::ChinHeight, vec![near(MOUTH_LINE, y), near(CHIN_LOW, -y)]),
            rule(Size::LipHeight, vec![near(SUBNASAL, y), near(MOUTH_LINE, -y)]),
            rule(Size::CheekFull, vec![near(CHEEK_SIDE, x)]),
            rule(Size::CheekForward, vec![near(CHEEK_FRONT, z), near(TEMPLE, -z)]),
            rule(Size::MouthOverNose, vec![near(MOUTH_CORNER, x), near(NOSTRIL, -x)]),
            rule(Size::CheekOverJaw, vec![near(CHEEK, x), near(JAW, -x)]),
            rule(Size::CheekOverFull, vec![near(CHEEK, x), near(CHEEK_SIDE, -x)]),
            rule(Size::NeckDrop, vec![bone("head", y), bone("upperarm_l", -y)]),
            rule(Size::ShoulderFall, vec![bone("neck_01", y), bone("upperarm_l", -y - Vec3::X * FALL)]),
            rule(Size::ShoulderRise, vec![bone("neck_01", -y), bone("upperarm_l", y + Vec3::X * FALL)]),
            rule(Size::ShoulderWidth, vec![bone("upperarm_l", x)]),
            rule(Size::ShouldersOverChest, vec![bone("upperarm_l", x), near(CHEST, -x)]),
            rule(Size::ShouldersOverHips, vec![bone("upperarm_l", x), near(HIP, -x)]),
            rule(Size::HipsOverChest, vec![near(HIP, x), near(CHEST, -x)]),
            rule(Size::HipsOverWaist, vec![near(HIP, x), near(WAIST, -x)]),
            rule(Size::ChestOverWaist, vec![near(CHEST, x), near(WAIST, -x)]),
            rule(Size::ChestDepth, vec![near(STERNUM, z), near(SPINE, -z)]),
            rule(Size::ArmLength, vec![bone("hand_l", reach), bone("upperarm_l", -reach)]),
            rule(Size::ForearmOverArm, vec![bone("hand_l", lower), bone("lowerarm_l", -lower - upper), bone("upperarm_l", upper)]),
            rule(Size::HandOverForearm, vec![bone("middle_03_l", lower), bone("hand_l", -2.0 * lower), bone("lowerarm_l", lower)]),
            rule(Size::LegsOverTrunk, vec![bone("thigh_l", x.length() * y), bone("foot_l", -y), bone("neck_01", -y)]),
            rule(Size::ChestWidth, vec![near(CHEST, x)]),
            rule(Size::HipWidth, vec![near(HIP, x)]),
            rule(Size::NeckWidth, vec![near(NECK, x)]),
            // Рука до запястья против ноги: у обычного человека рука это 0,655 ноги. Живые отходят от этого на 9–10%.
            rule(Size::ArmsOverLegs, vec![bone("hand_l", reach), bone("upperarm_l", -reach), bone("thigh_l", -0.655 * y), bone("foot_l", 0.655 * y)]),
        ] };
        ruler.ends = Slider::ALL.into_iter().map(|s| [0, 1].map(|side| ruler.reach(Race::of("human"), s, side))).collect();
        ruler
    }

    /// Размер в миллиметрах у этих точек.
    pub fn measure(&self, size: Size, points: &[Vec3]) -> f32 {
        self.rules.iter().find(|r| r.size == size).map_or(0.0, |r| r.terms.iter().map(|(i, w)| w.dot(points[*i])).sum())
    }

    /// Какую часть хода даёт ползунку раса: на краю он приводит размер ровно к пределу, не дальше.
    pub fn reach(&self, race: &Race, slider: Slider, side: usize) -> f32 {
        race.spread.iter().map(|(size, spread)| {
            let effect = self.rule(*size).by_slider[slider as usize][side];
            let room = match size.floor() {
                Some(Floor::Below(drop)) if effect < 0.0 => drop,
                // Отношение рта к носу у каждого народа своё, его проверяем только в сумме.
                Some(_) => return 1.0,
                None => LIMIT * spread,
            };
            room / effect.abs().max(1e-3)
        }).fold(1.0, f32::min)
    }

    fn rule(&self, size: Size) -> &Rule {
        self.rules.iter().find(|r| r.size == size).expect("движок умеет мерить все размеры расы")
    }

    /// Ползунки после общих пределов на крайности, от -1 до 1: до этого шага они ничего не знают друг о друге, после него ещё не знают о размерах.
    /// Вторым идёт то, чего человек хотел.
    fn calmed(&self, p: &Person) -> ([f32; COUNT], [f32; COUNT]) {
        let race = p.race();
        let own: [f32; COUNT] = std::array::from_fn(|i| {
            let (s, v) = (Slider::ALL[i], p.signed(Slider::ALL[i]));
            if race.has(s) { v * self.ends[i][(v > 0.0) as usize] } else { 0.0 }
        });
        let mut v = own;
        // Запас на крайности у каждой части лица общий: сразу во всём необычных носов не бывает. И у всего лица тоже: одна-две яркие
        // черты есть у многих, а двадцать сразу ни у кого, и такое лицо пугает (владелец, 29.12). С телом так же.
        let part = |group: Group| -> Vec<usize> { Slider::ALL.into_iter().filter(|s| s.info().group == group && shapes(*s)).map(|s| s as usize).collect() };
        PARTS.iter().for_each(|(group, room)| together(&mut v, &part(*group), *room));
        together(&mut v, &PARTS.iter().flat_map(|(group, _)| part(*group)).collect::<Vec<_>>(), WHOLE);
        let (trunk, limbs) = (TRUNK.0.map(|s| s as usize), LIMBS.0.map(|s| s as usize));
        together(&mut v, &trunk, TRUNK.1);
        together(&mut v, &limbs, LIMBS.1);
        together(&mut v, &[&trunk[..], &limbs].concat(), SKELETON);
        (v, own)
    }

    /// Насколько резче или мягче черты пола. От них зависит всё тело сразу, поэтому нужны раньше остальных.
    pub fn sex_look(&self, p: &Person) -> f32 {
        self.calmed(p).0[Slider::SexLook as usize]
    }

    /// Насколько на самом деле подействует каждый ползунок, от -1 до 1, и какая доля хода у него
    /// осталась. Один ползунок действует целиком, ослабляется только сумма нескольких.
    /// `base` это лицо без ползунков.
    pub fn effective(&self, p: &Person, base: &[Vec3]) -> ([f32; COUNT], [f32; COUNT]) {
        let race = p.race();
        let (mut v, own) = self.calmed(p);
        for _ in 0..3 {
            for (size, spread) in race.spread {
                let limit = LIMIT * spread;
                let adds: Vec<f32> = v.iter().zip(&self.rule(*size).by_slider).map(|(v, [low, high])| if *v < 0.0 { -v * low } else { v * high }).collect();
                let total: f32 = adds.iter().sum();
                let largest = adds.iter().filter(|a| a.signum() == total.signum()).fold(0.0f32, |m, a| m.max(a.abs()));
                let want = match size.floor() {
                    Some(Floor::At(least)) => total.max((least - self.measure(*size, base)).min(0.0)),
                    Some(Floor::Below(drop)) => if total < 0.0 { soften(total, largest, drop) } else { total },
                    None => soften(total, largest, limit),
                };
                // Ослабляем только тех, кто тянет в ту же сторону и заметно.
                let pulls = |a: &f32| a.signum() == total.signum() && a.abs() > limit * 0.04;
                let strong: f32 = adds.iter().filter(|a| pulls(a)).sum();
                if (total - want).abs() > 0.01 && strong.abs() > 0.01 {
                    let k = ((want - (total - strong)) / strong).clamp(0.0, 1.0);
                    v.iter_mut().zip(&adds).filter(|(_, a)| pulls(a)).for_each(|(v, _)| *v *= k);
                }
            }
        }
        (v, std::array::from_fn(|i| if own[i].abs() > 0.02 { v[i] / own[i] } else { 1.0 }))
    }
}

/// До 60% предела размер растёт свободно, дальше всё медленнее и за предел не выходит.
/// Самый сильный ползунок сам по себе не ослабляется.
fn soften(total: f32, largest: f32, limit: f32) -> f32 {
    let free = largest.clamp(limit * 0.6, limit);
    let rest = (limit - free).max(limit * 0.02);
    if total.abs() <= free { total } else { total.signum() * (free + rest * ((total.abs() - free) / rest).tanh()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;
    use genofond_core::random::Random;

    /// Слова владельца, 29.12: «нужно сделать всё, чтоб подобные страшные формы были невозможны к появлению».
    #[test]
    fn a_face_never_strays_further_than_the_oddest_villager() {
        let model = Model::load();
        let mut random = Random::new(41);
        let face = |s: &Slider| shapes(*s) && PARTS.iter().any(|(group, _)| s.info().group == *group);
        let far = |v: &dyn Fn(Slider) -> f32| Slider::ALL.into_iter().filter(face).map(|s| v(s).powi(2)).sum::<f32>().sqrt();
        for i in 0..200 {
            let mut p = random.person();
            let usual = model.ruler.effective(&p, &model.rest).1;
            let free = Slider::ALL.into_iter().filter(face).map(|s| usual[s as usize]).fold(1.0, f32::min);
            assert!(free > 0.55, "у обычного жителя {i} ползунок ослаблен до {free:.2}");
            Slider::ALL.into_iter().filter(face).for_each(|s| p.set(s, if random.next() % 2 == 0 { 0.0 } else { 100.0 }));
            let v = model.ruler.effective(&p, &model.rest).0;
            assert!(far(&|s| v[s as usize]) < WHOLE[1] + 0.01, "крайности сложились до {:.2}", far(&|s| v[s as usize]));
        }
        // А один ползунок по-прежнему действует на весь ход.
        for s in Slider::ALL.into_iter().filter(face) {
            let mut p = Person { ancestry: [1.0 / 3.0; 3], age: 28.0, ..Default::default() };
            p.set(s, 100.0);
            let kept = model.ruler.effective(&p, &model.rest).1[s as usize];
            assert!(kept > 0.93, "{} один ослаблен до {kept:.2}", s.info().id);
        }
    }

    #[test]
    #[ignore = "печатает, как далеко от середины заходят лица обычных жителей"]
    fn how_far_ordinary_faces_go() {
        let far = |p: &Person, ours: &dyn Fn(Slider) -> bool| Slider::ALL.into_iter().filter(|s| shapes(*s) && ours(*s)).map(|s| p.signed(s).powi(2)).sum::<f32>().sqrt();
        let people: Vec<Person> = (0..4000).map(|seed| Random::new(seed).person()).collect();
        let print = |name: String, ours: &dyn Fn(Slider) -> bool| {
            let mut all: Vec<f32> = people.iter().map(|p| far(p, ours)).collect();
            all.sort_by(f32::total_cmp);
            println!("{name:8} половина {:.2}, 99% {:.2}, 99,9% {:.2}, дальше всех {:.2}", all[2000], all[3960], all[3996], all[3999]);
        };
        PARTS.iter().for_each(|(group, _)| print(format!("{group:?}"), &|s| s.info().group == *group));
        print("всё".into(), &|s| PARTS.iter().any(|(group, _)| s.info().group == *group));
        print("туловище".into(), &|s| TRUNK.0.contains(&s));
        print("руки-ноги".into(), &|s| LIMBS.0.contains(&s));
        print("скелет".into(), &|s| TRUNK.0.contains(&s) || LIMBS.0.contains(&s));
        for s in TRUNK.0.into_iter().chain(LIMBS.0) {
            let mut v: Vec<f32> = people.iter().map(|p| p.signed(s)).collect();
            v.sort_by(f32::total_cmp);
            println!("  {:16} {:+.2}..{:+.2}", s.info().id, v[20], v[3980]);
        }
    }

    #[test]
    #[ignore = "печатает таблицу: что на какой размер влияет"]
    fn what_moves_what() {
        let model = std::env::var("GENOFOND_MODEL").map_or_else(|_| Model::load(), |f| Model::read(&std::fs::read(f).unwrap()));
        for rule in &model.ruler.rules {
            let mut by: Vec<(f32, f32, &str)> = rule.by_slider.iter().zip(Slider::ALL).map(|(e, s)| (e[0], e[1], s.info().id)).collect();
            by.sort_by(|a, b| b.0.abs().max(b.1.abs()).total_cmp(&a.0.abs().max(a.1.abs())));
            println!("{:?}: {}", rule.size, by.iter().take(7).map(|(a, b, id)| format!("{id} {a:+.1} {b:+.1}")).collect::<Vec<_>>().join(", "));
        }
    }

    /// Самое сильное отклонение среди размеров лица, в долях предела.
    fn worst(model: &Model, p: &Person) -> f32 {
        let v = model.ruler.effective(p, &model.rest).0;
        p.race().spread.iter().filter(|(size, _)| size.floor().is_none()).map(|(size, spread)| {
            let rule = model.ruler.rule(*size);
            let total: f32 = v.iter().zip(&rule.by_slider).map(|(v, [low, high])| if *v < 0.0 { -v * low } else { v * high }).sum();
            total.abs() / (LIMIT * spread)
        }).fold(0.0, f32::max)
    }

    #[test]
    fn no_set_of_sliders_leaves_human_anatomy() {
        let model = Model::load();
        let mut random = Random::new(4);
        for i in 0..200 {
            let mut p = random.person();
            // Половина людей с выкрученными до упора ползунками.
            if i % 2 == 0 {
                for s in Slider::ALL {
                    p.set(s, if random.next() % 2 == 0 { 0.0 } else { 100.0 });
                }
            }
            let share = worst(&model, &p);
            assert!(share < 1.08, "размер ушёл за предел: {share:.2}");
        }
    }

    #[test]
    fn a_slider_moved_alone_keeps_its_whole_range() {
        let model = Model::load();
        for s in Slider::ALL {
            for (side, end) in ["вниз", "вверх"].iter().enumerate() {
                let reach = model.ruler.reach(Person::default().race(), s, side);
                assert!(reach > 0.45, "{} {end}: от хода осталось {reach:.2}", s.info().name);
            }
            for v in [0.0, 25.0, 75.0, 100.0] {
                let mut p = Person::default();
                p.set(s, v);
                let kept = model.ruler.effective(&p, &model.rest).1[s as usize];
                assert!(kept > 0.95, "{}: {v} осталось {kept:.2}", s.info().name);
            }
        }
    }

    #[test]
    fn ordinary_faces_are_not_touched_and_humans_have_no_pointed_ears() {
        let model = Model::load();
        let mut p = Person::default();
        p.set(Slider::NoseWidth, 65.0);
        p.set(Slider::EyeSize, 40.0);
        p.set(Slider::EarPointed, 100.0);
        let v = model.ruler.effective(&p, &model.rest).0;
        assert!((v[Slider::NoseWidth as usize] - 0.3).abs() < 0.02);
        assert!((v[Slider::EyeSize as usize] + 0.2).abs() < 0.03);
        assert_eq!(v[Slider::EarPointed as usize], 0.0);
    }
}
