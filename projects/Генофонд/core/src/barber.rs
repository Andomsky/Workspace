//! Причёски, бороды и усы: что бывает, кто это носит и как часто. Линии прядей лежат в данных
//! модели под теми же именами, их рисует `инструменты/модель/hair.py`.
//!
//! Причёски средневековые и разложены по трём народам. Современные стрижки лежат на своей полке:
//! их можно выбрать руками, но случайным людям они не достаются.

use crate::person::{Person, Sex};
use crate::random::Random;
use crate::sliders::Slider;
use crate::{Balding, growth};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shelf {
    /// Подходит всем: щетина, ёжик, бритая голова.
    Common,
    Europe,
    Asia,
    Africa,
    Modern,
}

impl Shelf {
    pub const ALL: [Shelf; 5] = [Shelf::Common, Shelf::Europe, Shelf::Asia, Shelf::Africa, Shelf::Modern];

    pub fn name(self) -> &'static str {
        match self {
            Shelf::Common => "Для всех",
            Shelf::Europe => "Европа",
            Shelf::Asia => "Азия",
            Shelf::Africa => "Африка",
            Shelf::Modern => "Современные",
        }
    }

    /// Полка народа, к которому человек ближе всего.
    pub fn of(p: &Person) -> Shelf {
        let main = (0..3).max_by(|a, b| p.ancestry[*a].total_cmp(&p.ancestry[*b])).unwrap_or(2);
        [Shelf::Africa, Shelf::Asia, Shelf::Europe][main]
    }
}

/// Причёска: имя в данных, название, полка, частота у мужчин и у женщин, у каких народов
/// встречается (негроиды, монголоиды, европеоиды), с какого и до какого завитка, только ли у взрослых.
pub struct Hairstyle {
    pub id: &'static str,
    pub name: &'static str,
    pub shelf: Shelf,
    pub men: f32,
    pub women: f32,
    pub folk: [f32; 3],
    pub curl: (f32, f32),
    pub grown: bool,
}

/// Борода или усы: имя в данных, название, полка и частота у трёх народов.
pub struct Whiskers {
    pub id: &'static str,
    pub name: &'static str,
    pub shelf: Shelf,
    pub folk: [f32; 3],
    /// Борода, в которой усы уже есть: отдельные усы к ней не выбирают.
    pub with_moustache: bool,
}

const EU: [f32; 3] = [0.0, 0.0, 1.0];
const AS: [f32; 3] = [0.0, 1.0, 0.0];
const AF: [f32; 3] = [1.0, 0.0, 0.0];

const fn style(id: &'static str, name: &'static str, shelf: Shelf, often: (f32, f32), folk: [f32; 3], curl: (f32, f32)) -> Hairstyle {
    Hairstyle { id, name, shelf, men: often.0, women: often.1, folk, curl, grown: false }
}

/// То же, но детям такую причёску не делают.
const fn grown(id: &'static str, name: &'static str, shelf: Shelf, often: (f32, f32), folk: [f32; 3], curl: (f32, f32)) -> Hairstyle {
    Hairstyle { id, name, shelf, men: often.0, women: often.1, folk, curl, grown: true }
}

/// Прямые волосы, прямые и волнистые, любые кроме тугих кудрей, волна, кудри, тугие кудри.
const STRAIGHT: (f32, f32) = (0.0, 45.0);
const SMOOTH: (f32, f32) = (0.0, 56.0);
const LOOSE: (f32, f32) = (0.0, 64.0);
const WAVE: (f32, f32) = (22.0, 62.0);
const CURLS: (f32, f32) = (42.0, 88.0);
const COILS: (f32, f32) = (62.0, 100.0);
const ANY: (f32, f32) = (0.0, 100.0);

use Shelf::{Africa, Asia, Common, Europe, Modern};

pub const HAIRSTYLES: [Hairstyle; 77] = [
    style("bald", "Без волос", Common, (0.20, 0.01), [2.5, 1.0, 1.0], ANY),
    // --- Европа ---
    style("buzz", "Ёжик", Common, (0.9, 0.04), [1.6, 0.4, 1.0], ANY),
    style("crop", "Короткая", Europe, (2.4, 0.12), [0.2, 0.30, 1.0], LOOSE),
    style("caesar", "Цезарь", Europe, (1.2, 0.0), EU, SMOOTH),
    style("bowl", "Под горшок", Europe, (1.6, 0.05), [0.0, 0.25, 1.0], STRAIGHT),
    style("norman", "Норманнская", Europe, (0.9, 0.0), EU, STRAIGHT),
    style("page", "Паж", Europe, (1.3, 0.3), EU, STRAIGHT),
    style("rolled", "С завитыми концами", Europe, (1.0, 0.6), EU, SMOOTH),
    style("shoulder", "До плеч", Europe, (1.5, 0.8), [0.0, 0.20, 1.0], SMOOTH),
    style("wavy", "Волны", Europe, (0.8, 1.2), EU, WAVE),
    style("backlong", "Назад до плеч", Europe, (1.0, 0.4), [0.0, 0.20, 1.0], SMOOTH),
    style("scruffy", "Неряшливая", Europe, (1.2, 0.15), [0.0, 0.40, 1.0], LOOSE),
    grown("monk", "Тонзура", Europe, (0.12, 0.0), EU, LOOSE),
    style("viking", "Косы у висков", Europe, (0.7, 0.1), EU, SMOOTH),
    style("northbraid", "Северная коса", Europe, (0.35, 0.05), EU, SMOOTH),
    grown("oseledets", "Оселедец", Europe, (0.12, 0.0), EU, LOOSE),
    style("curly", "Кудри", Europe, (1.0, 0.9), EU, CURLS),
    style("longcurls", "Длинные кудри", Europe, (0.4, 1.5), EU, CURLS),
    style("long", "Длинные", Europe, (0.7, 1.8), [0.0, 0.45, 1.0], STRAIGHT),
    style("longwavy", "Длинные волны", Europe, (0.3, 1.8), EU, WAVE),
    style("halfup", "Полухвост", Europe, (0.5, 1.3), [0.0, 0.45, 1.0], SMOOTH),
    style("halfbraid", "Распущенные с косой", Europe, (0.10, 1.4), EU, SMOOTH),
    style("braid", "Коса", Europe, (0.08, 1.9), [0.0, 0.25, 1.0], LOOSE),
    style("twobraids", "Две косы", Europe, (0.0, 1.6), [0.0, 0.35, 1.0], LOOSE),
    style("sidebraid", "Коса на плече", Europe, (0.0, 1.2), [0.0, 0.20, 1.0], LOOSE),
    style("crownbraid", "Коса венцом", Europe, (0.0, 1.1), EU, LOOSE),
    style("ramshorns", "Рожки над ушами", Europe, (0.0, 0.7), EU, LOOSE),
    style("templebraids", "Косы у лица", Europe, (0.0, 0.8), EU, LOOSE),
    style("looped", "Косы петлями", Europe, (0.0, 0.7), EU, LOOSE),
    style("bun", "Пучок", Europe, (0.0, 1.0), [0.3, 0.25, 1.0], ANY),
    style("lowbun", "Низкий пучок", Europe, (0.02, 1.2), [0.3, 0.55, 1.0], ANY),
    style("lowpony", "Низкий хвост", Europe, (0.7, 0.8), [0.0, 0.50, 1.0], LOOSE),
    // --- Азия ---
    style("topknot", "Пучок на макушке", Asia, (3.0, 0.15), AS, LOOSE),
    style("topknotloose", "Пучок и распущенные", Asia, (1.4, 0.5), AS, SMOOTH),
    style("highpony", "Высокий хвост", Asia, (1.0, 0.7), AS, LOOSE),
    grown("chonmage", "Тёммагэ", Asia, (0.5, 0.0), AS, LOOSE),
    style("kidan", "Киданьская", Asia, (0.3, 0.0), AS, LOOSE),
    style("mongol", "Монгольская", Asia, (0.8, 0.0), AS, LOOSE),
    style("queue", "Коса чжурчжэней", Asia, (0.6, 0.0), AS, LOOSE),
    style("doublebun", "Два пучка", Asia, (0.0, 1.0), AS, LOOSE),
    style("hime", "Химэ", Asia, (0.05, 1.3), AS, STRAIGHT),
    grown("tangbun", "Высокая причёска Тан", Asia, (0.0, 1.3), AS, LOOSE),
    grown("cloudloops", "Облачные петли", Asia, (0.0, 0.5), AS, LOOSE),
    grown("sidefall", "Упавший узел", Asia, (0.0, 1.0), AS, LOOSE),
    grown("conch", "Раковина", Asia, (0.0, 0.9), AS, LOOSE),
    style("wreath", "Венец из кос", Asia, (0.0, 0.8), AS, LOOSE),
    style("maidenbraid", "Девичья коса", Asia, (0.0, 1.2), AS, LOOSE),
    // --- Африка ---
    style("shortcurls", "Короткие кудри", Africa, (1.4, 0.5), [1.0, 0.0, 0.8], CURLS),
    style("shortafro", "Короткое афро", Africa, (2.6, 1.2), AF, COILS),
    style("afro", "Афро", Africa, (0.9, 1.4), AF, COILS),
    style("crest", "Гребень", Africa, (0.5, 0.4), AF, COILS),
    style("tufts", "Островки", Africa, (0.4, 0.15), AF, COILS),
    style("amasunzu", "Полумесяцы", Africa, (0.35, 0.35), AF, COILS),
    style("puffs", "Два шара", Africa, (0.0, 1.1), AF, COILS),
    style("cornrows", "Косички по голове", Africa, (0.9, 1.3), AF, COILS),
    style("suku", "Косички к макушке", Africa, (0.0, 1.2), AF, COILS),
    style("fulani", "Косы фульбе", Africa, (0.1, 1.0), AF, COILS),
    style("knots", "Узелки", Africa, (0.1, 0.9), AF, COILS),
    style("boxbraids", "Афрокосы", Africa, (0.3, 1.5), AF, COILS),
    style("locs", "Дреды", Africa, (0.9, 0.6), AF, COILS),
    style("longlocs", "Длинные дреды", Africa, (0.5, 0.6), AF, COILS),
    grown("warrior", "Косы воина", Africa, (0.7, 0.02), AF, COILS),
    // --- Современные: частота здесь только говорит, кому стрижка подходит ---
    style("undercut", "Выбритые виски", Modern, (1.0, 0.2), [0.0; 3], LOOSE),
    style("side", "Набок", Modern, (1.0, 0.2), [0.0; 3], LOOSE),
    style("quiff", "Кок", Modern, (1.0, 0.0), [0.0; 3], LOOSE),
    style("spiky", "Торчком", Modern, (1.0, 0.2), [0.0; 3], LOOSE),
    style("messy", "Растрёпанные", Modern, (1.0, 0.5), [0.0; 3], LOOSE),
    style("back", "Назад", Modern, (1.0, 0.2), [0.0; 3], LOOSE),
    style("pixie", "Пикси", Modern, (0.0, 1.0), [0.0; 3], LOOSE),
    style("mohawk", "Ирокез", Modern, (1.0, 0.2), [0.0; 3], LOOSE),
    style("fringe", "С чёлкой", Modern, (0.5, 1.0), [0.0; 3], SMOOTH),
    style("bob", "Каре", Modern, (0.0, 1.0), [0.0; 3], SMOOTH),
    style("bobfringe", "Каре с чёлкой", Modern, (0.0, 1.0), [0.0; 3], SMOOTH),
    style("longfringe", "Длинные с чёлкой", Modern, (0.0, 1.0), [0.0; 3], SMOOTH),
    style("longside", "Длинные набок", Modern, (0.0, 1.0), [0.0; 3], SMOOTH),
    style("ponytail", "Хвост", Modern, (0.2, 1.0), [0.0; 3], LOOSE),
    style("highbun", "Высокий пучок", Modern, (0.1, 1.0), [0.0; 3], ANY),
];

const fn hair(id: &'static str, name: &'static str, shelf: Shelf, folk: [f32; 3]) -> Whiskers {
    Whiskers { id, name, shelf, folk, with_moustache: false }
}

const fn whole(id: &'static str, name: &'static str, shelf: Shelf, folk: [f32; 3]) -> Whiskers {
    Whiskers { id, name, shelf, folk, with_moustache: true }
}

/// Бороды. Густая борода у восточных азиатов почти не растёт, зато жидкую там носили ухоженной:
/// разделяли на три или пять прядей, расчёсывали и берегли.
pub const BEARDS: [Whiskers; 29] = [
    hair("none", "Нет", Common, [0.0; 3]),
    hair("stubble", "Щетина", Common, [2.0, 1.2, 2.4]),
    hair("short", "Короткая", Common, [1.0, 0.30, 2.4]),
    hair("boxed", "Подстриженная", Europe, [0.8, 0.10, 2.0]),
    hair("medium", "Средняя", Europe, [0.3, 0.03, 1.8]),
    hair("full", "Окладистая", Europe, [0.1, 0.0, 1.5]),
    hair("spade", "Лопатой", Europe, [0.0, 0.0, 0.5]),
    hair("long", "Длинная", Europe, [0.0, 0.0, 0.5]),
    hair("forked", "Раздвоенная", Europe, [0.0, 0.0, 0.35]),
    hair("wedge", "Клином", Europe, [0.05, 0.05, 0.7]),
    hair("curled", "Завитая", Europe, [0.05, 0.0, 0.35]),
    hair("braided", "Заплетённая", Europe, [0.0, 0.0, 0.25]),
    hair("twinbraids", "Две косицы", Europe, [0.0, 0.0, 0.2]),
    hair("goatee", "Эспаньолка", Europe, [0.7, 0.10, 0.4]),
    whole("circle", "Вокруг рта", Europe, [1.0, 0.10, 0.6]),
    whole("vandyke", "Острая с усами", Europe, [0.1, 0.10, 0.4]),
    hair("chinstrap", "По краю челюсти", Europe, [1.0, 0.0, 0.35]),
    hair("sideburns", "Бакенбарды", Europe, [0.2, 0.0, 0.3]),
    hair("goat", "Козлиная", Asia, [0.0, 1.2, 0.0]),
    hair("tuft", "Кисточка под губой", Asia, [0.0, 0.9, 0.0]),
    hair("scholar", "Бородка учёного", Asia, [0.0, 1.0, 0.0]),
    whole("threelocks", "Три пряди", Asia, [0.0, 0.9, 0.0]),
    whole("fivelocks", "Пять прядей", Asia, [0.0, 0.5, 0.0]),
    whole("silk", "Шёлковая", Asia, [0.0, 0.25, 0.0]),
    hair("wisp", "Редкая прядь", Asia, [0.0, 0.5, 0.0]),
    hair("coily", "Курчавая", Africa, [2.4, 0.0, 0.0]),
    hair("elder", "Старейшины", Africa, [0.6, 0.0, 0.0]),
    hair("twists", "Скрутки", Africa, [0.4, 0.0, 0.0]),
    hair("chinbraid", "Косица на подбородке", Africa, [0.35, 0.0, 0.0]),
];

pub const MOUSTACHES: [Whiskers; 11] = [
    hair("none", "Нет", Common, [0.0; 3]),
    hair("moustache", "Обычные", Common, [1.0, 0.8, 2.4]),
    hair("trimmed", "Подстриженные", Common, [2.0, 0.8, 1.2]),
    hair("walrus", "Моржовые", Europe, [0.05, 0.0, 0.6]),
    hair("handlebar", "Закрученные", Europe, [0.0, 0.0, 0.3]),
    hair("saxon", "Саксонские", Europe, [0.0, 0.0, 0.5]),
    hair("kozak", "Казацкие", Europe, [0.0, 0.0, 0.3]),
    hair("pencil", "Тонкая полоска", Africa, [0.6, 0.1, 0.05]),
    hair("bazi", "Восьмёркой", Asia, [0.0, 2.0, 0.0]),
    hair("wings", "Крылышки", Asia, [0.0, 1.0, 0.0]),
    hair("dragon", "Усы дракона", Asia, [0.0, 0.5, 0.0]),
];

pub fn hairstyle(id: &str) -> Option<&'static Hairstyle> {
    HAIRSTYLES.iter().find(|s| s.id == id)
}

pub fn beard(id: &str) -> Option<&'static Whiskers> {
    BEARDS.iter().find(|b| b.id == id)
}

/// Какие причёски делают детям. Обычно все, кроме явно взрослых (`grown`): тонзуры, тёммагэ, высоких
/// причёсок замужних. Это правило мира, а не человека, и его можно настроить.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ChildHair {
    /// До какого возраста действует.
    pub until: f32,
    /// Что настроили руками: имя причёски и можно ли её детям.
    changed: BTreeMap<String, bool>,
}

impl Default for ChildHair {
    fn default() -> Self {
        ChildHair { until: 15.0, changed: BTreeMap::new() }
    }
}

impl ChildHair {
    pub fn allows(&self, id: &str) -> bool {
        self.changed.get(id).copied().unwrap_or_else(|| hairstyle(id).is_none_or(|s| !s.grown))
    }

    pub fn set(&mut self, id: &str, allowed: bool) {
        self.changed.remove(id);
        if self.allows(id) != allowed {
            self.changed.insert(id.into(), allowed);
        }
    }

    /// Причёска вместо запрещённой: первая разрешённая из простых. Если запретили все, остаётся ёжик.
    fn instead(&self, p: &Person) -> &'static str {
        let coils = p.get(Slider::HairCurl) > 62.0;
        let simple: &[&'static str] = match (p.sex, coils) {
            (Sex::Male, false) => &["crop", "bowl", "scruffy", "shoulder"],
            (Sex::Male, true) => &["shortafro", "shortcurls", "afro"],
            (Sex::Female, false) => &["twobraids", "braid", "long", "shoulder", "crop"],
            (Sex::Female, true) => &["puffs", "cornrows", "shortafro"],
        };
        simple.iter().find(|id| self.allows(id)).copied().unwrap_or("buzz")
    }

    /// Причёска, которая видна у человека: ребёнку взрослую не делают.
    pub fn shown<'a>(&self, p: &'a Person) -> &'a str {
        if p.age < self.until && !self.allows(&p.hairstyle) { self.instead(p) } else { &p.hairstyle }
    }
}

/// Есть ли у этой бороды свои усы: тогда отдельные выбрать нельзя.
pub fn beard_has_moustache(id: &str) -> bool {
    beard(id).is_some_and(|b| b.with_moustache)
}

/// Как часто мужчина вообще носит бороду или усы, как часто это одни усы, как часто к бороде без
/// своих усов отпущены и усы, и насколько волосы на лице густые. Негроиды, монголоиды, европеоиды.
const BEARDED: [f32; 3] = [0.46, 0.24, 0.52];
const ONLY_MOUSTACHE: [f32; 3] = [0.16, 0.42, 0.16];
const BOTH: [f32; 3] = [0.75, 0.80, 0.85];
const DENSITY: [f32; 3] = [55.0, 34.0, 60.0];

/// Причёска, борода и усы по полу, народу, возрасту и завитку волос: афро не бывает у прямых,
/// а паж у тугих кудрей. Современных стрижек здесь нет.
pub fn groom(p: &mut Person, random: &mut Random) {
    let (curl, male) = (p.get(Slider::HairCurl), p.sex == Sex::Male);
    let by_people = |of: [f32; 3]| of.iter().zip(p.ancestry).map(|(v, a)| v * a).sum::<f32>();
    let children = ChildHair::default();
    // Лысеющие чаще стригутся коротко, а не собирают хвост из того, что осталось.
    let bare = Balding::of(p).bare();
    let fits: Vec<(&str, f32)> = HAIRSTYLES.iter()
        .filter(|s| s.shelf != Shelf::Modern && curl >= s.curl.0 && curl <= s.curl.1 && (p.age >= children.until || children.allows(s.id)))
        .map(|s| (s.id, (if male { s.men } else { s.women }) * by_people(s.folk) * if ["bald", "buzz", "crop", "shortafro"].contains(&s.id) { 1.0 + 3.0 * bare } else { 1.0 - 0.6 * bare }))
        .collect();
    let (chance, only, both, density) = (by_people(BEARDED), by_people(ONLY_MOUSTACHE), by_people(BOTH), by_people(DENSITY));
    let list = |all: &[Whiskers]| -> Vec<(&'static str, f32)> { all.iter().map(|w| (w.id, by_people(w.folk))).collect() };
    let (beards, moustaches) = (list(&BEARDS), list(&MOUSTACHES));
    p.hairstyle = weighted(&fits, random).into();
    p.set(Slider::BeardDensity, random.bell(density, 13.0).round());
    // Брились не каждый день: чаще прошло два-три дня, изредка неделя.
    p.unshaven = if male { (random.range(0.0, 1.0).powi(2) * 7.0).round() } else { 0.0 };
    // Сами по себе брови у всех одной природы. Подправляют их только женщины, и то через одну; мужчине это можно выбрать в редакторе
    // (владелец, 02.01.2027: «ведь это генетика, а не мейкап»).
    p.trimmed_brows = !male && p.age >= growth::TRIMMED && random.next() % 2 == 0;
    if male && p.age >= growth::BEARD && random.range(0.0, 1.0) < chance * (0.55 + 0.45 * ((p.age - 18.0) / 12.0).clamp(0.0, 1.0)) {
        if random.range(0.0, 1.0) < only {
            p.moustache = weighted(&moustaches, random).into();
            return;
        }
        p.beard = weighted(&beards, random).into();
        if p.beard != "stubble" && !beard_has_moustache(&p.beard) && random.range(0.0, 1.0) < both {
            p.moustache = weighted(&moustaches, random).into();
        }
    }
}

fn weighted<'a>(options: &[(&'a str, f32)], random: &mut Random) -> &'a str {
    let mut dice = random.range(0.0, options.iter().map(|o| o.1).sum());
    options.iter().find(|o| { dice -= o.1; dice <= 0.0 }).unwrap_or(&options[0]).0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crowd(ancestry: [f32; 3], seed: u64) -> Vec<Person> {
        let mut random = Random::new(seed);
        (0..3000).map(|_| random.settler(ancestry)).collect()
    }

    fn share(all: &[&Person], fits: impl Fn(&Person) -> bool) -> f32 {
        all.iter().filter(|p| fits(p)).count() as f32 / all.len().max(1) as f32
    }

    #[test]
    fn every_name_is_used_once() {
        use std::collections::HashSet;
        let hair: HashSet<&str> = HAIRSTYLES.iter().flat_map(|s| [s.id, s.name]).collect();
        assert_eq!(hair.len(), HAIRSTYLES.len() * 2);
        for list in [&BEARDS[..], &MOUSTACHES[..]] {
            let names: HashSet<&str> = list.iter().flat_map(|w| [w.id, w.name]).collect();
            assert_eq!(names.len(), list.len() * 2);
        }
        assert!(HAIRSTYLES.iter().all(|s| s.men + s.women > 0.0 && s.curl.0 < s.curl.1));
    }

    #[test]
    fn each_people_wears_its_own_hair_and_nobody_a_modern_cut() {
        for (ancestry, own, share_) in [([1.0, 0.0, 0.0], Shelf::Africa, 0.80), ([0.0, 1.0, 0.0], Shelf::Asia, 0.62), ([0.0, 0.0, 1.0], Shelf::Europe, 0.85)] {
            let people = crowd(ancestry, 9);
            let all: Vec<&Person> = people.iter().collect();
            let shelf = |p: &Person| hairstyle(&p.hairstyle).expect("причёска из списка").shelf;
            assert_eq!(share(&all, |p| shelf(p) == Shelf::Modern), 0.0);
            let near = share(&all, |p| shelf(p) == own);
            assert!(near > share_, "{own:?}: свои причёски у {:.0}%", near * 100.0);
            let used = HAIRSTYLES.iter().filter(|s| s.shelf == own && all.iter().any(|p| p.hairstyle == s.id)).count();
            assert_eq!(used, HAIRSTYLES.iter().filter(|s| s.shelf == own).count(), "{own:?}: какой-то причёски ни у кого нет");
        }
    }

    #[test]
    fn beards_suit_the_people() {
        let of = |ancestry| { let mut all = crowd(ancestry, 11); all.retain(|p| p.sex == Sex::Male); all };
        let (african, asian, european) = (of([1.0, 0.0, 0.0]), of([0.0, 1.0, 0.0]), of([0.0, 0.0, 1.0]));
        let thick = |p: &Person| ["short", "boxed", "medium", "full", "spade", "long", "forked", "wedge", "curled", "braided", "chinstrap", "coily"].contains(&p.beard.as_str());
        let any = |p: &Person| p.beard != "none" || p.moustache != "none";
        let count = |all: &[Person], fits: &dyn Fn(&Person) -> bool| share(&all.iter().collect::<Vec<_>>(), fits);
        assert!(count(&asian, &thick) < 0.02, "густых бород у восточных азиатов {:.1}%", count(&asian, &thick) * 100.0);
        assert!(count(&european, &thick) > 0.22 && count(&african, &thick) > 0.15);
        for (all, want) in [(&african, 0.40), (&asian, 0.21), (&european, 0.45)] {
            assert!((count(all, &any) - want).abs() < 0.05, "с бородой или усами {:.2}, ждали {want}", count(all, &any));
        }
        for p in african.iter().chain(&asian).chain(&european) {
            assert!(!beard_has_moustache(&p.beard) || p.moustache == "none", "{}: усов двое", p.beard);
        }
    }

    #[test]
    fn hair_for_children_can_be_changed_and_saved() {
        let mut rules = ChildHair::default();
        assert!(!rules.allows("monk") && rules.allows("northbraid") && rules.allows("braid"));
        let boy = Person { sex: Sex::Male, age: 9.0, hairstyle: "monk".into(), ..Default::default() };
        assert_eq!((rules.shown(&boy), rules.shown(&Person { age: 30.0, ..boy.clone() })), ("crop", "monk"));
        rules.set("monk", true);
        rules.set("crop", false);
        assert_eq!((rules.shown(&boy), rules.shown(&Person { hairstyle: "crop".into(), ..boy.clone() })), ("monk", "bowl"));
        let copy: ChildHair = serde_json::from_str(&serde_json::to_string(&rules).unwrap()).unwrap();
        assert_eq!(copy, rules);
        rules.set("monk", false);
        rules.set("crop", true);
        assert_eq!(rules, ChildHair::default(), "вернули как было, исключений не осталось");
        HAIRSTYLES.iter().for_each(|s| rules.set(s.id, false));
        assert_eq!(rules.shown(&boy), "buzz");
    }

    #[test]
    fn women_have_no_beards_and_children_no_grown_up_hair() {
        let mut random = Random::new(5);
        for seed in 0..3000 {
            let mut p = random.settler([0.0, (seed % 2) as f32, 1.0 - (seed % 2) as f32]);
            assert!(p.sex == Sex::Male || (p.beard == "none" && p.moustache == "none"));
            (p.age, p.beard, p.moustache) = (9.0, "none".into(), "none".into());
            groom(&mut p, &mut random);
            assert!(!hairstyle(&p.hairstyle).unwrap().grown && p.beard == "none" && p.moustache == "none", "{}", p.hairstyle);
        }
    }

    /// Сколько мужчин заметно лысеет в каждом возрасте. Числа из KNOWLEDGE.md: у европейцев около
    /// 30% к сорока и 50% к шестидесяти, в Китае 13, 21 и 32%.
    #[test]
    fn men_go_bald_as_often_as_they_do_in_life() {
        for (ancestry, known) in [([0.0, 0.0, 1.0], [(35.0, 0.30), (55.0, 0.52)]), ([0.0, 1.0, 0.0], [(35.0, 0.13), (55.0, 0.32)])] {
            let mut people = crowd(ancestry, 3);
            people.retain(|p| p.sex == Sex::Male);
            for (age, want) in known {
                people.iter_mut().for_each(|p| p.age = age);
                let bald = share(&people.iter().collect::<Vec<_>>(), |p| Balding::of(p).bare() > 0.0);
                assert!((bald - want).abs() < 0.07, "в {age}: {:.0}% вместо {:.0}%", bald * 100.0, want * 100.0);
            }
        }
    }
}
