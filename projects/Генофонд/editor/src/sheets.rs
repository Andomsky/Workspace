//! Окна поверх редактора: история, персонажи, новый ген.

use crate::app::{App, heading, note, plural};
use crate::theme::{self, INK, MUTED, PANEL};
use crate::widgets::{Icon, icon};
use eframe::egui::{self, Align2, Id, Sense, Ui, vec2};
use genofond_core::{Gene, Group, code, units};

pub enum Sheet {
    History,
    Files,
    /// Раздел и имя, которое вводят.
    NewGene(Group, String),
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
                };
                let mut close = false;
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(title).font(theme::bold(20.0)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| close = small_icon(ui, Icon::Close, "Закрыть"));
                });
                close |= match &mut sheet {
                    Sheet::History => self.history_sheet(ui),
                    Sheet::Files => self.files_sheet(ui),
                    Sheet::NewGene(group, name) => self.gene_sheet(ui, *group, name),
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
                let field = egui::TextEdit::singleline(&mut self.saved.person.name).desired_width(ui.available_width() - 120.0).margin(vec2(12.0, 9.0));
                ui.add(field);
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
                        self.replace(p.clone(), &format!("Загружен: {name}"));
                        close = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if small_icon(ui, Icon::Trash, "Удалить персонажа") {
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
            ui.add(egui::TextEdit::multiline(&mut self.files.code).hint_text("Вставьте код сюда").desired_rows(2).desired_width(f32::INFINITY));
            if !self.files.code.trim().is_empty() && ui.button("Загрузить по коду").clicked() {
                match code::decode(&self.files.code) {
                    Ok(p) => {
                        self.replace(p, "Загружен по коду");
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
                    ui.label(format!("{}: {}", g.group.name(), g.name));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if small_icon(ui, Icon::Trash, "Удалить ген") {
                            remove = Some((g.group, g.name.clone()));
                        }
                    });
                });
            }
            if let Some((group, name)) = remove {
                self.saved.library.remove(group, &name);
            }
            if n > 0 && ui.button("Скопировать все гены").clicked() {
                ui.ctx().copy_text(self.saved.library.to_json());
                self.say(ui.ctx(), "Гены скопированы");
            }
            ui.add(egui::TextEdit::multiline(&mut self.files.genes).hint_text("Вставьте скопированные гены").desired_rows(2).desired_width(f32::INFINITY));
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

    fn gene_sheet(&mut self, ui: &mut Ui, group: Group, name: &mut String) -> bool {
        note(ui, &format!("Сохранит все ползунки раздела «{}» под одним именем. Ген можно дать любому персонажу, а позже разрешить народам.", group.name()));
        let field = ui.add(egui::TextEdit::singleline(name).hint_text("Например, римский нос").desired_width(f32::INFINITY).margin(vec2(12.0, 9.0)));
        if name.is_empty() && !field.has_focus() {
            field.request_focus();
        }
        let taken = self.saved.library.of(group).any(|g| g.name == name.trim());
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let ready = !name.trim().is_empty();
        let label = if taken { "Заменить ген с этим именем" } else { "Сохранить ген" };
        if ready && (ui.button(label).clicked() || enter) {
            self.saved.library.add(Gene::capture(&self.saved.person, group, name));
            self.say(ui.ctx(), "Ген сохранён");
            return true;
        }
        false
    }
}

fn small_icon(ui: &mut Ui, kind: Icon, hint: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::click());
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, theme::ROUND, theme::RAISED);
    }
    icon(ui, Align2::CENTER_CENTER.anchor_size(rect.center(), vec2(17.0, 17.0)), kind, INK);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    r.on_hover_text(hint).clicked()
}
