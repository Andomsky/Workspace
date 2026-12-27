//! Народы: из каких шаблонов складываются стартовые жители и насколько часто какой встречается.
//!
//! Лицо не собирается из независимых случайностей: так выходят уроды. Сначала человек получает
//! общий склад лица, потом под него подбираются шаблоны своего народа, потом идёт небольшое личное
//! отклонение. Поэтому черты подходят друг к другу, как у живых людей. Почему так: KNOWLEDGE.md,
//! «Приятные лица».

use crate::genes::{self, Gene};
use crate::parts::Part;
use crate::person::{Person, Sex};
use crate::random::Random;
use crate::sliders::{Group, Role, Slider};

pub struct People {
    pub id: &'static str,
    pub name: &'static str,
    /// Доля народа в основе лица: `ancestry[index]`.
    pub index: usize,
    /// Шаблоны каждой части и их частота: у мужчин и у женщин.
    genes: &'static [(Part, &'static [(&'static str, f32, f32)])],
}

/// Шаблоны, одинаково частые у всех народов.
const COMMON: &[(Part, &[(&str, f32, f32)])] = &[
    (Part::Brows, &[("Мягкие", 2.5, 3.0), ("Прямые", 3.5, 2.5), ("Дугой", 1.0, 3.5), ("Густые", 3.5, 0.9), ("Тонкие", 0.4, 2.5), ("Высокие", 1.0, 2.5), ("Низкие", 2.5, 0.8), ("Хмурые", 0.5, 0.05)]),
    (Part::Ears, &[("Обычные", 3.0, 3.0), ("Маленькие", 2.0, 3.0), ("Большие", 2.5, 1.2), ("Прижатые", 2.0, 2.5), ("Торчком", 1.2, 0.8), ("С крупной мочкой", 1.0, 0.7)]),
    (Part::Body, &[("Обычное", 2.0, 2.0), ("Статное", 2.0, 2.0), ("Коренастое", 2.5, 1.2), ("Хрупкое", 1.0, 2.5), ("Широкоплечее", 3.0, 1.0), ("Широкобёдрое", 0.7, 3.0), ("Длинноногое", 2.0, 2.5), ("Коротконогое", 2.0, 2.0)]),
    (Part::Height, &[("Низкий", 2.0, 2.0), ("Средний", 3.0, 3.0), ("Высокий", 2.0, 2.0)]),
    (Part::FatPlace, &[("Равномерно", 4.0, 4.0), ("Яблоко", 2.5, 1.2), ("Пивной живот", 2.5, 0.5), ("Груша", 0.5, 4.0), ("Щекастый", 1.0, 1.0), ("Крупные ягодицы", 0.1, 0.35), ("Липедема", 0.05, 0.25)]),
    (Part::Breast, &[("Средняя", 5.0, 5.0), ("Маленькая", 2.5, 2.5), ("Большая", 2.0, 2.0)]),
    (Part::Metabolism, &[("Эктоморф", 2.0, 2.0), ("Мезоморф", 2.0, 1.5), ("Эндоморф", 1.6, 1.8), ("Смешанный", 4.0, 4.0)]),
];

pub const PEOPLES: [People; 3] = [
    People { id: "african", name: "Негроиды", index: 0, genes: &[
        (Part::Face, &[("Овальное", 4.0, 5.0), ("Скуластое", 3.0, 3.0), ("Мягкое", 1.5, 3.0), ("Сердцем", 0.7, 2.5), ("Круглое", 1.5, 2.0), ("Вытянутое", 2.0, 1.2), ("Квадратное", 2.0, 0.5), ("Волевое", 1.8, 0.2)]),
        (Part::Eyes, &[("Миндалевидные", 4.0, 5.0), ("Большие", 2.0, 4.0), ("Круглые", 1.5, 2.0), ("Кошачьи", 0.8, 2.0), ("С нависшим веком", 1.8, 0.8), ("Мечтательные", 1.0, 1.0)]),
        (Part::Nose, &[("Мягкий", 4.0, 6.0), ("Широкий", 4.0, 2.0), ("Узкий с высокой спинкой", 2.0, 2.5)]),
        (Part::Mouth, &[("Полные губы", 3.0, 3.5), ("Ровные губы", 3.0, 1.5), ("Плавная дуга", 2.5, 2.0), ("С ложбинкой", 1.8, 2.2), ("Полная нижняя", 1.6, 1.2), ("Полная верхняя", 1.0, 1.4), ("Пухлые вперёд", 1.6, 1.8),
            ("Волнистые", 1.2, 1.5), ("Широкий рот", 2.0, 1.4), ("Бантиком", 0.4, 1.4), ("Сердечком", 0.3, 1.4), ("Маленький рот", 0.4, 0.9), ("Уголки вниз", 1.0, 0.6), ("Уголки вверх", 0.5, 0.7)]),
    ] },
    People { id: "east_asian", name: "Монголоиды", index: 1, genes: &[
        (Part::Face, &[("Овальное", 4.0, 5.0), ("Скуластое", 2.5, 2.0), ("Мягкое", 2.0, 4.0), ("Сердцем", 1.0, 3.5), ("Круглое", 2.0, 2.5), ("Вытянутое", 1.2, 0.8), ("Квадратное", 2.0, 0.4), ("Волевое", 1.2, 0.1)]),
        (Part::Eyes, &[("С внутренней складкой", 4.0, 3.5), ("С лёгкой складкой", 4.0, 5.0), ("Кошачьи", 0.8, 1.5), ("Миндалевидные", 1.0, 1.5), ("С нависшим веком", 1.5, 0.6), ("Мечтательные", 0.8, 0.8)]),
        (Part::Nose, &[("Тонкий", 4.0, 4.0), ("Пуговка", 2.0, 4.0), ("Плоский", 2.5, 1.2)]),
        (Part::Mouth, &[("Ровные губы", 3.0, 2.0), ("Плавная дуга", 2.2, 1.6), ("Бантиком", 0.7, 2.4), ("Сердечком", 0.5, 2.2), ("Полные губы", 1.0, 1.4), ("Тонкие губы", 1.6, 0.6), ("Строгие", 1.8, 0.4), ("Полная нижняя", 1.4, 1.2),
            ("Полная верхняя", 0.9, 1.0), ("С ложбинкой", 0.8, 1.2), ("Маленький рот", 0.7, 1.6), ("Широкий рот", 1.2, 0.7), ("Волнистые", 0.9, 1.0), ("Уголки вниз", 1.2, 0.6), ("Уголки вверх", 0.6, 0.9)]),
    ] },
    People { id: "european", name: "Европеоиды", index: 2, genes: &[
        (Part::Face, &[("Овальное", 4.0, 5.0), ("Вытянутое", 2.5, 1.5), ("Сердцем", 0.8, 3.5), ("Мягкое", 1.2, 3.0), ("Скуластое", 2.0, 2.0), ("Квадратное", 2.5, 0.5), ("Круглое", 1.2, 2.0), ("Волевое", 2.5, 0.2)]),
        (Part::Eyes, &[("Миндалевидные", 3.0, 4.0), ("Глубоко посаженные", 3.0, 1.0), ("Большие", 1.0, 3.5), ("Круглые", 1.5, 2.0), ("С нависшим веком", 1.8, 0.8), ("Кошачьи", 0.5, 1.5), ("Мечтательные", 1.0, 1.2)]),
        (Part::Nose, &[("Прямой", 5.0, 4.0), ("Точёный", 1.5, 5.0), ("Курносый", 1.0, 3.0), ("Римский", 2.2, 0.8), ("Картошкой", 1.2, 0.6), ("Орлиный", 0.8, 0.25)]),
        (Part::Mouth, &[("Ровные губы", 3.0, 1.8), ("Тонкие губы", 1.8, 0.7), ("Строгие", 2.0, 0.4), ("Полная нижняя", 2.2, 2.0), ("Плавная дуга", 1.4, 1.2), ("Бантиком", 0.5, 2.0), ("Сердечком", 0.4, 2.0), ("Полные губы", 0.7, 1.8),
            ("Волнистые", 1.2, 1.5), ("Широкий рот", 1.3, 1.2), ("Широкий и тонкий", 1.3, 0.7), ("Полная верхняя", 0.4, 0.9), ("С ложбинкой", 0.7, 1.1), ("Маленький рот", 0.4, 1.0), ("Уголки вниз", 1.3, 0.7), ("Уголки вверх", 0.6, 0.9)]),
    ] },
];

/// Склад лица: черты, которые у людей меняются вместе. Числа: на сколько единиц сдвинется ползунок,
/// если склад выражен в одно обычное отклонение.
const BUILD: [&[(Slider, f32)]; 5] = {
    use Slider::*;
    [
        // Узкое и длинное или широкое и короткое.
        &[(FaceLength, 7.0), (NoseLength, 4.5), (ForeheadHeight, 3.0), (ChinHeight, 2.0), (HeadWidth, -3.0), (JawWidth, -2.5), (MouthWidth, -2.0), (EyeSpacing, -2.0), (NoseWidth, -2.5)],
        // Крупные черты или мелкие.
        &[(NoseLength, 2.5), (NoseWidth, 3.0), (NoseVolume, 3.0), (JawWidth, 4.0), (MouthWidth, 4.0), (BrowThickness, 7.0), (EarSize, 6.0), (ChinShape, 4.0), (BrowRidge, 2.5)],
        // Профиль: с горбинкой и опущенным кончиком или вогнутый и вздёрнутый.
        &[(NoseBridge, 7.0), (NoseTip, -7.0), (NoseLength, 1.5), (ChinForward, 2.0)],
        // Мягкое лицо или чёткое, сухое.
        &[(CheekVolume, 5.0), (Cheekbones, -6.0), (FaceOval, 4.0), (LipFullness, 7.0), (EyeSize, 3.0), (JawWidth, -1.5)],
        // Уголки глаз и брови вверх или вниз.
        &[(EyeTilt, 7.0), (BrowCurve, 5.0), (EyeOuterCorner, 3.0), (BrowHeight, 4.0), (Eyelid, 3.0)],
    ]
};

/// Личное отклонение: обычный разброс вокруг шаблона. Кости меняются мало, веки, брови и губы
/// свободнее: разнообразия от них много, а лицо не портится.
fn own_spread(s: Slider) -> f32 {
    use Slider::*;
    match s {
        EyeSpacing | NoseWidth | ChinForward => 6.0,
        FaceLength | JawWidth | NoseLength | MouthWidth | EyeSize => 8.0,
        NoseBridge | NoseTip | Cheekbones | ChinShape | ForeheadHeight => 10.0,
        EyeTilt => 13.0,
        Lashes => 20.0,
        LipShape | LipEnds | LipLine | LipSplit | BowWidth | UpperLip | LowerLip => 12.0,
        MouthCorners => 7.0,
        Eyelid | BrowThickness | BrowCurve | BrowHeight | LipFullness | EarSize | EarOut => 16.0,
        Height | Shoulders | Hips | LegLength | NeckLength => 17.0,
        SkinAging | AgeSag | AgeDroop | AgeWrinkle | Graying => 20.0,
        AsymSag => 22.0,
        FatGain | MuscleGain | Breast => 10.0,
        _ => match (s.info().group, s.info().role) {
            (Group::Asymmetry, _) => 3.5,
            (Group::Fat, _) => 8.0,
            (_, Role::Detail) => 5.0,
            _ => 8.0,
        },
    }
}

/// Середина ползунков, у которых обычный человек не посередине. Половина шкалы у части из них
/// пустая («нет»), и без этого у каждого второго были бы мешки под глазами или складка у носа.
fn usual(s: Slider, sex: Sex) -> f32 {
    use Slider::*;
    let female = sex == Sex::Female;
    match s {
        EyeBags | NosePinch => 34.0,
        LaughLines => 36.0,
        ChinCleft | Dimples => 40.0,
        Epicanthus => 38.0,
        // Спокойное, а не хмурое лицо.
        BrowAngle => 41.0,
        BrowRidge => if female { 42.0 } else { 51.0 },
        SexLook => if female { 45.0 } else { 53.0 },
        Lashes => if female { 34.0 } else { 40.0 },
        NoseForward => 47.0,
        _ => s.info().default,
    }
}

/// Сколько в шаблоне от каждого склада, в обычных отклонениях.
fn lean(gene: &Gene, build: &[(Slider, f32)]) -> f32 {
    let size: f32 = build.iter().map(|(_, k)| k * k).sum();
    let along: f32 = build.iter().map(|(s, k)| gene.values.get(s.info().id).map_or(0.0, |v| (v - s.info().default) * k)).sum();
    (along / size).clamp(-2.0, 2.0)
}

/// Дальше этого от середины черта бросается в глаза.
const STRIKING: f32 = 21.0;
/// Сколько ярких черт может быть у стартового жителя. Больше уже не характер, а карикатура.
const MAX_STRIKING: usize = 2;

/// Черты лица одного человека: шаблоны народа под общий склад и личное отклонение.
pub fn dress(p: &mut Person, random: &mut Random) {
    let all = genes::builtin();
    let build: [f32; 5] = std::array::from_fn(|_| random.bell(0.0, 1.0).clamp(-2.2, 2.2));
    for s in Slider::ALL {
        if s.info().role != Role::Color {
            p.set(s, usual(s, p.sex));
        }
    }
    let column = |item: &(&str, f32, f32)| if p.sex == Sex::Male { item.1 } else { item.2 };
    let mut chosen: Vec<&Gene> = vec![];
    for part in Part::ALL {
        // Метис берёт черты обеих сторон: у каждой части свой народ, по доле предков.
        let mut dice = random.range(0.0, 1.0);
        let people = PEOPLES.iter().find(|people| { dice -= p.ancestry[people.index]; dice <= 0.0 }).unwrap_or(&PEOPLES[2]);
        let Some((_, list)) = people.genes.iter().chain(COMMON).find(|(own, _)| *own == part) else { continue };
        let options: Vec<(&Gene, f32)> = list.iter().map(|item| {
            let gene = all.iter().find(|g| g.part == part && g.name == item.0).unwrap_or_else(|| panic!("нет шаблона {}", item.0));
            let fits: f32 = BUILD.iter().zip(build).map(|(b, own)| lean(gene, b) * own).sum();
            (gene, column(item) * (0.55 * fits).exp())
        }).collect();
        let mut dice = random.range(0.0, options.iter().map(|o| o.1).sum());
        chosen.push(options.iter().find(|o| { dice -= o.1; dice <= 0.0 }).unwrap_or(&options[0]).0);
    }
    for gene in chosen {
        // Значения шаблона, остальное обычное: сброс до середины вернул бы хмурость и мешки.
        for (id, v) in &gene.values {
            p.set(Slider::from_id(id).expect("ползунок есть"), *v);
        }
        if let Some(base) = gene.base {
            p.set_base(gene.part, base);
        }
    }
    for s in Slider::ALL.into_iter().filter(|s| s.info().role != Role::Color && !matches!(s, Slider::LashSet | Slider::Freckles | Slider::Moles | Slider::MolePlace | Slider::FreckleKind | Slider::MoleKind | Slider::Vitiligo | Slider::VitiligoKind | Slider::VitiligoPlace | Slider::ObesityRisk)) {
        let together: f32 = BUILD.iter().zip(build).flat_map(|(b, own)| b.iter().filter(|(x, _)| *x == s).map(move |(_, k)| k * own)).sum();
        let shift = (together + random.bell(0.0, own_spread(s))).clamp(-20.0, 20.0);
        p.set(s, (p.get(s) + shift).round());
    }
    calm(p);
}

/// Причёски: частота у мужчин и у женщин, с какого и до какого завитка она возможна.
const STYLES: [(&str, f32, f32, f32, f32); 42] = [
    ("buzz", 1.4, 0.1, 0.0, 100.0), ("crop", 2.6, 0.2, 0.0, 62.0), ("caesar", 1.3, 0.05, 0.0, 55.0), ("undercut", 0.8, 0.1, 0.0, 55.0), ("side", 1.7, 0.15, 0.0, 55.0),
    ("quiff", 0.8, 0.05, 0.0, 55.0), ("spiky", 0.4, 0.05, 0.0, 40.0), ("messy", 1.5, 0.4, 0.0, 62.0), ("back", 1.4, 0.2, 0.0, 55.0), ("pixie", 0.1, 0.9, 0.0, 55.0),
    ("bowl", 0.8, 0.15, 0.0, 40.0), ("mohawk", 0.12, 0.02, 0.0, 60.0), ("monk", 0.12, 0.0, 0.0, 55.0), ("fringe", 0.7, 0.5, 0.0, 50.0), ("bob", 0.15, 1.3, 0.0, 48.0),
    ("bobfringe", 0.1, 1.0, 0.0, 48.0), ("shoulder", 1.0, 1.1, 0.0, 55.0), ("wavy", 0.5, 1.5, 22.0, 62.0), ("backlong", 1.0, 0.4, 0.0, 55.0), ("long", 0.5, 1.7, 0.0, 45.0),
    ("longfringe", 0.1, 1.1, 0.0, 42.0), ("longwavy", 0.2, 1.7, 22.0, 62.0), ("longside", 0.2, 1.2, 0.0, 48.0), ("halfup", 0.4, 1.1, 0.0, 55.0), ("ponytail", 0.35, 1.2, 0.0, 62.0),
    ("lowpony", 0.6, 1.0, 0.0, 62.0), ("topknot", 0.5, 0.1, 0.0, 62.0), ("highbun", 0.05, 0.9, 0.0, 100.0), ("bun", 0.05, 1.1, 0.0, 100.0), ("lowbun", 0.05, 1.2, 0.0, 100.0),
    ("braid", 0.1, 1.5, 0.0, 70.0), ("sidebraid", 0.02, 0.9, 0.0, 62.0), ("twobraids", 0.02, 0.9, 0.0, 62.0), ("crownbraid", 0.0, 0.8, 0.0, 62.0),
    ("shortcurls", 2.4, 0.6, 42.0, 100.0), ("curly", 1.0, 1.8, 42.0, 100.0), ("longcurls", 0.3, 1.8, 42.0, 96.0),
    ("shortafro", 2.4, 1.1, 66.0, 100.0), ("afro", 0.9, 1.6, 66.0, 100.0), ("cornrows", 1.2, 1.1, 66.0, 100.0), ("boxbraids", 0.5, 1.8, 60.0, 100.0), ("locs", 1.1, 0.9, 62.0, 100.0),
];
/// Бороды и усы: частота у негроидов, монголоидов и европеоидов. Густая борода у восточных азиатов
/// почти не растёт, поэтому у них чаще редкие усы и несколько прядей на подбородке.
const WHISKERS: [(&str, [f32; 3]); 17] = [
    ("stubble", [2.5, 3.0, 3.0]), ("short", [3.0, 0.25, 2.4]), ("medium", [1.4, 0.08, 1.8]), ("full", [0.7, 0.03, 1.4]), ("long", [0.15, 0.05, 0.5]), ("forked", [0.05, 0.0, 0.15]),
    ("braided", [0.1, 0.0, 0.2]), ("goatee", [1.4, 0.9, 0.9]), ("circle", [1.6, 0.3, 0.8]), ("vandyke", [0.3, 0.4, 0.5]), ("chinstrap", [1.0, 0.05, 0.4]), ("sideburns", [0.3, 0.0, 0.4]),
    ("wisp", [0.0, 1.2, 0.0]), ("moustache", [0.8, 0.8, 0.9]), ("handlebar", [0.05, 0.0, 0.35]), ("walrus", [0.1, 0.0, 0.4]), ("pencil", [0.5, 1.4, 0.2]),
];
/// Как часто мужчина вообще носит бороду или усы и насколько она густая.
const BEARDED: [f32; 3] = [0.46, 0.20, 0.52];
const DENSITY: [f32; 3] = [55.0, 20.0, 60.0];

/// Причёска и борода по полу, народу, возрасту и завитку волос: афро не бывает у прямых, а каре у тугих кудрей.
pub fn groom(p: &mut Person, random: &mut Random) {
    let (curl, male) = (p.get(Slider::HairCurl), p.sex == Sex::Male);
    let by_people = |of: [f32; 3]| of.iter().zip(p.ancestry).map(|(v, a)| v * a).sum::<f32>();
    let (chance, density) = (by_people(BEARDED), by_people(DENSITY));
    let kinds: Vec<(&str, f32)> = WHISKERS.iter().map(|w| (w.0, by_people(w.1))).collect();
    // Узел на макушке у восточных азиатов обычная мужская причёска, у остальных редкость.
    let knot = 1.0 + 4.0 * p.ancestry[1];
    let fits: Vec<(&str, f32)> = STYLES.iter().filter(|s| curl >= s.3 && curl <= s.4)
        .map(|s| (s.0, if male { s.1 * if s.0 == "topknot" { knot } else { 1.0 } } else { s.2 })).collect();
    p.hairstyle = weighted(&fits, random).into();
    // Мужчины с возрастом лысеют: сначала залысины, потом остаётся венчик.
    let bare = ((p.age - 26.0) / 50.0).clamp(0.0, 1.0);
    if male && random.range(0.0, 1.0) < 0.62 * bare {
        p.hairstyle = if random.range(0.0, 1.0) < 0.25 + 0.6 * bare { "balding" } else { "receding" }.into();
    }
    p.set(Slider::BeardDensity, random.bell(density, 13.0).round());
    if male && random.range(0.0, 1.0) < chance * (0.55 + 0.45 * ((p.age - 18.0) / 12.0).clamp(0.0, 1.0)) {
        p.beard = weighted(&kinds, random).into();
    }
}

fn weighted<'a>(options: &[(&'a str, f32)], random: &mut Random) -> &'a str {
    let mut dice = random.range(0.0, options.iter().map(|o| o.1).sum());
    options.iter().find(|o| { dice -= o.1; dice <= 0.0 }).unwrap_or(&options[0]).0
}

/// Оставляет самые яркие черты лица, остальные приглушает.
fn calm(p: &mut Person) {
    let mut far: Vec<(Slider, f32)> = Slider::ALL.into_iter()
        .filter(|s| matches!(s.info().group, Group::Face | Group::Eyes | Group::Nose | Group::Mouth) && s.info().role != Role::Color)
        .filter(|s| !matches!(s, Slider::Eyelid | Slider::Epicanthus | Slider::Lashes))
        .map(|s| (s, p.get(s) - usual(s, p.sex))).filter(|(_, d)| d.abs() > STRIKING).collect();
    far.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    for (s, d) in far.into_iter().skip(MAX_STRIKING) {
        p.set(s, (usual(s, p.sex) + d.signum() * (STRIKING - 3.0)).round());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beards_and_hair_suit_the_people() {
        use crate::person::{BEARDS, HAIRSTYLES};
        assert!(STYLES.iter().all(|s| HAIRSTYLES.iter().any(|h| h.0 == s.0)) && WHISKERS.iter().all(|w| BEARDS.iter().any(|b| b.0 == w.0)));
        let mut random = Random::new(9);
        let mut men = |ancestry: [f32; 3]| -> Vec<Person> { (0..3000).map(|_| random.settler(ancestry)).filter(|p| p.sex == Sex::Male).collect() };
        let share = |all: &[Person], kinds: &[&str]| all.iter().filter(|p| kinds.contains(&p.beard.as_str())).count() as f32 / all.len() as f32;
        let thick = ["short", "medium", "full", "long", "forked", "braided", "sideburns", "chinstrap"];
        let (african, asian, european) = (men([1.0, 0.0, 0.0]), men([0.0, 1.0, 0.0]), men([0.0, 0.0, 1.0]));
        assert!(share(&asian, &thick) < 0.02, "густых бород у восточных азиатов {:.1}%", share(&asian, &thick) * 100.0);
        assert!(share(&european, &thick) > 0.18 && share(&african, &thick) > 0.12);
        assert!(share(&asian, &["wisp", "pencil", "stubble", "goatee"]) > 0.08, "но усы и редкие пряди встречаются");
        let bald = |all: &[Person], old: bool| { let of: Vec<&Person> = all.iter().filter(|p| (p.age > 50.0) == old).collect(); of.iter().filter(|p| ["balding", "receding"].contains(&p.hairstyle.as_str())).count() as f32 / of.len() as f32 };
        assert!(bald(&european, true) > 3.0 * bald(&european, false), "лысеют с возрастом");
        assert!(asian.iter().all(|p| !["afro", "locs", "cornrows"].contains(&p.hairstyle.as_str())));
    }

    #[test]
    fn every_template_of_every_people_exists() {
        let all = genes::builtin();
        for people in &PEOPLES {
            for (part, list) in people.genes.iter().chain(COMMON) {
                for (name, male, female) in *list {
                    assert!(all.iter().any(|g| g.part == *part && g.name == *name), "{}: {name}", people.name);
                    assert!(*male > 0.0 && *female > 0.0, "{name}: ген должен встречаться у обоих полов");
                }
            }
        }
    }

    #[test]
    fn first_settlers_have_at_most_two_striking_features() {
        let mut random = Random::new(21);
        for _ in 0..500 {
            let p = random.person();
            let far = Slider::ALL.into_iter().filter(|s| matches!(s.info().group, Group::Face | Group::Eyes | Group::Nose | Group::Mouth) && s.info().role != Role::Color)
                .filter(|s| !matches!(s, Slider::Eyelid | Slider::Epicanthus | Slider::Lashes)).filter(|s| (p.get(*s) - usual(*s, p.sex)).abs() > STRIKING + 0.5).count();
            assert!(far <= MAX_STRIKING, "ярких черт {far}");
        }
    }
}
