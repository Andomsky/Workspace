//! Движок «Генофонда»: из описания персонажа делает трёхмерного человека и рисует его.

pub mod camera;
pub mod look;
pub mod model;
pub mod pose;
pub mod render;
pub mod shape;
pub mod tissue;

pub use camera::{Camera, Framing};
pub use look::{Backdrop, Eyes};
pub use model::Model;
pub use pose::Motion;
pub use render::{Frame, Renderer};
pub use shape::Shape;
