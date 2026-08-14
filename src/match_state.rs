use bevy::prelude::*;
use crate::data_config::{OutcomeTier, BASE_MATCH_RATING};

/// Resource tracking the live state and player evaluation across a 90-minute match.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct MatchState {
    pub current_minute: u8,
    pub player_team_score: u8,
    pub opponent_team_score: u8,
    pub player_match_rating: f32, // Scales from 1.0 to 10.0
    pub is_active: bool,
    /// The outcome tier of the most recent resolved action/opportunity in the match.
    pub last_outcome_tier: Option<OutcomeTier>,
    /// Summary or description of the last resolved action for contextual narrative threads.
    pub last_event_description: Option<String>,
    /// Current depth in a chained multi-step opportunity sequence (0 = root).
    pub chain_depth: u8,
    /// Dynamic modifier to player's dice pool for the next action (e.g. from previous critical success/failure).
    pub bonus_player_dice_next: i8,
}

impl Default for MatchState {
    fn default() -> Self {
        Self {
            current_minute: 0,
            player_team_score: 0,
            opponent_team_score: 0,
            player_match_rating: BASE_MATCH_RATING,
            is_active: false,
            last_outcome_tier: None,
            last_event_description: None,
            chain_depth: 0,
            bonus_player_dice_next: 0,
        }
    }
}

impl MatchState {
    /// Resets match state for a fresh kickoff.
    pub fn reset(&mut self, base_rating: f32) {
        self.current_minute = 0;
        self.player_team_score = 0;
        self.opponent_team_score = 0;
        self.player_match_rating = base_rating.clamp(1.0, 10.0);
        self.is_active = true;
        self.last_outcome_tier = None;
        self.last_event_description = None;
        self.chain_depth = 0;
        self.bonus_player_dice_next = 0;
    }
}

/// Plugin registering the `MatchState` resource.
pub struct MatchStatePlugin;

impl Plugin for MatchStatePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MatchState>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_match_state_default() {
        let state = MatchState::default();
        assert_eq!(state.current_minute, 0);
        assert_eq!(state.player_team_score, 0);
        assert_eq!(state.opponent_team_score, 0);
        assert_eq!(state.player_match_rating, 6.0);
        assert!(!state.is_active);
    }

    #[test]
    fn test_match_state_reset() {
        let mut state = MatchState {
            current_minute: 45,
            player_team_score: 2,
            opponent_team_score: 1,
            player_match_rating: 8.5,
            is_active: false,
            ..Default::default()
        };
        state.reset(6.0);
        assert_eq!(state.current_minute, 0);
        assert_eq!(state.player_team_score, 0);
        assert_eq!(state.opponent_team_score, 0);
        assert_eq!(state.player_match_rating, 6.0);
        assert!(state.is_active);
    }
}
