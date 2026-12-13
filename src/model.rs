use chrono::{DateTime, Datelike, Days, Local, NaiveDate, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    env, fs, io,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
};
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Storage::FileSystem::{
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};

pub const MIN_HEIGHT: u32 = 148;
pub const MAX_HEIGHT: u32 = 750;
pub const TREE_RATIO: f32 = 0.82;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement {
    right: f64,
    bottom: f64,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            right: 1.0,
            bottom: 1.0,
        }
    }
}

impl Placement {
    pub fn origin(self, work: RECT, inset: i32, (width, height): (i32, i32)) -> POINT {
        let left = work.left + inset;
        let top = work.top + inset;
        let right = (work.right - inset).max(left);
        let bottom = (work.bottom - inset).max(top);
        POINT {
            x: (left + (self.right.clamp(0.0, 1.0) * f64::from(right - left)).round() as i32
                - width)
                .clamp(left, (right - width).max(left)),
            y: (top + (self.bottom.clamp(0.0, 1.0) * f64::from(bottom - top)).round() as i32
                - height)
                .clamp(top, (bottom - height).max(top)),
        }
    }

    pub fn from_origin(work: RECT, inset: i32, (width, height): (i32, i32), origin: POINT) -> Self {
        let left = work.left + inset;
        let top = work.top + inset;
        let right = (work.right - inset).max(left + 1);
        let bottom = (work.bottom - inset).max(top + 1);
        let x = origin.x.clamp(left, (right - width).max(left));
        let y = origin.y.clamp(top, (bottom - height).max(top));
        Self {
            right: f64::from(x + width - left) / f64::from(right - left),
            bottom: f64::from(y + height - top) / f64::from(bottom - top),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Classic,
    Retro,
}

impl Theme {
    pub fn index(self) -> usize {
        if self == Self::Classic { 0 } else { 1 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum OrnamentKind {
    Ruby,
    Gold,
    Ice,
    Snowflake,
    Cane,
    Wood,
    Blush,
    GlassCone,
    Icicle,
    Cottage,
    Painted,
    Cosmonaut,
    Bird,
    #[serde(alias = "SquirrelCone")]
    Acorn,
    VelvetBow,
    MilkGlass,
    CopperCone,
    Flamingo,
    Convertible,
    Palm,
    PearlShell,
    DiscoBall,
    KeyFob,
    Helicopter,
    RollerSkate,
    Cassette,
    BeachHotel,
    Cocktail,
    NeonHeart,
    BrassBell,
    CrystalDrop,
    Gift,
    Mushroom,
    GlassClock,
    FeltMitten,
    PearlDrop,
    BerrySprig,
    ForestLantern,
    SnowGlobe,
}

impl OrnamentKind {
    pub const ALL: [(Self, &'static str); 39] = [
        (Self::Ruby, "Рубин"),
        (Self::Gold, "Золото"),
        (Self::Ice, "Лёд"),
        (Self::Snowflake, "Снежинка"),
        (Self::Cane, "Леденец"),
        (Self::Wood, "Звезда"),
        (Self::Blush, "Розовый"),
        (Self::GlassCone, "Шишка"),
        (Self::Icicle, "Сосулька"),
        (Self::Cottage, "Домик"),
        (Self::Painted, "Роспись"),
        (Self::Cosmonaut, "Космонавт"),
        (Self::Bird, "Снегирь"),
        (Self::Acorn, "Жёлудь"),
        (Self::VelvetBow, "Бархат"),
        (Self::MilkGlass, "Молочный"),
        (Self::CopperCone, "Шишка"),
        (Self::Flamingo, "Фламинго"),
        (Self::Convertible, "Кабриолет"),
        (Self::Palm, "Пальма"),
        (Self::PearlShell, "Ракушка"),
        (Self::DiscoBall, "Диско-шар"),
        (Self::KeyFob, "Брелок 31"),
        (Self::Helicopter, "Вертолёт"),
        (Self::RollerSkate, "Ролик"),
        (Self::Cassette, "Кассета"),
        (Self::BeachHotel, "Отель"),
        (Self::Cocktail, "Коктейль"),
        (Self::NeonHeart, "Сердце"),
        (Self::BrassBell, "Колокол"),
        (Self::CrystalDrop, "Кристалл"),
        (Self::Gift, "Подарок"),
        (Self::Mushroom, "Гриб"),
        (Self::GlassClock, "Часы"),
        (Self::FeltMitten, "Варежка"),
        (Self::PearlDrop, "Жемчуг"),
        (Self::BerrySprig, "Ягоды"),
        (Self::ForestLantern, "Фонарь"),
        (Self::SnowGlobe, "Снежный шар"),
    ];

    pub fn is_vintage(self) -> bool {
        matches!(
            self,
            Self::GlassCone
                | Self::Icicle
                | Self::Cottage
                | Self::Painted
                | Self::Cosmonaut
                | Self::Bird
                | Self::Mushroom
                | Self::GlassClock
        )
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|(candidate, _)| *candidate == self)
            .unwrap()
    }

    pub fn is_textured(self) -> bool {
        matches!(
            self,
            Self::VelvetBow
                | Self::MilkGlass
                | Self::CopperCone
                | Self::FeltMitten
                | Self::PearlDrop
                | Self::BerrySprig
        )
    }

    pub fn uses_bitmap_in_retro(self) -> bool {
        self.is_vintage()
            || self.is_textured()
            || self.is_coastal()
            || matches!(
                self,
                Self::Acorn
                    | Self::BrassBell
                    | Self::CrystalDrop
                    | Self::Gift
                    | Self::ForestLantern
                    | Self::SnowGlobe
            )
    }

    pub fn is_coastal(self) -> bool {
        matches!(
            self,
            Self::Flamingo
                | Self::Convertible
                | Self::Palm
                | Self::PearlShell
                | Self::DiscoBall
                | Self::KeyFob
                | Self::Helicopter
                | Self::RollerSkate
                | Self::Cassette
                | Self::BeachHotel
                | Self::Cocktail
                | Self::NeonHeart
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ornament {
    pub kind: OrnamentKind,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    #[serde(default = "ornament_size")]
    pub size: u8,
    #[serde(default)]
    pub behind: bool,
}

const fn ornament_size() -> u8 {
    100
}

impl Ornament {
    pub fn new(kind: OrnamentKind, x: f32, y: f32) -> Self {
        Self {
            kind,
            x,
            y,
            angle: 0.0,
            size: ornament_size(),
            behind: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Topper {
    #[default]
    Star,
    Snowflake,
    None,
    Finial,
    Bow,
    Moon,
    GasSign,
    NeonSix,
    PolarStar,
}

impl Topper {
    pub const ALL: [(Self, &'static str); 9] = [
        (Self::Star, "Звезда"),
        (Self::PolarStar, "Полярная звезда"),
        (Self::Snowflake, "Снежинка"),
        (Self::Finial, "Стеклянный шпиль"),
        (Self::Bow, "Бант"),
        (Self::Moon, "Полумесяц"),
        (Self::GasSign, "Знак «ГАЗ»"),
        (Self::NeonSix, "Неоновая VI"),
        (Self::None, "Без верхушки"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Lights {
    #[default]
    Warm,
    Ice,
    Multicolor,
    Custom,
    Coastal,
}

impl Lights {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Warm, "Тёплая"),
        (Self::Ice, "Ледяная"),
        (Self::Multicolor, "Цветная"),
        (Self::Custom, "Свой цвет"),
        (Self::Coastal, "Неоновая"),
    ];

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|(color, _)| *color == self)
            .unwrap()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Garland {
    Steady,
    #[default]
    Breathe,
    Shimmer,
    Wave,
    Sparkle,
    Fireflies,
}

impl Garland {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::Steady, "Ровный свет"),
        (Self::Breathe, "Дыхание"),
        (Self::Shimmer, "Перелив"),
        (Self::Wave, "Волна"),
        (Self::Sparkle, "Искры"),
        (Self::Fireflies, "Светлячки"),
    ];

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|(mode, _)| *mode == self)
            .unwrap()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Classic,
    Retro,
    Frost,
    Scandi,
    Champagne,
    Vintage,
    Blank,
    Trend2027,
    Kitsch,
    Coastal,
}

impl Look {
    pub const ALL: [(Self, &'static str, &'static str); 10] = [
        (Self::Classic, "Классика", "Рубин и золото"),
        (Self::Retro, "Ретро", "Цветные лампочки"),
        (Self::Frost, "Иней", "Стекло и серебро"),
        (Self::Scandi, "Сканди", "Дерево и янтарь"),
        (Self::Champagne, "Шампань", "Розовое стекло"),
        (Self::Vintage, "Из детства", "Советское стекло"),
        (Self::Trend2027, "Тренд 2027", "Бархат и медь"),
        (Self::Kitsch, "Китч", "Яркие фигурки"),
        (Self::Coastal, "Неоновое побережье", "Розовый и бирюза"),
        (Self::Blank, "Пустая ёлка", "Оформить с нуля"),
    ];

    pub fn theme(self, current: Theme) -> Theme {
        match self {
            Self::Retro => Theme::Retro,
            Self::Blank => current,
            _ => Theme::Classic,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Silhouette {
    #[default]
    Spruce,
    Fir,
    Pine,
}

impl Silhouette {
    pub const ALL: [Self; 3] = [Self::Spruce, Self::Fir, Self::Pine];

    pub fn branch_width(self) -> f32 {
        match self {
            Self::Spruce => 1.0,
            Self::Fir => 0.71,
            Self::Pine => 1.08,
        }
    }

    pub fn topper_anchor(self) -> [f32; 2] {
        match self {
            Self::Spruce => [0.500, 0.058],
            Self::Fir => [0.515, 0.065],
            Self::Pine => [0.536, 0.065],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Stand {
    #[default]
    Original,
    Cross,
    Basket,
    Burlap,
    ArtDeco,
}

impl Stand {
    pub const ALL: [Self; 5] = [
        Self::Original,
        Self::Cross,
        Self::Basket,
        Self::Burlap,
        Self::ArtDeco,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum SquirrelMode {
    #[default]
    Off,
    Hover,
    Rare,
}

impl SquirrelMode {
    pub const ALL: [Self; 3] = [Self::Off, Self::Hover, Self::Rare];
}

pub const MAX_STRAND_POINTS: usize = 48;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Strand {
    pub points: Vec<[f32; 2]>,
    pub density: u8,
    pub lights: Option<Lights>,
    pub mode: Option<Garland>,
}

impl Default for Strand {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            density: 18,
            lights: None,
            mode: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Design {
    pub ornaments: Vec<Ornament>,
    pub topper: Topper,
    pub topper_offset: [f32; 2],
    pub lights: Lights,
    pub brightness: u8,
    pub glow: u8,
    pub speed: u8,
    pub custom_light: [u8; 3],
    #[serde(default)]
    pub mode: Garland,
    pub animate: bool,
    #[serde(default)]
    pub december_lights: bool,
    pub snow: bool,
    pub snow_density: u8,
    pub silhouette: Silhouette,
    pub dim_needles: bool,
    pub stand: Stand,
    pub presents: bool,
    pub strands: Vec<Strand>,
}

impl Default for Design {
    fn default() -> Self {
        Self::preset(Look::Classic)
    }
}

impl Design {
    pub fn topper_center(&self) -> [f32; 2] {
        let [x, y] = self.silhouette.topper_anchor();
        [
            (x + self.topper_offset[0]).clamp(0.09, 0.91),
            (y + self.topper_offset[1]).clamp(0.058, 0.88),
        ]
    }

    pub fn move_topper(&mut self, x: f32, y: f32) {
        let [ax, ay] = self.silhouette.topper_anchor();
        self.topper_offset = [x.clamp(0.09, 0.91) - ax, y.clamp(0.058, 0.88) - ay];
    }

    pub fn preset(look: Look) -> Self {
        use OrnamentKind::*;
        let (layout, topper, lights, mode, brightness, glow) = match look {
            Look::Classic => (
                &[
                    (BrassBell, 0.48, 0.237, 106, -7.0),
                    (Ruby, 0.57, 0.320, 105, 6.0),
                    (Gold, 0.395, 0.378, 101, -9.0),
                    (Cane, 0.52, 0.433, 112, 11.0),
                    (Ruby, 0.32, 0.500, 110, -7.0),
                    (Gift, 0.66, 0.500, 111, 6.0),
                    (Gold, 0.56, 0.565, 112, 2.0),
                    (BrassBell, 0.41, 0.602, 120, -11.0),
                    (Ruby, 0.72, 0.659, 114, 10.0),
                    (Cane, 0.258, 0.708, 112, -14.0),
                    (MilkGlass, 0.57, 0.702, 100, -4.0),
                    (Gift, 0.74, 0.810, 126, 7.0),
                    (Ruby, 0.355, 0.808, 115, -5.0),
                    (BrassBell, 0.52, 0.839, 115, 5.0),
                ][..],
                Topper::Star,
                Lights::Warm,
                Garland::Wave,
                83,
                66,
            ),
            Look::Retro => (
                &[
                    (Ice, 0.52, 0.253, 125, 0.0),
                    (Cane, 0.41, 0.344, 135, -5.0),
                    (Gold, 0.63, 0.391, 135, 0.0),
                    (Ruby, 0.51, 0.465, 142, 0.0),
                    (Snowflake, 0.32, 0.498, 146, 0.0),
                    (Gift, 0.67, 0.549, 110, 0.0),
                    (Ice, 0.43, 0.597, 142, 0.0),
                    (Cane, 0.54, 0.671, 132, 7.0),
                    (Gold, 0.24, 0.672, 139, 0.0),
                    (Ruby, 0.75, 0.697, 142, 0.0),
                    (Wood, 0.33, 0.793, 150, 0.0),
                    (Gold, 0.61, 0.798, 145, 0.0),
                    (Gift, 0.48, 0.853, 107, 0.0),
                    (Ice, 0.77, 0.835, 123, 0.0),
                ][..],
                Topper::Star,
                Lights::Multicolor,
                Garland::Wave,
                88,
                46,
            ),
            Look::Frost => (
                &[
                    (CrystalDrop, 0.512, 0.244, 108, 3.0),
                    (Ice, 0.447, 0.349, 113, -6.0),
                    (Snowflake, 0.573, 0.403, 126, 7.0),
                    (Icicle, 0.391, 0.481, 107, -8.0),
                    (MilkGlass, 0.497, 0.521, 99, 4.0),
                    (Ice, 0.636, 0.557, 115, 10.0),
                    (CrystalDrop, 0.564, 0.616, 123, 4.0),
                    (Snowflake, 0.367, 0.644, 136, -9.0),
                    (Ice, 0.436, 0.751, 111, -6.0),
                    (Icicle, 0.664, 0.740, 114, 7.0),
                    (CrystalDrop, 0.542, 0.813, 125, -4.0),
                    (Snowflake, 0.704, 0.833, 121, 8.0),
                ][..],
                Topper::Snowflake,
                Lights::Ice,
                Garland::Shimmer,
                79,
                63,
            ),
            Look::Scandi => (
                &[
                    (Wood, 0.505, 0.267, 121, -8.0),
                    (CopperCone, 0.604, 0.365, 96, 10.0),
                    (MilkGlass, 0.367, 0.420, 104, -10.0),
                    (FeltMitten, 0.495, 0.490, 122, -8.0),
                    (Wood, 0.669, 0.555, 112, 8.0),
                    (CopperCone, 0.314, 0.570, 113, -11.0),
                    (MilkGlass, 0.575, 0.672, 111, 4.0),
                    (Wood, 0.374, 0.726, 120, -4.0),
                    (FeltMitten, 0.721, 0.741, 126, 13.0),
                    (CopperCone, 0.459, 0.813, 108, 6.0),
                    (MilkGlass, 0.260, 0.816, 103, -8.0),
                ][..],
                Topper::Star,
                Lights::Warm,
                Garland::Steady,
                65,
                36,
            ),
            Look::Champagne => (
                &[
                    (PearlDrop, 0.477, 0.238, 112, -6.0),
                    (Blush, 0.583, 0.333, 107, 7.0),
                    (Gold, 0.418, 0.391, 104, -8.0),
                    (MilkGlass, 0.590, 0.472, 110, 3.0),
                    (PearlDrop, 0.332, 0.503, 125, -10.0),
                    (Blush, 0.481, 0.546, 118, -3.0),
                    (BrassBell, 0.685, 0.572, 109, 9.0),
                    (Gold, 0.575, 0.648, 104, 6.0),
                    (MilkGlass, 0.306, 0.690, 116, -8.0),
                    (PearlDrop, 0.744, 0.733, 127, 8.0),
                    (Blush, 0.431, 0.754, 115, -5.0),
                    (Gold, 0.669, 0.813, 117, 6.0),
                    (BrassBell, 0.312, 0.833, 106, -8.0),
                    (MilkGlass, 0.494, 0.863, 105, 5.0),
                ][..],
                Topper::Star,
                Lights::Custom,
                Garland::Sparkle,
                78,
                61,
            ),
            Look::Vintage => (
                &[
                    (GlassClock, 0.478, 0.248, 115, -6.0),
                    (Icicle, 0.563, 0.331, 109, 13.0),
                    (Bird, 0.390, 0.383, 121, -6.0),
                    (Painted, 0.521, 0.459, 111, 6.0),
                    (GlassCone, 0.332, 0.508, 109, -12.0),
                    (Cottage, 0.657, 0.510, 121, 7.0),
                    (Cosmonaut, 0.442, 0.596, 141, -8.0),
                    (Mushroom, 0.581, 0.625, 127, 5.0),
                    (Icicle, 0.749, 0.672, 118, 12.0),
                    (GlassClock, 0.285, 0.697, 117, -9.0),
                    (GlassCone, 0.482, 0.737, 115, 5.0),
                    (Painted, 0.700, 0.785, 111, 7.0),
                    (Cottage, 0.345, 0.826, 117, -6.0),
                    (Bird, 0.581, 0.850, 130, 4.0),
                ][..],
                Topper::Finial,
                Lights::Multicolor,
                Garland::Breathe,
                78,
                53,
            ),
            Look::Trend2027 => (
                &[
                    (MilkGlass, 0.470, 0.235, 109, -6.0),
                    (CopperCone, 0.579, 0.317, 114, 8.0),
                    (BerrySprig, 0.399, 0.374, 119, -14.0),
                    (PearlDrop, 0.591, 0.447, 105, 6.0),
                    (VelvetBow, 0.447, 0.490, 144, -4.0),
                    (Ruby, 0.68, 0.555, 109, 9.0),
                    (CopperCone, 0.316, 0.572, 117, -10.0),
                    (MilkGlass, 0.526, 0.606, 111, 4.0),
                    (BerrySprig, 0.696, 0.683, 127, 10.0),
                    (Ruby, 0.386, 0.711, 117, -6.0),
                    (PearlDrop, 0.247, 0.757, 122, -8.0),
                    (VelvetBow, 0.586, 0.789, 150, 5.0),
                    (CopperCone, 0.770, 0.807, 121, 10.0),
                    (MilkGlass, 0.397, 0.847, 108, -5.0),
                ][..],
                Topper::Bow,
                Lights::Custom,
                Garland::Breathe,
                73,
                58,
            ),
            Look::Kitsch => (
                &[
                    (DiscoBall, 0.471, 0.239, 110, -5.0),
                    (Cane, 0.581, 0.321, 133, 13.0),
                    (Mushroom, 0.387, 0.370, 130, -9.0),
                    (Ice, 0.53, 0.436, 139, 5.0),
                    (Flamingo, 0.673, 0.488, 143, 9.0),
                    (GlassClock, 0.334, 0.510, 125, -7.0),
                    (Cosmonaut, 0.493, 0.565, 147, 6.0),
                    (Painted, 0.647, 0.617, 131, -7.0),
                    (FeltMitten, 0.290, 0.638, 128, -14.0),
                    (PearlShell, 0.408, 0.701, 136, -8.0),
                    (Gold, 0.556, 0.692, 118, 6.0),
                    (NeonHeart, 0.735, 0.731, 143, 10.0),
                    (Cottage, 0.256, 0.780, 137, -8.0),
                    (Bird, 0.476, 0.810, 150, -3.0),
                    (RollerSkate, 0.637, 0.843, 143, 5.0),
                ][..],
                Topper::Finial,
                Lights::Multicolor,
                Garland::Sparkle,
                93,
                63,
            ),
            Look::Coastal => (
                &[
                    (Flamingo, 0.46, 0.245, 128, 0.0),
                    (Helicopter, 0.56, 0.336, 150, 0.0),
                    (KeyFob, 0.37, 0.400, 118, 0.0),
                    (Palm, 0.66, 0.435, 128, 0.0),
                    (PearlShell, 0.28, 0.507, 123, 0.0),
                    (Cassette, 0.48, 0.533, 127, 0.0),
                    (RollerSkate, 0.72, 0.574, 128, 0.0),
                    (Convertible, 0.37, 0.626, 145, 0.0),
                    (BeachHotel, 0.56, 0.683, 131, 0.0),
                    (DiscoBall, 0.22, 0.735, 125, 0.0),
                    (Cocktail, 0.72, 0.767, 129, 0.0),
                    (NeonHeart, 0.40, 0.833, 130, 0.0),
                ][..],
                Topper::NeonSix,
                Lights::Coastal,
                Garland::Shimmer,
                85,
                73,
            ),
            Look::Blank => (&[][..], Topper::None, Lights::Warm, Garland::Steady, 0, 55),
        };
        let ornaments = layout
            .iter()
            .map(|&(kind, x, y, size, angle)| Ornament {
                size,
                angle: (angle as f32).rem_euclid(360.0),
                ..Ornament::new(kind, x, y)
            })
            .collect();
        Self {
            ornaments,
            topper,
            topper_offset: [0.0; 2],
            lights,
            brightness,
            glow,
            speed: match look {
                Look::Classic => 75,
                Look::Coastal => 60,
                _ => 100,
            },
            custom_light: match look {
                Look::Trend2027 => [255, 188, 128],
                Look::Champagne => [255, 211, 178],
                _ => [255, 199, 107],
            },
            mode,
            animate: mode != Garland::Steady,
            december_lights: false,
            snow: false,
            snow_density: 32,
            silhouette: match look {
                Look::Frost => Silhouette::Fir,
                Look::Scandi | Look::Coastal => Silhouette::Pine,
                _ => Silhouette::Spruce,
            },
            dim_needles: matches!(look, Look::Frost | Look::Coastal),
            stand: match look {
                Look::Vintage => Stand::Cross,
                Look::Trend2027 => Stand::Basket,
                Look::Scandi => Stand::Burlap,
                Look::Coastal => Stand::ArtDeco,
                _ => Stand::Original,
            },
            presents: matches!(look, Look::Vintage | Look::Kitsch),
            strands: Vec::new(),
        }
    }

    pub fn effective_mode(&self) -> Garland {
        if self.animate {
            self.mode
        } else {
            Garland::Steady
        }
    }

    pub fn lights_move(&self) -> bool {
        self.brightness != 0
            && if self.strands.is_empty() {
                self.effective_mode() != Garland::Steady
            } else {
                self.strands.iter().any(|strand| {
                    strand.mode.unwrap_or_else(|| self.effective_mode()) != Garland::Steady
                })
            }
    }

    pub fn rewards_move(&self) -> bool {
        self.topper == Topper::PolarStar
            || self.ornaments.iter().any(|ornament| {
                matches!(
                    ornament.kind,
                    OrnamentKind::Acorn | OrnamentKind::ForestLantern | OrnamentKind::SnowGlobe
                )
            })
    }

    fn normalize(&mut self) {
        self.brightness = self.brightness.min(100);
        self.glow = self.glow.min(100);
        self.speed = self.speed.clamp(50, 200);
        self.snow_density = self.snow_density.clamp(8, 56);
        self.topper_offset = self.topper_offset.map(|value| {
            if value.is_finite() {
                value.clamp(-0.85, 0.85)
            } else {
                0.0
            }
        });
        for strand in &mut self.strands {
            strand.density = strand.density.clamp(2, 36);
            strand
                .points
                .retain(|point| point.iter().all(|v| v.is_finite()));
            strand.points.truncate(MAX_STRAND_POINTS);
            for point in &mut strand.points {
                *point = point.map(|v| v.clamp(0.0, 1.0));
            }
        }
        self.strands.retain(|strand| strand.points.len() >= 2);
        self.ornaments
            .retain(|item| item.x.is_finite() && item.y.is_finite() && item.angle.is_finite());
        self.ornaments.truncate(100);
        for item in &mut self.ornaments {
            item.x = item.x.clamp(0.05, 0.95);
            item.y = item.y.clamp(0.12, 0.94);
            item.angle = item.angle.rem_euclid(360.0);
            item.size = item.size.clamp(60, 150);
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedDesign {
    pub name: String,
    pub theme: Theme,
    pub design: Design,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reminder {
    pub hour: u32,
    pub minute: u32,
    pub label: String,
    pub lunch: bool,
}

impl Reminder {
    fn new(hour: u32, minute: u32, label: &str, lunch: bool) -> Self {
        Self {
            hour,
            minute,
            label: label.into(),
            lunch,
        }
    }

    pub fn time(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

fn original_reminders() -> [Reminder; 3] {
    [
        Reminder::new(10, 0, "Перерыв", false),
        Reminder::new(12, 0, "Обед", true),
        Reminder::new(15, 0, "Перерыв", false),
    ]
}

fn end_of_day_reminders() -> [Reminder; 2] {
    [
        Reminder::new(16, 30, "Заполняем трудозатраты", false),
        Reminder::new(17, 0, "Домой", false),
    ]
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ReminderScreen {
    #[default]
    Tree,
    Foreground,
    Fixed(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // On a failed read, automatic saves (including the update check) must
    // not replace an unreadable or newer profile with default settings.
    #[serde(skip)]
    protected_source: Option<PathBuf>,
    pub version: u32,
    pub theme: Theme,
    pub designs: [Design; 2],
    pub saved: Vec<SavedDesign>,
    pub height: u32,
    pub monitor: String,
    pub placement: Placement,
    pub hidden: bool,
    pub plaque: bool,
    pub detailed: bool,
    pub reminders_enabled: bool,
    pub weekdays: [bool; 7],
    pub reminders: Vec<Reminder>,
    pub fullscreen: bool,
    pub sound: bool,
    pub reminder_screen: ReminderScreen,
    pub squirrel: SquirrelMode,
    pub squirrel_days: BTreeSet<String>,
    pub dark_settings: bool,
    pub updates: crate::updates::Preferences,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            protected_source: None,
            version: 2,
            theme: Theme::Classic,
            designs: [Design::default(), Design::preset(Look::Retro)],
            saved: Vec::new(),
            height: 200,
            monitor: String::new(),
            placement: Placement::default(),
            hidden: false,
            plaque: false,
            detailed: false,
            reminders_enabled: true,
            weekdays: [true, true, true, true, true, false, false],
            reminders: original_reminders()
                .into_iter()
                .chain(end_of_day_reminders())
                .collect(),
            fullscreen: false,
            sound: false,
            reminder_screen: ReminderScreen::Tree,
            squirrel: SquirrelMode::Off,
            squirrel_days: BTreeSet::new(),
            dark_settings: false,
            updates: Default::default(),
        }
    }
}

impl Settings {
    pub fn current_builtin(&self) -> Option<Look> {
        let mut current = self.design().clone();
        current.normalize();
        Look::ALL.iter().find_map(|&(look, _, _)| {
            if look.theme(self.theme) != self.theme {
                return None;
            }
            let mut candidate = Design::preset(look);
            candidate.normalize();
            (current == candidate).then_some(look)
        })
    }

    pub fn design(&self) -> &Design {
        &self.designs[self.theme.index()]
    }

    pub fn design_mut(&mut self) -> &mut Design {
        &mut self.designs[self.theme.index()]
    }

    pub fn load(path: &Path) -> (Self, Option<String>) {
        let fallback = |message| {
            (
                Self {
                    protected_source: Some(path.to_owned()),
                    reminders_enabled: false,
                    ..Self::default()
                },
                Some(message),
            )
        };
        match fs::read(path) {
            Ok(bytes) => match serde_json::from_slice::<Self>(&bytes) {
                Ok(mut settings) if matches!(settings.version, 1 | 2) => {
                    if settings.version == 1 {
                        if settings.reminders == original_reminders() {
                            settings.reminders.extend(end_of_day_reminders());
                        }
                        settings.version = 2;
                    }
                    settings.updates.clear_incompatible_release();
                    settings.height = settings.height.clamp(MIN_HEIGHT, MAX_HEIGHT);
                    settings.saved.truncate(50);
                    for design in &mut settings.designs {
                        design.normalize();
                    }
                    for preset in &mut settings.saved {
                        preset.design.normalize();
                        preset.name = preset.name.chars().take(40).collect();
                    }
                    for reminder in &mut settings.reminders {
                        reminder.hour = reminder.hour.min(23);
                        reminder.minute = reminder.minute.min(59);
                        reminder.label = reminder.label.chars().take(60).collect();
                    }
                    (settings, None)
                }
                _ => fallback("Открыто исходное оформление. Проверьте файл настроек.".into()),
            },
            // Do not change the serde defaults: existing profiles without the flag
            // must keep their schedule. Only a genuinely new profile is opt-in.
            Err(error) if error.kind() == io::ErrorKind::NotFound => (
                Self {
                    reminders_enabled: false,
                    ..Self::default()
                },
                None,
            ),
            Err(error) => fallback(format!("Ошибка чтения настроек. {error}")),
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        // A failed migration must not create settings-v2.json either: it
        // would mask the recoverable legacy profile on the next launch.
        if self.protected_source.is_some() {
            return Err(io::Error::other(
                "Проверьте исходный файл настроек и перезапустите «Ёлочку».",
            ));
        }
        let directory = path
            .parent()
            .ok_or_else(|| io::Error::other("Путь настроек"))?;
        fs::create_dir_all(directory)?;
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temporary, serde_json::to_vec_pretty(self)?)?;
        let temporary = wide_path(&temporary);
        let path = wide_path(path);
        let result = unsafe {
            MoveFileExW(
                temporary.as_ptr(),
                path.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if result == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

pub fn config_path() -> io::Result<PathBuf> {
    let profile = env::var_os("LOCALAPPDATA").ok_or_else(|| io::Error::other("LOCALAPPDATA"))?;
    Ok(PathBuf::from(profile)
        .join("Elochka")
        .join("settings-v2.json"))
}

pub fn config_source(path: &Path) -> PathBuf {
    if matches!(path.try_exists(), Ok(false)) {
        path.with_file_name("settings.json")
    } else {
        path.to_owned()
    }
}

pub fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16()
        .filter(|&code| code != 0)
        .chain([0])
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scheduled {
    pub at: DateTime<Local>,
    pub index: usize,
}

pub fn reminder_grace() -> chrono::Duration {
    chrono::Duration::seconds(15)
}

pub fn next_after_resume(settings: &Settings, now: DateTime<Local>) -> Option<Scheduled> {
    // next_reminder is strictly after its input. Include the grace boundary.
    next_reminder(
        settings,
        now - reminder_grace() - chrono::Duration::nanoseconds(1),
    )
}

pub fn next_reminder(settings: &Settings, now: DateTime<Local>) -> Option<Scheduled> {
    if !settings.reminders_enabled {
        return None;
    }
    for offset in 0..=7 {
        let date = now.date_naive().checked_add_days(Days::new(offset))?;
        if !settings.weekdays[date.weekday().num_days_from_monday() as usize] {
            continue;
        }
        if let Some(event) = settings
            .reminders
            .iter()
            .enumerate()
            .filter_map(|(index, reminder)| {
                let time = date.and_hms_opt(reminder.hour, reminder.minute, 0)?;
                let at = Local.from_local_datetime(&time).earliest()?;
                (at > now).then_some(Scheduled { at, index })
            })
            .min_by_key(|event| event.at)
        {
            return Some(event);
        }
    }
    None
}

pub fn december_day(now: DateTime<Local>) -> u32 {
    if now.month() == 12 { now.day() } else { 0 }
}

pub fn countdown(now: DateTime<Local>, detailed: bool) -> String {
    if now.month() == 1 && now.day() == 1 {
        return "С Новым годом!".into();
    }
    let target = NaiveDate::from_ymd_opt(now.year() + 1, 1, 1)
        .and_then(|date| date.and_hms_opt(0, 0, 0))
        .and_then(|time| Local.from_local_datetime(&time).earliest());
    let millis = target.map_or(0, |target| (target - now).num_milliseconds().max(0));
    let seconds = (millis + 999) / 1_000;
    let minutes = (seconds + 59) / 60;
    if detailed {
        return format!(
            "{:02}:{:02}:{:02}",
            minutes / 1440,
            minutes / 60 % 24,
            minutes % 60
        );
    }
    let (count, word) = if seconds >= 86_400 {
        let days = (seconds + 86_399) / 86_400;
        let word = match (days % 10, days % 100) {
            (1, n) if n != 11 => "день",
            (2..=4, n) if !(12..=14).contains(&n) => "дня",
            _ => "дней",
        };
        (days, word)
    } else if seconds >= 3_600 {
        ((seconds + 3_599) / 3_600, "ч")
    } else {
        ((seconds + 59) / 60, "мин")
    };
    format!("{count} {word}")
}

pub fn until_next_minute(now: DateTime<Local>) -> u32 {
    60_000 - now.second() * 1_000 - now.nanosecond() / 1_000_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn earlier_designs_keep_their_ornaments_and_static_lights() {
        let design: Design = serde_json::from_str(
            r#"{"animate":false,"brightness":75,"ornaments":[{"kind":"Ruby","x":0.5,"y":0.45,"angle":12}]}"#,
        ).unwrap();
        assert_eq!(design.effective_mode(), Garland::Steady);
        assert_eq!(design.brightness, 75);
        assert_eq!(design.ornaments[0].size, 100);
        assert_eq!(design.ornaments[0].angle, 12.0);
        assert!(!design.snow);
    }

    #[test]
    fn old_squirrel_prizes_load_as_acorns() {
        let prize: OrnamentKind = serde_json::from_str(r#""SquirrelCone""#).unwrap();
        assert_eq!(prize, OrnamentKind::Acorn);
        assert_eq!(serde_json::to_string(&prize).unwrap(), r#""Acorn""#);
        assert!(!prize.is_vintage());
    }

    #[test]
    fn coastal_preset_places_each_toy_once_with_dimmed_needles() {
        let preset = Design::preset(Look::Coastal);
        let catalog: BTreeSet<_> = OrnamentKind::ALL
            .iter()
            .filter_map(|(kind, _)| kind.is_coastal().then_some(kind.index()))
            .collect();
        let arranged: BTreeSet<_> = preset
            .ornaments
            .iter()
            .map(|item| item.kind.index())
            .collect();
        assert_eq!(arranged, catalog);
        assert_eq!(preset.ornaments.len(), arranged.len());
        assert!(preset.dim_needles);
        assert!(!Design::default().dim_needles);
    }

    #[test]
    fn built_in_presets_space_matching_ornaments_apart() {
        for (look, title, _) in Look::ALL {
            let design = Design::preset(look);
            for (index, a) in design.ornaments.iter().enumerate() {
                for b in &design.ornaments[index + 1..] {
                    let spacing = ((a.x - b.x) * TREE_RATIO).hypot(a.y - b.y);
                    let minimum = if a.kind == b.kind { 0.17 } else { 0.083 };
                    assert!(spacing >= minimum, "{title}: {a:?} близко к {b:?}");
                }
            }
        }
    }

    #[test]
    fn restored_builtin_is_recognized_until_its_design_changes() {
        let mut settings = Settings::default();
        assert_eq!(settings.current_builtin(), Some(Look::Classic));
        let design = settings.design_mut();
        *design = Design::preset(Look::Coastal);
        design.normalize();
        assert_eq!(settings.current_builtin(), Some(Look::Coastal));
        settings.design_mut().snow = true;
        assert_eq!(settings.current_builtin(), None);
    }

    #[test]
    fn topper_placement_moves_with_the_crown_and_stays_inside_the_image() {
        let mut design = Design::preset(Look::Classic);
        design.silhouette = Silhouette::Pine;
        assert_eq!(design.topper_center(), [0.536, 0.065]);
        design.move_topper(0.63, 0.21);
        assert_eq!(design.topper_center(), [0.63, 0.21]);
        design.silhouette = Silhouette::Fir;
        let [x, _] = design.topper_center();
        assert!((x - 0.609).abs() < 0.0001);
        design.move_topper(3.0, -1.0);
        assert_eq!(design.topper_center(), [0.91, 0.058]);
    }

    #[test]
    fn saved_position_round_trips_on_a_monitor_left_of_the_primary() {
        let left_display = RECT {
            left: -2560,
            top: -240,
            right: 0,
            bottom: 1160,
        };
        let tree_size = (246, 300);
        let drop = POINT { x: -1300, y: -66 };
        let placement = Placement::from_origin(left_display, 14, tree_size, drop);
        let restored = placement.origin(left_display, 14, tree_size);
        assert_eq!((restored.x, restored.y), (drop.x, drop.y));

        let fallback = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        };
        let smaller_tree = (164, 200);
        let moved = placement.origin(fallback, 9, smaller_tree);
        assert!(moved.x >= 9 && moved.x + smaller_tree.0 <= fallback.right - 9);
        assert!(moved.y >= 9 && moved.y + smaller_tree.1 <= fallback.bottom - 9);
    }

    #[test]
    fn drop_is_clamped_and_older_settings_keep_the_default_corner() {
        let work = RECT {
            left: 1920,
            top: 120,
            right: 3840,
            bottom: 1160,
        };
        let tree_size = (164, 200);
        let drop = POINT { x: 1840, y: 1120 };
        let placement = Placement::from_origin(work, 9, tree_size, drop);
        let visible = placement.origin(work, 9, tree_size);
        assert_eq!((visible.x, visible.y), (1929, 951));

        let old: Settings =
            serde_json::from_str(r#"{"version":1,"monitor":"DISPLAY2","height":200}"#).unwrap();
        let default = old.placement.origin(work, 9, tree_size);
        assert_eq!((default.x, default.y), (3667, 951));
    }

    fn local(
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(year, month, day, hour, minute, second)
            .earliest()
            .unwrap()
    }

    #[test]
    fn countdown_changes_at_the_minute_and_on_new_year() {
        let sample = local(2026, 12, 20, 14, 36, 0);
        assert_eq!(countdown(sample, false), "12 дней");
        assert_eq!(countdown(sample, true), "11:09:24");
        assert_eq!(
            countdown(sample + chrono::Duration::seconds(59), true),
            "11:09:24"
        );
        assert_eq!(
            countdown(sample + chrono::Duration::minutes(1), true),
            "11:09:23"
        );
        let final_minute = local(2026, 12, 31, 23, 59, 0);
        assert_eq!(countdown(final_minute, false), "1 мин");
        assert_eq!(december_day(final_minute), 31);
        assert_eq!(
            countdown(local(2027, 1, 1, 0, 0, 0), true),
            "С Новым годом!"
        );
    }

    #[test]
    fn resume_keeps_only_recent_reminders() {
        let settings = Settings::default();
        let event = local(2026, 12, 14, 16, 30, 0);
        for delay in [0, 5, 15] {
            assert_eq!(
                next_after_resume(&settings, event + chrono::Duration::seconds(delay))
                    .unwrap()
                    .at,
                event
            );
        }
        assert_eq!(
            next_after_resume(&settings, event + chrono::Duration::seconds(16))
                .unwrap()
                .at,
            local(2026, 12, 14, 17, 0, 0)
        );
    }

    #[test]
    fn reminders_skip_past_times_and_weekends() {
        let mut settings = Settings::default();
        let friday = local(2026, 11, 27, 12, 0, 0);
        let event = next_reminder(&settings, friday).unwrap();
        assert_eq!(event.index, 2);
        assert_eq!(event.at, local(2026, 11, 27, 15, 0, 0));
        let report = next_reminder(&settings, event.at).unwrap();
        assert_eq!(report.at, local(2026, 11, 27, 16, 30, 0));
        let home = next_reminder(&settings, report.at).unwrap();
        assert_eq!(home.at, local(2026, 11, 27, 17, 0, 0));
        let monday = next_reminder(&settings, home.at).unwrap();
        assert_eq!(monday.at, local(2026, 11, 30, 10, 0, 0));
        settings.reminders_enabled = false;
        assert!(next_reminder(&settings, friday).is_none());
    }

    #[test]
    fn reminder_migration_extends_only_the_original_schedule_and_keeps_deletions() {
        let path = env::temp_dir().join(format!("elochka-reminders-{}.json", std::process::id()));
        let mut settings = Settings {
            version: 1,
            reminders: original_reminders().into(),
            ..Settings::default()
        };
        settings.save(&path).unwrap();
        let (migrated, notice) = Settings::load(&path);
        assert!(notice.is_none());
        assert_eq!(migrated.version, 2);
        assert_eq!(migrated.reminders, Settings::default().reminders);

        settings.reminders[0].label = "Моё напоминание".into();
        settings.save(&path).unwrap();
        let (mut migrated, notice) = Settings::load(&path);
        assert!(notice.is_none());
        assert_eq!(migrated.reminders, settings.reminders);
        migrated.reminders.clear();
        migrated.save(&path).unwrap();
        let (reloaded, notice) = Settings::load(&path);
        let _ = fs::remove_file(&path);
        assert!(notice.is_none());
        assert!(reloaded.reminders.is_empty());
        assert!(next_reminder(&reloaded, local(2026, 11, 27, 9, 0, 0)).is_none());
    }

    #[test]
    fn fallback_settings_never_overwrite_an_unreadable_or_newer_profile() {
        let path = env::temp_dir().join(format!("elochka-fallback-{}.json", std::process::id()));
        for original in [r#"{"version":2,"saved":["#, r#"{"version":3,"height":520}"#] {
            fs::write(&path, original).unwrap();
            let (mut fallback, warning) = Settings::load(&path);
            assert!(warning.is_some());
            fallback.updates.checked_at = Some(123);
            assert!(fallback.save(&path).is_err());
            let next_path = path.with_extension("v2.json");
            assert!(fallback.save(&next_path).is_err());
            assert!(!next_path.exists());
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
        }
        fs::remove_file(&path).unwrap();

        let (settings, warning) = Settings::load(&path);
        assert!(warning.is_none());
        assert!(!settings.reminders_enabled);
        assert_eq!(settings.reminders.len(), 5);
        assert!(
            serde_json::from_str::<Settings>(r#"{"version":1}"#)
                .unwrap()
                .reminders_enabled
        );
        settings.save(&path).unwrap();
        assert!(
            !fs::read_to_string(&path)
                .unwrap()
                .contains("protected_source")
        );
        assert!(Settings::load(&path).1.is_none());
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn builtins_survive_save_and_reload_unchanged() {
        let path = env::temp_dir().join(format!("elochka-looks-{}.json", std::process::id()));
        for (look, _, _) in Look::ALL {
            let mut profile = Settings::default();
            let original = Design::preset(look);
            *profile.design_mut() = original.clone();
            profile.save(&path).unwrap();
            let (loaded, warning) = Settings::load(&path);
            assert!(warning.is_none());
            assert_eq!(loaded.design(), &original, "{look:?}");
        }
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn upgrading_preserves_the_original_profile_for_rollback() {
        let directory = env::temp_dir().join(format!("elochka-upgrade-{}", std::process::id()));
        let previous_path = directory.join("settings.json");
        let current_path = directory.join("settings-v2.json");
        let settings = Settings {
            version: 1,
            height: 300,
            reminders: original_reminders().into(),
            ..Settings::default()
        };
        settings.save(&previous_path).unwrap();
        let previous_bytes = fs::read(&previous_path).unwrap();

        let source = config_source(&current_path);
        let (mut migrated, notice) = Settings::load(&source);
        assert_eq!(source, previous_path);
        assert!(notice.is_none());
        assert_eq!(migrated.height, 300);
        assert_eq!(migrated.version, 2);
        migrated.height = 320;
        migrated.save(&current_path).unwrap();

        assert_eq!(config_source(&current_path), current_path);
        assert_eq!(Settings::load(&current_path).0.height, 320);
        assert_eq!(fs::read(&previous_path).unwrap(), previous_bytes);
        fs::remove_file(previous_path).unwrap();
        fs::remove_file(current_path).unwrap();
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn squirrel_history_deduplicates_dates_and_settings_persist_across_restart() {
        let mut settings = Settings {
            squirrel: SquirrelMode::Rare,
            ..Settings::default()
        };
        assert!(settings.squirrel_days.insert("2026-12-01".into()));
        assert!(!settings.squirrel_days.insert("2026-12-01".into()));
        assert!(settings.squirrel_days.insert("2026-12-02".into()));
        assert!(settings.squirrel_days.insert("2026-12-03".into()));
        assert_eq!(settings.squirrel_days.len(), 3);

        let path = env::temp_dir().join(format!("elochka-test-{}.json", std::process::id()));
        settings.save(&path).expect("save settings");
        let (reloaded, notice) = Settings::load(&path);
        let _ = fs::remove_file(&path);
        assert!(notice.is_none());
        assert_eq!(reloaded.squirrel, SquirrelMode::Rare);
        assert_eq!(reloaded.squirrel_days, settings.squirrel_days);
    }

    #[test]
    fn custom_presets_and_squirrel_progress_persist_with_same_day_dedup() {
        let mut settings = Settings {
            squirrel: SquirrelMode::Hover,
            ..Settings::default()
        };
        let mut custom = Design::preset(Look::Classic);
        custom.silhouette = Silhouette::Pine;
        settings.saved.push(SavedDesign {
            name: "Мой набор".into(),
            theme: Theme::Classic,
            design: custom.clone(),
        });
        // Click + menu feed on the same calendar date produce one entry.
        assert!(settings.squirrel_days.insert("2026-12-04".into()));
        assert!(!settings.squirrel_days.insert("2026-12-04".into()));
        assert_eq!(settings.squirrel_days.len(), 1);

        let path = env::temp_dir().join(format!("elochka-custom-{}.json", std::process::id()));
        settings.save(&path).expect("save settings");
        let (reloaded, notice) = Settings::load(&path);
        let _ = fs::remove_file(&path);
        assert!(notice.is_none());
        assert_eq!(reloaded.squirrel, SquirrelMode::Hover);
        assert_eq!(reloaded.squirrel_days.len(), 1);
        assert_eq!(reloaded.saved.len(), 1);
        assert_eq!(reloaded.saved[0].name, "Мой набор");
        assert_eq!(reloaded.saved[0].design.silhouette, Silhouette::Pine);
    }

    #[test]
    fn built_in_presets_disable_december_lights_by_default() {
        for (look, _, _) in Look::ALL {
            assert!(
                !Design::preset(look).december_lights,
                "{look:?} should not enable december_lights by default"
            );
        }
    }
}
