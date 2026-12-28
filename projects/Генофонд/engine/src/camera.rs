//! Камера, которая кружит вокруг персонажа.

use crate::shape::{CM, Shape};
use glam::{Mat4, Vec3};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Camera {
    /// Поворот вокруг персонажа и наклон, в радианах. 0 это вид спереди.
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
}

const FOV: f32 = 24.0;

/// Что показать целиком.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Framing {
    Face,
    Bust,
    Body,
}

impl Camera {
    /// Встаёт так, чтобы лицо, бюст или весь человек помещались в кадр.
    pub fn frame(shape: &Shape, face: Vec3, framing: Framing, aspect: f32) -> Camera {
        let top = shape.height_cm * CM;
        let head = 1.05 * shape.head_tall;
        let (target, height, width) = match framing {
            Framing::Face => (face, head * 1.34, head * 1.06),
            Framing::Bust => (face - Vec3::Y * head * 0.30, head * 2.1, head * 1.9),
            Framing::Body => (Vec3::Y * top * 0.485, top * 1.16, top * 0.52),
        };
        let half = (FOV.to_radians() / 2.0).tan();
        let distance = (height / 2.0 / half).max(width / 2.0 / half / aspect.max(0.1));
        Camera { yaw: 0.0, pitch: 0.0, distance, target }
    }

    pub fn eye(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        self.target + Vec3::new(sy * cp, sp, cy * cp) * self.distance
    }

    /// Не даёт камере уйти под пол: оттуда круг под ногами закрывал бы сапоги. Снизу вверх смотреть можно, но с пола.
    pub fn above_floor(self) -> Camera {
        let lowest = ((0.4 - self.target.y) / self.distance.max(0.1)).clamp(-1.0, 1.0).asin();
        Camera { pitch: self.pitch.max(lowest), ..self }
    }

    pub fn matrix(&self, aspect: f32) -> Mat4 {
        let near = (self.distance * 0.2).max(0.1);
        Mat4::perspective_rh(FOV.to_radians(), aspect, near, self.distance + 60.0) * Mat4::look_at_rh(self.eye(), self.target, Vec3::Y)
    }
}
