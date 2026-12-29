//! Пределы суставов: насколько каждая кость может повернуться относительно соседней. Через них проходит любая
//! поза, поэтому ни шаг, ни падение не вывернут колено назад и не свернут шею.
//!
//! Углы из таблиц, их прислал владелец (ссылки и числа в KNOWLEDGE.md):
//! - CDC, замеры здоровых людей от 2 до 69 лет: бедро, колено, стопа, плечо, локоть, по полу и возрасту;
//! - средние углы всех суставов департамента по делам ветеранов Австралии: остальные направления;
//! - сводка семи работ о сгибе пальцев.
//!
//! У полных плечо хуже приводится к телу (на 38,9%), а колено хуже гнётся (на 11,1%): мешает жир (Park и др., 2010).
//!
//! Предел это только край. Стоять с рукой, вывернутой до предела, можно, но так никто не стоит: мышцы тянут сустав к
//! середине, где они уравновешены. Эта удобная середина для рук лежит в `EASE`.

use crate::model::Model;
use genofond_core::{Person, Sex};
use glam::{Quat, Vec3};

/// Возраст, к которому относится каждый столбец CDC: середины групп 2–8, 9–19, 20–44 и 45–69 лет.
const AGES: [f32; 4] = [5.0, 14.0, 32.0, 57.0];

/// Средние углы CDC: движение, женщины и мужчины по четырём возрастам.
struct Cdc([f32; 4], [f32; 4]);
const HIP_BACK: Cdc = Cdc([26.2, 20.5, 18.1, 16.7], [28.3, 18.2, 17.4, 13.5]);
const HIP_BEND: Cdc = Cdc([140.8, 134.9, 133.8, 130.8], [131.1, 135.2, 130.4, 127.2]);
const KNEE_BEND: Cdc = Cdc([152.6, 142.3, 141.9, 137.8], [147.8, 142.2, 137.7, 132.9]);
const KNEE_BACK: Cdc = Cdc([5.4, 2.4, 1.6, 1.2], [1.6, 1.8, 1.0, 0.5]);
const FOOT_UP: Cdc = Cdc([24.8, 17.3, 13.8, 11.6], [22.8, 16.3, 12.7, 11.9]);
const FOOT_DOWN: Cdc = Cdc([67.1, 57.3, 62.1, 56.5], [55.8, 52.8, 54.6, 49.4]);
const ARM_UP: Cdc = Cdc([178.6, 171.8, 172.0, 168.1], [177.8, 170.9, 168.8, 164.0]);
const ELBOW_BEND: Cdc = Cdc([152.9, 149.7, 150.0, 148.3], [151.4, 148.3, 144.6, 143.5]);
const ELBOW_BACK: Cdc = Cdc([6.8, 6.4, 4.7, 3.6], [2.2, 5.3, 0.8, 0.0]);
const PALM_DOWN: Cdc = Cdc([84.6, 81.2, 82.0, 80.8], [79.6, 79.8, 76.9, 77.7]);
const PALM_UP: Cdc = Cdc([93.7, 90.0, 90.6, 87.2], [86.4, 87.8, 85.0, 82.4]);

impl Cdc {
    fn of(&self, p: &Person) -> f32 {
        let row = if p.sex == Sex::Female { self.0 } else { self.1 };
        let next = AGES.iter().position(|a| *a >= p.age).unwrap_or(3).max(1);
        row[next - 1] + (row[next] - row[next - 1]) * ((p.age - AGES[next - 1]) / (AGES[next] - AGES[next - 1])).clamp(0.0, 1.0)
    }
}

/// Удобная середина руки: в этих границах были углы у половины здоровых людей, которые спокойно стояли в томографе с
/// опущенными руками (Yoshida и др., 2022, 158 рук), градусы. Спокойная поза обязана быть внутри. Когда появится
/// тряпичная кукла или новое движение, расслабленная рука должна тянуться сюда же.
pub const EASE: [(&str, [f32; 2]); 3] = [
    // Мышцы, которые вращают плечо внутрь, сильнее наружных, поэтому локтевая ямка смотрит вперёд и к телу.
    ("плечо повёрнуто внутрь", [24.0, 52.0]),
    // Бицепс и в покое держит локоть чуть согнутым.
    ("локоть согнут", [13.2, 18.1]),
    // Мышцы, которые переворачивают ладонь вверх и вниз, равны, и она стоит ребром: 90 градусов от «вверх».
    ("ладонь от «вверх»", [79.6, 99.4]),
];

/// Насколько сгибаются пальцы: у основания, посередине и у кончика. Среднее по семи работам.
const FINGERS: [(&str, [f32; 3]); 5] = [("thumb", [49.0, 61.0, 81.0]), ("index", [80.0, 104.0, 68.0]), ("middle", [85.0, 107.0, 70.0]), ("ring", [87.0, 107.0, 66.0]), ("pinky", [86.0, 104.0, 69.0])];

/// Угол между плечом и предплечьем, если смотреть спереди на прямую руку: у женщин 10,4°, у мужчин 8,1° (Yoshida и др.,
/// 2022). У детей он меньше и растёт до 15 лет.
pub fn carry(p: &Person) -> f32 {
    let grown = if p.sex == Sex::Female { 10.4 } else { 8.1 };
    (6.0f32 + (grown - 6.0) * (p.age / 15.0).min(1.0)).to_radians()
}

/// Пределы одного сустава, в радианах.
#[derive(Clone, Copy, Debug)]
pub struct Joint {
    /// Относительно какой кости меряем.
    base: usize,
    /// Куда кость смотрит, когда все углы равны нулю, и куда она сгибается. Обе оси в позе А.
    zero: Vec3,
    front: Vec3,
    /// Насколько сгибается, разгибается, отводится наружу и приводится внутрь.
    pub bend: f32,
    pub back: f32,
    pub out: f32,
    pub inward: f32,
    /// Поворот вокруг своей оси: внутрь и наружу.
    pub twist: [f32; 2],
    left: f32,
}

/// Пределы всех суставов человека, по номерам костей. None: у этой кости своих углов нет или они неизвестны.
pub type Joints = Vec<Option<Joint>>;

/// `heavy`: 0 до обычного веса, 1 при ожирении.
pub fn joints(model: &Model, p: &Person, heavy: f32) -> Joints {
    let axis = |b: usize| { let j = model.joints + 2 * b; (model.rest[j + 1] - model.rest[j]).normalize_or(Vec3::Y) };
    model.bones.iter().map(|bone| {
        let name = bone.name.as_str();
        let left = if name.ends_with("_r") { -1.0 } else { 1.0 };
        let side = if left > 0.0 { "_l" } else { "_r" };
        let parent = bone.parent?;
        let of = |n: &str| model.bone_index(&format!("{n}{side}"));
        if let Some((finger, bends)) = FINGERS.iter().find(|(f, _)| name.starts_with(f)) {
            // Куда смотрит ладонь: к ней пальцы и сгибаются. Прямой палец продолжает свою пястную кость.
            let at = |n: &str| model.rest[model.joints + 2 * of(n)];
            let palm = (at("pinky_01") - at("hand")).cross(at("index_01") - at("hand")).normalize() * left;
            let link = name.as_bytes()[finger.len() + 2] - b'1';
            let (thumb, own) = (*finger == "thumb", axis(model.bone_index(name)));
            let zero = if link > 0 { axis(parent) } else if thumb { own } else { (at(&format!("{finger}_01")) - at("hand")).normalize() };
            // Большой палец в основании ходит поперёк ладони, а дальше гнётся туда, куда уже чуть согнут у модели.
            let front = if !thumb { palm } else if link == 0 { (at("pinky_01") - at("index_01")).normalize() } else { own };
            let front = (front - zero * front.dot(zero)).normalize();
            // Средний и крайний суставы это шарниры, вбок они не ходят. Запас там под саму модель: её пальцы не идеально прямые.
            let [back, aside] = [[30.0, 5.0, 8.0][link as usize], if link == 0 { 20.0 } else { 12.0 }];
            return Some(Joint { base: parent, zero, front, bend: bends[link as usize].to_radians(), back: f32::to_radians(back), out: f32::to_radians(aside), inward: f32::to_radians(aside),
                                twist: [f32::to_radians(if thumb { 30.0 } else { 10.0 }); 2], left });
        }
        // Нулевое положение: человек стоит прямо, руки вдоль тела, ладони к бёдрам. Части позвоночника делят углы поровну.
        let (base, zero, front, [bend, back, out, inward], twist) = match name.trim_end_matches(side) {
            // Внутрь в таблице 40 градусов, но на томографе у четверти здоровых людей плечо и в покое повёрнуто на 52 и больше.
            "upperarm" => (model.bone_index("spine_03"), Vec3::NEG_Y, Vec3::Z, [ARM_UP.of(p), 40.0, 150.0, 30.0 * (1.0 - 0.389 * heavy)], [70.0, 90.0]),
            // Вбок локоть смотрит наружу на 10–15 градусов и дальше не идёт.
            "lowerarm" => (parent, axis(of("upperarm")), Vec3::Z, [ELBOW_BEND.of(p), ELBOW_BACK.of(p), 15.0, 5.0], [PALM_DOWN.of(p), PALM_UP.of(p)]),
            // Наружу у кисти это к большому пальцу, внутрь к мизинцу.
            "hand" => (parent, axis(of("lowerarm")), Vec3::NEG_Y, [70.0, 60.0, 20.0, 30.0], [PALM_DOWN.of(p), PALM_UP.of(p)]),
            "thigh" => (parent, Vec3::NEG_Y, Vec3::Z, [HIP_BEND.of(p), HIP_BACK.of(p), 40.0, 20.0], [40.0, 50.0]),
            // Колено гнётся назад, поэтому стороны здесь наоборот: сначала внутрь, потом наружу.
            "calf" => (parent, axis(of("thigh")), Vec3::NEG_Z, [KNEE_BEND.of(p) * (1.0 - 0.111 * heavy), KNEE_BACK.of(p), 3.1, 4.6], [10.0, 10.0]),
            "foot" => (parent, axis(of("foot")), Vec3::Y, [FOOT_UP.of(p), FOOT_DOWN.of(p), 20.0, 20.0], [30.0, 20.0]),
            "ball" => (parent, axis(of("ball")), Vec3::Y, [80.0, 45.0, 5.0, 5.0], [5.0, 5.0]),
            "spine_01" | "spine_02" | "spine_03" => (parent, Vec3::Y, Vec3::Z, [30.0, 10.0, 10.0, 10.0], [10.0, 10.0]),
            "neck_01" | "neck_02" | "head" => (parent, Vec3::Y, Vec3::Z, [15.0, 15.0, 15.0, 15.0], [26.7, 26.7]),
            _ => return None,
        };
        let front = (front - zero * front.dot(zero)).normalize();
        Some(Joint { base, zero, front, bend: bend.to_radians(), back: back.to_radians(), out: out.to_radians(), inward: inward.to_radians(), twist: twist.map(f32::to_radians), left })
    }).collect()
}

impl Joint {
    /// Углы сустава: сгиб (назад с минусом), отведение наружу (внутрь с минусом) и поворот наружу вокруг своей оси.
    /// `turn`: повороты костей от позы А, `bone`: номер этой кости, `axis`: куда она смотрит в позе А.
    pub fn angles(&self, turn: &[Quat], bone: usize, axis: Vec3) -> [f32; 3] {
        self.taken_apart(turn[self.base].inverse() * turn[bone], axis).0
    }

    /// Наружу от тела: вбок от направления сгиба.
    fn outward(&self) -> Vec3 {
        self.front.cross(self.zero) * self.left
    }

    fn taken_apart(&self, local: Quat, axis: Vec3) -> ([f32; 3], Quat) {
        let start = Quat::from_rotation_arc(axis, self.zero);
        let now = local * axis;
        let tilt = self.zero.dot(now).clamp(-1.0, 1.0).acos();
        let side = (now - self.zero * now.dot(self.zero)).normalize_or_zero();
        let own = (Quat::from_rotation_arc(self.zero, now).inverse() * local * start.inverse()).normalize();
        let twist = 2.0 * Vec3::new(own.x, own.y, own.z).dot(self.zero).atan2(own.w);
        let twist = (twist + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        ([tilt * side.dot(self.front), tilt * side.dot(self.outward()), -twist * self.left], start)
    }

    /// Возвращает поворот кости в пределах сустава: ближайший из возможных. Если он и так возможен, не меняет его.
    pub fn within(&self, turn: &[Quat], wanted: Quat, axis: Vec3) -> Quat {
        let ([bend, out, twist], start) = self.taken_apart(turn[self.base].inverse() * wanted, axis);
        // Косо кость ходит меньше, чем прямо: пределы вместе это овал.
        let (most_bend, most_out) = (if bend > 0.0 { self.bend } else { self.back }, if out > 0.0 { self.out } else { self.inward });
        let over = (bend / most_bend.max(0.01)).hypot(out / most_out.max(0.01));
        let twisted = twist.clamp(-self.twist[0], self.twist[1]);
        if over <= 1.0 && twisted == twist {
            return wanted;
        }
        let (bend, out) = (bend / over.max(1.0), out / over.max(1.0));
        let tilt = bend.hypot(out);
        let side = (self.front * bend + self.outward() * out).normalize_or(self.front);
        let swing = Quat::from_axis_angle(self.zero.cross(side).normalize_or(Vec3::X), tilt);
        turn[self.base] * swing * Quat::from_axis_angle(self.zero, -twisted * self.left) * start
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pose::{self, Activity, Motion};
    use crate::shape::Shape;
    use genofond_core::random::Random;

    /// Обычные позы и так человеческие: пределы их не трогают.
    #[test]
    fn our_own_poses_are_within_human_limits() {
        let model = Model::load();
        for (sex, age, weight) in [(Sex::Male, 30.0, 40.0), (Sex::Female, 27.0, 50.0), (Sex::Male, 50.0, 100.0), (Sex::Female, 75.0, 90.0), (Sex::Male, 8.0, 50.0)] {
            let p = Person { sex, age, weight, ..Default::default() };
            let mut shape = Shape::new(&model, &p);
            // Позу берём без пределов: иначе она всегда была бы внутри них.
            let limits = std::mem::take(&mut shape.joints);
            for activity in [Activity::Stand, Activity::Walk, Activity::Hop] {
                for time in [0.0, 0.27, 0.44, 0.6, 1.0, 1.2, 1.39, 1.66, 1.94] {
                    let motion = Motion { stoop: pose::stoop(&p), undressed: true, ..activity.motion(time) };
                    let turn = pose::turns(&model, &shape, motion).0;
                    for (b, joint) in limits.iter().enumerate() {
                        // Сгорбленная спина это форма, а не движение: её меряем от того, как человек стоит.
                        let Some(joint) = joint.filter(|_| !["spine", "neck", "head"].iter().any(|n| model.bones[b].name.starts_with(n))) else { continue };
                        let axis = (shape.points[model.joints + 2 * b + 1] - shape.points[model.joints + 2 * b]).normalize();
                        let moved = joint.within(&turn, turn[b], axis).angle_between(turn[b]).to_degrees();
                        assert!(moved < 4.0, "{sex:?} {age} лет, вес {weight}, {activity:?} {time} с: {} дальше предела на {moved:.0}°, углы {:?}", model.bones[b].name, joint.angles(&turn, b, axis).map(|a| a.to_degrees().round()));
                    }
                }
            }
        }
    }

    /// Спокойная рука висит там, где она у живых людей: плечо повёрнуто внутрь, локоть чуть согнут, ладонь ребром. И
    /// длина у неё человеческая: локоть и запястье на той высоте, что в обмерах 6000 человек (ANSUR II).
    #[test]
    fn calm_arms_hang_where_living_people_hold_them() {
        let model = Model::load();
        for (sex, age, weight) in [(Sex::Male, 30.0, 48.0), (Sex::Female, 27.0, 48.0), (Sex::Male, 45.0, 30.0), (Sex::Female, 60.0, 55.0)] {
            let p = Person { sex, age, weight, ..Default::default() };
            let shape = Shape::new(&model, &p);
            let motion = Motion { stoop: 0.0, undressed: true, ..Default::default() };
            let (turn, bones) = (pose::turns(&model, &shape, motion).0, pose::bones(&model, &shape, motion));
            for (side, left) in [("_l", 1.0), ("_r", -1.0)] {
                let id = |n: &str| model.bone_index(&format!("{n}{side}"));
                let rest = |n: &str| shape.points[model.joints + 2 * id(n)];
                let at = |n: &str| bones[id(n)].transform_point3(rest(n));
                let (upper, fore) = ((at("lowerarm") - at("upperarm")).normalize(), (at("hand") - at("lowerarm")).normalize());
                let still = pose::Elbow::of((rest("lowerarm") - rest("upperarm")).normalize(), (rest("hand") - rest("lowerarm")).normalize(), shape.carry, left);
                let pit = turn[id("upperarm")] * still.pit;
                let front = (Vec3::Z - upper * upper.z).normalize();
                let inward = (upper.cross(front).dot(pit) * left).atan2(pit.dot(front)).to_degrees();
                let elbow = pose::Elbow::of(upper, fore, shape.carry, left);
                let back = (at("index_01") - at("hand")).cross(at("pinky_01") - at("hand")) * left;
                let (out, back) = (elbow.axis * -left, back - fore * back.dot(fore));
                let out = out - fore * out.dot(fore);
                let palm = 90.0 + (out.cross(back).dot(fore) * left).atan2(out.dot(back)).to_degrees();
                for ((what, [least, most]), is) in EASE.iter().zip([inward, elbow.bend.to_degrees(), palm]) {
                    assert!((least - 3.0..=most + 3.0).contains(&is), "{sex:?} {age} лет, вес {weight}{side}: {what} на {is:.0}°, а у людей {least}–{most}");
                }
                let tall = shape.height_cm * 0.1 - shape.barefoot;
                let high = |n: &str| (at(n).y - shape.barefoot) / tall;
                assert!((0.615..0.650).contains(&high("lowerarm")) && (0.465..0.500).contains(&high("hand")), "{sex:?} {age} лет, вес {weight}: локоть на {:.3} роста, запястье на {:.3}", high("lowerarm"), high("hand"));
            }
        }
    }

    /// Любой поворот, даже невозможный, возвращается в пределы и дальше уже не меняется.
    #[test]
    fn nothing_bends_the_wrong_way() {
        let model = Model::load();
        let p = Person { sex: Sex::Male, age: 32.0, ..Default::default() };
        let joints = joints(&model, &p, 0.0);
        let mut random = Random::new(5);
        for (b, joint) in joints.iter().enumerate().filter_map(|(b, j)| j.map(|j| (b, j))) {
            let j = model.joints + 2 * b;
            let axis = (model.rest[j + 1] - model.rest[j]).normalize();
            let mut turn = vec![Quat::IDENTITY; model.bones.len()];
            for _ in 0..300 {
                let mut any = || random.range(-1.0, 1.0);
                let wild = Quat::from_xyzw(any(), any(), any(), any()).normalize();
                turn[b] = joint.within(&turn, wild, axis);
                let [bend, out, twist] = joint.angles(&turn, b, axis);
                let name = &model.bones[b].name;
                assert!(bend < joint.bend + 0.01 && bend > -joint.back - 0.01, "{name}: сгиб {:.0}°", bend.to_degrees());
                assert!(out < joint.out + 0.01 && out > -joint.inward - 0.01, "{name}: вбок {:.0}°", out.to_degrees());
                assert!(twist > -joint.twist[0] - 0.01 && twist < joint.twist[1] + 0.01, "{name}: поворот {:.0}°", twist.to_degrees());
                assert!(joint.within(&turn, turn[b], axis).angle_between(turn[b]) < 0.01, "{name}: второй раз предел сдвинул кость");
            }
        }
    }

    /// С возрастом и от полноты суставы ходят хуже, у женщин лучше, как в замерах.
    #[test]
    fn limits_follow_age_sex_and_weight() {
        let model = Model::load();
        let knee = model.bone_index("calf_l");
        let bend = |sex, age, heavy| joints(&model, &Person { sex, age, ..Default::default() }, heavy)[knee].unwrap().bend.to_degrees();
        assert!((bend(Sex::Male, 32.0, 0.0) - 137.7).abs() < 0.1 && (bend(Sex::Female, 57.0, 0.0) - 137.8).abs() < 0.1);
        assert!(bend(Sex::Male, 5.0, 0.0) > bend(Sex::Male, 32.0, 0.0) && bend(Sex::Male, 32.0, 0.0) > bend(Sex::Male, 90.0, 0.0));
        assert!((bend(Sex::Male, 32.0, 1.0) / bend(Sex::Male, 32.0, 0.0) - 0.889).abs() < 0.001);
    }

    /// Кисть уходит вбок к мизинцу дальше, чем к большому пальцу, а колено наружу дальше, чем внутрь.
    #[test]
    fn sideways_limits_face_the_right_way() {
        let model = Model::load();
        let limits = joints(&model, &Person::default(), 0.0);
        let at = |name: &str| model.rest[model.joints + 2 * model.bone_index(name)];
        for side in ["_l", "_r"] {
            // Насколько кость может уйти в эту сторону от прямого положения.
            let most = |bone: &str, toward: Vec3| {
                let b = model.bone_index(&format!("{bone}{side}"));
                let limit = limits[b].unwrap();
                let still = vec![Quat::IDENTITY; model.bones.len()];
                let axis = (model.rest[model.joints + 2 * b + 1] - model.rest[model.joints + 2 * b]).normalize();
                let toward = (toward - limit.zero * toward.dot(limit.zero)).normalize();
                let straight = Quat::from_rotation_arc(axis, limit.zero);
                let held = limit.within(&still, Quat::from_axis_angle(limit.zero.cross(toward), 60f32.to_radians()) * straight, axis);
                (held * axis).angle_between(limit.zero).to_degrees()
            };
            let thumb = at(&format!("index_01{side}")) - at(&format!("pinky_01{side}"));
            let (to_thumb, to_little) = (most("hand", thumb), most("hand", -thumb));
            let out = Vec3::X * if side == "_l" { 1.0 } else { -1.0 };
            let (knee_out, knee_in) = (most("calf", out), most("calf", -out));
            // Большой палец смотрит чуть в сторону от чистого «вбок», поэтому выходит немного больше 20 и 30.
            assert!((18.0..27.0).contains(&to_thumb) && (28.0..38.0).contains(&to_little), "{side}: к большому пальцу {to_thumb:.0}, к мизинцу {to_little:.0}");
            assert!((2.9..3.3).contains(&knee_in) && (4.4..4.8).contains(&knee_out), "{side}: колено наружу {knee_out:.1}, внутрь {knee_in:.1}");
        }
    }
}
