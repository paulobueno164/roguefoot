use std::fs;

use football_roguelike::achievements::AchievementCatalog;
use football_roguelike::character_creation::CharacterCreationDraft;
use football_roguelike::data_config::{
    AttributeType, Attributes, Experience, PlayerPosition,
    SkillType, Skills,
};
use football_roguelike::persistence::{
    delete_run_save, has_run_save, load_or_create_meta_profile, load_run, save_meta_profile,
    save_run, SaveData,
};
use football_roguelike::progression::UpgradeTarget;
use football_roguelike::season::SeasonState;

#[test]
fn test_character_creation_and_stat_allocation_workflow() {
    let mut draft = CharacterCreationDraft::new(12);
    draft.set_position(PlayerPosition::Midfielder);

    // Midfielder focusing on Vision and Passing
    let vision = UpgradeTarget::Attribute(AttributeType::Vision);
    let passing = UpgradeTarget::Skill(SkillType::Passing);
    let composure = UpgradeTarget::Attribute(AttributeType::Composure);

    // Vision: 1 -> 2 (cost 1, remaining 11), 2 -> 3 (cost 2, remaining 9)
    assert_eq!(draft.try_increase(vision), Ok(11));
    assert_eq!(draft.try_increase(vision), Ok(9));
    assert_eq!(draft.attributes.vision, 3);

    // Passing: 0 -> 1 (cost 1, remaining 8), 1 -> 2 (cost 2, remaining 6), 2 -> 3 (cost 3, remaining 3)
    assert_eq!(draft.try_increase(passing), Ok(8));
    assert_eq!(draft.try_increase(passing), Ok(6));
    assert_eq!(draft.try_increase(passing), Ok(3));
    assert_eq!(draft.skills.passing, 3);

    // Composure: 1 -> 2 (cost 1, remaining 2), 2 -> 3 (cost 2, remaining 0)
    assert_eq!(draft.try_increase(composure), Ok(2));
    assert_eq!(draft.try_increase(composure), Ok(0));
    assert_eq!(draft.attributes.composure, 3);

    // Pool empty: further increase fails
    assert!(draft.try_increase(vision).is_err());
    assert_eq!(draft.remaining_pool, 0);

    // Refund Composure: 3 -> 2 (refund 2, remaining 2)
    assert_eq!(draft.try_decrease(composure), Ok(2));
    assert_eq!(draft.attributes.composure, 2);
    assert_eq!(draft.remaining_pool, 2);

    assert!(draft.is_ready_to_finalize());
}

#[test]
fn test_save_and_resume_campaign_integration() {
    let save_path = "target/integration_test_save.json";
    let _ = delete_run_save(save_path);

    let initial_save = SaveData {
        position: PlayerPosition::Striker,
        attributes: Attributes {
            strength: 4,
            agility: 3,
            vision: 1,
            composure: 2,
        },
        skills: Skills {
            shooting: 4,
            dribbling: 2,
            passing: 1,
            tackling: 0,
            positioning: 3,
        },
        experience: Experience {
            current_xp: 220,
            career_total_xp: 500,
        },
        season_state: SeasonState {
            current_match_day: 3,
            team_points: 7,
            team_wins: 2,
            team_draws: 1,
            team_losses: 0,
            player_ratings_history: vec![8.5, 7.0, 9.2],
        },
    };

    save_run(&initial_save, save_path).expect("Failed to write test save");
    assert!(has_run_save(save_path));

    let loaded = load_run(save_path).expect("Failed to read test save");
    assert_eq!(loaded, initial_save);

    // Clean up
    delete_run_save(save_path).expect("Failed to delete test save");
    assert!(!has_run_save(save_path));
}

#[test]
fn test_achievement_unlock_awards_bonus_creation_points() {
    let meta_path = "target/integration_test_meta.json";
    let _ = fs::remove_file(meta_path);

    let mut meta = load_or_create_meta_profile(meta_path);
    let catalog = AchievementCatalog::default();

    assert_eq!(meta.total_bonus_creation_points(&catalog), 0);

    // Unlock "div3_promotion" (+3) and "first_win" (+1)
    assert!(meta.unlock("div3_promotion"));
    assert!(meta.unlock("first_win"));

    assert_eq!(meta.total_bonus_creation_points(&catalog), 4);

    save_meta_profile(&meta, meta_path).expect("Failed to save meta profile");
    let reloaded = load_or_create_meta_profile(meta_path);
    assert_eq!(reloaded.total_bonus_creation_points(&catalog), 4);

    let total_creation_pool = 12 + reloaded.total_bonus_creation_points(&catalog);
    assert_eq!(total_creation_pool, 16);

    let draft = CharacterCreationDraft::new(total_creation_pool);
    assert_eq!(draft.total_pool, 16);
    assert_eq!(draft.remaining_pool, 16);

    let _ = fs::remove_file(meta_path);
}
