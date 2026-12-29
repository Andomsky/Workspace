//! Отметины на коже: где именно лежат родинки и пятна витилиго. Сколько их и какого они рисунка,
//! решает ядро (core/src/marks.rs). Места берём на коже нейтрального человека, поэтому они
//! одинаковы у худого и полного и двигаются вместе с телом.

use genofond_core::{Person, Slider, marks, random::Random};
use glam::{Vec3, Vec4, Vec4Swizzles};

/// Сколько случайных мест помним на лице, на теле и на всей коже.
const FACE: usize = 3000;
const BODY: usize = 7000;
const ALL: usize = 4096;
pub const CENTRES: usize = 20;

pub struct Marks {
    face: Vec<Vec3>,
    body: Vec<Vec3>,
    all: Vec<Vec3>,
}

/// Витилиго: пятна растут от очагов, край у них неровный.
#[derive(Clone, Copy, Debug)]
pub struct Patches {
    /// Место очага и во сколько раз расстояние до него кажется больше.
    pub centres: [Vec4; CENTRES],
    /// До какого значения кожа белая, на какой стороне тела пятна (0 на обеих), размах неровностей, сколько очагов.
    pub reach: Vec4,
    /// Неровности края: сколько крупных и мелких умещается в 10 см, номер рисунка.
    pub cloud: Vec4,
}

impl Patches {
    const NONE: Patches = Patches { centres: [Vec4::ZERO; CENTRES], reach: Vec4::new(-1e3, 0.0, 0.0, 0.0), cloud: Vec4::ZERO };

    /// Чем меньше, тем раньше пятно сюда доберётся. То же считает шейдер (`bleached`).
    fn order(&self, p: Vec3) -> f32 {
        let side = self.reach.y;
        let away = self.centres.iter().take(self.reach.w as usize).map(|c| p.distance(c.xyz()) * c.w).fold(f32::MAX, f32::min);
        // Край у каждого пятна свой: где-то ровный, где-то рваный. Зеркально он не повторяется никогда.
        let seed = self.cloud.z as u32;
        let torn = 0.30 + 1.70 * cloud(p * 0.55, seed + 2);
        let wave = 1.4 * (cloud(p * self.cloud.x, seed) - 0.5) + torn * (0.8 * (cloud(p * self.cloud.y, seed + 1) - 0.5) + 0.6 * (cloud(p * self.cloud.y * 2.3, seed + 3) - 0.5));
        let other = if side == 0.0 { 0.0 } else { 1.2 * smooth(0.04, -0.08, p.x * side + 0.10 * wave) };
        away * (1.0 + 0.45 * wave) + self.reach.z * wave + other
    }
}

/// Случайное число узла сетки, 0..1. Считаем в целых числах: тогда видеокарта получит ровно то же.
fn knot(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f) ^ seed.wrapping_mul(0x9e37_79b1);
    h = (h ^ (h >> 13)).wrapping_mul(0x5bd1_e995);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
}

/// Плавный случайный рисунок в пространстве, 0..1. То же в шейдере.
fn cloud(p: Vec3, seed: u32) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let u = f * f * (3.0 - 2.0 * f);
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let level = |dz: i32| {
        let row = |dy: i32| mix(knot(x, y + dy, z + dz, seed), knot(x + 1, y + dy, z + dz, seed), u.x);
        mix(row(0), row(1), u.y)
    };
    mix(level(0), level(1), u.z)
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Marks {
    pub fn new(rest: &[Vec3], skin: &[u16], masks: &[[u8; 4]]) -> Marks {
        let area = |t: &[u16]| {
            let [a, b, c] = [0, 1, 2].map(|k| rest[t[k] as usize]);
            (b - a).cross(c - a).length()
        };
        let mut sum = 0.0;
        let ladder: Vec<f32> = skin.chunks_exact(3).map(|t| { sum += area(t); sum }).collect();
        let mut random = Random::new(77);
        // Случайная точка кожи: чем больше треугольник, тем чаще в него попадаем.
        let mut spot = || {
            let dice = random.range(0.0, sum);
            let k = ladder.partition_point(|s| *s < dice).min(ladder.len() - 1);
            let (mut u, mut v) = (random.range(0.0, 1.0), random.range(0.0, 1.0));
            if u + v > 1.0 { (u, v) = (1.0 - u, 1.0 - v) }
            let ids = [0, 1, 2].map(|i| skin[k * 3 + i] as usize);
            let share = [1.0 - u - v, u, v];
            let at = (0..3).map(|i| rest[ids[i]] * share[i]).sum::<Vec3>();
            let mask: [f32; 4] = std::array::from_fn(|m| (0..3).map(|i| masks[ids[i]][m] as f32 / 255.0 * share[i]).sum());
            (at, mask)
        };
        // Губы, веки, уши изнутри и рот не в счёт.
        let plain = |mask: &[f32; 4]| mask[0] < 0.40 && mask[1] < 0.5 && mask[2] < 0.4 && mask[3] > 0.7;
        let (mut face, mut body, mut all) = (vec![], vec![], vec![]);
        while face.len() < FACE || body.len() < BODY || all.len() < ALL {
            let (p, mask) = spot();
            if all.len() < ALL {
                all.push(p);
            }
            let on_face = p.y > 6.30 && p.y < 7.90 && p.z > 0.35;
            let on_body = p.y < 6.25 && p.y > -7.6 && p.x.abs() < 4.55;
            if plain(&mask) && on_face && face.len() < FACE {
                face.push(p);
            } else if plain(&mask) && on_body && body.len() < BODY {
                body.push(p);
            }
        }
        Marks { face, body, all }
    }

    /// Обычные родинки: место на нейтральном теле и радиус в десятках сантиметров. Сначала лицо.
    pub fn moles(&self, p: &Person) -> Vec<Vec4> {
        let count = marks::moles(p);
        let kind = marks::kind(p.get(Slider::MoleKind), marks::MOLE_KINDS.len());
        let mut random = Random::new(1000 + p.get(Slider::MolePlace) as u64);
        // Лицо это малая часть кожи, но родинок на нём обычно больше его доли. Чаще всего их там одна-две или ни одной.
        let on_face = count as f32 * [0.13, 0.34, 0.34, 0.16, 0.45, 0.05][kind] + random.range(0.0, 1.0);
        let on_face = (on_face as usize).min(count).min(if kind == 4 { 4 } else { 9 });
        let side = if random.range(0.0, 1.0) < 0.5 { 1.0 } else { -1.0 };
        let mut out: Vec<Vec4> = vec![];
        for (table, need, small) in [(&self.face, on_face, true), (&self.body, count - on_face, false)] {
            let here = |random: &mut Random| table[(random.next() % table.len() as u64) as usize];
            // Насколько каждое место подходит под рисунок.
            let a = (0..40).map(|_| here(&mut random)).find(|q| !small || q.z > 1.0 && q.x.abs() > 0.10).unwrap_or(table[0]);
            // Второй конец дорожки на той же стороне и на видном расстоянии.
            let far = if small { 0.40..0.75 } else { 2.0..4.5 };
            let b = (0..200).map(|_| here(&mut random)).find(|q| far.contains(&q.distance(a)) && q.x * a.x > 0.0 && (!small || q.z > 0.75)).unwrap_or(a);
            let out_of = ((a + b) / 2.0 - Vec3::new(0.0, (a.y + b.y) / 2.0, 0.4)).normalize_or(Vec3::Z);
            let along = (b - a).normalize_or(Vec3::Y);
            let anchors = [[0.29, 6.88, 1.24], [0.15, 6.90, 1.42], [0.24, 6.52, 1.22], [0.50, 7.10, 1.02], [0.34, 7.02, 1.18], [0.52, 7.42, 0.98], [0.10, 7.08, 1.50]];
            let fits = |q: Vec3| -> f32 {
                match kind {
                    1 => {
                        let r = if small { 0.15 } else { 0.55 };
                        (-(q.distance_squared(a) / (r * r))).exp().max(0.7 * (-(q.distance_squared(b) / (r * r * 0.6))).exp()) + 0.004
                    }
                    2 => {
                        let d = q - a;
                        let across = d - along * d.dot(along) - out_of * d.dot(out_of);
                        let wide: f32 = if small { 0.035 } else { 0.14 };
                        let within = d.dot(along) > -0.1 && d.dot(along) < a.distance(b) + 0.1 && d.dot(out_of) > -0.6;
                        if within { (-(across.length_squared() / (wide * wide))).exp() + 0.003 } else { 0.003 }
                    }
                    3 => if q.x * side > 0.02 { 1.0 } else { 0.03 },
                    4 if small => {
                        let near = |at: &[f32; 3]| Vec3::new(q.x.abs(), q.y, q.z).distance_squared((*at).into());
                        (-anchors.iter().map(near).fold(f32::MAX, f32::min) / 0.0036).exp() + 0.002
                    }
                    5 => if !small && q.y > 4.3 && q.x.abs() < 2.2 { 1.0 } else { 0.05 },
                    _ => 1.0,
                }
            };
            let mut found: Vec<Vec4> = vec![];
            for _ in 0..need * 700 {
                if found.len() == need {
                    break;
                }
                let q = here(&mut random);
                let gap = if small { 0.06 } else { 0.16 };
                // Больше на видимой стороне лица, чем у ушей и под челюстью.
                // У самого глаза кожа круто уходит под веко, и пятнышко вытянулось бы каплей.
                let by_eye = small && Vec3::new(q.x.abs() - 0.289, 1.2 * (q.y - 7.39), 0.0).length() < 0.19;
                let seen = if by_eye { 0.0 } else if small { ((q.z - 0.30) / 0.80).clamp(0.05, 1.0) } else { 1.0 };
                if random.range(0.0, 1.0) < fits(q) * seen && found.iter().all(|m| m.xyz().distance(q) > gap) {
                    // Меньше 1,42 мм нельзя: такая родинка может не попасть ни в один пиксель.
                    let size = if small { 0.0146 + 0.006 * random.range(0.0, 1.0).powi(3) } else { 0.0170 + 0.018 * random.range(0.0, 1.0).powi(2) };
                    found.push(q.extend(size));
                }
            }
            out.append(&mut found);
        }
        out
    }

    /// Пятна витилиго этого человека. Доля белой кожи равна значению ползунка.
    pub fn vitiligo(&self, p: &Person) -> Patches {
        let share = p.get(Slider::Vitiligo) / 100.0;
        if share < 0.005 {
            return Patches::NONE;
        }
        let kind = marks::kind(p.get(Slider::VitiligoKind), marks::VITILIGO_KINDS.len());
        let mut random = Random::new(5000 + p.get(Slider::VitiligoPlace) as u64);
        let side = match kind {
            2 | 3 => if random.range(0.0, 1.0) < 0.5 { 1.0 } else { -1.0 },
            _ => 0.0,
        };
        let any = |random: &mut Random| self.all[(random.next() % ALL as u64) as usize];
        // Обычные места: веки, рот, шея, подмышки, локти, кисти, пояс, колени, ступни.
        let common = [[0.30, 7.38, 1.20], [0.0, 6.72, 1.45], [0.42, 5.95, 0.72], [1.75, 3.95, 0.20], [2.95, 3.05, 0.35], [4.55, 1.10, 2.20], [0.9, 1.60, 1.10], [1.39, -3.25, 0.95], [1.80, -7.95, 1.20], [0.55, 7.75, 1.05]];
        // Пятна любят одни и те же места слева и справа, но зеркальными не бывают: одно больше, другое сползло, а третьего
        // на той стороне нет вовсе. Лицо маленькое: чтобы оно не побелело раньше всего тела, расстояния на нём крупнее.
        let both = |places: &[[f32; 3]], sizes: std::ops::Range<f32>, face: f32, random: &mut Random| -> Vec<Vec4> {
            let mut out = vec![];
            for c in places {
                let (near, middle, usual) = (c[1] > 6.2, c[0] < 0.15, random.range(sizes.start, sizes.end));
                for side in [1.0, -1.0] {
                    if middle && side < 0.0 || !middle && random.range(0.0, 1.0) < 0.16 {
                        continue;
                    }
                    let slip = if near { 0.09 } else { 0.34 };
                    let at = Vec3::new(c[0] * side, c[1], c[2]) + Vec3::new(random.range(-slip, slip), random.range(-slip, slip), random.range(-slip, slip) * 0.5);
                    out.push(at.extend(usual * random.range(0.62, 1.60) * if near { face } else { 1.0 }));
                }
            }
            out
        };
        let mut centres: Vec<Vec4> = match kind {
            0 => both(&common, 0.8..2.2, 2.4, &mut random),
            1 => both(&[[0.30, 7.38, 1.22], [0.0, 6.70, 1.45], [0.10, 7.00, 1.50], [4.70, 0.95, 2.45], [4.35, 1.25, 1.95], [1.80, -7.95, 1.50], [1.77, -7.5, 0.2]], 0.8..1.3, 2.6, &mut random),
            2 => {
                // Одна сторона, один участок: лицо и шея, плечо и рука, живот и бедро.
                let ways: [&[[f32; 3]]; 3] = [
                    &[[0.28, 7.80, 1.22], [0.34, 7.40, 1.22], [0.44, 7.02, 1.12], [0.24, 6.50, 1.25], [0.40, 6.05, 0.75]],
                    &[[0.70, 5.10, 0.85], [1.45, 5.20, 0.40], [2.20, 4.20, 0.30], [3.00, 3.00, 0.50]],
                    &[[0.70, 3.00, 1.25], [0.90, 2.10, 1.20], [1.10, 0.90, 1.05], [1.20, -0.60, 1.20], [1.30, -1.90, 1.20]],
                ];
                let way = ways[[0, 0, 1, 2][(random.next() % 4) as usize]];
                way.iter().map(|c| (Vec3::from(*c) * Vec3::new(side, 1.0, 1.0)).extend(random.range(0.9, 1.4) * if c[1] > 6.2 { 1.9 } else { 1.0 })).collect()
            }
            3 => {
                // Одно-два пятна, первое чаще на лице: его видно.
                let first = if random.range(0.0, 1.0) < 0.6 { self.face[(random.next() % FACE as u64) as usize] } else { any(&mut random) };
                vec![first.extend(1.0), any(&mut random).extend(2.2)]
            }
            _ => (0..CENTRES).map(|_| any(&mut random).extend(0.12)).collect(),
        };
        if kind == 0 {
            centres.extend((0..2).map(|_| any(&mut random).extend(random.range(1.0, 1.6))));
        }
        let mut patches = Patches {
            centres: std::array::from_fn(|k| centres.get(k).copied().unwrap_or(Vec4::ZERO)),
            cloud: Vec4::new(if kind == 4 { random.range(1.5, 2.1) } else { random.range(0.8, 1.3) }, if kind == 4 { 4.6 } else { random.range(2.6, 3.8) }, 100.0 + p.get(Slider::VitiligoPlace) * 3.0, 0.0),
            // Одиночные пятна не зеркальны, но и на другую сторону перейти могут.
            reach: Vec4::new(0.0, if kind == 3 { side * 1e-6 } else { side }, if kind == 4 { 0.9 } else { 0.26 }, centres.len() as f32),
        };
        let mut order: Vec<f32> = self.all.iter().map(|q| patches.order(*q)).collect();
        order.sort_by(f32::total_cmp);
        patches.reach.x = if share > 0.995 { 1e3 } else { order[(share * (ALL - 1) as f32) as usize] };
        patches
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Model;

    fn person(values: &[(Slider, f32)]) -> Person {
        let mut p = Person { age: 30.0, ..Default::default() };
        values.iter().for_each(|(s, v)| p.set(*s, *v));
        p
    }

    #[test]
    fn moles_lie_on_both_sides_and_every_arrangement_is_different() {
        let model = Model::load();
        let set = |kind: usize, place: f32| model.marks.moles(&person(&[(Slider::Moles, 60.0), (Slider::MoleKind, marks::value(kind, 6)), (Slider::MolePlace, place)]));
        let face = |m: &Vec4| m.y > 6.3;
        // Вразброс: и слева, и справа, и на лице, и на теле.
        let all: Vec<Vec4> = (0..60).flat_map(|k| set(0, k as f32)).collect();
        for on_face in [true, false] {
            let here: Vec<&Vec4> = all.iter().filter(|m| face(m) == on_face).collect();
            let left = here.iter().filter(|m| m.x > 0.0).count() as f32 / here.len() as f32;
            assert!(here.len() > 100 && (0.40..0.60).contains(&left), "слева {left:.2}");
        }
        // С одной стороны: почти все на одной, у кого слева, у кого справа.
        let sides: Vec<f32> = (0..20).map(|place| { let one = set(3, place as f32); one.iter().filter(|m| m.x > 0.0).count() as f32 / one.len() as f32 }).collect();
        let usual = sides.iter().map(|left| left.max(1.0 - left)).sum::<f32>() / sides.len() as f32;
        assert!(usual > 0.85 && sides.iter().any(|s| *s > 0.5) && sides.iter().any(|s| *s < 0.5), "на одной стороне в среднем {usual:.2}: {sides:.2?}");
        assert!(set(0, 1.0) != set(0, 2.0) && set(0, 1.0) == set(0, 1.0), "место зависит только от ползунка");
        for kind in 0..6 {
            assert!(set(kind, 7.0).len() + 3 >= marks::moles(&person(&[(Slider::Moles, 60.0)])), "вид {kind}: не хватило мест");
        }
    }

    #[test]
    fn vitiligo_covers_as_much_skin_as_asked() {
        let model = Model::load();
        for kind in 0..5 {
            for share in [5.0, 40.0, 90.0, 100.0] {
                let patches = model.marks.vitiligo(&person(&[(Slider::Vitiligo, share), (Slider::VitiligoKind, marks::value(kind, 5)), (Slider::VitiligoPlace, 33.0)]));
                let white = model.marks.all.iter().filter(|q| patches.order(**q) <= patches.reach.x).count() as f32 / ALL as f32 * 100.0;
                assert!((white - share).abs() < 1.0, "вид {kind}: белой кожи {white:.0}% вместо {share}%");
            }
        }
        // Обычное поровну на обеих сторонах, одностороннее сначала занимает одну.
        let sides = |kind: usize| {
            let patches = model.marks.vitiligo(&person(&[(Slider::Vitiligo, 12.0), (Slider::VitiligoKind, marks::value(kind, 5)), (Slider::VitiligoPlace, 12.0)]));
            let white: Vec<&Vec3> = model.marks.all.iter().filter(|q| patches.order(**q) <= patches.reach.x).collect();
            white.iter().filter(|q| q.x > 0.0).count() as f32 / white.len() as f32
        };
        assert!((0.25..0.75).contains(&sides(0)) && !(0.05..0.95).contains(&sides(2)), "{} и {}", sides(0), sides(2));
    }

    #[test]
    fn vitiligo_is_never_a_mirror_image() {
        let model = Model::load();
        let (mut same, mut all) = (0, 0);
        for kind in [0, 1, 4] {
            for place in 0..6 {
                let patches = model.marks.vitiligo(&person(&[(Slider::Vitiligo, 20.0), (Slider::VitiligoKind, marks::value(kind, 5)), (Slider::VitiligoPlace, place as f32 * 9.0)]));
                for q in model.marks.all.iter().filter(|q| q.x.abs() > 0.15 && patches.order(**q) <= patches.reach.x) {
                    all += 1;
                    same += (patches.order(*q * Vec3::new(-1.0, 1.0, 1.0)) <= patches.reach.x) as usize;
                }
            }
        }
        let share = same as f32 / all as f32;
        println!("зеркально белой кожи {share:.2}");
        // Те же места на обеих сторонах просматриваются, но сами пятна разные: случайно совпало бы 0,2.
        assert!((0.22..0.72).contains(&share), "зеркально белой кожи {share:.2}");
    }
}
