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

/// Своя сутулость человека: зависит от возраста и генов.
pub use genofond_core::posture::stoop;

/// Матрица одной точки: смесь костей, за которыми она движется.
pub fn blend(model: &Model, bones: &[Mat4], point: usize) -> Mat4 {
    model.bone[point].iter().zip(model.weight[point]).fold(Mat4::ZERO, |sum, (bone, weight)| sum + bones[*bone as usize] * (weight as f32 / 255.0))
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
    let joint = |b: usize| (shape.points[model.joints + 2 * b], shape.points[model.joints + 2 * b + 1]);
    let breath = (motion.time * 1.7).sin();
    let sway = (motion.time * 0.6).sin();
    let mut turn = vec![Quat::IDENTITY; model.bones.len()];
    let mut place = vec![Vec3::ZERO; model.bones.len()];
    let sides = Sides::new(model, shape);
    // Большой живот тянет вперёд: таз наклоняется, поясница прогибается, плечи уходят назад,
    // ноги встают шире. Сутулость при этом остаётся наверху спины.
    let sway_back = sway_back(shape.belly);
    let low_stoop = motion.stoop * (1.0 - 0.75 * sway_back.min(1.0));
    let mut open = 0.0;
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
                open = sides.arm(Vec3::new(shoulder.x * left, start.y, 0.0));
                toward(open + breath * 0.004, -1.0, -0.055)
            }
            "lowerarm" => {
                let hang = toward(open * 0.70 - 0.035, -1.0, 0.13 + 0.26 * motion.stoop);
                hang * Quat::from_axis_angle(direction, 0.45 * twist(hang, direction, palm(left), left))
            }
            "hand" => {
                let turned = parent * Quat::from_axis_angle(direction, twist(parent, direction, palm(left), left));
                turned * Quat::from_axis_angle(palm(left).cross(direction).normalize_or(Vec3::X), 0.10)
            }
            "thigh" => toward(0.040 + 0.02 * motion.stoop + 0.05 * sway_back, -1.0, 0.02 + 0.05 * motion.stoop + 0.055 * motion.stoop * motion.stoop),
            "calf" => toward(0.050, -1.0, -0.05 - 0.07 * motion.stoop - 0.055 * motion.stoop * motion.stoop),
            "foot" | "ball" => Quat::from_rotation_y((0.12 + 0.14 * sway_back) * left),
            // Плечи опущены и чуть подались вперёд: так стоят, когда ничего не напрягают.
            "clavicle" => parent * Quat::from_rotation_z((0.012 * breath - 0.185) * left) * Quat::from_rotation_y(-0.03 * left),
            _ => match name {
                "pelvis" => Quat::from_rotation_x(pelvis_tilt(shape.belly)),
                "spine_01" => Quat::from_rotation_x(0.05 * low_stoop * low_stoop - 0.12 * sway_back),
                "spine_02" => Quat::from_rotation_x(0.008 * breath + 0.12 * low_stoop + 0.06 * low_stoop * low_stoop - 0.22 * sway_back),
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
                        // Большой палец лежит вдоль ладони.
                        let near = Quat::from_rotation_arc(direction, direction.lerp((index - joint(model.bone_index(&format!("thumb_01{}", &name[name.len() - 2..]))).0).normalize_or(direction), 0.35).normalize());
                        turn[i] = parent * if first { near } else { Quat::from_axis_angle(across * left, 0.10) };
                        place[i] = place[bone.parent.expect("палец растёт из кисти")] + turn[bone.parent.expect("палец растёт из кисти")] * (start - joint(bone.parent.expect("палец растёт из кисти")).0);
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

/// На какой угол повернуть руку вокруг её оси, чтобы ладонь смотрела на бедро. `back`: куда у нейтрального
/// тела смотрит тыльная сторона ладони, `turned`: как рука уже повёрнута.
fn twist(turned: Quat, axis: Vec3, back: Vec3, left: f32) -> f32 {
    let want = turned.inverse() * Vec3::new(0.90 * left, 0.05, 0.42);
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

#[cfg(test)]
mod tests {
    use super::*;
    use genofond_core::{Person, Sex};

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
