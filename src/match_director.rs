use bevy::prelude::*;
use rand::seq::SliceRandom;
use rand::Rng;
use std::time::Duration;

use crate::data_config::{
    AttributeType, GameConfig, OutcomeTier, Player, PlayerPosition, SkillType, Skills,
};
use crate::match_state::MatchState;

/// An actionable tactical choice within a football scenario opportunity.
#[derive(Debug, Clone, PartialEq)]
pub struct OpportunityAction {
    pub text: String,
    pub attribute: AttributeType,
    pub skill: SkillType,
    /// Modifier added to NPC dice pool (e.g. +1 for high-risk special plays)
    pub npc_pool_modifier: i8,
    /// Modifier added to Player dice pool (e.g. -1 penalty or +1 advantage)
    pub player_dice_modifier: i8,
    /// Modifier to Player Target Number (e.g. -1 for easier 7+ success, +1 for harder 9+)
    pub player_target_number_modifier: i8,
    /// Outcome Tier shift (e.g. +1 lowers threshold for Solid and Critical Success)
    pub outcome_tier_shift: i8,
    /// Situational description of why this action is modified by lead-up simulation
    pub situational_modifier_tag: Option<String>,
    /// Whether this action is initially hidden behind a tactical perception test (Vision + Positioning)
    pub is_hidden: bool,
    /// Minimum combined perception (Vision + Positioning) needed to uncover this tactical option
    pub min_perception: u8,
    /// Optional narrative flavor tag (e.g. "[TACTICAL VISION]")
    pub tactical_tag: Option<String>,
    /// Narrative messages for different success tiers
    pub success_msg: String,
    pub critical_success_msg: Option<String>,
    pub minor_success_msg: Option<String>,
    /// Narrative messages for different failure tiers
    pub fail_msg: String,
    pub critical_fail_msg: Option<String>,
    pub minor_fail_msg: Option<String>,
    /// Chained next opportunity step upon solid/minor success (if any)
    pub next_step: Option<Box<Opportunity>>,
    /// Chained special next opportunity step upon critical success (if any)
    pub critical_next_step: Option<Box<Opportunity>>,
}

impl OpportunityAction {
    pub fn is_unlocked(&self, player_perception: u8) -> bool {
        !self.is_hidden || player_perception >= self.min_perception
    }

    pub fn get_success_message(&self, tier: OutcomeTier) -> &str {
        match tier {
            OutcomeTier::CriticalSuccess => self
                .critical_success_msg
                .as_deref()
                .unwrap_or(&self.success_msg),
            OutcomeTier::MinorSuccess => self
                .minor_success_msg
                .as_deref()
                .unwrap_or(&self.success_msg),
            _ => &self.success_msg,
        }
    }

    pub fn get_fail_message(&self, tier: OutcomeTier) -> &str {
        match tier {
            OutcomeTier::CriticalFailure => self
                .critical_fail_msg
                .as_deref()
                .unwrap_or(&self.fail_msg),
            OutcomeTier::MinorFailure => self
                .minor_fail_msg
                .as_deref()
                .unwrap_or(&self.fail_msg),
            _ => &self.fail_msg,
        }
    }

    /// Computes the effective target number for the player's roll.
    /// If the player's skill in this action is 0, an untrained skill penalty (+1 difficulty) is applied.
    pub fn calculate_player_target_number(&self, base_wod_tn: u8, skill_val: u8) -> u8 {
        let untrained_penalty = if skill_val == 0 { 1 } else { 0 };
        (base_wod_tn as i8 + self.player_target_number_modifier + untrained_penalty).clamp(2, 10) as u8
    }

    /// Computes the player's total dice pool for the action (minimum 1 die).
    pub fn calculate_player_dice_pool(&self, attr_val: u8, skill_val: u8, bonus_dice: i8) -> u8 {
        (attr_val as i8 + skill_val as i8 + self.player_dice_modifier + bonus_dice).max(1) as u8
    }

    /// Computes the opposition dice pool for the action (minimum 1 die).
    pub fn calculate_npc_dice_pool(&self, baseline_npc_pool: u8) -> u8 {
        (baseline_npc_pool as i8 + self.npc_pool_modifier).max(1) as u8
    }
}

/// Represents situational adjustments made to an action based on the precursor simulation.
#[derive(Debug, Clone, PartialEq)]
pub struct PrecursorActionAdjustment {
    /// 0-indexed index of the action in the Opportunity
    pub action_index: usize,
    pub player_dice_delta: i8,
    pub npc_dice_delta: i8,
    pub target_number_delta: i8,
    pub tier_shift_delta: i8,
    pub reason_tag: String,
}

/// A simulated lead-up situation occurring right before the player's decision.
#[derive(Debug, Clone, PartialEq)]
pub struct PrecursorLeadup {
    pub id: String,
    pub title: String,
    pub narrative: String,
    pub action_adjustments: Vec<PrecursorActionAdjustment>,
}

impl PrecursorLeadup {
    pub fn new(
        id: &str,
        title: &str,
        narrative: &str,
        action_adjustments: Vec<PrecursorActionAdjustment>,
    ) -> Self {
        Self {
            id: id.to_string(),
            title: title.to_string(),
            narrative: narrative.to_string(),
            action_adjustments,
        }
    }
}

/// Struct representing a playable narrative scenario opportunity.
#[derive(Debug, Clone, PartialEq)]
pub struct Opportunity {
    pub id: String,
    pub title: String,
    pub description: String,
    /// Which positions can trigger this scenario (empty = all positions)
    pub allowed_positions: Vec<PlayerPosition>,
    pub baseline_npc_pool: u8,
    pub actions: Vec<OpportunityAction>,
    /// Optional narrative preamble describing previous events or sequence context
    pub context_preamble: Option<String>,
    /// Whether this opportunity is part of a chained sequence
    pub is_chain_step: bool,
    /// The step number in the chain (1-indexed)
    pub chain_step_index: u8,
    /// Minimum shooting skill required to trigger this scenario (e.g. for penalty taking)
    pub min_shooting: Option<u8>,
    /// List of possible precursor lead-up simulation states
    pub leadups: Vec<PrecursorLeadup>,
    /// The simulated leadup selected for this event instance (if any)
    pub simulated_leadup: Option<PrecursorLeadup>,
}

impl Opportunity {
    pub fn matches_position(&self, position: PlayerPosition) -> bool {
        self.allowed_positions.is_empty() || self.allowed_positions.contains(&position)
    }

    pub fn matches_player(&self, position: PlayerPosition, skills: &Skills) -> bool {
        if !self.matches_position(position) {
            return false;
        }
        if let Some(min_s) = self.min_shooting {
            if skills.shooting < min_s {
                return false;
            }
        }
        true
    }

    pub fn formatted_description(&self, last_outcome: Option<OutcomeTier>) -> String {
        let mut text = String::new();
        if let Some(ref leadup) = self.simulated_leadup {
            text.push_str(&format!("⚡ [MATCH LEAD-UP: {}]\n{}\n", leadup.title, leadup.narrative));
        } else if let Some(ref preamble) = self.context_preamble {
            text.push_str(preamble);
            text.push('\n');
        } else if let Some(tier) = last_outcome {
            text.push_str(momentum_preamble(tier));
            text.push('\n');
        }
        text.push_str(&self.description);
        text
    }
}

/// Narrative bridge shown before an opportunity when the previous action set the
/// tone and there is no lead-up or scripted preamble to show instead.
pub fn momentum_preamble(tier: OutcomeTier) -> &'static str {
    match tier {
        OutcomeTier::CriticalSuccess => "⚡ [MOMENTUM HIGH] Riding the high from your last brilliant play, your team surges forward with confidence!",
        OutcomeTier::SolidSuccess => "👟 [IN POSSESSION] Building on solid play from your previous move, your team dictates the pace.",
        OutcomeTier::MinorSuccess => "⚠️ [UNDER PRESSURE] Scrambling under heavy duress following the last contested touch...",
        OutcomeTier::MinorFailure => "🔄 [RECOVERY DUEL] Attempting to regain initiative after an incomplete sequence...",
        OutcomeTier::SolidFailure => "🛡️ [ON BACKFOOT] Under serious pressure after the opponent intercepted the previous play...",
        OutcomeTier::CriticalFailure => "🔥 [DANGER ZONE] Desperation sets in after a costly blunder as the opponent presses their advantage!",
    }
}

/// Simulates the precursor phase leading up to an opportunity, dynamically modifying action dice, difficulty, and tier shifts.
pub fn simulate_precursor_leadup<R: Rng + ?Sized>(rng: &mut R, opp: &mut Opportunity) {
    if opp.leadups.is_empty() {
        return;
    }

    let selected_leadup = opp.leadups.choose(rng).cloned();
    if let Some(leadup) = selected_leadup {
        for adj in &leadup.action_adjustments {
            if adj.action_index < opp.actions.len() {
                let action = &mut opp.actions[adj.action_index];
                action.player_dice_modifier += adj.player_dice_delta;
                action.npc_pool_modifier += adj.npc_dice_delta;
                action.player_target_number_modifier += adj.target_number_delta;
                action.outcome_tier_shift += adj.tier_shift_delta;
                action.situational_modifier_tag = Some(adj.reason_tag.clone());
            }
        }
        opp.simulated_leadup = Some(leadup);
    }
}

/// Catalog of pre-configured football scenarios.
#[derive(Resource, Debug, Clone)]
pub struct OpportunityCatalog {
    pub scenarios: Vec<Opportunity>,
}

impl Default for OpportunityCatalog {
    fn default() -> Self {
        Self {
            scenarios: build_default_scenarios(),
        }
    }
}

/// Builds the comprehensive scenario database for all positions, shared events, chains, and hidden actions.
/// In Division 4, opponent dice pools are set to 2-3 dice for approachable gameplay.
/// Every scenario includes at least 3-4 explicit actions and 1-2 hidden perception-based actions.
pub fn build_default_scenarios() -> Vec<Opportunity> {
    vec![
        // =========================================================================
        // DEFENDER SCENARIOS
        // =========================================================================
        Opportunity {
            id: "def_counter_stop".to_string(),
            title: "Opponent Counter-Attack".to_string(),
            description: "The opposing star striker receives a through-ball and sprints towards your penalty box.".to_string(),
            allowed_positions: vec![PlayerPosition::Defender],
            baseline_npc_pool: 3,
            context_preamble: None,
            is_chain_step: false,
            chain_step_index: 1,
            min_shooting: None,
            simulated_leadup: None,
            leadups: vec![
                PrecursorLeadup::new(
                    "heavy_touch",
                    "Attacker's Heavy First Touch",
                    "The striker tried to control the pass at full sprint, taking an awkward, heavy touch that bounces loose!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Heavy Touch (Prime for Tackle)".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Gives Attacker Time to Recover".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Neutral Lane".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Attacker Off-Balance".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Standard Line".to_string() },
                        PrecursorActionAdjustment { action_index: 5, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Loose Ball Vulnerability".to_string() },
                    ],
                ),
                PrecursorLeadup::new(
                    "pinpoint_pace",
                    "Pinpoint Through-Ball in Full Stride",
                    "The opposing midfielder delivered a laser-precise curved ball. The striker collects it in full stride at top velocity!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: -2, npc_dice_delta: 1, target_number_delta: 1, tier_shift_delta: -1, reason_tag: "Beaten on Pure Pace".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 0, reason_tag: "Channel Wide & Buy Time".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 0, reason_tag: "Cut Off Angle to Goal".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Hard to Catch".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Sprung Behind Offside Line".to_string() },
                        PrecursorActionAdjustment { action_index: 5, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Too Fast to Sneak In".to_string() },
                    ],
                ),
                PrecursorLeadup::new(
                    "scrappy_bobble",
                    "Scrappy Contested Deflection",
                    "A contested midfield tackle sent the ball skidding awkwardly into the channel, with both sides scrambling.",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Awkward Bounce".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Hold Ground".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Block Distance".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Shoulder Advantage in Traffic".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Chaotic Offside Line".to_string() },
                        PrecursorActionAdjustment { action_index: 5, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Blindside Ambush in Scramble".to_string() },
                    ],
                ),
            ],
            actions: vec![
                OpportunityAction {
                    text: "Crunching Slide Tackle".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Tackling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "CLEAN TACKLE! You slide in with authority, dispossessing the striker cleanly!".to_string(),
                    critical_success_msg: Some("MONSTER CHALLENGE! You dispossess the striker, win the ball cleanly, and immediately spot a counter-attack lane!".to_string()),
                    minor_success_msg: Some("SCRAPPY RECOVERY! You knock the ball out of play for a throw-in, averting the immediate danger.".to_string()),
                    fail_msg: "MISSED TACKLE! The striker skips over your sliding leg and carries the ball forward.".to_string(),
                    critical_fail_msg: Some("FOUL & DANGER! You mistime the tackle badly and bring the attacker down near the box!".to_string()),
                    minor_fail_msg: Some("DEFLECTED TOUCH! You get a toe to the ball but it ricochets into opponent possession.".to_string()),
                    next_step: None,
                    critical_next_step: Some(Box::new(Opportunity {
                        id: "def_counter_breakout".to_string(),
                        title: "Breakout Transition".to_string(),
                        description: "You won the ball cleanly! The opponent midfield is caught high up the pitch.".to_string(),
                        allowed_positions: vec![PlayerPosition::Defender],
                        baseline_npc_pool: 2,
                        context_preamble: Some("🔥 [CHAINED SEQUENCE - STEP 2: COUNTER ATTACK]".to_string()),
                        is_chain_step: true,
                        chain_step_index: 2,
                        min_shooting: None,
                        simulated_leadup: None,
                        leadups: vec![
                            PrecursorLeadup::new(
                                "open_flank",
                                "Disorganized Opponent Transition",
                                "Opponent fullbacks were caught high up the pitch, leaving acres of green grass on the wings!",
                                vec![
                                    PrecursorActionAdjustment { action_index: 0, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Unmarked Winger".to_string() },
                                    PrecursorActionAdjustment { action_index: 1, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 0, reason_tag: "Open Center Corridor".to_string() },
                                    PrecursorActionAdjustment { action_index: 2, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Safe Option".to_string() },
                                    PrecursorActionAdjustment { action_index: 3, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Flank Overload".to_string() },
                                    PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Backline Stranded".to_string() },
                                ],
                            ),
                        ],
                        actions: vec![
                            OpportunityAction {
                                text: "Diagonal Long Ball to Winger".to_string(),
                                attribute: AttributeType::Vision,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 1,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "PERFECT SWITCH! Your raking 50-yard diagonal pass hits the winger in stride!".to_string(),
                                critical_success_msg: Some("WORLD-CLASS VISION! A sensational pinpoint long pass completely dismantles the defense!".to_string()),
                                minor_success_msg: Some("COMPLETED! The winger controls it under slight pressure at the touchline.".to_string()),
                                fail_msg: "OVERHIT! The pass carries too much weight and drifts out into touch.".to_string(),
                                critical_fail_msg: Some("INTERCEPTED! The opponent cuts out the pass and counter-attacks!".to_string()),
                                minor_fail_msg: Some("CONTESTED! The opposing fullback heads the ball away.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Drive Forward into Midfield Space".to_string(),
                                attribute: AttributeType::Agility,
                                skill: SkillType::Dribbling,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "SURGING RUN! You carry the ball past the center circle, opening up the pitch!".to_string(),
                                critical_success_msg: Some("ELECTRIC RUN! You blow past two recovering midfielders and unleash your attackers!".to_string()),
                                minor_success_msg: Some("SOLID PROGRESSION! You draw a foul in midfield to relieve pressure.".to_string()),
                                fail_msg: "CROWDED OUT! You run into traffic and lose possession in midfield.".to_string(),
                                critical_fail_msg: Some("DISPOSSESSED! Caught in possession, giving the opponent a break!".to_string()),
                                minor_fail_msg: Some("HALTED! Opponent steps in to force a throw-in.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Safe Layoff to Central Midfielder".to_string(),
                                attribute: AttributeType::Composure,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 1,
                                player_target_number_modifier: -1,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "COMPOSED ANCHOR! You calmly lay the ball off to your playmaker to dictate tempo.".to_string(),
                                critical_success_msg: Some("METRONOME! Effortless passing sets up an orchestrated team build-up!".to_string()),
                                minor_success_msg: Some("SECURED! Ball safely into midfield feet.".to_string()),
                                fail_msg: "UNDERHIT! Scuffed pass puts your midfielder under heavy pressure.".to_string(),
                                critical_fail_msg: Some("PICKPOCKETED! Intercepted right in front of the box!".to_string()),
                                minor_fail_msg: Some("DEFLECTED! Bounces out for a throw.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Wall-Pass Combination Down Flank".to_string(),
                                attribute: AttributeType::Agility,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "TIKI-TAKA RELEASE! A rapid give-and-go with your fullback cuts through the initial press!".to_string(),
                                critical_success_msg: Some("FLAWLESS 1-2! Beautiful fluid interplay sends the fullback flying down the wing!".to_string()),
                                minor_success_msg: Some("RETAINED! You recycle back after a tight exchange.".to_string()),
                                fail_msg: "MISHIT RETURN! Return pass falls behind your run.".to_string(),
                                critical_fail_msg: Some("TRANSITION ERROR! Turnover on the flank.".to_string()),
                                minor_fail_msg: Some("OUT FOR THROW! Pass blocked out.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Direct Line-Breaking Driven Pass".to_string(),
                                attribute: AttributeType::Vision,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 1,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 1,
                                situational_modifier_tag: None,
                                is_hidden: true,
                                min_perception: 4,
                                tactical_tag: Some("🌟 [TACTICAL VISION - LINE BREAKER]".to_string()),
                                success_msg: "LINE BREAKER! A ferocious flat pass punches straight through the midfield block to your striker's feet!".to_string(),
                                critical_success_msg: Some("LASER DRILL! A staggering 40-yard ground pass unlocks the entire opposition!".to_string()),
                                minor_success_msg: Some("SCRAPPY RECEPTION! Striker shields the ball under pressure.".to_string()),
                                fail_msg: "CUT OUT! Opponent defensive midfielder sticks out a leg to block.".to_string(),
                                critical_fail_msg: Some("DISASTER INTERCEPTION! Broken pass turns into an opposing 3v2 break!".to_string()),
                                minor_fail_msg: Some("DEFLECTED! Ricochets away.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                        ],
                    })),
                },
                OpportunityAction {
                    text: "Jockey & Channel Away from Goal".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "DISARMED! You stay composed on your feet, guide him wide, and intercept his cross!".to_string(),
                    critical_success_msg: Some("DEFENSIVE MASTERCLASS! You read his body language perfectly, strip the ball, and step away calmly!".to_string()),
                    minor_success_msg: Some("DELAYED! You force the attacker backward, slowing down their attack.".to_string()),
                    fail_msg: "SKINNED! The attacker drops a shoulder and bursts past you down the flank.".to_string(),
                    critical_fail_msg: Some("BEATEN EASILY! The attacker cuts inside completely unmarked!".to_string()),
                    minor_fail_msg: Some("CROSS CONCEDED! He manages to squeeze a corner out of the duel.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Anticipate & Block Shooting Lane".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "HEROIC SHOT BLOCK! You throw yourself across the shot, cleanly deflecting it into touch!".to_string(),
                    critical_success_msg: Some("STONEWALL BLOCK! You absorb the bullet strike and immediately claim the rebound!".to_string()),
                    minor_success_msg: Some("DEFLECTED CORNER! Blocked shot spins safely behind the goal.".to_string()),
                    fail_msg: "WRONG-FOOTED! You dive to block but the striker feints and shoots the other way!".to_string(),
                    critical_fail_msg: Some("COMMITTED TOO EARLY! Striker walks past your sliding block!".to_string()),
                    minor_fail_msg: Some("DEFLECTION GOAL RISK! Shot clips your heels and tests the keeper.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Physical Shoulder Barge & Shield".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "BULLDOZED! You lean into the attacker, outmuscle him, and shepherd the ball out safely.".to_string(),
                    critical_success_msg: Some("PHYSICAL MONSTER! You knock the attacker off his stride cleanly and dribble out of defense with swagger!".to_string()),
                    minor_success_msg: Some("SHEPHERDED! Ball rolls out for a goal kick.".to_string()),
                    fail_msg: "FOUL CONCEDED! The referee whistles for an aggressive push near the box.".to_string(),
                    critical_fail_msg: Some("YELLOW CARD & DANGEROUS FK! A clumsy barge gives away a direct free kick in prime position!".to_string()),
                    minor_fail_msg: Some("SHRUGGED OFF! Attacker absorbs contact and keeps possession.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Execute Offside Trap Step-Up".to_string(),
                    attribute: AttributeType::Vision,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 1,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: true,
                    min_perception: 4,
                    tactical_tag: Some("🌟 [TACTICAL VISION - HIGH RISK/REWARD]".to_string()),
                    success_msg: "OFFSIDE TRAP SPRUNG! You step up in perfect sync; the linesman raises his flag!".to_string(),
                    critical_success_msg: Some("BRILLIANT TACTICAL PLAY! You coordinate the backline flawlessly, catching two attackers miles offside!".to_string()),
                    minor_success_msg: Some("NARROW MARGIN! Offside called by millimeters, giving your team a free kick.".to_string()),
                    fail_msg: "BLOWN TRAP! You step up a split-second late and leave the striker onside and through on goal!".to_string(),
                    critical_fail_msg: Some("CATASTROPHIC MISJUDGMENT! The striker is clean through with acres of green grass!".to_string()),
                    minor_fail_msg: Some("SCRAMBLE! Striker is onside but the goalkeeper rushes out to smother.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Blindside Poke Tackle on the Turn".to_string(),
                    attribute: AttributeType::Vision,
                    skill: SkillType::Tackling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 1,
                    situational_modifier_tag: None,
                    is_hidden: true,
                    min_perception: 5,
                    tactical_tag: Some("🌟 [POSITIONAL MASTERY - SNEAK INTERCEPTION]".to_string()),
                    success_msg: "GHOST INTERCEPTION! You anticipate his turn from the blindside and flick the ball away effortlessly!".to_string(),
                    critical_success_msg: Some("STEALTH PICKPOCKET! You cleanly dispossess him from behind without touching him, immediately setting off a break!".to_string()),
                    minor_success_msg: Some("POKED CLEAR! Poked away for an opponent throw-in.".to_string()),
                    fail_msg: "CLIPPED HEELS! You reach around from behind and clip the attacker's ankle for a foul.".to_string(),
                    critical_fail_msg: Some("YELLOW CARD FOUL! Tripped the attacker in a dangerous transition zone!".to_string()),
                    minor_fail_msg: Some("MISSED REACH! The attacker turns away from your poke.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
            ],
        },
        Opportunity {
            id: "def_aerial_clearance".to_string(),
            title: "Aerial Box Cross".to_string(),
            description: "A dangerous curling cross is whipped towards the penalty spot with a tall target-man leaping.".to_string(),
            allowed_positions: vec![PlayerPosition::Defender],
            baseline_npc_pool: 2,
            context_preamble: None,
            is_chain_step: false,
            chain_step_index: 1,
            min_shooting: None,
            simulated_leadup: None,
            leadups: vec![
                PrecursorLeadup::new(
                    "floating_cross",
                    "High Floating Cross Delivery",
                    "The cross floated high into the air, giving defenders time to set their feet and time the leap!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Hanging Ball (Dominant Header Setup)".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Too High to Chest Down".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 1, tier_shift_delta: 0, reason_tag: "High Trajectory".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Time to Cushion".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Attacks the Apex Early".to_string() },
                    ],
                ),
                PrecursorLeadup::new(
                    "skidding_low_cross",
                    "Skidding Low-Driven Delivery",
                    "The cross came in at waist height, whipping viciously across the wet turf!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: -2, npc_dice_delta: 1, target_number_delta: 1, tier_shift_delta: -1, reason_tag: "Too Low for Header".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 0, reason_tag: "Low Enough to Trap".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Perfect Height for Hook Clear".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Pace Too Fierce".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Ground Level Scramble".to_string() },
                    ],
                ),
            ],
            actions: vec![
                OpportunityAction {
                    text: "Power Header Clearance".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "DOMINANT HEADER! You leap above the target man and power the ball away past the midfield line!".to_string(),
                    critical_success_msg: Some("AERIAL TITAN! A bullet header clearance lands straight at your winger's feet for a counter-attack!".to_string()),
                    minor_success_msg: Some("DEFLECTED CLEARANCE! You get just enough on your header to nod it away for a corner.".to_string()),
                    fail_msg: "BEATEN IN AIR! The striker out-jumps you and heads dangerously towards goal!".to_string(),
                    critical_fail_msg: Some("AERIAL BLUNDER! The striker heads uncontested past the keeper into the back of the net!".to_string()),
                    minor_fail_msg: Some("GLANCING HEADER! Striker heads off-target under slight pressure.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Shield & Chest Down to Keeper".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Tackling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "COMPOSED DEFENDING! You use your frame to shield the attacker and guide the ball to your keeper.".to_string(),
                    critical_success_msg: Some("SILKY COMPOSURE! You chest the ball down under pressure and begin build-up play effortlessly.".to_string()),
                    minor_success_msg: Some("SCRAMBLE! You bump the attacker and the goalkeeper gathers the bobbling ball.".to_string()),
                    fail_msg: "NIPPED AWAY! The attacker pokes the ball from your chest before the keeper can collect!".to_string(),
                    critical_fail_msg: Some("OWN-GOAL RISK! Heavy touch ricochets towards your own net!".to_string()),
                    minor_fail_msg: Some("CONCEDED CORNER! Ball bounces away over the end line.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "First-Time Hook Clearance on the Volley".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Tackling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "ACROBATIC CLEARANCE! You hook your boot high and blast the ball into the stands!".to_string(),
                    critical_success_msg: Some("SPECTACULAR SCISSOR CLEAR! Clean contact volleys the ball 60 yards upfield out of harm's way!".to_string()),
                    minor_success_msg: Some("DEFLECTED TOUCH! Sliced out for a corner.".to_string()),
                    fail_msg: "SCUFFED VOLLEY! You misjudge the spin and scuff the clearance into the six-yard box!".to_string(),
                    critical_fail_msg: Some("OWN-GOAL DANGER! Sliced directly towards your own net!".to_string()),
                    minor_fail_msg: Some("BLOCKED! Bounces off the attacker's body.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Back-Post Aerial Cushion to Fullback".to_string(),
                    attribute: AttributeType::Vision,
                    skill: SkillType::Passing,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "CUSHIONED CONTROL! You nod the cross gently into your fullback's stride.".to_string(),
                    critical_success_msg: Some("PRECISION HEADER! A delicate looping nod launches an immediate counter down the sideline!".to_string()),
                    minor_success_msg: Some("SECURED! Fullback controls under pressure.".to_string()),
                    fail_msg: "UNDERHIT NOD! The cushioned pass falls short and is intercepted.".to_string(),
                    critical_fail_msg: Some("GIFTED TO ATTACKER! Opponent winger volleys your weak header!".to_string()),
                    minor_fail_msg: Some("OUT OF BOUNDS! Bounces over touchline.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Step Up & Attack Ball at Apex".to_string(),
                    attribute: AttributeType::Vision,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 1,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 1,
                    situational_modifier_tag: None,
                    is_hidden: true,
                    min_perception: 4,
                    tactical_tag: Some("🌟 [TACTICAL VISION - APEX CLEAR]".to_string()),
                    success_msg: "AERIAL COMMAND! You read the flight path early and meet the cross before the striker can even jump!".to_string(),
                    critical_success_msg: Some("AERIAL DOMINANCE! You tower over the entire penalty box and crash the ball 50 yards away!".to_string()),
                    minor_success_msg: Some("HEADED WIDE! Nodded away for an opponent throw.".to_string()),
                    fail_msg: "MISJUDGED FLIGHT! You mistime your run and the ball flies over your head.".to_string(),
                    critical_fail_msg: Some("FREE HEADER CONCEDED! Left the striker completely free at the back post!".to_string()),
                    minor_fail_msg: Some("FUMBLED TOUCH! Ball ricochets off your shoulder.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
            ],
        },

        // =========================================================================
        // GOALKEEPER SCENARIOS
        // =========================================================================
        Opportunity {
            id: "gk_one_on_one_breakaway".to_string(),
            title: "Striker 1v1 Breakaway Duel".to_string(),
            description: "The opposing striker beats the defensive offside line and sprints 1-on-1 straight towards your net!".to_string(),
            allowed_positions: vec![PlayerPosition::Goalkeeper],
            baseline_npc_pool: 2,
            context_preamble: None,
            is_chain_step: false,
            chain_step_index: 1,
            min_shooting: None,
            simulated_leadup: None,
            leadups: vec![
                PrecursorLeadup::new(
                    "striker_hesitation",
                    "Striker Hesitation & Narrow Angle",
                    "The striker took a wide touch into the channel and hesitated for a split second before shooting!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Closing Down Dead Angle".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Readied Stance".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 0, reason_tag: "Cut Off Angle".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Forces Tough Angle".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Striker in Two Minds".to_string() },
                    ],
                ),
                PrecursorLeadup::new(
                    "central_sprint",
                    "Thunderous Central Breakaway",
                    "The attacker is bearing down dead center with maximum momentum and options on both sides!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: -2, npc_dice_delta: 1, target_number_delta: 1, tier_shift_delta: -1, reason_tag: "Vulnerable to Chip/Dribble".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Reflex Test".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Wide Open Net Risk".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Hold Ground & Stay Big".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Anticipate Attempted Chip".to_string() },
                    ],
                ),
            ],
            actions: vec![
                OpportunityAction {
                    text: "Aggressive Spread-Eagle Smother".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Tackling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "BRAVE SMOTHER! You rush off your line, make yourself huge, and block the striker's shot with your body!".to_string(),
                    critical_success_msg: Some("HEROIC BLOCK! You throw yourself courageously at the ball, denying a certain goal and immediately catching the rebound!".to_string()),
                    minor_success_msg: Some("DEFLECTED SAVE! You get a boot to the ball, deflecting it wide for a corner kick.".to_string()),
                    fail_msg: "RUSHED OUT! The striker slots it calmly beneath your sliding legs.".to_string(),
                    critical_fail_msg: Some("PENALTY CONCEDED! You miss the ball and trip the striker inside the box!".to_string()),
                    minor_fail_msg: Some("SPILLED! The ball bounces free in the box into a dangerous scramble.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Hold Ground & Reaction Reflex Save".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "WORLD CLASS REFLEX! You react with lightning speed to palm the driven shot away from danger!".to_string(),
                    critical_success_msg: Some("MIRACLE SAVE! Cat-like reflexes as you tip a top-corner rocket over the bar, bringing the crowd to their feet!".to_string()),
                    minor_success_msg: Some("SAVED! You push the shot wide of the post for a corner.".to_string()),
                    fail_msg: "BEATEN! The striker picks the bottom corner and slips it past your outstretched glove.".to_string(),
                    critical_fail_msg: Some("FROZEN! You get wrong-footed completely as the shot ripples the net.".to_string()),
                    minor_fail_msg: Some("TRICKLED PAST! You get fingertips on it but cannot keep it out.".to_string()),
                    next_step: None,
                    critical_next_step: Some(Box::new(Opportunity {
                        id: "gk_counter_distribution".to_string(),
                        title: "Rapid Counter Distribution".to_string(),
                        description: "You saved the shot cleanly and have the ball in your hands! The opposing team pushed too many players forward.".to_string(),
                        allowed_positions: vec![PlayerPosition::Goalkeeper],
                        baseline_npc_pool: 2,
                        context_preamble: Some("🔥 [CHAINED SEQUENCE - STEP 2: GOALKEEPER COUNTER-ATTACK]".to_string()),
                        is_chain_step: true,
                        chain_step_index: 2,
                        min_shooting: None,
                        simulated_leadup: None,
                        leadups: vec![
                            PrecursorLeadup::new(
                                "winger_corridor",
                                "Winger Sprinted Behind Fullback",
                                "Your winger made an explosive run behind the opposing fullback who is still walking back!",
                                vec![
                                    PrecursorActionAdjustment { action_index: 0, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Open Flank Runway".to_string() },
                                    PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Deep Release".to_string() },
                                    PrecursorActionAdjustment { action_index: 2, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Safe Roll".to_string() },
                                    PrecursorActionAdjustment { action_index: 3, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Low Drive".to_string() },
                                    PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Pinpoint Counter Vision".to_string() },
                                ],
                            ),
                        ],
                        actions: vec![
                            OpportunityAction {
                                text: "Overhand Javelin Throw to Winger".to_string(),
                                attribute: AttributeType::Vision,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 1,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "PERFECT RELEASE! A bullet 40-yard throw lands directly into your winger's run on the counter!".to_string(),
                                critical_success_msg: Some("PLAYMAKING GOALKEEPER! An inch-perfect throw triggers a 3v1 break on the opponent's goal!".to_string()),
                                minor_success_msg: Some("COMPLETED! Winger controls under pressure and resets the attack.".to_string()),
                                fail_msg: "ERRANT THROW! The throw falls short and is intercepted near midfield.".to_string(),
                                critical_fail_msg: Some("DISASTER DISTRIBUTION! Opponent intercepts 30 yards out with your goal wide open!".to_string()),
                                minor_fail_msg: Some("OUT OF BOUNDS! Overhit throw bounces out of play.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Side-Volley Raking Clearance to Striker".to_string(),
                                attribute: AttributeType::Strength,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "BOOMING SIDE-VOLLEY! A flat 60-yard missile reaches your striker in the final third!".to_string(),
                                critical_success_msg: Some("DISTANCE MASTERPIECE! A laser-guided side-volley splits the opponent center-backs!".to_string()),
                                minor_success_msg: Some("CONTESTED! Striker wins the aerial flick-on.".to_string()),
                                fail_msg: "SLICED! Sliced off the side of the boot out of bounds.".to_string(),
                                critical_fail_msg: Some("BLASTED TO OPPONENT! Handed possession straight back in midfield.".to_string()),
                                minor_fail_msg: Some("HEADED AWAY! Opposing center back clears.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Calm Roll-Out to Sweeper Center-Back".to_string(),
                                attribute: AttributeType::Composure,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 1,
                                player_target_number_modifier: -1,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "SAFE CONTROL! You roll the ball out to establish structured possession.".to_string(),
                                critical_success_msg: Some("CALM CONDUCTOR! Perfect pass sets up smooth build-up play from the back!".to_string()),
                                minor_success_msg: Some("SECURED! Center-back takes possession.".to_string()),
                                fail_msg: "MISPLACED ROLL! Underhit roll puts your defender under high press.".to_string(),
                                critical_fail_msg: Some("TURNOVER AT THE BACK! Opponent striker steals it 18 yards out!".to_string()),
                                minor_fail_msg: Some("SCRAMBLE! Defender clears into touch.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Driven Low Punted Ball into Midfield".to_string(),
                                attribute: AttributeType::Strength,
                                skill: SkillType::Positioning,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "LOW DRIVEN PUNT! Hits your central midfielder perfectly in the chest.".to_string(),
                                critical_success_msg: Some("SURGICAL DISTRIBUTION! Bypasses the initial line of press completely!".to_string()),
                                minor_success_msg: Some("HELD UP! Midfielder controls under pressure.".to_string()),
                                fail_msg: "INTERCEPTED! Low trajectory cut out by an opposing midfielder.".to_string(),
                                critical_fail_msg: Some("CHARGE-DOWN! Opponent blocks the punt in front of the box!".to_string()),
                                minor_fail_msg: Some("CONTESTED! Ball headed away.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Rapid 60-Yard Counter Release".to_string(),
                                attribute: AttributeType::Vision,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 1,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 1,
                                situational_modifier_tag: None,
                                is_hidden: true,
                                min_perception: 4,
                                tactical_tag: Some("🌟 [TACTICAL VISION - LIGHTNING COUNTER]".to_string()),
                                success_msg: "VISIONARY RELEASE! You spot the lone striker sprinting behind the defense and hit him with a jaw-dropping direct ball!".to_string(),
                                critical_success_msg: Some("GOALKEEPER ASSIST! A stunning 70-yard delivery puts your striker 1-on-1 with an empty net!".to_string()),
                                minor_success_msg: Some("GAINED FIELD POSITION! Striker chases down the deep ball.".to_string()),
                                fail_msg: "OVERHIT! The ball sails straight through into the opposing keeper's arms.".to_string(),
                                critical_fail_msg: Some("COUNTER DISASTER! Opponent keeper starts a break back at you!".to_string()),
                                minor_fail_msg: Some("OUT OF BOUNDS! Overhit clearance.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                        ],
                    })),
                },
                OpportunityAction {
                    text: "Narrow the Angle with Rapid Slide".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Tackling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "ANGLE CUT! You slide out laterally, giving the striker nowhere to shoot!".to_string(),
                    critical_success_msg: Some("IMPASSABLE WALL! You smother the ball directly off his boot with lightning agility!".to_string()),
                    minor_success_msg: Some("DEFLECTED! Striker shoots wide of the upright.".to_string()),
                    fail_msg: "ROUNDED! The striker anticipates your slide and cuts past you.".to_string(),
                    critical_fail_msg: Some("STRANDED! Striker rounds you effortlessly and taps into the open goal.".to_string()),
                    minor_fail_msg: Some("CORNER CONCEDED! Scramble pushed wide.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Stay Big & Delay the Attacker".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "PATIENT MASTERCLASS! You refuse to go down, forcing the striker to take a weak, hurried shot!".to_string(),
                    critical_success_msg: Some("UNSHAKABLE COMPOSED SAVE! Striker runs out of ideas and shoots straight into your chest!".to_string()),
                    minor_success_msg: Some("DELAYED! Your defenders recover in time to clear.".to_string()),
                    fail_msg: "PICKED OUT! Striker picks the bottom corner as you stand your ground.".to_string(),
                    critical_fail_msg: Some("SLOTTED HOME! Striker curls it effortlessly past your static frame.".to_string()),
                    minor_fail_msg: Some("REBOUND GIVEN! Pushed into danger.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Psychological Feint & Bait Low Strike".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 1,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: true,
                    min_perception: 4,
                    tactical_tag: Some("🌟 [TACTICAL VISION - MIND GAMES]".to_string()),
                    success_msg: "BAIT TAKEN! You feint right, forcing the striker to shoot left straight into your waiting hands!".to_string(),
                    critical_success_msg: Some("PSYCHOLOGICAL MASTERCLASS! You completely read the attacker's mind and trap the ball cleanly without giving up a rebound!".to_string()),
                    minor_success_msg: Some("EFFECTIVE! The striker rushes his shot under your mind games and drags it wide.".to_string()),
                    fail_msg: "OUTSMARTED! The striker spots your feint and chips the ball into the open space.".to_string(),
                    critical_fail_msg: Some("HUMILIATED! Striker dinks the ball effortlessly over your early dive.".to_string()),
                    minor_fail_msg: Some("SAVED ON REBOUND! Parried away with difficulty.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
            ],
        },
        Opportunity {
            id: "gk_long_range_screamer".to_string(),
            title: "Long-Range Rocket Shot".to_string(),
            description: "The opposing midfield playmaker unloads a swerving 25-yard thunderbolt aiming for your top corner!".to_string(),
            allowed_positions: vec![PlayerPosition::Goalkeeper],
            baseline_npc_pool: 2,
            context_preamble: None,
            is_chain_step: false,
            chain_step_index: 1,
            min_shooting: None,
            simulated_leadup: None,
            leadups: vec![
                PrecursorLeadup::new(
                    "knuckleball_swerve",
                    "Knuckleball Swerve from Distance",
                    "The shot moves unpredictably in the air with no spin, violently dipping and knuckling!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 0, reason_tag: "Full Stretch Covers Swerve".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: -2, npc_dice_delta: 1, target_number_delta: 1, tier_shift_delta: -1, reason_tag: "Spillage Danger on Knuckle".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Safe Fist Deflection".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Footwork Test".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Calculated Knuckle Trajectory".to_string() },
                    ],
                ),
                PrecursorLeadup::new(
                    "true_flight_missile",
                    "Clean Power Drive onto Crossbar",
                    "A venomous strike with true, direct trajectory screaming towards the upper woodwork!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Acrobatic Leap".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 0, reason_tag: "True Flight (Safe Catch)".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Over the Bar".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 0, reason_tag: "Balanced Footing".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Early Stance Read".to_string() },
                    ],
                ),
            ],
            actions: vec![
                OpportunityAction {
                    text: "Full-Stretch Acrobatic Dive & Tip".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "SPECTACULAR DIVE! You fly across the goalmouth and tip the ball around the post!".to_string(),
                    critical_success_msg: Some("SAVE OF THE SEASON! A breathtaking fingertip save pushing the dipping missile onto the crossbar!".to_string()),
                    minor_success_msg: Some("CORNER CONCEDED! You push the ball over the bar safely.".to_string()),
                    fail_msg: "SCREAMER SCORED! The ball dips inside the stanchion just beyond your reach.".to_string(),
                    critical_fail_msg: Some("GOLAZO CONCEDED! Upper 90 missile leaves you grasping at thin air.".to_string()),
                    minor_fail_msg: Some("DEFLECTED IN! Ball spins off your glove and crosses the line.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Composed Catch & Hold".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "SAFE HANDS! You judge the swerve perfectly and catch the ball securely to your chest!".to_string(),
                    critical_success_msg: Some("UNSHAKABLE CALM! You snatch a venomous strike cleanly out of the air as if it were a routine pass!".to_string()),
                    minor_success_msg: Some("DOUBLE-HANDED GATHER! Ball bobbles momentarily before you smother it.".to_string()),
                    fail_msg: "FUMBLED! The swerve fools you and the ball spills loose in the danger area!".to_string(),
                    critical_fail_msg: Some("HOWLER! The ball slips through your gloves into the back of the net!".to_string()),
                    minor_fail_msg: Some("REBOUND CONCEDED! Pushed into the path of an opponent runner.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Two-Handed Punch Over the Crossbar".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "SOLID PUNCH! You rise and punch the screaming drive firmly over the bar!".to_string(),
                    critical_success_msg: Some("THUNDER PUNCH! High leap punching the ball completely away from the danger zone!".to_string()),
                    minor_success_msg: Some("CORNER GIVEN! Safely diverted out of play.".to_string()),
                    fail_msg: "WEAK PARRY! Punched into the penalty box scramble.".to_string(),
                    critical_fail_msg: Some("OWN-GOAL TOUCH! Knuckled off fists into the net!".to_string()),
                    minor_fail_msg: Some("REBOUND SHOT! Cleared by defender.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Shuffle Footwork & Palm Around Post".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Tackling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "SMOOTH FOOTWORK! Quick lateral steps allow you to palm the strike wide of the post!".to_string(),
                    critical_success_msg: Some("TEXTBOOK TECHNIQUE! Perfect footwork and strong wrist turning the shot safely into touch!".to_string()),
                    minor_success_msg: Some("DIVERTED! Corner conceded.".to_string()),
                    fail_msg: "FEET TANGLED! Slow feet prevent you from reaching the low corner in time.".to_string(),
                    critical_fail_msg: Some("BEATEN AT NEAR POST! Slipped inside the upright!".to_string()),
                    minor_fail_msg: Some("DEFLECTED IN! In off the woodwork.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Read Dip & Direct Deflection to Safe Flank".to_string(),
                    attribute: AttributeType::Vision,
                    skill: SkillType::Tackling,
                    npc_pool_modifier: 1,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: true,
                    min_perception: 4,
                    tactical_tag: Some("🌟 [TACTICAL VISION - CONTROLLED PARRY]".to_string()),
                    success_msg: "TACTICAL PARRY! You calculate the dip and firmly punch the shot out towards your fullback.".to_string(),
                    critical_success_msg: Some("GENIUS GOALKEEPING! A deliberate directed parry sets up an immediate transition counter for your team!".to_string()),
                    minor_success_msg: Some("CLEARED! Pushed wide into touch for an opponent throw-in.".to_string()),
                    fail_msg: "MISDIRECTED! The ball ricochets centrally into danger.".to_string(),
                    critical_fail_msg: Some("POACHER'S DREAM! Ball pushed straight to the opponent striker for a tap-in!".to_string()),
                    minor_fail_msg: Some("CORNER GIVEN! Deflected over the byline.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
            ],
        },
        Opportunity {
            id: "gk_dangerous_cross_claim".to_string(),
            title: "Inswinging Box Cross & Aerial Pressure".to_string(),
            description: "A crowded 6-yard box as an aggressive inswinging cross curls towards the goalmouth.".to_string(),
            allowed_positions: vec![PlayerPosition::Goalkeeper],
            baseline_npc_pool: 2,
            context_preamble: None,
            is_chain_step: false,
            chain_step_index: 1,
            min_shooting: None,
            simulated_leadup: None,
            leadups: vec![
                PrecursorLeadup::new(
                    "swirling_wind",
                    "Heavy Wind & Curled Inswinger",
                    "The inswinging cross curled dangerously close to the goal line, right into your catching territory!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Authoritative Clear".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "High Apex Dominance".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Near Post".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Crossbar Tip".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Catch on the Run".to_string() },
                    ],
                ),
                PrecursorLeadup::new(
                    "crowded_traffic",
                    "Flat Fast Delivery into Dense Crowd",
                    "A crowded mass of four attackers and defenders colliding in the 6-yard box!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Safest Option in Traffic".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: -2, npc_dice_delta: 1, target_number_delta: 1, tier_shift_delta: -1, reason_tag: "Collision / Drop Danger".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Low Danger Area".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Fingertip Tip".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 0, reason_tag: "Vocal Organization".to_string() },
                    ],
                ),
            ],
            actions: vec![
                OpportunityAction {
                    text: "Punch Clear Through Heavy Traffic".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "AUTHORITATIVE PUNCH! You rise above the crowd and punch the ball 30 yards away from danger!".to_string(),
                    critical_success_msg: Some("COLOSSUS IN THE AIR! A monstrous two-fisted punch clears the box completely and relieves all pressure!".to_string()),
                    minor_success_msg: Some("SCRAPPY CLEARANCE! You punch it out towards the sideline for a throw.".to_string()),
                    fail_msg: "WEAK PUNCH! The ball skims off your knuckles and drops loose in the box.".to_string(),
                    critical_fail_msg: Some("AERIAL COLLISION! You get blocked by your own defender and the ball rolls in!".to_string()),
                    minor_fail_msg: Some("DEFLECTED AWAY! Scramble cleared by a covering defender.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "High Claim at Highest Point".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "COMMANDING CLAIM! You leap at the apex and pull the ball out of the sky with authority!".to_string(),
                    critical_success_msg: Some("DOMINANT AERIAL MASTERCLASS! You snatch the cross from the attacker's forehead and draw a foul!".to_string()),
                    minor_success_msg: Some("HELD UNDER PRESSURE! You absorb contact and hold onto the ball.".to_string()),
                    fail_msg: "DROPPED BALL! You get bumped in mid-air and spill the cross!".to_string(),
                    critical_fail_msg: Some("CONCEDED GOAL! Striker heads the dropped ball into an empty net!".to_string()),
                    minor_fail_msg: Some("CORNER GIVEN! Pushed out of bounds in the scramble.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Smother at Near Post Under Duress".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Tackling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "NEAR-POST CLAMP! You smother the low curling cross before the attacker can tap it in.".to_string(),
                    critical_success_msg: Some("BRAVE CLAMP! Cleanly smother the ball at the striker's boots, drawing a foul!".to_string()),
                    minor_success_msg: Some("CORNER CONCEDED! Parried out safely.".to_string()),
                    fail_msg: "POKED UNDER! Striker gets a toe to it first.".to_string(),
                    critical_fail_msg: Some("GOAL CONCEDED! Slipped past your grasp at the near post.".to_string()),
                    minor_fail_msg: Some("REBOUND SCRAMBLE! Ball loose in 6-yard box.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Tip Over Crossbar on Looping Ball".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Tackling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "TIPPED OVER! You backpedal and tip the looping cross over the woodwork.".to_string(),
                    critical_success_msg: Some("ACROBATIC FINGERTIP! Clawed off the goal line under the bar to safety!".to_string()),
                    minor_success_msg: Some("CORNER GIVEN! Safely out of play.".to_string()),
                    fail_msg: "MISJUDGED BACKPEDAL! Ball loops over your head off the bar.".to_string(),
                    critical_fail_msg: Some("LOBBED GOAL! Cross sails directly into the top corner!".to_string()),
                    minor_fail_msg: Some("SCRAMBLED REBOUND! Defense clears.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Vocal Command & Coordinate Box Clearance".to_string(),
                    attribute: AttributeType::Vision,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 1,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: true,
                    min_perception: 4,
                    tactical_tag: Some("🌟 [TACTICAL VISION - LEADER AT THE BACK]".to_string()),
                    success_msg: "LEADERSHIP DISPLAY! Your bellowing shout organizes your center back to nod clear safely.".to_string(),
                    critical_success_msg: Some("TACTICAL PERFECTION! The defense moves as a cohesive unit, clearing the cross and initiating a counter!".to_string()),
                    minor_success_msg: Some("CLEARED FOR THROW! Defender acts on your instruction and knocks it into touch.".to_string()),
                    fail_msg: "HESITATION! Mixed signals cause your defender to leave the ball unmarked.".to_string(),
                    critical_fail_msg: Some("DEFENSIVE BREAKDOWN! Complete miscommunication allows an uncontested volley!".to_string()),
                    minor_fail_msg: Some("CORNER CONCEDED! Scrambled away at the last second.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
            ],
        },

        // =========================================================================
        // MIDFIELDER SCENARIOS
        // =========================================================================
        Opportunity {
            id: "mid_transition_orchestrate".to_string(),
            title: "Midfield Breakthrough".to_string(),
            description: "You collect the ball in central midfield with passing lanes opening up in the final third.".to_string(),
            allowed_positions: vec![PlayerPosition::Midfielder],
            baseline_npc_pool: 2,
            context_preamble: None,
            is_chain_step: false,
            chain_step_index: 1,
            min_shooting: None,
            simulated_leadup: None,
            leadups: vec![
                PrecursorLeadup::new(
                    "high_line_defense",
                    "Backline Disorganized & Stepping High",
                    "The opposing backline pushed up aggressively, leaving huge vertical space behind for runners!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Golden Through-Ball Gap".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Space to Accelerate".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Opponent Compacted".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Wastes Fast Break".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Carves High Line Apart".to_string() },
                    ],
                ),
                PrecursorLeadup::new(
                    "low_block_crowd",
                    "Compact Low Block Defensive Wall",
                    "Opponents retreated with 8 men behind the ball in a tight central block.",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: -2, npc_dice_delta: 1, target_number_delta: 1, tier_shift_delta: -1, reason_tag: "Congested Passing Channels".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Heavy Traffic Zone".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Stretches Compact Block".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Patient Overlap Build-Up".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Unlocks Half-Space".to_string() },
                    ],
                ),
            ],
            actions: vec![
                OpportunityAction {
                    text: "Thread a Needle Through-Pass".to_string(),
                    attribute: AttributeType::Vision,
                    skill: SkillType::Passing,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "ASSIST! A pinpoint curved pass splits the center backs directly into your striker's path!".to_string(),
                    critical_success_msg: Some("SUBLIME ASSIST! A visionary pass that slices open the entire defense, putting your striker 1v1 with the keeper!".to_string()),
                    minor_success_msg: Some("COMPLETED! The pass is slightly behind the runner, but your team keeps attacking pressure.".to_string()),
                    fail_msg: "INTERCEPTED! The pass doesn't have enough weight and is cut out by the sweeper.".to_string(),
                    critical_fail_msg: Some("COSTLY TURNOVER! Cut out directly by the opponent playmaker to launch a counter!".to_string()),
                    minor_fail_msg: Some("OVERHIT! The ball runs through to the opposing goalkeeper.".to_string()),
                    next_step: None,
                    critical_next_step: Some(Box::new(Opportunity {
                        id: "mid_striker_followup".to_string(),
                        title: "Striker 1v1 Follow-Through".to_string(),
                        description: "Your masterclass pass put the striker through! You make an aggressive late run into the box for a rebound or cutback.".to_string(),
                        allowed_positions: vec![PlayerPosition::Midfielder],
                        baseline_npc_pool: 2,
                        context_preamble: Some("🔥 [CHAINED SEQUENCE - STEP 2: PENALTY BOX INVASION]".to_string()),
                        is_chain_step: true,
                        chain_step_index: 2,
                        min_shooting: None,
                        simulated_leadup: None,
                        leadups: vec![
                            PrecursorLeadup::new(
                                "keeper_stranded",
                                "Goalkeeper Stranded at Near Post",
                                "The opposing goalkeeper committed early to the near post, leaving the far side gaping!",
                                vec![
                                    PrecursorActionAdjustment { action_index: 0, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Empty Far Corner Target".to_string() },
                                    PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Hard to Reach".to_string() },
                                    PrecursorActionAdjustment { action_index: 2, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Chip Option".to_string() },
                                    PrecursorActionAdjustment { action_index: 3, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Unselfish Setup".to_string() },
                                ],
                            ),
                        ],
                        actions: vec![
                            OpportunityAction {
                                text: "First-Time Placement on the Cutback".to_string(),
                                attribute: AttributeType::Composure,
                                skill: SkillType::Shooting,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 1,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "GOAL! You sweep the cutback cleanly into the bottom corner!".to_string(),
                                critical_success_msg: Some("GOLAZO! An emphatic side-foot curler kissing the post and in!".to_string()),
                                minor_success_msg: Some("SCUFFED GOAL! Deflected off the keeper's glove into the net!".to_string()),
                                fail_msg: "BLOCKED! A retreating defender flings his body in the way.".to_string(),
                                critical_fail_msg: Some("BLASTED WIDE! You lean back and send it into orbit.".to_string()),
                                minor_fail_msg: Some("SAVED! Keeper tips it around the post for a corner.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Low Driven First-Time Strike Across Goal".to_string(),
                                attribute: AttributeType::Strength,
                                skill: SkillType::Shooting,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "ROCKET LOW FINISH! Driven strike into the far corner side-netting!".to_string(),
                                critical_success_msg: Some("UNSTOPPABLE BULLET! Low strike rips through the defender's legs into the net!".to_string()),
                                minor_success_msg: Some("DEFLECTED GOAL! Squeaks in off a defender's boot.".to_string()),
                                fail_msg: "DRAGGED WIDE! Pulled wide of the far post.".to_string(),
                                critical_fail_msg: Some("SCUFFED WEAKLY! Harmlessly trickles to keeper.".to_string()),
                                minor_fail_msg: Some("BLOCKED! Center back gets a block.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Dink Chip Over the Diving Goalkeeper".to_string(),
                                attribute: AttributeType::Agility,
                                skill: SkillType::Shooting,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "DELIGHTFUL CHIP! Soft touch floats gently over the outstretched keeper!".to_string(),
                                critical_success_msg: Some("PURE CLASS DINK! Floats under the bar with supreme confidence!".to_string()),
                                minor_success_msg: Some("IN OFF CROSSBAR! Rattles the bar and crosses the line.".to_string()),
                                fail_msg: "SNATCHED! Keeper reaches high and claws it out of the air.".to_string(),
                                critical_fail_msg: Some("OVER THE BAR! Floated onto the roof of the net.".to_string()),
                                minor_fail_msg: Some("CLEARED! Defender heads off the line.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Disguised Square Pass for Teammate Tap-In".to_string(),
                                attribute: AttributeType::Vision,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 1,
                                player_target_number_modifier: -1,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "UNSELFISH ASSIST! You square it across the 6-yard box for an uncontested tap-in!".to_string(),
                                critical_success_msg: Some("CHAMPAGNE FOOTBALL! A disguised no-look pass walks the ball into the net!".to_string()),
                                minor_success_msg: Some("SCRAMBLE GOAL! Teammate bundles it home.".to_string()),
                                fail_msg: "CUT OUT! Defender slides in to intercept the square ball.".to_string(),
                                critical_fail_msg: Some("COUNTERED! Turnover inside the opponent box.".to_string()),
                                minor_fail_msg: Some("DEFLECTED FOR CORNER! Deflected over byline.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Backheel Flick into Bottom Corner".to_string(),
                                attribute: AttributeType::Agility,
                                skill: SkillType::Shooting,
                                npc_pool_modifier: 1,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 1,
                                situational_modifier_tag: None,
                                is_hidden: true,
                                min_perception: 4,
                                tactical_tag: Some("🌟 [TACTICAL VISION - AUDACIOUS FINISH]".to_string()),
                                success_msg: "MAGIC BACKHEEL! Cheeky flick spins delightfully past the wrong-footed keeper!".to_string(),
                                critical_success_msg: Some("PUSKAS CONTENDER! An outrageous no-look backheel nutmegs the keeper into the goal!".to_string()),
                                minor_success_msg: Some("DEFLECTED BACKHEEL! Sneaks over the line.".to_string()),
                                fail_msg: "MISTIMED FLICK! You scuff the backheel wide.".to_string(),
                                critical_fail_msg: Some("AIR FLICK! Complete miss of the ball.".to_string()),
                                minor_fail_msg: Some("SAVED! Keeper smothers.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                        ],
                    })),
                },
                OpportunityAction {
                    text: "Drive Forward with Speed".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Dribbling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "BREAKTHROUGH! You blow past the midfield line into open space towards goal!".to_string(),
                    critical_success_msg: Some("UNSTOPPABLE RUN! You weave past two midfielders and arrive at the edge of the box in prime shooting position!".to_string()),
                    minor_success_msg: Some("TERRITORY GAINED! You push the opponent back and win a tactical throw-in.".to_string()),
                    fail_msg: "STOPPED! You get crowded out by two recovering defensive midfielders.".to_string(),
                    critical_fail_msg: Some("DISPOSSESSED! Stripped cleanly in transition.".to_string()),
                    minor_fail_msg: Some("TACKLED! Ball poked out of play.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Diagonal Long Switch to Unmarked Winger".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Passing,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "RAKING SWITCH! A sweeping 50-yard crossfield ball lands softly onto your winger's boots.".to_string(),
                    critical_success_msg: Some("PING OF DREAMS! Pinpoint switch leaves the isolated fullback helpless!".to_string()),
                    minor_success_msg: Some("COMPLETED! Winger controls on the touchline.".to_string()),
                    fail_msg: "OVERCOOKED! Sails out for an opponent throw-in.".to_string(),
                    critical_fail_msg: Some("INTERCEPTED FLANK! Cut out by opponent winger.".to_string()),
                    minor_fail_msg: Some("CONTESTED! Fullback heads away.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Hold Up Play & Wait for Overlapping Fullback".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "PATIENT ORCHESTRATION! You shield the ball and slip a delicious overlap pass to the sprinting fullback.".to_string(),
                    critical_success_msg: Some("MAESTRO! Perfect timing creates a 2v1 overload inside the box!".to_string()),
                    minor_success_msg: Some("RETAINED! Draws a tactical foul.".to_string()),
                    fail_msg: "CROWDED! You hold it too long and lose the ball.".to_string(),
                    critical_fail_msg: Some("DISPOSSESSED FROM BEHIND! Stolen in central midfield.".to_string()),
                    minor_fail_msg: Some("POKED OUT! Out for throw.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "No-Look Trivela Through-Ball".to_string(),
                    attribute: AttributeType::Vision,
                    skill: SkillType::Passing,
                    npc_pool_modifier: 1,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: true,
                    min_perception: 5,
                    tactical_tag: Some("🌟 [TACTICAL VISION - MASTERCLASS PLAY]".to_string()),
                    success_msg: "OUTSIDE-OF-THE-BOOT MAGIC! The trivela curve wrong-foots three defenders and finds your runner!".to_string(),
                    critical_success_msg: Some("PURE GENIUS! A jaw-dropping no-look trivela pass curls delightfully around the keeper straight to your striker's tap-in!".to_string()),
                    minor_success_msg: Some("AUDACIOUS! The unorthodox curve confuses the defense enough to force an error.".to_string()),
                    fail_msg: "MISJUDGED CURVE! The trivela spins off the outside of your boot out of play.".to_string(),
                    critical_fail_msg: Some("EMBARRASSING ERROR! Ball shanks sideways into an opposing counter.".to_string()),
                    minor_fail_msg: Some("CUT OUT! Keeper anticipated the spin and gathered.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
            ],
        },
        Opportunity {
            id: "mid_one_two_sequence".to_string(),
            title: "Midfield Pressing Trap".to_string(),
            description: "Two opposing midfielders press you aggressively near the center circle.".to_string(),
            allowed_positions: vec![PlayerPosition::Midfielder],
            baseline_npc_pool: 2,
            context_preamble: None,
            is_chain_step: false,
            chain_step_index: 1,
            min_shooting: None,
            simulated_leadup: None,
            leadups: vec![
                PrecursorLeadup::new(
                    "overcommitting_pressers",
                    "Overcommitting Midfield Pressers",
                    "Both midfielders dove in simultaneously, lunging with aggressive forward momentum!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Bypasses Diving Pressers".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Physical Turn".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Lob Over Lunges".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 0, reason_tag: "Draws Clear Foul".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Presser Legs Wide Open".to_string() },
                    ],
                ),
                PrecursorLeadup::new(
                    "disciplined_wall",
                    "Disciplined Defensive Stance",
                    "Opponents maintained disciplined positioning without lunging, waiting for your touch.",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Tighter Mark on 1-2".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Hold Possession".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Lobs Over Disciplined Wall".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Opponents Won't Bite".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Tight Legs".to_string() },
                    ],
                ),
            ],
            actions: vec![
                OpportunityAction {
                    text: "Quick One-Two Pass & Go".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Passing,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "CLEAN TIKITAKA! You lay the ball off and burst past both pressing players!".to_string(),
                    critical_success_msg: Some("RAPID COMBINATION! Sublime one-touch triangle that eliminates the entire midfield line!".to_string()),
                    minor_success_msg: Some("SCRAPPY RECEPT! You complete the pass under a heavy tackle.".to_string()),
                    fail_msg: "MISCOMMUNICATION! Teammate returns the pass behind your run.".to_string(),
                    critical_fail_msg: Some("TURNOVER! Return pass intercepted with defense unorganized.".to_string()),
                    minor_fail_msg: Some("HEAVY TOUCH! Ball deflects off your shin into touch.".to_string()),
                    next_step: None,
                    critical_next_step: Some(Box::new(Opportunity {
                        id: "mid_one_two_return".to_string(),
                        title: "Return Pass in the Pocket".to_string(),
                        description: "You sprinted past your marker and receive the return ball in the golden zone 20 yards from goal!".to_string(),
                        allowed_positions: vec![PlayerPosition::Midfielder],
                        baseline_npc_pool: 2,
                        context_preamble: Some("🔥 [CHAINED SEQUENCE - STEP 2: FINAL THIRD POCKET]".to_string()),
                        is_chain_step: true,
                        chain_step_index: 2,
                        min_shooting: None,
                        simulated_leadup: None,
                        leadups: vec![
                            PrecursorLeadup::new(
                                "bouncing_return",
                                "Bouncing Return on Favored Foot",
                                "The return pass bounced softly right onto your kicking foot with ideal spin!",
                                vec![
                                    PrecursorActionAdjustment { action_index: 0, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Picture-Perfect Trajectory".to_string() },
                                    PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Venomous Strike Setup".to_string() },
                                    PrecursorActionAdjustment { action_index: 2, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Slows Momentum".to_string() },
                                    PrecursorActionAdjustment { action_index: 3, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Overlap Option".to_string() },
                                ],
                            ),
                        ],
                        actions: vec![
                            OpportunityAction {
                                text: "Finesse Curler into the Side Netting".to_string(),
                                attribute: AttributeType::Composure,
                                skill: SkillType::Shooting,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 1,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "WHAT A GOAL! The curled strike bends inside the right post perfectly!".to_string(),
                                critical_success_msg: Some("UNREAL FINISH! Upper 90 top corner stanchion strike!".to_string()),
                                minor_success_msg: Some("GOAL! The keeper gets a palm to it but cannot prevent it crossing the line.".to_string()),
                                fail_msg: "WIDE! Curled just past the far post.".to_string(),
                                critical_fail_msg: Some("BLOCKED & COUNTERED! Shot charged down immediately.".to_string()),
                                minor_fail_msg: Some("SAVED! Keeper pushes it away for a corner.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "First-Time Power Blast from Edge of Box".to_string(),
                                attribute: AttributeType::Strength,
                                skill: SkillType::Shooting,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "THUNDERBOLT GOAL! Smashed off the crossbar and across the line!".to_string(),
                                critical_success_msg: Some("ROCKET OF THE SEASON! Pure power nearly rips the goal netting!".to_string()),
                                minor_success_msg: Some("BLASTED IN! Keeper ducks under the lightning drive!".to_string()),
                                fail_msg: "OFF TARGET! Smashed high over the crossbar into the stands.".to_string(),
                                critical_fail_msg: Some("HORROR MISS! Wild sliced strike.".to_string()),
                                minor_fail_msg: Some("SAVED! Keeper punches away.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Feint Shot and Dribble Around Covering Defender".to_string(),
                                attribute: AttributeType::Agility,
                                skill: SkillType::Dribbling,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "DUMMY GOAL! You fake the shot, sit the defender down, and roll into an open net!".to_string(),
                                critical_success_msg: Some("ICE COLD DUMMY! Defender and keeper both slide out of the stadium!".to_string()),
                                minor_success_msg: Some("DEFLECTED GOAL! Scuffed shot sneaks in.".to_string()),
                                fail_msg: "TACKLED! Defender stays on his feet and blocks your cut.".to_string(),
                                critical_fail_msg: Some("DISPOSSESSED! Lost possession in the box.".to_string()),
                                minor_fail_msg: Some("BLOCKED! Out for corner.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Touch & Slip-Through to Runner on Overlap".to_string(),
                                attribute: AttributeType::Vision,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 1,
                                player_target_number_modifier: -1,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "ASSIST OF DREAMS! A disguised poke puts your runner clear for an easy goal!".to_string(),
                                critical_success_msg: Some("SURGICAL PLAY! Unselfish vision creates a guaranteed team goal!".to_string()),
                                minor_success_msg: Some("COMPLETED! Winger scores from narrow angle.".to_string()),
                                fail_msg: "INTERCEPTED! Sweeper anticipates the pass.".to_string(),
                                critical_fail_msg: Some("TURNOVER! Opponent breaks away.".to_string()),
                                minor_fail_msg: Some("CUT OUT! Keeper gathers.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "First-Time Trivela into Upper Stanchion".to_string(),
                                attribute: AttributeType::Vision,
                                skill: SkillType::Shooting,
                                npc_pool_modifier: 1,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 1,
                                situational_modifier_tag: None,
                                is_hidden: true,
                                min_perception: 4,
                                tactical_tag: Some("🌟 [TACTICAL VISION - TRIVELA WONDER]".to_string()),
                                success_msg: "TRIVELA GOLAZO! Outside of the boot strike curves past the keeper into top bins!".to_string(),
                                critical_success_msg: Some("UNBELIEVABLE TRIVELA SCREAMER! An extraordinary strike bending into the top 90 stanchion!".to_string()),
                                minor_success_msg: Some("DEFLECTED TRIVELA! Spins past the keeper.".to_string()),
                                fail_msg: "MISJUDGED SPIN! Ball curves wide of the far post.".to_string(),
                                critical_fail_msg: Some("SHANKED! Ball spins out for a throw-in.".to_string()),
                                minor_fail_msg: Some("SAVED! Keeper parries wide.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                        ],
                    })),
                },
                OpportunityAction {
                    text: "Body Shield & Spin Away".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Dribbling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "POWERFUL TURN! You hold off the challenger with your shoulder and spin into open field.".to_string(),
                    critical_success_msg: Some("BULLDOZER PLAY! You shrug off both midfielders and charge straight down the middle!".to_string()),
                    minor_success_msg: Some("FOUL WON! You draw a whistle and win a free kick.".to_string()),
                    fail_msg: "OVERPOWERED! The defenders sandwich you and poke the ball free.".to_string(),
                    critical_fail_msg: Some("DISPOSSESSED HARD! Stripped in front of your back four.".to_string()),
                    minor_fail_msg: Some("TRIPPED! No foul given, ball rolls loose.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "First-Touch Looped Pass over Pressing Line".to_string(),
                    attribute: AttributeType::Vision,
                    skill: SkillType::Passing,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "DELICATE LOB! You float the ball over both lunging players into your teammate's path.".to_string(),
                    critical_success_msg: Some("CHIP MASTER! A deft touch completely takes two opponents out of the game!".to_string()),
                    minor_success_msg: Some("COMPLETED! Teammate heads it forward.".to_string()),
                    fail_msg: "UNDERHIT LOB! Headed away by the pressing midfielder.".to_string(),
                    critical_fail_msg: Some("CHARGED DOWN! Blocked lob sets up an immediate opponent counter!".to_string()),
                    minor_fail_msg: Some("OUT OF BOUNDS! Overhit into touch.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Draw the Challenge & Win Free Kick".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 1,
                    player_target_number_modifier: -1,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "VETERAN SAVVY! You shield the ball, feel contact, and draw an obvious whistle.".to_string(),
                    critical_success_msg: Some("TACTICAL FOUL WON & YELLOW CARD! You bait the opponent into an aggressive lunge; referee books him!".to_string()),
                    minor_success_msg: Some("WHISTLE WON! Free kick awarded in midfield.".to_string()),
                    fail_msg: "NO FOUL! Referee waves play on as you go to ground.".to_string(),
                    critical_fail_msg: Some("TURNOVER! Opponent counter-attacks while you're on the turf!".to_string()),
                    minor_fail_msg: Some("DISPOSSESSED! Stripped legally.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Nutmeg Flick through Presser's Legs".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Dribbling,
                    npc_pool_modifier: 1,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 1,
                    situational_modifier_tag: None,
                    is_hidden: true,
                    min_perception: 4,
                    tactical_tag: Some("🌟 [TACTICAL VISION - AUDACIOUS NUTMEG]".to_string()),
                    success_msg: "NUTMEG! You roll the ball between the onrushing midfielder's legs and collect it on the other side!".to_string(),
                    critical_success_msg: Some("SENSATIONAL MEG! Humiliates both pressing midfielders and ignites a huge cheer from the crowd!".to_string()),
                    minor_success_msg: Some("FOUL WON ON NUTMEG! Presser trips you after being beaten.".to_string()),
                    fail_msg: "CLOSED LEGS! Presser snaps his legs shut and blocks the ball.".to_string(),
                    critical_fail_msg: Some("DISPOSSESSED! Trapped in possession in central midfield.".to_string()),
                    minor_fail_msg: Some("DEFLECTED TOUCH! Out for throw.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
            ],
        },

        // =========================================================================
        // WINGER SCENARIOS
        // =========================================================================
        Opportunity {
            id: "wgr_flank_takeon".to_string(),
            title: "Flank 1v1 Isolation".to_string(),
            description: "You receive a wide ball hugging the touchline with 1v1 isolation against the opponent fullback.".to_string(),
            allowed_positions: vec![PlayerPosition::Winger],
            baseline_npc_pool: 2,
            context_preamble: None,
            is_chain_step: false,
            chain_step_index: 1,
            min_shooting: None,
            simulated_leadup: None,
            leadups: vec![
                PrecursorLeadup::new(
                    "fullback_yellow_card",
                    "Fullback on Yellow Card & Hesitant",
                    "The opponent fullback is on a yellow card, backing off nervously and afraid to lunge!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Fullback Backs Off on Pace".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Ample Space to Cut".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Physical Advantage".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Early Cross".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Audacious Flair Freeze".to_string() },
                    ],
                ),
                PrecursorLeadup::new(
                    "fullback_showing_outside",
                    "Fullback Over-Committed Inside",
                    "The defender planted his body to block the inside cut, giving up the entire outside touchline!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 0, reason_tag: "Takes Outside Corridor".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: -2, npc_dice_delta: 1, target_number_delta: 1, tier_shift_delta: -1, reason_tag: "Cutting Directly into Defender".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Physical Touch".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Deep Cross Unchallenged".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Rabona Wraps Around Stance".to_string() },
                    ],
                ),
            ],
            actions: vec![
                OpportunityAction {
                    text: "Explosive Pace Burst Down the Wing".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Dribbling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "LEFT FOR DEAD! You blow past the fullback on the outside and reach the byline!".to_string(),
                    critical_success_msg: Some("LIGHTNING SPRINT! Fullback left trailing as you reach the six-yard box with multiple attacking options!".to_string()),
                    minor_success_msg: Some("CORNER WON! Defender manages a desperate slide to deflect the ball over the touchline.".to_string()),
                    fail_msg: "TACKLED! The fullback stays on his feet and blocks your run with a solid slide.".to_string(),
                    critical_fail_msg: Some("OUT OF BOUNDS & COUNTERED! You run the ball out of play cheaply.".to_string()),
                    minor_fail_msg: Some("BLOCKED! Forced back to your fullback.".to_string()),
                    next_step: None,
                    critical_next_step: Some(Box::new(Opportunity {
                        id: "wgr_cross_delivery".to_string(),
                        title: "Byline Cross Delivery".to_string(),
                        description: "You've burned the fullback and have a clear view across the opponent's 6-yard box!".to_string(),
                        allowed_positions: vec![PlayerPosition::Winger],
                        baseline_npc_pool: 2,
                        context_preamble: Some("🔥 [CHAINED SEQUENCE - STEP 2: DANGEROUS DELIVERY]".to_string()),
                        is_chain_step: true,
                        chain_step_index: 2,
                        min_shooting: None,
                        simulated_leadup: None,
                        leadups: vec![
                            PrecursorLeadup::new(
                                "striker_blindside_dart",
                                "Striker Making Late Blindside Dart",
                                "Your striker sprinted around the blindside of the central defender at the far post!",
                                vec![
                                    PrecursorActionAdjustment { action_index: 0, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Striker in Stride at Back Post".to_string() },
                                    PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Low Driven Delivery".to_string() },
                                    PrecursorActionAdjustment { action_index: 2, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Floated Cross".to_string() },
                                    PrecursorActionAdjustment { action_index: 3, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Near Post Covered".to_string() },
                                ],
                            ),
                        ],
                        actions: vec![
                            OpportunityAction {
                                text: "Whipped Cross to the Far Post".to_string(),
                                attribute: AttributeType::Vision,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 1,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "GOAL! A delicious cross is nodded in emphatically at the far post!".to_string(),
                                critical_success_msg: Some("ASSIST OF THE SEASON! A pinpoint dipping cross that leaves the keeper stranded!".to_string()),
                                minor_success_msg: Some("SCRAMBLE GOAL! Cross spills loose in the goalmouth and is bundled home!".to_string()),
                                fail_msg: "OVERHIT! The cross floats past everyone and out for a throw.".to_string(),
                                critical_fail_msg: Some("CAUGHT! Goalkeeper plucks the ball out of the air comfortably.".to_string()),
                                minor_fail_msg: Some("HEADED CLEAR! Center back nods away.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Low Driven Pull-Back to the Penalty Spot".to_string(),
                                attribute: AttributeType::Composure,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "CUTBACK GOAL! Low driven cross swept into the bottom corner by your trailing midfielder!".to_string(),
                                critical_success_msg: Some("TACTICAL PERFECTION! Precision pull-back completely bypasses all 4 defenders!".to_string()),
                                minor_success_msg: Some("DEFLECTED IN! Hits a retreating defender into the net!".to_string()),
                                fail_msg: "BLOCKED! Sliding defender intercepts the pull-back.".to_string(),
                                critical_fail_msg: Some("CLEARED & COUNTERED! Opponent launches a break from the blocked cross.".to_string()),
                                minor_fail_msg: Some("CORNER CONCEDED! Deflected over end line.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Floated High Cross to the Back Post Header".to_string(),
                                attribute: AttributeType::Strength,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "TOWERING HEADER GOAL! Hanging ball powered home at the back post!".to_string(),
                                critical_success_msg: Some("BULLET HEADER! Sensational lofted delivery met with thunderous header!".to_string()),
                                minor_success_msg: Some("SCRAPPY GOAL! Knocked down and poked in.".to_string()),
                                fail_msg: "CLAIMED! Goalkeeper rises above everyone to catch safely.".to_string(),
                                critical_fail_msg: Some("OVERHIT HIGH! Floated out of the stadium.".to_string()),
                                minor_fail_msg: Some("HEADED WIDE! Nodded wide of post.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Near-Post Drill to Force Keeper Blunder".to_string(),
                                attribute: AttributeType::Agility,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 0,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 0,
                                situational_modifier_tag: None,
                                is_hidden: false,
                                min_perception: 0,
                                tactical_tag: None,
                                success_msg: "OWN GOAL / NEAR POST GOAL! Fierce low drive deflects off the keeper into the net!".to_string(),
                                critical_success_msg: Some("NEAR POST ROCKET! Blasted past the keeper from a tight angle!".to_string()),
                                minor_success_msg: Some("POKED IN! Striker turns it in at near post.".to_string()),
                                fail_msg: "SMOTHERED! Keeper smothers at near post.".to_string(),
                                critical_fail_msg: Some("SIDE NETTING! Smashed into outside side-netting.".to_string()),
                                minor_fail_msg: Some("CORNER GIVEN! Parried away.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                            OpportunityAction {
                                text: "Outside-Foot Curler around Center Back".to_string(),
                                attribute: AttributeType::Vision,
                                skill: SkillType::Passing,
                                npc_pool_modifier: 1,
                                player_dice_modifier: 0,
                                player_target_number_modifier: 0,
                                outcome_tier_shift: 1,
                                situational_modifier_tag: None,
                                is_hidden: true,
                                min_perception: 4,
                                tactical_tag: Some("🌟 [TACTICAL VISION - OUTSIDE-FOOT CROSS]".to_string()),
                                success_msg: "MAGIC TRIVELA CROSS! The ball curls tantalizingly around the outstretched defender for a tap-in!".to_string(),
                                critical_success_msg: Some("WORLD-CLASS CROSS! A jaw-dropping outside-foot curler leaves the entire defense watching in awe!".to_string()),
                                minor_success_msg: Some("DEFLECTED GOAL! Scrambled in off the far post.".to_string()),
                                fail_msg: "OVERCURLED! The trivela curls out of play behind the goal.".to_string(),
                                critical_fail_msg: Some("WASTED FLAIR! Sliced wildly into the crowd.".to_string()),
                                minor_fail_msg: Some("GATHERED! Keeper claims the spin.".to_string()),
                                next_step: None,
                                critical_next_step: None,
                            },
                        ],
                    })),
                },
                OpportunityAction {
                    text: "Cut Inside on Strong Foot".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Dribbling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "SLICK FEINT! You drop a shoulder, cut inside across the box, and open up shooting space!".to_string(),
                    critical_success_msg: Some("MAGICIAN ON THE WING! You sit the defender down with a vicious cutback and face an open net!".to_string()),
                    minor_success_msg: Some("LOCKED DOWN! You create just enough space to recycle possession backward.".to_string()),
                    fail_msg: "READ LIKE A BOOK! The defender anticipates the cut inside and strips the ball.".to_string(),
                    critical_fail_msg: Some("DISPOSSESSED! Direct counter-attack down your vacated flank.".to_string()),
                    minor_fail_msg: Some("CROWDED OUT! Shot blocked by a second defender.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Power Past Defender along Touchline".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Dribbling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "BULLDOZED FLANK! You muscle the defender aside and power towards the penalty box!".to_string(),
                    critical_success_msg: Some("UNSTOPPABLE TANK! You brush the fullback off like a ragdoll and enter the box!".to_string()),
                    minor_success_msg: Some("THROW WON! Won a deep attacking throw.".to_string()),
                    fail_msg: "BLOCKED OFF! Fullback holds his ground and shields you out of bounds.".to_string(),
                    critical_fail_msg: Some("FOUL COMMITTED! Clumsy barge concedes free kick.".to_string()),
                    minor_fail_msg: Some("OUT FOR GOAL KICK! Shepherded away.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Early Inswinging Cross from Deep".to_string(),
                    attribute: AttributeType::Vision,
                    skill: SkillType::Passing,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "EARLY CROSS! Whipped from 35 yards out right between the goalkeeper and retreating defense!".to_string(),
                    critical_success_msg: Some("CORRIDOR OF UNCERTAINTY! Striker touches home a dream early delivery!".to_string()),
                    minor_success_msg: Some("FLICKED IN! Glanced in off defender's back.".to_string()),
                    fail_msg: "OVERHIT! Floats harmlessly into the goalkeeper's gloves.".to_string(),
                    critical_fail_msg: Some("CLEARED EASILY! Center back heads away.".to_string()),
                    minor_fail_msg: Some("BLOCKED! Blocked out for throw.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Rabona Cross to Far Post Runner".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Passing,
                    npc_pool_modifier: 1,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: true,
                    min_perception: 4,
                    tactical_tag: Some("🌟 [TACTICAL VISION - FLAIR MOVE]".to_string()),
                    success_msg: "RABONA PERFECTION! You wrap your kicking leg behind your plant leg and deliver a looping beauty!".to_string(),
                    critical_success_msg: Some("STUNNING RABONA ASSIST! An audacious rabona cross that drops inch-perfect for a volleyed goal!".to_string()),
                    minor_success_msg: Some("SPECTACULAR EFFORT! Defenders frozen by the flair as ball drops in the mixer.".to_string()),
                    fail_msg: "TRIPPED UP! You tangle your own legs trying the rabona and scuff it wide.".to_string(),
                    critical_fail_msg: Some("FAILED FLAIR! Mishit completely, triggering jeers from opposing fans.".to_string()),
                    minor_fail_msg: Some("OVERHIT! Rabona sails over the crossbar.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
            ],
        },

        // =========================================================================
        // STRIKER SCENARIOS
        // =========================================================================
        Opportunity {
            id: "st_box_poach".to_string(),
            title: "Penalty Box Poaching Chance".to_string(),
            description: "A loose ball deflects into the penalty box. A central defender is lunging to block your path.".to_string(),
            allowed_positions: vec![PlayerPosition::Striker],
            baseline_npc_pool: 2,
            context_preamble: None,
            is_chain_step: false,
            chain_step_index: 1,
            min_shooting: None,
            simulated_leadup: None,
            leadups: vec![
                PrecursorLeadup::new(
                    "keeper_parry_rebound",
                    "Goalkeeper Parried Loose Rebound",
                    "The goalkeeper spilled a long shot directly into the danger zone with the goal wide open!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Blasted into Net".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Overcomplicates Simple Tap-in".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Fastest Route to Open Net".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Near Post Run".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Acrobatic Attempt".to_string() },
                    ],
                ),
                PrecursorLeadup::new(
                    "high_aerial_pop",
                    "High Contested Aerial Ball in the 6-Yard Box",
                    "A wild deflection popped the ball 8 feet up into the air directly in front of the crossbar!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: -2, npc_dice_delta: 1, target_number_delta: 1, tier_shift_delta: -1, reason_tag: "Ball Too High for Foot".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Cannot Dribble Aerial Ball".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: -2, npc_dice_delta: 0, target_number_delta: 1, tier_shift_delta: 0, reason_tag: "Cannot Toe-Poke".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Towering Aerial Leap".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Acrobatic Bicycle Setup".to_string() },
                    ],
                ),
            ],
            actions: vec![
                OpportunityAction {
                    text: "Power Shot into Top Corner".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Shooting,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "GOAL! You blast the ball past the keeper into the roof of the net!".to_string(),
                    critical_success_msg: Some("WORLD-CLASS STRIKE! A ferocious thunderbolt that almost tears the net off the frame!".to_string()),
                    minor_success_msg: Some("DEFLECTED GOAL! Shot hits the defender's shin, wrong-foots the keeper, and trickles in!".to_string()),
                    fail_msg: "BLOCKED! The rushing defender throws his body in front of the shot!".to_string(),
                    critical_fail_msg: Some("HIGH & WIDE! Leaned back and sent it into the second tier.".to_string()),
                    minor_fail_msg: Some("SAVED! Keeper parries it away for a corner.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Feint & Dribble Past Keeper".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Dribbling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "BRILLIANT! You wrong-foot the keeper with a slick feint and roll the ball into an empty net!".to_string(),
                    critical_success_msg: Some("ICE IN YOUR VEINS! You leave the keeper on his hands and knees before tapping it in calmly!".to_string()),
                    minor_success_msg: Some("PENNED WIDE! You round the keeper but are forced to take a difficult angled shot.".to_string()),
                    fail_msg: "SMOTHERED! The goalkeeper times his dive perfectly and clutches the ball from your feet.".to_string(),
                    critical_fail_msg: Some("DIVING REACTION! You get dispossessed and turn over possession.".to_string()),
                    minor_fail_msg: Some("PUSHED OUT! Forced over the end line for a goal kick.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "First-Time Toe-Poke into Bottom Corner".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Shooting,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "POACHER'S INSTINCT! A lightning toe-poke stuns the keeper and trickles inside the post!".to_string(),
                    critical_success_msg: Some("CLINICAL POACH! Instant reaction poking the loose ball into the side netting!".to_string()),
                    minor_success_msg: Some("BOUNCING GOAL! Bounces off the keeper's shin and rolls across the line.".to_string()),
                    fail_msg: "SAVED! Keeper extends a trailing boot and blocks the poke.".to_string(),
                    critical_fail_msg: Some("SCUFFED WIDE! Poked wide of the empty net.".to_string()),
                    minor_fail_msg: Some("CLEARED! Defender clears off the goal line.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Near-Post Dash & Darting Header".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "GLANCING HEADER GOAL! You dart in front of the center back and nod into the top corner!".to_string(),
                    critical_success_msg: Some("BULLET DARTING HEADER! Unstoppable header kisses the underside of the bar!".to_string()),
                    minor_success_msg: Some("BOUNCED IN! Header hits the turf and bounces over the keeper.".to_string()),
                    fail_msg: "OUT-JUMPED! Center back leaps higher and nods away.".to_string(),
                    critical_fail_msg: Some("HEADED OVER! Sits on top of the crossbar.".to_string()),
                    minor_fail_msg: Some("SAVED! Keeper palms over.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Overhead Bicycle Kick".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Shooting,
                    npc_pool_modifier: 1,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: true,
                    min_perception: 5,
                    tactical_tag: Some("🌟 [TACTICAL VISION - PUSKAS NOMINEE]".to_string()),
                    success_msg: "GOLAZO! An acrobatic bicycle kick stuns the entire stadium and flies into the top stanchion!".to_string(),
                    critical_success_msg: Some("GOAL OF THE CENTURY! A breathtaking airborne bicycle kick from 15 yards out explodes in off the crossbar!".to_string()),
                    minor_success_msg: Some("DEFLECTED BICYCLE! Volleyed off the defender's shoulder into the bottom corner!".to_string()),
                    fail_msg: "MIS-HIT! You catch the ball with your shin and it flies harmlessly wide.".to_string(),
                    critical_fail_msg: Some("AWKWARD FALL! Complete air-kick and you land awkwardly.".to_string()),
                    minor_fail_msg: Some("OFF TARGET! Sails wide of the right upright.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
            ],
        },
        Opportunity {
            id: "st_breakaway_1v1".to_string(),
            title: "Breakaway 1v1 on Goal".to_string(),
            description: "You beat the offside line and sprint clean through on goal with only the goalkeeper to beat!".to_string(),
            allowed_positions: vec![PlayerPosition::Striker],
            baseline_npc_pool: 2,
            context_preamble: None,
            is_chain_step: false,
            chain_step_index: 1,
            min_shooting: None,
            simulated_leadup: None,
            leadups: vec![
                PrecursorLeadup::new(
                    "keeper_rushing_out",
                    "Goalkeeper Committing Aggressively off Line",
                    "The opposing keeper panicked and rushed 15 yards off his line, leaving his goal completely unprotected!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Keeper Stranded off Line".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Keeper Spreading Big Low".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Rounds Sliding Keeper".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Near Post".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Feints Past Rushing Keeper".to_string() },
                    ],
                ),
                PrecursorLeadup::new(
                    "keeper_staying_grounded",
                    "Goalkeeper Rooted on Goal Line",
                    "The keeper refused to come out, staying glued to his line and giving you maximum time to pick your spot!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: -2, npc_dice_delta: 1, target_number_delta: 1, tier_shift_delta: -1, reason_tag: "Keeper Positioned to Catch Chip".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Picks Unopposed Bottom Corner".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "1v1 Dribble".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 0, reason_tag: "Disguised Placement".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Curler Around Rooted Keeper".to_string() },
                    ],
                ),
            ],
            actions: vec![
                OpportunityAction {
                    text: "Ice-Cold Chip Over the Keeper".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Shooting,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "CHIP GOAL! You dink the ball delightfully over the diving keeper's head into the net!".to_string(),
                    critical_success_msg: Some("AUDACIOUS CHIP! Perfect trajectory as it floats lazily under the crossbar with pure swagger!".to_string()),
                    minor_success_msg: Some("OFF THE WOODWORK & IN! Chip bounces off the underside of the crossbar and across the line!".to_string()),
                    fail_msg: "SNATCHED! The keeper reads the chip, reaches high, and claws it out of the air.".to_string(),
                    critical_fail_msg: Some("OVER THE CROSSBAR! The dink has too much juice and lands on the roof of the net.".to_string()),
                    minor_fail_msg: Some("CLEARED OFF THE LINE! Sweeper races back to hook the ball away.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Driven Low Shot Across the Face of Goal".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Shooting,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "GOAL! A venomous low drive into the bottom side netting!".to_string(),
                    critical_success_msg: Some("CLINICAL FINISH! Keeper didn't even move as the ball nestled into the corner!".to_string()),
                    minor_success_msg: Some("DEFLECTED IN! Hits the post and spins over the line.".to_string()),
                    fail_msg: "SAVED! Goalkeeper extends a trailing foot and blocks the low strike.".to_string(),
                    critical_fail_msg: Some("DRAGGED WIDE! You yank the shot wide of the far post.".to_string()),
                    minor_fail_msg: Some("CORNER GIVEN! Keeper deflects wide.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Round the Goalkeeper at Speed".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Dribbling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "ROUNDED! You touch the ball around the sliding keeper and walk it into the net!".to_string(),
                    critical_success_msg: Some("TOTAL HUMILIATION! You leave the keeper sliding into touch before rolling it home!".to_string()),
                    minor_success_msg: Some("SQUEEZED IN! Rounded wide and squeezed in off the far post.".to_string()),
                    fail_msg: "SMOTHERED! Keeper reads your touch and dives at your feet.".to_string(),
                    critical_fail_msg: Some("DIVED & BOOKED! You go down looking for a penalty; referee books you for simulation!".to_string()),
                    minor_fail_msg: Some("OUT OF BOUNDS! Heavy touch over end line.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Slot into Near Post with Disguised Eyes".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "NO-LOOK PLACEMENT! You stare down the far post and roll it inside the near post!".to_string(),
                    critical_success_msg: Some("DISGUISE MASTERCLASS! Wrong-foots the keeper completely as he dives the wrong way!".to_string()),
                    minor_success_msg: Some("OFF KEEPER'S GLOVE & IN! Power carries it over the line.".to_string()),
                    fail_msg: "READ! Keeper stayed home at the near post and blocked.".to_string(),
                    critical_fail_msg: Some("HIT THE POST! Smashed against the outside of the upright.".to_string()),
                    minor_fail_msg: Some("PARRIED WIDE! Out for corner.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Stepover Feint to Send Keeper Sliding".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Dribbling,
                    npc_pool_modifier: 1,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 1,
                    situational_modifier_tag: None,
                    is_hidden: true,
                    min_perception: 4,
                    tactical_tag: Some("🌟 [TACTICAL VISION - STEPOVER MASTER]".to_string()),
                    success_msg: "VICIOUS STEPOVER! A double stepover freezes the keeper on his goal line before you blast into the roof!".to_string(),
                    critical_success_msg: Some("RONALDO CHOP & FINISH! A sensational chop sends the keeper flying before an effortless tap-in!".to_string()),
                    minor_success_msg: Some("FOUL WON / PENALTY! Keeper brought you down trying to recover.".to_string()),
                    fail_msg: "TANGLED FEET! You lose balance during the stepovers and lose the ball.".to_string(),
                    critical_fail_msg: Some("DISPOSSESSED! Lost cleanly to the recovering sweeper.".to_string()),
                    minor_fail_msg: Some("BLOCKED! Keeper gathers.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
            ],
        },

        // =========================================================================
        // SHARED SCENARIOS (ALL POSITIONS - PENALTY REQUIRES SHOOTING >= 3)
        // =========================================================================
        Opportunity {
            id: "shared_penalty_kick".to_string(),
            title: "Late Match Penalty Kick".to_string(),
            description: "A crucial penalty kick! The stadium is deafening and the goalkeeper tries intense mind games.".to_string(),
            allowed_positions: vec![], // Shared for all outfield positions with shooting capability
            baseline_npc_pool: 2,
            context_preamble: None,
            is_chain_step: false,
            chain_step_index: 1,
            min_shooting: Some(3), // Penalty taking requires at least 3 Shooting skill
            simulated_leadup: None,
            leadups: vec![
                PrecursorLeadup::new(
                    "keeper_leaning_early",
                    "Goalkeeper Leaning Pre-Emptively Left",
                    "The goalkeeper twitched and committed his weight early towards his left corner!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Finds Open Corner".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Pure Power Beats Dive".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Stutter Step".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Shoots Against Keeper Lean".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Panenka over Early Dive".to_string() },
                    ],
                ),
                PrecursorLeadup::new(
                    "keeper_taunting_center",
                    "Goalkeeper Taunting & Staying Grounded",
                    "The keeper is aggressively jumping on the goal line, refusing to commit early to any corner!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Corner Placement".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Roof of Net (Unstoppable)".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 0, reason_tag: "Breaks Keeper Concentration".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Driven Low".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: -2, npc_dice_delta: 1, target_number_delta: 1, tier_shift_delta: -1, reason_tag: "Keeper Central (Panenka Extreme Risk!)".to_string() },
                    ],
                ),
            ],
            actions: vec![
                OpportunityAction {
                    text: "Ice-Cold Placement to the Bottom Corner".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Shooting,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "MATCH WINNER! You calmly roll it off the inside of the post as the keeper dives the wrong way!".to_string(),
                    critical_success_msg: Some("NERVES OF STEEL! Perfect millimeter placement kissing the side netting!".to_string()),
                    minor_success_msg: Some("GOAL! Keeper guessed right and got fingers on it, but couldn't keep it out!".to_string()),
                    fail_msg: "SAVED! The keeper guesses right and claws it off the goal line!".to_string(),
                    critical_fail_msg: Some("DENIED! Weak shot easily smothered by the keeper.".to_string()),
                    minor_fail_msg: Some("OFF THE POST! Ball rattles the upright and bounces clear.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Roof of the Net Power Strike".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Shooting,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "THUNDERBOLT! The keeper barely flinches as the ball nearly rips through the net!".to_string(),
                    critical_success_msg: Some("ROCKET PENALTY! Pure power crashing off the underside of the bar into the roof of the net!".to_string()),
                    minor_success_msg: Some("BLASTED HOME! Keeper ducks away from the rocket shot!".to_string()),
                    fail_msg: "OVER THE BAR! The ball sails high into the stands!".to_string(),
                    critical_fail_msg: Some("HORROR MISS! Smashed high over the crossbar into row Z!".to_string()),
                    minor_fail_msg: Some("CROSSBAR! Ball rattles the woodwork and rebounds away.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Stutter-Step Run-Up to Freeze Keeper".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Shooting,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "FROZEN KEEPER! You stutter on the run-up, send the keeper to his knees, and pass it in!".to_string(),
                    critical_success_msg: Some("MASTER OF TIMING! Sits the keeper down effortlessly before slotting into the opposite side!".to_string()),
                    minor_success_msg: Some("IN OFF POST! Bounces in off the woodwork.".to_string()),
                    fail_msg: "CAUGHT OUT! Stutter disrupts your own momentum and you scuff the shot.".to_string(),
                    critical_fail_msg: Some("DOUBLE TOUCH FOUL! Slipped on the turf and kicked the ball twice!".to_string()),
                    minor_fail_msg: Some("SAVED! Keeper held his ground and saved.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Driven Low Blast Inside the Post".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "DRILL PENALTY! Hard and low right into the bottom corner side netting!".to_string(),
                    critical_success_msg: Some("CLINICAL DRILL! Perfect power and precision whistling past the diving keeper!".to_string()),
                    minor_success_msg: Some("DEFLECTED GOAL! Squeaks under the keeper's armpit.".to_string()),
                    fail_msg: "SAVED! Keeper gets low quickly and blocks.".to_string(),
                    critical_fail_msg: Some("DRAGGED WIDE! Pulled wide of the post.".to_string()),
                    minor_fail_msg: Some("PARRIED! Out for corner.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "The Panenka Chip Down the Center".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Shooting,
                    npc_pool_modifier: 1,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: true,
                    min_perception: 4,
                    tactical_tag: Some("🌟 [TACTICAL VISION - AUDACIOUS PENALTY]".to_string()),
                    success_msg: "AUDACIOUS PANENKA! The keeper dives hopelessly aside while your chip floats gently down the middle!".to_string(),
                    critical_success_msg: Some("ABSOLUTE COLD-BLOODED PANENKA! Keeper completely humiliated as the soft chip crosses the line with swagger!".to_string()),
                    minor_success_msg: Some("PANENKA GOAL! Keeper almost recovers but the ball trickles in!".to_string()),
                    fail_msg: "EMBARRASSED! The keeper stays standing and catches your soft chip without moving an inch.".to_string(),
                    critical_fail_msg: Some("HORROR PANENKA! Keeper catches it effortlessly and mocks your attempt.".to_string()),
                    minor_fail_msg: Some("TIPPED OVER! Keeper reaches up to tip the chip over the bar.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
            ],
        },
        Opportunity {
            id: "shared_corner_kick".to_string(),
            title: "Dangerous Corner Kick".to_string(),
            description: "A swinging corner kick curves towards the edge of the six-yard box.".to_string(),
            allowed_positions: vec![
                PlayerPosition::Striker,
                PlayerPosition::Winger,
                PlayerPosition::Midfielder,
                PlayerPosition::Defender,
            ], // Outfield shared
            baseline_npc_pool: 2,
            context_preamble: None,
            is_chain_step: false,
            chain_step_index: 1,
            min_shooting: None,
            simulated_leadup: None,
            leadups: vec![
                PrecursorLeadup::new(
                    "pinpoint_arc",
                    "Pinpoint Inswinging Arc on 6-Yard Box",
                    "The corner kick came in on a vicious, dipping arc right onto the forehead of the runners!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Perfect Aerial Trajectory".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Drop Volley".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Glancing Flick Target".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Air Ball".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Back Post Scissor Volley".to_string() },
                    ],
                ),
                PrecursorLeadup::new(
                    "bobbling_mixer_scramble",
                    "Deflected Bobbling Delivery into the Mixer",
                    "The corner took a deflection off a defender's shoulder and is pinballing loose on the penalty spot!",
                    vec![
                        PrecursorActionAdjustment { action_index: 0, player_dice_delta: -2, npc_dice_delta: 1, target_number_delta: 1, tier_shift_delta: -1, reason_tag: "Ball Below Head Height".to_string() },
                        PrecursorActionAdjustment { action_index: 1, player_dice_delta: 1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "First-Time Instinct Strike".to_string() },
                        PrecursorActionAdjustment { action_index: 2, player_dice_delta: -1, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Scramble Ball".to_string() },
                        PrecursorActionAdjustment { action_index: 3, player_dice_delta: 2, npc_dice_delta: 0, target_number_delta: -1, tier_shift_delta: 1, reason_tag: "Scrappy Goalmouth Duel".to_string() },
                        PrecursorActionAdjustment { action_index: 4, player_dice_delta: 0, npc_dice_delta: 0, target_number_delta: 0, tier_shift_delta: 0, reason_tag: "Traffic Volley".to_string() },
                    ],
                ),
            ],
            actions: vec![
                OpportunityAction {
                    text: "Outmuscle the Defense for a Bullet Header".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "BULLET HEADER! You leap over the defender and crash the ball off the crossbar and in!".to_string(),
                    critical_success_msg: Some("TOWERING HEADER! An emphatic aerial duel won with authority, powering home the set piece!".to_string()),
                    minor_success_msg: Some("GLANCED GOAL! A glancing header bounces through a sea of legs into the net!".to_string()),
                    fail_msg: "BEATEN IN AIR! The tall center back out-jumps you and heads clear.".to_string(),
                    critical_fail_msg: Some("CLEARED & COUNTERED! Defending team launches a lightning break from your missed header.".to_string()),
                    minor_fail_msg: Some("HEADED WIDE! Misses the far post by inches.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Side-Foot Volley on the Drop".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Shooting,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "STUNNING VOLLEY! Pure technique as your first-time strike flies into the side netting!".to_string(),
                    critical_success_msg: Some("SCREAMER VOLLEY! Perfect connection smashing the ball into the top corner on the full drop!".to_string()),
                    minor_success_msg: Some("DEFLECTED VOLLEY GOAL! Mis-hit bounces through traffic and in!".to_string()),
                    fail_msg: "MIS-HIT! You scuff the volley into the turf and it trickles wide.".to_string(),
                    critical_fail_msg: Some("SLICED HIGH! Sliced off the ankle into the crowd.".to_string()),
                    minor_fail_msg: Some("BLOCKED! Blocked by an onrushing defender.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Near-Post Glancing Header Flick".to_string(),
                    attribute: AttributeType::Composure,
                    skill: SkillType::Positioning,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "FLICKED GOAL! You glance it across the face of goal into the far side-netting!".to_string(),
                    critical_success_msg: Some("NEAR-POST BRILLIANCE! Deft flick leaves the keeper frozen on his line!".to_string()),
                    minor_success_msg: Some("BUNDLED IN! Flick creates a goalmouth scramble bundled over the line.".to_string()),
                    fail_msg: "GLANCED WIDE! The flick skims off your forehead wide of the far post.".to_string(),
                    critical_fail_msg: Some("CLEARED! Defender covers the far post line.".to_string()),
                    minor_fail_msg: Some("BLOCKED! Out for another corner.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Contested Scramble & Hook Clearance/Shot".to_string(),
                    attribute: AttributeType::Strength,
                    skill: SkillType::Tackling,
                    npc_pool_modifier: 0,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 0,
                    situational_modifier_tag: None,
                    is_hidden: false,
                    min_perception: 0,
                    tactical_tag: None,
                    success_msg: "SCRAPPY GOAL! You win the 50/50 scramble and toe the ball past the keeper!".to_string(),
                    critical_success_msg: Some("GOALMOUTH PREDATOR! You overpower two defenders and smash the loose ball into the net!".to_string()),
                    minor_success_msg: Some("FORCED OWN-GOAL! Defender scrambles the ball into his own net!".to_string()),
                    fail_msg: "DISPOSSESSED! The center back clears the loose ball out of danger.".to_string(),
                    critical_fail_msg: Some("FOUL IN BOX! Whistle blown for an offensive charge.".to_string()),
                    minor_fail_msg: Some("SAVED! Keeper smothers on the turf.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
                OpportunityAction {
                    text: "Scissor Kick Volley at Back Post".to_string(),
                    attribute: AttributeType::Agility,
                    skill: SkillType::Shooting,
                    npc_pool_modifier: 1,
                    player_dice_modifier: 0,
                    player_target_number_modifier: 0,
                    outcome_tier_shift: 1,
                    situational_modifier_tag: None,
                    is_hidden: true,
                    min_perception: 5,
                    tactical_tag: Some("🌟 [TACTICAL VISION - SCISSOR VOLLEY]".to_string()),
                    success_msg: "SCISSOR VOLLEY GOLAZO! Horizontal airborne strike smashes off the underside of the bar!".to_string(),
                    critical_success_msg: Some("UNBELIEVABLE SCISSOR KICK! A majestic mid-air scissor volley that will replay for years!".to_string()),
                    minor_success_msg: Some("DEFLECTED SCISSOR! Volley hits a defender and spins into the net!".to_string()),
                    fail_msg: "MISHIT SCISSOR! Sliced wide as you crash to the ground.".to_string(),
                    critical_fail_msg: Some("AIR KICK! Complete whiff on the scissor kick.".to_string()),
                    minor_fail_msg: Some("BLOCKED! Blocked out for corner.".to_string()),
                    next_step: None,
                    critical_next_step: None,
                },
            ],
        },
    ]
}

/// Event emitted to initiate a match.
#[derive(Event, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartMatchEvent;

/// Event emitted to unpause the clock and resume simulation.
#[derive(Event, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResumeMatchEvent;

/// Event emitted every time the match clock minute advances.
#[derive(Event, Debug, Clone, PartialEq, Eq)]
pub struct MatchClockUpdateEvent {
    pub minute: u8,
    pub commentary: String,
}

/// Event emitted when time reaches a pre-calculated trigger minute to present an Opportunity.
#[derive(Event, Debug, Clone, PartialEq)]
pub struct OpportunityEvent {
    pub minute: u8,
    pub opportunity: Opportunity,
}

/// Event emitted when the match reaches full time (90').
#[derive(Event, Debug, Clone, PartialEq)]
pub struct MatchEndEvent {
    pub final_state: MatchState,
}

/// Internal state resource of the Match Director.
#[derive(Resource, Debug, Clone)]
pub struct MatchDirectorState {
    pub trigger_minutes: Vec<u8>,
    pub is_paused: bool,
    pub tick_timer: Timer,
}

impl Default for MatchDirectorState {
    fn default() -> Self {
        Self {
            trigger_minutes: Vec::new(),
            is_paused: false,
            // 250ms per minute tick baseline gives a comfortable, readable console pacing
            tick_timer: Timer::new(Duration::from_millis(250), TimerMode::Repeating),
        }
    }
}

/// Generates `n` distinct sorted trigger minutes uniformly across the match duration.
pub fn generate_trigger_minutes<R: Rng + ?Sized>(rng: &mut R, count: u8, max_minute: u8) -> Vec<u8> {
    if count == 0 || max_minute <= 1 {
        return Vec::new();
    }

    let mut possible: Vec<u8> = (1..max_minute).collect();
    possible.shuffle(rng);

    let take_count = (count as usize).min(possible.len());
    let mut triggers: Vec<u8> = possible.into_iter().take(take_count).collect();
    triggers.sort_unstable();
    triggers
}

/// Picks the scenario to present: filters the catalog by position and skill
/// gates, then draws at random. Falls back to the whole catalog when nothing
/// matches the player.
///
/// Shared by [`match_clock_system`] and the web frontend.
pub fn pick_scenario<'a, R: Rng + ?Sized>(
    rng: &mut R,
    scenarios: &'a [Opportunity],
    position: PlayerPosition,
    skills: &Skills,
) -> Option<&'a Opportunity> {
    let matching: Vec<&Opportunity> = scenarios
        .iter()
        .filter(|opp| opp.matches_player(position, skills))
        .collect();

    if !matching.is_empty() {
        matching.choose(rng).copied()
    } else {
        scenarios.choose(rng)
    }
}

/// Background football commentary pool.
pub const BACKGROUND_COMMENTARY: &[&str] = &[
    "Both teams fighting for midfield control...",
    "A switch of play opens up space on the right flank.",
    "Solid defensive recovery halts the opposing counter-attack.",
    "Patient build-up play around the center circle.",
    "High press forces a hurried clearance into touch.",
    "Goalkeeper collects an overhit through ball comfortably.",
    "Crisp passing sequence works the ball into the final third.",
    "Physical duel in the air after a contested goal kick.",
    "Quick throw-in taken down the touchline.",
    "Tactical instructions shouted from the technical area.",
    "Defensive backline holding a disciplined offside trap.",
    "Sweeper keeper rushes out to clear danger outside the penalty box.",
];

/// System to handle `StartMatchEvent`.
pub fn start_match_system(
    mut start_events: EventReader<StartMatchEvent>,
    mut match_state: ResMut<MatchState>,
    mut director: ResMut<MatchDirectorState>,
    config: Res<GameConfig>,
) {
    for _ in start_events.read() {
        match_state.reset(config.base_match_rating);
        let mut rng = rand::thread_rng();
        director.trigger_minutes = generate_trigger_minutes(
            &mut rng,
            config.max_match_events,
            config.match_duration_minutes,
        );
        director.is_paused = false;
        director.tick_timer.set_duration(config.game_speed.tick_duration());
        director.tick_timer.reset();
    }
}

/// System to handle `ResumeMatchEvent`.
pub fn resume_match_system(
    mut resume_events: EventReader<ResumeMatchEvent>,
    mut director: ResMut<MatchDirectorState>,
) {
    for _ in resume_events.read() {
        director.is_paused = false;
    }
}

/// Match Director Clock System: advances match minute, checks trigger minutes, filters by player position & skills, simulates precursor lead-up, and emits OpportunityEvent.
#[allow(clippy::too_many_arguments)]
pub fn match_clock_system(
    time: Res<Time>,
    mut match_state: ResMut<MatchState>,
    mut director: ResMut<MatchDirectorState>,
    config: Res<GameConfig>,
    catalog: Res<OpportunityCatalog>,
    player_query: Query<(&PlayerPosition, &Skills), With<Player>>,
    mut clock_events: EventWriter<MatchClockUpdateEvent>,
    mut opp_events: EventWriter<OpportunityEvent>,
    mut end_events: EventWriter<MatchEndEvent>,
) {
    if !match_state.is_active || director.is_paused {
        return;
    }

    if director.tick_timer.tick(time.delta()).just_finished() {
        match_state.current_minute = match_state.current_minute.saturating_add(1);
        let cur_minute = match_state.current_minute;

        // Pick a background commentary line
        let mut rng = rand::thread_rng();
        let commentary = BACKGROUND_COMMENTARY
            .choose(&mut rng)
            .unwrap_or(&"The match carries on with intense tactical battles.")
            .to_string();

        clock_events.send(MatchClockUpdateEvent {
            minute: cur_minute,
            commentary,
        });

        // Check if current minute is a trigger minute
        if director.trigger_minutes.contains(&cur_minute) {
            director.trigger_minutes.retain(|&m| m != cur_minute);
            director.is_paused = true;

            // Determine player position and skill filter
            let selected = match player_query.iter().next() {
                Some((pos, skills)) => pick_scenario(&mut rng, &catalog.scenarios, *pos, skills),
                None => catalog.scenarios.choose(&mut rng),
            };

            if let Some(opp) = selected {
                let mut opp_clone = opp.clone();
                // Simulate precursor event before presenting to player
                simulate_precursor_leadup(&mut rng, &mut opp_clone);

                opp_events.send(OpportunityEvent {
                    minute: cur_minute,
                    opportunity: opp_clone,
                });
            }
            return;
        }

        // Check for full-time
        if cur_minute >= config.match_duration_minutes {
            match_state.is_active = false;
            director.is_paused = true;
            end_events.send(MatchEndEvent {
                final_state: match_state.clone(),
            });
        }
    }
}

/// Plugin registering Match Director resources, events, and systems.
pub struct MatchDirectorPlugin;

impl Plugin for MatchDirectorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OpportunityCatalog>()
            .init_resource::<MatchDirectorState>()
            .add_event::<StartMatchEvent>()
            .add_event::<ResumeMatchEvent>()
            .add_event::<MatchClockUpdateEvent>()
            .add_event::<OpportunityEvent>()
            .add_event::<MatchEndEvent>()
            .add_systems(
                Update,
                (start_match_system, resume_match_system, match_clock_system),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_trigger_minutes() {
        let mut rng = rand::thread_rng();
        let triggers = generate_trigger_minutes(&mut rng, 5, 90);
        assert_eq!(triggers.len(), 5);
        for &t in &triggers {
            assert!((1..90).contains(&t));
        }
        let mut sorted = triggers.clone();
        sorted.sort_unstable();
        assert_eq!(triggers, sorted);
    }

    #[test]
    fn test_scenario_position_filtering() {
        let catalog = OpportunityCatalog::default();
        let zero_skills = Skills::default(); // shooting = 0
        let high_shooting = Skills { shooting: 4, ..Default::default() };

        let defender_scenarios: Vec<_> = catalog
            .scenarios
            .iter()
            .filter(|opp| opp.matches_player(PlayerPosition::Defender, &zero_skills))
            .collect();
        assert!(!defender_scenarios.is_empty());
        assert!(defender_scenarios.iter().any(|s| s.id == "def_counter_stop"));
        assert!(!defender_scenarios.iter().any(|s| s.id == "shared_penalty_kick"));

        let defender_with_shooting: Vec<_> = catalog
            .scenarios
            .iter()
            .filter(|opp| opp.matches_player(PlayerPosition::Defender, &high_shooting))
            .collect();
        assert!(defender_with_shooting.iter().any(|s| s.id == "shared_penalty_kick"));

        let striker_scenarios: Vec<_> = catalog
            .scenarios
            .iter()
            .filter(|opp| opp.matches_player(PlayerPosition::Striker, &high_shooting))
            .collect();
        assert!(!striker_scenarios.is_empty());
        assert!(striker_scenarios.iter().any(|s| s.id == "st_box_poach"));
        assert!(!striker_scenarios.iter().any(|s| s.id == "def_counter_stop"));

        let gk_scenarios: Vec<_> = catalog
            .scenarios
            .iter()
            .filter(|opp| opp.matches_player(PlayerPosition::Goalkeeper, &zero_skills))
            .collect();
        assert!(!gk_scenarios.is_empty());
        assert!(gk_scenarios.iter().any(|s| s.id == "gk_one_on_one_breakaway"));
        assert!(gk_scenarios.iter().any(|s| s.id == "gk_long_range_screamer"));
    }

    #[test]
    fn test_hidden_action_unlock_check() {
        let catalog = OpportunityCatalog::default();
        let def_opp = catalog.scenarios.iter().find(|s| s.id == "def_counter_stop").unwrap();

        let offside_action = def_opp.actions.iter().find(|a| a.is_hidden && a.text.contains("Offside Trap")).unwrap();
        assert!(offside_action.is_hidden);
        assert_eq!(offside_action.min_perception, 4);

        assert!(!offside_action.is_unlocked(3));
        assert!(offside_action.is_unlocked(4));
        assert!(offside_action.is_unlocked(6));
    }

    #[test]
    fn test_precursor_simulation_modifies_actions() {
        let catalog = OpportunityCatalog::default();
        let mut def_opp = catalog.scenarios.iter().find(|s| s.id == "def_counter_stop").unwrap().clone();
        assert!(def_opp.simulated_leadup.is_none());

        let mut rng = rand::thread_rng();
        simulate_precursor_leadup(&mut rng, &mut def_opp);

        assert!(def_opp.simulated_leadup.is_some());
        let leadup = def_opp.simulated_leadup.as_ref().unwrap();
        assert!(!leadup.title.is_empty());
        assert!(!leadup.narrative.is_empty());

        // Verify formatted description contains the simulated lead-up text
        let formatted = def_opp.formatted_description(None);
        assert!(formatted.contains("MATCH LEAD-UP:"));
        assert!(formatted.contains(&leadup.title));
    }

    #[test]
    fn test_director_clock_trigger_pause() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(crate::data_config::DataConfigPlugin)
            .add_plugins(crate::match_state::MatchStatePlugin)
            .add_plugins(MatchDirectorPlugin);

        app.world_mut().send_event(StartMatchEvent);
        app.update();

        let state = app.world().resource::<MatchState>();
        assert!(state.is_active);
        assert_eq!(state.current_minute, 0);

        let mut director = app.world_mut().resource_mut::<MatchDirectorState>();
        director.trigger_minutes = vec![1, 10, 20];

        director.tick_timer.set_duration(Duration::from_millis(0));
        app.update();

        let state_after = app.world().resource::<MatchState>();
        assert_eq!(state_after.current_minute, 1);

        let director_after = app.world().resource::<MatchDirectorState>();
        assert!(director_after.is_paused);

        let opp_events = app.world().resource::<Events<OpportunityEvent>>();
        let mut cursor = opp_events.get_cursor();
        let list: Vec<_> = cursor.read(opp_events).cloned().collect();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].minute, 1);
    }
}
