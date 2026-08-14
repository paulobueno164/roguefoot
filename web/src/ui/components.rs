//! Peças repetidas em várias telas.

use dioxus::prelude::*;

use crate::engine::{dots, Game};
use football_roguelike::data_config::MAX_STAT_CAP;

/// Cabeçalho fixo com o resumo da carreira.
#[component]
pub fn Header() -> Element {
    let game = use_context::<Signal<Game>>();
    let career = {
        let game = game.read();
        format!(
            "{} runs · {} promotions · {}/{} achievements · +{} bonus pts",
            game.meta.career_runs_started,
            game.meta.career_seasons_won,
            game.unlocked_count(),
            game.catalog.achievements.len(),
            game.bonus_points()
        )
    };

    rsx! {
        div { class: "rf-header",
            span { class: "rf-logo", "rogueFoot" }
            span { class: "rf-tagline", "DIVISION 4 · CONTESTED D10" }
            span { class: "rf-spacer" }
            span { class: "rf-career", "{career}" }
        }
    }
}

/// Bolinhas de 0 a 5 de um atributo ou skill.
#[component]
pub fn Dots(value: u8, #[props(default = 14.0)] size: f32) -> Element {
    let (filled, empty) = dots(value, MAX_STAT_CAP);
    rsx! {
        span { class: "rf-dots", style: "font-size: {size}px",
            span { class: "rf-dots-on", "{filled}" }
            span { class: "rf-dots-off", "{empty}" }
        }
    }
}

/// Botão de lista com tecla numerada, título e subtítulo.
#[component]
pub fn ListButton(
    index: usize,
    label: String,
    sub: String,
    #[props(default)] code: Option<String>,
    onpick: EventHandler<()>,
) -> Element {
    rsx! {
        button {
            class: "rf-btn",
            r#type: "button",
            onclick: move |_| onpick.call(()),
            span { class: "rf-key", "{index + 1}" }
            if let Some(code) = code {
                span { class: "rf-pos-code", "{code}" }
            }
            span { class: "rf-col", style: "gap: 3px",
                span { class: "rf-btn-label", "{label}" }
                span { class: "rf-btn-sub", "{sub}" }
            }
        }
    }
}
