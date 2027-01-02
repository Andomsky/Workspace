//! Рисование на видеокарте. Кадр попадает в текстуру, её показывает редактор или игра.

use crate::anatomy;
use crate::brow;
use crate::camera::{Camera, Framing};
use crate::flesh::Wobble;
use crate::look::{self, Backdrop, Eyes, Outfit, Scene};
use crate::hair::{Cut, Hair};
use crate::roots::{Baldness, TALL, WIDE, Zones};
use crate::model::{LASH, Model, Sheets};
use crate::pose::{self, Motion};
use crate::shape::Shape;
use crate::waist;
use bytemuck::{Pod, Zeroable};
use genofond_core::barber::ChildHair;
use genofond_core::{Aging, Balding, Person, Sex, Slider, growth, lashes};
use glam::{Mat4, Vec3};
use std::collections::HashMap;
use std::sync::Arc;
use wgpu::util::DeviceExt;

const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SHADOW_SIZE: u32 = 2048;
const SAMPLES: u32 = 4;
const BONES: usize = 76;
/// С этого места в буфере костей лежит мягкое тело: семь матриц из `flesh::Yield`. То же в шейдере.
const FLESH: usize = 60;
/// А с этого валики рук и ног из `touch::Touch`: по полматрицы на каждый.
const TOUCH: usize = FLESH + 7;
/// Самая глубокая вмятина, в десятках сантиметров. То же в шейдере.
const GIVE: f32 = 0.64;
/// Ниже этой высоты `Shape::closing` прячет кожу под тунику, выше закрывает глаза. То же в шейдере.
const TORSO: f32 = 5.0;

/// Меняется при каждом движении ползунка.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Moving {
    position: [f32; 3],
    normal: [f32; 3],
    /// Сдвиг, который закрывает глаза, и нормаль при закрытых глазах. Четвёртым числом: открыта ли
    /// кожа живота у пояса белья (`Shape::bare`).
    closing: [f32; 3],
    closed_normal: [i8; 4],
    /// Насколько точка мягкая (`flesh::Soft`), у волос и ремня нули.
    soft: [u8; 4],
    /// Первое число: насколько глубоко точка может промяться (`Shape::give`). Второе: насколько её в одежде держит
    /// таз (`Soft::held_dressed`). Третье и четвёртое: видны ли под кожей кости и мышцы (`Shape::under`).
    give: [u8; 4],
}

/// Не меняется никогда.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Fixed {
    rest: [f32; 3],
    bone: [u8; 4],
    weight: [u8; 4],
    masks: [u8; 4],
    edge: f32,
    /// Направление пряди. У кожи здесь одно число: насколько она закрыта детским комбинезоном.
    tangent: [f32; 3],
    cover: [u8; 4],
}

/// Причёска или борода на видеокарте.
struct Piece {
    name: String,
    moving: wgpu::Buffer,
    fixed: wgpu::Buffer,
    index: wgpu::Buffer,
    count: u32,
}

/// Ремень или брови. Форма у каждого человека своя, поэтому меняются оба набора точек. Держатся за одну кость.
struct Fitted {
    piece: Piece,
    bone: u8,
}

struct Targets {
    size: (u32, u32),
    color: wgpu::Texture,
    view: wgpu::TextureView,
    smooth: wgpu::TextureView,
    depth: wgpu::TextureView,
}

/// Общее у всех экранов: шейдеры, неизменная часть сетки и картинки. Собирается один раз, поэтому портреты и сравнение появляются сразу.
struct Studio {
    device: wgpu::Device,
    queue: wgpu::Queue,
    model: Arc<Model>,
    fixed: wgpu::Buffer,
    index: wgpu::Buffer,
    common_layout: wgpu::BindGroupLayout,
    shadow_layout: wgpu::BindGroupLayout,
    shadow_view: wgpu::TextureView,
    shadow_sampler: wgpu::Sampler,
    /// Рельеф: морщины и мышцы.
    relief: [wgpu::TextureView; 2],
    relief_sampler: wgpu::Sampler,
    lash_art: wgpu::TextureView,
    shadow: wgpu::RenderPipeline,
    parts: Vec<(&'static str, wgpu::RenderPipeline, std::ops::Range<u32>)>,
    hair: wgpu::RenderPipeline,
    lash: wgpu::RenderPipeline,
    brow: wgpu::RenderPipeline,
    belt: wgpu::RenderPipeline,
    floor: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
}

/// Один экран с одним человеком.
pub struct Renderer {
    studio: Arc<Studio>,
    shape: Shape,
    person: Option<Person>,
    /// Живот в движении: где он сейчас и куда качается.
    wobble: Wobble,
    /// Какие причёски можно детям: правило мира.
    rules: ChildHair,
    scene: wgpu::Buffer,
    bones: wgpu::Buffer,
    moving: wgpu::Buffer,
    common: wgpu::BindGroup,
    shadow_group: wgpu::BindGroup,
    /// Причёска, борода и усы: буферы, точки, завиток и облысение, с которыми их собрали.
    pieces: [Option<(Piece, Hair, u8, Baldness)>; 3],
    /// Карта корней этого человека и то, для чего её нарисовали.
    roots: wgpu::Texture,
    rooted: Option<(Zones, Baldness)>,
    lashes: Piece,
    brows: Fitted,
    belt: Fitted,
    targets: Option<Targets>,
}

/// Всё, что нужно для кадра, кроме самого человека.
#[derive(Clone, Copy)]
pub struct Frame {
    pub size: (u32, u32),
    pub camera: Camera,
    pub motion: Motion,
    pub eyes: Eyes,
    pub backdrop: Backdrop,
    pub outfit: Outfit,
}

impl Studio {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, model: Arc<Model>) -> Studio {
        let count = model.rest.len();
        // Внутренняя сторона бедра: у полных она шире штанины и вылезала между ног.
        let mut inner = vec![0.0f32; count];
        for &i in &model.triangles[model.part("skin").start as usize..model.part("skin").end as usize] {
            let p = model.rest[i as usize];
            inner[i as usize] = ((1.05 - p.x.abs()) / 0.35).clamp(0.0, 1.0) * ((0.35 - p.y) / 0.4).clamp(0.0, 1.0) * ((p.y + 3.0) / 0.8).clamp(0.0, 1.0);
        }
        let fixed: Vec<Fixed> = (0..count).map(|i| Fixed {
            rest: model.rest[i].into(), bone: model.bone[i], weight: model.weight[i], masks: model.masks[i],
            edge: model.edge[i], tangent: [model.cover[i][3] as f32 / 255.0, inner[i], 0.0], cover: { let [dressed, shorts, top, _] = model.cover[i]; [dressed, shorts, top, model.fat_places[i][0]] },
        }).collect();
        let fixed = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fixed"), contents: bytemuck::cast_slice(&fixed), usage: wgpu::BufferUsages::VERTEX,
        });
        let mut triangles = model.triangles.clone();
        triangles.resize(triangles.len().next_multiple_of(2), 0);
        let index = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("index"), contents: bytemuck::cast_slice(&triangles), usage: wgpu::BufferUsages::INDEX,
        });

        let uniform = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let common_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("common"), entries: &[uniform(0), uniform(1)] });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                    count: None,
                },
            ],
        });
        let shadow_view = texture(device, "shadow", (SHADOW_SIZE, SHADOW_SIZE), 1, DEPTH, wgpu::TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let relief = [&model.wrinkles, &model.anatomy].map(|map| relief_texture(device, queue, map).create_view(&Default::default()));
        let relief_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let lash_art = lash_texture(device, queue, &model.lash_art)
            .create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, immediate_size: 0 });
        let light = layout(&[Some(&common_layout), Some(&shadow_layout)]);
        let dark = layout(&[Some(&common_layout)]);
        let moving_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 9 => Float32x3, 10 => Snorm8x4, 11 => Unorm8x4, 12 => Unorm8x4];
        let fixed_attributes = wgpu::vertex_attr_array![2 => Float32x3, 3 => Uint8x4, 4 => Unorm8x4, 5 => Unorm8x4, 6 => Float32, 7 => Float32x3, 8 => Unorm8x4];
        let body = [
            Some(wgpu::VertexBufferLayout { array_stride: size_of::<Moving>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &moving_attributes }),
            Some(wgpu::VertexBufferLayout { array_stride: size_of::<Fixed>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &fixed_attributes }),
        ];
        // Режимы: обычная поверхность, пол (полупрозрачный), фон (позади всего).
        let pipeline = |vertex: &str, fragment: Option<&str>, buffers: &[Option<wgpu::VertexBufferLayout>], blend: Option<wgpu::BlendState>, write: bool| {
            let shadow = fragment.is_none();
            let target = [Some(wgpu::ColorTargetState { format: COLOR, blend, write_mask: wgpu::ColorWrites::ALL })];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(if shadow { &dark } else { &light }),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some(vertex), compilation_options: Default::default(), buffers },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: if shadow { wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 } } else { Default::default() },
                }),
                multisample: wgpu::MultisampleState { count: if shadow { 1 } else { SAMPLES }, ..Default::default() },
                fragment: fragment.map(|entry| wgpu::FragmentState { module: &shader, entry_point: Some(entry), compilation_options: Default::default(), targets: &target }),
                multiview_mask: None,
                cache: None,
            })
        };
        let parts = [("skin", "fs_skin"), ("eye_l", "fs_eye"), ("eye_r", "fs_eye"), ("shirt", "fs_shirt"), ("skirt", "fs_shirt"), ("trousers", "fs_trousers"),
            ("shorts", "fs_linen"), ("top", "fs_linen"), ("suit", "fs_suit")]
            .map(|(part, entry)| (part, pipeline("vs_body", Some(entry), &body, None, true), model.part(part)))
            .into();
        Studio {
            shadow: pipeline("vs_shadow", None, &body, None, true),
            hair: pipeline("vs_hair", Some("fs_hair"), &body, None, true),
            lash: pipeline("vs_body", Some("fs_lash"), &body, Some(wgpu::BlendState::ALPHA_BLENDING), false),
            brow: pipeline("vs_body", Some("fs_brow"), &body, Some(wgpu::BlendState::ALPHA_BLENDING), false),
            belt: pipeline("vs_body", Some("fs_belt"), &body, None, true),
            floor: pipeline("vs_floor", Some("fs_floor"), &[], Some(wgpu::BlendState::ALPHA_BLENDING), false),
            sky: pipeline("vs_sky", Some("fs_sky"), &[], None, false),
            device: device.clone(),
            queue: queue.clone(),
            model, fixed, index, common_layout, shadow_layout, shadow_view, shadow_sampler, relief, relief_sampler, lash_art, parts,
        }
    }
}

impl Renderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, model: Arc<Model>) -> Renderer {
        Renderer::in_studio(Arc::new(Studio::new(device, queue, model)))
    }

    /// Ещё один экран. Шейдеры и сетка у них общие, поэтому он появляется сразу и почти не занимает памяти.
    pub fn another(&self) -> Renderer {
        Renderer { rules: self.rules.clone(), ..Renderer::in_studio(self.studio.clone()) }
    }

    fn in_studio(studio: Arc<Studio>) -> Renderer {
        let (device, model) = (&studio.device, &studio.model);
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let scene = buffer("scene", size_of::<Scene>() as u64, wgpu::BufferUsages::UNIFORM);
        let bones = buffer("bones", (BONES * size_of::<Mat4>()) as u64, wgpu::BufferUsages::UNIFORM);
        let moving = buffer("moving", (model.rest.len() * size_of::<Moving>()) as u64, wgpu::BufferUsages::VERTEX);
        let common = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("common"),
            layout: &studio.common_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: scene.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: bones.as_entire_binding() },
            ],
        });
        let roots = texture(device, "roots", (WIDE as u32, TALL as u32), 1, COLOR, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        let shadow_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow"),
            layout: &studio.shadow_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&studio.shadow_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&studio.shadow_sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&studio.relief[0]) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&studio.relief_sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&studio.lash_art) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&roots.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&studio.relief[1]) },
            ],
        });
        Renderer {
            lashes: Piece::new(device, "lash", &model.lashes, model, true),
            brows: Fitted::new(device, "brows", &brow::triangles(), model.bone_index("head")),
            belt: Fitted::new(device, "belt", &waist::strap_triangles(), model.bone_index("pelvis")),
            pieces: [None, None, None],
            rooted: None,
            shape: Shape::new(model, &Person::default()),
            person: None,
            wobble: Wobble::default(),
            rules: ChildHair::default(),
            targets: None,
            studio, scene, bones, moving, common, roots, shadow_group,
        }
    }

    pub fn model(&self) -> &Arc<Model> {
        &self.studio.model
    }

    /// Форма последнего показанного человека: рост, вес, размеры для камеры.
    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    /// Камера, которая показывает лицо, бюст или весь рост этого человека.
    pub fn camera(&self, framing: Framing, aspect: f32) -> Camera {
        let motion = Motion { stoop: self.person.as_ref().map_or(0.0, pose::stoop), ..Default::default() };
        let bones = pose::bones(&self.studio.model, &self.shape, motion);
        Camera::frame(&self.shape, pose::face(&self.studio.model, &self.shape, &bones), framing, aspect)
    }

    /// Меняет правило, какие причёски носят дети.
    pub fn set_rules(&mut self, rules: &ChildHair) {
        if self.rules != *rules {
            self.rules = rules.clone();
            self.person = None;
        }
    }

    /// Пересчитывает форму, если человек изменился.
    pub fn set_person(&mut self, person: &Person) {
        if self.person.as_ref() == Some(person) {
            return;
        }
        self.shape = Shape::new(&self.studio.model, person);
        let mut body = moving(&self.shape.points, &self.shape.normals, Some((&self.shape.closing, &self.shape.closed_normals)));
        body.iter_mut().zip(&self.shape.bare).for_each(|(v, open)| v.closed_normal[3] = (open * 127.0) as i8);
        body.iter_mut().zip(&self.shape.soft).for_each(|(v, soft)| v.soft = soft.bytes());
        body.iter_mut().zip(&self.shape.give).zip(&self.shape.soft).for_each(|((v, give), soft)| v.give[..2].copy_from_slice(&[give / GIVE, soft.held_dressed].map(|k| (k.min(1.0) * 255.0) as u8)));
        body.iter_mut().zip(&self.shape.under).for_each(|(v, under)| v.give[2..].copy_from_slice(&under.map(|k| (k / anatomy::MOST * 255.0) as u8)));
        self.studio.queue.write_buffer(&self.moving, 0, bytemuck::cast_slice(&body));
        let model = self.studio.model.clone();
        let show = |piece: &Piece, hair: &Hair, spread: f32| {
            let (points, normals) = self.shape.hair(&model, hair, spread);
            self.studio.queue.write_buffer(&piece.moving, 0, bytemuck::cast_slice(&moving(&points, &normals, None)));
        };
        let (points, normals, closing) = self.shape.lashes(&model);
        self.studio.queue.write_buffer(&self.lashes.moving, 0, bytemuck::cast_slice(&moving(&points, &normals, Some((&closing, &normals)))));
        let brows = &self.shape.brows;
        self.brows.fit(&self.studio.queue, &brows.points, &brows.normals, &brows.rest, |i| { let [u, v] = brows.at[i].map(|k| (k * 255.0).round() as u8); [u, v, 0, 255] });
        if let Some(strap) = &self.shape.strap {
            self.belt.fit(&self.studio.queue, &strap.points, &strap.normals, &strap.along, |_| [0, 0, 0, 255]);
        }
        // Густота это и объём, и число прядей: жидкие волосы ложатся ближе к голове, и их меньше.
        let thick = person.signed(Slider::HairVolume) - 0.35 * Aging::of(person).bone;
        let beard = person.signed(Slider::BeardDensity);
        // Прямые волосы до 22, дальше волна и кудри. Шаг в 3 единицы: чаще пересобирать пряди незачем.
        let curl = ((person.get(Slider::HairCurl) - 22.0) / 3.0).max(0.0) as u8;
        let bald = Baldness(Balding::of(person).rounded());
        let bushy = (beard * 0.25 - 0.10 * (1.0 - growth::beard_strength(person.age)), (0.92 + 0.62 * beard.min(0.10)) * growth::beard_strength(person.age));
        // Усы маленькие: если убрать столько же прядей, от них останутся клочки.
        let lip = (bushy.0, 1.0 - 0.45 * (1.0 - bushy.1));
        let rules = self.rules.clone();
        let cuts = growing(&model, person, &rules);
        for (slot, (cut, (spread, share))) in cuts.into_iter().zip([(if thick > 0.0 { thick * 0.55 } else { thick * 0.45 }, 1.0 + 0.45 * thick.min(0.0)), bushy, lip]).enumerate() {
            let Some((name, cut)) = cut.filter(|c| !c.1.is_bare()) else {
                self.pieces[slot] = None;
                continue;
            };
            let bald = if slot == 0 { bald } else { Baldness::default() };
            if self.pieces[slot].as_ref().is_none_or(|p| p.0.name != name || p.2 != curl || p.3 != bald) {
                let hair = model.salon.weave(cut, &model.rest, curl as f32 / 26.0, bald);
                self.pieces[slot] = Some((Piece::new(&self.studio.device, name, &hair, &model, slot > 0), hair, curl, bald));
            }
            let (piece, hair, ..) = self.pieces[slot].as_mut().expect("причёску только что собрали");
            piece.count = hair.corners(share);
            show(piece, hair, spread);
        }
        // Кожа между прядями: где корни, где щетина, где уже лысина.
        let map = |slot: usize| cuts[slot].map(|c| c.1.map);
        let zones = Zones { hair: map(0).filter(|_| self.pieces[0].is_some()), scalp: model.salon.hair["bald"].map, face: model.salon.beards["stubble"].map, beard: map(1), moustache: map(2) };
        if self.rooted != Some((zones, bald)) {
            self.studio.queue.write_texture(
                self.roots.as_image_copy(),
                bytemuck::cast_slice(&model.salon.roots.paint(zones, bald)),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(WIDE as u32 * 4), rows_per_image: None },
                wgpu::Extent3d { width: WIDE as u32, height: TALL as u32, depth_or_array_layers: 1 },
            );
            self.rooted = Some((zones, bald));
        }
        self.person = Some(person.clone());
    }

    /// Проживает время до следующего кадра: живот отстаёт от тела, качается и успокаивается.
    pub fn live(&mut self, motion: Motion, dt: f32) {
        let stoop = self.person.as_ref().map_or(0.0, pose::stoop);
        let bones = pose::bones(&self.studio.model, &self.shape, Motion { stoop: motion.stoop.max(stoop), ..motion });
        self.wobble.live(&self.studio.model, &self.shape, &bones, dt);
    }

    /// Живот ещё качается, и кадры нужны частые.
    pub fn wobbles(&self) -> bool {
        self.wobble.moving()
    }

    /// Рисует кадр и возвращает текстуру с ним.
    pub fn draw(&mut self, frame: &Frame) -> &wgpu::Texture {
        let size = (frame.size.0.max(1), frame.size.1.max(1));
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            let color = texture(&self.studio.device, "frame", size, 1, COLOR, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC);
            self.targets = Some(Targets {
                size,
                view: color.create_view(&Default::default()),
                color,
                smooth: texture(&self.studio.device, "smooth", size, SAMPLES, COLOR, wgpu::TextureUsages::empty()).create_view(&Default::default()),
                depth: texture(&self.studio.device, "depth", size, SAMPLES, DEPTH, wgpu::TextureUsages::empty()).create_view(&Default::default()),
            });
        }
        let person = self.person.clone().unwrap_or_default();
        let aspect = size.0 as f32 / size.1 as f32;
        let outfit = frame.outfit.allowed(&person);
        let scene = look::scene(&person, &self.shape, &frame.camera, aspect, frame.eyes, frame.motion.time, frame.backdrop, outfit,
            lashes::set(&person) * lashes::KINDS + lashes::shown(&person), growing(&self.studio.model, &person, &self.rules));
        self.studio.queue.write_buffer(&self.scene, 0, bytemuck::bytes_of(&scene));
        let motion = Motion { stoop: frame.motion.stoop.max(pose::stoop(&person)), undressed: outfit != Outfit::Dressed, sway: self.wobble.sway(), ..frame.motion };
        let mut bones = self.stand(pose::bones(&self.studio.model, &self.shape, motion), outfit);
        let flesh = self.shape.flesh.placed(&self.studio.model, &self.shape, &bones, &self.wobble);
        let rolls = self.shape.touch.placed(&bones, outfit == Outfit::Dressed);
        assert!(bones.len() <= FLESH, "костей {}, в буфере для них {FLESH} мест", bones.len());
        bones.resize(FLESH, Mat4::IDENTITY);
        bones.extend(flesh.matrices());
        bones.resize(TOUCH, Mat4::IDENTITY);
        bones.extend(rolls.chunks_exact(4).map(|r| Mat4::from_cols(r[0], r[1], r[2], r[3])));
        self.studio.queue.write_buffer(&self.bones, 0, bytemuck::cast_slice(&bones));
        let worn = |part: &str| match part {
            "shirt" | "skirt" | "trousers" => outfit == Outfit::Dressed,
            "shorts" => outfit == Outfit::Linen,
            "top" => outfit == Outfit::Linen && person.sex == Sex::Female,
            "suit" => outfit == Outfit::Suit,
            _ => true,
        };

        let belt = (outfit == Outfit::Dressed && self.shape.strap.is_some()).then_some(&self.belt);

        let targets = self.targets.as_ref().unwrap();
        let mut encoder = self.studio.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                depth_stencil_attachment: Some(depth(&self.studio.shadow_view, wgpu::StoreOp::Store)),
                ..Default::default()
            });
            self.bind_body(&mut pass);
            pass.set_pipeline(&self.studio.shadow);
            self.studio.parts.iter().filter(|p| worn(p.0)).for_each(|(_, _, range)| pass.draw_indexed(range.clone(), 0, 0..1));
            self.pieces.iter().flatten().map(|p| &p.0).chain(belt.map(|b| &b.piece)).for_each(|p| p.draw(&mut pass));
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.smooth,
                    depth_slice: None,
                    resolve_target: Some(&targets.view),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(depth(&targets.depth, wgpu::StoreOp::Discard)),
                ..Default::default()
            });
            self.bind_body(&mut pass);
            pass.set_bind_group(1, &self.shadow_group, &[]);
            for (_, pipeline, range) in self.studio.parts.iter().filter(|p| worn(p.0)) {
                pass.set_pipeline(pipeline);
                pass.draw_indexed(range.clone(), 0, 0..1);
            }
            if let Some(belt) = belt {
                pass.set_pipeline(&self.studio.belt);
                belt.piece.draw(&mut pass);
            }
            pass.set_pipeline(&self.studio.hair);
            self.pieces.iter().flatten().for_each(|p| p.0.draw(&mut pass));
            pass.set_pipeline(&self.studio.sky);
            pass.draw(0..3, 0..1);
            // Брови и ресницы полупрозрачные, поэтому после всего, что может быть за ними.
            pass.set_pipeline(&self.studio.brow);
            self.brows.piece.draw(&mut pass);
            pass.set_pipeline(&self.studio.lash);
            self.lashes.draw(&mut pass);
            pass.set_pipeline(&self.studio.floor);
            pass.draw(0..6, 0..1);
        }
        self.studio.queue.submit([encoder.finish()]);
        &self.targets.as_ref().unwrap().color
    }

    /// Без сапог человек стоит босиком: опускаем его на толщину подошвы.
    fn stand(&self, bones: Vec<Mat4>, outfit: Outfit) -> Vec<Mat4> {
        if outfit == Outfit::Dressed {
            return bones;
        }
        let down = Mat4::from_translation(-Vec3::Y * self.shape.barefoot);
        bones.into_iter().map(|b| down * b).collect()
    }

    /// Какой точки кожи коснулись. `at`: место на кадре от -1 до 1, вправо и вверх. Возвращает
    /// точку нейтрального тела: такая же есть у любого другого человека.
    pub fn pick(&self, frame: &Frame, at: [f32; 2]) -> Option<Vec3> {
        let person = self.person.as_ref()?;
        let outfit = frame.outfit.allowed(person);
        let motion = Motion { stoop: frame.motion.stoop.max(pose::stoop(person)), undressed: outfit != Outfit::Dressed, sway: self.wobble.sway(), ..frame.motion };
        let bones = self.stand(pose::bones(&self.studio.model, &self.shape, motion), outfit);
        let flesh = self.shape.flesh.placed(&self.studio.model, &self.shape, &bones, &self.wobble);
        let back = frame.camera.matrix(frame.size.0 as f32 / frame.size.1.max(1) as f32).inverse();
        let from = back.project_point3(Vec3::new(at[0], at[1], 0.0));
        let way = (back.project_point3(Vec3::new(at[0], at[1], 1.0)) - from).normalize();
        let place = |i: usize| -> Vec3 {
            let squeezed = if outfit == Outfit::Dressed && self.studio.model.rest[i].y < TORSO { self.shape.closing[i] } else { Vec3::ZERO };
            let m = self.shape.matrix(&self.studio.model, &bones, i);
            flesh.place(self.shape.soft[i], outfit == Outfit::Dressed, m.transform_point3(self.shape.points[i] + squeezed), Vec3::Y).0
        };
        let hit = |part: &str| -> Option<(f32, Vec3)> {
            let range = self.studio.model.part(part);
            self.studio.model.triangles[range.start as usize..range.end as usize].chunks_exact(3).filter_map(|t| {
                let ids = [t[0], t[1], t[2]].map(|i| i as usize);
                let [a, b, c] = ids.map(place);
                let (e1, e2) = (b - a, c - a);
                let h = way.cross(e2);
                let det = e1.dot(h);
                if det.abs() < 1e-9 {
                    return None;
                }
                let s = from - a;
                let (u, q) = (s.dot(h) / det, s.cross(e1));
                let (v, far) = (way.dot(q) / det, e2.dot(q) / det);
                let inside = u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0;
                inside.then(|| (far, self.studio.model.rest[ids[0]] * (1.0 - u - v) + self.studio.model.rest[ids[1]] * u + self.studio.model.rest[ids[2]] * v))
            }).min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let skin = hit("skin")?;
        // Одежда перед кожей: коснулись ткани, а не тела.
        let cloth: &[&str] = match outfit {
            Outfit::Dressed => &["shirt", "skirt", "trousers"],
            Outfit::Linen if person.sex == Sex::Female => &["shorts", "top"],
            Outfit::Linen => &["shorts"],
            Outfit::Suit => &["suit"],
        };
        let covered = cloth.iter().filter_map(|part| hit(part)).any(|c| c.0 < skin.0 + 0.3);
        (!covered).then_some(skin.1)
    }

    fn bind_body(&self, pass: &mut wgpu::RenderPass) {
        pass.set_bind_group(0, &self.common, &[]);
        pass.set_vertex_buffer(0, self.moving.slice(..));
        pass.set_vertex_buffer(1, self.studio.fixed.slice(..));
        pass.set_index_buffer(self.studio.index.slice(..), wgpu::IndexFormat::Uint16);
    }
}

impl Piece {
    /// `on_face`: борода, усы и ресницы целиком движутся за головой.
    fn new(device: &wgpu::Device, name: &str, hair: &Hair, model: &Model, on_face: bool) -> Piece {
        let head = model.hair_bones[0];
        let fixed: Vec<Fixed> = hair.points.iter().map(|p| {
            let [along, shade, ao, hold] = p.look;
            // Прядь на спине гнётся вместе с ней, иначе у сутулых спина протыкала бы причёску.
            // Висящая рядом с шеей и локоны спереди движутся за головой.
            let (free, ahead) = (((1.0 - p.follow) / 0.4).clamp(0.0, 1.0), ((p.rest.z - 0.55) / 0.40).clamp(0.0, 1.0));
            let hold = if on_face { 255 } else { (hold as f32 * free).max(255.0 * ahead) as u32 };
            // Держится за те же четыре точки кожи, что и форма причёски: по одной волосы на затылке горбатых расходились с кожей.
            let mut held: Vec<(u8, f32)> = vec![(head, hold as f32 / 255.0)];
            for (near, pull) in p.near.iter().zip(p.pull) {
                for (bone, weight) in model.bone[*near as usize].iter().zip(model.weight[*near as usize]).filter(|(_, w)| *w > 0) {
                    let share = pull * weight as f32 / 255.0 * (1.0 - hold as f32 / 255.0);
                    match held.iter_mut().find(|h| h.0 == *bone) {
                        Some(h) => h.1 += share,
                        None => held.push((*bone, share)),
                    }
                }
            }
            held.sort_by(|a, b| b.1.total_cmp(&a.1));
            held.truncate(4);
            let whole: f32 = held.iter().map(|h| h.1).sum();
            let (mut bone, mut weight) = ([head; 4], [0u8; 4]);
            for (k, (b, w)) in held.iter().enumerate() { (bone[k], weight[k]) = (*b, (w / whole * 255.0) as u8); }
            weight[0] += 255 - weight.iter().map(|w| *w as u32).sum::<u32>() as u8;
            // Ресницы моргают вместе с веком, у волос на этом месте лежит направление пряди.
            Fixed { rest: p.rest.into(), bone, weight,
                    masks: [along, shade, ao, 0], tangent: p.tangent.into(),
                    // У волос здесь место на развёртке пряди: поперёк и вдоль (двумя байтами).
                    edge: p.uv.x, cover: { let [low, high] = ((p.uv.y * 16.0) as u16).to_le_bytes(); [high, low, 0, 0] } }
        }).collect();
        let mut triangles = hair.triangles.clone();
        triangles.resize(triangles.len().next_multiple_of(2), 0);
        let filled = |contents: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(name), contents, usage });
        Piece {
            name: name.into(),
            count: hair.triangles.len() as u32,
            moving: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(name), size: (fixed.len() * size_of::<Moving>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
            }),
            fixed: filled(bytemuck::cast_slice(&fixed), wgpu::BufferUsages::VERTEX),
            index: filled(bytemuck::cast_slice(&triangles), wgpu::BufferUsages::INDEX),
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_vertex_buffer(0, self.moving.slice(..));
        pass.set_vertex_buffer(1, self.fixed.slice(..));
        pass.set_index_buffer(self.index.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..self.count, 0, 0..1);
    }
}

impl Fitted {
    fn new(device: &wgpu::Device, name: &str, triangles: &[u16], bone: usize) -> Fitted {
        let points = *triangles.iter().max().expect("у сетки есть треугольники") as u64 + 1;
        let buffer = |size| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(name), size, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let mut corners = triangles.to_vec();
        corners.resize(corners.len().next_multiple_of(2), 0);
        let index = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(name), contents: bytemuck::cast_slice(&corners), usage: wgpu::BufferUsages::INDEX,
        });
        let piece = Piece {
            name: name.into(),
            moving: buffer(points * size_of::<Moving>() as u64),
            fixed: buffer(points * size_of::<Fixed>() as u64),
            index,
            count: triangles.len() as u32,
        };
        Fitted { piece, bone: bone as u8 }
    }

    /// Надевает сетку на человека. `rest`: место точки на нейтральном теле, у ремня вместо него место вдоль ремня. `masks`: что нужно шейдеру.
    fn fit(&self, queue: &wgpu::Queue, points: &[Vec3], normals: &[Vec3], rest: &[Vec3], masks: impl Fn(usize) -> [u8; 4]) {
        let fixed: Vec<Fixed> = rest.iter().enumerate().map(|(i, a)| Fixed {
            rest: (*a).into(), bone: [self.bone, 0, 0, 0], weight: [255, 0, 0, 0], masks: masks(i), edge: 0.0, tangent: [0.0; 3], cover: [0; 4],
        }).collect();
        queue.write_buffer(&self.piece.moving, 0, bytemuck::cast_slice(&moving(points, normals, None)));
        queue.write_buffer(&self.piece.fixed, 0, bytemuck::cast_slice(&fixed));
    }
}

/// Карта рельефа со всеми уменьшенными копиями: издалека мелкие трещины не рябят.
fn relief_texture(device: &wgpu::Device, queue: &wgpu::Queue, map: &Sheets) -> wgpu::Texture {
    const LEVELS: u32 = 6;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("relief"),
        size: wgpu::Extent3d { width: map.size.0, height: map.size.1, depth_or_array_layers: 1 },
        mip_level_count: LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let (mut size, mut pixels) = (map.size, map.pixels.clone());
    for level in 0..LEVELS {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            bytemuck::cast_slice(&pixels),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.0 * 2), rows_per_image: None },
            wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        );
        let (w, half) = (size.0 as usize, (size.0 / 2, size.1 / 2));
        pixels = (0..half.1 as usize).flat_map(|y| (0..half.0 as usize).map(move |x| (2 * y * w + 2 * x, 2 * (y + 1) * w - w + 2 * x)))
            .map(|(a, b)| [0, 1].map(|k| ((pixels[a][k] as u32 + pixels[a + 1][k] as u32 + pixels[b][k] as u32 + pixels[b + 1][k] as u32 + 2) / 4) as u8))
            .collect();
        size = half;
    }
    texture
}

/// Что растёт на этом человеке: причёска, борода и усы вместе с именами. Чего нет, то `None`.
fn growing<'a>(model: &'a Model, p: &'a Person, rules: &ChildHair) -> [Option<(&'a str, &'a Cut)>; 3] {
    let find = |set: &'a HashMap<String, Cut>, name: &'a str| set.get(name).map(|cut| (name, cut));
    [find(&model.salon.hair, growth::hairstyle(p, rules)), find(&model.salon.beards, growth::beard(p)), find(&model.salon.moustaches, growth::moustache(p))]
}

/// Ресницы: каждый вид отдельным слоем и со своими уменьшенными копиями. Издалека ресницы тоньше точки
/// экрана, и копии превращают их в мягкую тень по краю века.
fn lash_texture(device: &wgpu::Device, queue: &wgpu::Queue, kinds: &[Vec<u8>]) -> wgpu::Texture {
    const LEVELS: u32 = 4;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lashes"),
        size: wgpu::Extent3d { width: LASH.0, height: LASH.1, depth_or_array_layers: kinds.len() as u32 },
        mip_level_count: LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer, art) in kinds.iter().enumerate() {
        let (mut size, mut pixels) = (LASH, art.clone());
        for level in 0..LEVELS {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level, origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 }, aspect: wgpu::TextureAspect::All },
                &pixels,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.0), rows_per_image: None },
                wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            );
            let (w, half) = (size.0 as usize, (size.0 / 2, size.1 / 2));
            pixels = (0..half.1 as usize).flat_map(|y| (0..half.0 as usize).map(move |x| (2 * y * w + 2 * x, 2 * (y + 1) * w - w + 2 * x)))
                .map(|(a, b)| ((pixels[a] as u32 + pixels[a + 1] as u32 + pixels[b] as u32 + pixels[b + 1] as u32 + 2) / 4) as u8).collect();
            size = half;
        }
    }
    texture
}

/// `closed`: сдвиги и нормали для закрытых глаз, у волос их нет.
fn moving(points: &[Vec3], normals: &[Vec3], closed: Option<(&[Vec3], &[Vec3])>) -> Vec<Moving> {
    points.iter().zip(normals).enumerate().map(|(i, (p, n))| {
        let (closing, m) = closed.map_or((Vec3::ZERO, *n), |(c, m)| (c[i], m[i]));
        let byte = |v: f32| (v * 127.0).round() as i8;
        Moving { position: (*p).into(), normal: (*n).into(), closing: closing.into(), closed_normal: [byte(m.x), byte(m.y), byte(m.z), 0], soft: [0; 4], give: [0; 4] }
    }).collect()
}

fn texture(device: &wgpu::Device, label: &str, size: (u32, u32), samples: u32, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })
}

fn depth(view: &wgpu::TextureView, store: wgpu::StoreOp) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store }),
        stencil_ops: None,
    }
}
