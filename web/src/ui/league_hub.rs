use dioxus::prelude::*;

use super::components::{Dots, ListButton};
use crate::engine::{position_parts, Game, MatchResult, Screen};
use football_roguelike::data_config::{AttributeType, SkillType};

#[component]
pub fn LeagueHub() -> Element {
    let mut game = use_context::<Signal<Game>>();

    let snapshot = {
        let game = game.read();
        game.run.as_ref().map(|run| {
            let season = &run.save.season_state;
            (
                position_parts(run.save.position).0,
                season.current_match_day,
                season.team_points,
                season.team_wins,
                season.team_draws,
                season.team_losses,
                season.average_rating(),
                season.player_ratings_history.len(),
                run.save.experience.current_xp,
                run.results.clone(),
                run.save.attributes,
                run.save.skills,
            )
        })
    };
    let Some((
        position_name,
        played,
        points,
        wins,
        draws,
        losses,
        average,
        rated,
        xp,
        results,
        attributes,
        skills,
    )) = snapshot
    else {
        return rsx! {};
    };

    let (target, per_season, unlocked, total, speed, dice) = {
        let game = game.read();
        (
            game.config.promotion_point_target,
            game.config.matches_per_season,
            game.unlocked_count(),
            game.catalog.achievements.len(),
            game.settings.speed.to_string(),
            game.settings.dice.label().to_string(),
        )
    };

    let average_label = if rated == 0 {
        "—".to_string()
    } else {
        format!("{average:.1}")
    };
    // Abaixo de 5.6 a demissão fica ao alcance de uma partida ruim.
    let average_color = if played > 0 && average < 5.6 {
        "oklch(0.66 0.18 25)"
    } else {
        ""
    };

    let items: Vec<(String, String, Callback<()>)> = vec![
        (
            format!("Play match {}", played + 1),
            "90 minutes · 5 decision points".to_string(),
            Callback::new(move |_| game.write().play()),
        ),
        (
            "Training ground".to_string(),
            format!("{xp} XP available"),
            Callback::new(move |_| game.write().open_training()),
        ),
        (
            "Trophy room".to_string(),
            format!("{unlocked} of {total} achievements unlocked"),
            Callback::new(move |_| game.write().open_trophy(Screen::Hub)),
        ),
        (
            "Settings".to_string(),
            format!("Speed {speed} · dice {dice}"),
            Callback::new(move |_| game.write().open_settings(Screen::Hub)),
        ),
        (
            "Save & return to main menu".to_string(),
            "Progress is saved automatically".to_string(),
            Callback::new(move |_| game.write().go_menu()),
        ),
    ];

    let metrics = [
        ("POINTS", format!("{points} / {target}"), "var(--green)"),
        ("RECORD", format!("{wins}W {draws}D {losses}L"), ""),
        ("AVG RATING", average_label, average_color),
        ("XP", xp.to_string(), "var(--amber)"),
    ];

    let sheet: Vec<(String, u8)> = AttributeType::all()
        .iter()
        .map(|attr| (attr.to_string(), attributes.get(*attr)))
        .chain(
            SkillType::all()
                .iter()
                .map(|skill| (skill.to_string(), skills.get(*skill))),
        )
        .collect();

    rsx! {
        div { style: "display: flex; flex-wrap: wrap; gap: 20px; align-items: flex-start",
            div { class: "rf-col", style: "flex: 1 1 380px; min-width: 290px; gap: 18px",
                div {
                    div { class: "rf-title", style: "margin-bottom: 3px",
                        "League hub · match {played + 1} of {per_season}"
                    }
                    div { class: "rf-sub",
                        "{position_name} · reach {target} points to win promotion, keep your average above 5.0 to keep the job."
                    }
                }
                div { class: "rf-col", style: "gap: 9px",
                    for (index , (label , sub , pick)) in items.into_iter().enumerate() {
                        ListButton {
                            key: "{label}",
                            index,
                            label,
                            sub,
                            onpick: move |_| pick.call(()),
                        }
                    }
                }
            }

            div { class: "rf-col", style: "flex: 1 1 260px; min-width: 250px; gap: 14px",
                div { class: "rf-card",
                    div { class: "rf-label", style: "margin-bottom: 10px", "CAMPAIGN" }
                    div { style: "display: grid; grid-template-columns: 1fr 1fr; gap: 12px 10px",
                        for (label , value , color) in metrics {
                            div { class: "rf-col", key: "{label}", style: "gap: 3px",
                                span { class: "rf-metric-label", "{label}" }
                                span { class: "rf-metric-value", style: "color: {color}", "{value}" }
                            }
                        }
                    }
                    div { style: "display: flex; gap: 6px; margin-top: 14px",
                        for slot in 0..per_season as usize {
                            {
                                let result = results.get(slot).copied();
                                rsx! {
                                    Pip { key: "{slot}", result }
                                }
                            }
                        }
                    }
                }

                div { class: "rf-card",
                    div { class: "rf-label", style: "margin-bottom: 10px", "SQUAD SHEET" }
                    for (label , value) in sheet {
                        div {
                            key: "{label}",
                            style: "display: flex; align-items: center; gap: 8px; padding: 3px 0",
                            span { style: "width: 88px; font-size: 11.5px; color: oklch(0.68 0.012 145); flex: none",
                                "{label}"
                            }
                            Dots { value, size: 13.0 }
                        }
                    }
                }
            }
        }
    }
}

/// Quadradinho do calendário: vazio até a partida ser jogada.
#[component]
fn Pip(result: Option<MatchResult>) -> Element {
    let (class, text, title) = match result {
        Some(result) => {
            let class = match result.letter {
                'W' => "rf-pip rf-w",
                'D' => "rf-pip rf-d",
                _ => "rf-pip rf-l",
            };
            (
                class,
                result.letter.to_string(),
                format!(
                    "{}–{} · rating {:.1}",
                    result.us, result.them, result.rating
                ),
            )
        }
        None => ("rf-pip", "·".to_string(), String::new()),
    };

    rsx! {
        span { class, title, "{text}" }
    }
}
