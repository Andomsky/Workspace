//! Внешний вид без формы: цвета из пигментов, брови, веснушки, морщины.

use crate::camera::Camera;
use crate::hair::Cut;
use crate::marks::CENTRES;
use crate::pose;
use crate::shape::{Shape, three};
use bytemuck::{Pod, Zeroable};
use genofond_core::person::ADULT;
use genofond_core::{Aging, Part, Pelt, Person, Sex, Slider, albinism, growth, marks, squint};
use glam::{Mat4, Vec3};

/// То же, что struct Scene в shader.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Scene {
    view_proj: Mat4,
    sun_proj: Mat4,
    sun: [f32; 4],
    eye: [f32; 4],
    skin: [f32; 4],
    lips: [f32; 4],
    hair: [f32; 4],
    iris: [f32; 4],
    shirt: [f32; 4],
    trousers: [f32; 4],
    boots: [f32; 4],
    trim: [f32; 4],
    brow: [f32; 4],
    brow_more: [f32; 4],
    marks: [f32; 4],
    age: [f32; 4],
    gaze: [f32; 4],
    sky_top: [f32; 4],
    sky_bottom: [f32; 4],
    flesh: [f32; 4],
    pelt: [[f32; 4]; 2],
    squint: [f32; 4],
    freckles: [[f32; 4]; 2],
    patch_reach: [f32; 4],
    patch_centres: [[f32; 4]; CENTRES],
    patch_cloud: [f32; 4],
    moles: [[f32; 4]; MOLES],
}

/// Сколько родинок помещается на человеке: родовые и обычные вместе.
const MOLES: usize = 64;

/// Что надето. В белье бывают только взрослые, см. `Outfit::allowed`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Outfit {
    #[default]
    Dressed,
    Linen,
    /// Вместо белья у тех, кому нет 18: свободный комбинезон без рукавов, до колен.
    Suit,
}

impl Outfit {
    /// Белья на персонажах младше 18 лет не бывает, что бы ни попросили: только комбинезон.
    pub fn allowed(self, p: &Person) -> Outfit {
        match self {
            Outfit::Dressed => Outfit::Dressed,
            _ if p.age < ADULT => Outfit::Suit,
            _ => Outfit::Linen,
        }
    }
}

/// Фон сцены, обычные sRGB-цвета.
#[derive(Clone, Copy, PartialEq)]
pub struct Backdrop {
    pub top: [u8; 3],
    pub bottom: [u8; 3],
}

impl Default for Backdrop {
    fn default() -> Self {
        Backdrop { top: [92, 112, 122], bottom: [52, 62, 72] }
    }
}

fn linear(c: [u8; 3]) -> Vec3 {
    Vec3::from(c.map(|v| (v as f32 / 255.0).powf(2.2)))
}

fn with(c: Vec3, w: f32) -> [f32; 4] {
    c.extend(w).to_array()
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn along(points: &[(f32, [u8; 3])], x: f32) -> Vec3 {
    let next = points.iter().position(|p| p.0 >= x).unwrap_or(points.len() - 1).max(1);
    let (a, b) = (points[next - 1], points[next]);
    linear(a.1).lerp(linear(b.1), ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0))
}

pub fn skin_color(p: &Person) -> Vec3 {
    let tone = along(&[(0.0, [58, 36, 27]), (17.0, [88, 56, 40]), (35.0, [128, 84, 59]), (50.0, [166, 114, 82]),
                       (65.0, [203, 151, 116]), (80.0, [226, 179, 146]), (100.0, [240, 206, 183])], p.get(Slider::SkinTone));
    let warm = p.signed(Slider::SkinWarmth);
    let own = tone * Vec3::ONE.lerp(if warm > 0.0 { Vec3::new(1.0, 1.02, 0.76) } else { Vec3::new(1.05, 0.93, 1.02) }, warm.abs());
    without_melanin(p, own, [[243, 208, 194], [234, 194, 160], [172, 104, 72]])
}

/// Цвет альбиноса. По виду: белый, золотистый, рыжий.
fn without_melanin(p: &Person, own: Vec3, usual: [[u8; 3]; 3]) -> Vec3 {
    own.lerp(linear(usual[albinism::kind(p)]), albinism::amount(p))
}

/// Сколько седины: 0..1.
pub fn gray(p: &Person) -> f32 {
    let start = 62.0 - 0.34 * p.get(Slider::Graying);
    smooth(start, start + 32.0, p.age)
}

/// Седой волос. То же число в шейдере (`GRAY`).
const GRAY: Vec3 = Vec3::new(0.60, 0.59, 0.58);

/// Цвет волос по двум пигментам. Тёмный (эумеланин) ведёт от платины к чёрному,
/// рыжий (феомеланин) от холодных оттенков к медным. Это средний цвет: причёску шейдер красит
/// по волоскам, один уже седой, другой ещё нет.
pub fn hair_color(p: &Person) -> Vec3 {
    let (dark, gray) = (p.get(Slider::HairDark), gray(p));
    let cold = along(&[(0.0, [229, 205, 172]), (25.0, [188, 149, 109]), (50.0, [118, 84, 58]), (75.0, [61, 42, 32]), (100.0, [23, 19, 19])], dark);
    let red = along(&[(0.0, [226, 142, 78]), (25.0, [196, 92, 38]), (50.0, [134, 54, 26]), (75.0, [74, 31, 20]), (100.0, [27, 18, 17])], dark);
    // Рыжий пигмент уходит первым: рыжие седеют через песочный, а не через розовый.
    let color = cold.lerp(red, smooth(0.05, 0.95, p.get(Slider::HairRed) / 100.0) * (1.0 - 0.8 * gray));
    let color = without_melanin(p, color, [[236, 228, 212], [222, 190, 128], [170, 82, 36]]);
    color.lerp(GRAY, gray * GRAYED)
}

/// Какая доля волос седеет при полной седине. То же число в шейдере.
const GRAYED: f32 = 0.95;

/// Где пробор: на сколько сдвинут от середины. 9 значит, что пробора нет. То же в инструменты/модель/hair.py.
fn parting(style: &str) -> f32 {
    match style {
        "side" => 0.30,
        "bob" => 0.16,
        "shoulder" => 0.05,
        "wavy" => -0.18,
        "longcurls" => 0.10,
        "longwavy" => 0.22,
        "longside" => 0.34,
        "long" | "twobraids" | "rolled" | "halfbraid" | "templebraids" | "looped" | "ramshorns" | "crownbraid" | "doublebun" | "maidenbraid" => 0.0,
        _ => 9.0,
    }
}

/// Насколько закрашена кожа под бородой или усами: до 1 бледная щетина, больше 1 гуща волос.
fn under(cut: Option<(&str, &Cut)>, p: &Person) -> f32 {
    let strength = (0.35 + 0.65 * p.get(Slider::BeardDensity) / 100.0) * growth::beard_strength(p.age);
    cut.map_or(0.0, |(_, c)| if c.shade < 1.0 { c.shade * strength } else { 1.0 + strength })
}

pub fn iris_color(p: &Person) -> Vec3 {
    let light = linear([86, 122, 146]).lerp(linear([92, 118, 78]), p.get(Slider::EyeGreen) / 100.0);
    let points = [(0.0, light), (0.30, light * Vec3::new(1.05, 0.95, 0.85)), (0.52, linear([146, 110, 62])), (0.76, linear([104, 62, 34])), (1.0, linear([58, 34, 22]))];
    let x = p.get(Slider::EyeDark) / 100.0;
    let next = points.iter().position(|q| q.0 >= x).unwrap_or(4).max(1);
    let (a, b) = (points[next - 1], points[next]);
    // Без меланина радужка бледная, серо-голубая с сиреневым: сквозь неё просвечивают сосуды.
    without_melanin(p, a.1.lerp(b.1, (x - a.0) / (b.0 - a.0)), [[158, 164, 190], [136, 146, 146], [128, 92, 56]])
}

/// Движение глаз: взгляд и веки.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Eyes {
    /// Куда смотрит: вправо-влево и вверх-вниз, в радианах относительно головы.
    pub gaze: [f32; 2],
    /// 0 открыты, 1 закрыты.
    pub closed: f32,
}

/// Откуда светит солнце, если смотреть на человека спереди. Оно ходит вместе с камерой, иначе спина всегда была бы в тени,
/// и её мышц никто бы не увидел.
const SUN: Vec3 = Vec3::new(0.46, 0.62, 0.64);

#[allow(clippy::too_many_arguments)]
pub fn scene(p: &Person, shape: &Shape, camera: &Camera, aspect: f32, eyes: Eyes, time: f32, backdrop: Backdrop, outfit: Outfit, lash_kind: usize, growing: [Option<(&str, &Cut)>; 3]) -> Scene {
    let aging = Aging::of(p);
    let pelt = Pelt::of(p);
    let skin = skin_color(p);
    let hair = hair_color(p);
    let child = 1.0 - smooth(4.0, 17.0, p.age);
    let male = if p.sex == Sex::Male { 1.0 } else { 0.0 };
    let part = |s: Slider| p.get(s) / 100.0;
    // Брови рисуем, а не лепим, но общий предел крайностей лица действует и на них.
    let brow = |s: Slider| p.signed(s) * shape.kept[s as usize];
    let set = |s: Slider| 50.0 + 50.0 * brow(s);

    // Солнце светит на весь рост, но чем ближе камера, тем плотнее карта теней.
    let radius = (camera.distance * 0.32).clamp(1.6, shape.height_cm * 0.062);
    let centre = camera.target;
    let from = glam::Quat::from_rotation_y(camera.yaw) * SUN.normalize();
    let sun = Mat4::orthographic_rh(-radius, radius, -radius, radius, 0.1, 60.0)
        * Mat4::look_at_rh(centre + from * 30.0, centre, Vec3::Y);

    let lips = skin * Vec3::new(0.76, 0.33, 0.33) + Vec3::new(0.030, 0.0, 0.004);
    // Форма бровей у мужчин и женщин одна: её задают гены. Мужские чуть гуще и лежат на два миллиметра ниже, вместе с краем глазницы (320 человек).
    // У монголоидов бровь выше над глазом.
    // Подправленные тоньше на пятую часть, убирают их снизу, поэтому дуга кажется чуть выше.
    let trimmed = growth::trimmed_brows(p) as u8 as f32;
    let natural = (0.013 + 0.042 * set(Slider::BrowThickness) / 100.0) * (0.98 + 0.12 * male) * (1.0 - 0.30 * child);
    let brows = natural * (1.0 - 0.22 * trimmed);
    // При 0 брови прямые, при 100 крутая дуга. Обычная поднимается от носа к вершине на 6 мм, у монголоидов на 8, и хвост у них не опускается:
    // так у средних лиц турок и японцев (расчёты/лицо/лоб.py).
    let [_, asian, _] = p.base(Part::Brows);
    let rise = three(set(Slider::BrowCurve), [0.010, 0.057 - 0.007 * asian, 0.090]) + 0.004 * trimmed;
    let gaze = Vec3::new(eyes.gaze[0].sin(), eyes.gaze[1].sin(), 1.0).normalize();
    let [shirt, trousers, boots] = p.clothes.map(linear);
    Scene {
        view_proj: camera.matrix(aspect),
        sun_proj: sun,
        sun: with(from, camera.yaw),
        eye: with(camera.eye(), time),
        skin: with(skin, (0.15 + 0.95 * part(Slider::Blush)) * (1.0 + 0.25 * child)),
        lips: with(lips, (0.46 + 0.54 * part(Slider::LipColor)) * (1.0 - 0.15 * male)),
        hair: with(hair, eyes.closed),
        iris: with(iris_color(p), shape.head_scale),
        shirt: with(shirt, (outfit == Outfit::Dressed) as u8 as f32),
        trousers: with(trousers, (outfit == Outfit::Linen) as u8 as f32),
        boots: with(boots, ((shape.belly - 0.4) / 1.0).clamp(0.0, 1.0)),
        trim: with(shirt.lerp(Vec3::new(0.62, 0.50, 0.30), 0.72), (outfit == Outfit::Linen && p.sex == Sex::Female) as u8 as f32),
        // Минус у толщины: брови подправлены.
        brow: [if trimmed > 0.0 { -brows } else { brows }, rise, 0.07 * brow(Slider::BrowAngle) + 0.018 + 0.039 * asian, 0.578 + 0.07 * brow(Slider::BrowLength)],
        brow_more: [
            three(set(Slider::BrowSpacing), [0.012, 0.096, 0.165]) + 0.008 * trimmed,
            (0.80 + 0.20 * part(Slider::HairVolume)) * growth::scalp(p.age),
            parting(growing[0].map_or("", |g| g.0)),
            growing[0].map_or(0.0, |g| g.1.shade).max(0.85 * growth::stubble(p.unshaven)) * growth::scalp(p.age),
        ],
        marks: [marks::freckles(p), under(growing[1], p), part(Slider::MolePlace), under(growing[2], p)],
        age: [aging.coarse, aging.fine, shape.moles.len().min(MOLES) as f32, aging.spots],
        gaze: with(gaze, lash_kind as f32),
        // Радужка почти взрослой величины уже в год, а сам глаз ещё мал: поэтому взгляд у детей такой большой.
        sky_top: with(linear(backdrop.top), 1.0 + 0.15 * (1.0 - smooth(0.0, 13.0, p.age))),
        // У малышей брови светлые и редкие.
        sky_bottom: with(linear(backdrop.bottom), smooth(0.0, 7.0, p.age) * 0.72 + 0.28),
        // Костлявость старых рук, соски (только у взрослых мужчин), комбинезон.
        flesh: [aging.shrink, (outfit == Outfit::Linen && p.sex == Sex::Male && p.age >= ADULT) as u8 as f32, (outfit == Outfit::Suit) as u8 as f32, (pelt != Pelt::default()) as u8 as f32],
        pelt: [[pelt.chest, pelt.trail, pelt.belly, pelt.back], [pelt.arms, pelt.legs, ((pose::stoop(p) - 0.1) / 0.8).clamp(0.0, 1.0), if albinism::kind(p) < 2 { albinism::amount(p) } else { 0.0 }]],
        // Косоглазие: куда ещё повёрнуты правый и левый глаз.
        squint: { let [right, left] = squint::angles(p); [right[0].sin(), right[1].sin(), left[0].sin(), left[1].sin()] },
        freckles: { let [nose, cheeks, forehead, chin, body] = marks::freckle_places(p); [[nose, cheeks, forehead, chin], [body, gray(p), 0.80 * (0.35 + 0.65 * part(Slider::BeardDensity)) * growth::face_stubble(p), (0.042 * asian - 0.022 * male) * (1.0 - child) + 0.6 * (natural - brows)]] },
        patch_reach: shape.patches.reach.to_array(),
        patch_centres: shape.patches.centres.map(|c| c.to_array()),
        patch_cloud: shape.patches.cloud.to_array(),
        moles: std::array::from_fn(|i| shape.moles.get(i).map_or([0.0, -99.0, 0.0, 0.0], |m| m.to_array())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Правило проекта: младше 18 лет белья нет, как бы о нём ни попросили.
    #[test]
    fn nobody_under_eighteen_is_shown_in_linen() {
        for tenth in 0..1000 {
            let p = Person { age: tenth as f32 / 10.0, ..Default::default() };
            for asked in [Outfit::Dressed, Outfit::Linen, Outfit::Suit] {
                let got = asked.allowed(&p);
                assert!(p.age >= 18.0 || got != Outfit::Linen, "{} лет в белье", p.age);
                assert!(p.age < 18.0 || got != Outfit::Suit, "{} лет в детском комбинезоне", p.age);
            }
        }
    }
}
