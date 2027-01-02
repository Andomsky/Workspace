//! Режим разработчика во вкладке «Семья»: каких детей ждать, чьи копии генов у человека, как спорили предки и что станет с народом
//! через поколения. Всё считает ядро, здесь только показ.

use crate::app::{App, note, plural};
use crate::theme::{self, ACCENT, INK, LINE, MUTED, RAISED};
use crate::widgets;
use eframe::egui::{self, Align2, Color32, CornerRadius, Sense, Shape, Stroke, Ui, pos2, vec2};
use genofond_core::family::Id as Who;
use genofond_core::genome::{Dispute, LOCI};
use genofond_core::random::Random;
use genofond_core::stats::{self, Row, Summary};
use genofond_core::{Family, Genome, Part, Person, Village, albinism, luck};
use std::collections::{BTreeMap, BTreeSet};

/// Цвета рядов и предков, всегда в этом порядке: соседние различимы и при цветовой слепоте.
const SERIES: [Color32; 8] = [
    Color32::from_rgb(0x33, 0x8C, 0xED), Color32::from_rgb(0xE7, 0x66, 0x24), Color32::from_rgb(0x00, 0xA8, 0x88), Color32::from_rgb(0xD2, 0x8E, 0x05),
    Color32::from_rgb(0xE2, 0x4D, 0x8B), Color32::from_rgb(0x0A, 0xAC, 0x23), Color32::from_rgb(0x98, 0x87, 0xEF), Color32::from_rgb(0xEB, 0x62, 0x63),
];
/// Место для названия черты в карте копий.
const LABEL: f32 = 150.0;
/// Сколько детей рождаем в уме и сколько поколений живёт деревня.
const CHILDREN: usize = 400;
const GENERATIONS: usize = 30;
/// Сколько предков показывать в списке.
const MOST_SHOWN: usize = 12;

#[derive(Clone, Copy, PartialEq, Default)]
enum Page {
    #[default]
    Chances,
    Copies,
    Disputes,
    Village,
}

/// Посчитанное для одного человека, чтобы не повторять каждый кадр.
struct Found {
    who: Who,
    person: Person,
    genes: Genome,
    disputes: Option<Vec<Dispute>>,
    /// Копии, которые пришли прямо от предка, через голову родителя: ген, сторона и чья копия.
    direct: Vec<(usize, usize, Who)>,
}

/// У какой доли будущих детей есть хоть один ген этой черты от этого предка.
type Sources = BTreeMap<Part, Vec<(Who, f32)>>;

#[derive(Default)]
pub struct Lab {
    page: Page,
    /// Какую строку сводки смотрим: волосы, глаза, нос и так далее.
    row: usize,
    chances: Option<([Person; 2], Summary, Sources)>,
    found: Option<Found>,
    part: Option<Part>,
    /// Происхождение и размер деревни и сама деревня.
    folk: Option<usize>,
    size: usize,
    village: Option<Village>,
}

impl App {
    pub fn developer(&mut self, ui: &mut Ui, me: Who, partner: Option<Who>) {
        ui.checkbox(&mut self.saved.developer, "Режим разработчика");
        if !self.saved.developer {
            return;
        }
        let pages = [(Page::Chances, "Шансы ребёнка"), (Page::Copies, "Копии генов"), (Page::Disputes, "Споры предков"), (Page::Village, "Поколения")];
        if let Some(page) = widgets::chips(ui, "lab page", &pages, Some(self.lab.page)) {
            self.lab.page = page;
        }
        match self.lab.page {
            Page::Chances => self.chances_page(ui, me, partner),
            Page::Copies => self.copies_page(ui, me),
            Page::Disputes => self.disputes_page(ui, me),
            Page::Village => self.village_page(ui),
        }
    }

    fn chances_page(&mut self, ui: &mut Ui, me: Who, partner: Option<Who>) {
        let Some(partner) = partner else { return note(ui, "Сначала найдите пару: шансы считаются для её будущих детей.") };
        let both = [me, partner].map(|i| self.saved.family.people[&i].person.clone());
        if self.lab.chances.as_ref().is_none_or(|c| c.0 != both) {
            let Ok(children) = self.saved.family.chances(me, partner, CHILDREN, &mut Random::new(7)) else { return note(ui, "У этой пары детей быть не может.") };
            let summary = stats::of(children.iter().map(|(p, _)| p));
            self.lab.chances = Some((both, summary, sources(children.iter().map(|(_, g)| g))));
        }
        let Some((_, summary, sources)) = &self.lab.chances else { return };
        note(ui, &format!("Каких детей ждать этой паре: {CHILDREN} рождений в уме."));
        choose_row(ui, summary, &mut self.lab.row);
        bars(ui, &summary.rows[self.lab.row]);
        let tall = |k: usize| format!("{:.0} ± {:.0} см", summary.height[k].0, summary.height[k].1);
        note(ui, &format!("Рост дочерей {}, сыновей {}.", tall(0), tall(1)));
        note(ui, &format!("Редкое: {}.", rare(summary)));
        let part = self.lab.part.unwrap_or(Part::Nose);
        let whose = &sources[&part];
        if whose.len() < 3 {
            return;
        }
        ui.label(egui::RichText::new(format!("{}: чьи гены придут", part.name())).font(theme::bold(17.0)));
        ui.spacing_mut().item_spacing.y = 4.0;
        let family = &self.saved.family;
        for (id, share) in whose.iter().take(MOST_SHOWN) {
            let who = if *id == me { "он сам" } else if *id == partner { "пара" } else { family.relation(me, *id).or_else(|| family.relation(partner, *id)).unwrap_or("предок") };
            bar(ui, &format!("{}, {who}", name(family, *id)), 176.0, *share, 1.0, SERIES[0]);
        }
        ui.spacing_mut().item_spacing.y = 14.0;
        let rest = &whose[whose.len().min(MOST_SHOWN)..];
        let more = rest.first().map_or(String::new(), |(_, most)| format!(" Ещё {} {}: у каждого не больше {}.", rest.len(), plural(rest.len(), "предок", "предка", "предков"), percent(*most)));
        note(ui, &format!("У скольких детей будет хоть один ген этой черты от каждого предка. Чем дальше он в роду, тем реже, но меньше 0,1% шанс не бывает.{more}"));
        note(ui, "Другая черта");
        self.choose_part(ui);
    }

    fn choose_part(&mut self, ui: &mut Ui) {
        let parts: Vec<(Part, &str)> = LOCI.chunks(4).map(|g| (g[0].part, g[0].part.name())).collect();
        if let Some(other) = widgets::chips(ui, "gene part", &parts, Some(self.lab.part.unwrap_or(Part::Nose))) {
            self.lab.part = Some(other);
        }
    }

    fn find(&mut self, me: Who) {
        if self.lab.found.as_ref().is_none_or(|f| f.who != me || f.person != self.saved.person) {
            let (genes, disputes, direct) = (self.saved.family.genes(me), self.saved.family.disputes(me), self.saved.family.direct(me));
            self.lab.found = Some(Found { who: me, person: self.saved.person.clone(), genes, disputes, direct });
        }
    }

    /// Карта копий: каждая клетка это копия гена, цвет и буква говорят, от какого предка она пришла.
    fn copies_page(&mut self, ui: &mut Ui, me: Who) {
        self.find(me);
        let Some(found) = &self.lab.found else { return };
        let family = &self.saved.family;
        let mut owners: Vec<Who> = found.genes.pairs.iter().flatten().map(|a| a.from).collect();
        owners.sort();
        owners.dedup();
        if owners == [me] {
            note(ui, "Предков этого персонажа мы не знаем: все его копии начались с него. Откройте ребёнка или внука, и станет видно, что кому досталось.");
        } else {
            note(ui, "У каждой черты 4 гена, у гена две копии: слева от матери, справа от отца. Буква и цвет: чья это копия.");
            ui.horizontal_wrapped(|ui| {
                for id in &owners {
                    let text = match family.relation(me, *id) {
                        Some(word) => format!("{}, {word}", name(family, *id)),
                        None if *id == me => format!("{}, новое у него самого", name(family, *id)),
                        None => name(family, *id).to_string(),
                    };
                    let galley = ui.painter().layout_no_wrap(text, theme::text(13.0), INK);
                    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 32.0, 22.0), Sense::hover());
                    mark(ui, egui::Rect::from_min_size(rect.left_center() - vec2(0.0, 9.0), vec2(22.0, 18.0)), &owners, *id, family);
                    ui.painter().galley(pos2(rect.left() + 27.0, rect.center().y - galley.size().y / 2.0), galley, INK);
                }
            });
            ui.spacing_mut().item_spacing.y = 3.0;
            for (number, genes) in LOCI.chunks(4).enumerate() {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
                let step = ((rect.width() - LABEL) / 4.0).min(62.0);
                let wide = (step - 10.0) / 2.0;
                let job = egui::text::LayoutJob::simple_singleline(genes[0].part.name().into(), theme::text(12.5), INK);
                let galley = ui.painter().layout_job(job);
                ui.painter().with_clip_rect(egui::Rect::from_min_size(rect.min, vec2(LABEL - 4.0, 20.0))).galley(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley, INK);
                for g in 0..4 {
                    for side in 0..2 {
                        let left = rect.left() + LABEL + step * g as f32 + (wide + 2.0) * side as f32;
                        mark(ui, egui::Rect::from_min_size(pos2(left, rect.top() + 1.0), vec2(wide, 18.0)), &owners, found.genes.pairs[number * 4 + g][side].from, family);
                    }
                }
            }
            ui.spacing_mut().item_spacing.y = 14.0;
        }
        let [light, red] = found.genes.pigment.hidden();
        let copies = |n: u8| ["нет", "одна копия", "две копии"][n.min(2) as usize];
        note(ui, &format!("Ген светлых глаз: {}. Рыжий ген: {}{}.", copies(light), copies(red), if red == 1 { ", поэтому он скрыт" } else { "" }));
        let broken: Vec<&str> = found.genes.broken.iter().zip(albinism::KINDS).filter(|(pair, _)| pair[0] != pair[1]).map(|(_, kind)| kind).collect();
        if !broken.is_empty() {
            note(ui, &format!("Скрытый ген альбинизма ({}): если он есть и у пары, болен будет каждый четвёртый ребёнок.", broken.join(", ").to_lowercase()));
        }
        let own = family.people[&me].luck;
        note(ui, &match luck::modifier(own) {
            0 => format!("Удача {own}: к броскам D20 ничего не добавляет."),
            plus => format!("Удача {own}: {plus:+} к броскам D20.").replace('-', "−"),
        });
    }

    /// Журнал: кто из предков победил в споре за каждую копию.
    fn disputes_page(&mut self, ui: &mut Ui, me: Who) {
        self.find(me);
        let Some(found) = &self.lab.found else { return };
        let Some(log) = &found.disputes else {
            return note(ui, if self.saved.family.parents(me).is_none() {
                "Споры решают, что родители передали ребёнку. Родителей этого персонажа мы не знаем: откройте его ребёнка."
            } else {
                "Одного из родителей изменили уже после рождения, поэтому повторить броски нельзя."
            });
        };
        note(ui, "За каждую копию спорят мать и отец родителя: D20 плюс удача. Проигравший бросает ещё раз с преимуществом и, если победит, сдвигает копию к себе на 5%.");
        let part = self.lab.part.unwrap_or(Part::Nose);
        ui.label(egui::RichText::new(part.name()).font(theme::bold(17.0)));
        let family = &self.saved.family;
        for (side, parent) in family.parents(me).into_iter().flatten().enumerate() {
            ui.label(egui::RichText::new(format!("От {}", if side == 0 { "матери" } else { "отца" })).font(theme::bold(15.0)));
            let elders = family.parents(parent);
            let who: [String; 2] = std::array::from_fn(|k| elders.map_or_else(|| format!("{} {}", if side == 0 { "её" } else { "его" }, if k == 0 { "мать" } else { "отец" }), |e| name(family, e[k]).to_string()));
            let plus: [i32; 2] = std::array::from_fn(|k| elders.map_or(0, |e| luck::modifier(family.people[&e[k]].luck)));
            ui.spacing_mut().item_spacing.y = 4.0;
            for d in log.iter().filter(|d| d.side == side && LOCI[d.locus].part == part) {
                let direct = found.direct.iter().find(|(locus, side, _)| (*locus, *side) == (d.locus, d.side)).map(|(_, _, id)| name(family, *id));
                dispute(ui, d, &who, plus, direct);
            }
            ui.spacing_mut().item_spacing.y = 14.0;
        }
        note(ui, "Другая черта");
        self.choose_part(ui);
    }

    /// Деревня на тридцать поколений вперёд: одно поколение за кадр, чтобы редактор не замирал.
    fn village_page(&mut self, ui: &mut Ui) {
        let folks = [(None, "Как у персонажа"), (Some(0), "Негроиды"), (Some(1), "Монголоиды"), (Some(2), "Европеоиды")];
        if let Some(folk) = widgets::chips(ui, "village folk", &folks, Some(self.lab.folk)) {
            (self.lab.folk, self.lab.village) = (folk, None);
        }
        if self.lab.size == 0 {
            self.lab.size = 300;
        }
        if let Some(size) = widgets::chips(ui, "village size", &[(60, "60 жителей"), (300, "300"), (1000, "1000")], Some(self.lab.size)) {
            (self.lab.size, self.lab.village) = (size, None);
        }
        if ui.button(if self.lab.village.is_some() { "Ещё раз, с другими людьми" } else { "Прожить 30 поколений" }).clicked() {
            self.random = Random::new(ui.input(|i| (i.time * 1000.0) as u64) ^ self.random.next());
            let ancestry = self.lab.folk.map_or(self.saved.person.ancestry, |k| std::array::from_fn(|i| (i == k) as u8 as f32));
            self.lab.village = Some(Village::settle(self.lab.size, ancestry, &mut self.random));
        }
        let Some(village) = &mut self.lab.village else {
            return note(ui, "Пары складываются случайно, у кого сколько детей тоже решает случай. Никто никого не выбирает, и климат не давит: видно, что делают сами гены.");
        };
        if village.history.len() <= GENERATIONS {
            village.next(&mut self.random);
            ui.ctx().request_repaint();
        }
        let (first, last) = (&village.history[0], &village.history[village.history.len() - 1]);
        choose_row(ui, first, &mut self.lab.row);
        lines(ui, &village.history, self.lab.row);
        note(ui, &format!("Было: {}, {}.", height(first), rare(first)));
        note(ui, &format!("Стало: {}, {}.", height(last), rare(last)));
    }
}

fn name(family: &Family, id: Who) -> &str {
    family.people.get(&id).map(|r| r.person.name.as_str()).filter(|n| !n.is_empty()).unwrap_or("Без имени")
}

/// Клетка копии: цвет предка и первая буква его имени.
fn mark(ui: &Ui, rect: egui::Rect, owners: &[Who], id: Who, family: &Family) {
    let color = owners.iter().position(|o| *o == id).and_then(|k| SERIES.get(k)).copied().unwrap_or(MUTED);
    ui.painter().rect_filled(rect, CornerRadius::same(4), color);
    let letter: String = name(family, id).chars().take(1).collect();
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, letter, theme::bold(12.5), theme::PANEL);
}

/// Один спор. `direct`: от кого копия пришла на самом деле, если дальний предок вмешался сам.
fn dispute(ui: &mut Ui, d: &Dispute, who: &[String; 2], plus: [i32; 2], direct: Option<&str>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    ui.painter().rect_filled(rect, theme::ROUND, RAISED);
    let p = ui.painter();
    p.text(rect.left_top() + vec2(10.0, 5.0), Align2::LEFT_TOP, LOCI[d.locus].name(), theme::text(13.0), MUTED);
    let dice = |k: usize| { let roll = [d.roll.first, d.roll.second][k]; if plus[k] == 0 { roll.to_string() } else { format!("{roll}{:+}", plus[k]).replace('-', "−") } };
    let won = !d.roll.won as usize;
    let style = |k: usize| if k == won && direct.is_none() { (theme::bold(14.5), INK) } else { (theme::text(14.5), MUTED) };
    let middle = rect.left() + rect.width() * 0.66;
    let (a, b) = (style(0), style(1));
    p.text(pos2(middle - 8.0, rect.top() + 4.0), Align2::RIGHT_TOP, format!("{}  {}", who[0], dice(0)), a.0, a.1);
    p.text(pos2(middle, rect.top() + 4.0), Align2::CENTER_TOP, ":", theme::text(14.5), MUTED);
    p.text(pos2(middle + 8.0, rect.top() + 4.0), Align2::LEFT_TOP, format!("{}  {}", dice(1), who[1]), b.0, b.1);
    let back = direct.map_or_else(
        || format!("{}, второй бросок {} : {}, {}", who[1 - won], d.back.first, d.back.second, if d.back.won { "сдвиг 5%" } else { "без сдвига" }),
        |from| format!("этот ген пришёл прямо от предка: {from}"),
    );
    p.text(pos2(rect.right() - 10.0, rect.bottom() - 4.0), Align2::RIGHT_BOTTOM, back, theme::text(12.0), if d.back.won || direct.is_some() { ACCENT } else { MUTED });
}

fn height(s: &Summary) -> String {
    format!("рост женщин {:.0} ± {:.0} см, мужчин {:.0} ± {:.0} см", s.height[0].0, s.height[0].1, s.height[1].0, s.height[1].1)
}

fn rare(s: &Summary) -> String {
    s.rare.iter().map(|(name, share)| if *share == 0.0 { format!("{name} нет") } else { format!("{name} {}", percent(*share)) }).collect::<Vec<_>>().join(", ")
}

fn choose_row(ui: &mut Ui, summary: &Summary, row: &mut usize) {
    let names: Vec<(usize, &str)> = summary.rows.iter().enumerate().map(|(i, r)| (i, r.name)).collect();
    if let Some(picked) = widgets::chips(ui, "lab row", &names, Some(*row)) {
        *row = picked;
    }
}

/// Доли полосками, от частых к редким. Совсем редкие вместе.
fn bars(ui: &mut Ui, row: &Row) {
    let shown = row.shares.iter().take_while(|s| s.1 >= 0.02).count().clamp(1, 8).min(row.shares.len());
    let rest: f32 = row.shares[shown..].iter().map(|s| s.1).sum();
    let most = row.shares.first().map_or(1.0, |s| s.1).max(0.01);
    ui.spacing_mut().item_spacing.y = 4.0;
    for (name, share) in row.shares[..shown].iter().copied().chain((rest > 0.005).then_some(("остальные", rest))) {
        bar(ui, name, 140.0, share, most, if name == "остальные" { LINE } else { SERIES[0] });
    }
    ui.spacing_mut().item_spacing.y = 14.0;
}

/// Одна полоска: подпись шириной `column`, доля от самой длинной `most` и число. Не поместилось имя, в конце многоточие.
fn bar(ui: &mut Ui, name: &str, column: f32, share: f32, most: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let (from, to) = (rect.left() + column, rect.right() - 44.0);
    let p = ui.painter();
    let mut job = egui::text::LayoutJob::simple_singleline(name.to_string(), theme::text(14.0), INK);
    job.wrap = egui::text::TextWrapping::truncate_at_width(column - 6.0);
    let galley = p.layout_job(job);
    p.galley(pos2(rect.left(), rect.center().y - galley.size().y / 2.0), galley, INK);
    let bar = egui::Rect::from_min_max(pos2(from, rect.center().y - 6.0), pos2(from + (to - from) * (share / most).min(1.0), rect.center().y + 6.0));
    p.rect_filled(bar, CornerRadius { nw: 0, sw: 0, ne: 4, se: 4 }, color);
    p.text(pos2(bar.right() + 6.0, rect.center().y), Align2::LEFT_CENTER, percent(share), theme::bold(13.5), INK);
}

fn percent(share: f32) -> String {
    if share < 0.0995 { format!("{:.1}%", share * 100.0).replace('.', ",") } else { format!("{:.0}%", share * 100.0) }
}

/// Чьи гены есть у этих детей: по каждой черте, от самых частых предков к редким.
fn sources<'a>(children: impl Iterator<Item = &'a Genome>) -> Sources {
    let (mut counts, mut all): (BTreeMap<(Part, Who), usize>, usize) = Default::default();
    for genes in children {
        all += 1;
        for (loci, pairs) in LOCI.chunks(4).zip(genes.pairs.chunks(4)) {
            let owners: BTreeSet<Who> = pairs.iter().flatten().map(|a| a.from).collect();
            owners.into_iter().for_each(|id| *counts.entry((loci[0].part, id)).or_default() += 1);
        }
    }
    let mut out = Sources::new();
    counts.into_iter().for_each(|((part, id), n)| out.entry(part).or_default().push((id, n as f32 / all.max(1) as f32)));
    out.values_mut().for_each(|list| list.sort_by(|a, b| b.1.total_cmp(&a.1)));
    out
}

/// Доли по поколениям линиями. Ведём пальцем или мышью: подписи показывают числа этого поколения.
fn lines(ui: &mut Ui, history: &[Summary], row: usize) {
    let first = &history[0].rows[row];
    // Цвет закреплён за видом по его месту у первых жителей и потом не меняется.
    let kinds: Vec<&str> = first.shares.iter().take(6).filter(|s| s.1 >= 0.02).map(|s| s.0).collect();
    let share = |s: &Summary, kind: &str| s.rows[row].shares.iter().find(|k| k.0 == kind).map_or(0.0, |k| k.1);
    let top = history.iter().flat_map(|s| kinds.iter().map(|k| share(s, k))).fold(0.1, f32::max);
    let top = ((top * 10.0).ceil() / 10.0).min(1.0);
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 210.0), Sense::hover());
    let plot = egui::Rect::from_min_max(rect.min + vec2(34.0, 10.0), rect.max - vec2(128.0, 22.0));
    let at = |generation: usize, v: f32| pos2(plot.left() + plot.width() * generation as f32 / GENERATIONS as f32, plot.bottom() - plot.height() * v / top);
    let p = ui.painter();
    for k in 0..=2 {
        let v = top * k as f32 / 2.0;
        p.line_segment([at(0, v), at(GENERATIONS, v)], Stroke::new(1.0, LINE.gamma_multiply(0.7)));
        p.text(pos2(plot.left() - 6.0, at(0, v).y), Align2::RIGHT_CENTER, format!("{:.0}%", v * 100.0), theme::text(11.5), MUTED);
    }
    let touched = r.hover_pos().or_else(|| ui.input(|i| i.pointer.interact_pos()).filter(|at| ui.input(|i| i.any_touches()) && rect.contains(*at)));
    let now = touched.map_or(history.len() - 1, |at| (((at.x - plot.left()) / plot.width() * GENERATIONS as f32).round().max(0.0) as usize).min(history.len() - 1));
    // Подпись поколения, на которое смотрят, важнее: крайние ей уступают.
    for (x, text) in [(0, "первые"), (GENERATIONS, "30-е")].into_iter().filter(|(x, _)| x.abs_diff(now) > 9) {
        p.text(pos2(at(x, 0.0).x, plot.bottom() + 5.0), if x == 0 { Align2::LEFT_TOP } else { Align2::RIGHT_TOP }, text, theme::text(11.5), MUTED);
    }
    p.text(pos2(at(now, 0.0).x.clamp(plot.left() + 62.0, plot.right() - 62.0), plot.bottom() + 5.0), Align2::CENTER_TOP, format!("поколение {now}"), theme::text(11.5), INK);
    p.line_segment([at(now, 0.0), at(now, top)], Stroke::new(1.0, MUTED));
    // Подписи справа раздвигаем, чтобы не налезали друг на друга.
    let mut labels: Vec<(f32, usize)> = kinds.iter().enumerate().map(|(k, kind)| (at(0, share(&history[now], kind)).y, k)).collect();
    labels.sort_by(|a, b| a.0.total_cmp(&b.0));
    for i in 1..labels.len() {
        labels[i].0 = labels[i].0.max(labels[i - 1].0 + 17.0);
    }
    let over = labels.last().map_or(0.0, |l| (l.0 - plot.bottom()).max(0.0));
    for (k, kind) in kinds.iter().enumerate() {
        let points = history.iter().enumerate().map(|(g, s)| at(g, share(s, kind))).collect();
        p.add(Shape::line(points, Stroke::new(2.0, SERIES[k])));
        let dot = at(now, share(&history[now], kind));
        p.circle_filled(dot, 5.5, theme::PANEL);
        p.circle_filled(dot, 4.0, SERIES[k]);
    }
    for (y, k) in labels {
        let spot = pos2(plot.right() + 10.0, y - over);
        p.circle_filled(spot, 4.0, SERIES[k]);
        let text = format!("{} {:.0}%", kinds[k], share(&history[now], kinds[k]) * 100.0);
        p.with_clip_rect(rect).text(spot + vec2(8.0, 0.0), Align2::LEFT_CENTER, text, theme::text(12.5), INK);
    }
}
