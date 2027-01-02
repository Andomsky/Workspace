//! Редактор персонажей: одна программа для Windows и для браузера.

mod app;
mod developer;
mod kin;
mod phone;
mod sheets;
mod theme;
mod view;
mod widgets;

pub use app::App;
use app::Saved;

/// Отдаёт сохранённое странице: она положит его в хранилище владельца.
fn keep(saved: &Saved) {
    #[cfg(target_arch = "wasm32")]
    web::STATE.with_borrow_mut(|s| *s = serde_json::to_string(saved).unwrap_or_default());
    #[cfg(not(target_arch = "wasm32"))]
    let _ = saved;
}

/// То, что страница достала из хранилища, если оно пришло.
fn arrived() -> Option<Saved> {
    #[cfg(target_arch = "wasm32")]
    return web::ARRIVED.take().and_then(|text| serde_json::from_str(&text).ok());
    #[cfg(not(target_arch = "wasm32"))]
    None
}

#[cfg(target_arch = "wasm32")]
mod web {
    use crate::phone::Kind;
    use eframe::egui::{Context, Id};
    use std::cell::RefCell;
    use wasm_bindgen::prelude::*;

    thread_local! {
        pub static STATE: RefCell<String> = const { RefCell::new(String::new()) };
        pub static ARRIVED: RefCell<Option<String>> = const { RefCell::new(None) };
        /// Какое поле редактора открыто полем страницы и что в него вписали.
        static FIELD: RefCell<Option<(Id, Option<(String, bool)>)>> = const { RefCell::new(None) };
        static CONTEXT: RefCell<Option<Context>> = const { RefCell::new(None) };
    }

    #[wasm_bindgen]
    extern "C" {
        /// Показывает поле страницы, см. `index.html`.
        #[wasm_bindgen(js_name = genofondType)]
        fn show_field(label: &str, text: &str, kind: &str);
    }

    pub fn open(id: Id, label: &str, text: &str, kind: Kind) {
        FIELD.set(Some((id, None)));
        show_field(label, text, match kind { Kind::Number => "number", Kind::Line => "line", Kind::Text => "text" });
    }

    pub fn taken(id: Id) -> Option<(String, bool)> {
        FIELD.with_borrow_mut(|field| {
            let new = field.as_mut().filter(|f| f.0 == id)?.1.take()?;
            if new.1 {
                *field = None;
            }
            Some(new)
        })
    }

    /// Страница отдаёт вписанное. `done`: поле закрыли.
    #[wasm_bindgen]
    pub fn typed(text: String, done: bool) {
        FIELD.with_borrow_mut(|field| if let Some(f) = field { f.1 = Some((text, done)); });
        CONTEXT.with_borrow(|ctx| if let Some(ctx) = ctx { ctx.request_repaint(); });
    }

    /// Последнее сохранение в JSON. Пустая строка: ещё ничего не сохраняли.
    #[wasm_bindgen]
    pub fn state() -> String {
        STATE.with_borrow(|s| s.clone())
    }

    /// Загружает сохранение. Редактор подхватит его в ближайшем кадре.
    #[wasm_bindgen]
    pub fn load(json: String) {
        ARRIVED.set(Some(json));
    }

    #[wasm_bindgen(start)]
    pub fn start() {
        std::panic::set_hook(Box::new(|info| web_sys::console::error_1(&info.to_string().into())));
        let document = web_sys::window().and_then(|w| w.document()).expect("нет страницы");
        let canvas = document.get_element_by_id("genofond").expect("нет холста").dyn_into::<web_sys::HtmlCanvasElement>().expect("это не холст");
        wasm_bindgen_futures::spawn_local(async move {
            let started = eframe::WebRunner::new().start(canvas, Default::default(), Box::new(|cc| {
                CONTEXT.set(Some(cc.egui_ctx.clone()));
                Ok(Box::new(super::App::new(cc)))
            })).await;
            // Заставка на странице ждёт этой отметки или текста ошибки.
            let state = match &started {
                Ok(()) => "ready".to_string(),
                Err(e) => format!("error: {e:?}"),
            };
            document.document_element().map(|e| e.set_attribute("data-app", &state));
        });
    }
}
