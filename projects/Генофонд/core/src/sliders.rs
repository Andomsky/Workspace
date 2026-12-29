//! Каталог ползунков. Каждый ползунок это ген: он достаётся детям по общим правилам.
//! То, что меняется при жизни (возраст, вес, мускулы, причёска), сюда не входит.

use serde::{Deserialize, Serialize};

/// Раздел редактора: одна черта целиком (нос, глаза, тело).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Face,
    Eyes,
    Brows,
    Nose,
    Mouth,
    Ears,
    Skin,
    Hair,
    Body,
    Fat,
    Muscles,
    Asymmetry,
}

impl Group {
    pub const ALL: [Group; 12] = [
        Group::Face, Group::Eyes, Group::Brows, Group::Nose, Group::Mouth,
        Group::Ears, Group::Skin, Group::Hair, Group::Body, Group::Fat, Group::Muscles, Group::Asymmetry,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Group::Face => "Лицо",
            Group::Eyes => "Глаза",
            Group::Brows => "Брови",
            Group::Nose => "Нос",
            Group::Mouth => "Рот",
            Group::Ears => "Уши",
            Group::Skin => "Кожа",
            Group::Hair => "Волосы",
            Group::Body => "Тело",
            Group::Fat => "Полнота",
            Group::Muscles => "Мышцы",
            Group::Asymmetry => "Асимметрия",
        }
    }
}

/// Какую роль ползунок играет в правилах.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// Одна из 28 врождённых черт: по ним сравнивают двойников.
    Main,
    /// Цвет. В сравнении участвует только тон кожи.
    Color,
    /// Тонкая настройка: наследуется, но в сравнении не участвует.
    Detail,
}

/// Описание ползунка.
pub struct Info {
    /// Постоянное имя для файлов и данных модели.
    pub id: &'static str,
    pub name: &'static str,
    /// Что значит 0 и что значит 100.
    pub ends: (&'static str, &'static str),
    pub group: Group,
    pub role: Role,
    /// Показывать в простом режиме.
    pub simple: bool,
    /// Значение обычного человека.
    pub default: f32,
}

macro_rules! sliders {
    ($($variant:ident $id:literal $group:ident $role:ident $simple:literal $default:literal $name:literal $low:literal $high:literal;)*) => {
        /// Ползунок от 0 до 100.
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        #[repr(usize)]
        pub enum Slider { $($variant),* }

        /// Сколько всего ползунков.
        pub const COUNT: usize = [$($id),*].len();

        impl Slider {
            pub const ALL: [Slider; COUNT] = [$(Slider::$variant),*];
        }

        static INFO: [Info; COUNT] = [$(Info {
            id: $id, name: $name, ends: ($low, $high), group: Group::$group,
            role: Role::$role, simple: $simple, default: $default as f32,
        }),*];
    };
}

impl Slider {
    pub fn info(self) -> &'static Info {
        &INFO[self as usize]
    }

    pub fn from_id(id: &str) -> Option<Slider> {
        Slider::ALL.into_iter().find(|s| s.info().id == id)
    }

    /// Участвует ли ползунок в сравнении двойников.
    pub fn compares(self) -> bool {
        self.info().role == Role::Main || self == Slider::SkinTone
    }
}

sliders! {
    // Лицо
    FaceLength "face_length" Face Main true 50 "Длина лица" "короткое" "длинное";
    JawWidth "jaw_width" Face Main true 50 "Челюсть" "узкая" "широкая";
    ChinShape "chin_shape" Face Main true 50 "Подбородок" "острый" "широкий";
    ChinForward "chin_forward" Face Main true 50 "Выступ подбородка" "скошен" "выпирает";
    ForeheadHeight "forehead_height" Face Main true 50 "Высота лба" "низкий" "высокий";
    Cheekbones "cheekbones" Face Main true 50 "Скулы" "плоские" "выпирают";
    HeadWidth "head_width" Face Detail false 50 "Ширина головы" "узкая" "широкая";
    HeadDepth "head_depth" Face Detail false 50 "Глубина головы" "плоская" "вытянутая";
    HeadBack "head_back" Face Detail false 50 "Затылок" "плоский" "выпуклый";
    FaceOval "face_oval" Face Detail false 50 "Контур лица" "квадратный" "овальный";
    FaceTriangle "face_triangle" Face Detail false 50 "Сужение лица" "к верху" "к низу";
    ForeheadSlope "forehead_slope" Face Detail false 50 "Наклон лба" "назад" "вперёд";
    ForeheadBulge "forehead_bulge" Face Detail false 50 "Выпуклость лба" "плоский" "выпуклый";
    Temples "temples" Face Detail false 50 "Виски" "впалые" "полные";
    CheekVolume "cheek_volume" Face Detail false 50 "Объём щёк" "впалые" "полные";
    CheekInner "cheek_inner" Face Detail false 50 "Щёки у носа" "впалые" "полные";
    CheekHeight "cheek_height" Face Detail false 50 "Посадка щёк" "ниже" "выше";
    ChinHeight "chin_height" Face Detail false 50 "Высота подбородка" "низкий" "высокий";
    ChinCleft "chin_cleft" Face Detail false 50 "Ямка на подбородке" "нет" "глубокая";
    JawDrop "jaw_drop" Face Detail false 50 "Положение челюсти" "выше" "ниже";
    Prognathism "prognathism" Face Detail false 50 "Выпирание челюстей" "назад" "вперёд";

    // Глаза
    EyeSize "eye_size" Eyes Main true 50 "Размер глаз" "мелкие" "крупные";
    EyeSpacing "eye_spacing" Eyes Main true 50 "Расстояние между глаз" "близко" "широко";
    EyeTilt "eye_tilt" Eyes Main true 50 "Наклон глаз" "вниз" "вверх";
    Eyelid "eyelid" Eyes Main true 50 "Форма века" "открытое" "нависшее";
    EyeHeight "eye_height" Eyes Detail false 50 "Посадка глаз" "ниже" "выше";
    EyeDepth "eye_depth" Eyes Detail false 50 "Глубина посадки" "глубоко" "навыкате";
    EyeBulge "eye_bulge" Eyes Detail false 50 "Выпуклость глаз" "плоские" "выпуклые";
    EyeOpen "eye_open" Eyes Detail false 50 "Разрез глаз" "прищур" "распахнуты";
    EyeInnerOpen "eye_inner_open" Eyes Detail false 50 "Разрез у носа" "уже" "шире";
    EyeOuterOpen "eye_outer_open" Eyes Detail false 50 "Разрез у виска" "уже" "шире";
    EyeInnerCorner "eye_inner_corner" Eyes Detail false 50 "Внутренний уголок" "ниже" "выше";
    EyeOuterCorner "eye_outer_corner" Eyes Detail false 50 "Внешний уголок" "ниже" "выше";
    LidAngle "lid_angle" Eyes Detail false 50 "Наклон складки века" "вниз" "вверх";
    Epicanthus "epicanthus" Eyes Detail false 50 "Складка у носа" "нет" "выражена";
    Lashes "lashes" Eyes Detail true 40 "Ресницы" "редкие" "пышные";
    LashSet "lash_set" Eyes Detail false 50 "Набор ресниц" "" "";
    EyeBags "eye_bags" Eyes Detail false 50 "Мешки под глазами" "нет" "заметные";
    EyeDark "eye_dark" Eyes Color true 62 "Пигмент глаз" "светлые" "карие";
    EyeGreen "eye_green" Eyes Color true 30 "Оттенок светлых глаз" "голубой" "зелёный";
    Squint "squint" Eyes Detail false 0 "Косоглазие" "нет" "сильное";
    SquintKind "squint_kind" Eyes Detail false 12 "Куда косит" "" "";
    SquintEye "squint_eye" Eyes Detail false 25 "Какой глаз косит" "" "";

    // Брови
    BrowThickness "brow_thickness" Brows Main true 50 "Толщина бровей" "тонкие" "густые";
    BrowCurve "brow_curve" Brows Main true 50 "Изгиб бровей" "прямые" "дугой";
    BrowHeight "brow_height" Brows Main true 50 "Посадка бровей" "низко" "высоко";
    BrowAngle "brow_angle" Brows Detail false 50 "Наклон бровей" "домиком" "к носу";
    BrowSpacing "brow_spacing" Brows Detail false 50 "Расстояние между бровей" "срослись" "далеко";
    BrowLength "brow_length" Brows Detail false 50 "Длина бровей" "короткие" "длинные";
    BrowRidge "brow_ridge" Brows Detail false 50 "Надбровные дуги" "плоские" "выпирают";

    // Нос
    NoseLength "nose_length" Nose Main true 50 "Длина носа" "короткий" "длинный";
    NoseWidth "nose_width" Nose Main true 50 "Ширина носа" "узкий" "широкий";
    NoseBridge "nose_bridge" Nose Main true 50 "Спинка носа" "вогнутая" "с горбинкой";
    NoseTip "nose_tip" Nose Main true 50 "Кончик носа" "опущен" "вздёрнут";
    NoseHeight "nose_height" Nose Detail false 50 "Посадка носа" "ниже" "выше";
    NoseForward "nose_forward" Nose Detail false 50 "Выпирание носа" "утоплен" "выпирает";
    NoseDepth "nose_depth" Nose Detail false 50 "Глубина носа" "плоский" "глубокий";
    NoseVolume "nose_volume" Nose Detail false 50 "Объём носа" "тонкий" "мясистый";
    NoseGreek "nose_greek" Nose Detail false 50 "Переносица" "впалая" "прямая от лба";
    NoseBridgeWidth "nose_bridge_width" Nose Detail false 50 "Ширина переносицы" "узкая" "широкая";
    NoseTipWidth "nose_tip_width" Nose Detail false 50 "Ширина кончика" "узкий" "широкий";
    Nostrils "nostrils" Nose Detail false 50 "Размер ноздрей" "узкие" "широкие";
    NostrilFlare "nostril_flare" Nose Detail false 50 "Крылья носа" "прижаты" "раздуты";
    NostrilAngle "nostril_angle" Nose Detail false 50 "Наклон ноздрей" "вниз" "вверх";
    Septum "septum" Nose Detail false 50 "Наклон перегородки" "вниз" "вверх";
    NosePinch "nose_pinch" Nose Detail false 50 "Сжатость носа" "нет" "сжат";

    // Рот
    MouthWidth "mouth_width" Mouth Main true 50 "Ширина рта" "узкий" "широкий";
    LipFullness "lip_fullness" Mouth Main true 50 "Полнота губ" "тонкие" "полные";
    LipShape "lip_shape" Mouth Detail true 50 "Форма губ" "ровные" "дугой";
    BowWidth "bow_width" Mouth Detail false 50 "Вершины верхней губы" "близко" "далеко";
    LipEnds "lip_ends" Mouth Detail false 50 "Губы к уголкам" "сходят на нет" "полные";
    LipLine "lip_line" Mouth Detail false 50 "Линия рта" "прямая" "волной";
    LipSplit "lip_split" Mouth Detail false 50 "Середина нижней губы" "выпуклая" "с ложбинкой";
    MouthHeight "mouth_height" Mouth Detail false 50 "Посадка рта" "ниже" "выше";
    MouthForward "mouth_forward" Mouth Detail false 50 "Выпирание рта" "утоплен" "выпирает";
    LipsOut "lips_out" Mouth Detail false 50 "Выпирание губ" "поджаты" "выпирают";
    MouthTall "mouth_tall" Mouth Detail false 50 "Высота рта" "плоский" "высокий";
    MouthCorners "mouth_corners" Mouth Detail false 50 "Уголки рта" "опущены" "приподняты";
    UpperLip "upper_lip" Mouth Detail false 50 "Верхняя губа" "тонкая" "полная";
    LowerLip "lower_lip" Mouth Detail false 50 "Нижняя губа" "тонкая" "полная";
    UpperLipMiddle "upper_lip_middle" Mouth Detail false 50 "Середина верхней губы" "опущена" "приподнята";
    Philtrum "philtrum" Mouth Detail false 50 "Желобок над губой" "плоский" "глубокий";
    Dimples "dimples" Mouth Detail false 50 "Ямочки у рта" "нет" "глубокие";
    LaughLines "laugh_lines" Mouth Detail false 50 "Носогубная складка" "нет" "глубокая";
    LipColor "lip_color" Mouth Color true 45 "Цвет губ" "бледные" "яркие";

    // Уши
    EarSize "ear_size" Ears Main true 50 "Размер ушей" "маленькие" "большие";
    EarOut "ear_out" Ears Main true 50 "Оттопыренность" "прижаты" "торчат";
    EarHeight "ear_height" Ears Detail false 50 "Посадка ушей" "ниже" "выше";
    EarPosition "ear_position" Ears Detail false 50 "Положение ушей" "назад" "вперёд";
    EarTilt "ear_tilt" Ears Detail false 50 "Наклон ушей" "назад" "вперёд";
    EarLobe "ear_lobe" Ears Detail false 50 "Мочки" "маленькие" "большие";
    EarPointed "ear_pointed" Ears Detail false 50 "Форма ушей" "круглые" "острые";

    // Кожа
    SkinTone "skin_tone" Skin Color true 70 "Тон кожи" "тёмный" "светлый";
    SkinWarmth "skin_warmth" Skin Color true 50 "Оттенок кожи" "розовый" "золотистый";
    Blush "blush" Skin Color true 45 "Румянец" "бледность" "румянец";
    Freckles "freckles" Skin Main true 0 "Веснушки" "нет" "много";
    Moles "moles" Skin Main true 0 "Родинки" "нет" "много";
    SkinAging "skin_aging" Skin Detail false 50 "Начало старения" "позднее" "раннее";
    AgeSag "age_sag" Skin Detail false 50 "Склонность к обвисанию" "слабая" "сильная";
    AgeDroop "age_droop" Skin Detail false 50 "Склонность к мешкам и складкам" "слабая" "сильная";
    AgeWrinkle "age_wrinkle" Skin Detail false 50 "Склонность к мелким морщинам" "слабая" "сильная";
    FreckleKind "freckle_kind" Skin Detail false 8 "Где веснушки" "" "";
    MoleKind "mole_kind" Skin Detail false 8 "Рисунок родинок" "" "";
    MolePlace "mole_place" Skin Detail false 50 "Место веснушек и родинок" "" "";
    Vitiligo "vitiligo" Skin Detail false 0 "Витилиго" "нет" "вся кожа";
    VitiligoKind "vitiligo_kind" Skin Detail false 10 "Вид витилиго" "" "";
    VitiligoPlace "vitiligo_place" Skin Detail false 50 "Место пятен витилиго" "" "";
    Albinism "albinism" Skin Detail false 0 "Альбинизм" "нет" "полный";
    AlbinismKind "albinism_kind" Skin Detail false 17 "Вид альбинизма" "" "";

    // Волосы
    HairDark "hair_dark" Hair Color true 70 "Тёмный пигмент" "светлые" "чёрные";
    HairRed "hair_red" Hair Color true 15 "Рыжий пигмент" "нет" "рыжие";
    HairCurl "hair_curl" Hair Detail true 25 "Завиток волос" "прямые" "тугие кудри";
    HairVolume "hair_volume" Hair Detail true 50 "Густота волос" "жидкие" "густые";
    BeardDensity "beard_density" Hair Detail false 60 "Густота бороды" "редкая" "густая";
    Graying "graying" Hair Detail false 50 "Седина" "поздняя" "ранняя";
    Balding "balding" Hair Detail false 0 "Склонность к облысению" "нет" "сильная";
    BaldingKind "balding_kind" Hair Detail false 40 "Откуда лысеет" "ото лба" "с макушки";
    BodyHair "body_hair" Hair Detail false 40 "Волосы на теле" "нет" "густые";
    BodyHairKind "body_hair_kind" Hair Detail false 25 "Рисунок волос на теле" "" "";

    // Тело
    Height "height" Body Main true 50 "Рост" "низкий" "высокий";
    Shoulders "shoulders" Body Main true 50 "Плечи" "узкие" "широкие";
    Hips "hips" Body Main true 50 "Таз" "узкий" "широкий";
    LegLength "leg_length" Body Main true 50 "Длина ног" "короткие" "длинные";
    NeckLength "neck_length" Body Main true 50 "Длина шеи" "короткая" "длинная";
    SexLook "sex_look" Body Detail true 50 "Черты пола" "мягче" "резче";
    NeckWidth "neck_width" Body Detail false 50 "Толщина шеи" "тонкая" "толстая";
    NeckForward "neck_forward" Body Detail false 50 "Наклон шеи" "назад" "вперёд";
    HeadForward "head_forward" Body Detail false 50 "Посадка головы" "назад" "вперёд";
    Nape "nape" Body Detail false 50 "Загривок" "плоский" "выпирает";
    Stoop "stoop" Body Detail false 50 "Сутулость в старости" "прямая спина" "горб";
    BoneThick "bone_thick" Body Detail true 50 "Толщина костей" "тонкие" "толстые";
    ShoulderSlope "shoulder_slope" Body Detail false 50 "Скат плеч" "прямые" "покатые";
    ChestWidth "chest_width" Body Detail false 50 "Ширина рёбер" "узкие" "широкие";
    ChestDepth "chest_depth" Body Detail false 50 "Глубина рёбер" "плоские" "бочкой";
    TorsoVshape "torso_vshape" Body Detail false 50 "Низ рёбер" "широкий" "клином";
    Sternum "sternum" Body Detail false 50 "Грудина" "воронкой" "килем";
    BackCurve "back_curve" Body Detail false 50 "Изгиб спины" "плоская" "прогиб";
    TorsoLength "torso_length" Body Detail false 50 "Поясница" "короткая" "длинная";
    Waist "waist" Body Detail false 50 "Талия" "узкая" "широкая";
    WaistHeight "waist_height" Body Detail false 50 "Посадка талии" "ниже" "выше";
    ArmLength "arm_length" Body Detail false 50 "Длина рук" "короткие" "длинные";
    Forearm "forearm" Body Detail false 50 "Предплечья" "короткие" "длинные";
    HandSize "hand_size" Body Detail false 50 "Кисти" "маленькие" "большие";
    FingerLength "finger_length" Body Detail false 50 "Длина пальцев" "короткие" "длинные";
    FingerWidth "finger_width" Body Detail false 50 "Толщина пальцев" "тонкие" "толстые";
    FootSize "foot_size" Body Detail false 50 "Стопы" "маленькие" "большие";
    LegStance "leg_stance" Body Detail false 50 "Постановка ног" "дугой" "коленями внутрь";

    // Полнота: куда уходит жир и как легко он набирается.
    Belly "belly" Fat Detail true 50 "Живот" "плоский" "пивной";
    Sides "sides" Fat Detail true 50 "Бока и спина" "подтянутые" "мягкие";
    Thighs "thighs" Fat Detail true 50 "Бёдра" "худые" "полные";
    Buttocks "buttocks" Fat Detail true 50 "Ягодицы" "плоские" "крупные";
    Limbs "limbs" Fat Detail true 50 "Руки и голени" "тонкие" "полные";
    FaceFat "face_fat" Fat Detail true 50 "Щёки и подбородок" "худые" "полные";
    Breast "breast" Fat Detail true 50 "Грудь" "маленькая" "большая";
    FatGain "fat_gain" Fat Detail true 50 "Набор жира" "трудно" "легко";
    MuscleGain "muscle_gain" Fat Detail true 50 "Набор мышц" "трудно" "легко";
    ObesityRisk "obesity_risk" Fat Detail true 0 "Склонность к ожирению" "нет" "сильная";

    // Мышцы: какие качались. 50 как общий ползунок мускулов. Детям не передаются.
    TrainNeck "train_neck" Muscles Detail true 50 "Шея и трапеция" "слабые" "сильные";
    TrainShoulders "train_shoulders" Muscles Detail true 50 "Плечи" "слабые" "сильные";
    TrainChest "train_chest" Muscles Detail true 50 "Грудные" "слабые" "сильные";
    TrainBack "train_back" Muscles Detail true 50 "Спина" "слабая" "сильная";
    TrainArms "train_arms" Muscles Detail true 50 "Руки" "слабые" "сильные";
    TrainCore "train_core" Muscles Detail true 50 "Пресс и бока" "слабые" "сильные";
    TrainSeat "train_seat" Muscles Detail true 50 "Ягодицы" "слабые" "сильные";
    TrainLegs "train_legs" Muscles Detail true 50 "Ноги" "слабые" "сильные";

    // Асимметрия: 50 = лицо ровное
    AsymBrows "asym_brows" Asymmetry Detail false 50 "Брови" "выше справа" "выше слева";
    AsymEyes "asym_eyes" Asymmetry Detail false 50 "Высота глаз" "выше справа" "выше слева";
    AsymEyeSize "asym_eye_size" Asymmetry Detail false 50 "Размер глаз" "больше справа" "больше слева";
    AsymNose "asym_nose" Asymmetry Detail false 50 "Нос" "сдвиг вправо" "сдвиг влево";
    AsymMouth "asym_mouth" Asymmetry Detail false 50 "Рот" "наклон вправо" "наклон влево";
    AsymJaw "asym_jaw" Asymmetry Detail false 50 "Подбородок" "сдвиг вправо" "сдвиг влево";
    AsymCheeks "asym_cheeks" Asymmetry Detail false 50 "Щёки" "полнее справа" "полнее слева";
    AsymSag "asym_sag" Asymmetry Detail false 58 "Обвисание в старости" "сильнее справа" "сильнее слева";
    AsymEars "asym_ears" Asymmetry Detail false 50 "Уши" "крупнее справа" "крупнее слева";
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_are_unique_and_resolve() {
        let ids: HashSet<_> = Slider::ALL.iter().map(|s| s.info().id).collect();
        assert_eq!(ids.len(), COUNT);
        for s in Slider::ALL {
            assert_eq!(Slider::from_id(s.info().id), Some(s));
        }
    }

    #[test]
    fn every_group_has_simple_or_detail_sliders() {
        for g in Group::ALL {
            assert!(Slider::ALL.iter().any(|s| s.info().group == g), "{}", g.name());
        }
    }
}
