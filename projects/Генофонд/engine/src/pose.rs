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
    // Насколько бока шире плеч: 0 у стройного, 1 у очень полного.
    let propped = {
        let shoulder = joint(model.bone_index("upperarm_l")).0;
        let wide = shape.flanks[1][0].iter().map(|&i| shape.points[i as usize]).filter(|p| p.y > joint(PELVIS).0.y).map(|p| p.x).fold(0.0, f32::max);
        let t = ((wide / shoulder.x - 0.90) / 0.40).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    // Левая и правая рука: предплечье считается вместе с плечом.
    let mut arms = [Arm::default(); 2];
    // Ноги шагают по очереди: одна идёт вверх, на другой стоят. Руки качаются навстречу.
    let phase = |left: f32| (motion.step + if left < 0.0 { std::f32::consts::PI } else { 0.0 }).sin();
    let raise = |left: f32| motion.stride * phase(left).max(0.0).powf(1.3);
    let (turning, squat) = (0.06 * motion.stride * phase(1.0), motion.squat);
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
            "upperar" | "upperarm" => {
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
                let arm = Arm::hang(&wall, Vec3::new(shoulder.x * left, shoulder.y, shoulder.z), [elbow.0.distance(start), wrist.0.distance(elbow.0), tip.1.distance(wrist.0)],
                    [-0.34 * motion.stride * phase(left) - 0.45 * squat, 0.26 * motion.stoop + motion.stride * (0.16 - 0.30 * phase(left)) + 0.10 * squat], if motion.undressed { 0.12 } else { 0.155 });
                arms[(left < 0.0) as usize] = arm;
                let hangs = toward(arm.upper[0] + breath * 0.004, -1.0, arm.upper[1]);
                // Локоть гнётся только вперёд, вбок он почти не ходит. Поэтому, чтобы предплечье ушло внутрь, вся рука
                // разворачивается в плече.
                let fore = hangs.inverse() * Vec3::new(arm.fore[0] * left, -1.0, arm.fore[1]).normalize();
                let front = (Vec3::Z - direction * direction.z).normalize();
                let (bends, aside) = (fore.dot(front), fore.dot(front.cross(direction)) * left);
                let inside = aside.atan2(bends) - (0.07 / bends.hypot(aside).max(0.14)).asin();
                hangs * Quat::from_axis_angle(direction, -left * inside.clamp(-0.66, 0.50))
            }
            "lowerarm" => {
                let arm = arms[(left < 0.0) as usize];
                let hang = toward(arm.fore[0], -1.0, arm.fore[1]);
                hang * Quat::from_axis_angle(direction, 0.45 * twist(hang, direction, palm(left), left, arm.rests))
            }
            // Та же кость, но уже повёрнутая вместе с кистью: к запястью предплечье переходит на неё.
            "forearm" => parent * Quat::from_axis_angle(direction, twist(parent, direction, palm(left), left, arms[(left < 0.0) as usize].rests)),
            "hand" => {
                let turned = parent * Quat::from_axis_angle(direction, twist(parent, direction, palm(left), left, arms[(left < 0.0) as usize].rests));
                turned * Quat::from_axis_angle(palm(left).cross(direction).normalize_or(Vec3::X), 0.06)
            }
            "thigh" => toward(0.040 + 0.02 * motion.stoop + 0.05 * sway_back, -1.0, 0.02 + 0.05 * motion.stoop + 0.055 * motion.stoop * motion.stoop + 0.78 * raise(left) + 0.95 * squat),
            "calf" => toward(0.050, -1.0, -0.05 - 0.07 * motion.stoop - 0.055 * motion.stoop * motion.stoop - 0.60 * raise(left) - 0.30 * squat),
            "foot" | "ball" => Quat::from_rotation_y((0.12 + 0.14 * sway_back) * left) * Quat::from_rotation_x(0.42 * raise(left) + 0.35 * (motion.air / 1.6).min(1.0)),
            // Плечи опущены и чуть подались вперёд: так стоят, когда ничего не напрягают. У полного руки лежат на
            // боках, и бока держат плечи выше.
            "clavicle" => parent * Quat::from_rotation_z((0.012 * breath - 0.185 + 0.13 * propped) * left) * Quat::from_rotation_y(-0.03 * left),
            _ => match name {
                "pelvis" => Quat::from_rotation_y(-turning) * Quat::from_rotation_x(pelvis_tilt(shape.belly) + 0.30 * squat),
                "spine_01" => Quat::from_rotation_x(0.05 * low_stoop * low_stoop - 0.12 * sway_back + 0.34 * squat),
                "spine_02" => Quat::from_rotation_y(turning) * Quat::from_rotation_x(0.34 * squat + 0.008 * breath + 0.12 * low_stoop + 0.06 * low_stoop * low_stoop - 0.22 * sway_back),
                "spine_03" => parent * Quat::from_rotation_x(0.010 * breath + 0.15 * motion.stoop + 0.02 * motion.stoop * motion.stoop + 0.13 * sway_back),
                "neck_01" => Quat::from_rotation_x((0.32 * motion.stoop + 0.04 * motion.stoop * motion.stoop).min(1.05)) * Quat::from_rotation_y(motion.head[0] * 0.35 + sway * 0.012) * Quat::from_rotation_x(-motion.head[1] * 0.35),
                "head" => Quat::from_rotation_y(motion.head[0] + sway * 0.02) * Quat::from_rotation_x(-motion.head[1] + breath * 0.004),
                _ if is_finger(name) => {
                    let (index, pinky) = (joint(model.bone_index(&format!("index_01{}", &name[name.len() - 2..]))).0,
                                          joint(model.bone_index(&format!("pinky_01{}", &name[name.len() - 2..]))).0);
                    // Вокруг этой оси пальцы сгибаются к ладони.
                    let across = (pinky - index).normalize_or(Vec3::Z);
                    // Расслабленные пальцы полусогнуты, мизинец сильнее указательного, и не растопырены.
                    let finger = ["index", "middle", "ring", "pinky"].iter().position(|f| name.starts_with(f));
                    let first = name.contains("_01");
                    let Some(finger) = finger else {
                        // У модели он уже лежит как в покое: немного отведён, развёрнут подушечкой к остальным и чуть
                        // согнут. В опущенной руке он только подаётся к указательному, а сгиб остаётся в ту же сторону.
                        let from = bone.parent.expect("палец растёт из кисти");
                        let (hand_start, hand_end) = joint(from);
                        let (axis, angle) = if first {
                            let along = joint(model.bone_index(&format!("middle_01{}", &name[name.len() - 2..]))).0 - hand_start;
                            let back = palm(left);
                            (back * direction.cross(along).dot(back).signum(), 0.26)
                        } else {
                            ((hand_end - hand_start).cross(end - start).normalize_or(across), 0.08)
                        };
                        turn[i] = parent * Quat::from_axis_angle(axis, angle);
                        place[i] = place[from] + turn[from] * (start - hand_start);
                        continue;
                    };
                    let curl = if first { [0.17, 0.22, 0.27, 0.32][finger] } else if name.contains("_02") { [0.30, 0.35, 0.39, 0.42][finger] } else { 0.18 };
                    let bend = Quat::from_axis_angle(across * left, curl);
                    if first {
                        let middle = joint(model.bone_index(&format!("middle_01{}", &name[name.len() - 2..])));
                        let along = (middle.1 - middle.0).normalize_or(direction);
                        parent * bend * Quat::from_rotation_arc(direction, direction.lerp(along, 0.6).normalize())
                    } else {
                        parent * bend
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
            Some(p) => place[p] + turn[p] * (start - joint(p).0),
            None => start,
        };
    }
    // Ноги сошлись, таз опустился: возвращаем на пол ту ступню, которая ниже.
    let lift = ["foot_l", "foot_r"].map(|name| { let ankle = model.bone_index(name); joint(ankle).0.y - place[ankle].y }).into_iter().fold(f32::MIN, f32::max) + motion.air;
    place.iter_mut().for_each(|p| p.y += lift);
    (turn, place)
}

/// На какой угол повернуть руку вокруг её оси, чтобы ладонь смотрела на бедро. `back`: куда у нейтрального
/// тела смотрит тыльная сторона ладони, `turned`: как рука уже повёрнута. У полных кисть повёрнута тыльной
/// стороной вперёд: плечо лежит на боку, и вся рука развёрнута внутрь.
fn twist(turned: Quat, axis: Vec3, back: Vec3, left: f32, rests: f32) -> f32 {
    let want = turned.inverse() * Vec3::new((0.90 - 0.32 * rests) * left, 0.05, 0.42 + 0.40 * rests);
    let flat = |v: Vec3| (v - axis * v.dot(axis)).normalize_or(Vec3::X);
    let (from, to) = (flat(back), flat(want));
    from.cross(to).dot(axis).atan2(from.dot(to))
}

/// Где сейчас лицо: середина головы в текущей позе. Сюда смотрит камера.
pub fn face(model: &Model, shape: &Shape, bones: &[Mat4]) -> Vec3 {
    let head = model.bone_index("head");
    let neck = shape.points[model.joints + 2 * head];
    bones[head].transform_point3(neck + Vec3::new(0.0, 0.36, 0.45) * shape.head_scale)
}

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
        let arm: Vec<bool> = bones.iter().map(|b| is_finger(&b.name) || ["upperarm", "lowerarm", "forearm", "hand"].iter().any(|n| b.name.starts_with(n))).collect();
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

/// Как рука висит вдоль тела: плечо и предплечье, в сторону и вперёд (тангенсы углов от вертикали).
#[derive(Clone, Copy, Default)]
struct Arm {
    upper: [f32; 2],
    fore: [f32; 2],
    /// Насколько плечо лежит на боку: 0 у стройного, 1 у очень полного.
    rests: f32,
}

impl Arm {
    /// Ставит руку так, чтобы она прошла мимо боков и бёдер, а не сквозь них. `wall`: точки боков (вбок, вверх,
    /// вперёд), `long`: длина плеча, предплечья и кисти с пальцами, `swing`: мах плеча и предплечья вперёд,
    /// `thick`: сколько места от оси предплечья до бока, в долях его длины (в рукаве больше).
    ///
    /// У полных рука не висит прямой палкой. Плечо лежит на боку и отведено им наружу, локоть чуть позади, а
    /// предплечье тянет вниз: от локтя оно идёт внутрь и немного вперёд, и кисть ложится на бедро спереди-сбоку.
    fn hang(wall: &[Vec3], shoulder: Vec3, long: [f32; 3], swing: [f32; 2], thick: f32) -> Arm {
        /// Дальше этого локоть вбок не гнётся: вместо него в сторону уходит вся рука.
        const BEND: f32 = 0.12;
        let [long, fore, hand] = long;
        let near = || wall.iter().map(|w| (shoulder.y - w.y, w.x - shoulder.x, w.z - shoulder.z)).filter(|(down, ..)| *down > 0.45 * long && *down < long + fore + hand);
        let wide = near().filter(|(down, ..)| *down < long + 0.4 * fore).map(|(down, out, _)| (out + thick * fore) / down).fold(0.0, f32::max);
        let rests = { let t = ((wide - 0.10) / 0.22).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        // Мягкое плечо прижато к мягкому боку. Кисти нужно больше места: пальцы согнуты к бедру, а у толстых на него
        // ещё смотрит большой палец.
        let room = |d: f32| fore * (thick + (0.245 + 0.06 * rests) * ((d - fore) / hand).clamp(0.0, 1.0).sqrt());
        let ahead = [-0.055 - 0.07 * rests + swing[0], 0.13 + 0.20 * rests + swing[1]];
        // Рука круглая, а ладонь плоская и повёрнута к бедру: чем дальше точка бока вперёд или назад от неё,
        // тем меньше она мешает. `upper`: на сколько локоть ниже плеча.
        let blocks = |upper: f32, down: f32, out: f32, front: f32| {
            let d = (down - upper).max(0.0);
            let hangs = ahead[0] * down.min(upper) + ahead[1] * d;
            let palm = fore * (0.04 + 0.14 * ((d - fore) / (0.4 * hand)).clamp(0.0, 1.0));
            let (r, off) = (room(d), ((front - hangs).abs() - palm).max(0.0) / (0.16 * fore + 0.5 * room(d)));
            (d, out + r - r * off * off)
        };
        // Чем сильнее плечо отведено, тем выше локоть, а от этого зависит, насколько его отводить.
        let (mut open, mut upper) = (0.10f32, long);
        for _ in 0..4 {
            upper = long / (1.0 + open * open + ahead[0] * ahead[0]).sqrt();
            open = near().map(|(down, out, front)| { let (d, out) = blocks(upper, down, out, front); (out - BEND * d) / down }).fold(0.10, f32::max).min(0.60);
        }
        let natural = 0.035 - 0.16 * rests;
        let below = near().map(|(down, out, front)| {
            let (d, out) = blocks(upper, down, out, front);
            natural + ((out - open * upper) / d.max(0.2) - natural).max(0.0) * ((d - 0.12 * fore) / (0.25 * fore)).clamp(0.0, 1.0)
        }).fold(natural, f32::max);
        Arm { upper: [open, ahead[0]], fore: [below.min(open + BEND), ahead[1]], rests }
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
            corners(parts).into_iter().filter(|t| t.iter().all(|&i| share(i, &["upperarm", "lowerarm", "forearm", "hand", "clavicle", "head", "neck"]) == 0.0 && (-3.0..5.0).contains(&model.rest[i].y))).collect()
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
            let points: Vec<Vec3> = model.triangles[range.start as usize..range.end as usize].iter().map(|&i| i as usize).filter(|&i| model.rest[i].x > 0.3 && (2.5..6.0).contains(&model.rest[i].y)).map(|i| shape.stand(&model, &bones, i)).collect();
            let at = |name: &str| { let b = model.bone_index(name); bones[b].transform_point3(shape.points[model.joints + 2 * b]) };
            let (shoulder, elbow) = (at("upperarm_l"), at("lowerarm_l"));
            // Самая высокая точка кожи над каждым местом: у шеи, над суставом и дальше наружу.
            let top = |x: f32| points.iter().filter(|p| (p.x - x).abs() < 0.10).map(|p| p.y).fold(f32::MIN, f32::max);
            let half = 0.5 * shoulder.x;
            let slope = (top(half) - top(shoulder.x)) / half;
            let after = (top(shoulder.x) - top(shoulder.x + 0.35 * (elbow.y - shoulder.y).abs().min(1.2))) / (0.35 * (elbow.y - shoulder.y).abs().min(1.2));
            assert!(slope < 0.5 && after > 0.8, "{sex:?} {age} лет, вес {weight}: скат до плеча {slope:.2}, за плечом {after:.2}");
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
