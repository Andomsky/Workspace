//! Раса: какие размеры возможны для её анатомии. Пока раса одна, люди.

use crate::sliders::Slider;

/// Размер лица, который можно померить в миллиметрах. Как мерить, знает движок.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    FaceHeight,
    HeadWidth,
    CheekWidth,
    JawWidth,
    ChinForward,
    NoseHeight,
    NoseWidth,
    NoseForward,
    EyeLength,
    EyeSpacing,
    MouthWidth,
    EarLength,
    EarUp,
    /// Насколько рот шире носа: иначе широкий нос встретится с узким ртом.
    MouthOverNose,
}

pub struct Race {
    pub id: &'static str,
    pub name: &'static str,
    /// Обычный разброс размера в миллиметрах (стандартное отклонение). Дальше трёх таких
    /// отклонений от среднего размер не уходит, сколько бы ползунков ни сложилось.
    pub spread: &'static [(Size, f32)],
    /// Ползунки, которых у этой расы нет.
    pub without: &'static [Slider],
}

/// Дальше стольких отклонений размер не уходит: внутри укладываются 99,7% людей.
pub const LIMIT: f32 = 3.0;

/// Отклонения взяты по памяти из норм Фаркаша и округлены, см. KNOWLEDGE.md.
pub const HUMAN: Race = Race {
    id: "human",
    name: "Люди",
    spread: &[
        (Size::FaceHeight, 5.3), (Size::HeadWidth, 4.5), (Size::CheekWidth, 5.0), (Size::JawWidth, 6.0), (Size::ChinForward, 4.0),
        (Size::NoseHeight, 3.2), (Size::NoseWidth, 2.4), (Size::NoseForward, 1.9), (Size::EyeLength, 1.3), (Size::EyeSpacing, 2.6),
        (Size::MouthWidth, 3.3), (Size::EarLength, 3.8), (Size::EarUp, 1.7), (Size::MouthOverNose, 3.6),
    ],
    without: &[Slider::EarPointed],
};

impl Race {
    pub fn of(_id: &str) -> &'static Race {
        &HUMAN
    }

    pub fn has(&self, slider: Slider) -> bool {
        !self.without.contains(&slider)
    }
}
