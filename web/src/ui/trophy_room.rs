use dioxus::prelude::*;

use crate::engine::Game;

#[component]
pub fn TrophyRoom() -> Element {
    let mut game = use_context::<Signal<Game>>();

    let (achievements, unlocked_count, total, bonus, runs, promotions, matches) = {
        let game = game.read();
        let achievements: Vec<_> = game
            .catalog
            .achievements
            .iter()
            .map(|a| (a.clone(), game.meta.is_unlocked(&a.id)))
            .collect();
        (
            achievements,
            game.unlocked_count(),
            game.catalog.achievements.len(),
            game.bonus_points(),
            game.meta.career_runs_started,
            game.meta.career_seasons_won,
            game.meta.career_matches_played,
        )
    };

    rsx! {
        div { class: "rf-col", style: "max-width: 640px; gap: 14px",
            div { style: "display: flex; flex-wrap: wrap; align-items: baseline; gap: 6px 14px",
                span { class: "rf-title", "🏆 Trophy room" }
                span { style: "flex: 1 1 20px" }
                span { style: "font-size: 12px; color: var(--amber)",
                    "{unlocked_count} / {total} unlocked · +{bonus} bonus creation points"
                }
            }

            div { class: "rf-note",
                "{runs} runs started · {promotions} promotions · {matches} matches played"
            }

            div { class: "rf-col", style: "gap: 9px",
                for (achievement , unlocked) in achievements {
                    {
                        let hidden = !unlocked && achievement.is_secret;
                        let card_class = if unlocked { "rf-ach-card rf-on" } else { "rf-ach-card" };
                        let (tag, tag_class) = if unlocked {
                            ("UNLOCKED", "rf-tag rf-unlocked")
                        } else if hidden {
                            ("SECRET", "rf-tag rf-secret")
                        } else {
                            ("LOCKED", "rf-tag")
                        };
                        let name = if hidden { "???".to_string() } else { achievement.name.clone() };
                        let description = if hidden {
                            "Conditions for this achievement remain shrouded in mystery...".to_string()
                        } else {
                            achievement.description.clone()
                        };
                        let active = if unlocked { " active" } else { "" };
                        rsx! {
                            div { class: card_class, key: "{achievement.id}",
                                div { style: "display: flex; align-items: baseline; gap: 9px; flex-wrap: wrap",
                                    span { class: tag_class, "{tag}" }
                                    span { style: "font-size: 13px; font-weight: 600", "{name}" }
                                    span { style: "flex: 1 1 10px" }
                                    span { style: "font-size: 11.5px; color: var(--amber)",
                                        "+{achievement.bonus_creation_points} pts{active}"
                                    }
                                }
                                div { style: "font-size: 11.5px; color: var(--text-dim); margin-top: 4px",
                                    "{description}"
                                }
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
