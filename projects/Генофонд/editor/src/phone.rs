//! Ввод с телефона. Клавиатуру телефон показывает только настоящему полю страницы и только в миг касания, а поля, которые рисует
//! редактор, для него просто картинка. Поэтому на телефоне любое поле открывает одно общее поле вверху страницы
//! (`editor/web/index.html`), а сюда приходит то, что в него вписали.

use eframe::egui::{Id, Ui};

/// Какая нужна клавиатура: цифры, строка или длинный текст.
#[derive(Clone, Copy)]
pub enum Kind {
    Number,
    Line,
    Text,
}

/// Телефон ли это: редактор открыт в браузере и к экрану прикасались пальцем.
pub fn here(ui: &Ui) -> bool {
    cfg!(target_arch = "wasm32") && ui.input(|i| i.has_touch_screen())
}

/// Открывает поле страницы. Звать в том же кадре, где поле нажали: позже телефон клавиатуру не покажет.
pub fn open(id: Id, label: &str, text: &str, kind: Kind) {
    #[cfg(target_arch = "wasm32")]
    crate::web::open(id, label, text, kind);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (id, label, text, kind);
}

/// Что вписали в это поле с прошлого раза и закончил ли человек.
pub fn typed(id: Id) -> Option<(String, bool)> {
    #[cfg(target_arch = "wasm32")]
    return crate::web::taken(id);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = id;
        None
    }
}
