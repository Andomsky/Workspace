//! Рисование на видеокарте. Кадр попадает в текстуру, её показывает редактор или игра.

use crate::camera::{Camera, Framing};
use crate::look::{self, Backdrop, Eyes, Scene};
use crate::model::{Hair, Model};
use crate::pose::{self, Motion};
use crate::shape::{Shape, sagging};
use bytemuck::{Pod, Zeroable};
use genofond_core::{Person, Slider};
use glam::Mat4;
use std::sync::Arc;
use wgpu::util::DeviceExt;

const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SHADOW_SIZE: u32 = 2048;
const SAMPLES: u32 = 4;
const BONES: usize = 64;

/// Меняется при каждом движении ползунка.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Moving {
    position: [f32; 3],
    normal: [f32; 3],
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
    blink: [f32; 3],
}

/// Причёска или борода на видеокарте.
struct Piece {
    name: String,
    moving: wgpu::Buffer,
    fixed: wgpu::Buffer,
    index: wgpu::Buffer,
    count: u32,
}

struct Targets {
    size: (u32, u32),
    color: wgpu::Texture,
    view: wgpu::TextureView,
    smooth: wgpu::TextureView,
    depth: wgpu::TextureView,
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    model: Arc<Model>,
    shape: Shape,
    person: Option<Person>,
    scene: wgpu::Buffer,
    bones: wgpu::Buffer,
    moving: wgpu::Buffer,
    fixed: wgpu::Buffer,
    index: wgpu::Buffer,
    common: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    shadow_group: wgpu::BindGroup,
    shadow: wgpu::RenderPipeline,
    parts: Vec<(wgpu::RenderPipeline, std::ops::Range<u32>)>,
    hair_pipeline: wgpu::RenderPipeline,
    /// Причёска и борода текущего человека.
    pieces: [Option<Piece>; 2],
    floor: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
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
}

impl Renderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, model: Arc<Model>) -> Renderer {
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let count = model.rest.len();
        let scene = buffer("scene", size_of::<Scene>() as u64, wgpu::BufferUsages::UNIFORM);
        let bones = buffer("bones", (BONES * size_of::<Mat4>()) as u64, wgpu::BufferUsages::UNIFORM);
        let moving = buffer("moving", (count * size_of::<Moving>()) as u64, wgpu::BufferUsages::VERTEX);
        let fixed: Vec<Fixed> = (0..count).map(|i| Fixed {
            rest: model.rest[i].into(), bone: model.bone[i], weight: model.weight[i], masks: model.masks[i],
            edge: model.edge[i], blink: model.blink[i].into(),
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
            ],
        });
        let common = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("common"),
            layout: &common_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: scene.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: bones.as_entire_binding() },
            ],
        });
        let shadow_view = texture(device, "shadow", (SHADOW_SIZE, SHADOW_SIZE), 1, DEPTH, wgpu::TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let shadow_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow"),
            layout: &shadow_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&shadow_sampler) },
            ],
        });

        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, immediate_size: 0 });
        let light = layout(&[Some(&common_layout), Some(&shadow_layout)]);
        let dark = layout(&[Some(&common_layout)]);
        let moving_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let fixed_attributes = wgpu::vertex_attr_array![2 => Float32x3, 3 => Uint8x4, 4 => Unorm8x4, 5 => Unorm8x4, 6 => Float32, 7 => Float32x3];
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
        let parts = [("skin", "fs_skin"), ("eye_l", "fs_eye"), ("eye_r", "fs_eye"), ("lashes", "fs_lash"), ("shirt", "fs_shirt"), ("trousers", "fs_trousers"), ("belt", "fs_belt")]
            .map(|(part, entry)| (pipeline("vs_body", Some(entry), &body, None, true), model.part(part)))
            .into();
        let person = Person::default();
        Renderer {
            shadow: pipeline("vs_shadow", None, &body, None, true),
            hair_pipeline: pipeline("vs_hair", Some("fs_hair"), &body, None, true),
            pieces: [None, None],
            floor: pipeline("vs_floor", Some("fs_floor"), &[], Some(wgpu::BlendState::ALPHA_BLENDING), false),
            sky: pipeline("vs_sky", Some("fs_sky"), &[], None, false),
            shape: Shape::new(&model, &person),
            person: None,
            device: device.clone(),
            queue: queue.clone(),
            model, scene, bones, moving, fixed, index, common, shadow_view, shadow_group, parts,
            targets: None,
        }
    }

    pub fn model(&self) -> &Arc<Model> {
        &self.model
    }

    /// Форма последнего показанного человека: рост, вес, размеры для камеры.
    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    /// Камера, которая показывает лицо, бюст или весь рост этого человека.
    pub fn camera(&self, framing: Framing, aspect: f32) -> Camera {
        let motion = Motion { stoop: self.person.as_ref().map_or(0.0, stoop), ..Default::default() };
        let bones = pose::bones(&self.model, &self.shape, motion);
        Camera::frame(&self.shape, pose::face(&self.model, &self.shape, &bones), framing, aspect)
    }

    /// Пересчитывает форму, если человек изменился.
    pub fn set_person(&mut self, person: &Person) {
        if self.person.as_ref() == Some(person) {
            return;
        }
        self.shape = Shape::new(&self.model, person);
        self.queue.write_buffer(&self.moving, 0, bytemuck::cast_slice(&moving(&self.shape.points, &self.shape.normals)));
        let model = self.model.clone();
        for (slot, (name, set)) in [(&person.hairstyle, &model.hair), (&person.beard, &model.beards)].into_iter().enumerate() {
            let Some(hair) = set.get(name) else {
                self.pieces[slot] = None;
                continue;
            };
            if self.pieces[slot].as_ref().is_none_or(|p| p.name != *name) {
                self.pieces[slot] = Some(Piece::new(&self.device, name, hair, model.hair_bones));
            }
            let volume = if slot == 0 { person.signed(Slider::HairVolume) } else { person.signed(Slider::BeardDensity) * 0.5 };
            let (points, normals) = self.shape.hair(&model, hair, volume);
            self.queue.write_buffer(&self.pieces[slot].as_ref().unwrap().moving, 0, bytemuck::cast_slice(&moving(&points, &normals)));
        }
        self.person = Some(person.clone());
    }

    /// Рисует кадр и возвращает текстуру с ним.
    pub fn draw(&mut self, frame: &Frame) -> &wgpu::Texture {
        let size = (frame.size.0.max(1), frame.size.1.max(1));
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            let color = texture(&self.device, "frame", size, 1, COLOR, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC);
            self.targets = Some(Targets {
                size,
                view: color.create_view(&Default::default()),
                color,
                smooth: texture(&self.device, "smooth", size, SAMPLES, COLOR, wgpu::TextureUsages::empty()).create_view(&Default::default()),
                depth: texture(&self.device, "depth", size, SAMPLES, DEPTH, wgpu::TextureUsages::empty()).create_view(&Default::default()),
            });
        }
        let person = self.person.clone().unwrap_or_default();
        let aspect = size.0 as f32 / size.1 as f32;
        let scene = look::scene(&person, &self.shape, &frame.camera, aspect, frame.eyes, frame.motion.time, frame.backdrop);
        self.queue.write_buffer(&self.scene, 0, bytemuck::bytes_of(&scene));
        let motion = Motion { stoop: frame.motion.stoop.max(stoop(&person)), ..frame.motion };
        let bones = pose::bones(&self.model, &self.shape, motion);
        self.queue.write_buffer(&self.bones, 0, bytemuck::cast_slice(&bones));

        let targets = self.targets.as_ref().unwrap();
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                depth_stencil_attachment: Some(depth(&self.shadow_view, wgpu::StoreOp::Store)),
                ..Default::default()
            });
            self.bind_body(&mut pass);
            pass.set_pipeline(&self.shadow);
            self.parts.iter().for_each(|(_, range)| pass.draw_indexed(range.clone(), 0, 0..1));
            self.pieces.iter().flatten().for_each(|p| p.draw(&mut pass));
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
            for (pipeline, range) in &self.parts {
                pass.set_pipeline(pipeline);
                pass.draw_indexed(range.clone(), 0, 0..1);
            }
            pass.set_pipeline(&self.hair_pipeline);
            self.pieces.iter().flatten().for_each(|p| p.draw(&mut pass));
            pass.set_pipeline(&self.sky);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.floor);
            pass.draw(0..6, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        &self.targets.as_ref().unwrap().color
    }

    fn bind_body(&self, pass: &mut wgpu::RenderPass) {
        pass.set_bind_group(0, &self.common, &[]);
        pass.set_vertex_buffer(0, self.moving.slice(..));
        pass.set_vertex_buffer(1, self.fixed.slice(..));
        pass.set_index_buffer(self.index.slice(..), wgpu::IndexFormat::Uint16);
    }
}

/// Спина сутулится вместе с тем, как обвисает кожа.
fn stoop(person: &Person) -> f32 {
    sagging(person) * 0.75
}

impl Piece {
    fn new(device: &wgpu::Device, name: &str, hair: &Hair, bones: [u8; 2]) -> Piece {
        let fixed: Vec<Fixed> = hair.points.iter().map(|p| {
            let [along, shade, ao, hold] = p.look;
            // У волос на месте морганий лежит направление пряди.
            Fixed { rest: p.rest.into(), bone: [bones[0], bones[1], 0, 0], weight: [hold, 255 - hold, 0, 0],
                    masks: [along, shade, ao, 0], edge: 0.0, blink: p.tangent.into() }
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

fn moving(points: &[glam::Vec3], normals: &[glam::Vec3]) -> Vec<Moving> {
    points.iter().zip(normals).map(|(p, n)| Moving { position: (*p).into(), normal: (*n).into() }).collect()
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
