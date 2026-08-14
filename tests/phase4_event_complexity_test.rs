use bevy::prelude::*;

use football_roguelike::data_config::{
    DataConfigPlugin, GameConfig, OutcomeTier, PlayerPosition,
};
use football_roguelike::match_director::{
    MatchDirectorPlugin, OpportunityCatalog, StartMatchEvent,
};
use football_roguelike::match_state::{MatchState, MatchStatePlugin};
use football_roguelike::outcome_translator::OutcomeTranslatorPlugin;
use football_roguelike::resolution::{
    ActionResolutionResultEvent, ResolutionPlugin,
};

#[test]
fn test_position_based_scenario_filtering() {
    let catalog = OpportunityCatalog::default();

    // 1. Defender Position Filtering
    let defender_scenarios: Vec<_> = catalog
        .scenarios
        .iter()
        .filter(|s| s.matches_position(PlayerPosition::Defender))
        .collect();

    assert!(defender_scenarios.iter().any(|s| s.id == "def_counter_stop"));
    assert!(defender_scenarios.iter().any(|s| s.id == "def_aerial_clearance"));
    assert!(defender_scenarios.iter().any(|s| s.id == "shared_penalty_kick"));
    assert!(!defender_scenarios.iter().any(|s| s.id == "st_box_poach"));

    // 2. Striker Position Filtering
    let striker_scenarios: Vec<_> = catalog
        .scenarios
        .iter()
        .filter(|s| s.matches_position(PlayerPosition::Striker))
        .collect();

    assert!(striker_scenarios.iter().any(|s| s.id == "st_box_poach"));
    assert!(striker_scenarios.iter().any(|s| s.id == "st_breakaway_1v1"));
    assert!(striker_scenarios.iter().any(|s| s.id == "shared_penalty_kick"));
    assert!(!striker_scenarios.iter().any(|s| s.id == "def_counter_stop"));

    // 3. Midfielder Position Filtering
    let midfielder_scenarios: Vec<_> = catalog
        .scenarios
        .iter()
        .filter(|s| s.matches_position(PlayerPosition::Midfielder))
        .collect();

    assert!(midfielder_scenarios.iter().any(|s| s.id == "mid_transition_orchestrate"));
    assert!(midfielder_scenarios.iter().any(|s| s.id == "mid_one_two_sequence"));

    // 4. Winger Position Filtering
    let winger_scenarios: Vec<_> = catalog
        .scenarios
        .iter()
        .filter(|s| s.matches_position(PlayerPosition::Winger))
        .collect();

    assert!(winger_scenarios.iter().any(|s| s.id == "wgr_flank_takeon"));
}

#[test]
fn test_hidden_tactical_action_perception_checks() {
    let catalog = OpportunityCatalog::default();

    // Striker Overhead Bicycle Kick requires Vision + Positioning >= 5
    let striker_opp = catalog.scenarios.iter().find(|s| s.id == "st_box_poach").unwrap();
    let bicycle_action = striker_opp
        .actions
        .iter()
        .find(|a| a.is_hidden && a.text.contains("Bicycle Kick"))
        .expect("Should have bicycle kick action");

    assert!(bicycle_action.is_hidden);
    assert_eq!(bicycle_action.min_perception, 5);
    assert!(!bicycle_action.is_unlocked(4)); // Fails with perception 4
    assert!(bicycle_action.is_unlocked(5)); // Passes with perception 5
    assert!(bicycle_action.is_unlocked(7)); // Passes with perception 7

    // Defender Offside Trap Step-Up requires Vision + Positioning >= 4
    let def_opp = catalog.scenarios.iter().find(|s| s.id == "def_counter_stop").unwrap();
    let offside_action = def_opp
        .actions
        .iter()
        .find(|a| a.is_hidden && a.text.contains("Offside Trap"))
        .expect("Should have offside trap action");

    assert!(offside_action.is_hidden);
    assert_eq!(offside_action.min_perception, 4);
    assert!(!offside_action.is_unlocked(3));
    assert!(offside_action.is_unlocked(4));
}

#[test]
fn test_tiered_success_failure_outcomes_and_momentum() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(DataConfigPlugin)
        .add_plugins(MatchStatePlugin)
        .add_plugins(MatchDirectorPlugin)
        .add_plugins(ResolutionPlugin)
        .add_plugins(OutcomeTranslatorPlugin);

    // Initial Match State at 6.0 rating
    app.world_mut().send_event(StartMatchEvent);
    app.update();

    // 1. Critical Success (+3 net dice) -> +1.5 rating, goal scored, +1 momentum bonus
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

    {
        let state = app.world().resource::<MatchState>();
        assert_eq!(state.player_match_rating, 7.5);
        assert_eq!(state.player_team_score, 1);
        assert_eq!(state.last_outcome_tier, Some(OutcomeTier::CriticalSuccess));
        assert_eq!(state.bonus_player_dice_next, 1); // +1 momentum bonus for next action
    }

    // 2. Minor Success (+1 net dice, "Almost Fail") -> +0.5 rating, no additional goal, 0 momentum bonus
    app.world_mut().send_event(ActionResolutionResultEvent {
        player_successes: 2,
        npc_successes: 1,
        net_successes: 1,
        outcome_tier_shift: 0,
        player_dice_pool_used: 5,
        npc_dice_pool_used: 4,
        player_target_number_used: 8,
        npc_target_number_used: 8,
    });
    app.update();

    {
        let state = app.world().resource::<MatchState>();
        assert_eq!(state.player_match_rating, 8.0);
        assert_eq!(state.player_team_score, 1);
        assert_eq!(state.last_outcome_tier, Some(OutcomeTier::MinorSuccess));
        assert_eq!(state.bonus_player_dice_next, 0);
    }

    // 3. Critical Failure (-3 net dice) -> -1.5 rating, opponent goal scored, -1 momentum penalty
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

    {
        let state = app.world().resource::<MatchState>();
        assert_eq!(state.player_match_rating, 6.5);
        assert_eq!(state.opponent_team_score, 1);
        assert_eq!(state.last_outcome_tier, Some(OutcomeTier::CriticalFailure));
        assert_eq!(state.bonus_player_dice_next, -1);
    }
}

#[test]
fn test_multi_step_event_complexity_chain() {
    let catalog = OpportunityCatalog::default();

    // Find Defender scenario that chains on Critical Success
    let def_opp = catalog.scenarios.iter().find(|s| s.id == "def_counter_stop").unwrap();
    let tackle_action = def_opp
        .actions
        .iter()
        .find(|a| a.text.contains("Slide Tackle"))
        .unwrap();

    // Verify chained next step configuration
    assert!(tackle_action.critical_next_step.is_some());
    let chained_step = tackle_action.critical_next_step.as_ref().unwrap();
    assert_eq!(chained_step.id, "def_counter_breakout");
    assert!(chained_step.is_chain_step);
    assert_eq!(chained_step.chain_step_index, 2);
    assert!(chained_step.actions.len() >= 4);
    assert!(chained_step.actions.iter().any(|a| a.text.contains("Diagonal Long Ball")));

    // Find Midfielder scenario that chains on Critical Success
    let mid_opp = catalog.scenarios.iter().find(|s| s.id == "mid_one_two_sequence").unwrap();
    let one_two_action = mid_opp
        .actions
        .iter()
        .find(|a| a.text.contains("One-Two Pass"))
        .unwrap();

    assert!(one_two_action.critical_next_step.is_some());
    let chained_one_two = one_two_action.critical_next_step.as_ref().unwrap();
    assert_eq!(chained_one_two.id, "mid_one_two_return");
    assert!(chained_one_two.is_chain_step);
    assert_eq!(chained_one_two.chain_step_index, 2);
}

#[test]
fn test_contextual_variations_description() {
    let catalog = OpportunityCatalog::default();
    let opp = catalog.scenarios.iter().find(|s| s.id == "shared_penalty_kick").unwrap();

    // Check with High Momentum (Critical Success in past event)
    let desc_high_momentum = opp.formatted_description(Some(OutcomeTier::CriticalSuccess));
    assert!(desc_high_momentum.contains("MOMENTUM HIGH"));
    assert!(desc_high_momentum.contains("penalty kick"));

    // Check with Under Pressure (Minor Success / contested in past event)
    let desc_pressure = opp.formatted_description(Some(OutcomeTier::MinorSuccess));
    assert!(desc_pressure.contains("UNDER PRESSURE"));

    // Check with Danger Zone (Critical Failure in past event)
    let desc_danger = opp.formatted_description(Some(OutcomeTier::CriticalFailure));
    assert!(desc_danger.contains("DANGER ZONE"));
}

#[test]
fn test_all_scenarios_have_expanded_actions_and_hidden_tactical_options() {
    let catalog = OpportunityCatalog::default();
    for scenario in &catalog.scenarios {
        let explicit_actions: Vec<_> = scenario.actions.iter().filter(|a| !a.is_hidden).collect();
        let hidden_actions: Vec<_> = scenario.actions.iter().filter(|a| a.is_hidden).collect();

        assert!(
            explicit_actions.len() >= 3,
            "Scenario {} has {} explicit actions, expected at least 3",
            scenario.id,
            explicit_actions.len()
        );
        assert!(
            !hidden_actions.is_empty(),
            "Scenario {} has no hidden tactical actions, expected at least 1",
            scenario.id
        );
        assert!(
            scenario.actions.len() >= 4,
            "Scenario {} total actions {} < 4",
            scenario.id,
            scenario.actions.len()
        );
    }
}

#[test]
fn test_outcome_tier_shift_dynamic_modifier() {
    let config = GameConfig::default();

    // Normal net 2 = SolidSuccess
    let tier_normal = OutcomeTier::from_net_successes_with_shift(2, 0, &config);
    assert_eq!(tier_normal, OutcomeTier::SolidSuccess);

    // Net 2 with +1 tier shift = CriticalSuccess!
    let tier_shifted = OutcomeTier::from_net_successes_with_shift(2, 1, &config);
    assert_eq!(tier_shifted, OutcomeTier::CriticalSuccess);

    // Net 1 with +1 tier shift = SolidSuccess!
    let tier_shifted_solid = OutcomeTier::from_net_successes_with_shift(1, 1, &config);
    assert_eq!(tier_shifted_solid, OutcomeTier::SolidSuccess);

    // Net 1 with -1 tier shift = MinorFailure!
    let tier_penalty = OutcomeTier::from_net_successes_with_shift(1, -1, &config);
    assert_eq!(tier_penalty, OutcomeTier::MinorFailure);
}
