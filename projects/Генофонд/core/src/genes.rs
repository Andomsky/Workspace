//! Библиотека генов. Ген: именованный набор ползунков одной черты (раздела).

use crate::person::Person;
use crate::sliders::{Group, Slider};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Gene {
    pub name: String,
    pub group: Group,
    /// Значения ползунков раздела. Чего нет в списке, то обычное.
    pub values: BTreeMap<String, f32>,
}

impl Gene {
    /// Снимает ген с персонажа: все ползунки раздела.
    pub fn capture(person: &Person, group: Group, name: &str) -> Gene {
        let values = Slider::ALL
            .into_iter()
            .filter(|s| s.info().group == group && (person.get(*s) - s.info().default).abs() > 0.5)
            .map(|s| (s.info().id.to_string(), person.get(s).round()))
            .collect();
        Gene { name: name.trim().to_string(), group, values }
    }

    fn value(&self, slider: Slider) -> f32 {
        self.values.get(slider.info().id).copied().unwrap_or(slider.info().default)
    }

    fn sliders(&self) -> impl Iterator<Item = Slider> + '_ {
        Slider::ALL.into_iter().filter(|s| s.info().group == self.group)
    }

    /// Даёт персонажу этот ген: выставляет все ползунки раздела.
    pub fn apply(&self, person: &mut Person) {
        for s in self.sliders() {
            person.set(s, self.value(s));
        }
    }

    /// Совпадает ли черта персонажа с этим геном.
    pub fn matches(&self, person: &Person) -> bool {
        self.sliders().all(|s| (person.get(s) - self.value(s)).abs() < 0.6)
    }
}

/// Гены, которые создал пользователь. Встроенные гены лежат отдельно и не удаляются.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Library {
    pub genes: Vec<Gene>,
}

impl Library {
    /// Добавляет ген. Ген с тем же именем в том же разделе заменяется.
    pub fn add(&mut self, gene: Gene) {
        match self.genes.iter_mut().find(|g| g.group == gene.group && g.name == gene.name) {
            Some(old) => *old = gene,
            None => self.genes.push(gene),
        }
    }

    pub fn remove(&mut self, group: Group, name: &str) {
        self.genes.retain(|g| g.group != group || g.name != name);
    }

    pub fn of(&self, group: Group) -> impl Iterator<Item = &Gene> {
        self.genes.iter().filter(move |g| g.group == group)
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

/// Встроенные гены, с которых можно начать.
pub fn builtin() -> Vec<Gene> {
    let gene = |group, name: &str, values: &[(Slider, f32)]| Gene {
        name: name.into(),
        group,
        values: values.iter().map(|(s, v)| (s.info().id.to_string(), *v)).collect(),
    };
    use Group::*;
    use Slider::*;
    vec![
        gene(Face, "Овальное", &[(FaceOval, 80.0), (ChinShape, 45.0)]),
        gene(Face, "Круглое", &[(FaceLength, 25.0), (CheekVolume, 78.0), (JawWidth, 55.0), (ChinShape, 40.0)]),
        gene(Face, "Квадратное", &[(JawWidth, 85.0), (ChinShape, 75.0), (FaceOval, 20.0)]),
        gene(Face, "Сердцем", &[(ChinShape, 12.0), (JawWidth, 25.0), (Cheekbones, 70.0), (ForeheadHeight, 60.0)]),
        gene(Face, "Вытянутое", &[(FaceLength, 88.0), (HeadWidth, 35.0), (CheekVolume, 35.0)]),
        gene(Face, "Волевое", &[(ChinForward, 82.0), (JawWidth, 78.0), (ChinCleft, 80.0), (Cheekbones, 65.0)]),
        gene(Eyes, "Круглые", &[(EyeSize, 78.0), (EyeOpen, 82.0), (Eyelid, 25.0)]),
        gene(Eyes, "Миндалевидные", &[(EyeTilt, 66.0), (EyeOpen, 44.0), (EyeSize, 58.0)]),
        gene(Eyes, "Кошачьи", &[(EyeTilt, 90.0), (EyeOuterCorner, 70.0), (Eyelid, 60.0)]),
        gene(Eyes, "Глубоко посаженные", &[(EyeDepth, 12.0), (Eyelid, 74.0), (EyeSize, 42.0)]),
        gene(Eyes, "С нависшим веком", &[(Eyelid, 92.0), (EyeOpen, 38.0)]),
        gene(Eyes, "С внутренней складкой", &[(Epicanthus, 92.0), (Eyelid, 78.0), (EyeTilt, 62.0)]),
        gene(Brows, "Прямые", &[(BrowCurve, 10.0), (BrowThickness, 55.0)]),
        gene(Brows, "Дугой", &[(BrowCurve, 88.0), (BrowHeight, 64.0), (BrowThickness, 35.0)]),
        gene(Brows, "Густые", &[(BrowThickness, 92.0), (BrowSpacing, 34.0), (BrowHeight, 40.0)]),
        gene(Brows, "Хмурые", &[(BrowAngle, 88.0), (BrowHeight, 22.0), (BrowRidge, 74.0), (BrowThickness, 68.0)]),
        gene(Nose, "Прямой", &[(NoseBridge, 54.0), (NoseGreek, 62.0), (NoseWidth, 42.0)]),
        gene(Nose, "Римский", &[(NoseBridge, 88.0), (NoseLength, 68.0), (NoseTip, 32.0), (NoseForward, 60.0)]),
        gene(Nose, "Курносый", &[(NoseBridge, 16.0), (NoseTip, 88.0), (NoseLength, 30.0)]),
        gene(Nose, "Орлиный", &[(NoseBridge, 98.0), (NoseTip, 10.0), (NoseLength, 80.0), (NoseWidth, 38.0)]),
        gene(Nose, "Широкий", &[(NoseWidth, 90.0), (Nostrils, 75.0), (NoseBridgeWidth, 66.0), (NoseDepth, 40.0)]),
        gene(Nose, "Пуговка", &[(NoseLength, 14.0), (NoseTip, 74.0), (NoseVolume, 62.0), (NoseTipWidth, 66.0)]),
        gene(Mouth, "Полные губы", &[(LipFullness, 90.0), (LipShape, 62.0)]),
        gene(Mouth, "Тонкие губы", &[(LipFullness, 10.0), (MouthWidth, 58.0)]),
        gene(Mouth, "Бантиком", &[(LipShape, 95.0), (MouthWidth, 22.0), (LipFullness, 66.0)]),
        gene(Mouth, "Широкая улыбка", &[(MouthWidth, 88.0), (MouthCorners, 82.0), (Dimples, 74.0)]),
        gene(Ears, "Маленькие", &[(EarSize, 16.0), (EarOut, 30.0)]),
        gene(Ears, "Торчком", &[(EarOut, 92.0), (EarSize, 64.0)]),
        gene(Ears, "Заострённые", &[(EarPointed, 95.0), (EarTilt, 40.0)]),
        gene(Body, "Коренастое", &[(Height, 24.0), (Shoulders, 78.0), (NeckLength, 22.0), (NeckWidth, 70.0)]),
        gene(Body, "Статное", &[(Height, 80.0), (LegLength, 72.0), (NeckLength, 66.0), (Shoulders, 60.0)]),
        gene(Body, "Хрупкое", &[(Height, 36.0), (Shoulders, 24.0), (Hips, 38.0), (NeckWidth, 28.0), (HandSize, 32.0)]),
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
        let gene = Gene::capture(&a, Group::Nose, "Мой нос");
        let mut b = Person::default();
        b.set(Slider::NoseWidth, 10.0);
        gene.apply(&mut b);
        assert!(gene.matches(&b) && gene.matches(&a));
        assert_eq!(b.get(Slider::NoseBridge), 90.0);
        assert_eq!(b.get(Slider::NoseWidth), 50.0, "ген задаёт всю черту целиком");
        assert_eq!(b.get(Slider::EyeSize), 50.0, "другие черты не меняются");
    }

    #[test]
    fn library_survives_export_and_replaces_same_name() {
        let mut library = Library::default();
        for v in [70.0, 90.0] {
            let mut p = Person::default();
            p.set(Slider::NoseWidth, v);
            library.add(Gene::capture(&p, Group::Nose, " Нос рода "));
        }
        assert_eq!(library.genes.len(), 1);
        let mut copy = Library::default();
        assert_eq!(copy.import(&library.to_json()), Ok(1));
        assert_eq!(copy, library);
        assert!(copy.import("{}x").is_err());
        copy.remove(Group::Nose, "Нос рода");
        assert!(copy.genes.is_empty());
    }

    #[test]
    fn builtin_genes_differ_and_use_their_own_group() {
        let genes = builtin();
        for (i, g) in genes.iter().enumerate() {
            for id in g.values.keys() {
                assert_eq!(Slider::from_id(id).unwrap().info().group, g.group, "{}: {id}", g.name);
            }
            assert!(genes[..i].iter().all(|o| o.group != g.group || o.name != g.name));
        }
    }
}
