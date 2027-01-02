//! Вкладка «Семья»: дерево родни с портретами, пара, дети и то, в кого пошёл персонаж.

use crate::app::{App, begun, heading, note, plural};
use crate::sheets::Sheet;
use crate::theme::{self, ACCENT, INK, LINE, MUTED, ON_ACCENT, RAISED};
use crate::view::PORTRAIT;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use genofond_core::family::{Id as Who, Likeness as Like, Refusal};
use genofond_core::person::ADULT;
use genofond_core::village::{MEET, WHIM};
use genofond_core::{Part, Person, Sex, names, units};
use genofond_engine::Framing;

/// В каком возрасте показываем новорождённых: взрослое лицо удобнее сравнивать с родителями.
const GROWN: f32 = 25.0;
/// Сколько людей хранит редактор. Семья сохраняется вместе с персонажем, и место там не бесконечное.
const MOST: usize = 90;
/// С этих номеров идут портреты тех, кто ещё не в семье: кандидатов в пару.
const SUITORS: u32 = u32::MAX - 15;

/// В кого пошёл персонаж. Считаем один раз, пока он не изменится.
pub struct Likeness {
    who: Who,
    person: Person,
    parts: Vec<(Part, Like)>,
    rare: Vec<(&'static str, Vec<Who>)>,
    /// Древние гены: были у предка, а у родителей уже нет.
    ancient: Vec<(Part, Who)>,
}

/// Кого предлагаем в пару.
pub struct Suitors {
    /// Происхождение: такое же, как у персонажа, или один из трёх народов.
    folk: Option<usize>,
    people: Vec<Person>,
}

impl App {
    /// Записывает правки открытого персонажа в семью.
    pub fn sync(&mut self) {
        let id = self.saved.open;
        self.saved.by_hand = self.history.by_hand().iter().cloned().collect();
        self.saved.family.edit(id, self.saved.person.clone());
        if let Some(r) = self.saved.family.people.get_mut(&id) {
            r.by_hand = self.history.by_hand().clone();
        }
    }

    /// Открывает родственника: дальше на сцене он, и правки его.
    pub fn visit(&mut self, id: Who) {
        self.sync();
        let Some(r) = self.saved.family.people.get(&id) else { return };
        (self.saved.open, self.saved.person, self.saved.by_hand) = (id, r.person.clone(), r.by_hand.iter().cloned().collect());
        self.history = begun(&self.saved);
        (self.compare, self.beside, self.likeness) = (None, None, None);
        self.worn.clear();
        self.view.look_at(self.view.framing());
    }

    /// Есть ли у персонажа родители или дети. Тогда другой человек встаёт рядом, а не вместо него.
    pub fn has_kin(&self) -> bool {
        let (family, id) = (&self.saved.family, self.saved.open);
        family.parents(id).is_some() || !family.children(id).is_empty()
    }

    fn partner(&self) -> Option<Who> {
        self.saved.family.people.get(&self.saved.open)?.partner
    }

    /// Персонажа заменяют другим человеком. Если тот одного пола с его парой, пара расходится.
    pub fn part_from_same_sex(&mut self, new: &Person) {
        if self.partner().is_some_and(|p| self.saved.family.people[&p].person.sex == new.sex) {
            self.saved.family.divorce(self.saved.open);
        }
    }

    /// Случайный человек с именем. Если у персонажа уже есть пара, он того же пола.
    pub fn stranger(&mut self) -> Person {
        let (paired, sex) = (!self.has_kin() && self.partner().is_some(), self.saved.person.sex);
        loop {
            let p = self.random.person();
            if !paired || p.sex == sex {
                return self.named(p);
            }
        }
    }

    fn named(&mut self, mut p: Person) -> Person {
        let taken: Vec<&str> = self.saved.family.people.values().map(|r| r.person.name.as_str()).collect();
        p.name = names::pick(p.ancestry, p.sex, &taken, &mut self.random).into();
        p
    }

    pub fn family_page(&mut self, ui: &mut Ui) {
        self.sync();
        let me = self.saved.open;
        let (parents, partner, kids, siblings) = (self.saved.family.parents(me), self.partner(), self.saved.family.children(me), self.saved.family.siblings(me));
        let mut open = None;
        ui.add_space(2.0);
        self.tree(ui, me, parents, partner, &mut open);
        self.row_of(ui, "kids", &kids, partner.is_some(), &mut open);
        if partner.is_some() {
            ui.horizontal(|ui| {
                if accent_button(ui, "Родить ребёнка") {
                    self.birth(ui, 1);
                }
                if ui.button("Сразу шестерых").clicked() {
                    self.birth(ui, 6);
                }
            });
            if widgets::link(ui, "Найти другую пару").clicked() {
                self.look_for_partner(ui);
            }
        } else if accent_button(ui, "Найти пару") {
            self.look_for_partner(ui);
        }
        if parents.is_some() {
            self.whom_like(ui, me);
        }
        if !siblings.is_empty() {
            heading(ui, "Братья и сёстры");
            self.row_of(ui, "siblings", &siblings, false, &mut open);
        }
        if !self.saved.family.alone(me) {
            ui.label("Показать всю семью в возрасте");
            let now = self.saved.person.age;
            if let Some(age) = widgets::chips(ui, "family age", &[(6, "6 лет"), (14, "14"), (25, "25"), (50, "50"), (75, "75")], Some(now as i32).filter(|_| self.all_at(now))) {
                self.everyone_at(age as f32);
            }
        }
        ui.label("Имя");
        widgets::field(ui, Id::unique("family name"), &mut self.saved.person.name, "Имя персонажа", 1, f32::INFINITY);
        self.other_families(ui, me, &mut open);
        if !self.saved.family.alone(me) && kids.is_empty() && widgets::link(ui, "Убрать этого персонажа из семьи").clicked() {
            self.sheet = Some(Sheet::Remove(me));
        }
        self.developer(ui, me, partner);
        if let Some(id) = open {
            self.visit(id);
        }
    }

    /// Бабушки с дедушками, родители, сам персонаж и его пара.
    fn tree(&mut self, ui: &mut Ui, me: Who, parents: Option<[Who; 2]>, partner: Option<Who>, open: &mut Option<Who>) {
        let size = cell(ui);
        let middle = ui.available_rect_before_wrap().center().x;
        // Пары стоят плотно, между парами шире: видно, кто с кем.
        let (near, far) = (size.x / 2.0 + 3.0, size.x + 9.0);
        let line = Stroke::new(1.5, LINE);
        // От портрета до портрета: между матерью и отцом, а от середины пары вниз к ребёнку.
        let joined = |ui: &Ui, [a, b]: [Pos2; 2]| {
            let lower = vec2(0.0, size.y / 2.0);
            ui.painter().line_segment([a + lower + vec2(size.x / 2.0, 0.0), b + lower - vec2(size.x / 2.0, 0.0)], line);
            a + (b - a) / 2.0 + lower
        };
        let mut from = None;
        if let Some(both) = parents {
            let elders = both.map(|p| self.saved.family.parents(p));
            let centers = [middle - far, middle + far];
            let mut above = [None; 2];
            if elders.iter().any(Option::is_some) {
                let top = row(ui, size);
                for (k, pair) in elders.into_iter().enumerate() {
                    let Some(pair) = pair else { continue };
                    let at = [pos2(centers[k] - near, top), pos2(centers[k] + near, top)];
                    above[k] = Some(joined(ui, at));
                    for (at, id) in at.into_iter().zip(pair) {
                        self.face(ui, at, size, id, None, open);
                    }
                }
            }
            let top = row(ui, size);
            let at = centers.map(|x| pos2(x, top));
            from = Some(joined(ui, at));
            for k in 0..2 {
                if let Some(from) = above[k] {
                    drop_line(ui, from, at[k], line);
                }
                self.face(ui, at[k], size, both[k], None, open);
            }
        }
        let top = row(ui, size);
        let side = size.x / 2.0 + 14.0;
        let at = [pos2(middle - side, top), pos2(middle + side, top)];
        if let Some(from) = from {
            drop_line(ui, from, at[0], line);
        }
        joined(ui, at);
        let age = units::years(self.saved.person.age);
        self.face(ui, at[0], size, me, Some(&age), open);
        match partner {
            Some(id) => self.face(ui, at[1], size, id, None, open),
            None => {
                if empty_place(ui, at[1], size, "пара") {
                    self.look_for_partner(ui);
                }
            }
        }
    }

    /// Ряд портретов. Если не помещаются, он прокручивается вбок. `more`: в начале место для нового ребёнка.
    fn row_of(&mut self, ui: &mut Ui, name: &str, people: &[Who], more: bool, open: &mut Option<Who>) {
        if people.is_empty() && !more {
            return;
        }
        let size = cell(ui);
        let (step, count) = (size.x + 8.0, people.len() + more as usize);
        let wide = ui.available_width();
        egui::ScrollArea::horizontal().id_salt(name).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            let need = step * count as f32 - 8.0;
            let (rect, _) = ui.allocate_exact_size(vec2(need.max(wide), size.y + LABEL), Sense::hover());
            let left = rect.left() + ((wide - need) / 2.0).max(0.0) + size.x / 2.0;
            let place = |k: usize| pos2(left + step * k as f32, rect.top());
            if more && empty_place(ui, place(0), size, "ребёнок") {
                self.birth(ui, 1);
            }
            for (k, id) in people.iter().enumerate() {
                let at = place(k + more as usize);
                self.face(ui, at, size, *id, None, open);
                if self.newborn == Some(*id) {
                    self.newborn = None;
                    ui.scroll_to_rect(Rect::from_center_size(at + vec2(0.0, size.y / 2.0), size * 1.6), None);
                }
            }
        });
    }

    /// Портрет с именем и родством. `at`: середина верхнего края.
    fn face(&mut self, ui: &mut Ui, at: Pos2, size: egui::Vec2, id: Who, caption: Option<&str>, open: &mut Option<Who>) {
        let Some(relative) = self.saved.family.people.get(&id) else { return };
        let (person, me) = (relative.person.clone(), self.saved.open);
        let caption = caption.unwrap_or_else(|| if relative.twin.is_some() && self.saved.family.people[&me].twin == Some(id) { "близнец" } else { self.saved.family.relation(me, id).unwrap_or("") });
        let gpu = self.gpu.clone();
        let picture = self.view.portrait(ui, &gpu, id, &person);
        let name = if person.name.is_empty() { "Без имени" } else { &person.name };
        if portrait(ui, at, size, ("face", id), picture, name, caption, id == me) && id != me {
            *open = Some(id);
        }
    }

    /// Рождает детей у персонажа и его пары.
    fn birth(&mut self, ui: &Ui, times: usize) {
        let Some(partner) = self.partner() else { return };
        self.sync();
        self.random = genofond_core::random::Random::new(ui.input(|i| (i.time * 1000.0) as u64) ^ self.random.next());
        let mut born: Vec<Who> = vec![];
        for _ in 0..times {
            if self.saved.family.people.len() >= MOST {
                self.say(ui.ctx(), format!("Здесь помещается {MOST} человек. Уберите кого-нибудь, чтобы родить ещё"));
                break;
            }
            match self.saved.family.born(self.saved.open, partner, GROWN, &mut self.random) {
                Ok(kids) => born.extend(kids),
                Err(why) => return self.say(ui.ctx(), refused(why)),
            }
        }
        let person = |id: &Who| &self.saved.family.people[id].person;
        let text = match born.as_slice() {
            [] => return,
            [one] => format!("{} {}", if person(one).sex == Sex::Male { "Родился" } else { "Родилась" }, person(one).name),
            [a, b] if times == 1 => format!("{}: {} и {}", if self.saved.family.people[b].twin == Some(*a) { "Родились близнецы" } else { "Родилась двойня" }, person(a).name, person(b).name),
            many => format!("Родилось детей: {}", many.len()),
        };
        self.newborn = born.first().copied();
        self.say(ui.ctx(), text);
    }

    fn look_for_partner(&mut self, ui: &Ui) {
        if self.saved.person.age < ADULT {
            return self.say(ui.ctx(), "Паре нужно 18 лет. Прибавьте возраст");
        }
        let mut suitors = Suitors { folk: None, people: vec![] };
        self.invite(ui, &mut suitors);
        self.sheet = Some(Sheet::Partner(suitors));
    }

    /// Шесть людей другого пола и похожего возраста. Встречных вдвое больше, показываем тех, кто больше во вкусе персонажа.
    fn invite(&mut self, ui: &Ui, suitors: &mut Suitors) {
        self.random = genofond_core::random::Random::new(ui.input(|i| (i.time * 1000.0) as u64) ^ self.random.next());
        let ancestry = suitors.folk.map_or(self.saved.person.ancestry, |k| std::array::from_fn(|i| (i == k) as u8 as f32));
        suitors.people.clear();
        while suitors.people.len() < 2 * MEET {
            let p = self.random.settler(ancestry);
            if p.sex != self.saved.person.sex {
                let age = self.random.bell(self.saved.person.age, 3.0).clamp(ADULT, 90.0).round();
                let p = self.named(Person { age, ..p });
                if suitors.people.iter().all(|other| other.name != p.name) {
                    suitors.people.push(p);
                }
            }
        }
        let mut met: Vec<(f32, Person)> = suitors.people.drain(..).map(|p| (self.saved.family.dislike(self.saved.open, &p) + self.random.bell(0.0, WHIM), p)).collect();
        met.sort_by(|a, b| a.0.total_cmp(&b.0));
        suitors.people.extend(met.into_iter().take(MEET).map(|(_, p)| p));
    }

    pub fn partner_sheet(&mut self, ui: &mut Ui, suitors: &mut Suitors) -> bool {
        let folks = [(None, "Как у персонажа"), (Some(0), "Негроидное"), (Some(1), "Монголоидное"), (Some(2), "Европеоидное")];
        if let Some(folk) = widgets::chips(ui, "suitor folk", &folks, Some(suitors.folk)) {
            suitors.folk = folk;
            self.invite(ui, suitors);
        }
        let mut chosen = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            let size = PORTRAIT;
            let step = ui.available_width() / 3.0;
            for (r, line) in suitors.people.chunks(3).enumerate() {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y + LABEL), Sense::hover());
                for (k, person) in line.iter().enumerate() {
                    let key = SUITORS + (r * 3 + k) as u32;
                    let gpu = self.gpu.clone();
                    let picture = self.view.portrait(ui, &gpu, key, person);
                    if portrait(ui, pos2(rect.left() + step * (k as f32 + 0.5), rect.top()), size, ("suitor", key), picture, &person.name, &units::years(person.age), false) {
                        chosen = Some(Err(person.clone()));
                    }
                }
            }
            note(ui, "Людям чаще нравятся те, кто похож на них самих или на родителя другого пола. Такие стоят первыми.");
            if ui.button("Показать других").clicked() {
                self.invite(ui, suitors);
            }
            // Свои: сохранённые персонажи и люди из других семей и дальней родни.
            let (me, partner) = (self.saved.open, self.partner());
            let own: Vec<(Who, String)> = self.saved.family.people.iter().filter(|(id, r)| **id != me && Some(**id) != partner && r.partner.is_none() && self.saved.family.couple(me, **id).is_ok())
                .map(|(id, r)| (*id, r.person.name.clone())).collect();
            let kept: Vec<Person> = self.saved.people.iter().filter(|p| p.sex != self.saved.person.sex && p.age >= ADULT).cloned().collect();
            if !own.is_empty() || !kept.is_empty() {
                note(ui, "Или кто-то из ваших персонажей");
                ui.horizontal_wrapped(|ui| {
                    for (id, name) in own {
                        if widgets::chip(ui, if name.is_empty() { "Без имени" } else { &name }, false).clicked() {
                            chosen = Some(Ok(id));
                        }
                    }
                    for p in kept {
                        if widgets::chip(ui, if p.name.is_empty() { "Без имени" } else { &p.name }, false).clicked() {
                            chosen = Some(Err(p));
                        }
                    }
                });
            }
        });
        let Some(chosen) = chosen else { return false };
        self.sync();
        let id = chosen.unwrap_or_else(|person| self.saved.family.settle(person));
        self.saved.family.marry(self.saved.open, id);
        true
    }

    /// Все ли в семье сейчас в этом возрасте.
    fn all_at(&self, age: f32) -> bool {
        self.house().iter().all(|id| *id == self.saved.open || (self.saved.family.people[id].person.age - age).abs() < 0.5)
    }

    fn house(&self) -> Vec<Who> {
        self.saved.family.houses().into_iter().find(|h| h.contains(&self.saved.open)).unwrap_or_default()
    }

    fn everyone_at(&mut self, age: f32) {
        for id in self.house() {
            if let Some(r) = self.saved.family.people.get_mut(&id) {
                r.person.age = age;
            }
        }
        self.history.close();
        self.saved.person.age = age;
        self.changed("Возраст");
        self.history.close();
    }

    /// В кого у персонажа каждая черта. Нажали на строку: предок встаёт рядом.
    fn whom_like(&mut self, ui: &mut Ui, me: Who) {
        if self.likeness.as_ref().is_none_or(|l| l.who != me || l.person != self.saved.person) {
            let (parts, rare, ancient) = (self.saved.family.likeness(me), self.saved.family.rare(me), self.saved.family.ancient(me));
            self.likeness = Some(Likeness { who: me, person: self.saved.person.clone(), parts, rare, ancient });
        }
        let Some(found) = self.likeness.take() else { return };
        heading(ui, "В кого черты");
        let called = |id: Who, family: &genofond_core::Family| format!("{} {}", family.relation(me, id).unwrap_or("предок"), family.people.get(&id).map_or("", |r| r.person.name.as_str()));
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut beside = None;
        for (part, like) in &found.parts {
            let (text, color, who) = match like {
                Like::Copy(id) => (format!("{} {}", if self.saved.family.people[id].person.sex == Sex::Male { "вылитый" } else { "вылитая" }, called(*id, &self.saved.family)), ACCENT, Some(*id)),
                Like::Close(id) => (called(*id, &self.saved.family), INK, Some(*id)),
                Like::Both => ("как у обоих родителей".into(), MUTED, None),
                Like::Between => ("между матерью и отцом".into(), MUTED, None),
                Like::Own => ("своё".into(), MUTED, None),
            };
            if like_row(ui, part.name(), &text, color, who.is_some() && self.beside == who.map(|id| (id, *part))) {
                beside = who.map(|id| (id, *part));
            }
        }
        for (name, ancestors) in &found.rare {
            let text = match ancestors.first() {
                Some(id) => called(*id, &self.saved.family),
                None => "у предков было скрыто".into(),
            };
            like_row(ui, name, &text, INK, false);
        }
        ui.spacing_mut().item_spacing.y = 14.0;
        for (part, who) in &found.ancient {
            note(ui, &format!("Древний ген: {}. Это от предка по имени {}, у родителей его уже не было. Так бывает раз на тысячу рождений, и доходит он ослабленным.", part.name().to_lowercase(), self.saved.family.people.get(who).map_or("", |r| r.person.name.as_str())));
        }
        note(ui, "Нажмите на строку, и предок встанет рядом для сравнения.");
        self.likeness = Some(found);
        if let Some((_, part)) = beside {
            self.beside = if self.beside == beside { None } else { beside };
            self.compare = None;
            self.view.look_at(if matches!(part, Part::Body | Part::Height) { Framing::Body } else { Framing::Face });
        }
    }

    /// Остальные семьи и одиночки: кого заводили раньше.
    fn other_families(&mut self, ui: &mut Ui, me: Who, open: &mut Option<Who>) {
        let houses: Vec<Vec<Who>> = self.saved.family.houses().into_iter().filter(|h| !h.contains(&me)).collect();
        if houses.is_empty() {
            return;
        }
        heading(ui, "Другие семьи");
        for house in houses {
            let name = |id: &Who| { let n = &self.saved.family.people[id].person.name; if n.is_empty() { "Без имени" } else { n.as_str() } };
            let label = match house.as_slice() {
                [one] => name(one).to_string(),
                [a, b, ..] => format!("{} и {}, {} {}", name(a), name(b), house.len(), plural(house.len(), "человек", "человека", "человек")),
                [] => continue,
            };
            ui.horizontal(|ui| {
                if ui.button(label).clicked() {
                    *open = Some(house[0]);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::small_icon(ui, widgets::Icon::Trash, "Удалить семью") {
                        self.sheet = Some(Sheet::Remove(house[0]));
                    }
                });
            });
        }
    }

    /// Подтверждение: убрать человека или целую чужую семью.
    pub fn remove_sheet(&mut self, ui: &mut Ui, who: Who) -> bool {
        let house = self.saved.family.houses().into_iter().find(|h| h.contains(&who)).unwrap_or_default();
        let mine = house.contains(&self.saved.open);
        let name = self.saved.family.people.get(&who).map_or(String::new(), |r| r.person.name.clone());
        ui.label(if mine {
            format!("{name}: дети и внуки этой семьи останутся, а этого персонажа больше не будет.")
        } else {
            format!("Из редактора пропадёт вся семья: {} {}.", house.len(), plural(house.len(), "человек", "человека", "человек"))
        });
        note(ui, "Вернуть кнопкой «Отменить» не получится.");
        let mut close = false;
        ui.horizontal(|ui| {
            close = ui.button("Оставить").clicked();
            if ui.button("Убрать").clicked() {
                if mine {
                    // Открываем ближнюю родню, а потом убираем.
                    let next = self.partner().or(self.saved.family.parents(who).map(|p| p[0])).or(house.iter().copied().find(|i| *i != who));
                    if let Some(next) = next {
                        self.visit(next);
                        self.saved.family.remove(who);
                    }
                } else {
                    // Сначала младшие: того, у кого есть дети, убрать нельзя.
                    house.iter().rev().for_each(|id| { self.saved.family.remove(*id); });
                }
                let gpu = self.gpu.clone();
                let family = &self.saved.family;
                self.view.keep_portraits(&gpu, |key| key >= SUITORS || family.people.contains_key(&key));
                self.likeness = None;
                close = true;
            }
        });
        close
    }
}

/// Место под портретом для имени и родства.
const LABEL: f32 = 34.0;

/// Размер портрета: на узком телефоне в ряд должны поместиться четыре.
fn cell(ui: &Ui) -> egui::Vec2 {
    PORTRAIT * (((ui.available_width() - 24.0) / 4.0) / PORTRAIT.x).clamp(0.6, 1.0)
}

/// Место для ряда дерева. Возвращает его верхний край.
fn row(ui: &mut Ui, size: egui::Vec2) -> f32 {
    ui.allocate_exact_size(vec2(ui.available_width(), size.y + LABEL), Sense::hover()).0.top()
}

/// Линия от середины пары вниз к ребёнку: мимо имён, над портретом поворачивает к нему.
fn drop_line(ui: &Ui, from: Pos2, to: Pos2, stroke: Stroke) {
    let turn = to.y - 7.0;
    ui.painter().line_segment([from, pos2(from.x, turn)], stroke);
    ui.painter().line_segment([pos2(from.x, turn), pos2(to.x, turn)], stroke);
    ui.painter().line_segment([pos2(to.x, turn), to], stroke);
}

/// Портрет с подписью. Возвращает, нажали ли на него.
fn portrait(ui: &mut Ui, at: Pos2, size: egui::Vec2, key: (&str, u32), picture: Option<egui::TextureId>, name: &str, caption: &str, chosen: bool) -> bool {
    let rect = Rect::from_min_size(at - vec2(size.x / 2.0, 0.0), size);
    let whole = rect.union(Rect::from_min_size(rect.left_bottom(), vec2(size.x, LABEL)));
    let r = ui.interact(whole, Id::unique(key), Sense::click());
    ui.painter().rect_filled(rect, CornerRadius::same(10), RAISED);
    if let Some(id) = picture {
        egui::Image::new(egui::load::SizedTexture::new(id, size)).corner_radius(10).paint_at(ui, rect);
    }
    let edge = if chosen { Some(Stroke::new(2.5, ACCENT)) } else if r.hovered() || r.has_focus() { Some(Stroke::new(1.5, INK)) } else { None };
    if let Some(edge) = edge {
        ui.painter().rect_stroke(rect, CornerRadius::same(10), edge, StrokeKind::Inside);
    }
    line_of_text(ui, rect.center_bottom() + vec2(0.0, 2.0), size.x + 6.0, name, 13.0, if chosen { ACCENT } else { INK });
    line_of_text(ui, rect.center_bottom() + vec2(0.0, 18.0), size.x + 6.0, caption, 11.5, MUTED);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{caption} {name}")));
    r.clicked()
}

/// Строка по центру, которая не шире `width`: длинное имя обрезается многоточием.
fn line_of_text(ui: &Ui, top: Pos2, width: f32, text: &str, size: f32, color: Color32) {
    let mut job = egui::text::LayoutJob::simple(text.into(), theme::text(size), color, width);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(top - vec2(galley.size().x / 2.0, 0.0), galley, color);
}

/// Пустое место в дереве, на которое можно нажать: пара или ребёнок.
fn empty_place(ui: &mut Ui, at: Pos2, size: egui::Vec2, caption: &str) -> bool {
    let rect = Rect::from_min_size(at - vec2(size.x / 2.0, 0.0), size);
    let r = ui.interact(rect, Id::unique(("empty", caption)), Sense::click());
    ui.painter().rect_filled(rect, CornerRadius::same(10), if r.hovered() { LINE } else { RAISED });
    let (c, arm) = (rect.center(), 11.0);
    for d in [vec2(arm, 0.0), vec2(0.0, arm)] {
        ui.painter().line_segment([c - d, c + d], Stroke::new(3.0, ACCENT));
    }
    line_of_text(ui, rect.center_bottom() + vec2(0.0, 2.0), size.x + 6.0, caption, 13.0, MUTED);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, caption));
    r.clicked()
}

/// Главная кнопка раздела.
fn accent_button(ui: &mut Ui, label: &str) -> bool {
    ui.add(egui::Button::new(egui::RichText::new(label).font(theme::bold(15.5)).color(ON_ACCENT)).fill(ACCENT)).clicked()
}

/// Строка «черта — в кого». Возвращает, нажали ли на неё.
fn like_row(ui: &mut Ui, part: &str, text: &str, color: Color32, on: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    if on || r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, theme::ROUND, if on { LINE } else { RAISED });
    }
    ui.painter().text(rect.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, part, theme::text(15.0), INK);
    ui.painter().text(rect.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, text, if color == ACCENT { theme::bold(14.5) } else { theme::text(14.5) }, color);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{part}: {text}")));
    r.clicked()
}

fn refused(why: Refusal) -> &'static str {
    match why {
        Refusal::Pair => "Для ребёнка нужны женщина и мужчина",
        Refusal::Young => "Обоим должно быть не меньше 18 лет",
        Refusal::Kin => "Слишком близкая родня: ближе двоюродных семью не заводят",
    }
}
