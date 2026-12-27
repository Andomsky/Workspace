//! Редактор: раскладка экрана, вкладки и ползунки.

use crate::sheets::{Files, Sheet};
use crate::theme::{self, INK, MUTED};
use crate::view::{View, caption};
use crate::widgets::{self, Change, Icon, Row, Typing};
use eframe::egui::{self, Align2, Color32, Id, Rect, Ui, pos2, vec2};
use genofond_core::person::{ADULT, BEARDS, DYES, HAIRSTYLES, MAX_AGE, MAX_MOLES, Mole, SHELVES, shelf};
use genofond_core::random::Random;
use genofond_core::{Aging, Gene, Group, History, Library, Part, Person, Role, Sex, Slider, genes, growth, lashes, marks, metabolism, place, units};
use genofond_engine::{Framing, LONGEST_BELT, Outfit, look, shape};
use serde::{Deserialize, Serialize};

/// С такой ширины окна панель стоит справа, у́же она снизу.
pub const WIDE: f32 = 760.0;

const PEOPLES: [&str; 3] = ["Негроидное", "Монголоидное", "Европеоидное"];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tab {
    Basics,
    Trait(Group),
}

/// То, что переживает закрытие программы.
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub person: Person,
    pub library: Library,
    pub people: Vec<Person>,
    pub precise: bool,
    pub alive: bool,
}

impl Default for Saved {
    fn default() -> Self {
        Saved { person: first_person(), library: Library::default(), people: vec![], precise: false, alive: true }
    }
}

fn first_person() -> Person {
    let mut p = Person { name: "Новый персонаж".into(), hairstyle: "bob".into(), age: 27.0, ..Default::default() };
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
    /// Ждём касания кожи, чтобы поставить родинку.
    placing: bool,
    search: String,
    typing: Typing,
    toast: Option<(String, f64)>,
    random: Random,
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> App {
        theme::apply(&cc.egui_ctx);
        let saved: Saved = cc.storage.and_then(|s| eframe::get_value(s, eframe::APP_KEY)).unwrap_or_default();
        crate::keep(&saved);
        let state = cc.wgpu_render_state.as_ref().expect("нужна видеокарта с поддержкой wgpu");
        let mut view = View::new(state);
        view.alive = saved.alive;
        view.prepare(&saved.person);
        App {
            history: History::new(saved.person.clone()),
            saved, view, tab: Tab::Basics, sheet: None, files: Files::default(), compare: None, placing: false,
            search: String::new(), typing: None, toast: None, random: Random::new(1),
        }
    }

    /// Запоминает изменение в истории.
    pub fn changed(&mut self, label: &str) {
        self.history.record(label, &self.saved.person);
    }

    pub fn say(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        self.toast = Some((text.into(), ctx.input(|i| i.time) + 2.8));
    }

    /// Ставит другого персонажа целиком: из файла, кода или случайного.
    pub fn replace(&mut self, person: Person, label: &str) {
        self.saved.person = person;
        self.history.close();
        self.changed(label);
        self.history.close();
        self.view.look_at(self.view.framing());
    }

    /// Принимает сохранение, которое пришло уже после запуска.
    fn receive(&mut self, saved: Saved) {
        if self.history.can_undo() {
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
        self.history = History::new(saved.person.clone());
        self.compare = None;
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
                Tab::Trait(Group::Body | Group::Fat) => Framing::Body,
                Tab::Trait(Group::Hair) => Framing::Bust,
                Tab::Basics => Framing::Bust,
                _ => Framing::Face,
            });
        }
    }

    // --- Сцена --------------------------------------------------------------------------

    fn scene(&mut self, ui: &mut Ui, rect: Rect, frame: &eframe::Frame) {
        let state = frame.wgpu_render_state().expect("рисуем через wgpu").clone();
        let before = self.compare.map(|step| self.history.person(step).clone());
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
        if widgets::round_button(ui, pos2(right - 50.0, top), Icon::Compare, "Сравнить: было и стало", self.compare.is_some(), true) {
            self.compare = if self.compare.is_some() { None } else { Some(0) };
            self.view.look_at(self.view.framing());
        }
        if widgets::round_button(ui, pos2(right - 100.0, top), Icon::Dice, "Случайный персонаж", false, true) {
            let seed = ui.input(|i| (i.time * 1000.0) as u64 ^ self.random.next());
            self.random = Random::new(seed);
            let person = self.random.person();
            self.replace(person, "Случайный персонаж");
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
                let text = format!("{sex}, {} · {:.0} см · {:.0} кг", units::years(p.age), units::height_cm(p), self.view.weight_kg());
                caption(ui, pos2(rect.left() + 12.0, rect.bottom() - 14.0), Align2::LEFT_BOTTOM, &text);
            }
            Some(old) => {
                let middle = rect.center().x;
                ui.painter().line_segment([pos2(middle, rect.top()), pos2(middle, rect.bottom())], egui::Stroke::new(2.0, INK));
                caption(ui, pos2(rect.left() + 12.0, rect.top() + 64.0), Align2::LEFT_TOP, "Было");
                caption(ui, pos2(middle + 12.0, rect.top() + 64.0), Align2::LEFT_TOP, "Стало");
                caption(ui, pos2(rect.left() + 12.0, rect.bottom() - 64.0), Align2::LEFT_BOTTOM, &verdict(old, p));
            }
        }
    }

    /// Родинка встаёт туда, где коснулись кожи.
    fn place_mole(&mut self, ctx: &egui::Context, at: Option<[f32; 3]>) {
        let Some(at) = at else {
            let hint = if self.saved.person.age < ADULT { "Здесь одежда. Коснитесь лица, шеи или кисти." } else { "Здесь одежда. Её можно сменить на бельё в «Основе»." };
            self.say(ctx, hint);
            return;
        };
        self.saved.person.moles.push(Mole { at, size: 2.4 });
        self.placing = false;
        self.changed("Родовая родинка");
        self.history.close();
        self.say(ctx, format!("Родинка: {}", place::name(at)));
    }

    // --- Панель -------------------------------------------------------------------------

    fn panel(&mut self, ui: &mut Ui) {
        let tabs: Vec<(Tab, &str)> = std::iter::once((Tab::Basics, "Основа")).chain(Group::ALL.map(|g| (Tab::Trait(g), g.name()))).collect();
        if let Some(tab) = widgets::chips(ui, "tabs", &tabs, Some(self.tab)) {
            self.open(tab);
        }
        // В «Основе» всё и так на виду, режим там ничего не меняет.
        let modes = self.tab != Tab::Basics || !self.search.is_empty();
        if modes { ui.horizontal(|ui| {
            for (precise, label) in [(false, "Просто"), (true, "Точно")] {
                if widgets::chip(ui, label, self.saved.precise == precise).clicked() {
                    self.saved.precise = precise;
                    self.search.clear();
                }
            }
            if self.saved.precise {
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Найти ползунок").desired_width(f32::INFINITY).margin(vec2(12.0, 9.0)));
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
            self.saved.person.sex = sex;
            if sex == Sex::Female {
                self.saved.person.beard = "none".into();
            }
            self.changed("Пол");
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
                self.saved.person.set_ancestry(i, v / 100.0);
                self.changed("Происхождение");
            }
        }
        note(ui, &format!("Тип старения: {}. Он зависит от телосложения, кожи, происхождения и генов.", Aging::kind(&self.saved.person).name()));

        heading(ui, "Одежда");
        if self.saved.person.age >= ADULT {
            let kinds = [(Outfit::Dressed, "Одет"), (Outfit::Linen, "В белье")];
            if let Some(outfit) = widgets::chips(ui, "outfit", &kinds, Some(self.view.outfit)) {
                self.view.outfit = outfit;
            }
        }
        for (i, name) in ["Туника", "Штаны", "Сапоги"].into_iter().enumerate() {
            ui.label(name);
            let current = DYES.iter().position(|c| *c == self.saved.person.clothes[i]);
            if let Some(pick) = ui.push_id(i, |ui| widgets::swatches(ui, &DYES.map(|[r, g, b]| Color32::from_rgb(r, g, b)), current)).inner {
                self.saved.person.clothes[i] = DYES[pick];
                self.changed("Одежда");
            }
        }
        if ui.checkbox(&mut self.view.alive, "Персонаж дышит и моргает").changed() {
            self.saved.alive = self.view.alive;
        }
    }

    /// Вес и мускулы: они нужны и в «Основе», и рядом с тем, куда уходит жир.
    fn figure(&mut self, ui: &mut Ui) {
        let (weight, muscle, kg) = (self.saved.person.weight, self.saved.person.muscle, self.view.weight_kg());
        match widgets::row(ui, Id::unique("weight"), weight, Row { shown: Some(kg), ..plain_row("Вес", ("худой", "полный"), " кг") }, &mut self.typing) {
            Some(Change::Slide(v)) => {
                self.saved.person.weight = v;
                self.changed("Вес");
            }
            Some(Change::Typed(kg)) => {
                let got = shape::set_weight_kg(self.view.model(), &mut self.saved.person, kg);
                self.changed("Вес");
                if (got - kg).abs() > 1.0 {
                    self.say(ui.ctx(), format!("При таком росте вес может быть до {got:.0} кг"));
                }
            }
            None => {}
        }
        if let Some(Change::Slide(v) | Change::Typed(v)) = widgets::row(ui, Id::unique("muscle"), muscle, plain_row("Мускулы", ("слабые", "сильные"), ""), &mut self.typing) {
            self.saved.person.muscle = v.clamp(0.0, 100.0);
            self.changed("Мускулы");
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
        for part in Part::ALL.into_iter().filter(|p| p.group() == Group::Fat) {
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
                let p = &mut self.saved.person;
                (p.weight, p.muscle) = metabolism::usual(p);
                self.changed("Вес по обмену веществ");
                self.history.close();
            }
        }
        self.reset_button(ui, Group::Fat);
    }

    fn trait_page(&mut self, ui: &mut Ui, group: Group) {
        if group == Group::Fat {
            return self.fat_page(ui);
        }
        if group == Group::Hair {
            // Причёсок много, поэтому они лежат на полках. Открыта полка нынешней причёски или та, что выбрали.
            let now = HAIRSTYLES.iter().position(|s| s.0 == self.saved.person.hairstyle).unwrap_or(0);
            let memory = Id::new("hair shelf");
            let open = ui.data(|d| d.get_temp::<(usize, usize)>(memory)).filter(|m| m.0 == now).map_or(shelf(now), |m| m.1);
            let shelves: Vec<(usize, &str)> = SHELVES.iter().enumerate().map(|(i, s)| (i, s.0)).collect();
            if let Some(i) = widgets::chips(ui, "hair shelves", &shelves, Some(open)) {
                ui.data_mut(|d| d.insert_temp(memory, (now, i)));
            }
            let end = SHELVES.get(open + 1).map_or(HAIRSTYLES.len(), |s| s.1);
            let list: Vec<(usize, &str)> = (SHELVES[open].1..end).map(|i| (i, HAIRSTYLES[i].1)).collect();
            if let Some(i) = widgets::chips(ui, ("hairstyles", open), &list, Some(now)) {
                self.saved.person.hairstyle = HAIRSTYLES[i].0.into();
                self.changed("Причёска");
            }
            if growth::hairstyle(&self.saved.person) != self.saved.person.hairstyle {
                note(ui, if self.saved.person.age < growth::FUZZ { "У младенцев волос ещё нет. Эта причёска появится, когда персонаж подрастёт." } else { "У малышей волосы короткие. Эта причёска появится с четырёх лет." });
            }
            if self.saved.person.sex == Sex::Male && self.saved.person.age >= growth::FIRST_STUBBLE {
                note(ui, if self.saved.person.age < growth::BEARD { "Борода и усы. До 18 лет видна только щетина." } else { "Борода и усы" });
                let list: Vec<(usize, &str)> = BEARDS.iter().enumerate().map(|(i, s)| (i, s.1)).collect();
                let now = BEARDS.iter().position(|s| s.0 == self.saved.person.beard).unwrap_or(0);
                if let Some(i) = widgets::chips(ui, "beards", &list, Some(now)) {
                    self.saved.person.beard = BEARDS[i].0.into();
                    self.changed("Борода");
                }
            }
        }
        self.palettes(ui, group);
        let parts: Vec<Part> = Part::ALL.into_iter().filter(|p| p.group() == group).collect();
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

    fn reset_button(&mut self, ui: &mut Ui, group: Group) {
        let touched = Slider::ALL.into_iter().any(|s| s.info().group == group && (self.saved.person.get(s) - s.info().default).abs() > 0.5);
        if touched && ui.button("Сбросить всё в этом разделе").clicked() {
            self.saved.person.reset(|s| s.info().group == group);
            self.saved.person.bases.retain(|part, _| part.group() != group);
            self.changed(&format!("Сброс: {}", group.name()));
        }
    }

    /// Готовые гены раздела и кнопка, которая сохраняет новый. Если в разделе несколько частей,
    /// у каждой свой ряд: детям они передаются отдельно.
    fn genes(&mut self, ui: &mut Ui, parts: &[Part]) {
        ui.horizontal(|ui| {
            note(ui, if parts.len() > 1 { "Гены" } else { "Гены этой черты" });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::link(ui, "Сохранить как ген").clicked() {
                    self.sheet = Some(Sheet::NewGene(parts[0], String::new()));
                }
            });
        });
        for part in parts {
            let all: Vec<Gene> = genes::builtin().into_iter().filter(|g| g.part == *part).chain(self.saved.library.of(*part).cloned()).collect();
            if all.is_empty() {
                continue;
            }
            if parts.len() > 1 {
                note(ui, part.name());
            }
            let names: Vec<(usize, &str)> = all.iter().enumerate().map(|(i, g)| (i, g.name.as_str())).collect();
            let current = all.iter().position(|g| g.matches(&self.saved.person));
            if let Some(i) = widgets::chips(ui, ("genes", part), &names, current) {
                all[i].apply(&mut self.saved.person);
                self.history.close();
                self.changed(&format!("Ген: {}", all[i].name));
                self.history.close();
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
            self.changed("Родинка убрана");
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
                self.saved.person.bases.remove(&part);
                self.changed("Основа черты");
                self.history.close();
            }
        } else {
            note(ui, "Сейчас как у всего лица, см. «Происхождение» в «Основе».");
        }
        for (i, name) in PEOPLES.into_iter().enumerate() {
            let share = self.saved.person.base(part)[i] * 100.0;
            let row = Row { label: name, ends: ("", ""), range: (0.0, 100.0), default: None, suffix: "%", shown: None, limited: false };
            if let Some(Change::Slide(v) | Change::Typed(v)) = widgets::row(ui, Id::unique(("base", i)), share, row, &mut self.typing) {
                self.saved.person.set_base_share(part, i, v / 100.0);
                self.changed("Основа черты");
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
            self.saved.person.set(sliders[0], samples[i].0);
            self.saved.person.set(sliders[1], samples[i].1);
            self.changed(match group { Group::Skin => "Цвет кожи", Group::Hair => "Цвет волос", _ => "Цвет глаз" });
            self.history.close();
        }
    }

    fn slider(&mut self, ui: &mut Ui, s: Slider, with_group: bool) {
        let info = s.info();
        if let Some(kinds) = kinds(s, &self.saved.person) {
            // У вида нет «больше» и «меньше», поэтому вместо ползунка кнопки. Вид отметин без самих отметин не нужен.
            let needs = match s { Slider::FreckleKind => Some(Slider::Freckles), Slider::MoleKind => Some(Slider::Moles), Slider::VitiligoKind => Some(Slider::Vitiligo), _ => None };
            if needs.is_some_and(|of| self.saved.person.get(of) < 0.5) {
                return;
            }
            note(ui, info.name);
            let list: Vec<(usize, &str)> = kinds.iter().copied().enumerate().collect();
            if let Some(k) = widgets::chips(ui, info.id, &list, Some(marks::kind(self.saved.person.get(s), kinds.len()))) {
                self.saved.person.set(s, marks::value(k, kinds.len()));
                self.changed(info.name);
                self.history.close();
            }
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
                self.changed(info.name);
                if (got - cm).abs() > 1.0 {
                    self.say(ui.ctx(), format!("Предел для этого возраста: {got:.0} см"));
                }
            }
            Some(Change::Slide(v) | Change::Typed(v)) => {
                self.saved.person.set(s, v);
                self.changed(info.name);
            }
            None => {}
        }
    }
}

/// Виды ресниц и отметин на коже: у этих ползунков вместо числа названия.
fn kinds(s: Slider, p: &Person) -> Option<&'static [&'static str]> {
    match s {
        Slider::Lashes => Some(if lashes::set(p) == 0 { &lashes::MEN } else { &lashes::WOMEN }),
        Slider::LashSet => Some(&lashes::SETS),
        Slider::FreckleKind => Some(&marks::FRECKLE_KINDS),
        Slider::MoleKind => Some(&marks::MOLE_KINDS),
        Slider::VitiligoKind => Some(&marks::VITILIGO_KINDS),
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
        self.view.prepare(&self.saved.person);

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
        eframe::set_value(storage, eframe::APP_KEY, &self.saved);
        crate::keep(&self.saved);
    }

    fn auto_save_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(3)
    }
}
