use dioxus::prelude::*;

use super::components::Dots;
use crate::engine::{position_parts, Game};
use football_roguelike::data_config::{
    point_cost_for_next_rank, AttributeType, SkillType, ATTRIBUTE_BASE_VALUE, MAX_STAT_CAP,
    SKILL_BASE_VALUE,
};
use football_roguelike::progression::UpgradeTarget;

/// Uma linha da ficha em edição.
#[derive(Clone, Copy, PartialEq)]
struct Row {
    target: UpgradeTarget,
    value: u8,
    base: u8,
}

impl Row {
    fn label(&self) -> String {
        match self.target {
            UpgradeTarget::Attribute(attr) => attr.to_string(),
            UpgradeTarget::Skill(skill) => skill.to_string(),
        }
    }
}

#[component]
pub fn StatsDraft() -> Element {
    let mut game = use_context::<Signal<Game>>();

    let Some((position_name, left, pool, attributes, skills)) = ({
        let game = game.read();
        game.draft.as_ref().map(|draft| {
            (
                draft
                    .position
                    .map(|p| position_parts(p).0)
                    .unwrap_or_default(),
                draft.left,
                draft.pool,
                draft.attributes,
                draft.skills,
            )
        })
    }) else {
        return rsx! {};
    };

    let attribute_rows: Vec<Row> = AttributeType::all()
        .iter()
        .map(|attr| Row {
            target: UpgradeTarget::Attribute(*attr),
            value: attributes.get(*attr),
            base: ATTRIBUTE_BASE_VALUE,
        })
        .collect();
    let skill_rows: Vec<Row> = SkillType::all()
        .iter()
        .map(|skill| Row {
            target: UpgradeTarget::Skill(*skill),
            value: skills.get(*skill),
            base: SKILL_BASE_VALUE,
        })
        .collect();

    let render = move |row: Row| {
        let cost = point_cost_for_next_rank(row.value, row.base);
        let can_increase = row.value < MAX_STAT_CAP && cost <= left;
        let can_decrease = row.value > row.base;
        let cost_label = if row.value >= MAX_STAT_CAP {
            "MAX".to_string()
        } else if cost == 1 {
            "+1 = 1 pt".to_string()
        } else {
            format!("+1 = {cost} pts")
        };
        let label = row.label();

        rsx! {
            div { class: "rf-stat-row", key: "{label}",
                span { class: "rf-stat-name", "{label}" }
                Dots { value: row.value }
                span { class: "rf-note", "{cost_label}" }
                span { style: "flex: 1" }
                button {
                    class: "rf-step",
                    r#type: "button",
                    disabled: !can_decrease,
                    "aria-label": "remove point from {label}",
                    onclick: move |_| game.write().bump(row.target, false),
                    "−"
                }
                button {
                    class: "rf-step",
                    r#type: "button",
                    disabled: !can_increase,
                    "aria-label": "add point to {label}",
                    onclick: move |_| game.write().bump(row.target, true),
                    "+"
                }
            }
        }
    };

    rsx! {
        div { class: "rf-col", style: "gap: 18px; max-width: 640px",
            div { style: "display: flex; flex-wrap: wrap; align-items: baseline; gap: 6px 14px",
                span { class: "rf-title", "Attributes & skills" }
                span { class: "rf-sub", "{position_name}" }
                span { style: "flex: 1 1 20px" }
                span { style: "font-size: 13px; font-weight: 600; color: var(--amber)",
                    "{left} / {pool} points left"
                }
            }

            div { class: "rf-note",
                "Diminishing returns: the Nth point in a stat costs N. Untrained skills (0) roll at +1 difficulty."
            }

            div {
                div { class: "rf-label", style: "margin-bottom: 4px", "ATTRIBUTES · BASE 1" }
                for row in attribute_rows {
                    {render(row)}
                }
            }

            div {
                div { class: "rf-label", style: "margin-bottom: 4px", "SKILLS · BASE 0" }
                for row in skill_rows {
                    {render(row)}
                }
            }

            div { style: "display: flex; flex-wrap: wrap; gap: 10px; align-items: center",
                button {
                    class: "rf-primary",
                    r#type: "button",
                    onclick: move |_| game.write().start_run(),
                    "SIGN CONTRACT & START →"
                }
                button {
                    class: "rf-outline",
                    r#type: "button",
                    onclick: move |_| game.write().reset_draft(),
                    "reset points"
                }
                button {
                    class: "rf-text-btn",
                    r#type: "button",
                    onclick: move |_| game.write().back_to_positions(),
                    "← change position"
                }
            }
        }
    }
}
