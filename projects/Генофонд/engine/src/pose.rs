//! Скелет: спокойная стойка и лёгкое движение.

use crate::model::Model;
use crate::shape::Shape;
use genofond_core::{Person, aging::Aging};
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
}

/// Своя сутулость человека. Сначала спина чуть сутулится, у глубоких стариков скрючивается.
pub fn stoop(person: &Person) -> f32 {
    let a = Aging::of(person);
    a.sag.min(1.2) * 0.35 + a.bone * 1.25
}

/// Матрица одной точки: смесь костей, за которыми она движется.
pub fn blend(model: &Model, bones: &[Mat4], point: usize) -> Mat4 {
    model.bone[point].iter().zip(model.weight[point]).fold(Mat4::ZERO, |sum, (bone, weight)| sum + bones[*bone as usize] * (weight as f32 / 255.0))
}

/// Матрицы костей: переводят точку из позы А в текущую позу.
pub fn bones(model: &Model, shape: &Shape, motion: Motion) -> Vec<Mat4> {
    let joint = |b: usize| (shape.points[model.joints + 2 * b], shape.points[model.joints + 2 * b + 1]);
    let breath = (motion.time * 1.7).sin();
    let sway = (motion.time * 0.6).sin();
    let mut turn = vec![Quat::IDENTITY; model.bones.len()];
    let mut place = vec![Vec3::ZERO; model.bones.len()];
    let sides = Sides::new(model, shape);
    // Большой живот тянет вперёд: таз наклоняется, поясница прогибается, плечи уходят назад,
    // ноги встают шире. Сутулость при этом остаётся наверху спины.
    let sway_back = ((shape.belly - 0.50) / 1.6).clamp(0.0, 1.25);
    let low_stoop = motion.stoop * (1.0 - 0.75 * sway_back.min(1.0));
    let mut open = 0.0;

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
                open = sides.arm(Vec3::new(shoulder.x * left, start.y, 0.0));
                toward(open + breath * 0.004, -1.0, -0.04)
            }
            "lowerarm" => toward(open * 0.85 - 0.035, -1.0, 0.24 + 0.22 * motion.stoop),
            "hand" => parent * Quat::from_rotation_z(-0.06 * left),
            "thigh" => toward(0.040 + 0.02 * motion.stoop + 0.05 * sway_back, -1.0, 0.02 + 0.05 * motion.stoop + 0.055 * motion.stoop * motion.stoop),
            "calf" => toward(0.050, -1.0, -0.05 - 0.07 * motion.stoop - 0.055 * motion.stoop * motion.stoop),
            "foot" | "ball" => Quat::from_rotation_y((0.12 + 0.14 * sway_back) * left),
            "clavicle" => parent * Quat::from_rotation_z((0.012 * breath - 0.13) * left),
            _ => match name {
                "pelvis" => Quat::from_rotation_x(0.13 * sway_back),
                "spine_01" => Quat::from_rotation_x(0.05 * low_stoop * low_stoop - 0.12 * sway_back),
                "spine_02" => Quat::from_rotation_x(0.008 * breath + 0.12 * low_stoop + 0.06 * low_stoop * low_stoop - 0.22 * sway_back),
                "spine_03" => parent * Quat::from_rotation_x(0.010 * breath + 0.15 * motion.stoop + 0.02 * motion.stoop * motion.stoop + 0.13 * sway_back),
                "neck_01" => Quat::from_rotation_x((0.32 * motion.stoop + 0.04 * motion.stoop * motion.stoop).min(1.05)) * Quat::from_rotation_y(motion.head[0] * 0.35 + sway * 0.012) * Quat::from_rotation_x(-motion.head[1] * 0.35),
                "head" => Quat::from_rotation_y(motion.head[0] + sway * 0.02) * Quat::from_rotation_x(-motion.head[1] + breath * 0.004),
                _ if is_finger(name) => {
                    let (index, pinky) = (joint(model.bone_index(&format!("index_01{}", &name[name.len() - 2..]))).0,
                                          joint(model.bone_index(&format!("pinky_01{}", &name[name.len() - 2..]))).0);
                    let across = (index - pinky).normalize_or(Vec3::Z);
                    let curl = if name.starts_with("thumb") { 0.05 } else { 0.16 };
                    parent * Quat::from_axis_angle(across * left, curl)
                }
                _ => parent,
            },
        };
        place[i] = match bone.parent {
            Some(p) => place[p] + turn[p] * (start - joint(p).0),
            None => start,
        };
    }
    // Ноги сошлись, таз опустился: возвращаем ступни на пол.
    let ankle = model.bone_index("foot_l");
    let lift = joint(ankle).0.y - place[ankle].y;
    (0..turn.len())
        .map(|i| Mat4::from_translation(place[i] + Vec3::Y * lift) * Mat4::from_quat(turn[i]) * Mat4::from_translation(-joint(i).0))
        .collect()
}

/// Где сейчас лицо: середина головы в текущей позе. Сюда смотрит камера.
pub fn face(model: &Model, shape: &Shape, bones: &[Mat4]) -> Vec3 {
    let head = model.bone_index("head");
    let neck = shape.points[model.joints + 2 * head];
    bones[head].transform_point3(neck + Vec3::new(0.0, 0.36, 0.45) * shape.head_scale)
}

fn is_finger(name: &str) -> bool {
    ["thumb", "index", "middle", "ring", "pinky"].iter().any(|f| name.starts_with(f))
}

/// Бока под опущенными руками: живот, таз и подол туники.
struct Sides {
    /// Высота и полуширина точек одежды от колен до локтей.
    points: Vec<(f32, f32)>,
    /// Половина толщины предплечья и кисти.
    arm: f32,
}

impl Sides {
    fn new(model: &Model, shape: &Shape) -> Sides {
        let at = |name: &str| shape.points[model.joints + 2 * model.bone_index(name)];
        let (knee, elbow, belly) = (at("calf_l").y, at("lowerarm_l").x, at("spine_02").y);
        let points = ["shirt", "skirt"].iter().flat_map(|part| model.part(part)).map(|i| shape.points[model.triangles[i as usize] as usize])
            .filter(|p| p.y > knee && p.y < belly && p.x > 0.0 && p.x < elbow * 0.75).map(|p| (p.y, p.x)).collect();
        Sides { points, arm: 0.36 * shape.head_scale }
    }

    /// На сколько отвести руку от тела, чтобы она прошла мимо боков: тангенс угла.
    fn arm(&self, shoulder: Vec3) -> f32 {
        self.points.iter().map(|(y, x)| (x + self.arm - shoulder.x) / (shoulder.y - y).max(0.1)).fold(0.10, f32::max).min(0.55)
    }
}
