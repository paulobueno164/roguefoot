//! Atalhos de teclado globais: `1`–`9` escolhem a n-ésima opção da tela e
//! `Enter` dispara a ação principal.
//!
//! O listener é instalado na `window` porque as telas não têm um único
//! contêiner focado — o jogo tem que responder ao teclado mesmo depois de o
//! usuário clicar em qualquer lugar da página.

use dioxus::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::JsCast;

/// Tecla relevante para o jogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hotkey {
    /// Índice 0-based da opção escolhida (tecla `1` = 0).
    Number(usize),
    Enter,
}

/// Registra o handler enquanto o componente estiver montado.
///
/// Ignora repetição de tecla, combinações com modificador e digitação dentro de
/// campos de formulário.
pub fn use_hotkeys(mut on_key: impl FnMut(Hotkey) + 'static) {
    // `use_hook` e não `use_effect`: o listener é instalado uma única vez na
    // montagem, senão cada re-render empilharia outro na window.
    use_hook(move || {
        let Some(window) = web_sys::window() else {
            return;
        };

        let closure = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(
            move |event: web_sys::KeyboardEvent| {
                if event.repeat() || event.ctrl_key() || event.meta_key() || event.alt_key() {
                    return;
                }
                if is_form_field(&event) {
                    return;
                }

                let key = event.key();
                let hotkey = match key.as_str() {
                    "Enter" => Some(Hotkey::Enter),
                    other => other
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (1..=9).contains(n))
                        .map(|n| Hotkey::Number(n - 1)),
                };

                if let Some(hotkey) = hotkey {
                    event.prevent_default();
                    on_key(hotkey);
                }
            },
        );

        let _ = window
            .add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref());
        // O listener vive enquanto a página viver: o app é a página inteira e
        // nunca desmonta, então vazar o closure aqui é mais barato que manter
        // um handle vivo só para removê-lo no unload.
        closure.forget();
    });
}

fn is_form_field(event: &web_sys::KeyboardEvent) -> bool {
    event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::HtmlElement>().ok())
        .map(|element| {
            let tag = element.tag_name().to_uppercase();
            matches!(tag.as_str(), "INPUT" | "TEXTAREA" | "SELECT") || element.is_content_editable()
        })
        .unwrap_or(false)
}
