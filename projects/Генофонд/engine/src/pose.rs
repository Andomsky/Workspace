//! Скелет: спокойная стойка и лёгкое движение.

use crate::model::Model;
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
}

/// Матрицы костей: переводят точку из позы А в текущую позу.
pub fn bones(model: &Model, shape: &Shape, motion: Motion) -> Vec<Mat4> {
    let joint = |b: usize| (shape.points[model.joints + 2 * b], shape.points[model.joints + 2 * b + 1]);
    let breath = (motion.time * 1.7).sin();
    let sway = (motion.time * 0.6).sin();
    let mut turn = vec![Quat::IDENTITY; model.bones.len()];
    let mut place = vec![Vec3::ZERO; model.bones.len()];
    // Насколько таз шире обычного: полным людям руки мешает прижать к бокам живот.
    let hip = joint(model.bone_index("thigh_l")).0.x / shape.head_scale;
    let wide = ((side(model, shape) / shape.head_scale - hip) / 1.1).clamp(0.7, 2.2);

    for (i, bone) in model.bones.iter().enumerate() {
        let (start, end) = joint(i);
        let parent = bone.parent.map_or(Quat::IDENTITY, |p| turn[p]);
        let direction = (end - start).normalize_or(Vec3::Y);
        let name = bone.name.as_str();
        let left = if name.ends_with("_r") { -1.0 } else { 1.0 };
        let toward = |x: f32, y: f32, z: f32| Quat::from_rotation_arc(direction, Vec3::new(x * left, y, z).normalize());
        turn[i] = match &name[..name.len().saturating_sub(2)] {
            "upperar" | "upperarm" => toward(0.17 * wide + breath * 0.004, -1.0, -0.04),
            "lowerarm" => toward(0.10 * wide - 0.05, -1.0, 0.24 + 0.22 * motion.stoop),
            "hand" => parent * Quat::from_rotation_z(-0.06 * left),
            "thigh" => toward(0.040 + 0.02 * motion.stoop, -1.0, 0.02 + 0.05 * motion.stoop + 0.055 * motion.stoop * motion.stoop),
            "calf" => toward(0.050, -1.0, -0.05 - 0.07 * motion.stoop - 0.055 * motion.stoop * motion.stoop),
            "foot" | "ball" => Quat::from_rotation_y(0.12 * left),
            "clavicle" => parent * Quat::from_rotation_z((0.012 * breath - 0.13) * left),
            _ => match name {
                "spine_02" => Quat::from_rotation_x(0.008 * breath + 0.12 * motion.stoop + 0.06 * motion.stoop * motion.stoop),
                "spine_03" => parent * Quat::from_rotation_x(0.010 * breath + 0.15 * motion.stoop + 0.02 * motion.stoop * motion.stoop),
                "spine_01" => Quat::from_rotation_x(0.05 * motion.stoop * motion.stoop),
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

/// Полуширина тела на уровне пояса и бёдер.
fn side(model: &Model, shape: &Shape) -> f32 {
    let shirt = model.part("shirt");
    let knee = shape.points[model.joints + 2 * model.bone_index("calf_l")].y;
    let elbow = shape.points[model.joints + 2 * model.bone_index("lowerarm_l")].x;
    model.triangles[shirt.start as usize..shirt.end as usize]
        .iter()
        .map(|i| shape.points[*i as usize])
        .filter(|p| p.y > knee && p.x < elbow * 0.75 && p.y < shape.points[model.joints + 2 * model.bone_index("spine_02")].y)
        .map(|p| p.x)
        .fold(0.0, f32::max)
}
