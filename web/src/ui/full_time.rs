use dioxus::prelude::*;

use crate::engine::Game;

#[component]
pub fn FullTime() -> Element {
    let mut game = use_context::<Signal<Game>>();

    let Some(summary) = game.read().full_time.clone() else {
        return rsx! {};
    };

    let result_color = match summary.letter {
        'W' => "var(--green)",
        'D' => "var(--amber)",
        _ => "var(--danger)",
    };
    let metrics = [
        ("MATCH RATING", format!("{:.1}", summary.rating), ""),
        ("XP EARNED", format!("+{}", summary.xp), "var(--amber)"),
        ("LEAGUE POINTS", format!("+{}", summary.points), ""),
    ];

    rsx! {
        div { class: "rf-col", style: "max-width: 560px; gap: 16px",
            div { class: "rf-ft-card",
                div { class: "rf-label", style: "margin-bottom: 10px", "FULL TIME" }
                div { class: "rf-ft-score", style: "margin-bottom: 6px",
                    "{summary.us} – {summary.them}"
                }
                div { style: "font-size: 14px; font-weight: 600; color: {result_color}",
                    "{summary.headline}"
                }
                div { class: "rf-divider", style: "display: flex; flex-wrap: wrap; gap: 18px",
                    for (label , value , color) in metrics {
                        div { class: "rf-col", key: "{label}", style: "gap: 3px",
                            span { class: "rf-metric-label", "{label}" }
                            span { class: "rf-metric-value", style: "color: {color}", "{value}" }
                        }
                    }
                }
            }

            for achievement in summary.unlocks {
                div { class: "rf-unlock-card", key: "{achievement.id}",
                    div { class: "rf-unlock-title",
                        "🏆 ACHIEVEMENT UNLOCKED · {achievement.name}"
                    }
                    div { class: "rf-unlock-desc", "{achievement.description}" }
                }
            }

            button {
                class: "rf-primary rf-sm",
                r#type: "button",
                style: "align-self: flex-start; font-size: 13px; padding: 11px 18px",
                onclick: move |_| game.write().enter_hub(),
                "CONTINUE →"
            }
        }
    }
}
