//! Скелет: спокойная стойка и лёгкое движение.

use crate::model::{Bone, Model};
use crate::shape::Shape;
use glam::{Mat4, Quat, Vec3};

/// Что сейчас делает персонаж.
#[derive(Clone, Copy, Default)]
pub struct Motion {
    /// Время в секундах, для дыхания. При 0 персонаж неподвижен.
    pub time: f32,
    /// Куда повёрнута голова: вправо-влево и вверх-вниз, в радианах.
    pub head: [f32; 2],
    /// Сутулость: 0 прямая спина, 1 согнутая, 2 скрюченная.
    pub stoop: f32,
    /// Шаг на месте: где сейчас ноги (полный круг, два шага, это 2π) и размах от 0 до 1.
    pub step: f32,
    pub stride: f32,
    /// Прыжок: насколько согнуты колени, 0..1, и на сколько десятков сантиметров ступни над полом.
    pub squat: f32,
    pub air: f32,
    /// В белье: руки висят ближе к телу, одежды под ними нет.
    pub undressed: bool,
    /// Куда сейчас качнулся живот (`flesh::Wobble::sway`): руки он отодвигает.
    pub sway: [Vec3; 2],
}

/// Что делает персонаж. В движении видно, как ведут себя живот и одежда.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Activity {
    #[default]
    Stand,
    Walk,
    Hop,
}

impl Activity {
    /// Движение через `time` секунд после начала. Разгоняется плавно.
    pub fn motion(self, time: f32) -> Motion {
        let ease = |from: f32, to: f32| { let t = ((time - from) / (to - from)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        match self {
            Activity::Stand => Motion::default(),
            // 108 шагов в минуту: обычная ходьба.
            Activity::Walk => Motion { step: time * 0.9 * std::f32::consts::TAU, stride: ease(0.0, 0.7), ..Default::default() },
            Activity::Hop => {
                let t = time % HOP;
                let bend = |from: f32, to: f32| { let u = ((t - from) / (to - from)).clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) };
                // Присел, оттолкнулся, полёт под тяжестью, приземлился на согнутые ноги, выпрямился.
                let fly = ((t - 0.45) / FLIGHT).clamp(0.0, 1.0);
                let push = ((t - 0.30) / 0.15).clamp(0.0, 1.0);
                let squat = 0.62 * bend(0.0, 0.30) * (1.0 - push * push) + 0.55 * bend(0.45 + FLIGHT, 0.60 + FLIGHT) * (1.0 - bend(0.62 + FLIGHT, 1.10 + FLIGHT));
                Motion { squat, air: 98.1 * 0.5 * FLIGHT * FLIGHT * fly * (1.0 - fly), ..Default::default() }
            }
        }
    }
}

/// Насколько провисшая голова наклоняет низ и верх шеи, в радианах.
const DROOP: [f32; 2] = [0.26, 0.10];
/// На какую долю у горбатых втянута в плечи шея.
const SUNK: f32 = 0.30;
/// Сколько длится один прыжок с отдыхом и сколько из этого полёт, в секундах. За 0,36 с поднимаются на 16 см.
const HOP: f32 = 2.6;
const FLIGHT: f32 = 0.36;

/// Своя сутулость человека: зависит от возраста и генов.
pub use genofond_core::posture::stoop;

/// Номера таза и бёдер. Те же числа в шейдере, функция `held`.
pub const PELVIS: usize = 1;
pub const THIGHS: [usize; 2] = [3, 4];

/// Матрица одной точки: смесь костей, за которыми она движется. `held`: какую долю бедра в ней заменяет таз.
pub fn hold(model: &Model, bones: &[Mat4], point: usize, held: f32) -> Mat4 {
    model.bone[point].iter().zip(model.weight[point]).fold(Mat4::ZERO, |sum, (bone, weight)| {
        let (bone, weight) = (*bone as usize, weight as f32 / 255.0);
        let by_pelvis = if THIGHS.contains(&bone) { held } else { 0.0 };
        sum + (bones[bone] * (1.0 - by_pelvis) + bones[PELVIS] * by_pelvis) * weight
    })
}

/// Насколько живот тянет вперёд: 0 у стройного.
fn sway_back(belly: f32) -> f32 {
    ((belly - 0.50) / 1.6).clamp(0.0, 1.25)
}

/// Наклон таза вперёд от живота, в радианах. `belly`: на сколько живот выдаётся против обычного.
pub fn pelvis_tilt(belly: f32) -> f32 {
    0.13 * sway_back(belly)
}

/// Матрицы костей: переводят точку из позы А в текущую позу.
pub fn bones(model: &Model, shape: &Shape, motion: Motion) -> Vec<Mat4> {
    let (turn, place) = turns(model, shape, motion);
    (0..turn.len()).map(|i| Mat4::from_translation(place[i]) * Mat4::from_quat(turn[i]) * Mat4::from_translation(-shape.points[model.joints + 2 * i])).collect()
}

/// Поза: насколько каждая кость повёрнута от позы А и где её начало.
pub fn turns(model: &Model, shape: &Shape, motion: Motion) -> (Vec<Quat>, Vec<Vec3>) {
    let joint = |b: usize| (shape.points[model.joints + 2 * b], shape.points[model.joints + 2 * b + 1]);
    let breath = (motion.time * 1.7).sin();
    let sway = (motion.time * 0.6).sin();
    let mut turn = vec![Quat::IDENTITY; model.bones.len()];
    let mut place = vec![Vec3::ZERO; model.bones.len()];
    // Большой живот тянет вперёд: таз наклоняется, поясница прогибается, плечи уходят назад,
    // ноги встают шире. Сутулость при этом остаётся наверху спины.
    let sway_back = sway_back(shape.belly);
    let low_stoop = motion.stoop * (1.0 - 0.75 * sway_back.min(1.0));
    // На сколько сутулость наклонила верх груди.
    let hump = 0.12 * low_stoop + 0.06 * low_stoop * low_stoop + 0.15 * motion.stoop + 0.02 * motion.stoop * motion.stoop;
    // Свой изгиб спины: плюс сильнее прогнута поясница и круглее верх, минус спина плоская.
    // У женщин поясница прогнута сильнее.
    let arch = shape.arch + 0.35 * shape.womanly;
    // Женщина стоит, перенеся вес на одну ногу: таз с той стороны выше, другая нога расслаблена и чуть согнута. Так фигура
    // читается плавной S-линией, а не доской. В движении, у полных и у сутулых этого нет.
    let rest = shape.womanly * (1.0 - motion.stride) * (1.0 - motion.squat / 0.2).clamp(0.0, 1.0) * (1.0 - motion.stoop).clamp(0.0, 1.0) * shape.narrow;
    // Насколько бока шире плеч: 0 у стройного, 1 у очень полного.
    let propped = {
        let shoulder = joint(model.bone_index("upperarm_l")).0;
        let wide = shape.flanks[1][0].iter().map(|&i| shape.points[i as usize]).filter(|p| p.y > joint(PELVIS).0.y).map(|p| p.x).fold(0.0, f32::max);
        let t = ((wide / shoulder.x - 0.90) / 0.40).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    // Левая и правая рука: предплечье считается вместе с плечом.
    let mut arms = [Arm::default(); 2];
    // Как плечо висит ещё без поворота вокруг своей оси.
    let mut hung = [Quat::IDENTITY; 2];
    // Ноги шагают по очереди: одна идёт вверх, на другой стоят. Руки качаются навстречу.
    let phase = |left: f32| (motion.step + if left < 0.0 { std::f32::consts::PI } else { 0.0 }).sin();
    // Тяжёлый человек поднимает ноги ниже.
    let raise = |left: f32| motion.stride * phase(left).max(0.0).powf(1.3) * (1.0 - 0.10 * propped);
    // Походка разная: у женщин таз сильнее качается и поворачивается, а грудная клетка и голова держатся ровнее
    // (Bruening и др., 2020; размах подобран на глаз). Над поднятой ногой таз опускается.
    let more = |man: f32, woman: f32| man + (woman - man) * shape.womanly;
    let (turning, squat) = (more(0.05, 0.085) * motion.stride * phase(1.0), motion.squat);
    let roll = -more(0.028, 0.070) * motion.stride * phase(1.0) - 0.045 * rest;
    // Кисть висит свободно: ладонь повёрнута к бедру, тыльная сторона наружу и чуть вперёд.
    let palm = |left: f32| {
        let side = if left > 0.0 { "_l" } else { "_r" };
        let [wrist, index, pinky] = ["hand", "index_01", "pinky_01"].map(|b| joint(model.bone_index(&format!("{b}{side}"))).0);
        (index - wrist).cross(pinky - wrist).normalize_or(Vec3::X) * left
    };

    for (i, bone) in model.bones.iter().enumerate() {
        let (start, end) = joint(i);
        let parent = bone.parent.map_or(Quat::IDENTITY, |p| turn[p]);
        let direction = (end - start).normalize_or(Vec3::Y);
        let name = bone.name.as_str();
        let left = if name.ends_with("_r") { -1.0 } else { 1.0 };
        let toward = |x: f32, y: f32, z: f32| Quat::from_rotation_arc(direction, Vec3::new(x * left, y, z).normalize());
        turn[i] = match &name[..name.len().saturating_sub(2)] {
            "upperarm" => {
                let p = bone.parent.expect("плечо держится за ключицу");
                let shoulder = place[p] + turn[p] * (start - joint(p).0);
                // Туловище и бёдра уже стоят в позе: смотрим, где теперь бока.
                let wall: Vec<Vec3> = shape.flanks[motion.undressed as usize][(left < 0.0) as usize].iter().map(|&point| {
                    let (point, mut at) = (point as usize, Vec3::ZERO);
                    for (b, w) in model.bone[point].iter().zip(model.weight[point]).filter(|(_, w)| *w > 0) {
                        let b = *b as usize;
                        let by_pelvis = if THIGHS.contains(&b) { shape.soft[point].held } else { 0.0 };
                        for (b, part) in [(b, 1.0 - by_pelvis), (PELVIS, by_pelvis)] {
                            at += (place[b] + turn[b] * (shape.points[point] - joint(b).0)) * (part * w as f32 / 255.0);
                        }
                    }
                    let loose = if motion.undressed { shape.soft[point].loose } else { shape.soft[point].loose_dressed };
                    at += motion.sway[0] * loose + motion.sway[1] * loose * loose;
                    Vec3::new(at.x * left, at.y, at.z)
                }).collect();
                let side = &name[name.len() - 2..];
                let [elbow, wrist, tip] = ["lowerarm", "hand", "middle_03"].map(|b| joint(model.bone_index(&format!("{b}{side}"))));
                let swing = [-0.34 * more(1.0, 1.2) * motion.stride * phase(left) - 0.45 * squat, 0.26 * motion.stoop + motion.stride * (0.16 + 0.04 * phase(left)) + 0.55 * squat];
                let arm = Arm::hang(&wall, Vec3::new(shoulder.x * left, shoulder.y, shoulder.z), [elbow.0.distance(start), wrist.0.distance(elbow.0), tip.1.distance(wrist.0)],
                    shape.carry, swing, if motion.undressed { 0.12 } else { 0.135 + 0.02 * motion.stride.max(squat) });
                arms[(left < 0.0) as usize] = arm;
                hung[(left < 0.0) as usize] = toward(arm.upper[0] + breath * 0.004, -1.0, arm.upper[1]);
                let hangs = hung[(left < 0.0) as usize];
                // Вокруг своей оси плечевая кость повёрнута внутрь: локтевая ямка смотрит вперёд и к телу.
                let along = hangs * direction;
                let front = (Vec3::Z - along * along.z).normalize();
                let pit = front * arm.inward.cos() + along.cross(front) * (left * arm.inward.sin());
                let now = hangs * Elbow::of(direction, (wrist.0 - elbow.0).normalize(), shape.carry, left).pit;
                Quat::from_axis_angle(along, now.cross(pit).dot(along).atan2(now.dot(pit))) * hangs
            }
            // Дельта держится за лопатку и ключицу: вместе с костью она поворачивается только немного.
            "deltoid" => {
                let whole = turn[model.bone_index(if left > 0.0 { "upperarm_l" } else { "upperarm_r" })];
                hung[(left < 0.0) as usize].slerp(whole, 0.25)
            }
            // В позе А локоть согнут на 46°. Разгибаем его вокруг оси, на которой он держится, и больше никак не вертим.
            "lowerarm" => {
                let (arm, upper) = (arms[(left < 0.0) as usize], joint(bone.parent.expect("предплечье держится за плечо")));
                let elbow = Elbow::of((upper.1 - upper.0).normalize(), direction, shape.carry, left);
                parent * Quat::from_axis_angle(elbow.axis, arm.bend - elbow.bend)
            }
            // Та же кость, но уже повёрнутая вместе с кистью: к запястью предплечье переходит на неё. В позе А кисть
            // стоит ровно посередине между «ладонью вверх» и «ладонью вниз», в покое так и остаётся.
            "forearm" | "hand" => {
                let arm = arms[(left < 0.0) as usize];
                let along = if name.starts_with('f') { direction } else { let fore = joint(bone.parent.expect("кисть держится за предплечье")); (fore.1 - fore.0).normalize() };
                let turned = parent * Quat::from_axis_angle(along, left * arm.palm);
                if name.starts_with('f') {
                    turned
                } else {
                    // Кисть висит: от тяжести она чуть уходит к мизинцу и чуть разогнута.
                    let back = palm(left);
                    turned * Quat::from_axis_angle(back, 0.14 * left) * Quat::from_axis_angle(back.cross(direction).normalize_or(Vec3::X), 0.05)
                }
            }
            "thigh" => toward(0.040 - CLOSER * shape.narrow + 0.02 * motion.stoop + 0.05 * sway_back + rest * if left > 0.0 { 0.030 } else { -0.014 }, -1.0, 0.16 * rest * left.max(0.0) + 0.02 + 0.05 * motion.stoop + 0.055 * motion.stoop * motion.stoop + 0.78 * raise(left) + 0.95 * squat),
            "calf" => toward(0.050 - 0.9 * CLOSER * shape.narrow, -1.0, -0.15 * rest * left.max(0.0) - 0.05 - 0.07 * motion.stoop - 0.055 * motion.stoop * motion.stoop - 0.60 * raise(left) - 0.30 * squat),
            "foot" | "ball" => Quat::from_rotation_y((0.12 + 0.14 * sway_back + 0.14 * rest * left.max(0.0)) * left) * Quat::from_rotation_x(0.42 * raise(left) + 0.35 * (motion.air / 1.6).min(1.0)),
            // Плечи опущены и чуть подались вперёд: так стоят, когда ничего не напрягают. У полного руки лежат на
            // боках, и бока держат плечи выше.
            "clavicle" => parent * Quat::from_rotation_z((0.012 * breath - 0.12 + 0.07 * propped) * left) * Quat::from_rotation_y(-0.03 * left),
            _ => match name {
                "pelvis" => Quat::from_rotation_y(-turning) * Quat::from_rotation_z(roll) * Quat::from_rotation_x(pelvis_tilt(shape.belly) + 0.07 * arch + 0.30 * squat),
                "spine_01" => Quat::from_rotation_x(0.05 * low_stoop * low_stoop - 0.12 * sway_back - 0.05 * arch + 0.34 * squat),
                "spine_02" => Quat::from_rotation_y(turning) * Quat::from_rotation_z(0.020 * rest - 0.35 * (1.0 - shape.womanly) * roll) * Quat::from_rotation_x(0.34 * squat + 0.008 * breath + 0.12 * low_stoop + 0.06 * low_stoop * low_stoop - 0.22 * sway_back - 0.13 * arch),
                "spine_03" => parent * Quat::from_rotation_x(0.010 * breath + 0.15 * motion.stoop + 0.02 * motion.stoop * motion.stoop + 0.13 * sway_back + 0.17 * arch),
                // Шея горбатого идёт дугой: низ её продолжает горб, верх поднимается, а голова через силу смотрит прямо вперёд (слова
                // владельца, 30.12). У стариков она ещё и провисает: ослабевшая шея не держит голову.
                "neck_01" => Quat::from_rotation_x((0.95 * hump + DROOP[0] * shape.droop).min(1.00)) * Quat::from_rotation_y(motion.head[0] * 0.25 + sway * 0.008) * Quat::from_rotation_x(-motion.head[1] * 0.25),
                "neck_02" => Quat::from_rotation_x((0.14 * hump + DROOP[1] * shape.droop).min(0.60)) * Quat::from_rotation_y(motion.head[0] * 0.60 + sway * 0.015) * Quat::from_rotation_x(-motion.head[1] * 0.60),
                "head" => Quat::from_rotation_y(motion.head[0] + sway * 0.02) * Quat::from_rotation_x(-motion.head[1] + breath * 0.004),
                _ if is_finger(name) => {
                    let (index, pinky) = (joint(model.bone_index(&format!("index_01{}", &name[name.len() - 2..]))).0,
                                          joint(model.bone_index(&format!("pinky_01{}", &name[name.len() - 2..]))).0);
                    // Вокруг этой оси пальцы сгибаются к ладони.
                    let across = (pinky - index).normalize_or(Vec3::Z);
                    // Расслабленные пальцы полусогнуты, мизинец сильнее указательного, и не растопырены.
                    let finger = ["index", "middle", "ring", "pinky"].iter().position(|f| name.starts_with(f));
                    let first = name.contains("_01");
                    parent * if let Some(finger) = finger {
                        let curl = if first { [0.17, 0.22, 0.27, 0.32][finger] } else if name.contains("_02") { [0.30, 0.35, 0.39, 0.42][finger] } else { 0.18 };
                        let bend = Quat::from_axis_angle(across * left, curl);
                        if first {
                            let middle = joint(model.bone_index(&format!("middle_01{}", &name[name.len() - 2..])));
                            let along = (middle.1 - middle.0).normalize_or(direction);
                            bend * Quat::from_rotation_arc(direction, direction.lerp(along, 0.6).normalize())
                        } else {
                            bend
                        }
                    } else {
                        // У модели большой палец развёрнут подушечкой к остальным и чуть согнут, но отставлен, как при хвате.
                        // В опущенной руке он ложится к указательному, а сгиб остаётся в ту же сторону.
                        let (hand_start, hand_end) = joint(bone.parent.expect("палец растёт из кисти"));
                        if first {
                            let along = joint(model.bone_index(&format!("middle_01{}", &name[name.len() - 2..]))).0 - hand_start;
                            let back = palm(left);
                            Quat::from_axis_angle(back * direction.cross(along).dot(back).signum(), 0.42)
                        } else {
                            Quat::from_axis_angle((hand_end - hand_start).cross(end - start).normalize_or(across), 0.08)
                        }
                    }
                }
                _ => parent,
            },
        };
        // Дальше, чем позволяет сустав, кость не повернётся. Спину сгибают годы, а не движение, её не трогаем.
        if let Some(limit) = shape.joints.get(i).copied().flatten().filter(|_| !["spine", "neck", "head"].iter().any(|n| name.starts_with(n))) {
            turn[i] = limit.within(&turn, turn[i], direction);
        }
        place[i] = match bone.parent {
            // На вытянутой шее горбатому голову не удержать: шея втянута в плечи, обе её половины поровну (слова владельца, 30.12).
            Some(p) if matches!(name, "neck_02" | "head") => place[p] + turn[p] * (start - joint(p).0) * (1.0 - SUNK * ((motion.stoop - 0.1) / 0.8).clamp(0.0, 1.0)),
            Some(p) => place[p] + turn[p] * (start - joint(p).0),
            None => start,
        };
    }
    // Ноги сошлись, таз опустился: возвращаем на пол ту ступню, которая ниже.
    let lift = ["foot_l", "foot_r"].map(|name| { let ankle = model.bone_index(name); joint(ankle).0.y - place[ankle].y }).into_iter().fold(f32::MIN, f32::max) + motion.air;
    place.iter_mut().for_each(|p| p.y += lift);
    (turn, place)
}

/// Насколько стройная женщина сводит ноги против широкой стойки, тангенс угла. То же число в `инструменты/модель/trunk.py`.
pub const CLOSER: f32 = 0.045;

/// 1 у взрослой женщины, 0 у мужчины и у ребёнка. Скелеты разные не только размерами: стоят и ходят они тоже по-разному.
pub fn womanly(p: &genofond_core::Person) -> f32 {
    if p.sex == genofond_core::Sex::Female { ((p.age - genofond_core::person::ADULT) / 1.5).clamp(0.0, 1.0) } else { 0.0 }
}

/// Стойка: стройные женщины ставят ноги почти вместе, бёдра у них плавно сходятся к коленям. Мужчины стоят шире, полным мешают ляжки.
pub fn narrow(p: &genofond_core::Person) -> f32 {
    let ramp = |a: f32, b: f32, x: f32| ((x - a) / (b - a)).clamp(0.0, 1.0);
    let slim = 1.0 - ramp(54.0, 78.0, p.weight);
    0.25 * slim + if p.sex == genofond_core::Sex::Female { 0.75 * slim * womanly(p) } else { 0.0 }
}

/// Локоть в позе А: куда смотрит локтевая ямка, вокруг какой оси он гнётся и насколько уже согнут.
pub struct Elbow {
    pub pit: Vec3,
    /// Поворот вокруг неё на положительный угол сгибает локоть.
    pub axis: Vec3,
    pub bend: f32,
}

impl Elbow {
    /// `upper` и `fore`: куда смотрят плечо и предплечье. Предплечье всегда отклонено от плеча наружу на угол `carry`,
    /// остальное это сгиб.
    pub fn of(upper: Vec3, fore: Vec3, carry: f32, left: f32) -> Elbow {
        let straight = (upper.dot(fore) / carry.cos()).clamp(-1.0, 1.0);
        let bend = straight.acos();
        let aside = (fore - upper * upper.dot(fore)).normalize_or(Vec3::Z);
        let pit = Quat::from_axis_angle(upper, left * carry.sin().atan2(carry.cos() * bend.sin())) * aside;
        Elbow { pit, axis: upper.cross(pit).normalize(), bend }
    }
}

/// Где сейчас лицо: середина головы в текущей позе. Сюда смотрит камера.
pub fn face(model: &Model, shape: &Shape, bones: &[Mat4]) -> Vec3 {
    let head = model.bone_index("head");
    let neck = shape.points[model.joints + 2 * head];
    bones[head].transform_point3(neck + Vec3::new(0.0, 0.36, 0.45) * shape.head_scale)
}

/// Кости руки без пальцев.
pub(crate) const ARM: [&str; 5] = ["upperarm", "deltoid", "lowerarm", "forearm", "hand"];

pub(crate) fn is_finger(name: &str) -> bool {
    ["thumb", "index", "middle", "ring", "pinky"].iter().any(|f| name.starts_with(f))
}

/// Точки боков по высотам, без рук: сначала у одетого, потом у раздетого (кожа и бельё), слева и справа.
/// У каждого человека дальше всего вбок торчит что-то своё, `widest` это находит.
pub struct Flanks([[Vec<Vec<u16>>; 2]; 2]);

/// Самые дальние вбок точки одного человека, в том же порядке. Мимо них проходят опущенные руки.
pub type Walls = [[Vec<u16>; 2]; 2];

impl Flanks {
    /// `layers`: треугольники верхней одежды и треугольники кожи с бельём.
    pub fn new(rest: &[Vec3], bones: &[Bone], bone: &[[u8; 4]], weight: &[[u8; 4]], layers: [Vec<u16>; 2]) -> Flanks {
        // От середины бедра до груди. Выше рука и так лежит на боку.
        const SLICE: f32 = 0.3;
        let (low, high) = (-3.0, 3.9);
        let arm: Vec<bool> = bones.iter().map(|b| is_finger(&b.name) || ARM.iter().any(|n| b.name.starts_with(n))).collect();
        Flanks(layers.map(|mut points| {
            points.sort_unstable();
            points.dedup();
            let mut slices = [(); 2].map(|_| vec![vec![]; ((high - low) / SLICE) as usize + 1]);
            for i in points {
                let p = rest[i as usize];
                let free = bone[i as usize].iter().zip(weight[i as usize]).all(|(b, w)| w == 0 || !arm[*b as usize]);
                if free && (low..high).contains(&p.y) && p.x.abs() > 0.5 {
                    slices[(p.x < 0.0) as usize][((p.y - low) / SLICE) as usize].push(i);
                }
            }
            slices
        }))
    }

    /// Бока не плоские: на каждой высоте берём по самой дальней точке в нескольких местах от спины к животу.
    pub fn widest(&self, points: &[Vec3]) -> Walls {
        const PLACES: usize = 7;
        let at = |i: u16| points[i as usize];
        self.0.each_ref().map(|layer| layer.each_ref().map(|side| side.iter().flat_map(|slice| {
            let (back, front) = slice.iter().fold((f32::MAX, f32::MIN), |(a, b), &i| (a.min(at(i).z), b.max(at(i).z)));
            let mut far: [Option<u16>; PLACES] = [None; PLACES];
            for &i in slice {
                let place = &mut far[(((at(i).z - back) / (front - back).max(1e-3) * PLACES as f32) as usize).min(PLACES - 1)];
                if place.is_none_or(|best| at(best).x.abs() < at(i).x.abs()) {
                    *place = Some(i);
                }
            }
            far.into_iter().flatten()
        }).collect()))
    }
}

/// Как рука висит вдоль тела. Углы покоя сняты с людей, которые стояли в томографе с опущенными руками (Yoshida и др.,
/// 2022, 158 рук, числа в KNOWLEDGE.md): локоть согнут на 15,5°, предплечье отклонено от плеча наружу на 8–10°, плечевая
/// кость повёрнута внутрь на 38°, а предплечье ровно посередине между «ладонью вверх» и «ладонью вниз».
#[derive(Clone, Copy, Default)]
struct Arm {
    /// Куда идёт плечо: в сторону и вперёд (тангенсы углов от вертикали).
    upper: [f32; 2],
    /// Насколько плечевая кость повёрнута внутрь: столько градусов от «вперёд» до локтевой ямки.
    inward: f32,
    /// Сгиб локтя.
    bend: f32,
    /// Поворот ладони от середины: плюс это тыльной стороной вперёд.
    palm: f32,
}

/// Покой: поворот плечевой кости внутрь и сгиб локтя.
const INWARD: f32 = 0.64;
const BENT: f32 = 0.27;
/// Меньше этого плечо от туловища не отведено (тангенс угла).
const SLIM: f32 = 0.07;

impl Arm {
    /// Ставит руку так, чтобы она прошла мимо боков и бёдер, а не сквозь них. `wall`: точки боков (вбок, вверх,
    /// вперёд), `long`: длина плеча, предплечья и кисти с пальцами, `carry`: насколько предплечье отклонено от плеча
    /// наружу, `swing`: мах плеча вперёд и добавка к сгибу локтя, `thick`: сколько места от оси предплечья до бока, в
    /// долях его длины (в рукаве больше).
    ///
    /// Локоть гнётся только вперёд, поэтому куда уйдёт предплечье, решает поворот плечевой кости: чем сильнее она
    /// повёрнута внутрь, тем ближе кисть к телу. Широкие бёдра рука сначала обходит этим поворотом, потом плечом.
    ///
    /// У полных рука не висит прямой палкой. Плечо лежит на боку и отведено им наружу, локоть чуть позади, а
    /// предплечье тянет вниз: от локтя оно идёт внутрь и немного вперёд, и кисть ложится на бедро спереди-сбоку.
    fn hang(wall: &[Vec3], shoulder: Vec3, long: [f32; 3], carry: f32, swing: [f32; 2], thick: f32) -> Arm {
        /// Меньше этого плечо внутрь не повёрнуто: вместо него в сторону уходит вся рука.
        const LEAST: f32 = 0.50;
        let [long, fore, hand] = long;
        let near = || wall.iter().map(|w| (shoulder.y - w.y, w.x - shoulder.x, w.z - shoulder.z)).filter(|(down, ..)| *down > 0.45 * long && *down < long + fore + hand);
        let wide = near().filter(|(down, ..)| *down < long + 0.4 * fore).map(|(down, out, _)| (out + thick * fore) / down).fold(0.0, f32::max);
        let rests = { let t = ((wide - 0.10) / 0.22).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        // Мягкое плечо прижато к мягкому боку. Кисти нужно больше места: к бедру согнуты пальцы и смотрит большой палец.
        // Числа сняты с готовой кисти: внутрь от оси предплечья она занимает до трети его длины.
        let room = |d: f32| fore * (thick + (0.185 + 0.07 * rests) * (2.0 * (d - fore) / hand).clamp(0.0, 1.0).sqrt());
        let (inward, bend) = (INWARD + 0.36 * rests, BENT + 0.22 * rests + swing[1]);
        // Куда идёт предплечье от плеча, если оно повёрнуто внутрь на такой угол: наружу и вперёд.
        let (folds, aside) = (carry.cos() * bend.sin(), carry.sin());
        let (out_by, front_by) = (|turned: f32| aside * turned.cos() - folds * turned.sin(), |turned: f32| folds * turned.cos() + aside * turned.sin());
        let most = out_by(LEAST);
        let back = -0.055 - 0.07 * rests + swing[0];
        let ahead = [back, back + front_by(inward)];
        // Рука круглая, а ладонь плоская и повёрнута к бедру: чем дальше точка бока вперёд или назад от неё,
        // тем меньше она мешает. `upper`: на сколько локоть ниже плеча.
        let blocks = |upper: f32, down: f32, out: f32, front: f32| {
            let d = (down - upper).max(0.0);
            // Кисть шире руки, а большой палец торчит от неё вперёд.
            let hand_here = ((d - 0.88 * fore) / (0.35 * hand)).clamp(0.0, 1.0);
            let hangs = ahead[0] * down.min(upper) + ahead[1] * d + 0.09 * fore * hand_here;
            let palm = fore * (0.04 + 0.18 * hand_here);
            let (r, off) = (room(d), ((front - hangs).abs() - palm).max(0.0) / (0.16 * fore + 0.5 * room(d)));
            (d, out + r - r * off * off)
        };
        // Чем сильнее плечо отведено, тем выше локоть, а от этого зависит, насколько его отводить.
        let (mut open, mut upper) = (SLIM, long);
        for _ in 0..4 {
            upper = long / (1.0 + open * open + ahead[0] * ahead[0]).sqrt();
            open = near().map(|(down, out, front)| { let (d, out) = blocks(upper, down, out, front); (out - most * d) / down }).fold(SLIM, f32::max).min(0.60);
        }
        let natural = open + out_by(inward);
        let below = near().map(|(down, out, front)| {
            let (d, out) = blocks(upper, down, out, front);
            natural + ((out - open * upper) / d.max(0.2) - natural).max(0.0) * ((d - 0.12 * fore) / (0.25 * fore)).clamp(0.0, 1.0)
        }).fold(natural, f32::max);
        // Обратно: какой поворот плеча даёт предплечью такой наклон.
        let turned = (((below - open) / folds.hypot(aside)).clamp(-1.0, 1.0).acos() - folds.atan2(aside)).clamp(LEAST, inward);
        // Если плечо повёрнуто внутрь меньше, ладонь к бедру поворачивает предплечье: так же связаны эти углы у людей.
        Arm { upper: [open, ahead[0]], inward: turned, bend, palm: 0.5 * (INWARD - turned).max(0.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use genofond_core::{Person, Sex};

    /// Руки проходят мимо тела и одежды, а не сквозь них: стоя, в шаге и в прыжке, у стройных, толстых и детей.
    /// Из каждой точки руки пускаем луч наружу: если первой он встречает кожу изнутри, точка внутри тела.
    #[test]
    fn arms_pass_around_the_body_and_not_through_it() {
        let model = Model::load();
        let corners = |parts: &[&str]| -> Vec<[usize; 3]> {
            parts.iter().flat_map(|n| model.triangles[model.part(n).start as usize..model.part(n).end as usize].chunks_exact(3)).map(|t| [t[0] as usize, t[1] as usize, t[2] as usize]).collect()
        };
        let share = |i: usize, names: &[&str]| -> f32 {
            model.bone[i].iter().zip(model.weight[i]).filter(|(b, _)| { let n = &model.bones[**b as usize].name; is_finger(n) || names.iter().any(|m| n.starts_with(m)) }).map(|(_, w)| w as f32 / 255.0).sum()
        };
        let mut hands: Vec<usize> = corners(&["skin"]).into_iter().flatten().filter(|&i| share(i, &["lowerarm", "forearm", "hand"]) > 0.9).collect();
        hands.sort_unstable();
        hands.dedup();
        let body = |parts: &[&str]| -> Vec<[usize; 3]> {
            corners(parts).into_iter().filter(|t| t.iter().all(|&i| share(i, &["upperarm", "deltoid", "lowerarm", "forearm", "hand", "clavicle", "head", "neck"]) == 0.0 && (-3.0..5.0).contains(&model.rest[i].y))).collect()
        };
        let walls = [body(&["shirt", "skirt"]), body(&["skin", "shorts"])];
        for (sex, age, weight) in [(Sex::Male, 30.0, 40.0), (Sex::Female, 27.0, 50.0), (Sex::Male, 27.0, 95.0), (Sex::Female, 50.0, 100.0), (Sex::Male, 8.0, 40.0)] {
            let p = Person { sex, age, weight, ..Default::default() };
            let shape = Shape::new(&model, &p);
            for (activity, time) in [(Activity::Stand, 0.0), (Activity::Walk, 1.2), (Activity::Walk, 1.39), (Activity::Walk, 1.94), (Activity::Hop, 0.27)] {
                for undressed in [false, true] {
                    let bones = bones(&model, &shape, Motion { stoop: stoop(&p), undressed, ..activity.motion(time) });
                    let calm = shape.flesh.placed(&model, &shape, &bones, &Default::default());
                    let at = |i: usize| { let m = shape.matrix(&model, &bones, i); calm.place(shape.soft[i], !undressed, m.transform_point3(shape.points[i]), Vec3::Y).0 };
                    let posed: Vec<[Vec3; 3]> = walls[undressed as usize].iter().map(|t| t.map(at)).collect();
                    let (mut deepest, mut place) = (0.0f32, Vec3::ZERO);
                    for q in hands.iter().step_by(3).map(|&i| at(i)) {
                        let out = Vec3::X * q.x.signum();
                        let (mut near, mut inside) = (3.0f32, false);
                        for [a, b, c] in &posed {
                            if q.y < a.y.min(b.y).min(c.y) || q.y > a.y.max(b.y).max(c.y) || q.z < a.z.min(b.z).min(c.z) || q.z > a.z.max(b.z).max(c.z) {
                                continue;
                            }
                            let (e1, e2, s) = (*b - *a, *c - *a, q - *a);
                            let (h, k) = (out.cross(e2), s.cross(e1));
                            let det = e1.dot(h);
                            let (u, v, far) = (s.dot(h) / det, out.dot(k) / det, e2.dot(k) / det);
                            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0 && far < near {
                                (near, inside) = (far, e1.cross(e2).dot(out) > 0.0);
                            }
                        }
                        if inside && near > deepest {
                            (deepest, place) = (near, q);
                        }
                    }
                    // Мягкое чуть прижато к мягкому. На ходу локоть вминается в бок сильнее.
                    let most = if activity == Activity::Stand { 0.08 } else { 0.20 };
                    assert!(deepest < most, "{sex:?} {age} лет, вес {weight}, {activity:?} на {time} с, без одежды: {undressed}: рука вошла в тело на {:.0} мм, место {place:.1}", deepest * 100.0);
                }
            }
        }
    }

    /// У толстого рука не висит прямой палкой: плечо отведено боком наружу, а от локтя она идёт внутрь и вперёд.
    /// Так руки лежат на фото владельца.
    #[test]
    fn a_heavy_person_rests_the_arms_on_the_sides() {
        let model = Model::load();
        let angles = |sex, weight| {
            let p = Person { sex, age: 45.0, weight, ..Default::default() };
            let shape = Shape::new(&model, &p);
            let bones = bones(&model, &shape, Motion::default());
            let at = |name: &str| { let b = model.bone_index(name); bones[b].transform_point3(shape.points[model.joints + 2 * b]) };
            let (upper, fore) = (at("lowerarm_l") - at("upperarm_l"), at("hand_l") - at("lowerarm_l"));
            [upper.x / -upper.y, fore.x / -fore.y, upper.z, fore.z]
        };
        for sex in [Sex::Male, Sex::Female] {
            let ([slim, ..], [upper, fore, back, front]) = (angles(sex, 40.0), angles(sex, 95.0));
            assert!(upper > slim + 0.08 && upper > 0.22, "{sex:?}: плечо отведено на {upper:.2}, у стройного {slim:.2}");
            // У женщин бёдра шире, и предплечье ещё обходит их, но всё равно идёт круче плеча.
            assert!(fore < upper - 0.03 && back < 0.0 && front > 0.3, "{sex:?}: предплечье {fore:.2}, локоть {back:.2}, кисть {front:.2}");
        }
    }

    /// У толстых женщин есть плечи: от шеи до сустава скат пологий, и только за ним рука идёт вниз. Раньше от шеи
    /// до локтя была одна прямая.
    #[test]
    fn shoulders_come_before_the_arms() {
        let model = Model::load();
        for (sex, age, weight) in [(Sex::Female, 25.0, 100.0), (Sex::Female, 50.0, 100.0), (Sex::Female, 75.0, 90.0)] {
            let p = Person { sex, age, weight, ..Default::default() };
            let shape = Shape::new(&model, &p);
            let bones = bones(&model, &shape, Motion { stoop: stoop(&p), undressed: true, ..Default::default() });
            let range = model.part("skin");
            let faces: Vec<[Vec3; 3]> = model.triangles[range.start as usize..range.end as usize].chunks_exact(3).map(|t| [0, 1, 2].map(|k| t[k] as usize))
                .filter(|t| t.iter().all(|&i| model.rest[i].x > 0.3 && (2.5..6.0).contains(&model.rest[i].y))).map(|t| t.map(|i| shape.stand(&model, &bones, i))).collect();
            let at = |name: &str| { let b = model.bone_index(name); bones[b].transform_point3(shape.points[model.joints + 2 * b]) };
            let (shoulder, elbow) = (at("upperarm_l"), at("lowerarm_l"));
            // Самая высокая точка кожи над каждым местом: у шеи, над суставом и дальше наружу.
            let top = |x: f32| faces.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).filter(|(a, b)| (a.x > x) != (b.x > x))
                .map(|(a, b)| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x)).fold(f32::MIN, f32::max);
            // У полных шея широкая, поэтому скат меряем от того места, где она уже кончилась.
            let inner = 0.62 * shoulder.x;
            let slope = (top(inner) - top(shoulder.x)) / (shoulder.x - inner);
            // Само плечо круглое: вниз рука уходит в 6–8 см за суставом.
            let beyond = 0.7 * (elbow.y - shoulder.y).abs().min(1.2);
            let after = (top(shoulder.x) - top(shoulder.x + beyond)) / beyond;
            assert!(slope < 0.55 && after > 0.8 && after > 1.7 * slope, "{sex:?} {age} лет, вес {weight}: скат до плеча {slope:.2}, за плечом {after:.2}");
        }
    }

    /// Расслабленные пальцы согнуты к ладони, а не к тыльной стороне, и предплечье не тянется вперёд.
    #[test]
    fn relaxed_fingers_bend_toward_the_palm() {
        let model = Model::load();
        for (sex, age, weight) in [(Sex::Male, 30.0, 50.0), (Sex::Female, 30.0, 50.0), (Sex::Male, 80.0, 25.0), (Sex::Female, 6.0, 50.0), (Sex::Male, 45.0, 100.0)] {
            let p = Person { sex, age, weight, ..Default::default() };
            let shape = Shape::new(&model, &p);
            let bones = bones(&model, &shape, Motion { stoop: stoop(&p), ..Default::default() });
            for (side, left) in [("_l", 1.0), ("_r", -1.0)] {
                let bone = |name: &str| model.bone_index(&format!("{name}{side}"));
                let ends = |b: usize| (shape.points[model.joints + 2 * b], shape.points[model.joints + 2 * b + 1]);
                let (hand, index, pinky) = (bone("hand"), bone("index_01"), bone("pinky_01"));
                let wrist = ends(hand).0;
                let back = bones[hand].transform_vector3((ends(index).0 - wrist).cross(ends(pinky).0 - wrist) * left).normalize();
                for finger in ["index", "middle", "ring", "pinky"] {
                    let (first, last) = (bone(&format!("{finger}_01")), bone(&format!("{finger}_03")));
                    let (root, tip) = (bones[first].transform_point3(ends(first).0), bones[last].transform_point3(ends(last).1));
                    let toward_back = (tip - root).normalize().dot(back);
                    assert!(toward_back < -0.15, "{age} лет, {finger}{side}: палец согнут к тыльной стороне, {toward_back:.2}");
                }
                let elbow = bones[bone("lowerarm")].transform_point3(ends(bone("lowerarm")).0);
                let ahead = (bones[hand].transform_point3(wrist) - elbow).normalize().z;
                assert!(ahead < 0.45, "{age} лет: предплечье вытянуто вперёд, {ahead:.2}");
            }
        }
    }
}
