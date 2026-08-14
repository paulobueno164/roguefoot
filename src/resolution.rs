use bevy::prelude::*;
use rand::Rng;

use crate::data_config::GameConfig;

/// Event requested to resolve a WoD-style contested dice roll.
#[derive(Event, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionResolutionRequestEvent {
    /// Total dice pool for the player
    pub player_dice_pool: u8,
    /// Total dice pool for the opposition / NPC
    pub npc_dice_pool: u8,
    /// Target number for player dice roll (None = defaults to config.wod_target_number)
    pub player_target_number: Option<u8>,
    /// Target number for NPC dice roll (None = defaults to config.wod_target_number)
    pub npc_target_number: Option<u8>,
    /// Shift applied to outcome evaluation (e.g. +1 for higher critical chance)
    pub outcome_tier_shift: i8,
}

impl ActionResolutionRequestEvent {
    pub fn simple(player_dice_pool: u8, npc_dice_pool: u8) -> Self {
        Self {
            player_dice_pool,
            npc_dice_pool,
            player_target_number: None,
            npc_target_number: None,
            outcome_tier_shift: 0,
        }
    }
}

/// Event emitted containing the outcome of the WoD dice roll calculation.
#[derive(Event, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionResolutionResultEvent {
    pub player_successes: u8,
    pub npc_successes: u8,
    pub net_successes: i32,
    pub outcome_tier_shift: i8,
    /// Raw pools and target numbers passed back for debugging / logging purposes
    pub player_dice_pool_used: u8,
    pub npc_dice_pool_used: u8,
    pub player_target_number_used: u8,
    pub npc_target_number_used: u8,
}

/// Pure helper function to roll dice against a target number and count successes.
pub fn roll_dice_pool<R: Rng + ?Sized>(rng: &mut R, dice_count: u8, faces: u8, target_number: u8) -> (u8, Vec<u8>) {
    if dice_count == 0 || faces == 0 {
        return (0, Vec::new());
    }

    let mut successes = 0;
    let mut rolls = Vec::with_capacity(dice_count as usize);

    for _ in 0..dice_count {
        let roll: u8 = rng.gen_range(1..=faces);
        if roll >= target_number {
            successes += 1;
        }
        rolls.push(roll);
    }

    (successes, rolls)
}

/// System that processes `ActionResolutionRequestEvent`s and emits `ActionResolutionResultEvent`s.
pub fn resolve_action_system(
    mut request_events: EventReader<ActionResolutionRequestEvent>,
    mut result_events: EventWriter<ActionResolutionResultEvent>,
    config: Res<GameConfig>,
) {
    let mut rng = rand::thread_rng();

    for req in request_events.read() {
        let player_tn = req.player_target_number.unwrap_or(config.wod_target_number);
        let npc_tn = req.npc_target_number.unwrap_or(config.wod_target_number);

        let (player_successes, _) = roll_dice_pool(
            &mut rng,
            req.player_dice_pool,
            config.wod_dice_faces,
            player_tn,
        );

        let (npc_successes, _) = roll_dice_pool(
            &mut rng,
            req.npc_dice_pool,
            config.wod_dice_faces,
            npc_tn,
        );

        let net_successes = player_successes as i32 - npc_successes as i32;

        result_events.send(ActionResolutionResultEvent {
            player_successes,
            npc_successes,
            net_successes,
            outcome_tier_shift: req.outcome_tier_shift,
            player_dice_pool_used: req.player_dice_pool,
            npc_dice_pool_used: req.npc_dice_pool,
            player_target_number_used: player_tn,
            npc_target_number_used: npc_tn,
        });
    }
}

/// Resolution Engine Plugin registering the events and resolution system.
pub struct ResolutionPlugin;

impl Plugin for ResolutionPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<ActionResolutionRequestEvent>()
            .add_event::<ActionResolutionResultEvent>()
            .add_systems(Update, resolve_action_system);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roll_dice_pool_zero_dice() {
        let mut rng = rand::thread_rng();
        let (successes, rolls) = roll_dice_pool(&mut rng, 0, 10, 8);
        assert_eq!(successes, 0);
        assert!(rolls.is_empty());
    }

    #[test]
    fn test_resolution_in_bevy_app() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(crate::data_config::DataConfigPlugin)
            .add_plugins(ResolutionPlugin);

        // Send a request event
        app.world_mut().send_event(ActionResolutionRequestEvent::simple(5, 3));

        // Run one update cycle
        app.update();

        // Check if ActionResolutionResultEvent was sent
        let events = app.world().resource::<Events<ActionResolutionResultEvent>>();
        let mut cursor = events.get_cursor();
        let results: Vec<_> = cursor.read(events).cloned().collect();

        assert_eq!(results.len(), 1);
        let res = &results[0];
        assert_eq!(res.player_dice_pool_used, 5);
        assert_eq!(res.npc_dice_pool_used, 3);
        assert_eq!(res.net_successes, res.player_successes as i32 - res.npc_successes as i32);
    }
}
