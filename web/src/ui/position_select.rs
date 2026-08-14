use dioxus::prelude::*;

use super::components::ListButton;
use crate::engine::{position_parts, Game};
use football_roguelike::data_config::PlayerPosition;

#[component]
pub fn PositionSelect() -> Element {
    let mut game = use_context::<Signal<Game>>();

    rsx! {
        div { class: "rf-col", style: "gap: 16px; max-width: 680px",
            div {
                div { class: "rf-title", style: "margin-bottom: 4px",
                    "Character creation · choose position"
                }
                div { class: "rf-sub",
                    "Your archetype decides which match scenarios the director can draw."
                }
            }

            div { class: "rf-col", style: "gap: 9px",
                for (index , position) in PlayerPosition::all().iter().copied().enumerate() {
                    {
                        let (name, code) = position_parts(position);
                        rsx! {
                            ListButton {
                                key: "{code}",
                                index,
                                label: name,
                                sub: position.description().to_string(),
                                code,
                                onpick: move |_| game.write().pick_position(position),
                            }
                        }
                    }
                }
            }

            button {
                class: "rf-back-link",
                r#type: "button",
                onclick: move |_| game.write().go_menu(),
                "← back to main menu"
            }
        }
    }
}
