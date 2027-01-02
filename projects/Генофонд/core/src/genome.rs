//! Геном: почему ребёнок похож на родителей, но не повторяет их.
//!
//! У каждой из 26 частей внешности 4 гена, у каждого гена две копии: от матери и от отца. Ген лепит свою долю черты (у носа это спинка,
//! кончик, крылья и длина), и видны обе копии сразу, поэтому ребёнок в среднем посередине между родителями. Но сами копии не
//! смешиваются: родитель отдаёт одну из двух целиком, и у внука снова может проявиться нос деда. Так разнообразие не вымывается само.
//!
//! Скрытое не назначается, а находится. У человека со средним носом могут быть горбатая и вогнутая копии: `Genome::behind` подбирает
//! гены, которые у этого народа могли дать именно такую внешность. Почему так: KNOWLEDGE.md, «Почему гены не вырождаются».

use crate::albinism;
use crate::luck::{self, Roll};
use crate::parts::Part;
use crate::person::{Person, Sex};
use crate::pigment::{self, Pigment};
use crate::random::Random;
use crate::sliders::{COUNT, Group, Role, Slider};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use std::sync::{LazyLock, OnceLock};

/// Что лепит каждый из четырёх генов черты. У носа так и в жизни: RUNX2, DCHS2, GLI3 с PAX1 и PAX3 (Адхикари, 2016). У частей, которых
/// здесь нет, все четыре гена складываются в одно число: рост, тон кожи, завиток.
const WORK: [(Part, [&[Slider]; 4]); 9] = {
    use Slider::*;
    [
        (Part::Face, [&[HeadWidth, HeadDepth, HeadBack, ForeheadHeight, ForeheadSlope, ForeheadBulge, Temples], &[FaceLength, JawWidth, FaceOval, FaceTriangle, JawDrop],
            &[ChinShape, ChinForward, ChinHeight, ChinCleft, Prognathism], &[Cheekbones, CheekVolume, CheekInner, CheekHeight]]),
        (Part::Eyes, [&[EyeSize, EyeOpen, EyeInnerOpen, EyeOuterOpen, EyeBulge, EyeDepth], &[EyeTilt, EyeInnerCorner, EyeOuterCorner], &[Eyelid, LidAngle, Epicanthus, EyeBags],
            &[EyeSpacing, EyeHeight, Lashes, LashSet]]),
        (Part::Brows, [&[BrowThickness, BrowLength], &[BrowHeight], &[BrowCurve, BrowAngle], &[BrowSpacing, BrowRidge]]),
        (Part::Nose, [&[NoseBridge, NoseGreek, NoseBridgeWidth, NosePinch], &[NoseTip, NoseTipWidth, NoseForward, NoseVolume, Septum], &[NoseWidth, Nostrils, NostrilFlare, NostrilAngle],
            &[NoseLength, NoseHeight, NoseDepth]]),
        (Part::Mouth, [&[MouthWidth, MouthCorners, LipEnds, LipLine, MouthHeight], &[LipShape, BowWidth, UpperLip, UpperLipMiddle, Philtrum], &[LipFullness, LowerLip, LipSplit, MouthTall],
            &[LipsOut, MouthForward, Dimples, LaughLines]]),
        (Part::Ears, [&[EarSize, EarPointed], &[EarOut, EarTilt], &[EarLobe], &[EarHeight, EarPosition]]),
        (Part::Body, [&[Shoulders, ShoulderSlope, ChestWidth, ChestDepth, Sternum], &[Hips, Waist, WaistHeight, TorsoVshape, TorsoLength, BackCurve],
            &[LegLength, ArmLength, Forearm, HandSize, FootSize, FingerLength, LegStance], &[BoneThick, FingerWidth, NeckLength, NeckWidth, NeckForward, HeadForward, Nape, SexLook]]),
        (Part::FatPlace, [&[Belly, Sides], &[Thighs, Buttocks], &[Limbs], &[FaceFat]]),
        (Part::Aging, [&[SkinAging], &[AgeSag], &[AgeDroop], &[AgeWrinkle]]),
    ]
};

/// Какая доля разброса черты от генов. Остальное условия, в которых человек рос. Лицо, облысение и рост по близнецам (KNOWLEDGE.md), горб по
/// Фрамингему, родинки как решено раньше, остальное взято приблизительно.
fn heredity(part: Part) -> f32 {
    match part {
        Part::Nose | Part::Eyes => 0.80,
        Part::Mouth | Part::Ears | Part::Brows => 0.75,
        Part::Face | Part::Body => 0.70,
        Part::Height => 0.69,
        Part::Posture => 0.54,
        Part::EyeColor | Part::HairColor => 0.95,
        Part::SkinTone | Part::HairKind | Part::Graying => 0.90,
        Part::Beard | Part::Balding | Part::BodyHair => 0.80,
        Part::Marks => 0.65,
        Part::Obesity => 0.70,
        Part::Vitiligo => 0.60,
        Part::Squint => 0.50,
        _ => 0.60,
    }
}

/// Ползунок, у которого вместо числа виды: середины между двумя видами нет, поэтому виден вид одной из копий.
fn is_kind(s: Slider) -> bool {
    use Slider::*;
    matches!(s, LashSet | BaldingKind | BodyHairKind | FreckleKind | MoleKind | VitiligoKind | SquintKind | AlbinismKind)
}

/// Черта, которая либо есть, либо нет. Наследуется склонность, а проявляется она, когда перешагнёт порог.
fn threshold(s: Slider, albino: bool) -> Option<f32> {
    match s {
        Slider::Vitiligo => Some(tail_at(crate::marks::VITILIGO_CHANCE)),
        Slider::Squint => Some(tail_at(if albino { albinism::SQUINT } else { 0.019 })),
        Slider::ObesityRisk => Some(tail_at(0.12)),
        Slider::Freckles => Some(1.35),
        _ => None,
    }
}

/// Насколько сильно проявилась склонность: `u` от 0 (едва за порогом) до 1.
fn severity(s: Slider, u: f32) -> f32 {
    match s {
        Slider::Vitiligo if u > 0.92 => 70.0 + 30.0 * (u - 0.92) / 0.08,
        Slider::Vitiligo => ((0.2 + 0.8 * u / 0.92).powi(2) * 45.0).max(2.0),
        Slider::Squint => 24.0 + 61.0 * u,
        Slider::ObesityRisk => 35.0 + 65.0 * u,
        _ => 12.0 + 58.0 * u,
    }
}

/// Обратно: по тому, что видно, насколько далеко за порогом склонность.
fn beyond(s: Slider, value: f32) -> f32 {
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let u = (low + high) / 2.0;
        if severity(s, u) < value { low = u } else { high = u }
    }
    (low + high) / 2.0
}

/// Доля обычного колокола правее `x`.
fn tail(x: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.231_641_9 * x.abs());
    let poly = t * (0.319_381_53 + t * (-0.356_563_78 + t * (1.781_477_9 + t * (-1.821_256 + t * 1.330_274_4))));
    let upper = (-x * x / 2.0).exp() * 0.398_942_3 * poly;
    if x >= 0.0 { upper } else { 1.0 - upper }
}

/// Где отрезать колокол, чтобы правее осталась такая доля.
fn tail_at(share: f32) -> f32 {
    let (mut low, mut high) = (-6.0, 6.0);
    for _ in 0..40 {
        let x = (low + high) / 2.0;
        if tail(x) > share { low = x } else { high = x }
    }
    (low + high) / 2.0
}

/// Один ген: у какой части, который по счёту и какие ползунки лепит.
pub struct Locus {
    pub part: Part,
    pub index: usize,
    pub sliders: Vec<Slider>,
    /// Лепит ли он свою долю черты в одиночку. Иначе четыре гена складываются.
    alone: bool,
}

impl Locus {
    /// Что лепит этот ген, словом: «спинка», «кончик». У складывающихся генов только номер.
    pub fn name(&self) -> &'static str {
        let own = match self.part {
            Part::Face => ["череп и лоб", "челюсть", "подбородок", "скулы"],
            Part::Eyes => ["размер", "наклон", "веки", "посадка"],
            Part::Brows => ["толщина", "высота", "изгиб", "надбровье"],
            Part::Nose => ["спинка", "кончик", "крылья", "длина"],
            Part::Mouth => ["ширина", "верхняя губа", "нижняя губа", "выступ"],
            Part::Ears => ["размер", "наклон", "мочка", "место"],
            Part::Body => ["плечи и грудь", "таз и талия", "руки и ноги", "кости и шея"],
            Part::FatPlace => ["живот", "бёдра", "руки и голени", "лицо"],
            Part::Aging => ["начало", "обвисание", "веки", "морщины"],
            _ => ["ген 1", "ген 2", "ген 3", "ген 4"],
        };
        own[self.index]
    }
}

/// Все гены по порядку: 26 частей по четыре.
pub static LOCI: LazyLock<Vec<Locus>> = LazyLock::new(|| {
    Part::ALL.into_iter().filter(|p| *p != Part::Albinism).flat_map(|part| {
        let own = WORK.iter().find(|w| w.0 == part);
        (0..4).map(move |index| Locus { part, index, sliders: own.map_or_else(|| part.sliders().collect(), |w| w.1[index].to_vec()), alone: own.is_some() })
    }).collect()
});

/// Каков народ: средние и разброс черт. Меряем по тем же стартовым жителям, которых создаёт редактор, поэтому гены и лица согласованы.
struct Crowd {
    /// Среднее у женщин и у мужчин. У цветов это только фон: крупные гены пигмента считаются отдельно.
    mean: [[f32; COUNT]; 2],
    spread: [f32; COUNT],
    /// Люди как отклонения от среднего своего пола: по ним видно, какие черты меняются вместе.
    people: Vec<[f32; COUNT]>,
    /// Как люди этого народа выглядят, вместе с цветом: по ним судим, похожи ли двое больше, чем чужие.
    looks: Looks,
}

struct Looks {
    mean: [[f32; COUNT]; 2],
    spread: [f32; COUNT],
    people: Vec<[f32; COUNT]>,
}

impl Looks {
    /// Расстояние между двумя людьми по ползункам этой части, в обычных разбросах.
    fn apart(&self, part: Part, a: impl Fn(Slider) -> f32, b: impl Fn(Slider) -> f32) -> f32 {
        let (mut sum, mut weights) = (0.0, 0.0);
        for s in part.sliders() {
            sum += weight(s) * ((a(s) - b(s)) / self.spread[s as usize].max(1.0)).powi(2);
            weights += weight(s);
        }
        (sum / f32::max(weights, 0.1)).sqrt()
    }
}

impl Crowd {
    fn of(index: usize) -> &'static Crowd {
        static ALL: [OnceLock<Crowd>; 3] = [const { OnceLock::new() }; 3];
        ALL[index].get_or_init(|| Crowd::measure(index))
    }

    fn measure(index: usize) -> Crowd {
        let mut random = Random::new(0xC0DE + index as u64);
        let ancestry = std::array::from_fn(|k| (k == index) as u8 as f32);
        let all: Vec<Person> = (0..900).map(|_| random.settler(ancestry)).collect();
        let mut mean = [[0.0; COUNT]; 2];
        for (row, sex) in mean.iter_mut().zip([Sex::Female, Sex::Male]) {
            let same: Vec<&Person> = all.iter().filter(|p| p.sex == sex).collect();
            for s in Slider::ALL {
                row[s as usize] = same.iter().map(|p| p.get(s)).sum::<f32>() / same.len() as f32;
            }
        }
        let mut people: Vec<[f32; COUNT]> = all.iter().map(|p| std::array::from_fn(|s| p.values[s] - mean[(p.sex == Sex::Male) as usize][s])).collect();
        let mut spread: [f32; COUNT] = std::array::from_fn(|s| (people.iter().map(|p| p[s] * p[s]).sum::<f32>() / people.len() as f32).sqrt());
        let looks = Looks { mean, spread, people: people[..300].to_vec() };
        // Цвет: из среднего и разброса вычитаем то, что дают крупные гены.
        let genes: Vec<_> = (0..1500).map(|_| Pigment::random(ancestry, &mut random).color()).collect();
        for (k, s) in pigment::COLORS.into_iter().enumerate() {
            let middle = genes.iter().map(|c| c[k]).sum::<f32>() / genes.len() as f32;
            let wide = genes.iter().map(|c| (c[k] - middle).powi(2)).sum::<f32>() / genes.len() as f32;
            let s = s as usize;
            spread[s] = (spread[s].powi(2) - wide).max((0.35 * spread[s]).powi(2)).sqrt();
            mean.iter_mut().for_each(|row| row[s] -= middle);
            people.iter_mut().for_each(|p| p[s] = random.bell(0.0, spread[s]));
        }
        for s in Slider::ALL.into_iter().filter(|s| threshold(*s, false).is_some()) {
            // Склонность меряем в обычных отклонениях.
            mean.iter_mut().for_each(|row| row[s as usize] = 0.0);
            spread[s as usize] = 1.0;
            people.iter_mut().for_each(|p| p[s as usize] = random.bell(0.0, 1.0));
        }
        Crowd { mean, spread, people, looks }
    }
}

/// Народ с такими долями предков: средние всех троих в этих долях.
struct Folk([f32; 3]);

impl Folk {
    fn sum(&self, of: impl Fn(&Crowd) -> f32) -> f32 {
        (0..3).filter(|k| self.0[*k] > 0.0).map(|k| self.0[k] * of(Crowd::of(k))).sum()
    }

    /// Среднее, общее для обоих полов: в генах пола нет.
    fn mean(&self, s: Slider) -> f32 {
        self.sum(|c| (c.mean[0][s as usize] + c.mean[1][s as usize]) / 2.0)
    }

    /// Чем этот пол отличается от общего среднего при тех же генах.
    fn sex(&self, s: Slider, sex: Sex) -> f32 {
        self.sum(|c| (c.mean[1][s as usize] - c.mean[0][s as usize]) / 2.0) * if sex == Sex::Male { 1.0 } else { -1.0 }
    }

    fn spread(&self, s: Slider) -> f32 {
        self.sum(|c| c.spread[s as usize])
    }

    /// Случайное отклонение, каким люди этого народа отличаются друг от друга. Берём разницу двух настоящих людей, поэтому черты меняются
    /// вместе так же, как у живых: горбинка с опущенным кончиком, а не как попало.
    fn differ(&self, random: &mut Random) -> [f32; COUNT] {
        let mut dice = random.range(0.0, 1.0);
        let k = (0..3).find(|k| { dice -= self.0[*k]; dice <= 0.0 }).unwrap_or(2);
        let people = &Crowd::of(k).people;
        let (a, b) = (random.pick(people), random.pick(people));
        std::array::from_fn(|s| (a[s] - b[s]) * std::f32::consts::FRAC_1_SQRT_2)
    }
}

/// Насколько заметен ползунок, когда сравнивают двоих: главные черты видны сразу, тонкая настройка слабее.
fn weight(s: Slider) -> f32 {
    use Slider::*;
    match s {
        _ if is_kind(s) => 0.0,
        SkinTone | HairDark | EyeDark | HairRed => 1.0,
        _ if s.info().role == Role::Main => 1.0,
        _ => 0.3,
    }
}

/// Народ, которого в человеке больше всего.
fn main_folk(p: &Person) -> usize {
    (0..3).max_by(|x, y| p.ancestry[*x].total_cmp(&p.ancestry[*y])).unwrap_or(2)
}

/// Насколько двое расходятся этой частью внешности, в обычных разбросах народа первого из них. Пол не мешает: сравниваем, насколько каждый
/// отличается от обычного мужчины или обычной женщины.
pub fn apart(part: Part, a: &Person, b: &Person) -> f32 {
    let looks = &Crowd::of(main_folk(a)).looks;
    let own = |p: &Person, s: Slider| p.get(s) - looks.mean[(p.sex == Sex::Male) as usize][s as usize];
    // Другая основа народа это другая форма при тех же ползунках: нос африканца и европейца отличаются примерно на 2,5 обычных разброса.
    let base: f32 = a.base(part).iter().zip(b.base(part)).map(|(x, y)| (x - y).abs()).sum::<f32>() / 2.0;
    let form = looks.apart(part, |s| own(a, s), |s| own(b, s));
    (form * form + if part.has_base() { (2.5 * base).powi(2) } else { 0.0 }).sqrt()
}

/// Доля чужих людей, которые похожи этой частью внешности так же сильно или сильнее. 0.02: так похож только один из пятидесяти.
pub fn strangers_as_alike(part: Part, a: &Person, b: &Person) -> f32 {
    let (looks, between) = (&Crowd::of(main_folk(a)).looks, apart(part, a, b));
    let people = &looks.people;
    let pairs = (1..=4).flat_map(|step| (0..people.len()).map(move |i| (i, (i + step * 7) % people.len())));
    let closer = pairs.clone().filter(|(i, j)| looks.apart(part, |s| people[*i][s as usize], |s| people[*j][s as usize]) <= between).count();
    closer as f32 / pairs.count() as f32
}

/// Что в человеке бросается в глаза с первого взгляда.
pub const SEEN: [Part; 12] = [Part::Face, Part::Eyes, Part::Brows, Part::Nose, Part::Mouth, Part::Ears, Part::SkinTone, Part::EyeColor, Part::HairColor, Part::HairKind, Part::Body, Part::Height];

/// Насколько двое расходятся внешностью в целом. Двое чужих одного народа в среднем около единицы.
pub fn unlike(a: &Person, b: &Person) -> f32 {
    (SEEN.into_iter().map(|part| apart(part, a, b).powi(2)).sum::<f32>() / (2.0 * SEEN.len() as f32)).sqrt()
}

/// Копия гена.
#[derive(Clone, PartialEq, Debug)]
pub struct Allele {
    /// Ползунки этого гена. Копия может заходить за край шкалы: край бывает у лица, а не у гена.
    pub values: Vec<f32>,
    /// От какого народа эта копия: доли, как у `Person::ancestry`.
    pub base: [f32; 3],
    /// Чья она: номер первого владельца в семье.
    pub from: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Genome {
    /// Гены по порядку `LOCI`, у каждого копия от матери и копия от отца.
    pub pairs: Vec<[Allele; 2]>,
    pub pigment: Pigment,
    /// Сломанные гены меланина по видам альбинизма. Болеет тот, у кого сломаны обе копии одного гена.
    pub broken: [[bool; 2]; 3],
    /// Доля облысения, которая лежит на X-хромосоме. У мужчины работает только копия от матери.
    pub bald: [f32; 2],
}

/// Спор за одну копию: который из двух предков передал её ребёнку.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dispute {
    /// Номер гена в `LOCI`.
    pub locus: usize,
    /// Чью копию решали: 0 материнскую, 1 отцовскую.
    pub side: usize,
    /// Первый спорщик это мать этого родителя, второй его отец.
    pub roll: Roll,
    /// Второй бросок проигравшего. Победил, и копия сдвинулась к нему на 5%.
    pub back: Roll,
}

/// Вид черты, который был у предка, но ни одной его копии у родителей уже нет.
pub struct Echo<'a> {
    pub part: Part,
    /// Гены этого предка.
    pub genes: &'a Genome,
    /// Сколько поколений до него от ребёнка: дед 2, прадед 3.
    pub back: usize,
    /// По чьей линии он предок: 0 матери, 1 отца.
    pub side: usize,
}

/// Всё, что один родитель передал ребёнку.
struct Gamete {
    alleles: Vec<Allele>,
    pigment: [u8; pigment::GENES],
    broken: [bool; 3],
    bald: f32,
}

/// Проигравший предок отвоевал свою долю: на столько копия сдвигается к нему (решение владельца, 30.12).
const SHIFT: f32 = 0.05;
/// Мутация при рождении, доля обычного разброса копий. Число не выбрано, а посчитано: проигравший отыгрывается в 64% споров, каждый такой сдвиг
/// стирает 9,5% разнообразия копии, и ровно столько же возвращает мутация, √(0,641 · (1 − 0,95² − 0,05²)). Поэтому народ не беднеет и не
/// расползается. На ползунках это обычно в пределах 5 единиц, как и решил владелец.
const MUTATION: f32 = 0.247;
/// Ген не вымывается из рода совсем. Вид черты, который был у предка, но ни одной его копии у родителей уже нет, всё равно достаётся
/// ребёнку с таким шансом (решение владельца, 02.01.2027). Это столько же, сколько обычным путём доходит через десять поколений: 1/1024.
pub const ECHO: f32 = 0.001;
/// Какую часть разброса облысения даёт X-хромосома: 12% (Пирасту, 2017).
const BALD_X: f32 = 0.35;

impl Genome {
    /// Гены, которые у этого народа могли дать именно такую внешность. `owner`: номер человека в семье, им помечены копии.
    pub fn behind(p: &Person, owner: u32, random: &mut Random) -> Genome {
        let pigment = Pigment::behind(p, |s| {
            let folk = Folk(p.ancestry);
            (folk.mean(s) + folk.sex(s, p.sex), folk.spread(s))
        }, random);
        Genome::with_pigment(p, owner, pigment, random)
    }

    /// Гены человека, которого после рождения изменили руками: у изменённых частей находим копии заново, остальные прежние.
    pub fn mended(&self, born: &Person, now: &Person, owner: u32, random: &mut Random) -> Genome {
        // При другом поле или других предках те же ползунки значат другое: это уже другой человек.
        if born.sex != now.sex || born.ancestry.iter().zip(now.ancestry).any(|(a, b)| (a - b).abs() > 0.002) {
            return Genome::behind(now, owner, random);
        }
        let moved = |s: Slider| (born.get(s) - now.get(s)).abs() > 0.05;
        let painted = pigment::COLORS.into_iter().chain([Slider::Freckles]).any(moved);
        let changed = |part: Part| part.sliders().any(moved) || !born.same_base(now, part)
            || painted && matches!(part, Part::SkinTone | Part::HairColor | Part::EyeColor | Part::Marks);
        let found = if painted { Genome::behind(now, owner, random) } else { Genome::with_pigment(now, owner, self.pigment, random) };
        Genome {
            pairs: LOCI.iter().zip(&self.pairs).zip(found.pairs).map(|((locus, old), new)| if changed(locus.part) { new } else { old.clone() }).collect(),
            pigment: found.pigment,
            broken: if changed(Part::Albinism) { found.broken } else { self.broken },
            bald: if changed(Part::Balding) { found.bald } else { self.bald },
        }
    }

    fn with_pigment(p: &Person, owner: u32, pigment: Pigment, random: &mut Random) -> Genome {
        let male = p.sex == Sex::Male;
        let color = pigment.color();
        let albino = albinism::amount(p) > 0.0;
        let bald_spread = Folk(p.ancestry).spread(Slider::Balding) * BALD_X;
        let bald = [random.bell(0.0, bald_spread), random.bell(0.0, bald_spread)];
        // Что из видимого принадлежит этим генам, без крупных генов цвета и без X-хромосомы.
        let seen = |s: Slider, random: &mut Random| -> f32 {
            if let Some(edge) = threshold(s, albino) {
                let lift = if s == Slider::Freckles { pigment.freckles() } else { 0.0 };
                let v = p.get(s);
                return if v > 0.0 {
                    tail_at((tail(edge - lift) * (1.0 - beyond(s, v))).max(1e-5))
                } else {
                    (0..40).map(|_| random.bell(0.0, 1.0)).find(|x| *x < edge - lift).unwrap_or(edge - lift - 0.1)
                };
            }
            let colored = pigment::COLORS.iter().position(|c| *c == s).map_or(0.0, |k| color[k]);
            p.get(s) - colored - if s == Slider::Balding { if male { bald[0] } else { (bald[0] + bald[1]) / 2.0 } } else { 0.0 }
        };
        let mut pairs: Vec<[Allele; 2]> = Vec::with_capacity(LOCI.len());
        for part in LOCI.chunk_by(|a, b| a.part == b.part) {
            let (share, folk) = (heredity(part[0].part), Folk(p.base(part[0].part)));
            let (noise, count) = (folk.differ(random), if part[0].alone { 2 } else { 8 });
            // Гены стоят ближе к среднему народа, чем внешность: часть яркости дали условия. Поэтому дети ярких родителей чуть обычнее.
            let sliders: Vec<Slider> = part.iter().flat_map(|l| l.sliders.iter().copied()).collect();
            let mut middle = [0.0; COUNT];
            for s in sliders {
                let away = seen(s, random) - folk.mean(s) - folk.sex(s, p.sex);
                middle[s as usize] = folk.mean(s) + share * away + (share * (1.0 - share)).sqrt() * noise[s as usize];
            }
            // Копии расходятся вокруг середины ровно настолько, чтобы у детей разброс остался таким же, как у родителей.
            let mut apart: Vec<[f32; COUNT]> = (0..count).map(|_| folk.differ(random)).collect();
            for s in 0..COUNT {
                let mean = apart.iter().map(|a| a[s]).sum::<f32>() / count as f32;
                apart.iter_mut().for_each(|a| a[s] = (a[s] - mean) * (share * count as f32).sqrt());
            }
            for (g, locus) in part.iter().enumerate() {
                let bases = split(folk.0, random);
                pairs.push(std::array::from_fn(|side| {
                    let own = &apart[if locus.alone { side } else { 2 * g + side }];
                    let home = Folk(bases[side]);
                    let values = locus.sliders.iter().map(|s| if is_kind(*s) { p.get(*s) } else { middle[*s as usize] + own[*s as usize] + home.mean(*s) - folk.mean(*s) }).collect();
                    Allele { values, base: bases[side], from: owner }
                }));
            }
        }
        // Вид, который не виден, у человека свой, а во второй копии может лежать другой.
        for (locus, pair) in LOCI.iter().zip(&mut pairs) {
            for (k, s) in locus.sliders.iter().enumerate().filter(|(_, s)| is_kind(**s)) {
                pair[(random.next() % 2) as usize].values[k] = (p.get(*s) + Folk(p.ancestry).differ(random)[*s as usize]).clamp(0.0, 100.0);
            }
        }
        Genome { pairs, pigment, broken: albinism::genes_behind(p, random), bald }
    }

    /// Какой человек вырастет с этими генами. Условия, в которых он рос, у каждого свои, поэтому и однояйцевые близнецы чуть разные.
    pub fn grow(&self, sex: Sex, age: f32, random: &mut Random) -> Person {
        let mut p = Person { sex, age, ..Default::default() };
        // Основа народа: сколько копий от кого.
        let shares = |part: Option<Part>| -> [f32; 3] {
            let own: Vec<&Allele> = LOCI.iter().zip(&self.pairs).filter(|(l, _)| part.is_none_or(|p| l.part == p)).flat_map(|(_, pair)| pair).collect();
            std::array::from_fn(|k| own.iter().map(|a| a.base[k]).sum::<f32>() / own.len() as f32)
        };
        p.ancestry = shares(None);
        Part::WITH_BASE.into_iter().for_each(|part| p.set_base(part, shares(Some(part))));
        let (mut value, mut count) = ([0.0; COUNT], [0.0; COUNT]);
        for (locus, pair) in LOCI.iter().zip(&self.pairs) {
            for (k, s) in locus.sliders.iter().enumerate() {
                let s = *s as usize;
                if is_kind(Slider::ALL[s]) {
                    // Виден вид одной из копий, какой повезёт.
                    count[s] += 1.0;
                    if random.range(0.0, count[s]) < 1.0 {
                        value[s] = pair[(random.next() % 2) as usize].values[k];
                    }
                } else {
                    value[s] += pair[0].values[k] + pair[1].values[k];
                    count[s] += 2.0;
                }
            }
        }
        let (folk, color) = (Folk(p.ancestry), self.pigment.color());
        let (life, own) = (folk.differ(random), albinism::shown(&self.broken));
        for s in Slider::ALL.into_iter().filter(|s| count[*s as usize] > 0.0) {
            let k = s as usize;
            if is_kind(s) {
                p.set(s, value[k].round());
                continue;
            }
            let luck = (1.0 - heredity(Part::of(s))).sqrt() * life[k];
            let mut v = value[k] / count[k] + luck;
            if let Some(edge) = threshold(s, own.is_some()) {
                let edge = edge - if s == Slider::Freckles { self.pigment.freckles() } else { 0.0 };
                p.set(s, if v > edge { severity(s, (1.0 - tail(v) / tail(edge)).clamp(0.0, 1.0)).round() } else { 0.0 });
                continue;
            }
            if let Some(c) = pigment::COLORS.iter().position(|c| *c == s) {
                v += color[c];
            }
            if s == Slider::Balding {
                v += if sex == Sex::Male { self.bald[0] } else { (self.bald[0] + self.bald[1]) / 2.0 };
            }
            p.set(s, (v + folk.sex(s, sex)).round());
        }
        if p.get(Slider::SkinTone) < 72.0 {
            p.set(Slider::Freckles, 0.0);                                       // на смуглой коже веснушек не видно
        }
        albinism::show(&mut p, own, random);
        // Асимметрия и места пятен у каждого свои.
        for s in Part::Asymmetry.sliders() {
            let v = match s {
                Slider::MolePlace | Slider::VitiligoPlace | Slider::SquintEye => random.range(0.0, 100.0),
                Slider::AsymSag => random.bell(50.0, 22.0).clamp(30.0, 70.0),
                _ => random.bell(50.0, 3.5),
            };
            p.set(s, v.round());
        }
        p
    }

    /// Что родитель передаёт ребёнку. За каждую копию спорят его мать и его отец: `elders` это их удача.
    fn give(&self, sex: Sex, elders: [i32; 2], random: &mut Random, mut log: impl FnMut(Dispute)) -> Gamete {
        let side = |random: &mut Random| !luck::duel(elders[0], elders[1], random).won as usize;
        let alleles = LOCI.iter().zip(&self.pairs).enumerate().map(|(number, (locus, pair))| {
            let roll = luck::duel(elders[0], elders[1], random);
            let won = !roll.won as usize;
            let (mut a, b) = (pair[won].clone(), &pair[1 - won]);
            let back = luck::comeback(elders[1 - won], elders[won], random);
            log(Dispute { locus: number, side: (sex == Sex::Male) as usize, roll, back });
            let shifted = back.won;
            let folk = Folk(a.base);
            for (k, s) in locus.sliders.iter().enumerate().filter(|(_, s)| !is_kind(**s)) {
                if shifted {
                    a.values[k] += SHIFT * (b.values[k] - a.values[k]);
                }
                let wide = folk.spread(*s) * (heredity(locus.part) * if locus.alone { 2.0 } else { 8.0 }).sqrt();
                a.values[k] += random.bell(0.0, MUTATION * wide);
            }
            a
        }).collect();
        Gamete {
            alleles,
            pigment: std::array::from_fn(|g| self.pigment.0[g][side(random)]),
            broken: std::array::from_fn(|g| self.broken[g][side(random)]),
            // Отец отдаёт дочери ту единственную копию, что получил от матери. Сыну он даёт Y-хромосому, там этого гена нет.
            bald: self.bald[if sex == Sex::Male { 0 } else { side(random) }],
        }
    }

    /// Геном ребёнка. `mothers` и `fathers`: удача матери и отца каждого из родителей.
    pub fn child(mother: &Genome, mothers: [i32; 2], father: &Genome, fathers: [i32; 2], random: &mut Random) -> Genome {
        Genome::child_with(mother, mothers, father, fathers, &[], random, |_| {})
    }

    /// То же, но ещё смотрим на род: `lost` это виды, которые в нём были и ни в одной копии родителей не остались. Каждый спор предков
    /// попадает в `log`.
    pub fn child_with(mother: &Genome, mothers: [i32; 2], father: &Genome, fathers: [i32; 2], lost: &[Echo], random: &mut Random, mut log: impl FnMut(Dispute)) -> Genome {
        let (m, f) = (mother.give(Sex::Female, mothers, random, &mut log), father.give(Sex::Male, fathers, random, &mut log));
        let mut genome = Genome {
            pairs: m.alleles.into_iter().zip(f.alleles).map(|(a, b)| [a, b]).collect(),
            pigment: Pigment(std::array::from_fn(|g| [m.pigment[g], f.pigment[g]])),
            broken: std::array::from_fn(|g| [m.broken[g], f.broken[g]]),
            bald: [m.bald, f.bald],
        };
        for echo in lost {
            if random.range(0.0, 1.0) < ECHO {
                genome.recall(echo, random);
            }
        }
        genome
    }

    /// Древний ген доходит через весь род и по дороге перемешивается: после n поколений от него остаётся кусок в n раз короче, остальное
    /// в нём от предков противоположной линии. Поэтому у двух белых ребёнок не станет чёрным, но может выйти смуглым.
    fn recall(&mut self, echo: &Echo, random: &mut Random) {
        let (pure, copy) = (1.0 / echo.back.max(1) as f32, (random.next() % 2) as usize);
        for ((locus, pair), old) in LOCI.iter().zip(&mut self.pairs).zip(&echo.genes.pairs).filter(|((l, _), _)| l.part == echo.part) {
            let (old, other) = (&old[copy], pair[1 - echo.side].clone());
            pair[echo.side] = Allele {
                values: locus.sliders.iter().zip(old.values.iter().zip(&other.values)).map(|(s, (a, b))| {
                    if is_kind(*s) { if random.range(0.0, 1.0) < pure { *a } else { *b } } else { b + pure * (a - b) }
                }).collect(),
                base: std::array::from_fn(|k| other.base[k] + pure * (old.base[k] - other.base[k])),
                from: old.from,
            };
        }
        // Крупные гены цвета не смешиваются: каждый либо уцелел в этом куске, либо нет.
        if matches!(echo.part, Part::SkinTone | Part::HairColor | Part::EyeColor) {
            for (own, old) in self.pigment.0.iter_mut().zip(echo.genes.pigment.0) {
                if random.range(0.0, 1.0) < pure {
                    own[echo.side] = old[copy];
                }
            }
        }
        if echo.part == Part::Balding {
            self.bald[echo.side] += pure * (echo.genes.bald[copy] - self.bald[echo.side]);
        }
    }
}

/// Какие ползунки лепит каждый ген, для файла: новая версия программы по этому списку прочтёт семью, сохранённую старой.
pub fn layout() -> Vec<String> {
    LOCI.iter().map(|l| l.sliders.iter().map(|s| s.info().id).collect::<Vec<_>>().join(" ")).collect()
}

/// Число в двух байтах с точностью 0,02. Копии заходят за края шкалы, поэтому запас до 655.
fn two_bytes(v: f32) -> [u8; 2] {
    ((v * 50.0).round().clamp(-32768.0, 32767.0) as i16).to_le_bytes()
}

impl Genome {
    /// Гены короткой строкой: около двух с половиной килобайт на человека.
    pub fn pack(&self) -> String {
        let mut out: Vec<u8> = vec![];
        for a in self.pairs.iter().flatten() {
            out.extend([a.base[0], a.base[1]].map(|v| (v * 240.0).round() as u8));
            out.extend((a.from as u16).to_le_bytes());
            a.values.iter().for_each(|v| out.extend(two_bytes(*v)));
        }
        self.bald.iter().for_each(|v| out.extend(two_bytes(*v)));
        out.extend(self.broken.iter().flatten().map(|b| *b as u8));
        out.extend(self.pigment.0.iter().flatten());
        URL_SAFE_NO_PAD.encode(out)
    }

    /// Читает гены, записанные с таким `layout`. Если с тех пор появились новые ползунки, их копии находим по внешности `p`.
    /// None: строка испорчена.
    pub fn unpack(text: &str, old: &[String], p: &Person, owner: u32) -> Option<Genome> {
        let bytes = URL_SAFE_NO_PAD.decode(text).ok()?;
        let mut rest = bytes.as_slice();
        let mut take = |count: usize| -> Option<&[u8]> { let (head, tail) = rest.split_at_checked(count)?; rest = tail; Some(head) };
        let number = |b: &[u8]| i16::from_le_bytes([b[0], b[1]]) as f32 / 50.0;
        let same = old.len() == LOCI.len() && old.iter().zip(layout()).all(|(a, b)| *a == b);
        let mut pairs: Vec<[Allele; 2]> = if same { Vec::with_capacity(LOCI.len()) } else { Genome::behind(p, owner, &mut Random::new(owner as u64)).pairs };
        let mut seen: Vec<(Part, usize)> = vec![];
        for ids in old {
            let sliders: Vec<Option<Slider>> = ids.split(' ').map(Slider::from_id).collect();
            let mut pair = [const { None }; 2];
            for copy in &mut pair {
                let head = take(4)?;
                let [a, b] = [head[0], head[1]].map(|v| v as f32 / 240.0);
                let from = u16::from_le_bytes([head[2], head[3]]) as u32;
                *copy = Some(Allele { base: [a, b, (1.0 - a - b).max(0.0)], from, values: take(2 * sliders.len())?.chunks_exact(2).map(number).collect() });
            }
            let [Some(a), Some(b)] = pair else { return None };
            if same {
                pairs.push([a, b]);
                continue;
            }
            // Тот же ген в новой версии: та же часть и тот же номер. Ползунок мог перейти к соседнему гену.
            let Some(part) = sliders.iter().flatten().next().map(|s| Part::of(*s)) else { continue };
            let index = seen.iter().filter(|s| s.0 == part).count();
            seen.push((part, index));
            for (side, old) in [a, b].into_iter().enumerate() {
                for (locus, pair) in LOCI.iter().zip(&mut pairs).filter(|(l, _)| l.part == part) {
                    if locus.index == index {
                        (pair[side].base, pair[side].from) = (old.base, old.from);
                    }
                    for (s, v) in sliders.iter().zip(&old.values).filter_map(|(s, v)| Some((((*s)?), v))) {
                        if let Some(k) = locus.sliders.iter().position(|x| *x == s).filter(|_| locus.alone || locus.index == index) {
                            pair[side].values[k] = *v;
                        }
                    }
                }
            }
        }
        let bald = [number(take(2)?), number(take(2)?)];
        let broken = take(6)?.iter().map(|b| *b > 0).collect::<Vec<_>>();
        let pigment = take(2 * pigment::GENES)?.to_vec();
        Some(Genome { pairs, bald, broken: std::array::from_fn(|k| [broken[2 * k], broken[2 * k + 1]]), pigment: Pigment(std::array::from_fn(|k| [pigment[2 * k].min(2), pigment[2 * k + 1].min(2)])) })
    }
}

/// Делит доли народов между двумя копиями: у метиса одна копия несёт примесь целиком, а во второй её нет.
fn split(shares: [f32; 3], random: &mut Random) -> [[f32; 3]; 2] {
    let Some(least) = (0..3).filter(|k| shares[*k] > 0.01).min_by(|a, b| shares[*a].total_cmp(&shares[*b])).filter(|k| shares[*k] < 0.99) else { return [shares; 2] };
    let m = shares[least];
    let away: [f32; 3] = std::array::from_fn(|k| if k == least { m } else { -m * shares[k] / (1.0 - m) });
    let pair = [std::array::from_fn(|k| (shares[k] + away[k]).max(0.0)), std::array::from_fn(|k| (shares[k] - away[k]).max(0.0))];
    if random.next() % 2 == 0 { pair } else { [pair[1], pair[0]] }
}

/// Находится ли ползунок в генах: по нему видно, что передаётся детям.
pub fn inherited(s: Slider) -> bool {
    s.info().group != Group::Asymmetry && LOCI.iter().any(|l| l.sliders.contains(&s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::peoples::PEOPLES;

    const LEVEL: [i32; 2] = [luck::USUAL; 2];

    struct One(Person, Genome);

    fn pure(index: usize) -> [f32; 3] {
        std::array::from_fn(|k| (k == index) as u8 as f32)
    }

    fn settlers(count: usize, ancestry: [f32; 3], random: &mut Random) -> Vec<One> {
        (0..count).map(|i| { let p = random.settler(ancestry); let g = Genome::behind(&p, i as u32, random); One(p, g) }).collect()
    }

    fn born(m: &One, f: &One, random: &mut Random) -> One {
        let genes = Genome::child(&m.1, LEVEL, &f.1, LEVEL, random);
        One(genes.grow(*random.pick(&[Sex::Female, Sex::Male]), 30.0, random), genes)
    }

    /// Новое поколение, пары случайные.
    fn next(old: &[One], random: &mut Random) -> (Vec<One>, Vec<(usize, usize)>) {
        let by = |sex: Sex| -> Vec<usize> { (0..old.len()).filter(|i| old[*i].0.sex == sex).collect() };
        let (women, men) = (by(Sex::Female), by(Sex::Male));
        let pairs: Vec<(usize, usize)> = old.iter().map(|_| (*random.pick(&women), *random.pick(&men))).collect();
        (pairs.iter().map(|(m, f)| born(&old[*m], &old[*f], random)).collect(), pairs)
    }

    fn stats(of: &[One], s: Slider) -> (f32, f32) {
        let n = of.len() as f32;
        let mean = of.iter().map(|o| o.0.get(s)).sum::<f32>() / n;
        (mean, (of.iter().map(|o| (o.0.get(s) - mean).powi(2)).sum::<f32>() / n).sqrt())
    }

    fn share(of: &[One], test: impl Fn(&Person) -> bool) -> f32 {
        of.iter().filter(|o| test(&o.0)).count() as f32 / of.len() as f32
    }

    const WATCHED: [Slider; 12] = [Slider::NoseBridge, Slider::NoseWidth, Slider::NoseTip, Slider::EyeTilt, Slider::JawWidth, Slider::Cheekbones, Slider::LipFullness, Slider::BrowThickness, Slider::Height, Slider::Shoulders,
        Slider::SkinTone, Slider::HairDark];

    #[test]
    fn every_inherited_slider_has_its_gene() {
        for part in Part::ALL.into_iter().filter(|p| *p != Part::Albinism) {
            let genes: Vec<&Locus> = LOCI.iter().filter(|l| l.part == part).collect();
            assert_eq!(genes.len(), 4, "{part:?}");
            for s in part.sliders() {
                let count = genes.iter().filter(|l| l.sliders.contains(&s)).count();
                assert_eq!(count, if genes[0].alone { 1 } else { 4 }, "{s:?}");
            }
            assert!(genes.iter().flat_map(|l| &l.sliders).all(|s| Part::of(*s) == part), "{part:?}");
        }
    }

    /// Главное: черты не вымываются и народ не расползается, хотя ни одно число под это не подогнано.
    #[test]
    fn a_people_stays_itself_for_thirty_generations() {
        std::thread::scope(|scope| {
            for people in &PEOPLES {
                scope.spawn(move || {
                    let mut random = Random::new(21 + people.index as u64);
                    let first = settlers(1800, pure(people.index), &mut random);
                    let mut now = next(&first, &mut random).0;
                    for _ in 1..30 {
                        now = next(&now, &mut random).0;
                    }
                    for s in WATCHED {
                        let ((m0, d0), (m1, d1)) = (stats(&first, s), stats(&now, s));
                        assert!((m0 - m1).abs() < 0.45 * d0.max(6.0), "{}, {s:?}: среднее {m0:.0} → {m1:.0}", people.name);
                        assert!((0.75..1.30).contains(&(d1 / d0)) || d0 < 5.0, "{}, {s:?}: разброс {d0:.1} → {d1:.1}", people.name);
                    }
                    if people.index == 2 {
                        let red = share(&now, |p| p.get(Slider::HairRed) > 60.0);
                        let blue = (share(&first, |p| p.get(Slider::EyeDark) < 35.0), share(&now, |p| p.get(Slider::EyeDark) < 35.0));
                        assert!((0.02..0.10).contains(&red), "рыжих {red:.3}");
                        assert!((blue.0 - blue.1).abs() < 0.16, "голубоглазых {blue:?}");
                    }
                });
            }
        });
    }

    #[test]
    fn children_take_after_their_parents_as_far_as_genes_decide() {
        let mut random = Random::new(8);
        let old = settlers(3000, pure(2), &mut random);
        let (kids, pairs) = next(&old, &mut random);
        for s in [Slider::NoseBridge, Slider::EyeTilt, Slider::LipFullness, Slider::JawWidth, Slider::Height] {
            let mean = |of: &[One], sex: Sex| { let v: Vec<f32> = of.iter().filter(|o| o.0.sex == sex).map(|o| o.0.get(s)).collect(); v.iter().sum::<f32>() / v.len() as f32 };
            let (women, men, girls, boys) = (mean(&old, Sex::Female), mean(&old, Sex::Male), mean(&kids, Sex::Female), mean(&kids, Sex::Male));
            let (mut up, mut down) = (0.0, 0.0);
            for (kid, (m, f)) in kids.iter().zip(&pairs) {
                let middle = (old[*m].0.get(s) - women + old[*f].0.get(s) - men) / 2.0;
                up += middle * (kid.0.get(s) - if kid.0.sex == Sex::Male { boys } else { girls });
                down += middle * middle;
            }
            let expected = heredity(Part::of(s));
            assert!((up / down - expected).abs() < 0.09, "{s:?}: дети повторяют родителей на {:.2}, а гены решают {expected}", up / down);
        }
    }

    #[test]
    fn red_hair_hides_in_dark_haired_families() {
        let mut random = Random::new(9);
        let all = settlers(1500, pure(2), &mut random);
        let red = |o: &One| o.0.get(Slider::HairRed) > 60.0;
        let copies = |o: &One, kind: u8| o.1.pigment.0[3].iter().filter(|c| **c == kind).count();
        let first = |sex: Sex, test: &dyn Fn(&One) -> bool| all.iter().find(|o| o.0.sex == sex && test(o)).expect("такой человек есть");
        let share = |m: &One, f: &One, random: &mut Random| (0..600).filter(|_| red(&born(m, f, random))).count() as f32 / 600.0;
        let carrier = |o: &One| !red(o) && copies(o, 2) == 1 && copies(o, 0) == 1;
        let clean = |o: &One| copies(o, 0) == 2;
        let quarter = share(first(Sex::Female, &carrier), first(Sex::Male, &carrier), &mut random);
        assert!((0.19..0.32).contains(&quarter), "у двух носителей рыжих детей {quarter:.2}");
        let (reds, none) = (share(first(Sex::Female, &|o| red(o) && copies(o, 2) == 2), first(Sex::Male, &|o| red(o) && copies(o, 2) == 2), &mut random), share(first(Sex::Female, &carrier), first(Sex::Male, &clean), &mut random));
        assert!(reds > 0.85 && none < 0.02, "у двух рыжих {reds:.2}, без второй копии {none:.2}");
        let carriers = all.iter().filter(|o| carrier(o)).count() as f32 / 1500.0;
        assert!((0.15..0.40).contains(&carriers), "скрытая рыжая копия у {carriers:.2}");
    }

    #[test]
    fn grandchildren_of_a_mixed_couple_differ_more_than_their_parents() {
        let mut random = Random::new(10);
        let (africans, europeans) = (settlers(300, pure(0), &mut random), settlers(300, pure(2), &mut random));
        let pick = |of: &[One], sex: Sex, random: &mut Random| loop { let k = (random.next() % of.len() as u64) as usize; if of[k].0.sex == sex { return k; } };
        let children: Vec<One> = (0..600).map(|_| { let (m, f) = (pick(&africans, Sex::Female, &mut random), pick(&europeans, Sex::Male, &mut random)); born(&africans[m], &europeans[f], &mut random) }).collect();
        let grandchildren = next(&children, &mut random).0;
        let ((m1, d1), (m2, d2)) = (stats(&children, Slider::SkinTone), stats(&grandchildren, Slider::SkinTone));
        assert!((38.0..64.0).contains(&m1) && (m1 - m2).abs() < 5.0, "дети посередине: {m1:.0}, внуки {m2:.0}");
        assert!(d2 > d1 * 1.25, "внуки разнообразнее: {d1:.1} → {d2:.1}");
        // Кроме тех немногих, у кого черта вернулась к шаблону одного из родов.
        let even = children.iter().filter(|o| (o.0.ancestry[0] - 0.5).abs() < 0.005).count();
        assert!(even > 520 && children.iter().all(|o| (o.0.ancestry[0] - 0.5).abs() < 0.07), "у детей предки поровну: {even} из 600");
        let (low, high) = grandchildren.iter().fold((1.0f32, 0.0f32), |(a, b), o| (a.min(o.0.ancestry[0]), b.max(o.0.ancestry[0])));
        assert!(low < 0.43 && high > 0.57, "а у внуков доли свои, в жизни они гуляют на 3–4%: от {low:.2} до {high:.2}");
    }

    /// Предок-африканец в роду двух белых: чёрным их ребёнок не станет, но может выйти смуглым, и тем слабее, чем дальше предок.
    #[test]
    fn an_ancient_gene_comes_back_weakened() {
        let mut random = Random::new(31);
        let (african, pale) = (settlers(20, pure(0), &mut random), settlers(60, pure(2), &mut random));
        let tone = |back: usize, random: &mut Random| {
            let kids: Vec<f32> = (0..1200).map(|i| {
                let (m, f) = (&pale[i % 30], &pale[30 + (i / 30) % 30]);
                let mut genes = Genome::child(&m.1, LEVEL, &f.1, LEVEL, random);
                if back > 0 {
                    genes.recall(&Echo { part: Part::SkinTone, genes: &african[i % 20].1, back, side: i % 2 }, random);
                }
                genes.grow(Sex::Female, 30.0, random).get(Slider::SkinTone)
            }).collect();
            kids.iter().sum::<f32>() / kids.len() as f32
        };
        let (usual, black) = (tone(0, &mut random), african.iter().map(|o| o.0.get(Slider::SkinTone)).sum::<f32>() / 20.0);
        let darker = [2, 3, 4, 8].map(|back| (usual - tone(back, &mut random)) / (usual - black));
        println!("обычный тон {usual:.0}, у предка {black:.0}; ребёнок темнее на долю пути {darker:?}");
        assert!(darker[0] < 0.40 && darker[0] > 0.10, "внук чёрного деда у двух белых: {darker:?}");
        assert!(darker[0] > darker[1] && darker[1] > darker[2] && darker[2] > darker[3] && darker[3] > 0.0, "{darker:?}");
    }

    /// Ген не пропадает из рода совсем: вид, которого у родителей уже нет, приходит не реже одного раза на тысячу.
    #[test]
    fn a_lost_kind_still_comes_once_in_a_thousand() {
        let mut random = Random::new(32);
        let people = settlers(6, pure(2), &mut random);
        let lost = [Part::Nose, Part::Eyes, Part::Face].map(|part| Echo { part, genes: &people[5].1, back: 4, side: 0 });
        let count = 60_000;
        let came = (0..count).filter(|_| {
            let child = Genome::child_with(&people[0].1, LEVEL, &people[1].1, LEVEL, &lost, &mut random, |_| {});
            child.pairs.iter().flatten().any(|a| a.from == people[5].1.pairs[0][0].from)
        }).count();
        let share = came as f32 / count as f32 / lost.len() as f32;
        assert!((0.0008..0.0012).contains(&share), "древний ген приходит с шансом {:.3}%", share * 100.0);
    }

    #[test]
    fn an_albino_needs_the_same_broken_gene_from_both() {
        let mut random = Random::new(11);
        let p = Person { ancestry: pure(0), ..Default::default() };
        let genes = |broken: [[bool; 2]; 3], random: &mut Random| One(p.clone(), Genome { broken, ..Genome::behind(&p, 0, random) });
        let (none, one, both) = ([false; 2], [true, false], [true; 2]);
        let share = |m: &One, f: &One, random: &mut Random| (0..800).filter(|_| born(m, f, random).0.get(Slider::Albinism) > 0.0).count() as f32 / 800.0;
        let (a, b) = (genes([none, one, none], &mut random), genes([none, one, none], &mut random));
        assert!((0.20..0.30).contains(&share(&a, &b, &mut random)), "у двух носителей болен каждый четвёртый");
        let (white, golden) = (genes([both, none, none], &mut random), genes([none, both, none], &mut random));
        assert_eq!(share(&white, &golden, &mut random), 0.0, "у альбиносов с разными поломками дети обычные");
        assert_eq!(share(&white, &genes([both, none, none], &mut random), &mut random), 1.0);
    }

    #[test]
    fn vitiligo_runs_in_families_as_often_as_in_life() {
        let mut random = Random::new(12);
        let (mut kids, mut sick) = (0, 0);
        let well = settlers(200, pure(2), &mut random);
        while kids < 6000 {
            let mut p = random.settler(pure(2));
            p.set(Slider::Vitiligo, 20.0);
            p.sex = Sex::Female;
            let mother = One(p.clone(), Genome::behind(&p, 0, &mut random));
            let father = random.pick(&well);
            for _ in 0..6 {
                kids += 1;
                sick += (born(&mother, father, &mut random).0.get(Slider::Vitiligo) > 0.0) as usize;
            }
        }
        let share = sick as f32 / kids as f32;
        assert!((0.025..0.080).contains(&share), "у больной матери больны {:.1}% детей, в жизни около 6%", share * 100.0);
    }
}
