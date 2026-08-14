use dioxus::prelude::*;

use super::components::Dots;
use crate::engine::Game;
use football_roguelike::data_config::{
    xp_cost_for_stat, AttributeType, SkillType, MAX_STAT_CAP,
};
use football_roguelike::progression::UpgradeTarget;

#[component]
pub fn Training() -> Element {
    let mut game = use_context::<Signal<Game>>();

    let snapshot = {
        let game = game.read();
        game.run.as_ref().map(|run| {
            (
                run.save.experience.current_xp,
                run.save.attributes,
                run.save.skills,
                game.config.cost_attribute_upgrade,
                game.config.cost_skill_upgrade,
                game.training_message.clone(),
            )
        })
    };
    let Some((xp, attributes, skills, attribute_cost, skill_cost, message)) = snapshot else {
        return rsx! {};
    };

    // (alvo, rótulo, valor atual, custo base do XP)
    let rows: Vec<(UpgradeTarget, String, u8, u16)> = AttributeType::all()
        .iter()
        .map(|attr| {
            (
                UpgradeTarget::Attribute(*attr),
                attr.to_string(),
                attributes.get(*attr),
                attribute_cost,
            )
        })
        .chain(SkillType::all().iter().map(|skill| {
            (
                UpgradeTarget::Skill(*skill),
                skill.to_string(),
                skills.get(*skill),
                skill_cost,
            )
        }))
        .collect();

    let message_text = message.map(|(_, text)| text).unwrap_or_default();

    rsx! {
        div { class: "rf-col", style: "gap: 16px; max-width: 640px",
            div { style: "display: flex; flex-wrap: wrap; align-items: baseline; gap: 6px 14px",
                span { class: "rf-title", "Training ground" }
                span { style: "flex: 1 1 20px" }
                span { style: "font-size: 13px; font-weight: 600; color: var(--amber)",
                    "{xp} XP available"
                }
            }

            div { class: "rf-note",
                "XP cost scales per rank: attributes {attribute_cost} × target level, skills {skill_cost} × target level."
            }

            for (target , label , value , base_cost) in rows {
                {
                    let cost = xp_cost_for_stat(value + 1, base_cost);
                    let maxed = value >= MAX_STAT_CAP;
                    let affordable = !maxed && xp >= cost;
                    let button_label = if maxed { "MAX".to_string() } else { format!("+1 · {cost} XP") };
                    rsx! {
                        div { class: "rf-stat-row", key: "{label}",
                            span { class: "rf-stat-name", "{label}" }
                            Dots { value }
                            span { style: "flex: 1" }
                            button {
                                class: "rf-train-btn",
                                r#type: "button",
                                disabled: !affordable,
                                onclick: move |_| game.write().train(target),
                                "{button_label}"
                            }
                        }
                    }
                }
            }

            div { style: "font-size: 12px; color: oklch(0.66 0.012 145); min-height: 18px",
                "{message_text}"
            }

            button {
                class: "rf-outline",
                r#type: "button",
                style: "align-self: flex-start",
                onclick: move |_| game.write().enter_hub(),
                "← league hub"
            }
        }
    }
}
