//! Касание. Тело не проваливается само в себя: где рука или нога легла на другое место, кожа и ткань под ней
//! проминаются. Мнётся то, что мягче: живот и бедро на несколько сантиметров, кость под кожей почти нет.
//!
//! Рука и нога здесь это круглые валики по костям этого человека, толщину снимаем с его кожи. На свою руку или
//! ногу валик не действует. Глубокого проваливания не бывает: позу до этого уже развели (`pose::Arm`), а суставы
//! не пускают кости дальше, чем у человека (`joints`).
//!
//! Точки двигает видеокарта, функция `dented` в шейдере. Здесь та же формула: для проверок.

use crate::model::{Bone, Model};
use crate::shape::Shape;
use glam::{Mat4, Vec3, Vec4};

/// Валики: по пять на руку и по два на ногу.
pub const ROLLS: usize = 14;
/// Чьи они: левая рука, правая, левая нога, правая. Те же числа в шейдере.
const OWNER: [usize; ROLLS] = [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 3, 3];
/// Рукав толще голой руки.
const SLEEVE: f32 = 0.06;
/// Кожа под рукой уходит чуть глубже её поверхности: иначе они лежали бы вровень и мерцали друг сквозь друга.
const UNDER: f32 = 1.35;

/// Валик: от какой кости до какой, где концы у стоящего в позе А и какие там радиусы.
#[derive(Clone, Copy, Default)]
struct Roll {
    bones: [usize; 2],
    ends: [Vec3; 2],
    radii: [f32; 2],
}

/// Чем этот человек касается сам себя.
#[derive(Clone, Default)]
pub struct Touch {
    rolls: Vec<Roll>,
    size: f32,
}

impl Touch {
    /// `size`: во сколько раз этот человек больше нейтрального.
    pub fn new(model: &Model, shape: &Shape, size: f32) -> Touch {
        let start = |name: &str| shape.points[model.joints + 2 * model.bone_index(name)];
        let end = |name: &str| shape.points[model.joints + 2 * model.bone_index(name) + 1];
        // Средний радиус кожи этой кости около места `t` на оси.
        let radius = |name: &String, a: Vec3, b: Vec3, t: f32| -> f32 {
            let axis = b - a;
            let (mut sum, mut count) = (0.0, 0.0);
            for p in model.sleeves[model.bone_index(name)].iter().map(|i| shape.points[*i as usize]) {
                let at = (p - a).dot(axis) / axis.length_squared();
                if (at - t).abs() < 0.16 {
                    sum += (p - a - axis * at).length();
                    count += 1.0;
                }
            }
            if count > 0.0 { sum / count } else { 0.1 * size }
        };
        let mut rolls = vec![];
        for side in ["_l", "_r"] {
            let bone = |n: &str| format!("{n}{side}");
            let mut roll = |from: (&str, Vec3), to: (&str, Vec3), radii: [f32; 2]| rolls.push(Roll { bones: [model.bone_index(&bone(from.0)), model.bone_index(&bone(to.0))], ends: [from.1, to.1], radii });
            // У самого плеча рука и так лежит на боку, поэтому валик начинается ниже подмышки. Плечо мягкое, как и
            // бок, и сминается само: бок уступает только его твёрдой середине.
            let (shoulder, elbow, wrist) = (start(&bone("upperarm")), start(&bone("lowerarm")), start(&bone("hand")));
            let (upper, fore) = (bone("upperarm"), bone("lowerarm"));
            let armpit = shoulder.lerp(elbow, 0.55);
            roll(("upperarm", armpit), ("upperarm", elbow), [0.55 * radius(&upper, shoulder, elbow, 0.55), 0.75 * radius(&upper, shoulder, elbow, 0.9)]);
            roll(("lowerarm", elbow), ("lowerarm", wrist), [radius(&fore, elbow, wrist, 0.15), radius(&fore, elbow, wrist, 0.9)]);
            // Ладонь плоская: по валику вдоль указательного и мизинца, и ещё большой палец.
            for finger in ["index", "pinky"] {
                let (knuckle, tip) = (bone(&format!("{finger}_01")), end(&bone(&format!("{finger}_03"))));
                let thick = radius(&knuckle, start(&bone(&format!("{finger}_01"))), end(&bone(&format!("{finger}_01"))), 0.5);
                roll(("hand", wrist.lerp(start(&bone(&format!("{finger}_01"))), 0.45)), (&format!("{finger}_03"), tip), [1.35 * thick, 0.85 * thick]);
            }
            let thumb = radius(&bone("thumb_02"), start(&bone("thumb_02")), end(&bone("thumb_02")), 0.5);
            roll(("thumb_01", end(&bone("thumb_01"))), ("thumb_03", end(&bone("thumb_03"))), [thumb, 0.85 * thumb]);
        }
        for side in ["_l", "_r"] {
            let bone = |n: &str| format!("{n}{side}");
            let (hip, knee, ankle) = (start(&bone("thigh")), start(&bone("calf")), start(&bone("foot")));
            let mut roll = |name: &str, a: Vec3, b: Vec3, radii: [f32; 2]| rolls.push(Roll { bones: [model.bone_index(&bone(name)); 2], ends: [a, b], radii });
            roll("thigh", hip.lerp(knee, 0.30), knee, [radius(&bone("thigh"), hip, knee, 0.35), radius(&bone("thigh"), hip, knee, 0.9)]);
            roll("calf", knee, ankle, [radius(&bone("calf"), knee, ankle, 0.2), radius(&bone("calf"), knee, ankle, 0.9)]);
        }
        Touch { rolls, size }
    }

    /// Валики в позе: по две четвёрки на каждый, место и радиус одного конца и другого.
    pub fn placed(&self, bones: &[Mat4], dressed: bool) -> Vec<Vec4> {
        self.rolls.iter().enumerate().flat_map(|(k, r)| {
            let sleeve = if dressed && k % 5 < 2 && k < 10 { SLEEVE * self.size } else { 0.0 };
            [0, 1].map(|end| bones[r.bones[end]].transform_point3(r.ends[end]).extend(r.radii[end] + sleeve))
        }).collect()
    }

    /// Какая доля точки принадлежит каждой руке и ноге. Плечевой пояс считается рукой: подмышка не мнёт сама себя.
    pub fn own(model: &Model, point: usize) -> [f32; 4] {
        let mut own = [0.0; 4];
        for (b, w) in model.bone[point].iter().zip(model.weight[point]) {
            if let Some(k) = limb(*b as usize) {
                own[k] += w as f32 / 255.0;
            }
        }
        own
    }
}

/// Кожа вокруг каждой кости: точки, которые почти целиком ходят за ней. Предплечье и плечо это по две кости, они вместе.
pub fn sleeves(bones: &[Bone], bone: &[[u8; 4]], weight: &[[u8; 4]], mut skin: Vec<u16>) -> Vec<Vec<u16>> {
    let whole: Vec<usize> = bones.iter().enumerate().map(|(i, b)| {
        let main = b.name.replace("forearm", "lowerarm").replace("deltoid", "upperarm");
        bones.iter().position(|b| b.name == main).unwrap_or(i)
    }).collect();
    skin.sort_unstable();
    skin.dedup();
    let mut out = vec![vec![]; bones.len()];
    for i in skin {
        let (bone, weight) = (bone[i as usize], weight[i as usize]);
        let share = |k: usize| bone.iter().zip(weight).filter(|(b, _)| whole[**b as usize] == k).map(|(_, w)| w as f32 / 255.0).sum::<f32>();
        if let Some(k) = bone.iter().map(|b| whole[*b as usize]).find(|k| share(*k) > 0.6) {
            out[k].push(i);
        }
    }
    out
}

/// Какой руке или ноге принадлежит кость. Те же числа в шейдере.
fn limb(bone: usize) -> Option<usize> {
    match bone {
        13 | 14 => Some(bone - 13),
        3 | 5 | 8 | 11 => Some(2),
        4 | 6 | 9 | 12 => Some(3),
        b if b >= 17 => Some((b + 1) % 2),
        _ => None,
    }
}

/// Куда ушла точка `p` с нормалью `n` от всех валиков. `own`: чья она, `give`: насколько может промяться.
pub fn dented(rolls: &[Vec4], own: [f32; 4], give: f32, p: Vec3, n: Vec3) -> Vec3 {
    let mut deepest = 0.0f32;
    for (k, ends) in rolls.chunks_exact(2).enumerate() {
        let mine = OWNER[k];
        // Нога мнёт только другую ногу, и обе уступают поровну. Рука мнёт всё, кроме себя.
        let part = if mine < 2 { 1.0 - (own[mine] / 0.25).min(1.0) } else { 0.5 * ((own[5 - mine] - 0.4) / 0.3).clamp(0.0, 1.0) };
        if part <= 0.0 {
            continue;
        }
        let (a, axis) = (ends[0].truncate(), (ends[1] - ends[0]).truncate());
        let t = ((p - a).dot(axis) / axis.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let r = ends[0].w + (ends[1].w - ends[0].w) * t;
        let d = p - a - axis * t;
        let (near, along) = (d.length_squared(), d.dot(n));
        if near >= r * r {
            continue;
        }
        // Уходим внутрь по нормали, пока не окажемся на поверхности валика. Если почти весь валик уже под кожей,
        // не трогаем: это другая сторона тонкого места.
        let deep = along + (along * along + r * r - near).sqrt();
        deepest = deepest.max(UNDER * deep * part * ((0.8 * r - along) / (0.5 * r)).clamp(0.0, 1.0));
    }
    p - n * deepest.min(give)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pose::{self, Activity, Motion};
    use genofond_core::{Person, Sex};

    /// Насколько точка глубже поверхности валиков.
    fn inside(rolls: &[Vec4], owner: impl Fn(usize) -> bool, p: Vec3) -> f32 {
        rolls.chunks_exact(2).enumerate().filter(|(k, _)| owner(OWNER[*k])).map(|(_, e)| {
            let (a, axis) = (e[0].truncate(), (e[1] - e[0]).truncate());
            let t = ((p - a).dot(axis) / axis.length_squared()).clamp(0.0, 1.0);
            e[0].w + (e[1].w - e[0].w) * t - (p - a - axis * t).length()
        }).fold(f32::MIN, f32::max)
    }

    #[test]
    fn bones_belong_to_the_right_limbs() {
        let model = Model::load();
        for (i, bone) in model.bones.iter().enumerate() {
            let name = bone.name.as_str();
            let right = name.ends_with("_r") as usize;
            let want = if name.starts_with("clavicle") || pose::ARM.iter().any(|n| name.starts_with(n)) || pose::is_finger(name) {
                Some(right)
            } else if ["thigh", "calf", "foot", "ball"].iter().any(|n| name.starts_with(n)) {
                Some(2 + right)
            } else {
                None
            };
            assert_eq!(limb(i), want, "{name}");
        }
    }

    /// Где рука в наших движениях задевает бок, кожа и ткань уступают ей полностью. Если вдавить её ещё на два
    /// сантиметра, рука всё равно не тонет, пока мягкое не промнётся до упора. Кисть тоньше этих двух сантиметров,
    /// под ней допускаем полсантиметра. Свою руку она не мнёт.
    #[test]
    fn soft_places_give_way_to_a_pressing_arm() {
        let model = Model::load();
        for (sex, age, weight, dressed) in [(Sex::Male, 27.0, 95.0, false), (Sex::Female, 50.0, 100.0, false), (Sex::Male, 50.0, 80.0, true), (Sex::Male, 30.0, 40.0, false)] {
            let p = Person { sex, age, weight, ..Default::default() };
            let shape = Shape::new(&model, &p);
            let part = model.part(if dressed { "shirt" } else { "skin" });
            let mut points: Vec<usize> = model.triangles[part.start as usize..part.end as usize].iter().map(|i| *i as usize).collect();
            points.sort_unstable();
            points.dedup();
            let mut felt = 0;
            for (activity, time) in [(Activity::Stand, 0.0), (Activity::Walk, 1.2), (Activity::Walk, 1.39), (Activity::Walk, 1.94), (Activity::Hop, 0.27)] {
                let bones = pose::bones(&model, &shape, Motion { stoop: pose::stoop(&p), undressed: !dressed, ..activity.motion(time) });
                for push in [0.0, 0.2] {
                    let mut rolls = shape.touch.placed(&bones, dressed);
                    // Левая рука подаётся к телу.
                    rolls[..10].iter_mut().for_each(|r| r.x -= push);
                    for &i in &points {
                        let own = Touch::own(&model, i);
                        let m = shape.matrix(&model, &bones, i);
                        let (at, n) = (m.transform_point3(shape.points[i]), m.transform_vector3(shape.normals[i]).normalize());
                        let to = dented(&rolls, own, shape.give[i], at, n);
                        let moved = to.distance(at);
                        assert!(moved <= shape.give[i] + 1e-4, "точка ушла глубже, чем может промяться");
                        if own[0] > 0.999 {
                            assert!(moved < 1e-4 || inside(&rolls, |o| o > 0, at) > 0.0, "рука мнёт сама себя: {}", model.rest[i]);
                        } else if own[0] < 0.05 && own[1] < 0.05 && moved < shape.give[i] - 1e-3 {
                            felt += (moved > 0.0) as usize;
                            let left = inside(&rolls, |o| o == 0, to);
                            assert!(left < if push > 0.0 { 0.05 } else { 0.01 }, "{sex:?} {age} лет, вес {weight}, {activity:?} {time} с, вдавлена ещё на {push}: рука утонула на {:.0} мм", left * 100.0);
                        }
                    }
                }
            }
            assert!(felt > 5 || weight < 50.0, "{sex:?} {age} лет: рука до тела не достала, проверять нечего");
        }
    }
}
