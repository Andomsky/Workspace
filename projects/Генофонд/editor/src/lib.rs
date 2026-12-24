//! Редактор персонажей: одна программа для Windows и для браузера.

mod app;
mod sheets;
mod theme;
mod view;
mod widgets;

pub use app::App;
use app::Saved;

/// Просит у телефона цифровую клавиатуру или возвращает обычную.
fn digits(on: bool) {
    #[cfg(target_arch = "wasm32")]
    web::keyboard(on);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = on;
}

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
    use std::cell::RefCell;
    use wasm_bindgen::prelude::*;

    thread_local! {
        pub static STATE: RefCell<String> = const { RefCell::new(String::new()) };
        pub static ARRIVED: RefCell<Option<String>> = const { RefCell::new(None) };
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

    pub fn keyboard(digits: bool) {
        let input = web_sys::window().and_then(|w| w.document()).and_then(|d| d.query_selector("input").ok().flatten());
        if let Some(input) = input {
            let _ = input.set_attribute("inputmode", if digits { "decimal" } else { "text" });
        }
    }

    #[wasm_bindgen(start)]
    pub fn start() {
        std::panic::set_hook(Box::new(|info| web_sys::console::error_1(&info.to_string().into())));
        let document = web_sys::window().and_then(|w| w.document()).expect("нет страницы");
        let canvas = document.get_element_by_id("genofond").expect("нет холста").dyn_into::<web_sys::HtmlCanvasElement>().expect("это не холст");
        wasm_bindgen_futures::spawn_local(async move {
            let started = eframe::WebRunner::new().start(canvas, Default::default(), Box::new(|cc| Ok(Box::new(super::App::new(cc))))).await;
            // Заставка на странице ждёт этой отметки или текста ошибки.
            let state = match &started {
                Ok(()) => "ready".to_string(),
                Err(e) => format!("error: {e:?}"),
            };
            document.document_element().map(|e| e.set_attribute("data-app", &state));
        });
    }
}
