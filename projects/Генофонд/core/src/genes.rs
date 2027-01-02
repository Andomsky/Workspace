//! Библиотека генов. Ген: именованный набор ползунков одной части внешности вместе с её основой.

use crate::parts::Part;
use crate::person::Person;
use crate::sliders::{Role, Slider};
use crate::training;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Gene {
    pub name: String,
    #[serde(alias = "group")]
    pub part: Part,
    /// Значения ползунков части. Чего нет в списке, то обычное.
    pub values: BTreeMap<String, f32>,
    /// Основа народа: доли african, east_asian, european. Без неё ген лёг бы поверх чужой основы
    /// и выглядел бы у каждого по-разному. None: оставить человеку его собственную.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<[f32; 3]>,
}

impl Gene {
    /// Снимает ген с персонажа: ползунки части и её основу.
    pub fn capture(person: &Person, part: Part, name: &str) -> Gene {
        let values = part
            .sliders()
            .filter(|s| (person.get(*s) - s.info().default).abs() > 0.5)
            .map(|s| (s.info().id.to_string(), person.get(s).round()))
            .collect();
        Gene { name: name.trim().to_string(), part, values, base: part.has_base().then(|| person.base(part)) }
    }

    fn value(&self, slider: Slider) -> f32 {
        self.values.get(slider.info().id).copied().unwrap_or(slider.info().default)
    }

    /// Даёт персонажу этот ген: выставляет все ползунки части и её основу.
    pub fn apply(&self, person: &mut Person) {
        for s in self.part.sliders() {
            person.set(s, self.value(s));
        }
        if let Some(base) = self.base {
            person.set_base(self.part, base);
        }
    }

    /// Совпадает ли черта персонажа с этим геном.
    pub fn matches(&self, person: &Person) -> bool {
        let own = person.base(self.part);
        self.part.sliders().all(|s| (person.get(s) - self.value(s)).abs() < 0.6)
            && self.base.is_none_or(|b| b.iter().zip(own).all(|(a, c)| (a - c).abs() < 0.02))
    }
}

/// На какой готовый шаблон больше всего похожа эта часть внешности. Шаблоны чужих народов не берём: у метиса годятся оба своих.
pub fn nearest(p: &Person, part: Part) -> &'static Gene {
    let base = p.base(part);
    let far = |g: &Gene| part.sliders().map(|s| if s.info().role == Role::Main { 1.0 } else { 0.3 } * (p.get(s) - g.value(s)).powi(2)).sum::<f32>();
    let own = |g: &&Gene| g.part == part && g.base.is_none_or(|b| b.iter().zip(base).map(|(x, y)| x * y).sum::<f32>() > 0.24);
    builtin().iter().filter(own).min_by(|a, b| far(a).total_cmp(&far(b))).or_else(|| builtin().iter().find(|g| g.part == part)).expect("у части есть шаблоны")
}

/// Номер вида этой части внешности. Там, где виды названы, это самый похожий шаблон. У тона кожи, роста и подобного видов с именами нет,
/// поэтому вид это ступень: их пять по 20 единиц, столько нужно, чтобы отличие было заметно.
pub fn kind(p: &Person, part: Part) -> u16 {
    if builtin().iter().any(|g| g.part == part) {
        let own = nearest(p, part);
        return builtin().iter().position(|g| std::ptr::eq(g, own)).expect("шаблон из списка") as u16;
    }
    let main = part.sliders().filter(|s| s.info().role == Role::Main).count();
    let steps = part.sliders().filter(|s| main == 0 || s.info().role == Role::Main).take(6);
    steps.fold(0, |code, s| code * 5 + (p.get(s) / 20.0).clamp(0.0, 4.0) as u16)
}

/// Гены, которые создал пользователь. Встроенные гены лежат отдельно и не удаляются.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(from = "Stored")]
pub struct Library {
    pub genes: Vec<Gene>,
    /// По каким правилам записаны числа, см. `Stored`.
    version: u8,
}

const VERSION: u8 = 1;

impl Default for Library {
    fn default() -> Self {
        Library { genes: vec![], version: VERSION }
    }
}

/// Библиотека из файла. До версии 1 ползунки наклона глаз и складки века стояли наоборот, а внутренний
/// уголок был перепутан с внешним: переворачиваем числа, и ген выглядит как прежде.
#[derive(Deserialize)]
struct Stored {
    genes: Vec<Gene>,
    #[serde(default)]
    version: u8,
}

impl From<Stored> for Library {
    fn from(mut stored: Stored) -> Library {
        if stored.version < 1 {
            for gene in stored.genes.iter_mut().filter(|g| g.part == Part::Eyes) {
                let id = |s: Slider| s.info().id;
                for s in [Slider::EyeTilt, Slider::LidAngle] {
                    if let Some(v) = gene.values.get_mut(id(s)) {
                        *v = 100.0 - *v;
                    }
                }
                let (inner, outer) = (gene.values.remove(id(Slider::EyeInnerCorner)), gene.values.remove(id(Slider::EyeOuterCorner)));
                gene.values.extend(outer.map(|v| (id(Slider::EyeInnerCorner).into(), v)));
                gene.values.extend(inner.map(|v| (id(Slider::EyeOuterCorner).into(), v)));
            }
        }
        Library { genes: stored.genes, version: VERSION }
    }
}

impl Library {
    /// Добавляет ген. Ген с тем же именем у той же части заменяется.
    pub fn add(&mut self, gene: Gene) {
        match self.genes.iter_mut().find(|g| g.part == gene.part && g.name == gene.name) {
            Some(old) => *old = gene,
            None => self.genes.push(gene),
        }
    }

    pub fn remove(&mut self, part: Part, name: &str) {
        self.genes.retain(|g| g.part != part || g.name != name);
    }

    pub fn of(&self, part: Part) -> impl Iterator<Item = &Gene> {
        self.genes.iter().filter(move |g| g.part == part)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("библиотека состоит из простых значений")
    }

    /// Добавляет гены из файла. Возвращает, сколько их было.
    pub fn import(&mut self, json: &str) -> Result<usize, String> {
        let other: Library = serde_json::from_str(json).map_err(|e| format!("Это не библиотека генов: {e}"))?;
        let count = other.genes.len();
        other.genes.into_iter().for_each(|g| self.add(g));
        Ok(count)
    }
}

const AFRICAN: Option<[f32; 3]> = Some([1.0, 0.0, 0.0]);
const EAST_ASIAN: Option<[f32; 3]> = Some([0.0, 1.0, 0.0]);
const EUROPEAN: Option<[f32; 3]> = Some([0.0, 0.0, 1.0]);

/// Встроенные гены, с которых можно начать. Где черта типична для народа, указана и основа.
pub fn builtin() -> &'static [Gene] {
    static ALL: LazyLock<Vec<Gene>> = LazyLock::new(templates);
    &ALL
}

fn templates() -> Vec<Gene> {
    let gene = |part, name: &str, base, values: &[(Slider, f32)]| Gene {
        name: name.into(),
        part,
        base,
        values: values.iter().map(|(s, v)| (s.info().id.to_string(), *v)).collect(),
    };
    use Part::*;
    use Slider::*;
    let loads = training::KINDS.iter().map(|k| gene(Training, k.name, None, &training::PLACES.into_iter().zip(k.places).filter(|(_, v)| *v != 50.0).collect::<Vec<_>>()));
    let mut all: Vec<Gene> = loads.collect();
    all.extend([
        gene(Face, "Овальное", None, &[(FaceOval, 66.0), (ChinShape, 45.0), (FaceTriangle, 54.0)]),
        gene(Face, "Мягкое", None, &[(CheekVolume, 60.0), (FaceOval, 63.0), (JawWidth, 41.0), (ChinForward, 47.0)]),
        gene(Face, "Круглое", None, &[(FaceLength, 36.0), (CheekVolume, 64.0), (ChinShape, 50.0), (FaceOval, 62.0)]),
        gene(Face, "Сердцем", None, &[(ChinShape, 27.0), (JawWidth, 34.0), (Cheekbones, 61.0), (ForeheadHeight, 55.0)]),
        gene(Face, "Скуластое", None, &[(Cheekbones, 73.0), (CheekVolume, 40.0), (JawWidth, 47.0), (ChinShape, 42.0)]),
        gene(Face, "Вытянутое", None, &[(FaceLength, 67.0), (HeadWidth, 44.0), (CheekVolume, 44.0)]),
        gene(Face, "Квадратное", None, &[(JawWidth, 68.0), (ChinShape, 65.0), (FaceOval, 36.0)]),
        gene(Face, "Волевое", None, &[(ChinForward, 63.0), (JawWidth, 64.0), (ChinCleft, 68.0), (Cheekbones, 58.0)]),
        gene(Eyes, "Миндалевидные", None, &[(EyeTilt, 60.0), (EyeOpen, 48.0), (EyeSize, 56.0), (Eyelid, 52.0)]),
        gene(Eyes, "Большие", None, &[(EyeSize, 71.0), (EyeOpen, 56.0), (Eyelid, 43.0)]),
        gene(Eyes, "Круглые", None, &[(EyeSize, 60.0), (EyeOpen, 66.0), (Eyelid, 38.0), (EyeTilt, 47.0)]),
        gene(Eyes, "Кошачьи", None, &[(EyeTilt, 73.0), (EyeOuterCorner, 60.0), (Eyelid, 54.0)]),
        gene(Eyes, "Мечтательные", None, &[(EyeTilt, 31.0), (EyeOuterCorner, 44.0), (Eyelid, 60.0), (EyeSize, 56.0)]),
        gene(Eyes, "Глубоко посаженные", EUROPEAN, &[(EyeDepth, 33.0), (Eyelid, 63.0), (EyeSize, 49.0)]),
        gene(Eyes, "С нависшим веком", None, &[(Eyelid, 74.0), (EyeOpen, 46.0)]),
        gene(Eyes, "С внутренней складкой", EAST_ASIAN, &[(Epicanthus, 84.0), (Eyelid, 68.0), (EyeTilt, 57.0)]),
        gene(Eyes, "С лёгкой складкой", EAST_ASIAN, &[(Epicanthus, 66.0), (Eyelid, 48.0), (EyeSize, 57.0), (EyeTilt, 55.0)]),
        gene(Brows, "Мягкие", None, &[(BrowAngle, 45.0), (BrowCurve, 58.0), (BrowThickness, 47.0)]),
        gene(Brows, "Прямые", None, &[(BrowCurve, 28.0), (BrowThickness, 53.0)]),
        gene(Brows, "Дугой", None, &[(BrowCurve, 71.0), (BrowHeight, 56.0), (BrowThickness, 42.0)]),
        gene(Brows, "Густые", None, &[(BrowThickness, 73.0), (BrowHeight, 46.0), (BrowSpacing, 46.0)]),
        gene(Brows, "Тонкие", None, &[(BrowThickness, 27.0), (BrowCurve, 60.0)]),
        gene(Brows, "Высокие", None, &[(BrowHeight, 74.0), (BrowCurve, 60.0), (BrowAngle, 46.0)]),
        gene(Brows, "Низкие", None, &[(BrowHeight, 28.0), (BrowCurve, 38.0), (BrowThickness, 58.0)]),
        gene(Brows, "Хмурые", None, &[(BrowAngle, 72.0), (BrowHeight, 34.0), (BrowRidge, 63.0), (BrowThickness, 60.0)]),
        gene(Nose, "Прямой", EUROPEAN, &[(NoseBridge, 52.0), (NoseGreek, 57.0), (NoseWidth, 45.0), (NoseForward, 43.0), (NoseLength, 48.0)]),
        gene(Nose, "Точёный", EUROPEAN, &[(NoseWidth, 38.0), (NoseTipWidth, 38.0), (NoseVolume, 38.0), (NoseTip, 58.0), (NoseLength, 43.0), (NoseForward, 40.0)]),
        gene(Nose, "Курносый", EUROPEAN, &[(NoseBridge, 34.0), (NoseTip, 69.0), (NoseLength, 39.0), (NoseForward, 43.0)]),
        gene(Nose, "Римский", EUROPEAN, &[(NoseBridge, 69.0), (NoseLength, 58.0), (NoseTip, 42.0)]),
        gene(Nose, "Орлиный", EUROPEAN, &[(NoseBridge, 79.0), (NoseTip, 31.0), (NoseLength, 64.0), (NoseWidth, 44.0)]),
        gene(Nose, "Картошкой", EUROPEAN, &[(NoseVolume, 66.0), (NoseTipWidth, 66.0), (NoseWidth, 58.0), (NoseTip, 54.0)]),
        gene(Nose, "Мягкий", AFRICAN, &[(NoseWidth, 45.0), (NoseVolume, 45.0), (NoseTip, 56.0)]),
        gene(Nose, "Широкий", AFRICAN, &[(NoseWidth, 60.0), (Nostrils, 56.0), (NoseBridgeWidth, 56.0)]),
        gene(Nose, "Узкий с высокой спинкой", AFRICAN, &[(NoseWidth, 31.0), (NoseBridge, 58.0), (NoseLength, 56.0)]),
        gene(Nose, "Тонкий", EAST_ASIAN, &[(NoseBridge, 57.0), (NoseWidth, 41.0), (NoseLength, 52.0)]),
        gene(Nose, "Пуговка", EAST_ASIAN, &[(NoseLength, 38.0), (NoseTip, 61.0), (NoseVolume, 52.0)]),
        gene(Nose, "Плоский", EAST_ASIAN, &[(NoseBridge, 37.0), (NoseDepth, 42.0), (NoseWidth, 57.0)]),
        gene(Mouth, "Ровные губы", None, &[(LipShape, 36.0), (LipLine, 42.0)]),
        gene(Mouth, "Плавная дуга", None, &[(LipShape, 10.0), (LipEnds, 62.0), (LipFullness, 54.0)]),
        gene(Mouth, "Полные губы", None, &[(LipFullness, 71.0), (LipEnds, 62.0), (LipShape, 56.0)]),
        gene(Mouth, "Тонкие губы", None, &[(LipFullness, 27.0), (MouthWidth, 53.0), (LipEnds, 45.0)]),
        gene(Mouth, "Строгие", None, &[(LipsOut, 28.0), (LipFullness, 37.0), (LipLine, 15.0), (LipShape, 28.0)]),
        gene(Mouth, "Бантиком", None, &[(LipShape, 78.0), (MouthWidth, 35.0), (LipFullness, 60.0), (LipEnds, 32.0), (UpperLipMiddle, 38.0)]),
        gene(Mouth, "Сердечком", None, &[(LipShape, 90.0), (BowWidth, 70.0), (LipEnds, 24.0), (UpperLip, 64.0)]),
        gene(Mouth, "Волнистые", None, &[(LipLine, 86.0), (UpperLipMiddle, 24.0), (LipShape, 66.0)]),
        gene(Mouth, "Полная нижняя", None, &[(UpperLip, 27.0), (LowerLip, 74.0), (LipSplit, 30.0)]),
        gene(Mouth, "Полная верхняя", None, &[(UpperLip, 76.0), (LowerLip, 37.0), (LipShape, 60.0)]),
        gene(Mouth, "С ложбинкой", None, &[(LipSplit, 88.0), (LowerLip, 64.0), (LipEnds, 62.0)]),
        gene(Mouth, "Пухлые вперёд", None, &[(LipsOut, 78.0), (LipFullness, 65.0), (MouthWidth, 42.0)]),
        gene(Mouth, "Маленький рот", None, &[(MouthWidth, 28.0), (LipFullness, 62.0), (LipEnds, 70.0)]),
        gene(Mouth, "Широкий рот", None, &[(MouthWidth, 71.0), (LipEnds, 57.0), (LipLine, 57.0)]),
        gene(Mouth, "Широкий и тонкий", None, &[(MouthWidth, 67.0), (LipFullness, 25.0), (LipLine, 62.0)]),
        gene(Mouth, "Уголки вниз", None, &[(MouthCorners, 27.0), (LipEnds, 42.0), (LipFullness, 46.0)]),
        gene(Mouth, "Уголки вверх", None, &[(MouthCorners, 70.0), (LipShape, 56.0)]),
        gene(Ears, "Обычные", None, &[]),
        gene(Ears, "Маленькие", None, &[(EarSize, 32.0), (EarOut, 40.0)]),
        gene(Ears, "Большие", None, &[(EarSize, 76.0), (EarOut, 50.0)]),
        gene(Ears, "Прижатые", None, &[(EarOut, 24.0), (EarSize, 46.0)]),
        gene(Ears, "Торчком", None, &[(EarOut, 73.0), (EarSize, 56.0)]),
        gene(Ears, "С крупной мочкой", None, &[(EarLobe, 70.0), (EarSize, 56.0)]),
        // Телосложение по костям: какие оси различий бывают на самом деле, см. KNOWLEDGE.md, «Скелет».
        gene(Body, "Обычное", None, &[]),
        gene(Body, "Узкогрудое", None, &[(ChestWidth, 16.0), (ChestDepth, 32.0), (TorsoVshape, 74.0), (ShoulderSlope, 72.0), (NeckLength, 66.0), (BoneThick, 34.0), (Shoulders, 38.0), (LegLength, 60.0)]),
        gene(Body, "Широкогрудое", None, &[(ChestWidth, 86.0), (ChestDepth, 74.0), (TorsoVshape, 28.0), (NeckLength, 34.0), (NeckWidth, 64.0), (Shoulders, 60.0), (LegLength, 40.0), (TorsoLength, 38.0)]),
        gene(Body, "Широкоплечее", None, &[(Shoulders, 86.0), (ChestWidth, 64.0), (TorsoVshape, 76.0), (Hips, 38.0), (ShoulderSlope, 36.0)]),
        gene(Body, "Широкобёдрое", None, &[(Hips, 86.0), (Shoulders, 38.0), (LegLength, 44.0), (TorsoVshape, 60.0), (Waist, 42.0)]),
        gene(Body, "Длинноногое", None, &[(LegLength, 86.0), (Forearm, 70.0), (ArmLength, 62.0), (HandSize, 60.0), (FootSize, 60.0), (NeckLength, 60.0)]),
        gene(Body, "Коротконогое", None, &[(LegLength, 15.0), (Forearm, 32.0), (ArmLength, 40.0), (HandSize, 42.0), (NeckLength, 42.0), (ChestDepth, 58.0)]),
        gene(Body, "Коренастое", None, &[(Shoulders, 66.0), (ChestWidth, 72.0), (Hips, 62.0), (NeckLength, 28.0), (NeckWidth, 66.0), (LegLength, 32.0), (BoneThick, 76.0)]),
        gene(Body, "Статное", None, &[(LegLength, 68.0), (NeckLength, 64.0), (Shoulders, 64.0), (ShoulderSlope, 30.0), (ChestDepth, 60.0), (Waist, 40.0), (BackCurve, 58.0)]),
        gene(Body, "Тонкокостное", None, &[(BoneThick, 12.0), (HandSize, 38.0), (FootSize, 40.0), (NeckWidth, 32.0), (Shoulders, 42.0), (ChestWidth, 42.0)]),
        gene(Body, "Ширококостное", None, &[(BoneThick, 90.0), (HandSize, 66.0), (FootSize, 64.0), (NeckWidth, 64.0), (Shoulders, 60.0), (Hips, 56.0)]),
        gene(Body, "Хрупкое", None, &[(BoneThick, 20.0), (Shoulders, 22.0), (ChestWidth, 26.0), (Hips, 40.0), (NeckWidth, 32.0), (HandSize, 34.0), (ShoulderSlope, 62.0)]),
        // Изящество даёт длинное узкое туловище и худоба, а плечи почти не опущены, только мягче (владелец, 29.12). Взрослым.
        gene(Body, "Изящное", None, &[(TorsoLength, 72.0), (Waist, 20.0), (ChestWidth, 33.0), (ChestDepth, 36.0), (Hips, 46.0), (Shoulders, 40.0), (ShoulderSlope, 53.0), (BoneThick, 26.0), (NeckWidth, 28.0), (NeckLength, 58.0), (SexLook, 28.0)]),
        gene(Part::Height, "Низкий", None, &[(Slider::Height, 27.0)]),
        gene(Part::Height, "Средний", None, &[]),
        gene(Part::Height, "Высокий", None, &[(Slider::Height, 75.0)]),
        gene(Part::Posture, "Прямая спина", None, &[(Slider::Stoop, 10.0)]),
        gene(Part::Posture, "Обычная", None, &[]),
        gene(Part::Posture, "Сутулая", None, &[(Slider::Stoop, 75.0)]),
        gene(Part::Posture, "С горбом", None, &[(Slider::Stoop, 97.0)]),
        gene(FatPlace, "Равномерно", None, &[]),
        gene(FatPlace, "Яблоко", None, &[(Sides, 88.0), (Belly, 68.0), (Thighs, 28.0), (Buttocks, 30.0), (Limbs, 40.0), (FaceFat, 62.0)]),
        gene(FatPlace, "Пивной живот", None, &[(Belly, 96.0), (Sides, 42.0), (Thighs, 18.0), (Buttocks, 16.0), (Limbs, 22.0)]),
        gene(FatPlace, "Груша", None, &[(Thighs, 92.0), (Buttocks, 82.0), (Belly, 20.0), (Sides, 26.0), (Limbs, 54.0), (FaceFat, 36.0)]),
        gene(FatPlace, "Щекастый", None, &[(FaceFat, 94.0), (Belly, 56.0)]),
        gene(FatPlace, "Крупные ягодицы", None, &[(Buttocks, 99.0), (Thighs, 66.0), (Belly, 30.0)]),
        gene(FatPlace, "Липедема", None, &[(Limbs, 97.0), (Thighs, 94.0), (Buttocks, 66.0), (Belly, 26.0), (Sides, 26.0), (FaceFat, 30.0)]),
        gene(Part::Breast, "Маленькая", None, &[(Slider::Breast, 14.0)]),
        gene(Part::Breast, "Средняя", None, &[]),
        gene(Part::Breast, "Большая", None, &[(Slider::Breast, 86.0)]),
        gene(Metabolism, "Смешанный", None, &[]),
        gene(Metabolism, "Эктоморф", None, &[(FatGain, 16.0), (MuscleGain, 24.0)]),
        gene(Metabolism, "Мезоморф", None, &[(FatGain, 44.0), (MuscleGain, 88.0)]),
        gene(Metabolism, "Эндоморф", None, &[(FatGain, 86.0), (MuscleGain, 56.0)]),
        gene(Obesity, "Нет", None, &[]),
        gene(Obesity, "Есть", None, &[(ObesityRisk, 55.0)]),
        gene(Obesity, "Сильная", None, &[(ObesityRisk, 95.0)]),
        gene(HairKind, "Прямые", None, &[(HairCurl, 4.0)]),
        gene(HairKind, "Волнистые", None, &[(HairCurl, 42.0), (HairVolume, 60.0)]),
        gene(HairKind, "Тугие кудри", None, &[(HairCurl, 92.0), (HairVolume, 72.0)]),
        gene(HairKind, "Жидкие", None, &[(HairCurl, 12.0), (HairVolume, 16.0)]),
        gene(Beard, "Густая борода", None, &[(BeardDensity, 92.0)]),
        gene(Beard, "Редкая борода", None, &[(BeardDensity, 18.0)]),
        gene(Part::Graying, "Ранняя седина", None, &[(Slider::Graying, 90.0)]),
        gene(Part::Graying, "Поздняя седина", None, &[(Slider::Graying, 12.0)]),
        gene(Part::Balding, "Не лысеет", None, &[]),
        gene(Part::Balding, "Залысины к старости", None, &[(Slider::Balding, 45.0), (BaldingKind, 15.0)]),
        gene(Part::Balding, "Ранние залысины", None, &[(Slider::Balding, 85.0), (BaldingKind, 10.0)]),
        gene(Part::Balding, "Лысина с макушки", None, &[(Slider::Balding, 70.0), (BaldingKind, 90.0)]),
        gene(Part::BodyHair, "Гладкое тело", None, &[(Slider::BodyHair, 4.0), (BodyHairKind, 8.0)]),
        gene(Part::BodyHair, "Волосы на руках и ногах", None, &[(Slider::BodyHair, 50.0), (BodyHairKind, 25.0)]),
        gene(Part::BodyHair, "Дорожка до пупка", None, &[(Slider::BodyHair, 62.0), (BodyHairKind, 42.0)]),
        gene(Part::BodyHair, "Волосатая грудь", None, &[(Slider::BodyHair, 78.0), (BodyHairKind, 58.0)]),
        gene(Part::BodyHair, "Волосатое тело", None, &[(Slider::BodyHair, 95.0), (BodyHairKind, 92.0)]),
        gene(Marks, "Чистая кожа", None, &[]),
        gene(Marks, "Веснушки", None, &[(Freckles, 70.0)]),
        gene(Marks, "Веснушки на носу", None, &[(Freckles, 60.0), (FreckleKind, 25.0)]),
        gene(Marks, "Веснушки везде", None, &[(Freckles, 85.0), (FreckleKind, 92.0)]),
        gene(Marks, "Родинки вразброс", None, &[(Moles, 50.0)]),
        gene(Marks, "Созвездие родинок", None, &[(Moles, 40.0), (MoleKind, 25.0)]),
        gene(Marks, "Дорожка родинок", None, &[(Moles, 34.0), (MoleKind, 42.0)]),
        gene(Marks, "Мушка у рта", None, &[(Moles, 10.0), (MoleKind, 75.0)]),
        gene(Part::Vitiligo, "Нет", None, &[]),
        gene(Part::Vitiligo, "Небольшое", None, &[(Slider::Vitiligo, 12.0)]),
        gene(Part::Vitiligo, "Заметное", None, &[(Slider::Vitiligo, 40.0)]),
        gene(Part::Vitiligo, "Почти сплошное", None, &[(Slider::Vitiligo, 88.0)]),
        gene(Part::Albinism, "Нет", None, &[]),
        gene(Part::Albinism, "Белый", None, &[(Slider::Albinism, 100.0), (AlbinismKind, 17.0)]),
        gene(Part::Albinism, "Золотистый", None, &[(Slider::Albinism, 100.0), (AlbinismKind, 50.0)]),
        gene(Part::Albinism, "Рыжий", None, &[(Slider::Albinism, 100.0), (AlbinismKind, 83.0)]),
        gene(Part::Squint, "Нет", None, &[]),
        gene(Part::Squint, "Внутрь", None, &[(Slider::Squint, 55.0), (SquintKind, 12.0)]),
        gene(Part::Squint, "Наружу", None, &[(Slider::Squint, 55.0), (SquintKind, 38.0)]),
        gene(Part::Squint, "Вверх", None, &[(Slider::Squint, 55.0), (SquintKind, 62.0)]),
        gene(Aging, "Стареет поздно", None, &[(SkinAging, 10.0), (AgeSag, 30.0), (AgeWrinkle, 30.0)]),
        gene(Aging, "Обвисает", None, &[(AgeSag, 90.0), (AgeDroop, 74.0)]),
        gene(Aging, "Сморщивается", None, &[(AgeWrinkle, 94.0), (AgeSag, 26.0)]),
    ]);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gene_moves_a_trait_from_one_person_to_another() {
        let mut a = Person::default();
        a.set(Slider::NoseBridge, 90.0);
        a.set(Slider::NoseForward, 70.0);
        a.set(Slider::EyeSize, 80.0);
        let gene = Gene::capture(&a, Part::Nose, "Мой нос");
        let mut b = Person::default();
        b.set(Slider::NoseWidth, 10.0);
        gene.apply(&mut b);
        assert!(gene.matches(&b) && gene.matches(&a));
        assert_eq!(b.get(Slider::NoseBridge), 90.0);
        assert_eq!(b.get(Slider::NoseWidth), 50.0, "ген задаёт всю черту целиком");
        assert_eq!(b.get(Slider::EyeSize), 50.0, "другие черты не меняются");
    }

    #[test]
    fn nose_taken_from_another_people_brings_its_base() {
        let african = Person { ancestry: [1.0, 0.0, 0.0], ..Default::default() };
        let gene = Gene::capture(&african, Part::Nose, "Нос");
        assert!(gene.values.is_empty(), "ползунки посередине, весь нос это основа");
        let mut asian = Person { ancestry: [0.0, 1.0, 0.0], ..Default::default() };
        gene.apply(&mut asian);
        assert_eq!(asian.base(Part::Nose), [1.0, 0.0, 0.0]);
        assert_eq!(asian.base(Part::Eyes), [0.0, 1.0, 0.0]);
        assert!(gene.matches(&asian) && gene.matches(&african));
    }

    #[test]
    fn genes_saved_before_parts_still_load() {
        let old = r#"{"genes":[{"name":"Нос рода","group":"nose","values":{"nose_width":90}},{"name":"Рыжие","group":"hair","values":{"hair_red":95}}]}"#;
        let mut library = Library::default();
        assert_eq!(library.import(old), Ok(2));
        assert_eq!(library.of(Part::HairColor).count(), 1);
    }

    #[test]
    fn old_eye_genes_keep_their_look() {
        let old = r#"{"genes":[{"name":"Глаза рода","part":"eyes","values":{"eye_tilt":80,"eye_inner_corner":10}}]}"#;
        let library: Library = serde_json::from_str(old).unwrap();
        let values = &library.genes[0].values;
        assert_eq!((values["eye_tilt"], values.get("eye_inner_corner"), values["eye_outer_corner"]), (20.0, None, 10.0));
        assert_eq!(serde_json::from_str::<Library>(&library.to_json()).unwrap(), library, "второй раз не переворачиваем");
    }

    #[test]
    fn library_survives_export_and_replaces_same_name() {
        let mut library = Library::default();
        for v in [70.0, 90.0] {
            let mut p = Person::default();
            p.set(Slider::NoseWidth, v);
            library.add(Gene::capture(&p, Part::Nose, " Нос рода "));
        }
        assert_eq!(library.genes.len(), 1);
        let mut copy = Library::default();
        assert_eq!(copy.import(&library.to_json()), Ok(1));
        assert_eq!(copy, library);
        assert!(copy.import("{}x").is_err());
        copy.remove(Part::Nose, "Нос рода");
        assert!(copy.genes.is_empty());
    }

    #[test]
    fn builtin_genes_differ_and_use_their_own_group() {
        let genes = builtin();
        for (i, g) in genes.iter().enumerate() {
            for id in g.values.keys() {
                assert_eq!(Part::of(Slider::from_id(id).unwrap()), g.part, "{}: {id}", g.name);
            }
            assert!(g.base.is_none() || g.part.has_base(), "{}", g.name);
            assert!(genes[..i].iter().all(|o| o.part != g.part || o.name != g.name));
        }
    }
}
