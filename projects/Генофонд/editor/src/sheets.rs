//! Окна поверх редактора: история, персонажи, новый ген.

use crate::app::{App, Sweep, heading, note, plural};
use crate::kin::Suitors;
use crate::phone;
use crate::theme::{self, INK, MUTED, PANEL};
use crate::widgets::{self, Change, Icon, Row};
use eframe::egui::{self, Align2, Id, Ui, vec2};
use genofond_core::barber::{ChildHair, HAIRSTYLES, Shelf};
use genofond_core::{Gene, Part, code, units};

pub enum Sheet {
    History,
    Files,
    /// Какая часть внешности и имя, которое вводят.
    NewGene(Part, String),
    /// Предупреждение: действие заменит то, что настроили руками.
    Warning(Sweep, Vec<String>),
    /// Какие причёски носят дети. Открытая полка.
    ChildHair(Shelf),
    /// Выбор пары.
    Partner(Suitors),
    /// Убрать человека из семьи или целую чужую семью.
    Remove(u32),
}

/// Поля окна «Персонажи и код».
#[derive(Default)]
pub struct Files {
    code: String,
    genes: String,
    error: Option<String>,
}

impl App {
    pub fn show_sheet(&mut self, ctx: &egui::Context) {
        let Some(mut sheet) = self.sheet.take() else { return };
        let area = ctx.content_rect();
        let width = (area.width() - 24.0).min(460.0);
        let id = Id::unique("sheet");
        let mut place = egui::Modal::default_area(id);
        if area.width() < crate::app::WIDE {
            place = place.anchor(Align2::CENTER_TOP, vec2(0.0, 12.0));      // снизу будет клавиатура
        }
        let modal = egui::Modal::new(id).area(place)
            .frame(egui::Frame::new().fill(PANEL).corner_radius(16).inner_margin(18))
            .show(ctx, |ui| {
                ui.set_width(width - 36.0);
                ui.set_max_height(area.height() * 0.78);
                let title = match &sheet {
                    Sheet::History => "История",
                    Sheet::Files => "Персонажи и код",
                    Sheet::NewGene(..) => "Новый ген",
                    Sheet::Warning(..) => "Ваши правки пропадут",
                    Sheet::ChildHair(_) => "Причёски для детей",
                    Sheet::Partner(_) => "Пара",
                    Sheet::Remove(_) => "Убрать из семьи?",
                };
                let mut close = false;
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(title).font(theme::bold(20.0)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| close = widgets::small_icon(ui, Icon::Close, "Закрыть"));
                });
                close |= match &mut sheet {
                    Sheet::History => self.history_sheet(ui),
                    Sheet::Files => self.files_sheet(ui),
                    Sheet::NewGene(part, name) => self.gene_sheet(ui, part, name),
                    Sheet::Warning(sweep, lost) => self.warning_sheet(ui, sweep, lost),
                    Sheet::ChildHair(shelf) => self.child_hair_sheet(ui, shelf),
                    Sheet::Partner(suitors) => self.partner_sheet(ui, suitors),
                    Sheet::Remove(who) => self.remove_sheet(ui, *who),
                };
                close
            });
        if !modal.inner && !modal.should_close() {
            self.sheet = Some(sheet);
        }
    }

    fn history_sheet(&mut self, ui: &mut Ui) -> bool {
        note(ui, "Нажмите на шаг, чтобы вернуться к нему. «Сравнить» показывает его рядом с текущим.");
        let steps: Vec<(usize, String)> = self.history.labels().rev().map(|(i, l)| (i, l.to_string())).collect();
        let (mut go, mut compare) = (None, None);
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (i, label) in &steps {
                ui.horizontal(|ui| {
                    let now = *i == self.history.now();
                    let text = egui::RichText::new(label).font(if now { theme::bold(15.5) } else { theme::text(15.5) }).color(if *i > self.history.now() { MUTED } else { INK });
                    if ui.add(egui::Button::new(text).frame(now)).clicked() {
                        go = Some(*i);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !now && ui.button("Сравнить").clicked() {
                            compare = Some(*i);
                        }
                    });
                });
            }
        });
        if let Some(step) = go {
            self.go_to_step(step);
        }
        if compare.is_some() {
            self.compare = compare;
            self.view.look_at(self.view.framing());
        }
        go.is_some() || compare.is_some()
    }

    fn files_sheet(&mut self, ui: &mut Ui) -> bool {
        let mut close = false;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label("Имя");
            ui.horizontal(|ui| {
                let width = ui.available_width() - 120.0;
                widgets::field(ui, Id::unique("person name"), &mut self.saved.person.name, "Имя персонажа", 1, width);
                if ui.button("Сохранить").clicked() {
                    let person = self.saved.person.clone();
                    match self.saved.people.iter_mut().find(|p| p.name == person.name) {
                        Some(old) => *old = person,
                        None => self.saved.people.push(person),
                    }
                    self.say(ui.ctx(), "Персонаж сохранён");
                }
            });
            let mut remove = None;
            for (i, p) in self.saved.people.clone().into_iter().enumerate() {
                ui.horizontal(|ui| {
                    let name = if p.name.is_empty() { "Без имени" } else { &p.name };
                    if ui.button(format!("{name}, {}", units::years(p.age))).clicked() {
                        self.sweep(Sweep::Person(p.clone().into(), format!("Загружен: {name}")));
                        close = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::small_icon(ui, Icon::Trash, "Удалить персонажа") {
                            remove = Some(i);
                        }
                    });
                });
            }
            if let Some(i) = remove {
                self.saved.people.remove(i);
            }

            heading(ui, "Код персонажа");
            note(ui, "Короткая строка со всей внешностью. Её можно отправить другу или хранить в заметках.");
            if ui.button("Скопировать код").clicked() {
                ui.ctx().copy_text(code::encode(&self.saved.person));
                self.say(ui.ctx(), "Код скопирован");
            }
            widgets::field(ui, Id::unique("person code"), &mut self.files.code, "Вставьте код сюда", 2, f32::INFINITY);
            if !self.files.code.trim().is_empty() && ui.button("Загрузить по коду").clicked() {
                match code::decode(&self.files.code) {
                    Ok(p) => {
                        self.sweep(Sweep::Person(p.into(), "Загружен по коду".into()));
                        self.files = Files::default();
                        close = true;
                    }
                    Err(e) => self.files.error = Some(e),
                }
            }

            heading(ui, "Библиотека генов");
            let n = self.saved.library.genes.len();
            note(ui, &if n == 0 { "Своих генов пока нет. Настройте черту и нажмите «Сохранить как ген».".to_string() } else { format!("{n} {} создано вами", plural(n, "ген", "гена", "генов")) });
            let mut remove = None;
            for g in &self.saved.library.genes {
                ui.horizontal(|ui| {
                    ui.label(format!("{}: {}", g.part.name(), g.name));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::small_icon(ui, Icon::Trash, "Удалить ген") {
                            remove = Some((g.part, g.name.clone()));
                        }
                    });
                });
            }
            if let Some((part, name)) = remove {
                self.saved.library.remove(part, &name);
            }
            if n > 0 && ui.button("Скопировать все гены").clicked() {
                ui.ctx().copy_text(self.saved.library.to_json());
                self.say(ui.ctx(), "Гены скопированы");
            }
            widgets::field(ui, Id::unique("gene code"), &mut self.files.genes, "Вставьте скопированные гены", 2, f32::INFINITY);
            if !self.files.genes.trim().is_empty() && ui.button("Добавить гены").clicked() {
                match self.saved.library.import(&self.files.genes) {
                    Ok(n) => {
                        self.files = Files::default();
                        self.say(ui.ctx(), format!("Добавлено: {n}"));
                    }
                    Err(e) => self.files.error = Some(e),
                }
            }
            if let Some(e) = &self.files.error {
                ui.label(egui::RichText::new(e).color(theme::ACCENT));
            }
        });
        close
    }

    /// Правило мира: что детям можно. Действует на всех персонажей, а не только на открытого.
    fn child_hair_sheet(&mut self, ui: &mut Ui, shelf: &mut Shelf) -> bool {
        note(ui, "Отмеченные причёски дети носят, остальные появятся, когда вырастут. Правило общее для всех персонажей.");
        let rules = &mut self.saved.child_hair;
        let row = Row { label: "Взрослые причёски с", ends: ("", ""), range: (5.0, 18.0), default: Some(ChildHair::default().until), suffix: " лет", shown: None, limited: false };
        if let Some(Change::Slide(v) | Change::Typed(v)) = widgets::row(ui, Id::unique("child hair until"), rules.until, row, &mut self.typing) {
            rules.until = v.round().clamp(5.0, 18.0);
        }
        let shelves = [Shelf::Europe, Shelf::Asia, Shelf::Africa, Shelf::Modern].map(|s| (s, s.name()));
        if let Some(picked) = widgets::chips(ui, "child shelf", &shelves, Some(*shelf)) {
            *shelf = picked;
        }
        egui::ScrollArea::vertical().max_height(ui.available_height() - 60.0).show(ui, |ui| ui.horizontal_wrapped(|ui| {
            for s in HAIRSTYLES.iter().filter(|s| s.shelf == *shelf || s.shelf == Shelf::Common) {
                let allowed = rules.allows(s.id);
                if widgets::chip(ui, s.name, allowed).clicked() {
                    rules.set(s.id, !allowed);
                }
            }
        }));
        if *rules != ChildHair::default() && widgets::link(ui, "Вернуть как было").clicked() {
            *rules = ChildHair::default();
        }
        false
    }

    fn warning_sheet(&mut self, ui: &mut Ui, sweep: &Sweep, lost: &[String]) -> bool {
        let what = match sweep {
            Sweep::Gene(gene) => format!("Ген «{}» задаёт черту целиком.", gene.name),
            Sweep::Person(_, label) if label == "Случайный персонаж" => "Случайный персонаж заменит нынешнего.".into(),
            Sweep::Person(..) => "Другой персонаж заменит нынешнего.".into(),
            Sweep::Reset(group) => format!("Раздел «{}» вернётся к обычным значениям.", group.name()),
            Sweep::Usual => "Вес и мускулы станут такими, какие дают гены.".into(),
            Sweep::Share(..) => "Доли всегда дают 100%, и свободных больше нет: изменятся те, что вы ставили сами.".into(),
            Sweep::OwnBase(part) => format!("{}: основа станет такой, как у всего лица.", part.name()),
            Sweep::Color(..) => "Образец задаёт цвет целиком.".into(),
        };
        ui.label(what);
        let shown = lost.len().min(6);
        let more = lost.len() - shown;
        let rest = if more > 0 { format!(" и ещё {more}") } else { String::new() };
        note(ui, &format!("Вы настроили руками: {}{rest}.", lost[..shown].join(", ")));
        ui.checkbox(&mut self.no_warnings, "Больше не предупреждать, пока программа открыта");
        let mut close = false;
        ui.horizontal(|ui| {
            if ui.button("Оставить мои правки").clicked() {
                self.no_warnings = false;
                close = true;
            }
            if ui.button("Заменить").clicked() {
                self.sweep_now(sweep.clone());
                close = true;
            }
        });
        note(ui, "Замену можно вернуть кнопкой «Отменить».");
        close
    }

    fn gene_sheet(&mut self, ui: &mut Ui, part: &mut Part, name: &mut String) -> bool {
        // В одном разделе бывает несколько частей, и детям они передаются отдельно.
        let near: Vec<(Part, &str)> = Part::shown(part.group()).map(|p| (p, p.name())).collect();
        if near.len() > 1 && let Some(other) = widgets::chips(ui, "gene part", &near, Some(*part)) {
            *part = other;
        }
        let part = *part;
        let base = if part.has_base() { " Вместе с основой народа, поэтому на другом человеке черта будет такой же." } else { "" };
        note(ui, &format!("Сохранит «{}» под одним именем.{base}", part.name()));
        let field = widgets::field(ui, Id::unique("gene name"), name, if part == Part::Training { "Имя типа" } else { "Имя гена" }, 1, f32::INFINITY);
        if name.is_empty() && !field.has_focus() && !phone::here(ui) {
            field.request_focus();
        }
        let taken = self.saved.library.of(part).any(|g| g.name == name.trim());
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let ready = !name.trim().is_empty();
        let load = part == Part::Training;
        let label = match (taken, load) { (true, true) => "Заменить тип с этим именем", (true, false) => "Заменить ген с этим именем", (false, true) => "Сохранить тип", (false, false) => "Сохранить ген" };
        if ready && (ui.button(label).clicked() || enter) {
            self.saved.library.add(Gene::capture(&self.saved.person, part, name));
            self.worn.insert(part, name.trim().to_string());
            self.say(ui.ctx(), if load { "Тип нагрузки сохранён" } else { "Ген сохранён" });
            return true;
        }
        false
    }
}
