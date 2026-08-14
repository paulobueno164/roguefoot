use dioxus::prelude::*;

use crate::engine::{Game, SeasonEndKind};

#[component]
pub fn SeasonEnd() -> Element {
    let mut game = use_context::<Signal<Game>>();

    let Some(summary) = game.read().season_end.clone() else {
        return rsx! {};
    };

    let accent = match summary.kind {
        SeasonEndKind::Promoted => "var(--green)",
        SeasonEndKind::Fired => "var(--danger)",
        SeasonEndKind::Missed => "var(--amber)",
    };

    rsx! {
        div { class: "rf-col", style: "max-width: 580px; gap: 16px",
            div { style: "border: 1px solid {accent}; background: oklch(0.195 0.013 150); padding: 18px",
                div { style: "font-size: 19px; font-weight: 700; color: {accent}", "{summary.title}" }
                div { style: "font-size: 13.5px; line-height: 1.65; color: oklch(0.86 0.012 140); margin-top: 8px; text-wrap: pretty",
                    "{summary.body}"
                }
                div { class: "rf-divider", style: "display: flex; flex-wrap: wrap; gap: 16px",
                    for (label , value) in summary.stats {
                        div { class: "rf-col", key: "{label}", style: "gap: 3px",
                            span { class: "rf-metric-label", "{label}" }
                            span { style: "font-size: 15px; font-weight: 600", "{value}" }
                        }
                    }
                }
            }

            div { style: "display: flex; gap: 10px; flex-wrap: wrap",
                button {
                    class: "rf-primary rf-sm",
                    r#type: "button",
                    style: "font-size: 13px; padding: 11px 18px",
                    onclick: move |_| game.write().new_run(),
                    "NEW CAMPAIGN"
                }
                button {
                    class: "rf-outline",
                    r#type: "button",
                    style: "font-size: 12.5px; padding: 11px 16px",
                    onclick: move |_| game.write().go_menu(),
                    "main menu"
                }
            }
        }
    }
}
