//! Библиотека генов. Ген: именованный набор ползунков одной части внешности вместе с её основой.

use crate::parts::Part;
use crate::person::Person;
use crate::sliders::Slider;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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

/// Гены, которые создал пользователь. Встроенные гены лежат отдельно и не удаляются.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Library {
    pub genes: Vec<Gene>,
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
pub fn builtin() -> Vec<Gene> {
    let gene = |part, name: &str, base, values: &[(Slider, f32)]| Gene {
        name: name.into(),
        part,
        base,
        values: values.iter().map(|(s, v)| (s.info().id.to_string(), *v)).collect(),
    };
    use Part::*;
    use Slider::*;
    vec![
        gene(Face, "Овальное", None, &[(FaceOval, 80.0), (ChinShape, 45.0)]),
        gene(Face, "Круглое", None, &[(FaceLength, 25.0), (CheekVolume, 78.0), (JawWidth, 55.0), (ChinShape, 40.0)]),
        gene(Face, "Квадратное", None, &[(JawWidth, 85.0), (ChinShape, 75.0), (FaceOval, 20.0)]),
        gene(Face, "Сердцем", None, &[(ChinShape, 12.0), (JawWidth, 25.0), (Cheekbones, 70.0), (ForeheadHeight, 60.0)]),
        gene(Face, "Вытянутое", None, &[(FaceLength, 88.0), (HeadWidth, 35.0), (CheekVolume, 35.0)]),
        gene(Face, "Волевое", None, &[(ChinForward, 82.0), (JawWidth, 78.0), (ChinCleft, 80.0), (Cheekbones, 65.0)]),
        gene(Eyes, "Круглые", None, &[(EyeSize, 78.0), (EyeOpen, 82.0), (Eyelid, 25.0)]),
        gene(Eyes, "Миндалевидные", None, &[(EyeTilt, 66.0), (EyeOpen, 44.0), (EyeSize, 58.0)]),
        gene(Eyes, "Кошачьи", None, &[(EyeTilt, 90.0), (EyeOuterCorner, 70.0), (Eyelid, 60.0)]),
        gene(Eyes, "Глубоко посаженные", EUROPEAN, &[(EyeDepth, 12.0), (Eyelid, 74.0), (EyeSize, 42.0)]),
        gene(Eyes, "С нависшим веком", None, &[(Eyelid, 92.0), (EyeOpen, 38.0)]),
        gene(Eyes, "С внутренней складкой", EAST_ASIAN, &[(Epicanthus, 92.0), (Eyelid, 78.0), (EyeTilt, 62.0)]),
        gene(Brows, "Прямые", None, &[(BrowCurve, 10.0), (BrowThickness, 55.0)]),
        gene(Brows, "Дугой", None, &[(BrowCurve, 88.0), (BrowHeight, 64.0), (BrowThickness, 35.0)]),
        gene(Brows, "Густые", None, &[(BrowThickness, 92.0), (BrowSpacing, 34.0), (BrowHeight, 40.0)]),
        gene(Brows, "Хмурые", None, &[(BrowAngle, 88.0), (BrowHeight, 22.0), (BrowRidge, 74.0), (BrowThickness, 68.0)]),
        gene(Nose, "Прямой", EUROPEAN, &[(NoseBridge, 54.0), (NoseGreek, 62.0), (NoseWidth, 42.0)]),
        gene(Nose, "Римский", EUROPEAN, &[(NoseBridge, 88.0), (NoseLength, 68.0), (NoseTip, 32.0), (NoseForward, 60.0)]),
        gene(Nose, "Курносый", EUROPEAN, &[(NoseBridge, 16.0), (NoseTip, 88.0), (NoseLength, 30.0)]),
        gene(Nose, "Орлиный", EUROPEAN, &[(NoseBridge, 98.0), (NoseTip, 10.0), (NoseLength, 80.0), (NoseWidth, 38.0)]),
        gene(Nose, "Картошкой", EUROPEAN, &[(NoseVolume, 86.0), (NoseTipWidth, 82.0), (NoseWidth, 66.0), (NoseTip, 58.0)]),
        gene(Nose, "Широкий", AFRICAN, &[(NoseWidth, 74.0), (Nostrils, 66.0), (NoseBridgeWidth, 62.0)]),
        gene(Nose, "Узкий с высокой спинкой", AFRICAN, &[(NoseWidth, 22.0), (NoseBridge, 66.0), (NoseLength, 66.0)]),
        gene(Nose, "Пуговка", EAST_ASIAN, &[(NoseLength, 24.0), (NoseTip, 70.0), (NoseVolume, 58.0)]),
        gene(Nose, "Плоский", EAST_ASIAN, &[(NoseBridge, 26.0), (NoseDepth, 34.0), (NoseWidth, 60.0)]),
        gene(Mouth, "Полные губы", None, &[(LipFullness, 90.0), (LipShape, 62.0)]),
        gene(Mouth, "Тонкие губы", None, &[(LipFullness, 10.0), (MouthWidth, 58.0)]),
        gene(Mouth, "Бантиком", None, &[(LipShape, 95.0), (MouthWidth, 22.0), (LipFullness, 66.0)]),
        gene(Mouth, "Широкая улыбка", None, &[(MouthWidth, 88.0), (MouthCorners, 82.0), (Dimples, 74.0)]),
        gene(Ears, "Маленькие", None, &[(EarSize, 16.0), (EarOut, 30.0)]),
        gene(Ears, "Торчком", None, &[(EarOut, 92.0), (EarSize, 64.0)]),
        gene(Ears, "С крупной мочкой", None, &[(EarLobe, 90.0), (EarSize, 60.0)]),
        gene(Body, "Коренастое", None, &[(Shoulders, 78.0), (NeckLength, 22.0), (NeckWidth, 70.0), (LegLength, 34.0)]),
        gene(Body, "Статное", None, &[(LegLength, 72.0), (NeckLength, 66.0), (Shoulders, 60.0)]),
        gene(Body, "Хрупкое", None, &[(Shoulders, 24.0), (Hips, 38.0), (NeckWidth, 28.0), (HandSize, 32.0)]),
        gene(Part::Height, "Низкий", None, &[(Slider::Height, 24.0)]),
        gene(Part::Height, "Высокий", None, &[(Slider::Height, 78.0)]),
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
        gene(Marks, "Чистая кожа", None, &[]),
        gene(Marks, "Веснушки", None, &[(Freckles, 78.0)]),
        gene(Marks, "Много родинок", None, &[(Moles, 80.0)]),
        gene(Aging, "Стареет поздно", None, &[(SkinAging, 10.0), (AgeSag, 30.0), (AgeWrinkle, 30.0)]),
        gene(Aging, "Обвисает", None, &[(AgeSag, 90.0), (AgeDroop, 74.0)]),
        gene(Aging, "Сморщивается", None, &[(AgeWrinkle, 94.0), (AgeSag, 26.0)]),
    ]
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
