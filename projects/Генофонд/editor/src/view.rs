//! Сцена с персонажем: камера, жесты, взгляд и моргание.

use eframe::egui::{self, Color32, Pos2, Rect, Sense, TextureId, Ui, pos2, vec2};
use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use genofond_core::{Person, barber::ChildHair, growth, random::Random};
use genofond_engine::{Activity, Backdrop, Camera, Eyes, Frame, Framing, Model, Motion, Outfit, Renderer};
use std::collections::HashMap;
use std::sync::Arc;

/// Портрет в семье: размер на экране.
pub const PORTRAIT: egui::Vec2 = vec2(74.0, 90.0);

/// Один кадр: движок и текстура, в которую он рисует.
struct Screen {
    renderer: Renderer,
    texture: Option<(TextureId, (u32, u32))>,
}

impl Screen {
    /// `dt`: сколько прошло с прошлого кадра. За это время живот успевает качнуться.
    fn paint(&mut self, ui: &Ui, state: &RenderState, rect: Rect, person: &Person, frame: &Frame, dt: f32) {
        self.renderer.set_person(person);
        self.renderer.live(frame.motion, dt);
        let view = self.renderer.draw(frame).create_view(&Default::default());
        let id = match self.texture {
            Some((id, size)) if size == frame.size => id,
            Some((id, _)) => {
                state.renderer.write().update_egui_texture_from_wgpu_texture(&state.device, &view, wgpu::FilterMode::Linear, id);
                id
            }
            None => state.renderer.write().register_native_texture(&state.device, &view, wgpu::FilterMode::Linear),
        };
        self.texture = Some((id, frame.size));
        ui.painter().image(id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
}

/// Готовый портрет: кого и с каким лицом он показывает.
struct Portrait {
    person: Person,
    id: TextureId,
    /// Держит картинку, пока на неё смотрят.
    _texture: wgpu::Texture,
}

pub struct View {
    now: Screen,
    /// Второй экран нужен только для сравнения.
    before: Option<Screen>,
    /// Экран, на котором по одному снимаем портреты родни.
    painter: Option<Renderer>,
    portraits: HashMap<u32, Portrait>,
    /// Портрет уже сняли в этом кадре: остальные подождут следующего, чтобы сцена не дёргалась.
    painted: bool,
    camera: Camera,
    goal: Camera,
    /// Кадр, который подошёл бы этому человеку сам по себе, без поворотов и приближения.
    fit: Camera,
    framing: Framing,
    /// Персонаж дышит, моргает и следит за камерой.
    pub alive: bool,
    pub outfit: Outfit,
    /// Чем занят персонаж и с какого времени. `was`: чем был занят до этого, оно плавно затихает.
    activity: Activity,
    since: f64,
    was: (Activity, f64),
    last_frame: f64,
    blink_at: f64,
    random: Random,
    started: bool,
}

impl View {
    pub fn new(state: &RenderState) -> View {
        let renderer = Renderer::new(&state.device, &state.queue, Arc::new(Model::load()));
        let camera = renderer.camera(Framing::Face, 1.0);
        View {
            now: Screen { renderer, texture: None },
            before: None, painter: None, portraits: HashMap::new(), painted: false,
            camera, goal: camera, fit: camera, framing: Framing::Face, alive: true, outfit: Outfit::Dressed, activity: Activity::Stand, since: 0.0, was: (Activity::Stand, 0.0), last_frame: 0.0, blink_at: 2.0, random: Random::new(1), started: false,
        }
    }

    pub fn model(&self) -> &Arc<Model> {
        self.now.renderer.model()
    }

    /// Видна ли у этой причёски кожа головы: тогда на ней отрастает щетина.
    pub fn shows_scalp(&self, person: &Person, rules: &ChildHair) -> bool {
        let hair = &self.model().salon.hair;
        hair.get(growth::hairstyle(person, rules)).is_some_and(|cut| cut.is_bare() || cut.map != hair["bald"].map)
    }

    /// Обхват поясницы там, где носят ремень, в сантиметрах.
    pub fn waist_cm(&self) -> f32 {
        self.now.renderer.shape().girth_cm
    }

    pub fn weight_kg(&self) -> f32 {
        self.now.renderer.shape().weight_kg
    }

    pub fn framing(&self) -> Framing {
        self.framing
    }

    /// Подействовал ли ползунок полностью. Ложь: лицо упёрлось в предел анатомии.
    pub fn full_effect(&self, person: &Person, s: genofond_core::Slider) -> bool {
        person.signed(s).abs() < 0.05 || self.now.renderer.shape().kept[s as usize] > 0.93
    }

    /// Какие причёски носят дети. Действует на оба экрана сравнения.
    pub fn set_rules(&mut self, rules: &ChildHair) {
        self.now.renderer.set_rules(rules);
        if let Some(before) = &mut self.before {
            before.renderer.set_rules(rules);
        }
        if let Some(painter) = &mut self.painter {
            painter.set_rules(rules);
        }
    }

    /// Пересчитывает форму до показа, чтобы числа рядом были свежими.
    pub fn prepare(&mut self, person: &Person) {
        self.now.renderer.set_person(person);
    }

    pub fn activity(&self) -> Activity {
        self.activity
    }

    /// Начинает другое движение. Чтобы его было видно, отходим на весь рост.
    pub fn start(&mut self, activity: Activity, time: f64) {
        self.was = (self.activity, self.since);
        (self.activity, self.since) = (activity, time);
        if activity != Activity::Stand && self.framing != Framing::Body {
            self.look_at(Framing::Body);
        }
    }

    /// Плавно переводит камеру на лицо, бюст или весь рост. Поворот остаётся прежним.
    pub fn look_at(&mut self, framing: Framing) {
        self.framing = framing;
        self.started = false;
    }

    /// Рисует сцену. `placing`: ждём касания кожи, тогда возвращает его место на нейтральном теле
    /// (или None внутри, если коснулись одежды или фона).
    pub fn show(&mut self, ui: &mut Ui, state: &RenderState, rect: Rect, person: &Person, before: Option<&Person>, placing: bool) -> Option<Option<[f32; 3]>> {
        let halves = if before.is_some() { 2.0 } else { 1.0 };
        let aspect = (rect.width() / halves) / rect.height().max(1.0);
        self.now.renderer.set_person(person);
        let mut fit = self.now.renderer.camera(self.framing, aspect);
        if self.framing == Framing::Body {
            // Под ногами оставляем место для кнопок и подписи.
            fit.distance *= 1.06;
            fit.target.y *= 0.95;
        }
        if !self.started {
            self.goal = Camera { yaw: self.goal.yaw, pitch: self.goal.pitch, ..fit };
            self.started = true;
        } else {
            // Человек вырос или постарел, или сменился размер окна: кадр идёт за ним, а приближение остаётся.
            self.goal.distance *= fit.distance / self.fit.distance;
            self.goal.target += fit.target - self.fit.target;
        }
        self.fit = fit;
        let tap = self.gestures(ui, rect).filter(|_| placing && before.is_none());
        self.goal = self.goal.above_floor();

        let (time, dt) = ui.input(|i| (i.time, i.stable_dt.min(0.1)));
        let t = 1.0 - (-dt * 9.0).exp();
        let mix = |a: f32, b: f32| if (b - a).abs() < 1e-3 { b } else { a + (b - a) * t };
        let moving = self.camera != self.goal;
        self.camera = Camera {
            yaw: mix(self.camera.yaw, self.goal.yaw),
            pitch: mix(self.camera.pitch, self.goal.pitch),
            distance: mix(self.camera.distance, self.goal.distance),
            target: [0, 1, 2].map(|k| mix(self.camera.target[k], self.goal.target[k])).into(),
        };

        let (motion, eyes) = self.life(time);
        // Прошлое движение затихает за полсекунды, новое в это время начинается.
        let (new, old) = (self.activity.motion((time - self.since) as f32), self.was.0.motion((time - self.was.1) as f32));
        let fades = 1.0 - ((time - self.since) as f32 / 0.5).clamp(0.0, 1.0);
        let motion = Motion { step: if new.stride > 0.0 { new.step } else { old.step }, stride: new.stride.max(old.stride * fades), squat: new.squat.max(old.squat * fades), air: new.air.max(old.air * fades), ..motion };
        let passed = (time - std::mem::replace(&mut self.last_frame, time)) as f32;
        // На телефоне полная плотность точек не видна, а батарею ест.
        let density = ui.ctx().pixels_per_point().min(2.0);
        let size = ((rect.width() / halves * density) as u32, (rect.height() * density) as u32);
        // Сбоку голова занимает место позади лица: смотрим на её середину, а не на лицо.
        let mut camera = self.camera;
        if self.framing != Framing::Body {
            camera.target.z -= 0.32 * self.now.renderer.shape().head_scale * self.camera.yaw.sin().powi(2);
        }
        let mut frame = Frame { size, camera, motion, eyes, backdrop: Backdrop::default(), outfit: self.outfit };
        match before {
            Some(old) => {
                let (left, right) = rect.split_left_right_at_fraction(0.5);
                let another = || Screen { renderer: self.now.renderer.another(), texture: None };
                let screen = self.before.get_or_insert_with(another);
                self.now.paint(ui, state, right, person, &frame, passed);
                // Лица сравниваем на одной высоте, а в полный рост разница видна как есть.
                if self.framing != Framing::Body {
                    screen.renderer.set_person(old);
                    frame.camera.target += screen.renderer.camera(self.framing, aspect).target - self.now.renderer.camera(self.framing, aspect).target;
                }
                screen.paint(ui, state, left, old, &frame, passed);
            }
            None => self.now.paint(ui, state, rect, person, &frame, passed),
        }
        if self.alive {
            ui.ctx().request_repaint_after_secs(1.0 / 30.0);
        }
        if moving || self.activity != Activity::Stand || fades > 0.0 || self.now.renderer.wobbles() {
            ui.ctx().request_repaint();
        }
        tap.map(|p| {
            let at = [(p.x - rect.left()) / rect.width() * 2.0 - 1.0, 1.0 - (p.y - rect.top()) / rect.height() * 2.0];
            self.now.renderer.pick(&frame, at).map(|v| v.to_array())
        })
    }

    /// Новый кадр: можно снять ещё один портрет.
    pub fn next_frame(&mut self) {
        self.painted = false;
    }

    /// Портрет человека в семье. Если лицо изменилось, снимает заново, но не больше одного за кадр. None: ещё не готов.
    pub fn portrait(&mut self, ui: &Ui, state: &RenderState, key: u32, person: &Person) -> Option<TextureId> {
        let fresh = self.portraits.get(&key).is_some_and(|p| p.person == *person);
        if fresh || self.painted {
            if !fresh {
                ui.ctx().request_repaint();
            }
            return self.portraits.get(&key).map(|p| p.id);
        }
        self.painted = true;
        let renderer = self.painter.get_or_insert_with(|| self.now.renderer.another());
        renderer.set_person(person);
        let density = ui.ctx().pixels_per_point().clamp(1.5, 2.0);
        let size = ((PORTRAIT.x * density) as u32, (PORTRAIT.y * density) as u32);
        let mut camera = renderer.camera(Framing::Face, PORTRAIT.x / PORTRAIT.y);
        // Вполоборота лицо читается лучше, чем прямо, а взгляд остаётся на зрителе.
        camera.yaw = 0.24;
        let frame = Frame { size, camera, motion: Motion::default(), eyes: Eyes { gaze: [0.24, 0.0], closed: 0.0 }, backdrop: Backdrop::default(), outfit: Outfit::Dressed };
        let drawn = renderer.draw(&frame);
        // Экран один на всех, поэтому готовый кадр переносим в свою картинку.
        let texture = state.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("portrait"), size: drawn.size(), mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: drawn.format(),
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[],
        });
        let mut encoder = state.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_texture(drawn.as_image_copy(), texture.as_image_copy(), drawn.size());
        state.queue.submit([encoder.finish()]);
        let view = texture.create_view(&Default::default());
        let mut egui = state.renderer.write();
        let id = match self.portraits.get(&key) {
            Some(old) => {
                egui.update_egui_texture_from_wgpu_texture(&state.device, &view, wgpu::FilterMode::Linear, old.id);
                old.id
            }
            None => egui.register_native_texture(&state.device, &view, wgpu::FilterMode::Linear),
        };
        self.portraits.insert(key, Portrait { person: person.clone(), id, _texture: texture });
        Some(id)
    }

    /// Забывает портреты тех, кого больше нет.
    pub fn keep_portraits(&mut self, state: &RenderState, needed: impl Fn(u32) -> bool) {
        let gone: Vec<u32> = self.portraits.keys().copied().filter(|k| !needed(*k)).collect();
        for key in gone {
            if let Some(old) = self.portraits.remove(&key) {
                state.renderer.write().free_texture(&old.id);
            }
        }
    }

    /// Поворот, сдвиг и приближение. Возвращает место короткого касания.
    fn gestures(&mut self, ui: &mut Ui, rect: Rect) -> Option<Pos2> {
        let r = ui.interact(rect, ui.scope_id().with("scene"), Sense::click_and_drag());
        let touch = ui.input(|i| i.multi_touch());
        let shift = |delta: egui::Vec2, camera: &mut Camera| camera.target.y += delta.y * camera.distance * 0.0011;
        if let Some(touch) = touch.filter(|t| rect.contains(t.center_pos)) {
            self.zoom(1.0 / touch.zoom_delta);
            shift(touch.translation_delta, &mut self.goal);
        } else if r.dragged_by(egui::PointerButton::Primary) {
            self.goal.yaw -= r.drag_delta().x * 0.009;
            self.goal.pitch = (self.goal.pitch + r.drag_delta().y * 0.006).clamp(-0.7, 1.0);
        } else if r.dragged() {
            shift(r.drag_delta(), &mut self.goal);
        }
        if r.hovered() && touch.is_none() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            self.zoom((-scroll * 0.0022).exp() / pinch);
        }
        if r.double_clicked() {
            self.goal.yaw = 0.0;
            self.goal.pitch = 0.0;
            self.started = false;
        }
        // Лишние обороты не копим: иначе камера раскручивалась бы обратно.
        let turns = (self.goal.yaw / std::f32::consts::TAU).round() * std::f32::consts::TAU;
        self.goal.yaw -= turns;
        self.camera.yaw -= turns;
        if r.clicked() { r.interact_pointer_pos() } else { None }
    }

    fn zoom(&mut self, k: f32) {
        let size = self.now.renderer.shape().head_scale;
        self.goal.distance = (self.goal.distance * k).clamp(3.2 * size, 75.0);
    }

    fn life(&mut self, time: f64) -> (Motion, Eyes) {
        if !self.alive {
            return Default::default();
        }
        const BLINK: f64 = 0.17;
        if time > self.blink_at + BLINK {
            self.blink_at = time + self.random.range(1.8, 5.5) as f64;
        }
        let closed = if time > self.blink_at { ((time - self.blink_at) / BLINK * std::f64::consts::PI).sin() as f32 } else { 0.0 };
        // Глаза следят за камерой, голова чуть поворачивается следом. Сбоку взгляд отпускает.
        let near = |a: f32, limit: f32| a.clamp(-limit, limit) * (1.0 - ((a.abs() - 1.1) / 0.6).clamp(0.0, 1.0));
        let head = [near(self.camera.yaw, 0.12), near(self.camera.pitch, 0.06)];
        let gaze = [near(self.camera.yaw, 0.55) - head[0], near(self.camera.pitch, 0.30) - head[1]];
        (Motion { time: time as f32, head, ..Default::default() }, Eyes { gaze, closed })
    }
}

/// Ширина подписи вместе с подложкой.
pub fn caption_width(ui: &Ui, text: &str) -> f32 {
    ui.painter().layout_no_wrap(text.into(), crate::theme::text(13.5), crate::theme::INK).size().x + 18.0
}

/// Подпись поверх сцены: светлый текст на полупрозрачной подложке.
pub fn caption(ui: &Ui, at: Pos2, align: egui::Align2, text: &str) {
    let galley = ui.painter().layout_no_wrap(text.into(), crate::theme::text(13.5), crate::theme::INK);
    let rect = align.anchor_size(at, galley.size() + vec2(18.0, 10.0));
    ui.painter().rect_filled(rect, 12.0, crate::theme::PANEL.gamma_multiply(0.80));
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, crate::theme::INK);
}
