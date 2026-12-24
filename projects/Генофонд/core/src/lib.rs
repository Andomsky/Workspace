//! Ядро «Генофонда»: что такое человек и по каким правилам он устроен.
//! Здесь нет графики и окон, поэтому ядро можно подключить к любой игре.

pub mod aging;
pub mod code;
pub mod genes;
pub mod history;
pub mod person;
pub mod random;
pub mod sliders;
pub mod units;

pub use aging::Aging;
pub use genes::{Gene, Library};
pub use history::History;
pub use person::{Person, Sex};
pub use sliders::{COUNT, Group, Info, Role, Slider};
