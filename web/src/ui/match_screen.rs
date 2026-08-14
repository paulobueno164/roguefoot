use dioxus::prelude::*;

use crate::engine::{tier_tone, FeedLine, Game, Resolution};
use football_roguelike::match_director::{momentum_preamble, OpportunityAction};

const FEED_ID: &str = "rf-live-feed";

#[component]
pub fn MatchScreen() -> Element {
    let mut game = use_context::<Signal<Game>>();

    let snapshot = {
        let game = game.read();
        game.match_rt.as_ref().map(|rt| {
            (
                rt.state.current_minute,
                rt.state.player_team_score,
                rt.state.opponent_team_score,
                rt.state.player_match_rating,
                rt.state.bonus_player_dice_next,
                rt.state.last_outcome_tier,
                rt.state.is_active,
                rt.opportunity.clone(),
                rt.feed.clone(),
            )
        })
    };
    let Some((minute, us, them, rating, momentum, last_tier, active, opportunity, feed)) = snapshot
    else {
        return rsx! {};
    };

    let (result, speed, shows_pools, shows_rolls, wod_tn, perception) = {
        let game = game.read();
        (
            game.result.clone(),
            game.settings.speed.to_string(),
            game.settings.dice.shows_pools(),
            game.settings.dice.shows_rolls(),
            game.config.wod_target_number,
            game.perception(),
        )
    };

    // Auto-scroll: scrollTop, nunca scrollIntoView — mexer no scroll da página
    // arrastaria o placar para fora da tela.
    let feed_len = feed.len();
    use_effect(move || {
        let _ = feed_len;
        if let Some(element) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(FEED_ID))
        {
            element.set_scroll_top(element.scroll_height());
        }
    });

    let (momentum_label, momentum_color) = match momentum {
        m if m > 0 => ("+1 die", "var(--green)"),
        m if m < 0 => ("−1 die", "oklch(0.66 0.18 25)"),
        _ => ("level", "var(--text-dim)"),
    };

    rsx! {
        div { style: "display: flex; flex-wrap: wrap; gap: 18px; align-items: flex-start",
            div { class: "rf-col", style: "flex: 1 1 440px; min-width: 290px; gap: 14px",
                div { class: "rf-scoreboard",
                    span { class: "rf-clock", "{minute:02}'" }
                    span { class: "rf-score", "{us} – {them}" }
                    div { class: "rf-col", style: "gap: 1px",
                        span { class: "rf-mini-label", "RATING" }
                        span { class: "rf-mini-value", "{rating:.1}" }
                    }
                    div { class: "rf-col", style: "gap: 1px",
                        span { class: "rf-mini-label", "MOMENTUM" }
                        span { class: "rf-mini-value", style: "color: {momentum_color}",
                            "{momentum_label}"
                        }
                    }
                    span { style: "flex: 1" }
                    button {
                        class: "rf-speed-btn",
                        r#type: "button",
                        onclick: move |_| game.write().cycle_speed(),
                        "SPEED · {speed}"
                    }
                }

                if let (Some(opportunity), None) = (opportunity.as_ref(), result.as_ref()) {
                    {
                        let badge = if opportunity.is_chain_step {
                            format!("CHAINED SEQUENCE · STEP {}", opportunity.chain_step_index)
                        } else {
                            format!("MINUTE {minute} · OPPORTUNITY")
                        };
                        let (lead_title, lead_text) = match (
                            opportunity.simulated_leadup.as_ref(),
                            opportunity.context_preamble.as_ref(),
                        ) {
                            (Some(leadup), _) => (leadup.title.clone(), leadup.narrative.clone()),
                            (None, Some(preamble)) => ("SEQUENCE".to_string(), preamble.clone()),
                            (None, None) => (
                                "MOMENTUM".to_string(),
                                last_tier.map(momentum_preamble).unwrap_or_default().to_string(),
                            ),
                        };
                        let visible = game.read().visible_actions();
                        let locked = game.read().locked_actions();
                        let title = opportunity.title.clone();
                        let description = opportunity.description.clone();
                        rsx! {
                            div { class: "rf-opp-card rf-in",
                                div { style: "display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin-bottom: 11px",
                                    span { class: "rf-opp-badge", "{badge}" }
                                    span { style: "font-size: 15px; font-weight: 700", "{title}" }
                                }

                                if !lead_text.is_empty() {
                                    div { class: "rf-lead-title", style: "margin-bottom: 5px",
                                        "⚡ MATCH LEAD-UP · {lead_title}"
                                    }
                                    div { class: "rf-lead-text", style: "margin-bottom: 10px", "{lead_text}" }
                                }

                                div { class: "rf-opp-desc", style: "margin-bottom: 16px", "{description}" }

                                div { style: "font-size: 10px; letter-spacing: 0.14em; color: oklch(0.58 0.012 145); margin-bottom: 8px",
                                    "CHOOSE YOUR ACTION"
                                }

                                div { class: "rf-col", style: "gap: 8px",
                                    for (slot , (action_index , action)) in visible.into_iter().enumerate() {
                                        ActionButton {
                                            key: "{action_index}",
                                            slot,
                                            action_index,
                                            action,
                                            momentum,
                                            shows_pools,
                                            shows_rolls,
                                        }
                                    }
                                    for (i , action) in locked.into_iter().enumerate() {
                                        div { class: "rf-locked", key: "locked-{i}",
                                            "🔒 Hidden tactical action — requires Vision + Positioning ≥ {action.min_perception} (you have {perception})"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                if let Some(result) = result {
                    ResultCard { result, shows_pools, shows_rolls, wod_tn }
                } else if opportunity.is_none() && active {
                    div { class: "rf-waiting",
                        "The match is flowing. Next decision incoming"
                        span { style: "animation: rfBlink 1s steps(1) infinite", "…" }
                    }
                }
            }

            div { class: "rf-feed-shell",
                div { class: "rf-feed-header", "LIVE FEED" }
                div { class: "rf-feed", id: FEED_ID,
                    for line in feed {
                        FeedRow { key: "{line.key}", line }
                    }
                }
            }
        }
    }
}

#[component]
fn FeedRow(line: FeedLine) -> Element {
    rsx! {
        div { class: "rf-feed-row",
            span { class: "rf-feed-min", "{line.minute}" }
            span { class: line.kind.css(), "{line.text}" }
        }
    }
}

/// Uma opção da oportunidade, com a matemática dos dados no detalhe escolhido.
#[component]
fn ActionButton(
    slot: usize,
    action_index: usize,
    action: OpportunityAction,
    momentum: i8,
    shows_pools: bool,
    shows_rolls: bool,
) -> Element {
    let mut game = use_context::<Signal<Game>>();
    let math = game.read().math_for(&action);

    let mut meta = format!(
        "{} {} + {} {}",
        action.attribute, math.attr_val, action.skill, math.skill_val
    );
    if shows_pools {
        meta.push_str(&format!(
            " · {}d vs {}d · TN {}+",
            math.player_pool, math.npc_pool, math.target_number
        ));
    }
    if shows_rolls {
        if action.outcome_tier_shift != 0 {
            meta.push_str(&format!(
                " · tier shift {}{}",
                if action.outcome_tier_shift > 0 { "+" } else { "" },
                action.outcome_tier_shift
            ));
        }
        if momentum != 0 {
            meta.push_str(&format!(
                " · momentum {}",
                if momentum > 0 { "+1" } else { "−1" }
            ));
        }
        if math.skill_val == 0 {
            meta.push_str(" · untrained +1 diff");
        }
        if let Some(tag) = &action.situational_modifier_tag {
            meta.push_str(&format!(" · {tag}"));
        }
    }

    let color = if action.tactical_tag.is_some() {
        "var(--amber)"
    } else {
        "var(--text)"
    };
    let text = match &action.tactical_tag {
        Some(tag) => format!("{tag} {}", action.text),
        None => action.text.clone(),
    };

    rsx! {
        button {
            class: "rf-btn",
            r#type: "button",
            onclick: move |_| game.write().choose(action_index),
            span { class: "rf-key", "{slot + 1}" }
            span { class: "rf-col", style: "gap: 3px",
                span { style: "font-size: 13.5px; font-weight: 600; color: {color}", "{text}" }
                span { class: "rf-action-meta", "{meta}" }
            }
        }
    }
}

/// Cartão de resultado da jogada, com os dados abertos.
#[component]
fn ResultCard(
    result: Resolution,
    shows_pools: bool,
    shows_rolls: bool,
    wod_tn: u8,
) -> Element {
    let mut game = use_context::<Signal<Game>>();
    let accent = tier_tone(result.tier);
    let impact = result.tier.rating_impact();
    let label = result.tier.display_name();
    let next_label = if result.next_step.is_some() {
        "NEXT PHASE →"
    } else {
        "RESUME MATCH →"
    };

    let net_line = {
        let net = if result.net > 0 {
            format!("+{}", result.net)
        } else {
            result.net.to_string()
        };
        let shift = if result.tier_shift != 0 {
            let effective = if result.effective_net > 0 {
                format!("+{}", result.effective_net)
            } else {
                result.effective_net.to_string()
            };
            format!(
                " · tier shift {}{} → effective {}",
                if result.tier_shift > 0 { "+" } else { "" },
                result.tier_shift,
                effective
            )
        } else {
            String::new()
        };
        format!("Net {net}{shift} → {label}")
    };

    let player_line = format!(
        "{} success{} · {}d at TN {}+",
        result.player_successes,
        if result.player_successes == 1 { "" } else { "es" },
        result.math.player_pool,
        result.math.target_number
    );
    let npc_line = format!(
        "{} success{} · {}d at TN {}+",
        result.npc_successes,
        if result.npc_successes == 1 { "" } else { "es" },
        result.math.npc_pool,
        wod_tn
    );

    rsx! {
        div {
            class: "rf-in",
            style: "border: 1px solid {accent}; background: oklch(0.195 0.012 150); padding: 16px",
            div { style: "display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin-bottom: 11px",
                span { style: "font-size: 10px; letter-spacing: 0.12em; font-weight: 700; padding: 3px 7px; background: {accent}; color: oklch(0.18 0.02 150)",
                    "{label}"
                }
                span { style: "font-size: 11.5px; color: var(--text-dim)", "minute {result.minute}" }
            }

            div { style: "font-size: 14px; line-height: 1.6; font-weight: 600; text-wrap: pretty; color: {accent}",
                "{result.message}"
            }

            if shows_pools {
                div { class: "rf-col rf-res-divider", style: "gap: 7px",
                    DiceRow {
                        label: "YOU",
                        rolls: result.player_rolls.clone(),
                        target_number: result.math.target_number,
                        mine: true,
                        line: player_line,
                    }
                    DiceRow {
                        label: "OPPONENT",
                        rolls: result.npc_rolls.clone(),
                        target_number: wod_tn,
                        mine: false,
                        line: npc_line,
                    }
                    div { style: "font-size: 11.5px; color: oklch(0.70 0.012 145)", "{net_line}" }
                }
            }

            div { style: "display: flex; align-items: center; gap: 14px; flex-wrap: wrap; margin-top: 14px; padding-top: 12px; border-top: 1px solid oklch(0.30 0.014 150)",
                span { style: "font-size: 12px; color: oklch(0.74 0.012 145)",
                    "Rating {result.old_rating:.1} → {result.rating:.1} ({impact:+.1})"
                }
                span { style: "font-size: 12px; color: oklch(0.74 0.012 145)",
                    "Score {result.us} – {result.them}"
                }
                span { style: "flex: 1 1 10px" }
                button {
                    class: "rf-primary rf-sm",
                    r#type: "button",
                    onclick: move |_| game.write().advance(),
                    "{next_label}"
                }
            }
        }
    }
}

/// Os dados de um lado da disputa, com os acertos destacados.
#[component]
fn DiceRow(
    label: String,
    rolls: Vec<u8>,
    target_number: u8,
    mine: bool,
    line: String,
) -> Element {
    rsx! {
        div { style: "display: flex; align-items: center; gap: 8px; flex-wrap: wrap",
            span { style: "font-size: 10px; letter-spacing: 0.1em; color: oklch(0.58 0.012 145); width: 56px; flex: none",
                "{label}"
            }
            for (i , value) in rolls.into_iter().enumerate() {
                {
                    let style = if value < target_number {
                        String::new()
                    } else if mine {
                        "border-color: oklch(0.60 0.13 148); color: oklch(0.82 0.15 148); background: oklch(0.24 0.04 148)"
                            .to_string()
                    } else {
                        "border-color: oklch(0.55 0.15 25); color: oklch(0.74 0.17 25); background: oklch(0.24 0.05 25)"
                            .to_string()
                    };
                    rsx! {
                        span { class: "rf-die", key: "{i}", style, "{value}" }
                    }
                }
            }
            span { class: "rf-res-line", "{line}" }
        }
    }
}
