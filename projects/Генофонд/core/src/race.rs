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
    /// Насколько кончик носа выше крыльев: у вздёрнутого носа угол с губой до 130 градусов, не больше.
    TipUp,
    EyeLength,
    EyeSpacing,
    MouthWidth,
    EarLength,
    EarUp,
    /// Макушка над переносицей и ширина головы над висками: чтобы череп не стал яйцом или блином.
    Crown,
    CrownWidth,
    /// Лоб и надбровье вперёд: лоб против переносицы, брови против лба.
    ForeheadForward,
    BrowForward,
    /// От линии рта до низа подбородка.
    ChinHeight,
    /// Полнота щеки: вбок под скулой и вперёд у носа.
    CheekFull,
    CheekForward,
    /// Насколько рот шире носа: иначе широкий нос встретится с узким ртом.
    MouthOverNose,
    /// Насколько скулы шире челюсти и щёк под ними: иначе лицо расширяется книзу, как при опухоли.
    CheekOverJaw,
    CheekOverFull,
}

impl Size {
    /// Отношение двух размеров. Предел у него один: меньше стольких миллиметров оно не бывает.
    pub fn least(self) -> Option<f32> {
        match self {
            // Рот почти не бывает уже носа, на 2 мм самое большее.
            Size::MouthOverNose => Some(-2.0),
            // Середина: 16 и 30 мм (щёку меряем ближе к носу, чем скулу).
            Size::CheekOverJaw => Some(5.0),
            Size::CheekOverFull => Some(22.0),
            _ => None,
        }
    }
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
        (Size::FaceHeight, 5.3), (Size::HeadWidth, 4.5), (Size::CheekWidth, 5.0), (Size::JawWidth, 6.0), (Size::ChinForward, 3.3),
        (Size::NoseHeight, 3.2), (Size::NoseWidth, 2.4), (Size::NoseForward, 1.9), (Size::TipUp, 1.5), (Size::EyeLength, 1.3), (Size::EyeSpacing, 2.6),
        (Size::MouthWidth, 3.3), (Size::EarLength, 3.8), (Size::EarUp, 1.7),
        (Size::Crown, 4.5), (Size::CrownWidth, 4.0), (Size::ForeheadForward, 3.2), (Size::BrowForward, 1.5), (Size::ChinHeight, 3.4),
        (Size::CheekFull, 3.4), (Size::CheekForward, 2.0), (Size::MouthOverNose, 3.6), (Size::CheekOverJaw, 5.0), (Size::CheekOverFull, 4.0),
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
