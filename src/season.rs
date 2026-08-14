use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::data_config::GameConfig;

/// Event emitted when a 90-minute match concludes, notifying the Season Manager and RPG Progression engine.
#[derive(Event, Debug, Clone, PartialEq)]
pub struct MatchCompletedEvent {
    pub player_team_score: u8,
    pub opponent_team_score: u8,
    pub final_rating: f32,
}

/// Event emitted after the Season Manager processes a match's results, updating league standings.
#[derive(Event, Debug, Clone, PartialEq)]
pub struct SeasonProgressedEvent {
    pub match_day_completed: u8,
    pub points_awarded: u8,
    pub total_points: u8,
    pub final_rating: f32,
    pub average_rating: f32,
    pub is_season_finished: bool,
    pub is_fired: bool,
    pub is_promoted: bool,
}

/// Macro-level league and season campaign state resource.
#[derive(Resource, Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SeasonState {
    /// Number of matches completed so far in the current campaign.
    pub current_match_day: u8,
    /// Total league points accumulated (3 for win, 1 for draw, 0 for loss).
    pub team_points: u8,
    pub team_wins: u8,
    pub team_draws: u8,
    pub team_losses: u8,
    /// Historical match ratings across all completed fixtures.
    pub player_ratings_history: Vec<f32>,
}

impl SeasonState {
    /// Calculates the arithmetic mean rating of the player across the season.
    pub fn average_rating(&self) -> f32 {
        if self.player_ratings_history.is_empty() {
            0.0
        } else {
            let sum: f32 = self.player_ratings_history.iter().sum();
            sum / (self.player_ratings_history.len() as f32)
        }
    }

    /// Resets the season state for a brand new campaign.
    pub fn reset(&mut self) {
        self.current_match_day = 0;
        self.team_points = 0;
        self.team_wins = 0;
        self.team_draws = 0;
        self.team_losses = 0;
        self.player_ratings_history.clear();
    }
}

/// System processing match completion: calculates league points, tracks player rating, advances match day, and emits SeasonProgressedEvent.
pub fn season_progression_system(
    mut match_completed_events: EventReader<MatchCompletedEvent>,
    mut season_state: ResMut<SeasonState>,
    config: Res<GameConfig>,
    mut season_progressed_events: EventWriter<SeasonProgressedEvent>,
) {
    for event in match_completed_events.read() {
        let points_awarded = if event.player_team_score > event.opponent_team_score {
            season_state.team_wins = season_state.team_wins.saturating_add(1);
            season_state.team_points = season_state.team_points.saturating_add(3);
            3
        } else if event.player_team_score == event.opponent_team_score {
            season_state.team_draws = season_state.team_draws.saturating_add(1);
            season_state.team_points = season_state.team_points.saturating_add(1);
            1
        } else {
            season_state.team_losses = season_state.team_losses.saturating_add(1);
            0
        };

        season_state.player_ratings_history.push(event.final_rating);
        season_state.current_match_day = season_state.current_match_day.saturating_add(1);

        let avg_rating = season_state.average_rating();
        let is_season_finished = season_state.current_match_day >= config.matches_per_season;
        let is_fired = avg_rating < config.minimum_rating_threshold;
        let is_promoted = is_season_finished && (season_state.team_points >= config.promotion_point_target);

        season_progressed_events.send(SeasonProgressedEvent {
            match_day_completed: season_state.current_match_day,
            points_awarded,
            total_points: season_state.team_points,
            final_rating: event.final_rating,
            average_rating: avg_rating,
            is_season_finished,
            is_fired,
            is_promoted,
        });
    }
}

/// Plugin registering Season State resources, events, and systems.
pub struct SeasonPlugin;

impl Plugin for SeasonPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SeasonState>()
            .add_event::<MatchCompletedEvent>()
            .add_event::<SeasonProgressedEvent>()
            .add_systems(Update, season_progression_system);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_config::DataConfigPlugin;

    #[test]
    fn test_season_state_points_calculation() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(DataConfigPlugin)
            .add_plugins(SeasonPlugin);

        // Win match: 2-1, rating 7.5
        app.world_mut().send_event(MatchCompletedEvent {
            player_team_score: 2,
            opponent_team_score: 1,
            final_rating: 7.5,
        });
        app.update();

        let season = app.world().resource::<SeasonState>();
        assert_eq!(season.current_match_day, 1);
        assert_eq!(season.team_points, 3);
        assert_eq!(season.team_wins, 1);
        assert_eq!(season.team_draws, 0);
        assert_eq!(season.team_losses, 0);
        assert_eq!(season.player_ratings_history, vec![7.5]);
        assert_eq!(season.average_rating(), 7.5);

        // Draw match: 1-1, rating 6.5
        app.world_mut().send_event(MatchCompletedEvent {
            player_team_score: 1,
            opponent_team_score: 1,
            final_rating: 6.5,
        });
        app.update();

        let season = app.world().resource::<SeasonState>();
        assert_eq!(season.current_match_day, 2);
        assert_eq!(season.team_points, 4);
        assert_eq!(season.team_wins, 1);
        assert_eq!(season.team_draws, 1);
        assert_eq!(season.team_losses, 0);
        assert_eq!(season.average_rating(), 7.0);

        // Loss match: 0-2, rating 4.0
        app.world_mut().send_event(MatchCompletedEvent {
            player_team_score: 0,
            opponent_team_score: 2,
            final_rating: 4.0,
        });
        app.update();

        let season = app.world().resource::<SeasonState>();
        assert_eq!(season.current_match_day, 3);
        assert_eq!(season.team_points, 4);
        assert_eq!(season.team_losses, 1);
        assert_eq!(season.average_rating(), 6.0);
    }

    #[test]
    fn test_season_fired_and_promotion_conditions() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(DataConfigPlugin)
            .add_plugins(SeasonPlugin);

        // Match 1: Terrible loss with 3.0 rating
        app.world_mut().send_event(MatchCompletedEvent {
            player_team_score: 0,
            opponent_team_score: 3,
            final_rating: 3.0,
        });
        app.update();

        let events = app.world().resource::<Events<SeasonProgressedEvent>>();
        let mut cursor = events.get_cursor();
        let list: Vec<_> = cursor.read(events).cloned().collect();
        assert_eq!(list.len(), 1);
        assert!(list[0].is_fired); // avg 3.0 < 5.0
        assert!(!list[0].is_season_finished);
        assert!(!list[0].is_promoted);
    }
}
