use std::time::Duration;
use bevy::app::ScheduleRunnerPlugin;
use bevy::prelude::*;

use football_roguelike::data_config::{AttributeType, Attributes, DataConfigPlugin, GameConfig, Player, SkillType, Skills};
use football_roguelike::resolution::{ActionResolutionRequestEvent, ActionResolutionResultEvent, ResolutionPlugin};

#[test]
fn test_end_to_end_wod_conflict_flow() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(Duration::from_millis(1))))
        .add_plugins(DataConfigPlugin)
        .add_plugins(ResolutionPlugin);

    // Spawn player with specified stats: Strength 4, Agility 4, Shooting 3, Dribbling 3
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

    app.update();

    // Query player
    let mut query = app.world_mut().query::<(&Attributes, &Skills)>();
    let (attrs, skills) = query.single(app.world());

    // Option 1: Power Shot (Strength + Shooting)
    let strength = attrs.get(AttributeType::Strength);
    let shooting = skills.get(SkillType::Shooting);
    let player_dice_pool = strength + shooting;
    assert_eq!(player_dice_pool, 7); // 4 + 3 = 7

    // Send action resolution request with baseline NPC 4 dice
    let npc_dice_pool = 4;
    app.world_mut().send_event(ActionResolutionRequestEvent::simple(player_dice_pool, npc_dice_pool));

    // Run resolution system
    app.update();

    // Verify ActionResolutionResultEvent
    let events = app.world().resource::<Events<ActionResolutionResultEvent>>();
    let mut cursor = events.get_cursor();
    let results: Vec<_> = cursor.read(events).cloned().collect();

    assert_eq!(results.len(), 1);
    let result = &results[0];
    assert_eq!(result.player_dice_pool_used, 7);
    assert_eq!(result.npc_dice_pool_used, 4);
    assert!(result.player_successes <= 7);
    assert!(result.npc_successes <= 4);
    assert_eq!(
        result.net_successes,
        result.player_successes as i32 - result.npc_successes as i32
    );
}

#[test]
fn test_custom_game_config() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(DataConfigPlugin)
        .add_plugins(ResolutionPlugin);

    // Override config: target number = 10 (only 10s succeed)
    app.insert_resource(GameConfig {
        wod_target_number: 10,
        ..Default::default()
    });

    app.world_mut().send_event(ActionResolutionRequestEvent::simple(10, 5));

    app.update();

    let events = app.world().resource::<Events<ActionResolutionResultEvent>>();
    let mut cursor = events.get_cursor();
    let results: Vec<_> = cursor.read(events).cloned().collect();
    assert_eq!(results.len(), 1);
}
