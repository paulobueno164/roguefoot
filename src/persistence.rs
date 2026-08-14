use std::fs;
use std::path::Path;
use serde::{Deserialize, Serialize};

use crate::achievements::MetaProfile;
use crate::data_config::{Attributes, Experience, PlayerPosition, Skills};
use crate::season::SeasonState;

pub const DEFAULT_RUN_SAVE_PATH: &str = "savegame.json";
pub const DEFAULT_META_SAVE_PATH: &str = "meta_profile.json";

/// Serializable payload containing the active roguelike run's state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveData {
    pub position: PlayerPosition,
    pub attributes: Attributes,
    pub skills: Skills,
    pub experience: Experience,
    pub season_state: SeasonState,
}

impl SaveData {
    pub fn new(
        position: PlayerPosition,
        attributes: Attributes,
        skills: Skills,
        experience: Experience,
        season_state: SeasonState,
    ) -> Self {
        Self {
            position,
            attributes,
            skills,
            experience,
            season_state,
        }
    }
}

/// Saves the current campaign run to disk.
pub fn save_run(save: &SaveData, path: &str) -> Result<(), String> {
    let json = serde_json::to_string_pretty(save)
        .map_err(|e| format!("Failed to serialize save data: {}", e))?;
    fs::write(path, json).map_err(|e| format!("Failed to write save file to '{}': {}", path, e))?;
    Ok(())
}

/// Loads a campaign run from disk.
pub fn load_run(path: &str) -> Result<SaveData, String> {
    if !Path::new(path).exists() {
        return Err(format!("Save file '{}' does not exist.", path));
    }
    let data = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read save file '{}': {}", path, e))?;
    let save: SaveData = serde_json::from_str(&data)
        .map_err(|e| format!("Failed to parse save file '{}': {}", path, e))?;
    Ok(save)
}

/// Deletes the active campaign save file (e.g. after game over or victory).
pub fn delete_run_save(path: &str) -> Result<(), String> {
    if Path::new(path).exists() {
        fs::remove_file(path)
            .map_err(|e| format!("Failed to remove save file '{}': {}", path, e))?;
    }
    Ok(())
}

/// Checks if a campaign save file exists on disk.
pub fn has_run_save(path: &str) -> bool {
    Path::new(path).exists()
}

/// Saves the persistent meta profile to disk.
pub fn save_meta_profile(profile: &MetaProfile, path: &str) -> Result<(), String> {
    let json = serde_json::to_string_pretty(profile)
        .map_err(|e| format!("Failed to serialize meta profile: {}", e))?;
    fs::write(path, json)
        .map_err(|e| format!("Failed to write meta profile to '{}': {}", path, e))?;
    Ok(())
}

/// Loads the persistent meta profile from disk, or returns default if not found.
pub fn load_or_create_meta_profile(path: &str) -> MetaProfile {
    if !Path::new(path).exists() {
        return MetaProfile::default();
    }
    match fs::read_to_string(path) {
        Ok(data) => serde_json::from_str(&data).unwrap_or_default(),
        Err(_) => MetaProfile::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_save_and_load_run_roundtrip() {
        let test_path = "target/test_savegame.json";
        let _ = delete_run_save(test_path);

        let save = SaveData {
            position: PlayerPosition::Striker,
            attributes: Attributes { strength: 4, agility: 2, vision: 2, composure: 3 },
            skills: Skills { shooting: 4, dribbling: 2, passing: 1, tackling: 0, positioning: 3 },
            experience: Experience { current_xp: 150, career_total_xp: 450 },
            season_state: SeasonState {
                current_match_day: 2,
                team_points: 6,
                team_wins: 2,
                team_draws: 0,
                team_losses: 0,
                player_ratings_history: vec![8.5, 7.8],
            },
        };

        assert!(!has_run_save(test_path));
        save_run(&save, test_path).expect("Save failed");
        assert!(has_run_save(test_path));

        let loaded = load_run(test_path).expect("Load failed");
        assert_eq!(loaded, save);

        delete_run_save(test_path).expect("Delete failed");
        assert!(!has_run_save(test_path));
    }

    #[test]
    fn test_meta_profile_persistence() {
        let test_path = "target/test_meta_profile.json";
        let _ = delete_run_save(test_path);

        let mut profile = MetaProfile::default();
        profile.unlock("div3_promotion");
        profile.career_runs_started = 5;

        save_meta_profile(&profile, test_path).expect("Meta save failed");
        let loaded = load_or_create_meta_profile(test_path);
        assert_eq!(loaded, profile);

        let _ = delete_run_save(test_path);
    }
}
