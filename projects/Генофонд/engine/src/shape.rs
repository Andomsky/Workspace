//! Форма человека: где лежит каждая точка с учётом всех ползунков, возраста и роста.

use crate::anatomy;
use crate::blend;
use crate::brow;
use crate::flesh::{Flesh, Soft};
use crate::marks::Patches;
use crate::pose::{self, Motion, Walls};
use crate::hair::Hair;
use crate::joints::{self, Joints};
use crate::model::Model;
use crate::relief::shapes_face;
use crate::tissue;
use crate::touch::Touch;
use crate::waist::{self, Strap};
use genofond_core::person::ADULT;
use genofond_core::{Aging, COUNT, Group, Person, Sex, Slider, fat, growth, training, units};
use glam::{Mat4, Vec3, Vec4};

/// Точки MakeHuman измеряются в десятках сантиметров.
pub const CM: f32 = 0.1;
/// Плотность тела, кг на литр.
const DENSITY: f32 = 0.985;
const SEXES: [&str; 2] = ["female", "male"];
const AGES: [(&str, f32); 4] = [("baby", 1.0), ("child", 12.0), ("young", 25.0), ("old", 90.0)];

pub struct Shape {
    /// Точки в позе А, ступни на высоте 0, рост правильный. Одежда уже отодвинута от тела.
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub height_cm: f32,
    pub weight_kg: f32,
    /// Насколько близко стоят ноги: 1 у стройной женщины, у мужчин и полных стойка шире.
    pub narrow: f32,
    /// 1 у взрослой женщины, 0 у мужчины и ребёнка: стоят и двигаются они по-разному.
    pub womanly: f32,
    /// Во сколько раз голова крупнее нейтральной: для причёсок и ползунков лица.
    pub head_scale: f32,
    /// Высота головы от подбородка до макушки.
    pub head_tall: f32,
    /// Какая доля хода осталась у каждого ползунка: меньше 1, если вместе с другими он упёрся в предел анатомии.
    pub kept: [f32; COUNT],
    /// Брови: своя сетка, посаженная на кожу.
    pub brows: brow::Pair,
    /// На какой высоте над полом босые ступни: толщина подошвы сапог.
    pub barefoot: f32,
    /// Родинки, посаженные на кожу: место на нейтральном теле и радиус. Сначала родовые, потом обычные.
    pub moles: Vec<Vec4>,
    /// Пятна витилиго.
    pub patches: Patches,
    /// Куда сдвинуть точки века, чтобы закрыть глаза, а точки туловища, чтобы кожа ушла под
    /// подпоясанную тунику. И какими тогда станут нормали.
    pub closing: Vec<Vec3>,
    pub closed_normals: Vec<Vec3>,
    /// Кожа у пояса белья: 1 свисает поверх него и открыта, −1 под тканью, 0 как у стройного.
    pub bare: Vec<f32>,
    /// Что дальше всего торчит вбок на каждой высоте.
    pub flanks: Walls,
    /// Чем он касается сам себя и насколько каждая точка может промяться под рукой или ногой.
    pub touch: Touch,
    pub give: Vec<f32>,
    /// Насколько под кожей видны кости и мышцы (`anatomy::seen`).
    pub under: Vec<[f32; 2]>,
    /// Насколько ходят его суставы.
    pub joints: Joints,
    /// На сколько предплечье отклонено от плеча наружу, когда рука прямая.
    pub carry: f32,
    /// Изгиб спины: от -1, плоская, до 1, сильный прогиб.
    pub arch: f32,
    /// Насколько старая шея не держит голову (`genofond_core::posture::droop`).
    pub droop: f32,
    /// Насколько мягкая каждая точка: живот и ткань над ним.
    pub soft: Vec<Soft>,
    /// Как этот живот качается и на какие бёдра ложится.
    pub flesh: Flesh,
    /// На сколько живот выдаётся за ремень, в десятках сантиметров: от него зависит осанка.
    pub belly: f32,
    /// Обхват поясницы там, где носят ремень.
    pub girth_cm: f32,
    /// Ремень. Его нет, если поясница шире самого длинного ремня.
    pub strap: Option<Strap>,
}

/// Ползунки взрослой фигуры: до 18 лет они молчат. Гены у подростка уже есть, но тело остаётся нейтральным, меняются только рост,
/// вес и пропорции. Снижать этот возраст нельзя.
const FIGURE: [Slider; 5] = [Slider::Waist, Slider::WaistHeight, Slider::Hips, Slider::Buttocks, Slider::Thighs];

fn formed(age: f32) -> f32 {
    ((age - ADULT) / 1.5).clamp(0.0, 1.0)
}

/// Какую часть обычной груди снимает нижний край ползунка: `SIZES` в `инструменты/модель/trunk.py`, (3,4 − 1,9) / 3,4.
const SMALLER: f32 = 0.44;

/// Сила ползунка груди. Взрослая женская форма подмешивается и подросткам, и мужчинам с мягкими чертами, а грудь в ней уже есть.
/// Снимаем её целиком: до 18 лет и у мужчин груди нет ни в какой доле.
fn bust(model: &Model, p: &Person) -> f32 {
    let share: f32 = mix(model, p).iter().filter(|(sex, age, _)| *sex == 0 && *age >= 2).map(|m| m.2.max(0.0)).sum();
    let grown = if p.sex == Sex::Female { formed(p.age) } else { 0.0 };
    fat::breast(p) - share * (1.0 - grown) / SMALLER
}

/// Сила каждой пары «пол, возраст». Пол может заходить за края: черты резче или мягче.
fn mix(model: &Model, p: &Person) -> [(usize, usize, f32); 8] {
    mixed(p.sex, p.age, model.ruler.sex_look(p) * formed(p.age))
}

fn mixed(sex: Sex, age: f32, look: f32) -> [(usize, usize, f32); 8] {
    // Резче обычного мужского тело становится осторожно: разница полов, вытянутая дальше настоящей, давала бугор между шеей и плечом.
    let male = if sex == Sex::Male { 1.0 + look * if look > 0.0 { 0.26 } else { 0.4 } } else { -0.1 - look.min(0.0) * -0.15 + look.max(0.0) * 0.45 };
    let next = AGES.iter().position(|a| a.1 >= age).unwrap_or(3).max(1);
    let t = ((age - AGES[next - 1].1) / (AGES[next].1 - AGES[next - 1].1)).clamp(0.0, 1.0);
    // Растут неровно: быстрее всего в первые годы, а к концу взросления всё медленнее. Девочки раньше.
    let t = match next {
        1 => t.powf(0.72),
        2 => 1.0 - (1.0 - t).powf(if sex == Sex::Female { 3.0 } else { 2.0 }),
        _ => t,
    };
    let mut out = [(0, 0, 0.0); 8];
    for sex in 0..2 {
        for age in 0..4 {
            let by_age = if age == next { t } else if age + 1 == next { 1.0 - t } else { 0.0 };
            let by_sex = if sex == 1 { male } else { 1.0 - male };
            out[sex * 4 + age] = (sex, age, by_age * by_sex);
        }
    }
    out
}

/// Формы, которые включает возраст, а не положение ползунка.
pub(crate) const AGING: [Slider; 3] = [Slider::SkinAging, Slider::AgeSag, Slider::AgeDroop];

/// Линейно между значениями в 0, 50 и 100.
pub(crate) fn three(v: f32, at: [f32; 3]) -> f32 {
    if v < 50.0 { at[0] + (at[1] - at[0]) * v / 50.0 } else { at[1] + (at[2] - at[1]) * (v - 50.0) / 50.0 }
}

/// Доля формы «полный» (минус: «худой») и доля формы «сильный».
fn figure(model: &Model, p: &Person) -> (f32, f32) {
    let f = &model.figure[if p.sex == Sex::Male { "male" } else { "female" }];
    let m = &model.figure["muscle"];
    (three(p.weight, [f[0], f[1], f[2]]), three(p.muscle, [m[0], 0.0, m[1]]))
}

/// Человек до старости: кости, мышцы, жир и черты лица уже на месте.
struct Body {
    points: Vec<Vec3>,
    /// Сколько жира под кожей каждой точки и насколько он толстый по сравнению с обычным.
    flesh: Vec<Vec3>,
    padding: Vec<f32>,
    /// Какая доля каждого ползунка подействовала.
    kept: [f32; COUNT],
    /// Как кожа натянута под бровью у головы этого пола, возраста и народа, ещё без ползунков лица.
    lay: brow::Lay,
}

/// То же самое без страховки `crease`: по таким лицам обычных людей она и узнаёт, как гнётся кожа.
pub(crate) fn young_face(model: &Model, p: &Person) -> Vec<Vec3> {
    grown(model, p).points
}

fn grown(model: &Model, p: &Person) -> Body {
    let mut points = model.rest.clone();
    let mut add = |name: String, k: f32| {
        if k.abs() > 1e-4 {
            points.iter_mut().zip(&model.shapes[&name]).for_each(|(p, d)| *p += *d * k);
        }
    };
    let (fat, strong) = figure(model, p);
    let fat = fat - Aging::of(p).shrink * (0.25 + 0.30 * fat.max(0.0));
    for (sex, age, k) in mix(model, p) {
        let who = format!("{}-{}", SEXES[sex], AGES[age].0);
        add(format!("base-{who}"), k);
        add(format!("fat-{who}"), k * fat.max(0.0));
        add(format!("thin-{who}"), k * (-fat).max(0.0));
        if age >= 2 {
            add(format!("muscle-{who}"), k * strong);
        }
    }
    // Шея у взрослого всю жизнь одной длины, какие бы черты пола ему ни дали: её меняет только свой ползунок.
    let neck = |shares: [(usize, usize, f32); 8]| shares.into_iter().filter(|m| m.2.abs() > 1e-4).map(|(sex, age, k)| k * model.neck.long(&model.shapes[&format!("base-{}-{}", SEXES[sex], AGES[age].0)])).sum::<f32>();
    model.neck.lengthen(&mut points, neck(mixed(p.sex, p.age.min(AGES[2].1), 0.0)) - neck(mix(model, p)));
    place_fat(model, p, &mut points);
    place_muscle(model, p, strong, &mut points);
    // Мнётся жир: там, где его больше, кожа уступает глубже, а над костью и связками почти нет.
    let mut flesh = vec![Vec3::ZERO; points.len()];
    for (sex, age, k) in mix(model, p).into_iter().filter(|m| m.2.abs() * fat.max(0.0) > 1e-4) {
        flesh.iter_mut().zip(&model.shapes[&format!("fat-{}-{}", SEXES[sex], AGES[age].0)]).for_each(|(f, d)| *f += *d * k * fat.max(0.0));
    }
    let padding = anatomy::padding(model, p, (-fat).max(0.0), &flesh);
    // Три типа внешности отложены от их среднего, третий это минус сумма первых двух.
    for (people, kind) in ["african", "asian"].into_iter().enumerate() {
        let shares = blend::shares(p, people);
        for (sex, age, k) in mix(model, p) {
            let name = format!("{kind}-{}-{}", SEXES[sex], AGES[age].0);
            model.blend.add(&mut points, &model.rest, &name, &model.shapes[&name], &shares, k);
        }
    }
    let lay = model.brows.lay(&points, model.seams.eye_corners().0);
    let (effect, kept) = model.ruler.effective(p, &points);
    let mut on_face = vec![Vec3::ZERO; points.len()];
    for s in Slider::ALL {
        // Живот, бёдра и другие места видны настолько, насколько человек полон.
        let v = match s {
            Slider::Breast => bust(model, p),
            _ if s.info().group == Group::Fat => effect[s as usize] * fat::visible(p.weight) * 0.5,
            _ => effect[s as usize],
        };
        let v = if FIGURE.contains(&s) { v * formed(p.age) } else { v };
        let [low, high] = &model.sliders[s as usize];
        // У ползунков «нет ... много» нижней половины нет: 50 это ещё «нет».
        if AGING.contains(&s) || s.info().group == Group::Muscles {
            continue;                               // старение идёт последним, поверх готового лица, а мышцы уже стоят
        }
        let k = v.abs() * if matches!(s.info().group, Group::Body | Group::Fat) { 1.0 } else { growth::strength(s, p.age) };
        let target = if shapes_face(s) { &mut on_face } else { &mut points };
        for (i, d) in if v < 0.0 { low } else { high } {
            target[*i as usize] += *d * k;
        }
    }
    model.relief.calm(&mut on_face);
    points.iter_mut().zip(&on_face).for_each(|(p, d)| *p += *d);
    model.contour.fill(&mut points);
    let room = model.contour.at_mouth(&points);
    model.lips.sculpt(p, &effect, &on_face, room, &mut points);
    Body { points, flesh, padding, kept, lay }
}

impl Shape {
    pub fn new(model: &Model, p: &Person) -> Shape {
        let Body { mut points, flesh, padding, kept, lay } = grown(model, p);
        model.crease.iron(&mut points);
        if p.age > 30.0 {
            let young = points.clone();
            grow_old(model, p, &padding, &mut points);
            model.crease.sag_together(&young, &mut points);
            bony_hands(model, p, &mut points);
        }
        model.crease.round_bag(&mut points, ((p.weight - 56.0) / 18.0).clamp(0.0, 1.0));
        model.seams.close_lips(&mut points);
        model.seams.part_lids(&mut points);

        // Рост: масштабируем тело целиком, голова меняется слабее туловища.
        let height_cm = units::height_cm(p);
        let skin = &model.triangles[model.part("skin").start as usize..model.part("skin").end as usize];
        let shoes = &model.triangles[model.part("trousers").start as usize..model.part("trousers").end as usize];
        let head_bone = model.bone_index("head");
        let neck = points[model.joints + 2 * head_bone];
        let is_head: Vec<f32> = (0..points.len()).map(|i| head_share(&model.bone, &model.weight, i, head_bone)).collect();
        let top = skin.iter().map(|i| points[*i as usize].y).fold(f32::MIN, f32::max);
        let floor = shoes.iter().map(|i| points[*i as usize].y).fold(f32::MAX, f32::min);
        let want = height_cm * CM;
        // want = scale * ((top - neck) * scale^-k + (neck - floor)); несколько шагов сходятся.
        const KEEP: f32 = 0.55;
        const BIG_HEAD: f32 = 1.07; // чуть крупнее настоящей: лицо лучше читается
        let mut scale = want / (top - floor);
        for _ in 0..6 {
            scale = want / ((top - neck.y) * BIG_HEAD * scale.powf(-KEEP) + neck.y - floor);
        }
        let head = BIG_HEAD * scale.powf(-KEEP);
        let mut waist = model.torso.settle(p, &mut points, scale);
        // У полных ткань перекинута с груди на живот: между ними она не проваливается, и поперёк груди не ложится складка.
        model.bodice.soften(&mut points, 9 + (18.0 * ((p.weight - 58.0) / 22.0).clamp(0.0, 1.0)) as usize);
        model.torso.tuck(&points, &mut waist, waist::size(p.age));
        for (p, share) in points.iter_mut().zip(&is_head) {
            let k = 1.0 + (head - 1.0) * share;
            *p = (neck + (*p - neck) * k - Vec3::Y * floor) * scale;
        }

        // На ребёнке та же ткань выглядела бы слишком толстой.
        let thickness = 0.55 + 0.45 * (p.age / 16.0).min(1.0);
        let mut normals = normals(&points, &model.triangles);
        let mut offset = model.offset.clone();
        model.legs.ease(&points, scale).iter().for_each(|(i, share)| offset[*i] *= share);
        for i in 0..points.len() {
            points[i] += normals[i] * offset[i] * scale * thickness;
        }
        let narrow = pose::narrow(p);
        model.legs.level(&mut points, narrow);
        normals = self::normals(&points, &model.triangles);
        let sole = shoes.iter().map(|i| points[*i as usize].y).fold(f32::MAX, f32::min);
        points.iter_mut().for_each(|p| p.y -= sole);
        let barefoot = skin.iter().map(|i| points[*i as usize].y).fold(f32::MAX, f32::min);

        // Голова от подбородка до макушки: по ней встаёт камера, у малышей голова меньше.
        let head_points = skin.iter().map(|i| *i as usize).filter(|&i| model.rest[i].y > 6.35 && is_head[i] > 0.9).map(|i| points[i].y);
        let head_tall = head_points.clone().fold(f32::MIN, f32::max) - head_points.fold(f32::MAX, f32::min);

        let strap = waist.belted.then(|| model.torso.strap(&points, scale * waist::size(p.age)));

        let mut closing = model.seams.close_eyes(&points, ["eye_l", "eye_r"].map(|eye| ball(model, eye, &points)));
        waist.squeeze.iter().for_each(|(i, d)| closing[*i] = *d * scale);
        let mut bare = vec![0.0; points.len()];
        waist.bare.iter().for_each(|(i, open)| bare[*i] = *open);
        let mut soft = vec![Soft::default(); points.len()];
        waist.soft.iter().for_each(|(i, s)| soft[*i] = *s);
        let closed: Vec<Vec3> = points.iter().zip(&closing).map(|(p, c)| *p + *c).collect();
        let (opened, closed_normals) = (self::normals(&points, &model.triangles), self::normals(&closed, &model.triangles));
        if waist.belted {
            // Под штанами кожи не видно никогда, а в шаге нога у паха сгибается круче ткани: поджимаем кожу глубже.
            for &i in skin {
                let (i, at) = (i as usize, model.rest[i as usize]);
                let deep = 0.25 * ((at.y + 1.4) / 0.4).min((waist.belt - 0.05 - at.y) / 0.3).min((2.2 - at.x.abs()) / 0.2).clamp(0.0, 1.0);
                closing[i] = closed[i] - points[i] - closed_normals[i] * deep * scale;
            }
        }

        let mut shape = Shape { narrow, womanly: pose::womanly(p), weight_kg: weight_kg(model, p, height_cm), belly: waist.belly, girth_cm: waist.girth_cm, bare, soft, flanks: model.flanks.widest(&points), flesh: Flesh::default(), touch: Touch::default(), give: vec![], under: anatomy::seen(model, p, &padding), joints: vec![], carry: joints::carry(p), arch: p.signed(Slider::BackCurve), droop: genofond_core::posture::droop(p), strap, closing, closed_normals, points, normals, height_cm, head_scale: head * scale, head_tall, kept, brows: Default::default(), barefoot,
            moles: p.moles.iter().map(|m| model.on_skin(m.at.into()).extend(m.size * 0.01)).chain(model.marks.moles(p)).collect(),
            patches: model.marks.vitiligo(p) };
        // Подвижность уменьшает ожирение: индекс массы тела от 25 до 35.
        let mass_index = shape.weight_kg / (height_cm * 0.01).powi(2);
        shape.joints = joints::joints(model, p, ((mass_index - 25.0) / 10.0).clamp(0.0, 1.0));
        let bones = pose::bones(model, &shape, Motion { stoop: pose::stoop(p), ..Default::default() });
        let size = scale * waist::size(p.age);
        let slim = 1.0 - ((p.weight - 54.0) / 14.0).clamp(0.0, 1.0);
        model.joint_skin.mend(model, &bones, slim, &mut shape.points);
        model.torso.hang(model, &bones, &mut shape.points, size, waist.belted, &shape.soft);
        model.skirt.soften(&mut shape.points, 8);
        shape.normals = self::normals(&shape.points, &model.triangles);
        for cloth in &model.cloth {
            cloth.pull(&mut shape.points, &shape.normals);
        }
        shape.normals = self::normals(&shape.points, &model.triangles);
        model.lips.level_corners(&mut shape.normals);
        // Закрытый глаз меняет свет только на веках. Остальной коже нужны те же нормали, что у открытого: раньше при моргании у уголков
        // губ на миг проступала тень (снимок владельца, 02.01.2027).
        let turned = shape.closed_normals.iter().zip(&opened).zip(&shape.normals);
        shape.closed_normals = turned.map(|((shut, open), now)| if shut.distance_squared(*open) < 1e-9 { *now } else { (*now + *shut - *open).normalize_or(*now) }).collect();
        shape.flanks = model.flanks.widest(&shape.points);
        shape.flesh = Flesh::new(model, &shape, &bones, p, size);
        shape.give = flesh.iter().map(|f| (0.06 + 0.7 * f.length()) * scale).collect();
        shape.touch = Touch::new(model, &shape, size);
        shape.brows = brow::grow(model, p, &lay, &shape.kept, &shape.points, &shape.normals, shape.head_scale);
        shape
    }

    /// Матрица точки в позе `bones`. Живот держит таз, за ногой он не ходит.
    pub fn matrix(&self, model: &Model, bones: &[Mat4], point: usize) -> Mat4 {
        pose::hold(model, bones, point, self.soft[point].held)
    }

    /// Где точка стоит в этой позе, пока живот не качается и ни во что не упёрся.
    pub fn stand(&self, model: &Model, bones: &[Mat4], point: usize) -> Vec3 {
        self.matrix(model, bones, point).transform_point3(self.points[point])
    }
}

impl Shape {
    /// Волосы на этом человеке: точки и нормали. `spread` раздвигает их от кожи.
    pub fn hair(&self, model: &Model, hair: &Hair, spread: f32) -> (Vec<Vec3>, Vec<Vec3>) {
        let (scale, shift) = self.head_fit(model);
        let general = |p: Vec3| p * scale + shift;
        let points: Vec<Vec3> = hair.points.iter().map(|h| {
            // Сначала двигаемся вместе с головой целиком, потом повторяем кожу рядом.
            let local: Vec3 = (0..4).map(|k| {
                let i = h.near[k] as usize;
                (self.points[i] - general(model.rest[i])) * h.pull[k]
            }).sum();
            let p = general(h.rest) + local * h.follow + h.out * scale * spread;
            // Кожа под волосами могла выступить: держим прежнее расстояние до неё.
            let i = h.near[0] as usize;
            let was = (h.rest - model.rest[i]).dot(model.rest_normals[i]);
            if !(0.0..0.35).contains(&was) {
                return p;
            }
            let now = (p - self.points[i]).dot(self.normals[i]);
            p + self.normals[i] * ((was * 0.85 + 0.012) * self.head_scale - now).max(0.0)
        }).collect();
        let normals = normals(&points, &hair.triangles);
        (points, normals)
    }

    /// Ресницы: корни лежат точно на краю века, поэтому, в отличие от волос, от кожи их не отодвигаем.
    /// Третьим идёт сдвиг для закрытых глаз: кончики опускаются ниже корней.
    pub fn lashes(&self, model: &Model) -> (Vec<Vec3>, Vec<Vec3>, Vec<Vec3>) {
        let (scale, shift) = self.head_fit(model);
        let points: Vec<Vec3> = model.lashes.points.iter().map(|h| {
            let on_lid: Vec3 = (0..4).map(|k| {
                let i = h.near[k] as usize;
                (self.points[i] - model.rest[i] * scale - shift) * h.pull[k]
            }).sum();
            h.rest * scale + shift + on_lid + h.out * scale
        }).collect();
        let normals = normals(&points, &model.lashes.triangles);
        let closing = model.lashes.points.iter().map(|h| {
            (0..4).map(|k| self.closing[h.near[k] as usize] * h.pull[k]).sum::<Vec3>() - Vec3::Y * h.out.y.max(0.0) * scale.y * 1.35
        }).collect();
        (points, normals, closing)
    }

    /// Масштаб и сдвиг, которые лучше всего переводят нейтральную голову в эту.
    fn head_fit(&self, model: &Model) -> (Vec3, Vec3) {
        let head = model.bone_index("head");
        let ids: Vec<usize> = (0..model.joints).filter(|&i| model.rest[i].y > 6.4 && head_share(&model.bone, &model.weight, i, head) > 0.9).collect();
        let n = ids.len() as f32;
        let (a, b) = ids.iter().fold((Vec3::ZERO, Vec3::ZERO), |(a, b), &i| (a + model.rest[i] / n, b + self.points[i] / n));
        let (ab, aa) = ids.iter().fold((Vec3::ZERO, Vec3::ZERO), |(ab, aa), &i| {
            let d = model.rest[i] - a;
            (ab + d * (self.points[i] - b), aa + d * d)
        });
        let scale = ab / aa;
        (scale, b - a * scale)
    }
}

/// Старит готовое лицо: кожа обвисает и усыхает, но не глубже костей и не дальше, чем тянется.
fn grow_old(model: &Model, p: &Person, padding: &[f32], points: &mut [Vec3]) {
    let young = points.to_vec();
    let normals = normals(&young, &model.triangles);
    let aging = Aging::of(p);
    // Одна сторона лица обычно обвисает сильнее другой.
    let lean = p.signed(Slider::AsymSag) * 0.5;
    for (slider, k) in AGING.into_iter().zip([aging.bone, aging.sag, aging.droop]) {
        let lean = if slider == Slider::SkinAging { lean * 0.3 } else { lean };
        for (i, d) in &model.sliders[slider as usize][1] {
            let i = *i as usize;
            // Грудь держится на клетке, сползает только мягкое: у худого почти нечему, у полного заметно.
            let soft = if slider == Slider::AgeSag { 1.0 + ((padding[i] / 0.9).clamp(0.4, 2.2) - 1.0) * model.fat_places[i][6] as f32 / 255.0 } else { 1.0 };
            points[i] += *d * k * soft * (1.0 + lean * (model.rest[i].x / 0.22).tanh());
        }
    }
    // Ухо держит хрящ, а слуховой проход закреплён в черепе: ухо чуть опускается целиком и почти не тянется.
    for side in [-1.0, 1.0] {
        let ear = |i: usize| if model.rest[i].x * side > 0.0 { model.masks[i][2] as f32 / 255.0 } else { 0.0 };
        let root = |i: &usize| (0.10..0.45).contains(&ear(*i));
        let (sum, n) = (0..model.joints).filter(root).fold((Vec3::ZERO, 0.0), |(s, n), i| (s + points[i] - young[i], n + 1.0));
        let shift = sum / f32::max(n, 1.0);
        for i in 0..model.joints {
            let hold = ((ear(i) - 0.15) / 0.35).clamp(0.0, 1.0);
            if hold > 0.0 {
                let own = points[i] - young[i];
                points[i] = young[i] + own.lerp(shift * 0.25 + own * 0.35, hold);
            }
        }
    }
    for (i, depth) in &model.skin.points {
        let i = *i as usize;
        // Шея тоже худеет, но не проваливается: под ней мышцы и гортань.
        points[i] -= normals[i] * depth.min(0.16) * aging.shrink * 0.75 * tissue::dries(model.rest[i]);
    }
    model.skin.settle(&young, &normals, &thinned(model, p, &normals), points);
}

/// Худое старение кистей: пальцы между суставами теряют мякоть, а сами суставы остаются, и рука
/// выглядит костлявой. Точки сходятся к кости, а не сдвигаются внутрь: так соседние не расходятся.
fn bony_hands(model: &Model, p: &Person, points: &mut [Vec3]) {
    // У истощённых мякоти уже почти нет, им убавляем меньше.
    let loss = 0.34 * Aging::of(p).shrink.min(1.2) * (0.3 + 0.7 * (p.weight / 30.0).min(1.0));
    if loss < 1e-3 {
        return;
    }
    let bones: Vec<Option<(Vec3, Vec3)>> = (0..model.bones.len())
        .map(|b| pose::is_finger(&model.bones[b].name).then(|| (points[model.joints + 2 * b], points[model.joints + 2 * b + 1]))).collect();
    for i in 0..model.joints {
        // Палец ведут одна-две кости: берём сдвиг по каждой с её весом, тогда на суставе нет уступа.
        let mut shift = Vec3::ZERO;
        for (bone, weight) in model.bone[i].iter().zip(model.weight[i]) {
            let Some((a, b)) = bones[*bone as usize] else { continue };
            let t = ((points[i] - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
            let flesh = 4.0 * t * (1.0 - t);
            shift += (a + (b - a) * t - points[i]) * (loss * flesh * weight as f32 / 255.0);
        }
        points[i] += shift;
    }
}

/// Раскладывает жир по местам: где-то его больше обычного, где-то меньше, всего столько же.
fn place_fat(model: &Model, p: &Person, points: &mut [Vec3]) {
    let share = |sex: &str| model.fat_volume[sex];
    let shift = fat::shift(p, share(if p.sex == Sex::Male { "male" } else { "female" }));
    let shapes = mix(model, p).map(|(sex, age, k)| (&model.shapes[&format!("fat-{}-{}", SEXES[sex], AGES[age].0)], k));
    for (i, place) in model.fat_places.iter().enumerate() {
        let k: f32 = place.iter().zip(shift).map(|(w, d)| *w as f32 / 255.0 * d).sum();
        if k.abs() > 1e-3 {
            points[i] += shapes.iter().map(|(shape, part)| shape[i] * *part).sum::<Vec3>() * k;
        }
    }
}

/// Насколько в этой точке мышц больше или меньше, чем по общему ползунку: какие он качал.
pub(crate) fn trained(model: &Model, shift: &[f32; 8], point: usize) -> f32 {
    model.muscle_places[point].iter().zip(shift).map(|(w, d)| *w as f32 / 255.0 * d).sum()
}

/// Наращивает мышцы там, где их качали.
fn place_muscle(model: &Model, p: &Person, strong: f32, points: &mut [Vec3]) {
    let shift = training::shift(p);
    if shift.iter().all(|d| d.abs() < 1e-3) {
        return;
    }
    let shapes: Vec<_> = mix(model, p).into_iter().filter(|m| m.1 >= 2 && m.2.abs() > 1e-4).map(|(sex, age, k)| (&model.shapes[&format!("muscle-{}-{}", SEXES[sex], AGES[age].0)], k)).collect();
    for (i, point) in points.iter_mut().enumerate() {
        // Совсем без мышц не бывает, и сверх предела они не растут.
        let k = (strong + trained(model, &shift, i)).clamp(-0.55, 1.35) - strong;
        if k.abs() > 1e-3 {
            *point += shapes.iter().map(|(shape, part)| shape[i] * *part).sum::<Vec3>() * k;
        }
    }
}

/// Центр и радиус глазного яблока вместе с роговицей.
fn ball(model: &Model, eye: &str, points: &[Vec3]) -> (Vec3, f32) {
    let range = model.part(eye);
    let own: Vec<Vec3> = model.triangles[range.start as usize..range.end as usize].iter().map(|i| points[*i as usize]).collect();
    let (low, high) = own.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
    let centre = (low + high) / 2.0;
    (centre, own.iter().map(|p| p.distance(centre)).fold(0.0, f32::max))
}

/// На сколько кожа худого человека уже ближе к кости, чем у обычного: столько ткани он потерял до старости.
fn thinned(model: &Model, p: &Person, normals: &[Vec3]) -> Vec<f32> {
    let thin = (-figure(model, p).0).max(0.0);
    let mut moved = vec![Vec3::ZERO; normals.len()];
    for (sex, age, k) in mix(model, p) {
        let shape = &model.shapes[&format!("thin-{}-{}", SEXES[sex], AGES[age].0)];
        model.skin.points.iter().for_each(|(i, _)| moved[*i as usize] += shape[*i as usize] * k * thin);
    }
    // Лоб лежит прямо на кости, поэтому его сдвиг это сдвиг всей головы.
    let brow: Vec<usize> = model.skin.points.iter().map(|(i, _)| *i as usize).filter(|&i| model.rest[i].y > 7.7 && model.rest[i].z > 1.0).collect();
    let whole = brow.iter().map(|&i| moved[i]).sum::<Vec3>() / brow.len().max(1) as f32;
    moved.iter().zip(normals).map(|(m, n)| (-(*m - whole).dot(*n)).max(0.0)).collect()
}

pub(crate) fn head_share(bone: &[[u8; 4]], weight: &[[u8; 4]], point: usize, head: usize) -> f32 {
    (0..4).filter(|&k| bone[point][k] as usize == head).map(|k| weight[point][k] as f32 / 255.0).sum()
}

/// Гладкие нормали: сумма нормалей соседних граней с весом по площади.
pub fn normals(points: &[Vec3], triangles: &[u16]) -> Vec<Vec3> {
    let mut out = vec![Vec3::ZERO; points.len()];
    for t in triangles.chunks_exact(3) {
        let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
        let n = (points[b] - points[a]).cross(points[c] - points[a]);
        out[a] += n;
        out[b] += n;
        out[c] += n;
    }
    out.iter_mut().for_each(|n| *n = n.normalize_or(Vec3::Y));
    out
}

/// Вес по объёму тела при данном росте.
pub fn weight_kg(model: &Model, p: &Person, height_cm: f32) -> f32 {
    let volume = model.muscle_volume[if p.sex == Sex::Male { "male" } else { "female" }];
    let trained: f32 = training::shift(p).iter().zip(volume).map(|(d, v)| d * v).sum();
    let (row, tr) = ((p.weight / 25.0).clamp(0.0, 3.999), (p.muscle / 50.0 + trained).clamp(0.0, 1.999));
    let mut kg = 0.0;
    for (sex, age, k) in mix(model, p) {
        let (own, volumes) = &model.body[sex * 4 + age];
        let at = |i: usize, j: usize| volumes[i * 3 + j];
        let (i, j, a, b) = (row as usize, tr as usize, row.fract(), tr.fract());
        let litres = (at(i, j) * (1.0 - b) + at(i, j + 1) * b) * (1.0 - a) + (at(i + 1, j) * (1.0 - b) + at(i + 1, j + 1) * b) * a;
        kg += k * litres * (height_cm * CM / own).powi(3) * DENSITY;
    }
    kg
}

/// Подбирает полноту под вес в килограммах. Возвращает получившийся вес.
pub fn set_weight_kg(model: &Model, p: &mut Person, kg: f32) -> f32 {
    let height = units::height_cm(p);
    let (mut low, mut high) = (0.0f32, 100.0f32);
    for _ in 0..24 {
        p.weight = (low + high) / 2.0;
        if weight_kg(model, p, height) < kg { low = p.weight } else { high = p.weight }
    }
    weight_kg(model, p, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use genofond_core::random::Random;

    /// Высота сустава и длина кости в долях роста, без позы.
    fn bone(model: &Model, p: &Person, name: &str) -> (f32, f32) {
        let s = Shape::new(model, p);
        let i = model.joints + 2 * model.bone_index(name);
        ((s.points[i].y - s.barefoot) / (s.height_cm * CM), s.points[i].distance(s.points[i + 1]) / (s.height_cm * CM))
    }

    #[test]
    fn bones_stand_where_they_do_in_living_people() {
        // ANSUR II, 6068 человек: высота колена и вертела, длина плеча и предплечья.
        let model = Model::load();
        for (sex, knee, arm, fore) in [(Sex::Male, 0.281, 0.160, 0.160), (Sex::Female, 0.285, 0.160, 0.156)] {
            let p = Person { sex, age: 28.0, weight: 45.0, ancestry: [1.0 / 3.0; 3], ..Default::default() };
            for (name, want, slack) in [("calf_l", knee, 0.008), ("thigh_l", 0.518, 0.010)] {
                let now = bone(&model, &p, name).0;
                assert!((now - want).abs() < slack, "{sex:?} {name}: {now:.3} вместо {want}");
            }
            for (name, want) in [("upperarm_l", arm), ("lowerarm_l", fore)] {
                let now = bone(&model, &p, name).1;
                assert!((now / want - 1.0).abs() < 0.05, "{sex:?} {name}: {now:.3} вместо {want}");
            }
        }
    }

    /// Обхват руки или ноги лентой поперёк кости на такой её доле, в сантиметрах.
    fn around(model: &Model, shape: &Shape, bone: &str, share: f32) -> f32 {
        let i = model.joints + 2 * model.bone_index(bone);
        let (from, to) = (shape.points[i], shape.points[i + 1]);
        let (at, along) = (from.lerp(to, share), (to - from).normalize());
        let (side, ahead) = along.any_orthonormal_pair();
        let skin = model.part("skin");
        let mut cut = vec![];
        for t in model.triangles[skin.start as usize..skin.end as usize].chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (shape.points[t[k] as usize] - at, shape.points[t[(k + 1) % 3] as usize] - at);
                let (da, db) = (a.dot(along), b.dot(along));
                if da * db < 0.0 {
                    let q = a.lerp(b, da / (da - db));
                    if q.length() < 1.35 { cut.push(glam::Vec2::new(q.dot(side), q.dot(ahead))); }
                }
            }
        }
        let line = crate::waist::hull(cut);
        crate::waist::perimeter(&line) / CM
    }

    #[test]
    fn limbs_are_as_thick_as_in_living_people() {
        // ANSUR II при росте 177 и 164 и весе 71 и 56: над коленом, икра, лодыжка. Бицепс расслабленной руки.
        let model = Model::load();
        for (sex, height, kg, want) in [(Sex::Male, 177.0, 71.0, [37.8, 36.4, 22.0, 29.2]), (Sex::Female, 164.0, 56.0, [36.4, 34.6, 20.8, 25.0])] {
            let mut p = Person { sex, age: 28.0, ancestry: [1.0 / 3.0; 3], ..Default::default() };
            p.set(Slider::Height, 50.0);
            let kg = kg * (units::height_cm(&p) / height).powi(2);
            set_weight_kg(&model, &mut p, kg);
            let shape = Shape::new(&model, &p);
            let scale = height / shape.height_cm;
            let now = [("thigh_l", 0.89), ("calf_l", 0.33), ("calf_l", 0.87), ("upperarm_l", 0.60)].map(|(bone, share)| around(&model, &shape, bone, share) * scale);
            println!("{sex:?}: {now:.1?} вместо {want:?}, вес {:.0}", p.weight);
            assert!(now.iter().zip(want).all(|(a, b)| (a / b - 1.0).abs() < 0.08), "{sex:?}: {now:.1?} вместо {want:?}");
        }
    }

    #[test]
    fn peoples_differ_in_their_bones_as_measured() {
        let model = Model::load();
        let of = |ancestry, name| bone(&model, &Person { sex: Sex::Male, age: 28.0, weight: 45.0, ancestry, ..Default::default() }, name);
        let (african, asian, european) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        let legs = |a| of(a, "thigh_l").0;
        assert!(legs(african) > legs(european) + 0.008 && legs(asian) < legs(european), "ноги: {:.3} {:.3} {:.3}", legs(african), legs(asian), legs(european));
        let fore = |a| of(a, "lowerarm_l").1;
        assert!((0.03..0.09).contains(&(fore(african) / fore(european) - 1.0)), "предплечье: {:.3} против {:.3}", fore(african), fore(european));
    }

    #[test]
    fn every_bone_slider_moves_its_own_bone() {
        let model = Model::load();
        let at = |slider, v| { let mut p = Person { sex: Sex::Male, age: 28.0, weight: 45.0, ..Default::default() }; p.set(slider, v); p };
        let ratio = |slider, name: &str, length: bool| {
            let get = |v| { let b = bone(&model, &at(slider, v), name); if length { b.1 } else { b.0 } };
            get(100.0) / get(0.0)
        };
        assert!(ratio(Slider::LegLength, "thigh_l", false) > 1.12, "ноги");
        assert!(ratio(Slider::Forearm, "lowerarm_l", true) > 1.2, "предплечья");
        assert!(ratio(Slider::ArmLength, "upperarm_l", true) > 1.15, "руки");
        let wide = |slider, v: f32, name: &str| { let s = Shape::new(&model, &at(slider, v)); s.points[model.joints + 2 * model.bone_index(name)].x };
        // Край ползунка это край живых людей: плечи расходятся на пятую часть, не больше.
        assert!(wide(Slider::Shoulders, 100.0, "upperarm_l") > 1.15 * wide(Slider::Shoulders, 0.0, "upperarm_l"), "плечи");
        assert!(wide(Slider::Hips, 100.0, "thigh_l") > 1.15 * wide(Slider::Hips, 0.0, "thigh_l"), "таз");
    }

    #[test]
    fn everyone_has_the_asked_height_and_a_sane_weight() {
        let model = Model::load();
        let mut random = Random::new(2);
        for i in 0..40 {
            let mut p = random.person();
            p.age = 1.0 + (i * 7 % 100) as f32;
            let s = Shape::new(&model, &p);
            let skin = model.part("skin");
            let top = model.triangles[skin.start as usize..skin.end as usize].iter().map(|i| s.points[*i as usize].y).fold(0.0, f32::max);
            // Макушка выше роста на толщину подошвы.
            assert!((0.0..2.5).contains(&(top / CM - s.height_cm)), "рост {} вместо {}", top / CM, s.height_cm);
            let bmi = s.weight_kg / (s.height_cm / 100.0).powi(2);
            assert!((9.0..60.0).contains(&bmi), "ИМТ {bmi} в {} лет", p.age);
            assert!(s.points.iter().chain(&s.normals).all(|v| v.is_finite()));
        }
    }

    #[test]
    fn old_skin_stays_over_the_bone_and_does_not_tear() {
        let model = Model::load();
        let mut random = Random::new(8);
        for i in 0..40 {
            let mut p = random.person();
            p.weight = (i * 37 % 101) as f32;
            p.age = 100.0 - (i % 4) as f32 * 9.0;
            if i % 2 == 0 {
                p.set(Slider::AsymSag, 100.0);
            }
            let mut points = Shape::new(&model, &Person { age: 30.0, ..p.clone() }).points;
            let young = points.clone();
            let normals = normals(&young, &model.triangles);
            let padding = vec![1.0; points.len()];
            grow_old(&model, &p, &padding, &mut points);
            let torn = model.skin.edges.iter().filter(|[a, b]| {
                let (a, b) = (*a as usize, *b as usize);
                points[a].distance(points[b]) > young[a].distance(young[b]) * 1.6
            }).count();
            assert!(torn * 500 < model.skin.edges.len(), "слишком растянуто рёбер: {torn}");
            // Худой уже потерял часть ткани, поэтому запас до кости у него меньше.
            let lost = thinned(&model, &p, &normals);
            for (i, depth) in &model.skin.points {
                let i = *i as usize;
                let inward = (young[i] - points[i]).dot(normals[i]);
                let room = (depth * 0.85 - lost[i]).max(depth * 0.10);
                assert!(inward <= room + 1e-3, "кожа ушла в кость на {}", inward - room);
            }
        }
    }

    #[test]
    fn children_differ_almost_as_much_as_adults() {
        let model = Model::load();
        let face: Vec<usize> = (0..model.joints).filter(|&i| model.rest[i].y > 6.3 && model.rest[i].z > 0.6 && model.masks[i][3] > 200).collect();
        // Лицо без размера и места: в долях его собственной высоты.
        let own = |person: &Person| -> Vec<Vec3> {
            let points = Shape::new(&model, person).points;
            let centre = face.iter().map(|&i| points[i]).sum::<Vec3>() / face.len() as f32;
            let size = (face.iter().map(|&i| points[i].distance_squared(centre)).sum::<f32>() / face.len() as f32).sqrt();
            face.iter().map(|&i| (points[i] - centre) / size).collect()
        };
        let spread = |age: f32| {
            let all: Vec<Vec<Vec3>> = (0..24).map(|seed| own(&Person { age, ..Random::new(seed).settler([0.0, 0.0, 1.0]) })).collect();
            let mut sum = 0.0;
            for a in 0..all.len() {
                for b in 0..a {
                    sum += (all[a].iter().zip(&all[b]).map(|(p, q)| p.distance_squared(*q)).sum::<f32>() / face.len() as f32).sqrt();
                }
            }
            sum / (all.len() * (all.len() - 1) / 2) as f32
        };
        let adults = spread(28.0);
        for age in [1.0, 4.0, 9.0] {
            let share = spread(age) / adults;
            assert!(share > 0.70, "в {age} лет лица различаются в {share:.2} раза слабее, чем у взрослых");
        }
    }

    /// Наклон глаз один на всю жизнь: с возрастом меняются размер и щель, а не угол.
    #[test]
    fn eyes_keep_their_tilt_for_life() {
        let model = Model::load();
        let (inner, outer) = model.seams.eye_corners();
        let tilt = |p: &Person| { let v = Shape::new(&model, p).points; let d = v[outer] - v[inner]; d.y.atan2(d.x).to_degrees() };
        for seed in 0..12 {
            let grown = Random::new(seed).person();
            let adult = tilt(&Person { age: 25.0, ..grown.clone() });
            for age in [1.0, 4.0, 9.0, 14.0] {
                let child = tilt(&Person { age, ..grown.clone() });
                assert!((child - adult).abs() < 2.0, "человек {seed}, {age} лет: наклон глаз {child:.1}° вместо {adult:.1}°");
            }
        }
    }

    /// Лишняя единица от округления весов уводила точки головы на полсантиметра, и кожа на шее рвалась зубцами.
    #[test]
    fn bone_weights_add_up_and_the_neck_never_folds() {
        let model = Model::load();
        assert!(model.weight.iter().all(|w| w.iter().map(|v| *v as u32).sum::<u32>() == 255), "веса костей не складываются в единицу");
        let part = model.part("skin");
        for sex in [Sex::Male, Sex::Female] {
            for people in 0..3 {
                let mut p = Person { sex, age: 28.0, ..Default::default() };
                p.ancestry = std::array::from_fn(|i| (i == people) as u8 as f32);
                let s = Shape::new(&model, &p);
                let bones = pose::bones(&model, &s, Motion::default());
                let at: Vec<Vec3> = (0..model.joints).map(|i| s.stand(&model, &bones, i)).collect();
                let turned = model.triangles[part.start as usize..part.end as usize].chunks_exact(3).filter(|t| {
                    let rest = |k: usize| model.rest[t[k] as usize];
                    let across = |f: &dyn Fn(usize) -> Vec3| (f(1) - f(0)).cross(f(2) - f(0));
                    let middle = (rest(0) + rest(1) + rest(2)) / 3.0;
                    (4.9..6.3).contains(&middle.y) && middle.x.abs() < 1.1 && across(&rest).dot(across(&|k| at[t[k] as usize])) <= 0.0
                }).count();
                assert_eq!(turned, 0, "{sex:?}, народ {people}: кожа на шее сложилась");
            }
        }
    }

    /// Плечи и ноги одно время тянули за собой голову: у широкоплечих лицо становилось квадратным, у длинноногих коротким.
    #[test]
    fn body_bones_leave_the_face_alone() {
        use genofond_core::Size::*;
        let model = Model::load();
        for s in Slider::ALL.into_iter().filter(|s| s.info().group == Group::Body && !matches!(s, Slider::Height | Slider::SexLook)) {
            for v in [0.0, 100.0] {
                let mut p = Person { age: 28.0, ..Default::default() };
                let size = |p: &Person| { let s = Shape::new(&model, p); [FaceHeight, CheekWidth, JawWidth, NoseHeight, EyeLength].map(|size| model.ruler.measure(size, &s.points) / s.head_scale) };
                let before = size(&p);
                p.set(s, v);
                for (a, b) in before.iter().zip(size(&p)) {
                    assert!((a - b).abs() < 1.5, "{} {v}: лицо изменилось на {:.1} мм", s.info().name, b - a);
                }
            }
        }
    }

    /// Лица случайных людей не вытянуты и не приплюснуты: высота к ширине в скулах как у живых, 88 ± 4 из ста.
    #[test]
    fn random_faces_keep_human_proportions() {
        use genofond_core::Size::*;
        let model = Model::load();
        let index = |p: &Person| { let s = Shape::new(&model, p); (model.ruler.measure(FaceHeight, &s.points) / model.ruler.measure(CheekWidth, &s.points), model.ruler.measure(JawWidth, &s.points) / model.ruler.measure(CheekWidth, &s.points)) };
        let mut far = 0;
        for seed in 0..240 {
            let p = Person { age: 28.0, ..Random::new(seed).person() };
            let usual = index(&Person { age: 28.0, sex: p.sex, ancestry: p.ancestry, weight: p.weight, ..Default::default() });
            let own = index(&p);
            assert!((0.84..1.17).contains(&(own.0 / usual.0)), "человек {seed}: лицо длиннее обычного в {:.2} раза", own.0 / usual.0);
            assert!(own.1 / usual.1 < 1.17, "человек {seed}: челюсть шире обычной в {:.2} раза", own.1 / usual.1);
            far += ((own.0 / usual.0 - 1.0).abs() > 0.09) as usize;
        }
        assert!(far < 24, "необычных лиц {far} из 240");
    }

    /// Крепкая спина это треугольник: от талии к подмышкам она только шире, а растёт вся, до самой шеи.
    #[test]
    fn a_trained_back_is_a_triangle_up_to_the_neck() {
        let model = Model::load();
        let skin: Vec<usize> = (0..model.joints).filter(|&i| model.rest[i].y > 1.9 && model.rest[i].y < 5.7 && model.under[i][2] > 0).collect();
        let arm = |i: usize| (0..4).filter(|&k| { let n = &model.bones[model.bone[i][k] as usize].name; ["upperarm", "lowerarm", "forearm", "deltoid"].iter().any(|a| n.starts_with(a)) }).map(|k| model.weight[i][k] as u32).sum::<u32>();
        let back = |v: f32| { let mut p = Person { sex: Sex::Male, age: 28.0, weight: 32.0, muscle: 62.0, ..Default::default() }; p.set(Slider::TrainBack, v); Shape::new(&model, &p).points };
        let (usual, strong) = (back(50.0), back(100.0));
        let wide = |y: f32| skin.iter().filter(|&&i| (model.rest[i].y - y).abs() < 0.14 && arm(i) < 60).map(|&i| strong[i].x).fold(0.0, f32::max);
        let widths = [2.4, 2.9, 3.4, 3.9].map(wide);
        assert!(widths.windows(2).all(|w| w[1] > w[0]), "спина не сужается к талии: {widths:?}");
        // На сколько спина стала толще между лопатками, над ними и у самой шеи.
        for (y, least) in [(4.3, 0.06), (4.9, 0.07), (5.3, 0.05)] {
            let near: Vec<usize> = skin.iter().copied().filter(|&i| (model.rest[i].y - y).abs() < 0.16 && (0.12..0.75).contains(&model.rest[i].x) && model.rest[i].z < 0.0).collect();
            let grown = near.iter().map(|&i| usual[i].z - strong[i].z).sum::<f32>() / near.len() as f32;
            assert!(grown > least, "на высоте {y} спина выросла только на {:.1} мм", grown * 100.0);
        }
    }

    #[test]
    fn fingers_never_turn_into_blades() {
        let model = Model::load();
        let skin = model.part("skin");
        // Рёбра сетки на кистях. Предплечье сюда не входит: у полных оно и правда вдвое толще.
        let hand = |i: usize| model.bone[i].iter().zip(model.weight[i]).filter(|(b, _)| { let name = &model.bones[**b as usize].name; name.starts_with("hand") || pose::is_finger(name) }).map(|(_, w)| w as u32).sum::<u32>() > 128;
        let edges: Vec<(usize, usize)> = model.triangles[skin.start as usize..skin.end as usize].chunks_exact(3)
            .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
            .map(|(a, b)| (a as usize, b as usize))
            .filter(|(a, b)| a < b && hand(*a) && hand(*b))
            .collect();
        let mut random = Random::new(5);
        for i in 0..60 {
            let mut p = random.person();
            (p.age, p.weight) = (1.0 + (i * 13 % 99) as f32, (i * 29 % 101) as f32);
            let s = Shape::new(&model, &p);
            // Между пальцами есть рёбра по 2 мм: у иссохшей руки они втрое длиннее, но это всё ещё 6 мм, а не лезвие.
            let mut change: Vec<f32> = edges.iter().map(|(a, b)| s.points[*a].distance(s.points[*b]) / model.rest[*a].distance(model.rest[*b]).max(0.035)).collect();
            change.sort_by(f32::total_cmp);
            let usual = change[change.len() / 2];
            let longest = change[change.len() - 1] / usual;
            assert!(longest < 2.6, "{} лет, вес {}: ребро на кисти вытянуто в {longest:.1} раза сильнее остальных", p.age, p.weight);
        }
    }

    /// Обхват туловища натянутой лентой на этой высоте над тазом, в сантиметрах. Руки не в счёт.
    fn tape(model: &Model, shape: &Shape, above: f32) -> f32 {
        let height = shape.points[model.joints + 2 * model.bone_index("pelvis")].y + above * CM;
        let arm = |i: u16| model.fat_places[i as usize][4] > 40 && model.rest[i as usize].x.abs() > 1.6 && model.rest[i as usize].y > -1.0;
        let skin = model.part("skin");
        let mut at: Vec<(f32, f32)> = vec![];
        for t in model.triangles[skin.start as usize..skin.end as usize].chunks_exact(3).filter(|t| !t.iter().any(|i| arm(*i))) {
            for k in 0..3 {
                let (a, b) = (shape.points[t[k] as usize], shape.points[t[(k + 1) % 3] as usize]);
                if (a.y - height) * (b.y - height) < 0.0 {
                    let cut = a.lerp(b, (height - a.y) / (b.y - a.y));
                    at.push((cut.x, cut.z));
                }
            }
        }
        at.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let half = |points: &mut dyn Iterator<Item = &(f32, f32)>| {
            let mut hull: Vec<(f32, f32)> = vec![];
            for p in points {
                while hull.len() > 1 && {
                    let (a, b) = (hull[hull.len() - 2], hull[hull.len() - 1]);
                    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0) <= 0.0
                } {
                    hull.pop();
                }
                hull.push(*p);
            }
            hull.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum::<f32>()
        };
        (half(&mut at.iter()) + half(&mut at.iter().rev())) / CM
    }

    /// Талия к бёдрам: талию меряем посередине между рёбрами и тазом, бёдра в самом широком месте.
    fn waist_to_hips(model: &Model, shape: &Shape) -> f32 {
        let hips = (-4..5).map(|k| tape(model, shape, 2.0 * k as f32)).fold(0.0, f32::max);
        tape(model, shape, 19.0) / hips
    }

    #[test]
    fn fat_goes_where_genes_send_it_and_its_amount_stays() {
        let model = Model::load();
        let skin = model.part("skin");
        let volume = |s: &Shape| -> f32 {
            model.triangles[skin.start as usize..skin.end as usize].chunks_exact(3)
                .map(|t| s.points[t[0] as usize].dot(s.points[t[1] as usize].cross(s.points[t[2] as usize])) / 6.0).sum()
        };
        for sex in [Sex::Female, Sex::Male] {
            let body = |weight: f32, name: &str| {
                let mut p = Person { sex, weight, age: 30.0, ..Default::default() };
                genofond_core::genes::builtin().iter().find(|g| g.name == name).unwrap().apply(&mut p);
                let s = Shape::new(&model, &p);
                (waist_to_hips(&model, &s), volume(&s))
            };
            let (belly, pear, even) = (body(80.0, "Пивной живот"), body(80.0, "Груша"), body(80.0, "Равномерно"));
            // Границы взяты по настоящим обмерам: такие люди есть, а дальше уже карикатура.
            assert!((0.85..1.16).contains(&belly.0) && (0.66..0.84).contains(&pear.0), "{sex:?}: живот {:.2}, груша {:.2}", belly.0, pear.0);
            assert!(body(10.0, "Пивной живот").0 - body(10.0, "Груша").0 < 0.07, "у худых типы почти одинаковы");
            for (name, other) in [("живот", belly), ("груша", pear)] {
                assert!((other.1 / even.1 - 1.0).abs() < 0.07, "{sex:?} {name}: объём изменился в {:.2} раза", other.1 / even.1);
            }
        }
    }

    /// Грудь у женщин около середины плеча, у полных и пожилых ниже, но не у пояса, и выступает вперёд, а не
    /// в стороны. Раньше от одного веса она съезжала на две трети плеча, и верх тела был плоским.
    #[test]
    fn a_heavy_chest_does_not_slide_to_the_belt() {
        let model = Model::load();
        for (age, weight, lowest) in [(25.0, 50.0, 0.50), (25.0, 100.0, 0.57), (50.0, 100.0, 0.63), (75.0, 50.0, 0.64), (75.0, 90.0, 0.78)] {
            let shape = Shape::new(&model, &Person { sex: Sex::Female, age, weight, ..Default::default() });
            let joint = |name: &str| shape.points[model.joints + 2 * model.bone_index(name)];
            let (shoulder, elbow) = (joint("upperarm_l"), joint("lowerarm_l"));
            let near = |part: &str, x: std::ops::Range<f32>, y: std::ops::Range<f32>| -> Vec<Vec3> {
                let range = model.part(part);
                model.triangles[range.start as usize..range.end as usize].iter().map(|i| *i as usize)
                    .filter(|&i| x.contains(&model.rest[i].x) && y.contains(&model.rest[i].y) && model.rest[i].z > 0.6 && model.fat_places[i][4] < 40).map(|i| shape.points[i]).collect()
            };
            let tip = near("skin", 0.25..1.3, 3.3..4.9).into_iter().max_by(|a, b| (a.z + 0.45 * a.x).total_cmp(&(b.z + 0.45 * b.x))).unwrap();
            let sternum = near("skin", -0.12..0.12, 3.0..5.4).into_iter().filter(|p| (p.y - tip.y).abs() < 0.25).map(|p| p.z).fold(f32::MIN, f32::max);
            let down = (shoulder.y - tip.y) / shoulder.distance(elbow);
            assert!(down > 0.34 && down < lowest, "{age} лет, вес {weight}: грудь на {:.0}% плеча", down * 100.0);
            assert!(tip.z - sternum > if weight > 80.0 { 0.30 } else { 0.15 }, "{age} лет, вес {weight}: выступает на {:.1} см", (tip.z - sternum) * 10.0);

            // Туника падает от груди вниз: под грудью она далеко от кожи. У полных грудь лежит на животе, и впадины нет.
            let under = tip.y - 0.042 * shape.height_cm * CM;
            let front = |part: &str| near(part, tip.x - 0.35..tip.x + 0.35, 2.3..4.6).into_iter().filter(|p| (p.y - under).abs() < 0.22).map(|p| p.z).fold(f32::MIN, f32::max);
            if front("shirt") == f32::MIN {
                continue;                               // тут уже ремень: на талии он близко под грудью
            }
            // Кожа под туникой поджата под ткань: сравниваем с ней, а не с раздетым телом.
            let skin = model.part("skin");
            let under_cloth = model.triangles[skin.start as usize..skin.end as usize].iter().map(|i| *i as usize)
                .filter(|&i| (0.25..1.6).contains(&model.rest[i].x) && (2.3..4.6).contains(&model.rest[i].y) && model.rest[i].z > 0.6).map(|i| shape.points[i] + shape.closing[i])
                .filter(|p| (p.x - tip.x).abs() < 0.35 && (p.y - under).abs() < 0.22).map(|p| p.z).fold(f32::MIN, f32::max);
            let gap = front("shirt") - under_cloth;
            assert!(gap > 0.02 || weight > 80.0 && (gap > -0.08 || age > 70.0), "{age} лет, вес {weight}: ткань под грудью ближе кожи на {:.1} см", -gap * 10.0);
        }
    }

    /// До восемнадцати лет и у мужчин с самыми мягкими чертами грудная клетка ровная: выступа груди на ней нет.
    #[test]
    fn only_grown_women_have_a_bust() {
        let model = Model::load();
        // Насколько вершина груди выступает над стенкой, проведённой от места под ней до места над ней, в сантиметрах.
        let rise = |sex: Sex, age: f32, look: f32, breast: f32| {
            let mut p = Person { sex, age, weight: 48.0, ..Default::default() };
            p.set(Slider::SexLook, look);
            p.set(Slider::Breast, breast);
            let shape = Shape::new(&model, &p);
            let skin = model.part("skin");
            let ids: std::collections::BTreeSet<usize> = model.triangles[skin.start as usize..skin.end as usize].iter().map(|i| *i as usize).collect();
            let front = |y: f32| { let near: Vec<f32> = ids.iter().filter(|&&i| { let r = model.rest[i]; r.z > 0.6 && (0.75..1.25).contains(&r.x) && (r.y - y).abs() < 0.16 }).map(|&i| shape.points[i].z).collect(); near.iter().sum::<f32>() / near.len() as f32 };
            (front(3.80) - (0.55 * front(3.12) + 0.45 * front(4.62))) * 10.0 * 170.0 / shape.height_cm
        };
        let boy = rise(Sex::Male, 16.0, 50.0, 50.0);
        for age in [12.0, 14.0, 16.0, 17.9] {
            for breast in [50.0, 100.0] {
                let girl = rise(Sex::Female, age, 50.0, breast);
                assert!(girl < boy + 0.6, "{age} лет, ползунок {breast}: выступ {girl:.1} см, у мальчика {boy:.1}");
            }
        }
        // И остальные ползунки фигуры до 18 лет ничего не меняют.
        for sex in [Sex::Female, Sex::Male] {
            let of = |v: f32| { let mut p = Person { sex, age: 17.0, ..Default::default() }; FIGURE.iter().chain(&[Slider::SexLook, Slider::Breast]).for_each(|s| p.set(*s, v)); Shape::new(&model, &p).points };
            let far = of(0.0).iter().zip(&of(100.0)).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
            assert!(far < 0.02, "{sex:?} 17 лет: ползунки фигуры двигают тело на {:.1} см", far * 10.0);
        }
        assert!(rise(Sex::Male, 25.0, 0.0, 100.0) < rise(Sex::Male, 25.0, 50.0, 50.0) + 0.6, "у мужчины с мягкими чертами выросла грудь");
        assert!(rise(Sex::Female, 25.0, 50.0, 50.0) > boy + 1.2, "у взрослой женщины грудь видна");
    }

    /// Замечания владельца 29.12: плечи не у ушей, запястья не толстые, от талии к бёдрам и от таза к ляжкам линия без уступов.
    #[test]
    fn random_people_have_human_outlines() {
        let model = Model::load();
        let mut random = genofond_core::random::Random::new(29);
        for n in 0..60 {
            let p = random.person();
            if !(18.0..60.0).contains(&p.age) { continue; }
            let shape = Shape::new(&model, &p);
            let (bones, cm) = (pose::bones(&model, &shape, Motion::default()), shape.height_cm * CM);
            let at = |name: &str, end: usize| { let b = model.bone_index(name); bones[b].transform_point3(shape.points[model.joints + 2 * b + end]) };
            let (shoulder, chin) = (at("upperarm_l", 0), at("head", 0));
            assert!((chin.y - shoulder.y) / cm > 0.030, "{n}: плечи у ушей, всего {:.1} см ниже основания черепа", (chin.y - shoulder.y) * 10.0);
            // Наружная линия спереди от талии до середины бедра: где рёбра сетки пересекают эту высоту.
            let skin = model.part("skin");
            let ours = |i: u16| { let r = model.rest[i as usize]; r.y < 2.9 && r.y > -3.6 && r.x > -0.3 && r.x < if r.y > 0.4 { 1.95 } else { 2.7 } };
            let body: Vec<[Vec3; 3]> = model.triangles[skin.start as usize..skin.end as usize].chunks_exact(3).filter(|t| t.iter().all(|i| ours(*i)))
                .map(|t| [t[0], t[1], t[2]].map(|i| shape.stand(&model, &bones, i as usize))).collect();
            let wide = |y: f32| body.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).filter(|(a, b)| (a.y - y) * (b.y - y) < 0.0)
                .map(|(a, b)| a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y)).fold(0.0, f32::max);
            let line: Vec<f32> = (0..14).map(|k| wide((0.40 + 0.014 * k as f32) * cm)).collect();
            for w in line.windows(3) {
                let bend = (w[0] - 2.0 * w[1] + w[2]).abs() / cm;
                assert!(bend < 0.0085, "{n}: {:?} {:.0} лет, вес {:.0}: ступенька на линии бёдер {:.1} см, {line:.2?}", p.sex, p.age, p.weight, bend * shape.height_cm);
            }
        }
    }

    /// Расчёт для KNOWLEDGE.md: `cargo test --release -p genofond-engine -- --ignored --nocapture`.
    #[test]
    #[ignore = "это замер, а не проверка"]
    fn spread_of_waists() {
        let model = Model::load();
        for sex in [Sex::Female, Sex::Male] {
            for weight in [10.0, 50.0, 90.0] {
                let all: Vec<f32> = (0..160).map(|seed| {
                    let mut p = genofond_core::random::Random::new(seed).person();
                    (p.sex, p.weight, p.age) = (sex, weight, p.age.max(20.0));
                    waist_to_hips(&model, &Shape::new(&model, &p))
                }).collect();
                let mean = all.iter().sum::<f32>() / all.len() as f32;
                let spread = (all.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / all.len() as f32).sqrt();
                println!("{sex:?}, вес {weight}: талия к бёдрам {mean:.2} ±{spread:.2}");
            }
            for name in ["Пивной живот", "Груша"] {
                let mut p = Person { sex, weight: 80.0, age: 30.0, ..Default::default() };
                genofond_core::genes::builtin().iter().find(|g| g.name == name).unwrap().apply(&mut p);
                let s = Shape::new(&model, &p);
                println!("{sex:?}, {name}, {:.0} кг: {:.2}, живот {:.0} см, ремень {:.0} см", s.weight_kg, waist_to_hips(&model, &s), tape(&model, &s, 19.0), s.girth_cm);
            }
        }
    }

    #[test]
    fn weight_in_kilograms_round_trips() {
        let model = Model::load();
        for kg in [55.0, 74.0, 100.0] {
            let mut p = Person { sex: Sex::Male, ..Default::default() };
            assert!((set_weight_kg(&model, &mut p, kg) - kg).abs() < 0.2, "{kg}");
        }
    }

    #[test]
    fn blinking_leaves_the_mouth_alone() {
        let model = Model::load();
        for seed in 0..12 {
            let shape = Shape::new(&model, &Random::new(seed).person());
            let lids = shape.closing.iter().zip(&shape.normals).zip(&shape.closed_normals).enumerate();
            let (mut moved, mut lit) = (0, 0);
            for (i, ((closing, open), shut)) in lids {
                let (near_mouth, still) = (model.rest[i].y < 6.95 && model.rest[i].y > 6.3, closing.length() < 1e-6);
                moved += !still as usize;
                if near_mouth && still { assert_eq!(open, shut, "точка {i} у рта меняет свет при моргании"); lit += 1; }
            }
            assert!(moved > 100 && lit > 100, "веки {moved}, рот {lit}");
        }
    }

    #[test]
    fn every_shape_slider_moves_points() {
        use genofond_core::Slider::*;
        // Губы лепит `lips`, остальные ползунки рисует шейдер или причёска: готовых сдвигов точек у них нет.
        let painted = [LipFullness, LipShape, LipsOut, MouthTall, MouthCorners, UpperLip, LowerLip, UpperLipMiddle, BowWidth, LipEnds, LipLine, LipSplit, FatGain, MuscleGain, ObesityRisk, Lashes, LashSet, BrowThickness, BrowCurve, BrowSpacing, BrowLength, EyeDark, EyeGreen, LipColor, SkinTone, SkinWarmth,
            Blush, Freckles, Moles, MolePlace, FreckleKind, MoleKind, Vitiligo, VitiligoKind, VitiligoPlace, HairDark, HairRed, HairCurl, HairVolume, BeardDensity, Graying, Balding, BaldingKind, BodyHair, BodyHairKind, Stoop, Height, SexLook, AsymSag, AgeWrinkle,
            // Осанка и мышцы по местам: их складывают поза и `place_muscle`.
            BackCurve, Albinism, AlbinismKind, Squint, SquintKind, SquintEye, TrainNeck, TrainShoulders, TrainChest, TrainBack, TrainArms, TrainCore, TrainSeat, TrainLegs];
        let model = Model::load();
        for s in Slider::ALL {
            let [low, high] = &model.sliders[s as usize];
            assert_eq!(high.is_empty(), painted.contains(&s), "{}", s.info().id);
            assert!(low.is_empty() || !high.is_empty());
            assert!(!AGING.contains(&s) || low.is_empty(), "у старения одна сторона");
        }
    }
}
