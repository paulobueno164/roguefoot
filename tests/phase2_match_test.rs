use std::time::Duration;

use bevy::prelude::*;

use football_roguelike::data_config::{
    Attributes, DataConfigPlugin, GameConfig, Player, Skills,
};
use football_roguelike::match_director::{
    MatchDirectorPlugin, MatchDirectorState, MatchEndEvent, OpportunityEvent, StartMatchEvent,
};
use football_roguelike::match_state::{MatchState, MatchStatePlugin};
use football_roguelike::outcome_translator::OutcomeTranslatorPlugin;
use football_roguelike::resolution::{
    ActionResolutionRequestEvent, ActionResolutionResultEvent, ResolutionPlugin,
};

#[test]
fn test_match_state_initialization_and_config() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(DataConfigPlugin)
        .add_plugins(MatchStatePlugin);

    let config = app.world().resource::<GameConfig>();
    assert_eq!(config.match_duration_minutes, 90);
    assert_eq!(config.base_match_rating, 6.0);
    assert_eq!(config.max_match_events, 5);

    let state = app.world().resource::<MatchState>();
    assert_eq!(state.current_minute, 0);
    assert_eq!(state.player_match_rating, 6.0);
    assert_eq!(state.player_team_score, 0);
    assert_eq!(state.opponent_team_score, 0);
    assert!(!state.is_active);
}

#[test]
fn test_match_director_start_and_triggers() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(DataConfigPlugin)
        .add_plugins(MatchStatePlugin)
        .add_plugins(MatchDirectorPlugin);

    app.world_mut().send_event(StartMatchEvent);
    app.update();

    let state = app.world().resource::<MatchState>();
    assert!(state.is_active);
    assert_eq!(state.current_minute, 0);

    let director = app.world().resource::<MatchDirectorState>();
    assert_eq!(director.trigger_minutes.len(), 5);
    assert!(!director.is_paused);
}

#[test]
fn test_match_director_clock_ticks_and_pause_on_trigger() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(DataConfigPlugin)
        .add_plugins(MatchStatePlugin)
        .add_plugins(MatchDirectorPlugin);

    app.world_mut().send_event(StartMatchEvent);
    app.update();

    // Set specific trigger minute
    {
        let mut director = app.world_mut().resource_mut::<MatchDirectorState>();
        director.trigger_minutes = vec![5, 20, 50, 70, 85];
        director.tick_timer.set_duration(Duration::from_millis(0));
    }

    // Tick 5 times to reach minute 5
    for expected_minute in 1..=5 {
        app.update();
        let state = app.world().resource::<MatchState>();
        assert_eq!(state.current_minute, expected_minute);
    }

    let director = app.world().resource::<MatchDirectorState>();
    assert!(director.is_paused);

    // Verify OpportunityEvent was emitted
    let opp_events = app.world().resource::<Events<OpportunityEvent>>();
    let mut cursor = opp_events.get_cursor();
    let opps: Vec<_> = cursor.read(opp_events).cloned().collect();
    assert_eq!(opps.len(), 1);
    assert_eq!(opps[0].minute, 5);
}

#[test]
fn test_outcome_translator_rating_and_score_rules() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(DataConfigPlugin)
        .add_plugins(MatchStatePlugin)
        .add_plugins(MatchDirectorPlugin)
        .add_plugins(ResolutionPlugin)
        .add_plugins(OutcomeTranslatorPlugin);

    // 1. Critical Success (+2 net successes)
    {
        let mut state = app.world_mut().resource_mut::<MatchState>();
        state.reset(6.0);
    }

    app.world_mut().send_event(ActionResolutionResultEvent {
        player_successes: 3,
        npc_successes: 1,
        net_successes: 2,
        outcome_tier_shift: 0,
        player_dice_pool_used: 6,
        npc_dice_pool_used: 4,
        player_target_number_used: 8,
        npc_target_number_used: 8,
    });
    app.update();

    {
        let state = app.world().resource::<MatchState>();
        assert_eq!(state.player_match_rating, 7.0); // 6.0 + 1.0 (SolidSuccess)
        assert_eq!(state.player_team_score, 1);
        assert_eq!(state.opponent_team_score, 0);
    }

    // 2. Normal Success (+1 net success)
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
        assert_eq!(state.player_match_rating, 7.5); // 7.0 + 0.5
        assert_eq!(state.player_team_score, 1); // No additional goal (requires >= 2)
        assert_eq!(state.opponent_team_score, 0);
    }

    // 3. Minor Failure (0 net successes)
    app.world_mut().send_event(ActionResolutionResultEvent {
        player_successes: 1,
        npc_successes: 1,
        net_successes: 0,
        outcome_tier_shift: 0,
        player_dice_pool_used: 5,
        npc_dice_pool_used: 5,
        player_target_number_used: 8,
        npc_target_number_used: 8,
    });
    app.update();

    {
        let state = app.world().resource::<MatchState>();
        assert_eq!(state.player_match_rating, 7.0); // 7.5 - 0.5 = 7.0 (MinorFailure)
        assert_eq!(state.player_team_score, 1);
        assert_eq!(state.opponent_team_score, 0);
    }

    // 4. Solid Failure (-2 net successes)
    app.world_mut().send_event(ActionResolutionResultEvent {
        player_successes: 0,
        npc_successes: 2,
        net_successes: -2,
        outcome_tier_shift: 0,
        player_dice_pool_used: 4,
        npc_dice_pool_used: 4,
        player_target_number_used: 8,
        npc_target_number_used: 8,
    });
    app.update();

    {
        let state = app.world().resource::<MatchState>();
        assert_eq!(state.player_match_rating, 6.0); // 7.0 - 1.0 = 6.0 (SolidFailure)
        assert_eq!(state.player_team_score, 1);
        assert_eq!(state.opponent_team_score, 1); // Opponent scores!
    }

    // 5. Rating Clamp Test (Excessive Success clamped to 10.0)
    {
        let mut state = app.world_mut().resource_mut::<MatchState>();
        state.player_match_rating = 9.5;
    }
    app.world_mut().send_event(ActionResolutionResultEvent {
        player_successes: 10,
        npc_successes: 0,
        net_successes: 10,
        outcome_tier_shift: 0,
        player_dice_pool_used: 10,
        npc_dice_pool_used: 3,
        player_target_number_used: 8,
        npc_target_number_used: 8,
    });
    app.update();

    {
        let state = app.world().resource::<MatchState>();
        assert_eq!(state.player_match_rating, 10.0); // 9.5 + 1.5 = 11.0 -> clamped to 10.0
        assert_eq!(state.player_team_score, 2);
    }

    // 6. Rating Clamp Test (Excessive Failure clamped to 1.0)
    {
        let mut state = app.world_mut().resource_mut::<MatchState>();
        state.player_match_rating = 1.5;
    }
    app.world_mut().send_event(ActionResolutionResultEvent {
        player_successes: 0,
        npc_successes: 20,
        net_successes: -20,
        outcome_tier_shift: 0,
        player_dice_pool_used: 5,
        npc_dice_pool_used: 20,
        player_target_number_used: 8,
        npc_target_number_used: 8,
    });
    app.update();

    {
        let state = app.world().resource::<MatchState>();
        assert_eq!(state.player_match_rating, 1.0); // 1.5 - 1.5 = 0.0 -> clamped to 1.0 minimum
        assert_eq!(state.opponent_team_score, 2);
    }
}

#[test]
fn test_end_to_end_90_minute_simulation_flow() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(DataConfigPlugin)
        .add_plugins(ResolutionPlugin)
        .add_plugins(MatchStatePlugin)
        .add_plugins(MatchDirectorPlugin)
        .add_plugins(OutcomeTranslatorPlugin);

    // Spawn player entity
    app.world_mut().spawn((
        Player,
        Attributes {
            strength: 4,
            agility: 4,
            vision: 3,
            composure: 3,
        },
        Skills {
            shooting: 3,
            dribbling: 3,
            passing: 2,
            tackling: 1,
            positioning: 2,
        },
    ));

    // 1. Kickoff
    app.world_mut().send_event(StartMatchEvent);
    app.update();

    {
        let mut director = app.world_mut().resource_mut::<MatchDirectorState>();
        director.trigger_minutes = vec![15, 30, 45, 60, 75];
        director.tick_timer.set_duration(Duration::from_millis(0));
    }

    let mut opp_cursor = app.world().resource::<Events<OpportunityEvent>>().get_cursor();
    let mut events_resolved = 0;

    // Simulate through the entire 90 minutes
    for _ in 0..150 {
        app.update();

        let is_active = app.world().resource::<MatchState>().is_active;

        let new_opps: Vec<_> = {
            let events = app.world().resource::<Events<OpportunityEvent>>();
            opp_cursor.read(events).cloned().collect()
        };

        for _opp in new_opps {
            events_resolved += 1;
            // Solve opportunity via ActionResolutionRequestEvent
            app.world_mut().send_event(ActionResolutionRequestEvent::simple(7, 4));
        }

        if !is_active {
            break;
        }
    }

    let state = app.world().resource::<MatchState>();
    assert_eq!(state.current_minute, 90);
    assert!(!state.is_active);
    assert_eq!(events_resolved, 5);

    // Check MatchEndEvent
    let end_events = app.world().resource::<Events<MatchEndEvent>>();
    let mut end_cursor = end_events.get_cursor();
    let ends: Vec<_> = end_cursor.read(end_events).cloned().collect();
    assert_eq!(ends.len(), 1);
    assert_eq!(ends[0].final_state.current_minute, 90);
}
