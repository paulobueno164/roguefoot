use std::collections::HashSet;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Definition of a meta-progression achievement with unlockable perks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Achievement {
    pub id: String,
    pub name: String,
    pub description: String,
    pub bonus_creation_points: u16,
    #[serde(default)]
    pub is_secret: bool,
}

/// Catalog of all registered achievements in the game.
#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
pub struct AchievementCatalog {
    pub achievements: Vec<Achievement>,
}

impl Default for AchievementCatalog {
    fn default() -> Self {
        Self {
            achievements: vec![
                Achievement {
                    id: "div3_promotion".to_string(),
                    name: "Promotion to Division 3".to_string(),
                    description: "Earn promotion by reaching 10+ points in a single campaign.".to_string(),
                    bonus_creation_points: 3,
                    is_secret: false,
                },
                Achievement {
                    id: "first_win".to_string(),
                    name: "First Blood".to_string(),
                    description: "Win your first competitive league fixture.".to_string(),
                    bonus_creation_points: 1,
                    is_secret: false,
                },
                Achievement {
                    id: "masterclass".to_string(),
                    name: "Pitch Masterclass".to_string(),
                    description: "Finish a match with a match rating of 9.0 or higher.".to_string(),
                    bonus_creation_points: 2,
                    is_secret: false,
                },
                Achievement {
                    id: "clean_sheet".to_string(),
                    name: "Fortress Wall".to_string(),
                    description: "Win a match without conceding a single goal (clean sheet).".to_string(),
                    bonus_creation_points: 2,
                    is_secret: true,
                },
            ],
        }
    }
}

impl AchievementCatalog {
    pub fn get(&self, id: &str) -> Option<&Achievement> {
        self.achievements.iter().find(|a| a.id == id)
    }
}

/// Persistent metaprofile tracking achievements and career stats across all roguelike runs.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MetaProfile {
    pub unlocked_achievements: HashSet<String>,
    pub career_runs_started: u32,
    pub career_seasons_won: u32,
    pub career_matches_played: u32,
}

impl MetaProfile {
    /// Calculate total bonus creation points earned from all unlocked achievements.
    pub fn total_bonus_creation_points(&self, catalog: &AchievementCatalog) -> u16 {
        self.unlocked_achievements
            .iter()
            .filter_map(|id| catalog.get(id))
            .map(|a| a.bonus_creation_points)
            .sum()
    }

    /// Unlock an achievement if not already unlocked. Returns true if newly unlocked.
    pub fn unlock(&mut self, id: &str) -> bool {
        self.unlocked_achievements.insert(id.to_string())
    }

    pub fn is_unlocked(&self, id: &str) -> bool {
        self.unlocked_achievements.contains(id)
    }
}

/// Event emitted when an achievement is unlocked during gameplay.
#[derive(Event, Debug, Clone, PartialEq, Eq)]
pub struct AchievementUnlockedEvent {
    pub achievement: Achievement,
}

/// System that monitors match completions and season progress to award meta-achievements.
pub fn achievement_evaluation_system(
    mut match_events: EventReader<crate::season::MatchCompletedEvent>,
    mut season_events: EventReader<crate::season::SeasonProgressedEvent>,
    mut meta_profile: ResMut<MetaProfile>,
    catalog: Res<AchievementCatalog>,
    mut unlocked_events: EventWriter<AchievementUnlockedEvent>,
) {
    for match_ev in match_events.read() {
        meta_profile.career_matches_played = meta_profile.career_matches_played.saturating_add(1);

        if match_ev.player_team_score > match_ev.opponent_team_score {
            if meta_profile.unlock("first_win") {
                if let Some(ach) = catalog.get("first_win") {
                    unlocked_events.send(AchievementUnlockedEvent {
                        achievement: ach.clone(),
                    });
                }
            }

            if match_ev.opponent_team_score == 0 && meta_profile.unlock("clean_sheet") {
                if let Some(ach) = catalog.get("clean_sheet") {
                    unlocked_events.send(AchievementUnlockedEvent {
                        achievement: ach.clone(),
                    });
                }
            }
        }

        if match_ev.final_rating >= 9.0 && meta_profile.unlock("masterclass") {
            if let Some(ach) = catalog.get("masterclass") {
                unlocked_events.send(AchievementUnlockedEvent {
                    achievement: ach.clone(),
                });
            }
        }
    }

    for season_ev in season_events.read() {
        if season_ev.is_promoted {
            meta_profile.career_seasons_won = meta_profile.career_seasons_won.saturating_add(1);
            if meta_profile.unlock("div3_promotion") {
                if let Some(ach) = catalog.get("div3_promotion") {
                    unlocked_events.send(AchievementUnlockedEvent {
                        achievement: ach.clone(),
                    });
                }
            }
        }
    }
}

/// Plugin registering Achievement systems and resources.
pub struct AchievementsPlugin;

impl Plugin for AchievementsPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<crate::season::SeasonPlugin>() {
            app.init_resource::<Events<crate::season::MatchCompletedEvent>>()
                .init_resource::<Events<crate::season::SeasonProgressedEvent>>();
        }
        app.init_resource::<AchievementCatalog>()
            .init_resource::<MetaProfile>()
            .add_event::<AchievementUnlockedEvent>()
            .add_systems(Update, achievement_evaluation_system);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metaprofile_bonus_points_calculation() {
        let catalog = AchievementCatalog::default();
        let mut profile = MetaProfile::default();

        assert_eq!(profile.total_bonus_creation_points(&catalog), 0);

        profile.unlock("div3_promotion");
        assert_eq!(profile.total_bonus_creation_points(&catalog), 3);

        profile.unlock("first_win");
        assert_eq!(profile.total_bonus_creation_points(&catalog), 4);
    }

    #[test]
    fn test_achievement_unlock_events() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AchievementsPlugin);

        // Send match completed event with 9.5 rating and win
        app.world_mut().send_event(crate::season::MatchCompletedEvent {
            player_team_score: 3,
            opponent_team_score: 1,
            final_rating: 9.5,
        });
        app.update();

        let profile = app.world().resource::<MetaProfile>();
        assert!(profile.is_unlocked("first_win"));
        assert!(profile.is_unlocked("masterclass"));
        assert_eq!(profile.career_matches_played, 1);
    }
}
