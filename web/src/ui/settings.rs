use dioxus::prelude::*;

use crate::engine::Game;

#[component]
pub fn SettingsScreen() -> Element {
    let mut game = use_context::<Signal<Game>>();

    let (speed, dice, confirm_reset) = {
        let game = game.read();
        (
            game.settings.speed.to_string(),
            game.settings.dice.label().to_string(),
            game.confirm_reset,
        )
    };

    // A ordem tem que bater com Game::hotkey_number.
    let rows: Vec<(String, &str, String, Callback<()>)> = vec![
        (
            "Match simulation speed".to_string(),
            "Slow 1.0s · Normal 500ms · Fast 150ms · Instant 15ms per minute",
            speed,
            Callback::new(move |_| game.write().cycle_speed()),
        ),
        (
            "Dice breakdown".to_string(),
            "Hidden = pure narrative · Pools only = pools and TN · Full breakdown = every modifier",
            dice,
            Callback::new(move |_| game.write().cycle_dice()),
        ),
        (
            if confirm_reset {
                "Click again to wipe career data".to_string()
            } else {
                "Reset career data".to_string()
            },
            "Deletes the saved run, achievements and career record",
            if confirm_reset { "CONFIRM" } else { "reset" }.to_string(),
            Callback::new(move |_| game.write().toggle_reset()),
        ),
    ];

    rsx! {
        div { class: "rf-col", style: "max-width: 600px; gap: 14px",
            span { class: "rf-title", "⚙ Settings" }

            div { class: "rf-col", style: "gap: 9px",
                for (label , hint , value , pick) in rows {
                    {
                        let color = if value == "CONFIRM" { "var(--danger)" } else { "var(--amber)" };
                        rsx! {
                            button {
                                class: "rf-btn",
                                key: "{hint}",
                                r#type: "button",
                                onclick: move |_| pick.call(()),
                                span { class: "rf-col", style: "gap: 3px",
                                    span { style: "font-size: 13.5px; font-weight: 600", "{label}" }
                                    span { class: "rf-hint", "{hint}" }
                                }
                                span { style: "flex: 1" }
                                span { style: "font-size: 12px; font-weight: 600; color: {color}", "{value}" }
                            }
                        }
                    }
                }
            }

            button {
                class: "rf-outline",
                r#type: "button",
                style: "align-self: flex-start",
                onclick: move |_| game.write().leave_overlay(),
                "← back"
            }
        }
    }
}
