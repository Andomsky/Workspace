//! Чтение данные/человек.bin. Формат описан в инструменты/модель/build.py.

use genofond_core::{Slider, lashes};
use glam::Vec3;
use serde::Deserialize;
use std::collections::HashMap;
use crate::blend::Blend;
use crate::drape::Taut;
use crate::hair::{Cut, Hair, HairPoint, Rooted, Salon};
use crate::legs::Legs;
use crate::lips::Lips;
use crate::marks::Marks;
use crate::pose::Flanks;
use crate::relief::Relief;
use crate::roots::Roots;
use crate::ruler::Ruler;
use crate::seam::Seams;
use crate::tissue::Skin;
use crate::waist::{Layer, Torso};
use std::ops::Range;

/// Данные вшиты в программу, отдельный файл рядом не нужен.
const DATA: &[u8] = include_bytes!("../../данные/человек.bin");

#[derive(Deserialize)]
struct Head {
    arrays: HashMap<String, (String, Vec<usize>, usize)>,
    bones: Vec<(String, i32)>,
    joints: usize,
    step: f32,
    parts: Vec<(String, usize, usize)>,
    shapes: Vec<String>,
    sliders: Vec<(String, usize, usize)>,
    figure: HashMap<String, Vec<f32>>,
    /// Доля жира в каждом месте у обычных полных: по полу.
    fat: HashMap<String, [f32; 7]>,
    /// То же с мышцами у обычных сильных.
    muscle: HashMap<String, [f32; 8]>,
    body: Vec<(f32, Vec<f32>)>,
    /// Причёска, борода или усы: первая прядь и сколько их, потом то же для точек и углов облака;
    /// сколько прядей обязательны; карта корней и закраска кожи.
    hair: Vec<(String, String, usize, usize, usize, usize, usize, usize, usize, usize, f32)>,
    hair_bones: [u8; 2],
    wrinkle_map: [f32; 3],
    anatomy_map: [f32; 3],
    /// Кромки век и губ: левый глаз, правый, рот; у каждого верхняя и нижняя.
    seams: Vec<[Vec<(usize, f32)>; 2]>,
    /// Губы: столбцы точек от линии рта наружу.
    lips: Vec<[usize; 11]>,
}

/// Карта рельефа в два слоя. На голове это глубина морщин: крупные борозды и сетка трещин. На туловище то, что под
/// кожей: кости и мышцы.
pub struct Sheets {
    pub size: (u32, u32),
    /// Два слоя через один байт.
    pub pixels: Vec<[u8; 2]>,
    /// Ширина развёртки и её границы по высоте нейтрального человека.
    pub span: [f32; 3],
}

/// Регулировка: какие точки и куда сдвигает.
pub type Morph = Vec<(u16, Vec3)>;

pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
}

pub struct Model {
    /// Точки нейтрального человека. После `joints` идут пары точек «начало, конец» каждой кости.
    pub rest: Vec<Vec3>,
    pub joints: usize,
    pub bones: Vec<Bone>,
    pub bone: Vec<[u8; 4]>,
    pub weight: Vec<[u8; 4]>,
    /// Насколько одежда отстоит от тела.
    pub offset: Vec<f32>,
    /// Расстояние до края одежды, для каймы.
    pub edge: Vec<f32>,
    /// Губы (1 линия рта, 0.5 край красной каймы), веки, уши и сколько света доходит до точки.
    pub masks: Vec<[u8; 4]>,
    /// Насколько кожа закрыта одеждой и бельём: 0 открыта, 255 далеко от края ткани.
    pub cover: Vec<[u8; 4]>,
    /// Сколько точка принадлежит каждому месту, где лежит жир, см. `genofond_core::fat`.
    pub fat_places: Vec<[u8; 7]>,
    /// То же для мышц (`genofond_core::training`) и какая доля их где лежит у обычного сильного человека.
    pub muscle_places: Vec<[u8; 8]>,
    pub muscle_volume: HashMap<String, [f32; 8]>,
    pub fat_volume: HashMap<String, [f32; 7]>,
    /// Туловище: живот, поясница и всё, что на них надето.
    pub torso: Torso,
    /// Штанины: сколько припуска оставить на худой ноге.
    pub legs: Legs,
    pub triangles: Vec<u16>,
    pub parts: Vec<(String, Range<u32>)>,
    /// Формы целиком: пол и возраст, тип внешности, полнота, мускулы.
    pub shapes: HashMap<String, Vec<Vec3>>,
    /// Смещения ползунка ниже и выше середины. Пусто, если форма от него не зависит.
    pub sliders: Vec<[Morph; 2]>,
    pub wrinkles: Sheets,
    /// Рельеф костей и мышц туловища и то, что нужно, чтобы понять, виден ли он: толщина жира у обычных мужчины и
    /// женщины (в пятидесятых сантиметра) и доля туловища в точке. См. `anatomy`.
    pub anatomy: Sheets,
    pub under: Vec<[u8; 3]>,
    pub figure: HashMap<String, Vec<f32>>,
    /// По полу и возрасту: собственный рост формы и объём тела в литрах.
    pub body: Vec<(f32, Vec<f32>)>,
    /// Причёски и бороды.
    pub salon: Salon,
    /// Ресницы устроены как волосы: держатся за край века.
    pub lashes: Hair,
    /// Нормали нейтрального человека: по ним видно, не провалились ли волосы в кожу.
    pub rest_normals: Vec<Vec3>,
    /// Кожа головы и ткани под ней.
    pub skin: Skin,
    /// Основа народа по частям лица и линейка для пределов анатомии.
    pub blend: Blend,
    pub ruler: Ruler,
    pub relief: Relief,
    /// Места на коже для родинок и витилиго.
    pub marks: Marks,
    /// Кромки век и губ.
    pub seams: Seams,
    /// Место под бровь: где на коже лежит каждая строка сетки.
    pub brows: crate::brow::Brows,
    /// Бока тела и одежды: мимо них проходят руки.
    pub flanks: Flanks,
    /// Кожа вокруг каждой кости: по ней меряем толщину рук и ног (`touch::sleeves`).
    pub sleeves: Vec<Vec<u16>>,
    /// Туника, бельё и детский комбинезон: ткань, которую натягиваем над складками.
    pub cloth: Vec<Taut>,
    /// Верх туники на груди и боках: там толстая ткань лежит одной ровной формой.
    pub bodice: Taut,
    /// Кожа и ткань у плечевых суставов: с опущенной рукой не сминаются.
    pub joint_skin: crate::joint_skin::JointSkin,
    /// Линия от челюсти к подбородку: без прогибов, какие бы ползунки ни сложились.
    pub contour: crate::contour::Contour,
    /// Кожа лица не ломается резче, чем у обычных людей.
    pub(crate) crease: crate::crease::Crease,
    /// Шея: где её мерить и что едет вместе с головой.
    pub(crate) neck: crate::neck::Neck,
    /// Подол сзади и с боков: он падает с ягодиц округло, без угла.
    pub skirt: Taut,
    pub lips: Lips,
    /// Кости, за которые держатся волосы: голова и верх спины.
    pub hair_bones: [u8; 2],
    /// Рисунки ресниц один за другим: непрозрачность точек. Сначала мужские, потом женские.
    pub lash_art: Vec<Vec<u8>>,
}

/// Рисунки ресниц, их можно править в любом редакторе. Правила в `инструменты/модель/ресницы.py`.
const LASHES: &[u8] = include_bytes!("../../данные/ресницы.png");
/// Один вид ресниц: 96 на 48 точек по 1/3 мм.
pub const LASH: (u32, u32) = (96, 48);

fn lash_art() -> Vec<Vec<u8>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(LASHES));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().expect("данные/ресницы.png не читается");
    let mut pixels = vec![0; reader.output_buffer_size().expect("картинка ресниц слишком большая")];
    let info = reader.next_frame(&mut pixels).expect("данные/ресницы.png не читается");
    let (wide, tall) = (LASH.0 as usize, LASH.1 as usize);
    assert!(info.width as usize == wide * lashes::KINDS && info.height as usize == tall * 2, "в картинке два ряда по {} видов, каждый 96 на 48 точек", lashes::KINDS);
    let (step, row) = (info.color_type.samples(), info.line_size);
    (0..2 * lashes::KINDS).map(|k| {
        let (left, top) = (k % lashes::KINDS * wide, k / lashes::KINDS * tall);
        (0..wide * tall).map(|i| pixels[(top + i / wide) * row + (left + i % wide) * step + step - 1]).collect()
    }).collect()
}

struct Reader {
    head: Head,
    data: Vec<u8>,
}

impl Reader {
    fn bytes(&self, name: &str) -> &[u8] {
        let (kind, shape, start) = &self.head.arrays[name];
        let size = shape.iter().product::<usize>() * kind[2..].parse::<usize>().expect("размер числа");
        &self.data[*start..start + size]
    }

    /// Двухбайтовые числа лежат двумя полосами: сначала младшие байты, потом старшие.
    fn u16s(&self, name: &str) -> Vec<u16> {
        let (low, high) = self.bytes(name).split_at(self.bytes(name).len() / 2);
        low.iter().zip(high).map(|(l, h)| u16::from_le_bytes([*l, *h])).collect()
    }

    fn i16s(&self, name: &str) -> Vec<i16> {
        self.u16s(name).into_iter().map(|v| v as i16).collect()
    }

    fn vectors(&self, name: &str) -> Vec<Vec3> {
        let f: Vec<f32> = self.bytes(name).chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
        f.chunks_exact(3).map(Vec3::from_slice).collect()
    }

    fn sheets(&self, name: &str, span: [f32; 3]) -> Sheets {
        let shape = &self.head.arrays[name].1;
        let (first, second) = self.bytes(name).split_at(shape[1] * shape[2]);
        Sheets { size: (shape[2] as u32, shape[1] as u32), pixels: first.iter().zip(second).map(|(a, b)| [*a, *b]).collect(), span }
    }

    fn quads(&self, name: &str) -> Vec<[u8; 4]> {
        self.bytes(name).chunks_exact(4).map(|b| b.try_into().unwrap()).collect()
    }
}

/// Место нейтрального человека: в файле сдвинуто, чтобы не было минусов.
fn places(raw: &[u16]) -> Vec<Vec3> {
    raw.chunks_exact(3).map(|p| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / 2000.0 - Vec3::new(4.0, 0.0, 4.0)).collect()
}

fn read_hair(r: &Reader, skin: Vec<u16>) -> (Salon, Hair) {
    let pairs = |name: &str| -> Vec<[u8; 2]> { r.bytes(name).chunks_exact(2).map(|c| [c[0], c[1]]).collect() };
    let mut row = 0;
    let strands = r.quads("strands").into_iter().map(|s| { row += s[0] as usize; (s, row - s[0] as usize) }).collect();
    let of = |kind: &str| r.head.hair.iter().filter(|c| c.0 == kind).map(|(_, name, first, strands, dot, dots, corner, corners, firm, map, shade)| {
        (name.clone(), Cut { strands: *first..first + strands, cloud: *dot..dot + dots, corners: *corner..corner + corners, firm: *firm, rooted: Rooted::of(name), map: *map, shade: *shade })
    }).collect();
    let salon = Salon {
        hair: of("hair"),
        beards: of("beard"),
        moustaches: of("moustache"),
        roots: Roots::new(&r.bytes("root_maps")),
        strands,
        rest: places(&r.u16s("strand_rest")),
        up: r.bytes("strand_up").chunks_exact(3).map(|c| Vec3::from([0, 1, 2].map(|k| c[k] as i8 as f32 / 127.0))).collect(),
        look: pairs("strand_look"),
        cloud: places(&r.u16s("cloud_rest")).into_iter().zip(pairs("cloud_look")).collect(),
        cloud_triangles: r.u16s("cloud_triangles"),
        skin,
    };
    let (rest, out, near, pull, uv) = (places(&r.u16s("lash_rest")), r.i16s("lash_out"), r.u16s("lash_near"), r.quads("lash_pull"), pairs("lash_uv"));
    let points = rest.into_iter().enumerate().map(|(i, rest)| HairPoint {
        rest,
        near: [0, 1, 2, 3].map(|k| near[i * 4 + k]),
        pull: pull[i].map(|v| v as f32 / 255.0),
        follow: 1.0,
        out: Vec3::from([0, 1, 2].map(|k| out[i * 3 + k] as f32 / 5000.0)),
        tangent: Vec3::ZERO,
        look: [uv[i][0], uv[i][1], 255, 255],
        uv: glam::Vec2::ZERO,
    }).collect();
    (salon, Hair { points, triangles: r.u16s("lash_triangles"), ends: vec![], firm: 0 })
}

impl Model {
    pub fn load() -> Model {
        Model::read(DATA)
    }

    /// Модель из файла, который собрал `инструменты/модель/build.py`.
    pub fn read(data: &[u8]) -> Model {
        let mut raw = Vec::new();
        brotli_decompressor::BrotliDecompress(&mut &data[..], &mut raw).expect("данные модели повреждены");
        assert_eq!(&raw[..4], b"GNFD", "это не файл модели");
        let size = u32::from_le_bytes(raw[8..12].try_into().unwrap()) as usize;
        let head: Head = serde_json::from_slice(&raw[12..12 + size]).expect("заголовок модели");
        let r = Reader { head, data: raw.split_off(12 + size) };
        let step = r.head.step;

        // Формы: разности между соседними точками, по каждой оси отдельно.
        let count = r.head.arrays["rest"].1[0];
        let dense = r.i16s("shapes");
        let mut shapes = HashMap::new();
        for (name, block) in r.head.shapes.iter().zip(dense.chunks_exact(count * 3)) {
            let mut points = vec![Vec3::ZERO; count];
            for axis in 0..3 {
                let mut sum = 0i32;
                for (p, d) in points.iter_mut().zip(&block[axis * count..]) {
                    sum += *d as i32;
                    p[axis] = sum as f32 * step;
                }
            }
            shapes.insert(name.clone(), points);
        }

        let (index, delta) = (r.u16s("slider_index"), r.i16s("slider_delta"));
        let (total, mut at) = (index.len(), 0);
        let mut sliders: Vec<[Morph; 2]> = (0..genofond_core::COUNT).map(|_| [vec![], vec![]]).collect();
        for (id, low, high) in &r.head.sliders {
            let slider = Slider::from_id(id).unwrap_or_else(|| panic!("в каталоге нет ползунка {id}"));
            for (side, n) in [low, high].into_iter().enumerate() {
                let mut point = 0u16;
                sliders[slider as usize][side] = (at..at + n)
                    .map(|i| {
                        point += index[i];
                        (point, Vec3::new(delta[i] as f32, delta[total + i] as f32, delta[2 * total + i] as f32) * step)
                    })
                    .collect();
                at += n;
            }
        }

        let (rest, triangles) = (r.vectors("rest"), r.u16s("triangles"));
        let (_, start, corners) = r.head.parts.iter().find(|p| p.0 == "skin").expect("в модели нет кожи");
        let skin = &triangles[*start..start + corners];
        let (bone, weight, masks) = (r.quads("bone"), r.quads("weight"), r.quads("masks"));
        let head_bone = r.head.bones.iter().position(|b| b.0 == "head").expect("в скелете нет головы");
        let fat_places: Vec<[u8; 7]> = r.bytes("fat_places").chunks_exact(7).map(|c| c.try_into().unwrap()).collect();
        let edge: Vec<f32> = r.u16s("edge").iter().map(|v| *v as f32 / 100.0).collect();
        let corners = |name: &str| { let (_, start, count) = r.head.parts.iter().find(|p| p.0 == name).unwrap_or_else(|| panic!("в модели нет части {name}")); &triangles[*start..start + count] };
        let layers = [(Layer::Skin, skin), (Layer::Tunic, corners("shirt")), (Layer::Skirt, corners("skirt")), (Layer::Shorts, corners("shorts")), (Layer::Linen, corners("top")), (Layer::Linen, corners("suit")), (Layer::Trousers, corners("trousers"))];
        // Волосы держатся за кожу и ворот, но не за уши: ухо у каждого своё, и причёска прыгала бы за ним.
        let mut firm: Vec<u16> = skin.iter().chain(corners("shirt")).copied().filter(|&i| rest[i as usize].y > 3.8 && masks[i as usize][2] < 76 && masks[i as usize][3] > 100).collect();
        firm.sort_unstable();
        firm.dedup();
        let (salon, lashes) = read_hair(&r, crate::hair::thinned(&rest, firm, 0.07));
        let ruler = Ruler::new(&rest, skin, &masks, &sliders, |name| r.head.joints + 2 * r.head.bones.iter().position(|b| b.0 == name).expect("в скелете есть такая кость"));
        let race = genofond_core::Race::of("human");
        let bones: Vec<Bone> = r.head.bones.iter().map(|(n, p)| Bone { name: n.clone(), parent: usize::try_from(*p).ok() }).collect();
        let mut model = Model {
            crease: Default::default(),
            relief: Relief::new(&rest, skin, &masks, &sliders, |s, side| ruler.reach(race, s, side)),
            marks: Marks::new(&rest, skin, &masks),
            brows: crate::brow::Brows::new(&rest, skin),
            sleeves: crate::touch::sleeves(&bones, &bone, &weight, corners("skin").to_vec()),
            flanks: Flanks::new(&rest, &bones, &bone, &weight, [&["shirt", "skirt", "trousers"][..], &["skin", "shorts", "top", "suit"]].map(|worn| worn.iter().flat_map(|part| corners(part)).copied().collect())),
            torso: Torso::new(&rest, |i| fat_places[i][4], &layers),
            legs: { let once = |corners: &[u16]| { let mut out: Vec<usize> = corners.iter().map(|i| *i as usize).collect(); out.sort_unstable(); out.dedup(); out }; Legs::new(&rest, &once(skin), &once(corners("trousers")), &once(corners("shorts"))) },
            blend: Blend::new(&rest, &bone, &weight, head_bone, &shapes),
            ruler,
            skin: Skin::new(&rest, skin),
            joint_skin: crate::joint_skin::JointSkin::new(&rest, &[skin, corners("shirt"), corners("top"), corners("suit")]),
            contour: {
                let mut ids: Vec<usize> = skin.iter().map(|i| *i as usize).filter(|&i| rest[i].y > 5.9 && masks[i][2] < 76).collect();
                ids.sort_unstable();
                ids.dedup();
                crate::contour::Contour::new(&rest, &ids)
            },
            skirt: Taut::new(corners("skirt"), 0, 0, |i| {
                let (p, ramp) = (rest[i], |a: f32, b: f32, x: f32| ((x - a) / (b - a)).clamp(0.0, 1.0));
                0.2 * ramp(1.55, 1.15, p.y) * ramp(-1.30, -0.70, p.y) * ramp(55.0, 85.0, p.x.abs().atan2(p.z - 0.30).to_degrees())
            }),
            // Низ живота не трогаем: ткань поднялась бы, и под ней показалась бы кожа.
            bodice: Taut::new(corners("shirt"), 0, 0, |i| {
                let (p, ramp) = (rest[i], |a: f32, b: f32, x: f32| ((x - a) / (b - a)).clamp(0.0, 1.0));
                let turn = p.x.abs().atan2(p.z - 0.30).to_degrees();
                0.2 * ramp(2.60, 3.05, p.y) * ramp(4.85, 4.40, p.y) * ramp(135.0, 105.0, turn) * ramp(0.55, 0.15, fat_places[i][4] as f32 / 255.0)
            }),
            cloth: [
                Taut::new(corners("shorts"), 14, 3, |i| edge[i]),
                // Лямка идёт по ямке между трапецией и плечом, а не натянута над ней: иначе она торчала погоном.
                Taut::new(corners("top"), 14, 3, |i| edge[i] * (1.0 - 0.94 * ((rest[i].y - 4.25) / 0.40).clamp(0.0, 1.0))),
                Taut::new(corners("suit"), 14, 0, |i| edge[i]),
                // Верх штанов: в паху ткань натянута над складкой, иначе полная нога выглядывала бы сквозь неё.
                Taut::new(corners("trousers"), 14, 3, |i| 0.2 * ((rest[i].y + 1.3) / 0.6).min((1.62 - rest[i].y) / 0.15).clamp(0.0, 1.0)),
                // Тунику уже натянул `Torso::span`, здесь только разглаживаем её сетку. Поднимать впадины нельзя: над
                // ремнём ткань раздувалась бы уступом. Рукава не трогаем.
                Taut::new(corners("shirt"), 0, 10, |i| edge[i].min(0.2 * ((rest[i].y - 1.98) / 0.35).clamp(0.0, 1.0) * (1.0 - fat_places[i][4] as f32 / 255.0))),
            ].into(),
            seams: Seams::new(&r.head.seams, &r.u16s("seam_points")),
            neck: crate::neck::Neck::new(&rest, skin),
            lips: Lips::new(&rest, &r.head.lips, skin),
            salon,
            lashes,
            lash_art: lash_art(),
            rest_normals: crate::shape::normals(&rest, &triangles),
            hair_bones: r.head.hair_bones,
            joints: r.head.joints,
            bones,
            rest,
            bone,
            weight,
            offset: r.u16s("offset").iter().map(|v| *v as f32 / 1000.0).collect(),
            edge,
            masks,
            fat_places,
            fat_volume: r.head.fat.clone(),
            muscle_places: r.bytes("muscle_places").chunks_exact(8).map(|c| c.try_into().unwrap()).collect(),
            muscle_volume: r.head.muscle.clone(),
            cover: r.bytes("cover").chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect(),
            triangles,
            parts: r.head.parts.iter().map(|(n, s, c)| (n.clone(), *s as u32..(s + c) as u32)).collect(),
            shapes,
            sliders,
            wrinkles: r.sheets("wrinkles", r.head.wrinkle_map),
            anatomy: r.sheets("anatomy", r.head.anatomy_map),
            under: r.bytes("under").chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
            figure: r.head.figure.clone(),
            body: r.head.body.clone(),
        };
        model.crease = crate::crease::Crease::new(&model);
        model
    }

    /// Ближайшая точка кожи на нейтральном теле: место родинки может быть задано примерно.
    pub fn on_skin(&self, at: Vec3) -> Vec3 {
        let skin = self.part("skin");
        self.triangles[skin.start as usize..skin.end as usize]
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| self.rest[i as usize]);
                nearest_on_triangle(at, a, b, c)
            })
            .min_by(|a, b| a.distance_squared(at).total_cmp(&b.distance_squared(at)))
            .unwrap_or(at)
    }

    pub fn bone_index(&self, name: &str) -> usize {
        self.bones.iter().position(|b| b.name == name).unwrap_or_else(|| panic!("в скелете нет кости {name}"))
    }

    pub fn part(&self, name: &str) -> Range<u32> {
        self.parts.iter().find(|p| p.0 == name).unwrap_or_else(|| panic!("в модели нет части {name}")).1.clone()
    }
}

/// Ближайшая точка треугольника: проекция на плоскость или, если она мимо, на ближнее ребро.
fn nearest_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let on_edge = |a: Vec3, b: Vec3| a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared().max(1e-12)).clamp(0.0, 1.0);
    let n = (b - a).cross(c - a);
    let area = n.length_squared().max(1e-12);
    let (u, v) = ((c - b).cross(p - b).dot(n) / area, (a - c).cross(p - c).dot(n) / area);
    if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
        return a * u + b * v + c * (1.0 - u - v);
    }
    [on_edge(a, b), on_edge(b, c), on_edge(c, a)].into_iter().min_by(|x, y| x.distance_squared(p).total_cmp(&y.distance_squared(p))).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roots::Baldness;
    use genofond_core::barber::{BEARDS, HAIRSTYLES, MOUSTACHES};

    #[test]
    fn mesh_has_no_torn_triangles() {
        let m = Model::load();
        for (name, range) in &m.parts {
            for t in m.triangles[range.start as usize..range.end as usize].chunks_exact(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.rest[i as usize]);
                let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
                // Тело упрощено сильнее головы, но длиннее 17 см ребру взяться неоткуда.
                let limit = if a.y > 6.4 { 0.9 } else { 1.7 };
                assert!(longest < limit, "{name}: ребро {longest} у точки {a}");
            }
        }
    }

    /// Рельеф рук и ног шейдер ищет по осям нейтрального тела. Числа записаны прямо в нём, поэтому сверяем их с суставами.
    #[test]
    fn the_shader_knows_where_the_bones_are() {
        let m = Model::load();
        let shader = include_str!("shader.wgsl");
        let numbers = |name: &str| -> Vec<f32> {
            let line = shader.lines().find(|l| l.starts_with(&format!("const {name} = "))).expect("есть в шейдере");
            line.split('=').nth(1).unwrap().replace("vec3f", "").replace("vec2f", "").split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter_map(|n| n.parse().ok()).collect()
        };
        assert_eq!(numbers("SHEET"), [m.anatomy.size.0 as f32, m.anatomy.size.1 as f32]);
        let ends = |name: &str| { let i = m.joints + 2 * m.bone_index(name); (m.rest[i], m.rest[i + 1]) };
        for (name, bone, long, from_end) in [("UPPER_ARM", "upperarm_l", 28.3, true), ("FOREARM", "lowerarm_l", 28.3, false), ("THIGH", "thigh_l", 42.2, true), ("SHANK", "calf_l", 42.5, false)] {
            let (n, (start, end)) = (numbers(name), ends(bone));
            let axis = |k: usize| Vec3::from_slice(&n[k..k + 3]);
            let joint = if from_end { end } else { start };
            assert!(axis(0).distance(joint) < 0.02, "{name}: сустав {joint}");
            assert!(axis(9).dot((end - start).normalize()) > 0.985, "{name}: ось {}", (end - start).normalize());
            assert!(axis(3).dot(axis(6)).abs() < 0.02 && axis(3).x > 0.7, "{name}: оси поперёк кости");
            assert!((n[12] * start.distance(end) / long - 1.0).abs() < 0.02, "{name}: масштаб {}", long / start.distance(end));
        }
    }

    #[test]
    fn hairstyles_match_the_catalogue() {
        let m = Model::load();
        for (list, set) in [(HAIRSTYLES.iter().map(|s| s.id).collect::<Vec<_>>(), &m.salon.hair), (BEARDS[1..].iter().map(|b| b.id).collect(), &m.salon.beards), (MOUSTACHES[1..].iter().map(|b| b.id).collect(), &m.salon.moustaches)] {
            assert!(list.iter().all(|id| set.contains_key(*id)), "нет в данных: {:?}", list.iter().filter(|id| !set.contains_key(**id)).collect::<Vec<_>>());
            assert_eq!(set.len(), list.len(), "в данных есть лишнее");
        }
        for (name, cut) in m.salon.hair.iter().chain(&m.salon.beards).chain(&m.salon.moustaches) {
            if cut.is_bare() {                          // бритая голова и щетина формы не имеют
                continue;
            }
            let h = m.salon.weave(cut, &m.rest, 0.0, Baldness::default());
            let curly = m.salon.weave(cut, &m.rest, 1.0, Baldness::default());
            assert!(curly.points.len() < 40000 && curly.points.iter().all(|p| p.rest.is_finite()), "{name}: с кудрями {} точек", curly.points.len());
            assert!(h.points.len() > 40 && h.points.len() < u16::MAX as usize, "{name}: {} точек", h.points.len());
            assert!(h.triangles.iter().all(|i| (*i as usize) < h.points.len()), "{name}");
            assert!(h.corners(1.0) as usize == h.triangles.len() && h.corners(0.4) <= h.corners(0.8), "{name}");
            assert!(h.points.iter().all(|p| p.rest.is_finite() && p.near.iter().all(|i| (*i as usize) < m.joints)), "{name}");
        }
    }
}
