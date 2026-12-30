//! Свои элементы: ползунок с числом, кнопки-метки, значки.

use crate::phone;
use crate::theme::{self, ACCENT, INK, LINE, MUTED, ON_ACCENT, RAISED};
use eframe::egui::{self, Align2, Color32, CornerRadius, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

/// Число, которое сейчас вводят с клавиатуры.
pub type Typing = Option<(Id, String)>;

/// Поле ввода на `lines` строк. На телефоне его рисуем сами, а пишут в настоящем поле страницы: см. `phone`.
pub fn field(ui: &mut Ui, id: Id, text: &mut String, hint: &str, lines: usize, width: f32) -> Response {
    if !phone::here(ui) {
        let edit = if lines > 1 { egui::TextEdit::multiline(text).desired_rows(lines) } else { egui::TextEdit::singleline(text).margin(vec2(12.0, 9.0)) };
        return ui.add(edit.id(id).hint_text(hint).desired_width(width));
    }
    let (rect, mut response) = ui.allocate_exact_size(vec2(width.min(ui.available_width()), 22.0 * lines as f32 + 18.0), Sense::click());
    ui.painter().rect(rect, CornerRadius::same(8), RAISED, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let empty = text.is_empty();
    let mut job = egui::text::LayoutJob::simple(if empty { hint.into() } else { text.clone() }, theme::text(15.0), if empty { MUTED } else { INK }, rect.width() - 24.0);
    job.wrap.max_rows = lines;
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(pos2(rect.left() + 12.0, if lines > 1 { rect.top() + 9.0 } else { rect.center().y - galley.size().y / 2.0 }), galley, INK);
    if response.clicked() {
        phone::open(id, hint, text, if lines > 1 { phone::Kind::Text } else { phone::Kind::Line });
    }
    if let Some((new, _)) = phone::typed(id) {
        *text = new;
        response.mark_changed();
    }
    response.widget_info(|| egui::WidgetInfo::text_edit(true, "", text.as_str(), hint));
    response
}

/// Кнопка-метка. Выбранная закрашена.
pub fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let font = if selected { theme::bold(14.5) } else { theme::text(14.5) };
    let color = if selected { ON_ACCENT } else { INK };
    let galley = ui.painter().layout_no_wrap(label.into(), font, color);
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(26.0, 17.0), Sense::click());
    let fill = if selected { ACCENT } else if response.hovered() { LINE } else { RAISED };
    ui.painter().rect_filled(rect, CornerRadius::same(18), fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    focus_ring(ui, &response, 18);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    response
}

/// Кнопка из одного текста.
pub fn link(ui: &mut Ui, label: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(label.into(), theme::bold(14.0), ACCENT);
    let (rect, response) = ui.allocate_exact_size(galley.size() + vec2(8.0, 14.0), Sense::click());
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, ACCENT);
    if response.hovered() {
        ui.painter().line_segment([rect.left_bottom() + vec2(4.0, -5.0), rect.right_bottom() + vec2(-4.0, -5.0)], Stroke::new(1.0, ACCENT));
    }
    focus_ring(ui, &response, 6);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response
}

/// Набор меток: на телефоне ряд прокручивается вбок, на широком экране переносится.
pub fn chips<T: PartialEq + Copy>(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, items: &[(T, &str)], current: Option<T>) -> Option<T> {
    let mut picked = None;
    let mut add = |ui: &mut Ui| {
        for (value, label) in items {
            let r = chip(ui, label, Some(*value) == current);
            if r.clicked() {
                picked = Some(*value);
                r.scroll_to_me(None);
            }
        }
    };
    if ui.input(|i| i.content_rect().width()) < crate::app::WIDE {
        egui::ScrollArea::horizontal().id_salt(id).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| ui.horizontal(add));
    } else {
        ui.horizontal_wrapped(|ui| add(ui));
    }
    picked
}

fn focus_ring(ui: &Ui, response: &Response, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(response.rect.expand(2.0), CornerRadius::same(radius), Stroke::new(1.5, INK), StrokeKind::Outside);
    }
}

pub struct Row<'a> {
    pub label: &'a str,
    pub ends: (&'a str, &'a str),
    pub range: (f32, f32),
    pub default: Option<f32>,
    pub suffix: &'a str,
    /// Что показать числом, если это не само значение ползунка: число и как его применить.
    pub shown: Option<f32>,
    /// Лицо упёрлось в предел анатомии: дальше ползунок почти не действует.
    pub limited: bool,
}

/// Что сделали со строкой.
#[derive(PartialEq, Debug)]
pub enum Change {
    Slide(f32),
    /// Вписали число в единицах, которые показаны.
    Typed(f32),
}

/// Как палец или мышь держит ползунок.
#[derive(Clone, Copy)]
struct Grab {
    start: Pos2,
    value: f32,
    /// Мышь на самой дорожке: ползунок встаёт под указатель. Иначе едет от своего места.
    absolute: bool,
    /// Вбок: двигаем ползунок, вверх или вниз: прокручиваем. None: ещё не ясно.
    sideways: Option<bool>,
}

/// Строка редактора: название, число справа, ползунок под ними.
pub fn row(ui: &mut Ui, id: Id, value: f32, row: Row, typing: &mut Typing) -> Option<Change> {
    let mut change = None;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 62.0), Sense::hover());
    let shown = row.shown.unwrap_or(value);
    let number = Rect::from_min_size(pos2(rect.right() - 92.0, rect.top()), vec2(92.0, 28.0));

    // Ползунок. Тянуть можно за всю строку; палец, который пошёл вверх или вниз, прокручивает список.
    let r = ui.interact(rect, id, Sense::click_and_drag());
    let (from, to) = (rect.left() + 9.0, rect.right() - 9.0);
    let span = row.range.1 - row.range.0;
    let touch = ui.input(|i| i.any_touches());
    let on_track = |at: Pos2| at.y > rect.top() + 28.0;
    let grab = id.with("grab");
    if r.drag_started() && let Some(start) = ui.input(|i| i.pointer.press_origin()) {
        let absolute = !touch && on_track(start);
        ui.data_mut(|d| d.insert_temp(grab, Grab { start, value, absolute, sideways: if touch { None } else { Some(true) } }));
    }
    let place = |x: f32| row.range.0 + span * (x - from) / (to - from);
    let wanted = if r.dragged() && let (Some(at), Some(mut g)) = (r.interact_pointer_pos(), ui.data(|d| d.get_temp::<Grab>(grab))) {
        let d = at - g.start;
        if g.sideways.is_none() && d.length() > 7.0 {
            g.sideways = Some(d.x.abs() > d.y.abs());
            // Первые точки ушли на выбор направления, ползунок из-за них прыгать не должен.
            g.start = at;
            ui.data_mut(|data| data.insert_temp(grab, g));
        }
        match g.sideways {
            Some(false) => {
                ui.scroll_with_delta(vec2(0.0, r.drag_delta().y));
                None
            }
            Some(true) if g.absolute => Some(place(at.x)),
            Some(true) => Some(g.value + (at.x - g.start.x) / (to - from) * span),
            None => None,
        }
    } else {
        r.interact_pointer_pos().filter(|at| r.clicked() && !touch && on_track(*at)).map(|at| place(at.x))
    };
    if let Some(v) = wanted {
        // Около обычного значения ползунок чуть прилипает.
        let v = row.default.filter(|d| (v - d).abs() < span * 0.012).unwrap_or(v).clamp(row.range.0, row.range.1);
        if (v - value).abs() > 1e-3 {
            change = Some(Change::Slide(v));
        }
    }

    // Название и сброс к обычному значению.
    let title = ui.painter().text(rect.left_top() + vec2(0.0, 5.0), Align2::LEFT_TOP, row.label, theme::text(15.0), INK);
    if let Some(default) = row.default.filter(|d| (value - d).abs() > 0.5) {
        let spot = Rect::from_center_size(pos2(title.right() + 20.0, title.center().y), vec2(32.0, 30.0));
        let r = ui.interact(spot, id.with("reset"), Sense::click()).on_hover_text("Вернуть обычное значение");
        icon(ui, spot.shrink(8.0), Icon::Reset, if r.hovered() { INK } else { MUTED });
        if r.clicked() {
            change = Some(Change::Slide(default));
        }
    }

    // Число: нажал и вписал.
    let edit = id.with("number");
    let read = |text: &str| text.trim().replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite());
    if let Some((_, text)) = typing.as_mut().filter(|t| t.0 == edit) {
        let field = ui.new_child(egui::UiBuilder::new().max_rect(number)).add_sized(number.size(), egui::TextEdit::singleline(text).font(theme::text(16.0)).align(Align2::CENTER_CENTER).margin(vec2(6.0, 4.0)));
        if field.lost_focus() {
            if !ui.input(|i| i.key_pressed(egui::Key::Escape)) && let Some(v) = read(text) {
                change = Some(Change::Typed(v));
            }
            *typing = None;
        } else {
            field.request_focus();
        }
    } else {
        let r = ui.interact(number, edit, Sense::click()).on_hover_text("Нажмите, чтобы вписать число");
        ui.painter().rect_filled(number, theme::ROUND, if r.hovered() { LINE } else { RAISED });
        let label = format!("{}{}", shown.round(), row.suffix);
        ui.painter().text(number.center(), Align2::CENTER_CENTER, &label, theme::bold(14.5), INK);
        if r.clicked() {
            if phone::here(ui) {
                let unit = row.suffix.trim();
                let label = if unit.is_empty() { row.label.to_string() } else { format!("{}, {unit}", row.label) };
                phone::open(edit, &label, &format!("{}", shown.round()), phone::Kind::Number);
            } else {
                *typing = Some((edit, format!("{}", shown.round())));
            }
        }
        if let Some((text, true)) = phone::typed(edit) && let Some(v) = read(&text) {
            change = Some(Change::Typed(v));
        }
    }

    if r.has_focus() {
        let step = ui.input(|i| i.num_presses(egui::Key::ArrowRight) as f32 - i.num_presses(egui::Key::ArrowLeft) as f32);
        if step != 0.0 {
            change = Some(Change::Slide((value + step * (row.range.1 - row.range.0) / 100.0).clamp(row.range.0, row.range.1)));
        }
    }
    let x = |v: f32| from + (to - from) * ((v - row.range.0) / (row.range.1 - row.range.0)).clamp(0.0, 1.0);
    let y = rect.top() + 39.0;
    let p = ui.painter();
    p.line_segment([pos2(from, y), pos2(to, y)], Stroke::new(4.0, LINE));
    let base = row.default.unwrap_or(row.range.0);
    p.line_segment([pos2(x(base), y), pos2(x(value), y)], Stroke::new(4.0, if row.limited { MUTED } else { ACCENT }));
    if row.limited {
        p.text(pos2(rect.center().x, rect.bottom() + 1.0), Align2::CENTER_BOTTOM, "предел анатомии", theme::text(12.0), ACCENT);
    }
    if row.default.is_some_and(|d| d > row.range.0) {
        p.line_segment([pos2(x(base), y - 6.0), pos2(x(base), y + 6.0)], Stroke::new(2.0, MUTED));
    }
    p.circle_filled(pos2(x(value), y), if r.dragged() { 11.0 } else { 9.0 }, INK);
    if r.has_focus() {
        p.circle_stroke(pos2(x(value), y), 13.0, Stroke::new(1.5, ACCENT));
    }
    for (label, align, at) in [(row.ends.0, Align2::LEFT_BOTTOM, rect.left()), (row.ends.1, Align2::RIGHT_BOTTOM, rect.right())] {
        p.text(pos2(at, rect.bottom() + 1.0), align, label, theme::text(12.0), MUTED);
    }
    r.widget_info(|| egui::WidgetInfo::slider(true, shown as f64, row.label));
    change
}

/// Ряд цветных кружков. Возвращает номер нажатого.
pub fn swatches(ui: &mut Ui, colors: &[Color32], current: Option<usize>) -> Option<usize> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        for (i, color) in colors.iter().enumerate() {
            let (rect, r) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::click());
            ui.painter().circle_filled(rect.center(), if r.hovered() { 17.0 } else { 15.5 }, *color);
            if current == Some(i) {
                ui.painter().circle_stroke(rect.center(), 18.0, Stroke::new(2.5, INK));
            }
            focus_ring(ui, &r, 19);
            if r.clicked() {
                picked = Some(i);
            }
        }
    });
    picked
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Undo,
    Redo,
    Reset,
    History,
    Compare,
    Dice,
    Save,
    Close,
    Face,
    Bust,
    Body,
    Trash,
}

/// Круглая кнопка со значком поверх сцены.
pub fn round_button(ui: &mut Ui, at: Pos2, kind: Icon, hint: &str, on: bool, enabled: bool) -> bool {
    let rect = Rect::from_center_size(at, vec2(44.0, 44.0));
    let r = ui.interact(rect, Id::unique(("round", hint)), if enabled { Sense::click() } else { Sense::hover() }).on_hover_text(hint);
    let fill = if on { ACCENT } else if r.hovered() && enabled { LINE } else { theme::PANEL.gamma_multiply(0.86) };
    ui.painter().circle_filled(at, 21.0, fill);
    let color = if on { ON_ACCENT } else if enabled { INK } else { MUTED.gamma_multiply(0.45) };
    icon(ui, Rect::from_center_size(at, vec2(20.0, 20.0)), kind, color);
    focus_ring(ui, &r, 22);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, hint));
    enabled && r.clicked()
}

/// Квадратная кнопка со значком внутри списка.
pub fn small_icon(ui: &mut Ui, kind: Icon, hint: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::click());
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, theme::ROUND, RAISED);
    }
    icon(ui, Align2::CENTER_CENTER.anchor_size(rect.center(), vec2(17.0, 17.0)), kind, INK);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    r.on_hover_text(hint).clicked()
}

/// Значки рисуем линиями: так они чёткие в любом размере и не нужен отдельный шрифт.
pub fn icon(ui: &Ui, rect: Rect, kind: Icon, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new((rect.width() / 10.0).max(1.4), color);
    let at = |x: f32, y: f32| rect.min + rect.size() * vec2(x, y);
    let line = |points: &[(f32, f32)]| {
        p.add(egui::Shape::line(points.iter().map(|(x, y)| at(*x, *y)).collect(), s));
    };
    let arc = |c: (f32, f32), r: f32, from: f32, to: f32| {
        let points = (0..=20).map(|i| (from + (to - from) * i as f32 / 20.0).to_radians()).map(|a| at(c.0 + r * a.cos(), c.1 + r * a.sin())).collect();
        p.add(egui::Shape::line(points, s));
    };
    match kind {
        Icon::Undo => {
            line(&[(0.32, 0.12), (0.08, 0.36), (0.32, 0.60)]);
            line(&[(0.10, 0.36), (0.62, 0.36)]);
            arc((0.62, 0.62), 0.26, -90.0, 90.0);
            line(&[(0.62, 0.88), (0.34, 0.88)]);
        }
        Icon::Redo => {
            line(&[(0.68, 0.12), (0.92, 0.36), (0.68, 0.60)]);
            line(&[(0.90, 0.36), (0.38, 0.36)]);
            arc((0.38, 0.62), 0.26, -90.0, -270.0);
            line(&[(0.38, 0.88), (0.66, 0.88)]);
        }
        Icon::Reset => {
            arc((0.5, 0.52), 0.38, -50.0, 230.0);
            line(&[(0.52, 0.02), (0.78, 0.20), (0.56, 0.42)]);
        }
        Icon::History => {
            p.circle_stroke(at(0.5, 0.5), rect.width() * 0.44, s);
            line(&[(0.5, 0.22), (0.5, 0.52), (0.70, 0.64)]);
        }
        Icon::Compare => {
            p.rect_stroke(Rect::from_min_max(at(0.04, 0.14), at(0.96, 0.86)), CornerRadius::same(2), s, StrokeKind::Middle);
            line(&[(0.5, 0.0), (0.5, 1.0)]);
            p.rect_filled(Rect::from_min_max(at(0.5, 0.14), at(0.96, 0.86)), CornerRadius::same(2), color.gamma_multiply(0.45));
        }
        Icon::Dice => {
            p.rect_stroke(rect.shrink(rect.width() * 0.06), CornerRadius::same(4), s, StrokeKind::Middle);
            for (x, y) in [(0.3, 0.3), (0.7, 0.3), (0.5, 0.5), (0.3, 0.7), (0.7, 0.7)] {
                p.circle_filled(at(x, y), rect.width() * 0.075, color);
            }
        }
        Icon::Save => {
            line(&[(0.5, 0.04), (0.5, 0.62)]);
            line(&[(0.28, 0.42), (0.5, 0.64), (0.72, 0.42)]);
            line(&[(0.08, 0.62), (0.08, 0.94), (0.92, 0.94), (0.92, 0.62)]);
        }
        Icon::Close => {
            line(&[(0.12, 0.12), (0.88, 0.88)]);
            line(&[(0.88, 0.12), (0.12, 0.88)]);
        }
        Icon::Trash => {
            line(&[(0.08, 0.22), (0.92, 0.22)]);
            line(&[(0.36, 0.20), (0.38, 0.06), (0.62, 0.06), (0.64, 0.20)]);
            line(&[(0.18, 0.24), (0.25, 0.95), (0.75, 0.95), (0.82, 0.24)]);
        }
        Icon::Face => {
            p.circle_stroke(at(0.5, 0.5), rect.width() * 0.44, s);
            p.circle_filled(at(0.34, 0.42), rect.width() * 0.07, color);
            p.circle_filled(at(0.66, 0.42), rect.width() * 0.07, color);
            arc((0.5, 0.54), 0.20, 25.0, 155.0);
        }
        Icon::Bust => {
            p.circle_stroke(at(0.5, 0.30), rect.width() * 0.22, s);
            arc((0.5, 1.02), 0.42, 185.0, 355.0);
        }
        Icon::Body => {
            p.circle_stroke(at(0.5, 0.13), rect.width() * 0.11, s);
            line(&[(0.5, 0.26), (0.5, 0.60)]);
            line(&[(0.24, 0.52), (0.36, 0.32), (0.64, 0.32), (0.76, 0.52)]);
            line(&[(0.32, 0.98), (0.5, 0.60), (0.68, 0.98)]);
        }
    }
}
