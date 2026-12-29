//! Части внешности, которые передаются детям каждая сама по себе.
//! Раздел редактора и часть это не одно и то же: в «Волосах» отдельно идут цвет, завиток, борода и седина.

use crate::sliders::{Group, Slider};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Face,
    Eyes,
    Brows,
    Nose,
    Mouth,
    Ears,
    Body,
    Height,
    /// Склонность горбиться в старости.
    Posture,
    #[serde(alias = "skin")]
    SkinTone,
    EyeColor,
    #[serde(alias = "hair")]
    HairColor,
    HairKind,
    Beard,
    Graying,
    Balding,
    /// Волосы на груди, руках, ногах и спине.
    BodyHair,
    Marks,
    /// Витилиго: болезнь кожи, поэтому отдельно от веснушек и родинок.
    Vitiligo,
    /// Альбинизм: почти нет меланина в коже, волосах и глазах.
    Albinism,
    /// Косоглазие.
    Squint,
    Aging,
    /// Куда уходит жир: живот, бока, бёдра, ягодицы, руки и голени, лицо.
    FatPlace,
    Breast,
    /// Как легко набираются жир и мышцы: эктоморф, мезоморф, эндоморф.
    Metabolism,
    /// Склонность к ожирению как к болезни.
    Obesity,
    /// Какие мышцы качал: это жизнь, а не гены.
    Training,
    /// Асимметрия, места родинок и пятен случайны при рождении и детям не передаются.
    Asymmetry,
}

impl Part {
    /// Всё, что наследуется.
    pub const ALL: [Part; 26] = [
        Part::Face, Part::Eyes, Part::Brows, Part::Nose, Part::Mouth, Part::Ears, Part::Body, Part::Height, Part::Posture,
        Part::SkinTone, Part::EyeColor, Part::HairColor, Part::HairKind, Part::Beard, Part::Graying, Part::Balding, Part::BodyHair, Part::Marks, Part::Vitiligo, Part::Albinism, Part::Squint, Part::Aging,
        Part::FatPlace, Part::Breast, Part::Metabolism, Part::Obesity,
    ];
    /// Части, у которых форма зависит от основы народа.
    pub const WITH_BASE: [Part; 7] = [Part::Face, Part::Eyes, Part::Brows, Part::Nose, Part::Mouth, Part::Ears, Part::Body];

    pub fn name(self) -> &'static str {
        match self {
            Part::Face => "Лицо",
            Part::Eyes => "Форма глаз",
            Part::Brows => "Брови",
            Part::Nose => "Нос",
            Part::Mouth => "Рот",
            Part::Ears => "Уши",
            Part::Body => "Телосложение",
            Part::Height => "Рост",
            Part::Posture => "Осанка в старости",
            Part::SkinTone => "Тон кожи",
            Part::EyeColor => "Цвет глаз",
            Part::HairColor => "Цвет волос",
            Part::HairKind => "Завиток и густота",
            Part::Beard => "Борода",
            Part::Graying => "Седина",
            Part::Balding => "Облысение",
            Part::BodyHair => "Волосы на теле",
            Part::Marks => "Веснушки и родинки",
            Part::Vitiligo => "Витилиго",
            Part::Albinism => "Альбинизм",
            Part::Squint => "Косоглазие",
            Part::Aging => "Старение",
            Part::FatPlace => "Куда уходит жир",
            Part::Breast => "Грудь",
            Part::Metabolism => "Обмен веществ",
            Part::Obesity => "Склонность к ожирению",
            Part::Training => "Нагрузка",
            Part::Asymmetry => "Асимметрия",
        }
    }

    /// К какой части относится ползунок.
    pub fn of(slider: Slider) -> Part {
        use Slider::*;
        match slider {
            Height => Part::Height,
            Stoop => Part::Posture,
            SkinTone | SkinWarmth | Blush | LipColor => Part::SkinTone,
            EyeDark | EyeGreen => Part::EyeColor,
            HairDark | HairRed => Part::HairColor,
            HairCurl | HairVolume => Part::HairKind,
            BeardDensity => Part::Beard,
            Graying => Part::Graying,
            Balding | BaldingKind => Part::Balding,
            BodyHair | BodyHairKind => Part::BodyHair,
            Freckles | Moles | FreckleKind | MoleKind => Part::Marks,
            Vitiligo | VitiligoKind => Part::Vitiligo,
            Albinism | AlbinismKind => Part::Albinism,
            Squint | SquintKind => Part::Squint,
            MolePlace | VitiligoPlace | SquintEye => Part::Asymmetry,
            SkinAging | AgeSag | AgeDroop | AgeWrinkle => Part::Aging,
            Breast => Part::Breast,
            FatGain | MuscleGain => Part::Metabolism,
            ObesityRisk => Part::Obesity,
            _ => match slider.info().group {
                Group::Face => Part::Face,
                Group::Eyes => Part::Eyes,
                Group::Brows => Part::Brows,
                Group::Nose => Part::Nose,
                Group::Mouth => Part::Mouth,
                Group::Ears => Part::Ears,
                Group::Body => Part::Body,
                Group::Fat => Part::FatPlace,
                Group::Muscles => Part::Training,
                Group::Asymmetry | Group::Skin | Group::Hair => Part::Asymmetry,
            },
        }
    }

    /// В каком разделе редактора её показывать.
    pub fn group(self) -> Group {
        match self {
            Part::Face => Group::Face,
            Part::Eyes | Part::EyeColor | Part::Squint => Group::Eyes,
            Part::Brows => Group::Brows,
            Part::Nose => Group::Nose,
            Part::Mouth => Group::Mouth,
            Part::Ears => Group::Ears,
            Part::Body | Part::Height | Part::Posture => Group::Body,
            Part::SkinTone | Part::Marks | Part::Vitiligo | Part::Albinism | Part::Aging => Group::Skin,
            Part::HairColor | Part::HairKind | Part::Beard | Part::Graying | Part::Balding | Part::BodyHair => Group::Hair,
            Part::FatPlace | Part::Breast | Part::Metabolism | Part::Obesity => Group::Fat,
            Part::Training => Group::Muscles,
            Part::Asymmetry => Group::Asymmetry,
        }
    }

    /// Части, у которых в редакторе есть готовые наборы: всё, что наследуется, и нагрузка.
    pub fn shown(group: Group) -> impl Iterator<Item = Part> {
        Part::ALL.into_iter().chain([Part::Training]).filter(move |p| p.group() == group)
    }

    pub fn has_base(self) -> bool {
        Part::WITH_BASE.contains(&self)
    }

    pub fn sliders(self) -> impl Iterator<Item = Slider> {
        Slider::ALL.into_iter().filter(move |s| Part::of(*s) == self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_inherited_part_has_sliders_in_its_own_section() {
        for part in Part::ALL {
            assert!(part.sliders().count() > 0, "{part:?}");
            // Цвет губ стоит в разделе рта, но наследуется с тоном кожи.
            assert!(part.sliders().filter(|s| *s != Slider::LipColor).all(|s| s.info().group == part.group()), "{part:?}");
        }
    }

    #[test]
    fn old_section_names_are_still_read() {
        for (old, part) in [("\"skin\"", Part::SkinTone), ("\"hair\"", Part::HairColor), ("\"nose\"", Part::Nose), ("\"asymmetry\"", Part::Asymmetry)] {
            assert_eq!(serde_json::from_str::<Part>(old).unwrap(), part);
        }
    }
}
