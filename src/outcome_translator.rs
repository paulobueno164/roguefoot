use bevy::prelude::*;

use crate::data_config::{GameConfig, OutcomeTier};
use crate::match_director::ResumeMatchEvent;
use crate::match_state::MatchState;
use crate::resolution::ActionResolutionResultEvent;

/// Event emitted after mutating MatchState in response to an action resolution.
#[derive(Event, Debug, Clone, PartialEq)]
pub struct MatchStateUpdatedEvent {
    pub old_rating: f32,
    pub new_rating: f32,
    pub rating_change: f32,
    pub goal_scored_player: bool,
    pub goal_scored_opponent: bool,
    pub player_team_score: u8,
    pub opponent_team_score: u8,
    pub net_successes: i32,
    pub outcome_tier: OutcomeTier,
}

/// Applies a dice resolution to the live match: rating (clamped 1–10), momentum
/// carry-over and the score (a goal on effective net `>= 2`, one conceded on `<= -2`).
///
/// Pure counterpart of [`outcome_translator_system`], shared with the web
/// frontend so both move the scoreboard the same way.
pub fn apply_resolution_to_match(
    match_state: &mut MatchState,
    net_successes: i32,
    outcome_tier_shift: i8,
    config: &GameConfig,
) -> MatchStateUpdatedEvent {
    let old_rating = match_state.player_match_rating;
    let outcome_tier =
        OutcomeTier::from_net_successes_with_shift(net_successes, outcome_tier_shift, config);

    // Update match state rating with tiered impact
    let rating_change = outcome_tier.rating_impact();
    let new_rating = (old_rating + rating_change).clamp(1.0, 10.0);
    match_state.player_match_rating = new_rating;
    match_state.last_outcome_tier = Some(outcome_tier);
    match_state.bonus_player_dice_next = outcome_tier.momentum_bonus();

    // Calculate Game Impact (Score) using effective net successes
    let mut goal_scored_player = false;
    let mut goal_scored_opponent = false;

    let effective_net = net_successes + outcome_tier_shift as i32;
    if effective_net >= 2 {
        match_state.player_team_score = match_state.player_team_score.saturating_add(1);
        goal_scored_player = true;
    } else if effective_net <= -2 {
        match_state.opponent_team_score = match_state.opponent_team_score.saturating_add(1);
        goal_scored_opponent = true;
    }

    MatchStateUpdatedEvent {
        old_rating,
        new_rating,
        rating_change,
        goal_scored_player,
        goal_scored_opponent,
        player_team_score: match_state.player_team_score,
        opponent_team_score: match_state.opponent_team_score,
        net_successes,
        outcome_tier,
    }
}

/// Outcome Translator System: Listens for `ActionResolutionResultEvent`, updates `MatchState`,
/// and emits `MatchStateUpdatedEvent` and `ResumeMatchEvent`.
pub fn outcome_translator_system(
    mut result_events: EventReader<ActionResolutionResultEvent>,
    mut match_state: ResMut<MatchState>,
    config: Res<GameConfig>,
    mut state_updated_events: EventWriter<MatchStateUpdatedEvent>,
    mut resume_events: EventWriter<ResumeMatchEvent>,
) {
    for res in result_events.read() {
        let updated = apply_resolution_to_match(
            &mut match_state,
            res.net_successes,
            res.outcome_tier_shift,
            &config,
        );
        state_updated_events.send(updated);

        // Tell Match Director to resume simulation
        resume_events.send(ResumeMatchEvent);
    }
}

/// Plugin registering the Outcome Translator system and events.
pub struct OutcomeTranslatorPlugin;

impl Plugin for OutcomeTranslatorPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<MatchStateUpdatedEvent>()
            .add_systems(Update, outcome_translator_system);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolution::ResolutionPlugin;

    #[test]
    fn test_outcome_critical_success_goal_and_rating() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(crate::data_config::DataConfigPlugin)
            .add_plugins(crate::match_state::MatchStatePlugin)
            .add_plugins(crate::match_director::MatchDirectorPlugin)
            .add_plugins(ResolutionPlugin)
            .add_plugins(OutcomeTranslatorPlugin);

        // Set initial match state
        {
            let mut state = app.world_mut().resource_mut::<MatchState>();
            state.player_match_rating = 6.0;
            state.player_team_score = 0;
            state.opponent_team_score = 0;
        }

        // Send a result with net_successes = 3 (Critical Success)
        app.world_mut().send_event(ActionResolutionResultEvent {
            player_successes: 4,
            npc_successes: 1,
            net_successes: 3,
            outcome_tier_shift: 0,
            player_dice_pool_used: 6,
            npc_dice_pool_used: 4,
            player_target_number_used: 8,
            npc_target_number_used: 8,
        });

        app.update();

        let state = app.world().resource::<MatchState>();
        // Rating: 6.0 + 1.5 = 7.5
        assert_eq!(state.player_match_rating, 7.5);
        assert_eq!(state.last_outcome_tier, Some(OutcomeTier::CriticalSuccess));
        assert_eq!(state.bonus_player_dice_next, 1);
        // Player team scores a goal on net_successes >= 2
        assert_eq!(state.player_team_score, 1);
        assert_eq!(state.opponent_team_score, 0);

        // Verify MatchStateUpdatedEvent
        let events = app.world().resource::<Events<MatchStateUpdatedEvent>>();
        let mut cursor = events.get_cursor();
        let list: Vec<_> = cursor.read(events).cloned().collect();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].old_rating, 6.0);
        assert_eq!(list[0].new_rating, 7.5);
        assert_eq!(list[0].outcome_tier, OutcomeTier::CriticalSuccess);
        assert!(list[0].goal_scored_player);
        assert!(!list[0].goal_scored_opponent);

        // Verify ResumeMatchEvent was sent
        let resume_events = app.world().resource::<Events<ResumeMatchEvent>>();
        let mut res_cursor = resume_events.get_cursor();
        let res_list: Vec<_> = res_cursor.read(resume_events).cloned().collect();
        assert_eq!(res_list.len(), 1);
    }

    #[test]
    fn test_outcome_critical_failure_opponent_goal_and_rating_clamped() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(crate::data_config::DataConfigPlugin)
            .add_plugins(crate::match_state::MatchStatePlugin)
            .add_plugins(crate::match_director::MatchDirectorPlugin)
            .add_plugins(ResolutionPlugin)
            .add_plugins(OutcomeTranslatorPlugin);

        {
            let mut state = app.world_mut().resource_mut::<MatchState>();
            state.player_match_rating = 1.5;
            state.player_team_score = 0;
            state.opponent_team_score = 0;
        }

        // Send a result with net_successes = -3 (Critical Failure)
        app.world_mut().send_event(ActionResolutionResultEvent {
            player_successes: 0,
            npc_successes: 3,
            net_successes: -3,
            outcome_tier_shift: 0,
            player_dice_pool_used: 4,
            npc_dice_pool_used: 5,
            player_target_number_used: 8,
            npc_target_number_used: 8,
        });

        app.update();

        let state = app.world().resource::<MatchState>();
        // Rating: 1.5 - 1.5 = 0.0 -> clamped to 1.0
        assert_eq!(state.player_match_rating, 1.0);
        assert_eq!(state.last_outcome_tier, Some(OutcomeTier::CriticalFailure));
        assert_eq!(state.bonus_player_dice_next, -1);
        // Opponent scores on net_successes <= -2
        assert_eq!(state.player_team_score, 0);
        assert_eq!(state.opponent_team_score, 1);

        let events = app.world().resource::<Events<MatchStateUpdatedEvent>>();
        let mut cursor = events.get_cursor();
        let list: Vec<_> = cursor.read(events).cloned().collect();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].old_rating, 1.5);
        assert_eq!(list[0].new_rating, 1.0);
        assert_eq!(list[0].outcome_tier, OutcomeTier::CriticalFailure);
        assert!(!list[0].goal_scored_player);
        assert!(list[0].goal_scored_opponent);
    }
}
