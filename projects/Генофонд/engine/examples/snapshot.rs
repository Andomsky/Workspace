//! Снимки персонажей в PNG, чтобы проверять вид без окна.
//!
//! cargo run --example snapshot -- лист.json снимок.png
//! лист.json: {"columns": 4, "size": [300, 380], "shots": [{"person": {...}, "view": "face", "yaw": 20}]}
//! Вместо person можно дать "random": 7, тогда снимет случайного человека с этим зерном.

use genofond_core::{Person, random::Random};
use genofond_engine::{Activity, Backdrop, Eyes, Frame, Framing, Model, Motion, Outfit, Renderer};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Deserialize)]
struct Sheet {
    columns: u32,
    size: (u32, u32),
    shots: Vec<Shot>,
}

#[derive(Deserialize)]
#[serde(default)]
struct Shot {
    person: Person,
    random: Option<u64>,
    /// Случайный человек этого народа: 0 негроиды, 1 монголоиды, 2 европеоиды.
    people: Option<usize>,
    /// Возраст, в котором показать случайного человека.
    age: Option<f32>,
    view: String,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    /// На сколько сантиметров поднять взгляд камеры и сдвинуть его вправо по кадру.
    lift: f32,
    pan: f32,
    closed: f32,
    /// Показать в белье. Младше 18 лет не сработает.
    linen: bool,
    /// Согнуть спину: 0 прямо, 2 очень сильно. Так проверяем одежду в движении.
    stoop: f32,
    /// Чем занят: "walk" шагает на месте, "hop" подпрыгивает. Снимаем через `time` секунд после начала.
    activity: String,
    time: f32,
    /// Куда повёрнута голова, градусы: вбок и вверх.
    look: [f32; 2],
}

impl Default for Shot {
    fn default() -> Self {
        Shot { person: Person::default(), random: None, people: None, age: None, view: "face".into(), yaw: 0.0, pitch: 0.0, zoom: 1.0, lift: 0.0, pan: 0.0, closed: 0.0, linen: false, stoop: 0.0, activity: String::new(), time: 0.0, look: [0.0; 2] }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let sheet: Sheet = serde_json::from_slice(&std::fs::read(&args[1]).unwrap()).unwrap();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).expect("нет видеодрайвера");
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let mut renderer = Renderer::new(&device, &queue, Arc::new(
        // Модель можно подменить без пересборки: GENOFOND_MODEL=файл. Так быстрее пробовать причёски.
        std::env::var("GENOFOND_MODEL").map_or_else(|_| Model::load(), |file| Model::read(&std::fs::read(file).unwrap())),
    ));
    let (w, h) = sheet.size;
    let rows = (sheet.shots.len() as u32).div_ceil(sheet.columns);
    let mut out = image::RgbaImage::new(w * sheet.columns, h * rows);
    for (i, shot) in sheet.shots.iter().enumerate() {
        let mut person = shot.random.map_or_else(|| shot.person.clone(), |seed| match shot.people {
            Some(k) => Random::new(seed).settler(std::array::from_fn(|i| (i == k) as u8 as f32)),
            None => Random::new(seed).person(),
        });
        person.age = shot.age.unwrap_or(person.age);
        renderer.set_person(&person);
        let framing = match shot.view.as_str() { "body" => Framing::Body, "bust" => Framing::Bust, _ => Framing::Face };
        let mut camera = renderer.camera(framing, w as f32 / h as f32);
        camera.yaw = shot.yaw.to_radians();
        camera.pitch = shot.pitch.to_radians();
        camera.distance /= shot.zoom;
        camera.target.y += shot.lift * 0.1;
        camera.target += glam::Vec3::new(camera.yaw.cos(), 0.0, -camera.yaw.sin()) * shot.pan * 0.1;
        // Живот качается по-настоящему, поэтому сначала проживаем всё движение кадр за кадром.
        let activity = match shot.activity.as_str() { "walk" => Activity::Walk, "hop" => Activity::Hop, _ => Activity::Stand };
        renderer.live(Motion::default(), 9.0);
        for step in 0..=(shot.time * 60.0) as u32 {
            renderer.live(activity.motion(step as f32 / 60.0), 1.0 / 60.0);
        }
        let frame = Frame { size: (w * 2, h * 2), camera, motion: Motion { stoop: shot.stoop, head: shot.look.map(f32::to_radians), ..activity.motion(shot.time) }, eyes: Eyes { closed: shot.closed, ..Default::default() }, backdrop: Backdrop::default(),
            outfit: if shot.linen { Outfit::Linen } else { Outfit::Dressed } };
        let big = read(&device, &queue, renderer.draw(&frame));
        let small = image::imageops::resize(&big, w, h, image::imageops::FilterType::Triangle);
        image::imageops::replace(&mut out, &small, (i as u32 % sheet.columns * w) as i64, (i as u32 / sheet.columns * h) as i64);
    }
    out.save(&args[2]).unwrap();
}

fn read(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> image::RgbaImage {
    let (w, h) = (texture.width(), texture.height());
    let stride = (w * 4).next_multiple_of(256);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (stride * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(texture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None } }, texture.size());
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = buffer.slice(..).get_mapped_range().unwrap();
    let pixels = data.chunks(stride as usize).flat_map(|row| row[..(w * 4) as usize].to_vec()).collect();
    image::RgbaImage::from_raw(w, h, pixels).unwrap()
}
