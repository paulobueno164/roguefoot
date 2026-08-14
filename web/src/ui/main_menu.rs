use dioxus::prelude::*;

use super::components::ListButton;
use crate::engine::{position_parts, Game, Screen};

#[component]
pub fn MainMenu() -> Element {
    let mut game = use_context::<Signal<Game>>();

    let (save_line, has_save, starting_pool, unlocked, total, speed, dice) = {
        let game = game.read();
        let save_line = game.run.as_ref().map(|run| {
            let season = &run.save.season_state;
            let average = if season.player_ratings_history.is_empty() {
                "—".to_string()
            } else {
                format!("{:.1}", season.average_rating())
            };
            format!(
                "{} · match {}/{} · {} pts · avg {}",
                position_parts(run.save.position).0,
                season.current_match_day + 1,
                game.config.matches_per_season,
                season.team_points,
                average
            )
        });
        (
            save_line,
            game.has_save(),
            game.starting_pool(),
            game.unlocked_count(),
            game.catalog.achievements.len(),
            game.settings.speed.to_string(),
            game.settings.dice.label().to_string(),
        )
    };

    // A ordem tem que bater com Game::hotkey_number para a tecla certa cair na
    // opção certa.
    let mut items: Vec<(String, String, Callback<()>)> = Vec::new();
    if let Some(line) = &save_line {
        items.push((
            "Continue campaign".to_string(),
            line.clone(),
            Callback::new(move |_| game.write().enter_hub()),
        ));
    }
    items.push((
        if has_save {
            "Start new campaign".to_string()
        } else {
            "New campaign".to_string()
        },
        format!("Draft a footballer · {starting_pool} creation points"),
        Callback::new(move |_| game.write().new_run()),
    ));
    items.push((
        "Trophy room".to_string(),
        format!("{unlocked} of {total} achievements unlocked"),
        Callback::new(move |_| game.write().open_trophy(Screen::Menu)),
    ));
    items.push((
        "Settings".to_string(),
        format!("Speed {speed} · dice {dice}"),
        Callback::new(move |_| game.write().open_settings(Screen::Menu)),
    ));

    rsx! {
        div { class: "rf-col", style: "gap: 20px; max-width: 620px",
            div { style: "font-size: 12.5px; line-height: 1.7; color: var(--text-dim)",
                "Create a footballer, survive five fixtures, hit 10 points and win promotion."
                br {}
                "Contested d10 pools decide every choice."
                span { class: "rf-cursor", "▌" }
            }

            if let Some(line) = save_line {
                div { class: "rf-save-card",
                    div { class: "rf-label", style: "color: var(--green); margin-bottom: 5px",
                        "SAVED RUN FOUND"
                    }
                    div { style: "font-size: 13px; color: oklch(0.88 0.01 140)", "{line}" }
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

            div { style: "font-size: 11px; color: oklch(0.50 0.012 145)",
                "Number keys work everywhere · Enter confirms"
            }
        }
    }
}
