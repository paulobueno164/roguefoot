use bevy::prelude::*;
use std::time::Duration;

use football_roguelike::achievements::{AchievementCatalog, MetaProfile};
use football_roguelike::character_creation::CharacterCreationDraft;
use football_roguelike::data_config::{GameConfig, GameSpeed, PlayerPosition, Skills};
use football_roguelike::match_director::{
    build_default_scenarios, MatchDirectorPlugin, MatchDirectorState, OpportunityCatalog,
    StartMatchEvent,
};

#[test]
fn test_adjustment1_goalkeeper_position_and_scenarios() {
    let positions = PlayerPosition::all();
    assert_eq!(positions.len(), 5);
    assert!(positions.contains(&PlayerPosition::Goalkeeper));
    assert_eq!(PlayerPosition::Goalkeeper.display_name(), "Goalkeeper (GK)");

    let catalog = OpportunityCatalog::default();
    let gk_scenarios: Vec<_> = catalog
        .scenarios
        .iter()
        .filter(|s| s.matches_position(PlayerPosition::Goalkeeper))
        .collect();

    assert!(!gk_scenarios.is_empty());
    assert!(gk_scenarios.iter().any(|s| s.id == "gk_one_on_one_breakaway"));
    assert!(gk_scenarios.iter().any(|s| s.id == "gk_long_range_screamer"));
    assert!(gk_scenarios.iter().any(|s| s.id == "gk_dangerous_cross_claim"));

    // Character creation draft with Goalkeeper
    let mut draft = CharacterCreationDraft::new(12);
    draft.set_position(PlayerPosition::Goalkeeper);
    assert_eq!(draft.position, Some(PlayerPosition::Goalkeeper));
    assert!(draft.is_ready_to_finalize());
}

#[test]
fn test_adjustment2_penalty_kick_shooting_requirement() {
    let catalog = OpportunityCatalog::default();
    let penalty_opp = catalog
        .scenarios
        .iter()
        .find(|s| s.id == "shared_penalty_kick")
        .expect("shared_penalty_kick should exist");

    assert_eq!(penalty_opp.min_shooting, Some(3));

    // Defender with low shooting (0) should NOT trigger penalty kick
    let low_shooting_skills = Skills {
        shooting: 1,
        tackling: 4,
        positioning: 3,
        ..Default::default()
    };
    assert!(!penalty_opp.matches_player(PlayerPosition::Defender, &low_shooting_skills));
    assert!(!penalty_opp.matches_player(PlayerPosition::Midfielder, &low_shooting_skills));
    assert!(!penalty_opp.matches_player(PlayerPosition::Striker, &low_shooting_skills));

    // Player with shooting = 2 still cannot take penalty
    let two_shooting_skills = Skills {
        shooting: 2,
        ..Default::default()
    };
    assert!(!penalty_opp.matches_player(PlayerPosition::Defender, &two_shooting_skills));

    // Player with shooting >= 3 can take penalty
    let skilled_shooter = Skills {
        shooting: 3,
        ..Default::default()
    };
    assert!(penalty_opp.matches_player(PlayerPosition::Defender, &skilled_shooter));
    assert!(penalty_opp.matches_player(PlayerPosition::Striker, &skilled_shooter));
    assert!(penalty_opp.matches_player(PlayerPosition::Midfielder, &skilled_shooter));
}

#[test]
fn test_adjustment3_fourth_division_dice_pools() {
    let scenarios = build_default_scenarios();
    assert!(!scenarios.is_empty());

    for opp in &scenarios {
        // Division 4 baseline dice pools should be 2-3 dice
        assert!(
            opp.baseline_npc_pool >= 2 && opp.baseline_npc_pool <= 3,
            "Scenario {} has baseline_npc_pool {} which is outside the 2-3 range for Division 4",
            opp.id,
            opp.baseline_npc_pool
        );

        for action in &opp.actions {
            if let Some(ref chained) = action.next_step {
                assert!(
                    chained.baseline_npc_pool >= 2 && chained.baseline_npc_pool <= 3,
                    "Chained scenario {} has baseline_npc_pool {}",
                    chained.id,
                    chained.baseline_npc_pool
                );
            }
            if let Some(ref crit_chained) = action.critical_next_step {
                assert!(
                    crit_chained.baseline_npc_pool >= 2 && crit_chained.baseline_npc_pool <= 3,
                    "Crit chained scenario {} has baseline_npc_pool {}",
                    crit_chained.id,
                    crit_chained.baseline_npc_pool
                );
            }
        }
    }
}

#[test]
fn test_adjustment4_achievements_view_and_secret_flag() {
    let catalog = AchievementCatalog::default();
    let secret_ach = catalog.achievements.iter().find(|a| a.is_secret);
    assert!(secret_ach.is_some(), "Should have at least one secret achievement");
    assert_eq!(secret_ach.unwrap().id, "clean_sheet");

    let visible_ach = catalog.achievements.iter().find(|a| !a.is_secret);
    assert!(visible_ach.is_some());

    let mut profile = MetaProfile::default();
    assert!(!profile.is_unlocked("clean_sheet"));

    profile.unlock("clean_sheet");
    assert!(profile.is_unlocked("clean_sheet"));
    assert_eq!(profile.total_bonus_creation_points(&catalog), 2);
}

#[test]
fn test_adjustment5_dice_modifiers_and_config_toggle() {
    let mut config = GameConfig::default();
    assert!(!config.show_dice_modifiers); // Default is false

    config.show_dice_modifiers = true;
    assert!(config.show_dice_modifiers);

    // Serialization & deserialization check
    let json = serde_json::to_string(&config).expect("Serialization failed");
    let deserialized: GameConfig = serde_json::from_str(&json).expect("Deserialization failed");
    assert!(deserialized.show_dice_modifiers);
    assert_eq!(deserialized.game_speed, GameSpeed::Normal);
}

#[test]
fn test_adjustment6_game_speed_and_clock_pacing() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(football_roguelike::data_config::DataConfigPlugin)
        .add_plugins(football_roguelike::match_state::MatchStatePlugin)
        .add_plugins(MatchDirectorPlugin);

    // Verify all speed options and updated pacing durations
    assert_eq!(GameSpeed::Slow.tick_duration(), Duration::from_millis(1000));
    assert_eq!(GameSpeed::Normal.tick_duration(), Duration::from_millis(500));
    assert_eq!(GameSpeed::Fast.tick_duration(), Duration::from_millis(150));
    assert_eq!(GameSpeed::Instant.tick_duration(), Duration::from_millis(15));

    // Change config speed to Slow
    {
        let mut config = app.world_mut().resource_mut::<GameConfig>();
        config.game_speed = GameSpeed::Slow;
    }

    // Start match
    app.world_mut().send_event(StartMatchEvent);
    app.update();

    let director = app.world().resource::<MatchDirectorState>();
    assert_eq!(director.tick_timer.duration(), Duration::from_millis(1000));
}

#[test]
fn test_adjustment7_untrained_skill_difficulty_penalty() {
    let catalog = OpportunityCatalog::default();
    let opp = catalog.scenarios.first().expect("Should have at least 1 scenario");
    let action = opp.actions.first().expect("Should have at least 1 action");

    // Base target number is 8
    let base_tn = 8;

    // Player with trained skill (>= 1): no untrained penalty
    let trained_tn = action.calculate_player_target_number(base_tn, 1);
    assert_eq!(
        trained_tn,
        (base_tn as i8 + action.player_target_number_modifier).clamp(2, 10) as u8
    );

    // Player with untrained skill (0): +1 difficulty penalty
    let untrained_tn = action.calculate_player_target_number(base_tn, 0);
    assert_eq!(
        untrained_tn,
        (base_tn as i8 + action.player_target_number_modifier + 1).clamp(2, 10) as u8
    );
    assert_eq!(untrained_tn, trained_tn + 1);
}

#[test]
fn test_adjustment8_full_time_system_progression_and_xp_update() {
    use football_roguelike::data_config::{Attributes, Experience, Player, Skills};
    use football_roguelike::io_game_loop::{full_time_system, MatchFlowState};
    use football_roguelike::match_state::MatchState;
    use football_roguelike::season::SeasonState;
    use football_roguelike::achievements::AchievementUnlockedEvent;

    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::state::app::StatesPlugin)
        .init_state::<MatchFlowState>()
        .add_plugins(football_roguelike::data_config::DataConfigPlugin)
        .add_plugins(football_roguelike::achievements::AchievementsPlugin)
        .init_resource::<MatchState>()
        .init_resource::<SeasonState>()
        .add_event::<AchievementUnlockedEvent>()
        .add_systems(Update, full_time_system);

    // Spawn player with 0 XP
    let player_id = app.world_mut().spawn((
        Player,
        PlayerPosition::Winger,
        Attributes::default(),
        Skills::default(),
        Experience::default(),
    )).id();

    // Set match state to a 1 - 1 Draw with 6.5 rating
    {
        let mut match_state = app.world_mut().resource_mut::<MatchState>();
        match_state.player_team_score = 1;
        match_state.opponent_team_score = 1;
        match_state.player_match_rating = 6.5;
    }

    // Run system
    app.update();

    // Verify player received XP: 50 base + 6.5 * 10 = 115 XP
    let exp = app.world().get::<Experience>(player_id).expect("Player should have Experience");
    assert_eq!(exp.current_xp, 115);
    assert_eq!(exp.career_total_xp, 115);

    // Verify SeasonState updated: match_day = 1, points = 1, record = 0W-1D-0L
    let season = app.world().resource::<SeasonState>();
    assert_eq!(season.current_match_day, 1);
    assert_eq!(season.team_points, 1);
    assert_eq!(season.team_draws, 1);
    assert_eq!(season.team_wins, 0);
    assert_eq!(season.team_losses, 0);
    assert_eq!(season.player_ratings_history, vec![6.5]);

    // Verify state transition to LeagueHub
    let state = app.world().resource::<State<MatchFlowState>>();
    let next_state = app.world().resource::<NextState<MatchFlowState>>();
    assert!(
        *state.get() == MatchFlowState::LeagueHub || matches!(next_state, NextState::Pending(MatchFlowState::LeagueHub))
    );
}
