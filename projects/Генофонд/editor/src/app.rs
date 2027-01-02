//! Редактор: раскладка экрана, вкладки и ползунки.

use crate::developer::Lab;
use crate::kin::Likeness;
use crate::sheets::{Files, Sheet};
use crate::theme::{self, INK, MUTED};
use crate::view::{View, caption, caption_width};
use crate::widgets::{self, Change, Icon, Row, Typing};
use eframe::egui::{self, Align2, Color32, Id, Rect, Ui, pos2, vec2};
use eframe::egui_wgpu::RenderState;
use genofond_core::barber::{self, BEARDS, ChildHair, HAIRSTYLES, MOUSTACHES, Shelf, Whiskers};
use genofond_core::person::{ADULT, DYES, MAX_AGE, MAX_MOLES, MAX_UNSHAVEN, Mole};
use genofond_core::random::Random;
use genofond_core::{Aging, Family, Gene, Group, History, Library, Part, Person, Role, Sex, Slider, albinism, balding, genes, growth, lashes, marks, metabolism, pelt, place, squint, units};
use genofond_engine::{Activity, Framing, LONGEST_BELT, Outfit, look, shape};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// С такой ширины окна панель стоит справа, у́же она снизу.
pub const WIDE: f32 = 760.0;

const PEOPLES: [&str; 3] = ["Негроидное", "Монголоидное", "Европеоидное"];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tab {
    Basics,
    Family,
    Trait(Group),
}

/// То, что переживает закрытие программы.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    /// Открытый персонаж. В семье он лежит под номером `open`, туда его правки переносит `App::sync`.
    pub person: Person,
    pub family: Family,
    pub open: u32,
    pub library: Library,
    pub people: Vec<Person>,
    pub precise: bool,
    pub alive: bool,
    /// Показывать ли во вкладке «Семья» шансы, копии генов и деревню.
    pub developer: bool,
    /// Что настроено руками: перед заменой этого шаблоном предупреждаем.
    pub by_hand: Vec<String>,
    /// Какие причёски делают детям.
    pub child_hair: ChildHair,
}

impl Default for Saved {
    fn default() -> Self {
        Saved { person: first_person(), family: Family::default(), open: 0, library: Library::default(), people: vec![], precise: false, alive: true, developer: false, by_hand: vec![], child_hair: ChildHair::default() }
    }
}

/// Действие, которое меняет сразу много настроек. Если среди них есть сделанные руками, сначала спросим.
#[derive(Clone)]
pub enum Sweep {
    Gene(Gene),
    /// Другой персонаж целиком: случайный, сохранённый или из кода.
    Person(Box<Person>, String),
    Reset(Group),
    /// Вес и мускулы по обмену веществ.
    Usual,
    /// Доля народа: у всего лица или у одной его части. Доли дают 100%, и эта теснит остальные.
    Share(Option<Part>, usize, f32),
    /// Часть лица снова как всё лицо.
    OwnBase(Part),
    /// Образец цвета ставит сразу два ползунка.
    Color(Group, [Slider; 2], (f32, f32)),
}

/// Под каким именем помним долю народа, которую поставили руками.
fn share_mark(part: Option<Part>, people: usize) -> String {
    part.map_or(format!("ancestry.{people}"), |p| format!("base.{p:?}.{people}"))
}

fn color_name(group: Group) -> &'static str {
    match group { Group::Skin => "Цвет кожи", Group::Hair => "Цвет волос", _ => "Цвет глаз" }
}

fn first_person() -> Person {
    let mut p = Person { name: "Анна".into(), hairstyle: "shoulder".into(), age: 27.0, ..Default::default() };
    for (s, v) in [(Slider::SkinTone, 80.0), (Slider::HairDark, 62.0), (Slider::HairRed, 28.0), (Slider::EyeDark, 12.0), (Slider::EyeGreen, 60.0), (Slider::LipColor, 52.0)] {
        p.set(s, v);
    }
    p
}

pub struct App {
    pub saved: Saved,
    pub history: History,
    pub view: View,
    pub tab: Tab,
    pub sheet: Option<Sheet>,
    pub files: Files,
    /// Шаг истории, с которым сравниваем. None: сравнение выключено.
    pub compare: Option<usize>,
    /// Родственник, который стоит рядом для сравнения, и черта, которую в нём смотрим.
    pub beside: Option<(u32, Part)>,
    /// В кого пошёл открытый персонаж: считаем один раз, пока он не изменится.
    pub likeness: Option<Likeness>,
    /// Кто только что родился: к его портрету ряд детей прокрутится сам.
    pub newborn: Option<u32>,
    pub lab: Lab,
    /// Попросили больше не предупреждать. До закрытия программы.
    pub no_warnings: bool,
    /// Показывать причёски и другого пола.
    any_hair: bool,
    /// Ждём касания кожи, чтобы поставить родинку.
    placing: bool,
    search: String,
    pub typing: Typing,
    /// Какой готовый набор взяли последним в каждой части: свой можно тут же подправить.
    pub worn: BTreeMap<Part, String>,
    toast: Option<(String, f64)>,
    pub random: Random,
    pub gpu: RenderState,
    /// Что уже записано: пока ничего не изменилось, семью не упаковываем заново.
    stored: Option<Saved>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> App {
        theme::apply(&cc.egui_ctx);
        let saved = housed(cc.storage.and_then(|s| eframe::get_value(s, eframe::APP_KEY)).unwrap_or_default());
        crate::keep(&saved);
        let state = cc.wgpu_render_state.as_ref().expect("нужна видеокарта с поддержкой wgpu");
        let mut view = View::new(state);
        view.alive = saved.alive;
        view.prepare(&saved.person);
        App {
            history: begun(&saved),
            no_warnings: false, any_hair: false,
            saved, view, tab: Tab::Basics, sheet: None, files: Files::default(), compare: None, beside: None, likeness: None, newborn: None, lab: Lab::default(), placing: false,
            search: String::new(), worn: BTreeMap::new(), typing: None, toast: None, random: Random::new(1), gpu: state.clone(), stored: None,
        }
    }

    /// Запоминает изменение в истории.
    pub fn changed(&mut self, label: &str) {
        self.history.record(label, &self.saved.person);
    }

    /// То же, но это настроили руками. `what`: имя ползунка в файле персонажа или другое своё имя.
    fn tuned(&mut self, what: &str, label: &str) {
        self.changed(label);
        self.history.touch(what);
    }

    /// Какие доли этой основы поставили руками: они уступают место последними.
    fn kept(&self, part: Option<Part>) -> [bool; 3] {
        std::array::from_fn(|i| self.history.by_hand().contains(&share_mark(part, i)))
    }

    /// Каким станет персонаж после такого действия.
    fn after(&self, sweep: &Sweep) -> Person {
        let mut p = self.saved.person.clone();
        match sweep {
            Sweep::Gene(gene) => gene.apply(&mut p),
            Sweep::Person(other, _) => p = (**other).clone(),
            Sweep::Reset(group) => {
                p.reset(|s| s.info().group == *group);
                p.bases.retain(|part, _| part.group() != *group);
            }
            Sweep::Usual => (p.weight, p.muscle) = metabolism::usual(&p, metabolism::Table::PLENTY),
            Sweep::Share(None, i, share) => p.set_ancestry(*i, *share, self.kept(None)),
            Sweep::Share(Some(part), i, share) => p.set_base_share(*part, *i, *share, self.kept(Some(*part))),
            Sweep::OwnBase(part) => { p.bases.remove(part); }
            Sweep::Color(_, sliders, sample) => {
                p.set(sliders[0], sample.0);
                p.set(sliders[1], sample.1);
            }
        }
        p
    }

    /// Настроенное руками, которое это действие заменит.
    fn losses(&self, sweep: &Sweep) -> Vec<String> {
        let (now, new) = (&self.saved.person, self.after(sweep));
        // Сам ползунок, который сейчас тянут, не потеря.
        let own = if let Sweep::Share(part, i, _) = sweep { share_mark(*part, *i) } else { String::new() };
        let mut lost: Vec<String> = [None].into_iter().chain(Part::WITH_BASE.map(Some)).flat_map(|part| (0..3).map(move |i| (part, i))).filter_map(|(part, i)| {
            let mark = share_mark(part, i);
            let share = |p: &Person| part.map_or(p.ancestry, |part| p.base(part))[i] * 100.0;
            (mark != own && self.history.by_hand().contains(&mark) && (share(now) - share(&new)).abs() > 0.05).then(|| {
                format!("{}: {} {:.0}%", part.map_or("Происхождение", Part::name), PEOPLES[i].to_lowercase(), share(now))
            })
        }).collect();
        lost.extend(self.history.by_hand().iter().filter_map(|what| {
            if let Some(s) = Slider::from_id(what) {
                return ((now.get(s) - new.get(s)).abs() > 0.5).then(|| format!("{}: {}", s.info().group.name(), s.info().name.to_lowercase()));
            }
            // Другой образец цвета это не потеря: его и выбирают.
            let moved = |s: Slider| !matches!(sweep, Sweep::Color(..)) && (now.get(s) - new.get(s)).abs() > 0.5;
            let (name, lost) = match what.as_str() {
                "weight" => ("Вес", (now.weight - new.weight).abs() > 0.5),
                "muscle" => ("Мускулы", (now.muscle - new.muscle).abs() > 0.5),
                "hairstyle" => ("Причёска", now.hairstyle != new.hairstyle),
                "beard" => ("Борода", now.beard != new.beard),
                "moustache" => ("Усы", now.moustache != new.moustache),
                "trimmed_brows" => ("Уход за бровями", now.trimmed_brows != new.trimmed_brows),
                "clothes" => ("Цвет одежды", now.clothes != new.clothes),
                "Цвет кожи" => ("Цвет кожи", moved(Slider::SkinTone) || moved(Slider::SkinWarmth)),
                "Цвет волос" => ("Цвет волос", moved(Slider::HairDark) || moved(Slider::HairRed)),
                "Цвет глаз" => ("Цвет глаз", moved(Slider::EyeDark) || moved(Slider::EyeGreen)),
                "moles" => ("Родовые родинки", now.moles != new.moles),
                _ => return None,
            };
            lost.then(|| name.to_string())
        }));
        lost
    }

    /// Делает действие сразу или, если пропадут правки человека, сначала спрашивает.
    pub fn sweep(&mut self, sweep: Sweep) {
        // Уже спросили: пока не ответили, ползунок под окном ничего не меняет.
        if matches!(self.sheet, Some(Sheet::Warning(..))) {
            return;
        }
        // Персонажа с роднёй другой не заменяет, а встаёт рядом: терять нечего.
        let stays = matches!(sweep, Sweep::Person(..)) && self.has_kin();
        let lost = if self.no_warnings || stays { vec![] } else { self.losses(&sweep) };
        if lost.is_empty() { self.sweep_now(sweep) } else { self.sheet = Some(Sheet::Warning(sweep, lost)) }
    }

    pub fn sweep_now(&mut self, sweep: Sweep) {
        let (person, before) = (self.after(&sweep), self.saved.person.clone());
        let share = |p: &Person, part: Option<Part>| part.map_or(p.ancestry, |part| p.base(part));
        let based = |what: &str, part: Part| (0..3).any(|i| what == share_mark(Some(part), i));
        let label = match &sweep {
            Sweep::Gene(gene) => format!("Ген: {}", gene.name),
            Sweep::Person(_, label) => label.clone(),
            Sweep::Reset(group) => format!("Сброс: {}", group.name()),
            Sweep::Usual => "Вес по обмену веществ".into(),
            Sweep::Share(None, ..) => "Происхождение".into(),
            Sweep::Share(..) | Sweep::OwnBase(_) => "Основа черты".into(),
            Sweep::Color(group, ..) => color_name(*group).into(),
        };
        if let Sweep::Person(..) = sweep {
            self.replace(person, &label);
        } else if let Sweep::Share(..) = sweep {
            // Ползунок ещё тянут: все движения это один шаг истории.
            self.saved.person = person;
            self.changed(&label);
        } else {
            self.saved.person = person;
            self.history.close();
            self.changed(&label);
            self.history.close();
        }
        let of = |what: &str| Slider::from_id(what);
        match sweep {
            Sweep::Gene(gene) => self.history.forget(|what| of(what).is_some_and(|s| Part::of(s) == gene.part) || based(what, gene.part)),
            Sweep::Person(..) => self.history.forget(|_| true),
            Sweep::Reset(group) => self.history.forget(|what| of(what).is_some_and(|s| s.info().group == group) || Part::WITH_BASE.into_iter().any(|p| p.group() == group && based(what, p))),
            Sweep::Usual => self.history.forget(|what| what == "weight" || what == "muscle"),
            Sweep::Share(part, i, _) => {
                // Доли, которым пришлось уступить, уже не такие, как их ставили.
                let changed: Vec<String> = (0..3).filter(|k| *k != i && (share(&before, part)[*k] - share(&self.saved.person, part)[*k]).abs() > 5e-4).map(|k| share_mark(part, k)).collect();
                self.history.forget(|what| changed.iter().any(|c| c == what));
                self.history.touch(&share_mark(part, i));
            }
            Sweep::OwnBase(part) => self.history.forget(|what| based(what, part)),
            Sweep::Color(group, sliders, _) => {
                self.history.forget(|what| of(what).is_some_and(|s| sliders.contains(&s)));
                self.history.touch(color_name(group));
            }
        }
    }

    pub fn say(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        self.toast = Some((text.into(), ctx.input(|i| i.time) + 2.8));
    }

    /// Ставит другого персонажа целиком: из файла, кода или случайного.
    pub fn replace(&mut self, person: Person, label: &str) {
        if self.has_kin() {
            self.sync();
            let id = self.saved.family.settle(person);
            return self.visit(id);
        }
        self.part_from_same_sex(&person);
        self.saved.person = person;
        self.history.close();
        self.changed(label);
        self.history.close();
        self.view.look_at(self.view.framing());
    }

    /// Принимает сохранение, которое пришло уже после запуска.
    fn receive(&mut self, saved: Saved) {
        let saved = housed(saved);
        if self.history.can_undo() {
            self.sync();
            let mine = std::mem::replace(&mut self.saved.family, saved.family);
            self.saved.open += self.saved.family.join(mine);
            // Пока хранилище отвечало, человека уже начали менять: его не трогаем, добавляем остальное.
            let known: Vec<String> = self.saved.people.iter().map(|p| p.name.clone()).collect();
            self.saved.people.extend(saved.people.into_iter().filter(|p| !known.contains(&p.name)));
            for gene in saved.library.genes {
                if !self.saved.library.of(gene.part).any(|g| g.name == gene.name) {
                    self.saved.library.add(gene);
                }
            }
            return;
        }
        self.view.alive = saved.alive;
        self.history = begun(&saved);
        (self.compare, self.beside) = (None, None);
        self.saved = saved;
        self.view.look_at(self.view.framing());
    }

    pub fn go_to_step(&mut self, step: usize) {
        self.saved.person = self.history.go(step).clone();
    }

    fn open(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.placing = false;
            self.view.look_at(match tab {
                Tab::Trait(Group::Body | Group::Fat | Group::Muscles) => Framing::Body,
                Tab::Trait(Group::Hair) => Framing::Bust,
                Tab::Basics | Tab::Family => Framing::Bust,
                _ => Framing::Face,
            });
        }
    }

    // --- Сцена --------------------------------------------------------------------------

    fn scene(&mut self, ui: &mut Ui, rect: Rect, frame: &eframe::Frame) {
        let state = frame.wgpu_render_state().expect("рисуем через wgpu").clone();
        let kin = self.beside.and_then(|(id, _)| self.saved.family.people.get(&id)).map(|r| r.person.clone());
        let before = kin.clone().or_else(|| self.compare.map(|step| self.history.person(step).clone()));
        if let Some(touched) = self.view.show(ui, &state, rect, &self.saved.person, before.as_ref(), self.placing) {
            self.place_mole(ui.ctx(), touched);
        }

        let (left, right, top, bottom) = (rect.left() + 32.0, rect.right() - 32.0, rect.top() + 32.0, rect.bottom() - 32.0);
        if widgets::round_button(ui, pos2(left, top), Icon::Undo, "Отменить", false, self.history.can_undo()) {
            self.saved.person = self.history.undo().clone();
        }
        if widgets::round_button(ui, pos2(left + 50.0, top), Icon::Redo, "Вернуть", false, self.history.can_redo()) {
            self.saved.person = self.history.redo().clone();
        }
        if widgets::round_button(ui, pos2(left + 100.0, top), Icon::History, "История", false, true) {
            self.sheet = Some(Sheet::History);
        }
        if widgets::round_button(ui, pos2(right, top), Icon::Save, "Персонажи и код", false, true) {
            self.sheet = Some(Sheet::Files);
        }
        if widgets::round_button(ui, pos2(right - 50.0, top), Icon::Compare, "Сравнить: было и стало", before.is_some(), true) {
            self.compare = if before.is_some() { None } else { Some(0) };
            self.beside = None;
            self.view.look_at(self.view.framing());
        }
        if widgets::round_button(ui, pos2(right - 100.0, top), Icon::Dice, "Случайный персонаж", false, true) {
            let seed = ui.input(|i| (i.time * 1000.0) as u64 ^ self.random.next());
            self.random = Random::new(seed);
            let person = self.stranger();
            self.sweep(Sweep::Person(person.into(), "Случайный персонаж".into()));
        }
        for (i, (framing, icon, hint)) in [(Framing::Face, Icon::Face, "Лицо"), (Framing::Bust, Icon::Bust, "По плечи"), (Framing::Body, Icon::Body, "В полный рост")].into_iter().enumerate() {
            if widgets::round_button(ui, pos2(right - 100.0 + 50.0 * i as f32, bottom), icon, hint, self.view.framing() == framing, true) {
                self.view.look_at(framing);
            }
        }

        let p = &self.saved.person;
        match &before {
            None => {
                let sex = if p.sex == Sex::Male { "Мужчина" } else { "Женщина" };
                let text = format!("{} · {:.0} см · {:.0} кг", units::years(p.age), units::height_cm(p), self.view.weight_kg());
                // На узком телефоне пол не помещается: подпись налезла бы на кнопки справа. Он и так виден.
                let (full, room) = (format!("{sex}, {text}"), right - 100.0 - 30.0 - (rect.left() + 12.0));
                caption(ui, pos2(rect.left() + 12.0, rect.bottom() - 14.0), Align2::LEFT_BOTTOM, if caption_width(ui, &full) < room { &full } else { &text });
            }
            Some(old) => {
                let middle = rect.center().x;
                ui.painter().line_segment([pos2(middle, rect.top()), pos2(middle, rect.bottom())], egui::Stroke::new(2.0, INK));
                let names = if kin.is_some() { [old, p].map(|p| if p.name.is_empty() { "Без имени" } else { p.name.as_str() }) } else { ["Было", "Стало"] };
                caption(ui, pos2(rect.left() + 12.0, rect.top() + 64.0), Align2::LEFT_TOP, names[0]);
                caption(ui, pos2(middle + 12.0, rect.top() + 64.0), Align2::LEFT_TOP, names[1]);
                caption(ui, pos2(rect.left() + 12.0, rect.bottom() - 64.0), Align2::LEFT_BOTTOM, &verdict(old, p));
            }
        }
    }

    /// Родинка встаёт туда, где коснулись кожи.
    fn place_mole(&mut self, ctx: &egui::Context, at: Option<[f32; 3]>) {
        let Some(at) = at else {
            let hint = if self.saved.person.age < ADULT { "Здесь одежда. Её можно сменить на комбинезон в «Основе»." } else { "Здесь одежда. Её можно сменить на бельё в «Основе»." };
            self.say(ctx, hint);
            return;
        };
        self.saved.person.moles.push(Mole { at, size: 2.4 });
        self.placing = false;
        self.tuned("moles", "Родовая родинка");
        self.history.close();
        self.say(ctx, format!("Родинка: {}", place::name(at)));
    }

    // --- Панель -------------------------------------------------------------------------

    fn panel(&mut self, ui: &mut Ui) {
        let tabs: Vec<(Tab, &str)> = [(Tab::Basics, "Основа"), (Tab::Family, "Семья")].into_iter().chain(Group::ALL.map(|g| (Tab::Trait(g), g.name()))).collect();
        if let Some(tab) = widgets::chips(ui, "tabs", &tabs, Some(self.tab)) {
            self.open(tab);
        }
        // В «Основе» всё и так на виду, режим там ничего не меняет.
        let modes = matches!(self.tab, Tab::Trait(_)) || !self.search.is_empty();
        if modes { ui.horizontal(|ui| {
            for (precise, label) in [(false, "Просто"), (true, "Точно")] {
                if widgets::chip(ui, label, self.saved.precise == precise).clicked() {
                    self.saved.precise = precise;
                    self.search.clear();
                }
            }
            if self.saved.precise {
                widgets::field(ui, Id::unique("search"), &mut self.search, "Найти ползунок", 1, f32::INFINITY);
            }
        }); }
        egui::ScrollArea::vertical().id_salt(("panel", self.tab)).auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 6.0);
            ui.spacing_mut().item_spacing.y = 14.0;
            let wanted = self.search.trim().to_lowercase();
            if self.saved.precise && !wanted.is_empty() {
                self.found(ui, &wanted);
            } else {
                match self.tab {
                    Tab::Basics => self.basics(ui),
                    Tab::Family => self.family_page(ui),
                    Tab::Trait(group) => self.trait_page(ui, group),
                }
            }
            ui.add_space(28.0);
        });
    }

    fn found(&mut self, ui: &mut Ui, wanted: &str) {
        let race = self.saved.person.race();
        let hits: Vec<Slider> = Slider::ALL.into_iter().filter(|s| race.has(*s)).filter(|s| {
            let i = s.info();
            [i.name, i.ends.0, i.ends.1, i.group.name()].iter().any(|t| t.to_lowercase().contains(wanted))
        }).collect();
        if hits.is_empty() {
            ui.label("Такого ползунка нет. Попробуйте «нос», «наклон» или «морщины».");
        }
        for s in hits {
            self.slider(ui, s, true);
        }
    }

    fn basics(&mut self, ui: &mut Ui) {
        if let Some(sex) = widgets::chips(ui, "sex", &[(Sex::Female, "Женщина"), (Sex::Male, "Мужчина")], Some(self.saved.person.sex)) {
            if self.saved.family.people.get(&self.saved.open).is_some_and(|r| r.partner.is_some()) || !self.saved.family.children(self.saved.open).is_empty() {
                self.say(ui.ctx(), "Пол не сменить: в семье уже есть пара или дети");
            } else {
                self.saved.person.sex = sex;
                self.changed("Пол");
            }
        }
        let age = self.saved.person.age;
        let suffix = units::years(age);
        let suffix = suffix.trim_start_matches(|c: char| c.is_ascii_digit());
        let row = Row { range: (1.0, MAX_AGE), default: None, ..plain_row("Возраст", ("младенец", "глубокий старик"), suffix) };
        if let Some(Change::Slide(v) | Change::Typed(v)) = widgets::row(ui, Id::unique("age"), age, row, &mut self.typing) {
            self.saved.person.age = v.round().clamp(1.0, MAX_AGE);
            self.changed("Возраст");
        }
        self.figure(ui);
        self.slider(ui, Slider::Height, false);

        heading(ui, "Происхождение");
        for (i, name) in PEOPLES.into_iter().enumerate() {
            let share = self.saved.person.ancestry[i] * 100.0;
            if let Some(Change::Slide(v) | Change::Typed(v)) = widgets::row(ui, Id::unique(("ancestry", i)), share, Row { default: None, ..plain_row(name, ("", ""), "%") }, &mut self.typing) {
                self.sweep(Sweep::Share(None, i, v / 100.0));
            }
        }
        note(ui, &format!("Тип старения: {}. Он зависит от телосложения, кожи, происхождения и генов.", Aging::kind(&self.saved.person).name()));

        heading(ui, "Одежда");
        // Детям вместо белья комбинезон из мешковины, это решает движок.
        let kinds = [(Outfit::Dressed, "Одет"), (Outfit::Linen, if self.saved.person.age < ADULT { "В комбинезоне" } else { "В белье" })];
        if let Some(outfit) = widgets::chips(ui, "outfit", &kinds, Some(self.view.outfit)) {
            self.view.outfit = outfit;
        }
        for (i, name) in ["Туника", "Штаны", "Сапоги"].into_iter().enumerate() {
            ui.label(name);
            let current = DYES.iter().position(|c| *c == self.saved.person.clothes[i]);
            if let Some(pick) = ui.push_id(i, |ui| widgets::swatches(ui, &DYES.map(|[r, g, b]| Color32::from_rgb(r, g, b)), current)).inner {
                self.saved.person.clothes[i] = DYES[pick];
                self.tuned("clothes", "Одежда");
            }
        }
        heading(ui, "Движение");
        let kinds = [(Activity::Stand, "Стоит"), (Activity::Walk, "Шагает на месте"), (Activity::Hop, "Подпрыгивает")];
        if let Some(activity) = widgets::chips(ui, "activity", &kinds, Some(self.view.activity())) {
            self.view.start(activity, ui.input(|i| i.time));
        }
        if ui.checkbox(&mut self.view.alive, "Персонаж дышит и моргает").changed() {
            self.saved.alive = self.view.alive;
        }
    }

    /// Вес и мускулы: они нужны и в «Основе», и рядом с тем, куда уходит жир.
    fn figure(&mut self, ui: &mut Ui) {
        let (weight, kg) = (self.saved.person.weight, self.view.weight_kg());
        match widgets::row(ui, Id::unique("weight"), weight, Row { shown: Some(kg), ..plain_row("Вес", ("худой", "полный"), " кг") }, &mut self.typing) {
            Some(Change::Slide(v)) => {
                self.saved.person.weight = v;
                self.tuned("weight", "Вес");
            }
            Some(Change::Typed(kg)) => {
                let got = shape::set_weight_kg(self.view.model(), &mut self.saved.person, kg);
                self.tuned("weight", "Вес");
                if (got - kg).abs() > 1.0 {
                    self.say(ui.ctx(), format!("При таком росте вес может быть до {got:.0} кг"));
                }
            }
            None => {}
        }
        self.muscle(ui);
    }

    fn muscle(&mut self, ui: &mut Ui) {
        let muscle = self.saved.person.muscle;
        if let Some(Change::Slide(v) | Change::Typed(v)) = widgets::row(ui, Id::unique("muscle"), muscle, plain_row("Мускулы", ("слабые", "сильные"), ""), &mut self.typing) {
            self.saved.person.muscle = v.clamp(0.0, 100.0);
            self.tuned("muscle", "Мускулы");
        }
    }

    /// Полнота: сам вес, куда уходит жир, обмен веществ и склонность к ожирению.
    fn fat_page(&mut self, ui: &mut Ui) {
        self.figure(ui);
        if self.saved.person.weight < 45.0 {
            note(ui, "У худых все типы похожи: прибавьте вес, и станет видно, куда он уходит.");
        }
        let waist = self.view.waist_cm();
        note(ui, &if waist > LONGEST_BELT {
            format!("Обхват пояса {waist:.0} см. Ремни длиннее {LONGEST_BELT:.0} см не делают, поэтому живот лежит в штанах, а туника висит свободно.")
        } else {
            format!("Обхват пояса {waist:.0} см.")
        });
        for part in Part::shown(Group::Fat) {
            heading(ui, part.name());
            let person = &self.saved.person;
            match part {
                Part::Breast if person.sex == Sex::Male => note(ui, "У мужчины почти не видно, но дочерям передаётся."),
                Part::Breast if person.age < ADULT => note(ui, "Видно с 18 лет."),
                Part::Metabolism => note(ui, &format!("Тип: {}. От него зависит, как легко набираются жир и мышцы.", metabolism::kind(person).to_lowercase())),
                Part::Obesity => note(ui, "Это болезнь, она передаётся отдельно от обмена веществ. В игре поднимает вес."),
                _ => {}
            }
            self.genes(ui, &[part]);
            part.sliders().for_each(|s| self.slider(ui, s, false));
            if part == Part::Metabolism && ui.button("Вес и мускулы по обмену веществ").clicked() {
                self.sweep(Sweep::Usual);
            }
        }
        self.reset_button(ui, Group::Fat);
    }

    /// Мышцы: общая сила и где её больше. Типы нагрузки устроены как гены, только детям не передаются.
    fn muscle_page(&mut self, ui: &mut Ui) {
        self.muscle(ui);
        note(ui, if self.saved.person.age < 15.0 {
            "Мышцы по местам видны с юности."
        } else {
            "Общий ползунок: насколько человек силён. Ползунки ниже: какие мышцы он качал. Детям это не передаётся."
        });
        self.genes(ui, &[Part::Training]);
        Part::Training.sliders().for_each(|s| self.slider(ui, s, false));
        self.reset_button(ui, Group::Muscles);
    }

    fn trait_page(&mut self, ui: &mut Ui, group: Group) {
        match group {
            Group::Fat => return self.fat_page(ui),
            Group::Muscles => return self.muscle_page(ui),
            _ => {}
        }
        if group == Group::Hair {
            self.hair(ui);
        }
        if group == Group::Brows {
            if self.saved.person.age >= growth::TRIMMED {
                heading(ui, "Уход");
                if let Some(trimmed) = widgets::chips(ui, "trimmed brows", &[(false, "Естественные"), (true, "Подправленные")], Some(self.saved.person.trimmed_brows)) {
                    self.saved.person.trimmed_brows = trimmed;
                    self.tuned("trimmed_brows", "Уход за бровями");
                }
                note(ui, "Форма бровей достаётся от предков и у мужчин и женщин одна. Подправленные чуть тоньше и ровнее, детям это не передаётся.");
            }
            note(ui, "На лоб брови не залезут: выше, чем у живых людей, они не поднимаются, а под низким лбом и сильными дугами им ещё теснее.");
        }
        self.palettes(ui, group);
        let parts: Vec<Part> = Part::shown(group).collect();
        if !parts.is_empty() {
            self.genes(ui, &parts);
        }
        let precise = self.saved.precise;
        // У кожи главное цвет, у остального форма.
        let order = if group == Group::Skin { [Role::Color, Role::Main, Role::Detail] } else { [Role::Main, Role::Color, Role::Detail] };
        for role in order {
            let list: Vec<Slider> = Slider::ALL.into_iter().filter(|s| s.info().group == group && s.info().role == role && (precise || s.info().simple) && self.saved.person.race().has(*s)).collect();
            if role == Role::Detail && precise && !list.is_empty() {
                heading(ui, "Тонкая настройка");
            }
            for s in list {
                self.slider(ui, s, false);
                // Рисунок веснушек и родинок показываем сразу под их числом, и в простом режиме тоже.
                match s {
                    Slider::Freckles if !precise => self.slider(ui, Slider::FreckleKind, false),
                    Slider::Moles if !precise => self.slider(ui, Slider::MoleKind, false),
                    _ => {}
                }
            }
        }
        if group == Group::Skin {
            self.moles(ui);
        }
        if let Some(part) = Part::WITH_BASE.into_iter().find(|p| p.group() == group).filter(|_| precise) {
            self.own_base(ui, part);
        }
        if !precise {
            let more = Slider::ALL.iter().filter(|s| s.info().group == group && !s.info().simple && self.saved.person.race().has(**s)).count();
            if more > 0 && ui.button(format!("Показать ещё {more} {}", plural(more, "ползунок", "ползунка", "ползунков"))).clicked() {
                self.saved.precise = true;
            }
        }
        self.reset_button(ui, group);
    }

    /// Причёска, борода и усы. Их много, поэтому они лежат на полках по народам, современные отдельно.
    fn hair(&mut self, ui: &mut Ui) {
        let (person, any) = (self.saved.person.clone(), self.any_hair);
        let male = person.sex == Sex::Male;
        let near = |id: &str, shelf: Option<Shelf>| shelf.filter(|s| *s != Shelf::Common && !id.is_empty()).unwrap_or(Shelf::of(&person));
        let own = barber::hairstyle(&person.hairstyle);
        let open = self.shelf(ui, "hair shelf", &[Shelf::Europe, Shelf::Asia, Shelf::Africa, Shelf::Modern], near(&person.hairstyle, own.map(|s| s.shelf)), &person.hairstyle);
        let list: Vec<(&str, &str)> = HAIRSTYLES.iter()
            .filter(|s| (s.shelf == open || s.shelf == Shelf::Common) && (any || s.id == person.hairstyle || if male { s.men > 0.0 } else { s.women > 0.0 }))
            .map(|s| (s.id, s.name)).collect();
        if let Some(id) = widgets::chips(ui, ("hairstyles", open.name()), &list, own.map(|s| s.id)) {
            self.saved.person.hairstyle = id.into();
            self.tuned("hairstyle", "Причёска");
        }
        if widgets::link(ui, if any { "Только подходящие" } else if male { "Показать и женские" } else { "Показать и мужские" }).clicked() {
            self.any_hair = !any;
        }
        if open == Shelf::Modern {
            note(ui, "Эти стрижки можно выбрать только руками: случайным людям они не достаются.");
        }
        let rules = self.saved.child_hair.clone();
        if growth::hairstyle(&person, &rules) != person.hairstyle {
            note(ui, &if person.age < growth::FUZZ {
                "У младенцев только пушок. Эта причёска появится, когда персонаж подрастёт.".into()
            } else if rules.shown(&person) != person.hairstyle {
                format!("Такую причёску детям не делают, она появится в {}. Это можно поменять ниже.", units::years(rules.until))
            } else {
                "У малышей волосы короткие. Эта причёска появится с четырёх лет.".into()
            });
        }
        if widgets::link(ui, "Какие причёски носят дети").clicked() {
            self.sheet = Some(Sheet::ChildHair(open));
        }
        let bearded = male && person.age >= growth::FIRST_STUBBLE;
        if bearded {
            heading(ui, "Борода");
            if person.age < growth::BEARD {
                note(ui, "До 18 лет видна только щетина.");
            }
            let of = barber::beard(&person.beard);
            let open = self.shelf(ui, "beard shelf", &[Shelf::Europe, Shelf::Asia, Shelf::Africa], near(&person.beard, of.map(|b| b.shelf)), &person.beard);
            if let Some(id) = widgets::chips(ui, ("beards", open.name()), &whiskers(&BEARDS, Some(open)), of.map(|b| b.id)) {
                self.saved.person.beard = id.into();
                self.tuned("beard", "Борода");
            }
            heading(ui, "Усы");
            // Борода уже с усами: выбрать другие нельзя, пока она не сменится.
            let taken = barber::beard_has_moustache(&person.beard);
            if taken {
                note(ui, "Эта борода уже с усами, поэтому отдельные выбрать нельзя.");
            }
            let now = MOUSTACHES.iter().map(|m| m.id).find(|id| *id == person.moustache).filter(|_| !taken);
            let picked = ui.add_enabled_ui(!taken, |ui| widgets::chips(ui, "moustaches", &whiskers(&MOUSTACHES, None), now)).inner;
            if let Some(id) = picked.filter(|_| !taken) {
                self.saved.person.moustache = id.into();
                self.tuned("moustache", "Усы");
            }
        }
        if bearded || self.view.shows_scalp(&person, &rules) {
            let row = Row { range: (0.0, MAX_UNSHAVEN), default: Some(0.0), ..plain_row("Дней после бритья", ("только побрит", "месяц"), "") };
            if let Some(Change::Slide(v) | Change::Typed(v)) = widgets::row(ui, Id::unique("unshaven"), person.unshaven, row, &mut self.typing) {
                self.saved.person.unshaven = v.round().clamp(0.0, MAX_UNSHAVEN);
                self.tuned("unshaven", "Дней после бритья");
            }
        }
        heading(ui, "Цвет и рост волос");
    }

    /// Ряд полок. Открыта та, где лежит нынешний выбор `now`, или та, которую открыли руками.
    fn shelf(&mut self, ui: &mut Ui, id: &'static str, shelves: &[Shelf], usual: Shelf, now: &str) -> Shelf {
        let memory = Id::unique(id);
        let open = ui.data(|d| d.get_temp::<(String, usize)>(memory)).filter(|m| m.0 == now).map_or(usual, |m| Shelf::ALL[m.1]);
        let list: Vec<(Shelf, &str)> = shelves.iter().map(|s| (*s, s.name())).collect();
        let Some(picked) = widgets::chips(ui, id, &list, Some(open)) else { return open };
        let at = Shelf::ALL.iter().position(|s| *s == picked).expect("полка из списка");
        ui.data_mut(|d| d.insert_temp(memory, (now.to_string(), at)));
        picked
    }

    fn reset_button(&mut self, ui: &mut Ui, group: Group) {
        let touched = Slider::ALL.into_iter().any(|s| s.info().group == group && (self.saved.person.get(s) - s.info().default).abs() > 0.5);
        if touched && ui.button("Сбросить всё в этом разделе").clicked() {
            self.sweep(Sweep::Reset(group));
        }
    }

    /// Готовые гены раздела и кнопка, которая сохраняет новый. Если в разделе несколько частей,
    /// у каждой свой ряд: детям они передаются отдельно.
    fn genes(&mut self, ui: &mut Ui, parts: &[Part]) {
        // Нагрузка это жизнь, а не ген, но готовые наборы и свои сохраняются так же.
        let load = parts == [Part::Training];
        ui.horizontal(|ui| {
            note(ui, if load { "Типы нагрузки" } else if parts.len() > 1 { "Гены" } else { "Гены этой черты" });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::link(ui, if load { "Сохранить свой тип" } else { "Сохранить как ген" }).clicked() {
                    self.sheet = Some(Sheet::NewGene(parts[0], String::new()));
                }
            });
        });
        for part in parts {
            let all: Vec<Gene> = genes::builtin().iter().filter(|g| g.part == *part).chain(self.saved.library.of(*part)).cloned().collect();
            if all.is_empty() {
                continue;
            }
            if parts.len() > 1 {
                note(ui, part.name());
            }
            let names: Vec<(usize, &str)> = all.iter().enumerate().map(|(i, g)| (i, g.name.as_str())).collect();
            let current = all.iter().position(|g| g.matches(&self.saved.person));
            if let Some(i) = widgets::chips(ui, ("genes", part), &names, current) {
                self.worn.insert(*part, all[i].name.clone());
                self.sweep(Sweep::Gene(all[i].clone()));
            }
            // Свой набор можно подправить: выбрал его, подвигал ползунки и записал под тем же именем.
            let own = self.worn.get(part).filter(|name| self.saved.library.of(*part).any(|g| g.name == **name)).cloned();
            if let Some(name) = own {
                ui.horizontal(|ui| {
                    if current.is_none_or(|i| all[i].name != name) && widgets::link(ui, &format!("Записать правки в «{name}»")).clicked() {
                        self.saved.library.add(Gene::capture(&self.saved.person, *part, &name));
                        self.say(ui.ctx(), format!("«{name}» изменён"));
                    }
                    if widgets::link(ui, &format!("Удалить «{name}»")).clicked() {
                        self.saved.library.remove(*part, &name);
                        self.worn.remove(part);
                        self.say(ui.ctx(), format!("«{name}» удалён"));
                    }
                });
            }
        }
    }

    /// Родовые родинки: до десяти, у каждой своё место на теле.
    fn moles(&mut self, ui: &mut Ui) {
        heading(ui, "Родовые родинки");
        note(ui, "У каждой точное место, как у татуировки. Потом они будут переходить к детям.");
        let mut remove = None;
        for (i, mole) in self.saved.person.moles.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(place::name(mole.at));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::small_icon(ui, Icon::Trash, "Убрать родинку") {
                        remove = Some(i);
                    }
                });
            });
        }
        if let Some(i) = remove {
            self.saved.person.moles.remove(i);
            self.tuned("moles", "Родинка убрана");
            self.history.close();
        }
        if self.saved.person.moles.len() >= MAX_MOLES {
            note(ui, "Больше десяти не бывает.");
        } else if self.placing {
            note(ui, "Коснитесь кожи там, где нужна родинка.");
            if ui.button("Отмена").clicked() {
                self.placing = false;
            }
        } else if ui.button("Поставить родинку").clicked() {
            self.placing = true;
        }
    }

    /// Основа народа у одной части: например, нос от другого народа. Соседние части подстроятся сами.
    fn own_base(&mut self, ui: &mut Ui, part: Part) {
        heading(ui, "Основа этой черты");
        if self.saved.person.bases.contains_key(&part) {
            if widgets::link(ui, "Вернуть как у всего лица").clicked() {
                self.sweep(Sweep::OwnBase(part));
            }
        } else {
            note(ui, "Сейчас как у всего лица, см. «Происхождение» в «Основе».");
        }
        for (i, name) in PEOPLES.into_iter().enumerate() {
            let share = self.saved.person.base(part)[i] * 100.0;
            let row = Row { label: name, ends: ("", ""), range: (0.0, 100.0), default: None, suffix: "%", shown: None, limited: false };
            if let Some(Change::Slide(v) | Change::Typed(v)) = widgets::row(ui, Id::unique(("base", i)), share, row, &mut self.typing) {
                self.sweep(Sweep::Share(Some(part), i, v / 100.0));
            }
        }
    }

    /// Образцы цвета: быстрее, чем ползунки пигментов.
    fn palettes(&mut self, ui: &mut Ui, group: Group) {
        type Colors = fn(&Person) -> eframe::egui::Rgba;
        let (sliders, samples, color): ([Slider; 2], &[(f32, f32)], Colors) = match group {
            Group::Skin => ([Slider::SkinTone, Slider::SkinWarmth], &[(8.0, 50.0), (20.0, 55.0), (34.0, 60.0), (48.0, 62.0), (60.0, 60.0), (70.0, 56.0), (80.0, 50.0), (94.0, 38.0)], |p| rgba(look::skin_color(p))),
            Group::Hair => ([Slider::HairDark, Slider::HairRed], &[(98.0, 5.0), (80.0, 12.0), (62.0, 28.0), (52.0, 62.0), (24.0, 92.0), (38.0, 20.0), (22.0, 14.0), (4.0, 4.0)], |p| rgba(look::hair_color(&Person { age: 20.0, ..p.clone() }))),
            Group::Eyes => ([Slider::EyeDark, Slider::EyeGreen], &[(98.0, 40.0), (76.0, 40.0), (54.0, 50.0), (24.0, 95.0), (12.0, 60.0), (6.0, 5.0), (30.0, 0.0)], |p| rgba(look::iris_color(p))),
            _ => return,
        };
        let shade = |s: &(f32, f32)| {
            let mut p = self.saved.person.clone();
            p.set(sliders[0], s.0);
            p.set(sliders[1], s.1);
            Color32::from(color(&p))
        };
        let current = samples.iter().position(|s| (self.saved.person.get(sliders[0]) - s.0).abs() < 1.0 && (self.saved.person.get(sliders[1]) - s.1).abs() < 1.0);
        let colors: Vec<Color32> = samples.iter().map(shade).collect();
        if let Some(i) = widgets::swatches(ui, &colors, current) {
            self.sweep(Sweep::Color(group, sliders, samples[i]));
        }
    }

    fn slider(&mut self, ui: &mut Ui, s: Slider, with_group: bool) {
        let info = s.info();
        if let Some(kinds) = kinds(s, &self.saved.person) {
            // У вида нет «больше» и «меньше», поэтому вместо ползунка кнопки. Вид отметин без самих отметин не нужен.
            let needs = match s { Slider::BodyHairKind => Some(Slider::BodyHair), Slider::FreckleKind => Some(Slider::Freckles), Slider::MoleKind => Some(Slider::Moles), Slider::VitiligoKind => Some(Slider::Vitiligo),
                Slider::AlbinismKind => Some(Slider::Albinism), Slider::SquintKind | Slider::SquintEye => Some(Slider::Squint), _ => None };
            if needs.is_some_and(|of| self.saved.person.get(of) < 0.5) {
                return;
            }
            note(ui, info.name);
            let list: Vec<(usize, &str)> = kinds.iter().copied().enumerate().collect();
            if let Some(k) = widgets::chips(ui, info.id, &list, Some(marks::kind(self.saved.person.get(s), kinds.len()))) {
                self.saved.person.set(s, marks::value(k, kinds.len()));
                self.tuned(info.id, info.name);
                self.history.close();
            }
            if s == Slider::AlbinismKind && albinism::amount(&self.saved.person) > 0.4 {
                note(ui, if albinism::Signs::of(&self.saved.person).tremor > 0.0 {
                    "Без краски радужка просвечивает: у белого вида глаза розово-красные, у золотистого серые с красным отливом. Глаза чуть дрожат и щурятся от света, родинки бледнее."
                } else {
                    "У рыжего вида глаза почти обычные: карие, не дрожат и света не боятся."
                });
            }
            return;
        }
        if s == Slider::BaldingKind && self.saved.person.get(Slider::Balding) < 0.5 {
            return;
        }
        let value = self.saved.person.get(s);
        let label = if with_group { format!("{}: {}", info.group.name(), info.name) } else { info.name.to_string() };
        let tall = (s == Slider::Height).then(|| units::height_cm(&self.saved.person));
        let row = Row { label: &label, ends: info.ends, range: (0.0, 100.0), default: Some(info.default), suffix: if tall.is_some() { " см" } else { "" }, shown: tall,
            limited: !self.view.full_effect(&self.saved.person, s) };
        match widgets::row(ui, Id::unique(info.id), value, row, &mut self.typing) {
            Some(Change::Typed(cm)) if tall.is_some() => {
                let got = units::set_height_cm(&mut self.saved.person, cm);
                self.tuned(info.id, info.name);
                if (got - cm).abs() > 1.0 {
                    self.say(ui.ctx(), format!("Предел для этого возраста: {got:.0} см"));
                }
            }
            Some(Change::Slide(v) | Change::Typed(v)) => {
                self.saved.person.set(s, v);
                self.tuned(info.id, info.name);
            }
            None => {}
        }
        if s == Slider::BodyHair && value >= 0.5 {
            let p = &self.saved.person;
            if p.age < 14.0 {
                note(ui, "Появятся с взрослением.");
            } else if self.view.outfit == Outfit::Dressed {
                note(ui, "Под одеждой не видно: наденьте бельё в «Основе».");
            } else if p.sex == Sex::Female {
                note(ui, "У женщин только лёгкие на руках и голенях, но сыновьям передаётся рисунок целиком.");
            }
        }
        if s == Slider::Stoop {
            note(ui, "Видно с пятидесяти лет. Горбятся не все: это наследственность, позже добавятся здоровье и образ жизни.");
        }
        if s == Slider::Balding && value >= 0.5 {
            let (p, start) = (&self.saved.person, balding::onset(&self.saved.person));
            let what = if p.sex == Sex::Male { "лысеть" } else { "терять густоту: у женщин волосы на темени только редеют" };
            note(ui, &if start >= MAX_AGE { "При такой склонности волосы останутся до ста лет.".into() } else { format!("Начнёт {what}, примерно с {:.0} лет.", start.max(16.0)) });
        }
    }
}

/// Сохранение, в котором открытый персонаж точно есть в семье. До экрана семьи его там не было.
fn housed(mut saved: Saved) -> Saved {
    if !saved.family.people.contains_key(&saved.open) {
        saved.open = saved.family.settle(saved.person.clone());
    }
    saved
}

/// История с начала: помним и то, что настроили руками до закрытия программы.
pub fn begun(saved: &Saved) -> History {
    let mut history = History::new(saved.person.clone());
    saved.by_hand.iter().for_each(|what| history.touch(what));
    history
}

/// Бороды или усы одной полки вместе с общими.
fn whiskers(all: &'static [Whiskers], shelf: Option<Shelf>) -> Vec<(&'static str, &'static str)> {
    all.iter().filter(|w| shelf.is_none_or(|s| w.shelf == s || w.shelf == Shelf::Common)).map(|w| (w.id, w.name)).collect()
}

/// Виды ресниц и отметин на коже: у этих ползунков вместо числа названия.
fn kinds(s: Slider, p: &Person) -> Option<&'static [&'static str]> {
    match s {
        Slider::Lashes => Some(if lashes::set(p) == 0 { &lashes::MEN } else { &lashes::WOMEN }),
        Slider::LashSet => Some(&lashes::SETS),
        Slider::FreckleKind => Some(&marks::FRECKLE_KINDS),
        Slider::MoleKind => Some(&marks::MOLE_KINDS),
        Slider::VitiligoKind => Some(&marks::VITILIGO_KINDS),
        Slider::AlbinismKind => Some(&albinism::KINDS),
        Slider::SquintKind => Some(&squint::KINDS),
        Slider::SquintEye => Some(&squint::EYES),
        Slider::BodyHairKind => Some(&pelt::KINDS),
        _ => None,
    }
}

/// Обычная строка ползунка от 0 до 100 с серединой в 50.
fn plain_row<'a>(label: &'a str, ends: (&'a str, &'a str), suffix: &'a str) -> Row<'a> {
    Row { label, ends, range: (0.0, 100.0), default: Some(50.0), suffix, shown: None, limited: false }
}

pub fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(text).font(theme::bold(17.0)));
}

pub fn note(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(theme::text(13.5)).color(MUTED));
}

fn rgba(c: impl Into<[f32; 3]>) -> egui::Rgba {
    let [r, g, b] = c.into();
    // Чуть светлее сырого цвета: на сцене его поднимает свет.
    egui::Rgba::from_rgb((r * 1.15).min(1.0), (g * 1.15).min(1.0), (b * 1.15).min(1.0))
}

pub fn plural<'a>(n: usize, one: &'a str, few: &'a str, many: &'a str) -> &'a str {
    match (n % 10, n % 100) {
        (_, 11..=14) => many,
        (1, _) => one,
        (2..=4, _) => few,
        _ => many,
    }
}

/// Что изменилось и двойник ли это по правилам проекта.
fn verdict(old: &Person, new: &Person) -> String {
    let n = old.differences(new).len();
    let traits = plural(n, "черта", "черты", "черт");
    if old == new {
        "Изменений пока нет".into()
    } else if old.is_double(new) {
        format!("Заметно отличается {n} {traits}: пока двойник")
    } else {
        format!("Заметно отличается {n} {traits}: другой человек")
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let keys = |i: &mut egui::InputState| {
            let undo = i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z);
            (undo, i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z) || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y))
        };
        if self.typing.is_none() && !ui.ctx().egui_wants_keyboard_input() {
            let (undo, redo) = ui.input_mut(keys);
            if redo && self.history.can_redo() {
                self.saved.person = self.history.redo().clone();
            } else if undo && self.history.can_undo() {
                self.saved.person = self.history.undo().clone();
            }
        }
        if let Some(saved) = crate::arrived() {
            self.receive(saved);
        }
        self.view.set_rules(&self.saved.child_hair);
        self.view.prepare(&self.saved.person);
        self.view.next_frame();

        let all = ui.max_rect();
        // На телефоне сцена сверху, на широком экране слева.
        let (scene, panel) = if all.width() < WIDE {
            all.split_top_bottom_at_y(all.top() + (all.height() * 0.50).max(250.0))
        } else {
            all.split_left_right_at_x(all.right() - (all.width() * 0.34).clamp(380.0, 470.0))
        };
        self.scene(ui, scene, frame);
        ui.painter().rect_filled(panel, 0.0, theme::PANEL);
        ui.scope_builder(egui::UiBuilder::new().max_rect(panel.shrink2(vec2(14.0, 12.0))), |ui| self.panel(ui));
        self.show_sheet(ui.ctx());

        // Палец отпустили: следующее движение того же ползунка будет новым шагом истории.
        if ui.input(|i| i.pointer.any_released()) {
            self.history.close();
        }
        if let Some((text, until)) = &self.toast {
            if ui.input(|i| i.time) < *until {
                caption(ui, pos2(scene.center().x, scene.bottom() - 56.0), Align2::CENTER_BOTTOM, text);
                ui.ctx().request_repaint_after_secs(0.2);
            } else {
                self.toast = None;
            }
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.sync();
        if self.stored.as_ref() == Some(&self.saved) {
            return;
        }
        eframe::set_value(storage, eframe::APP_KEY, &self.saved);
        crate::keep(&self.saved);
        self.stored = Some(self.saved.clone());
    }

    fn auto_save_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(3)
    }
}
