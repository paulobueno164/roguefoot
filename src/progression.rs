use bevy::prelude::*;

use crate::data_config::{
    xp_cost_for_stat, AttributeType, Attributes, Experience, GameConfig, Player, SkillType,
    Skills, MAX_STAT_CAP,
};
use crate::season::MatchCompletedEvent;

/// Target identifier for upgrading either an Attribute or a Skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UpgradeTarget {
    Attribute(AttributeType),
    Skill(SkillType),
}

impl std::fmt::Display for UpgradeTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UpgradeTarget::Attribute(attr) => write!(f, "Attribute ({})", attr),
            UpgradeTarget::Skill(skill) => write!(f, "Skill ({})", skill),
        }
    }
}

/// Event emitted when XP is awarded to the player following a match.
#[derive(Event, Debug, Clone, Copy, PartialEq, Eq)]
pub struct XpAwardedEvent {
    pub amount: u16,
    pub new_total: u16,
}

/// Event emitted by the UI or game systems requesting an attribute or skill upgrade.
#[derive(Event, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatUpgradeRequestEvent {
    pub target: UpgradeTarget,
}

/// Event emitted after attempting an attribute or skill upgrade.
#[derive(Event, Debug, Clone, PartialEq, Eq)]
pub struct StatUpgradedEvent {
    pub target: UpgradeTarget,
    pub success: bool,
    pub new_level: u8,
    pub remaining_xp: u16,
    pub message: String,
}

/// XP earned for a finished match.
///
/// Formula: `BASE_MATCH_XP + round(rating.clamp(1, 10) * 10)`.
/// Shared by the Bevy progression system and the web frontend.
pub fn match_xp_reward(config: &GameConfig, final_rating: f32) -> u16 {
    let rating_bonus = (final_rating.clamp(1.0, 10.0) * 10.0).round() as u16;
    config.base_match_xp.saturating_add(rating_bonus)
}

/// Validates and applies a single stat upgrade, spending XP on success.
///
/// Pure counterpart of [`stat_upgrade_system`]: same caps, same costs, same
/// player-facing messages, without needing a Bevy `World`.
pub fn try_upgrade_stat(
    target: UpgradeTarget,
    exp: &mut Experience,
    attrs: &mut Attributes,
    skills: &mut Skills,
    config: &GameConfig,
) -> StatUpgradedEvent {
    let (current_val, base_cost, label) = match target {
        UpgradeTarget::Attribute(attr) => (
            attrs.get(attr),
            config.cost_attribute_upgrade,
            attr.to_string(),
        ),
        UpgradeTarget::Skill(skill) => (
            skills.get(skill),
            config.cost_skill_upgrade,
            skill.to_string(),
        ),
    };
    let kind = match target {
        UpgradeTarget::Attribute(_) => "Attribute",
        UpgradeTarget::Skill(_) => "Skill",
    };

    if current_val >= MAX_STAT_CAP {
        return StatUpgradedEvent {
            target,
            success: false,
            new_level: current_val,
            remaining_xp: exp.current_xp,
            message: format!(
                "{} {} is already at maximum cap ({}/{}).",
                kind, label, current_val, MAX_STAT_CAP
            ),
        };
    }

    let next_level = current_val + 1;
    let cost = xp_cost_for_stat(next_level, base_cost);

    if exp.current_xp < cost {
        return StatUpgradedEvent {
            target,
            success: false,
            new_level: current_val,
            remaining_xp: exp.current_xp,
            message: format!(
                "Not enough XP to upgrade {} to level {} (Requires {} XP, you have {} XP).",
                label, next_level, cost, exp.current_xp
            ),
        };
    }

    exp.current_xp -= cost;
    let new_val = match target {
        UpgradeTarget::Attribute(attr) => attrs.try_increment(attr).unwrap_or(current_val),
        UpgradeTarget::Skill(skill) => skills.try_increment(skill).unwrap_or(current_val),
    };

    StatUpgradedEvent {
        target,
        success: true,
        new_level: new_val,
        remaining_xp: exp.current_xp,
        message: format!(
            "Successfully upgraded {} to {}! (Remaining XP: {})",
            label, new_val, exp.current_xp
        ),
    }
}

/// System that calculates and awards XP to the Player entity upon match completion.
pub fn xp_awarding_system(
    mut match_events: EventReader<MatchCompletedEvent>,
    mut player_query: Query<&mut Experience, With<Player>>,
    config: Res<GameConfig>,
    mut xp_events: EventWriter<XpAwardedEvent>,
) {
    for event in match_events.read() {
        let earned_xp = match_xp_reward(&config, event.final_rating);

        for mut exp in player_query.iter_mut() {
            exp.add_xp(earned_xp);
            xp_events.send(XpAwardedEvent {
                amount: earned_xp,
                new_total: exp.current_xp,
            });
        }
    }
}

/// System that validates, spends XP, and upgrades attributes or skills on the Player entity.
pub fn stat_upgrade_system(
    mut upgrade_requests: EventReader<StatUpgradeRequestEvent>,
    mut player_query: Query<(&mut Experience, &mut Attributes, &mut Skills), With<Player>>,
    config: Res<GameConfig>,
    mut upgrade_events: EventWriter<StatUpgradedEvent>,
) {
    for req in upgrade_requests.read() {
        for (mut exp, mut attrs, mut skills) in player_query.iter_mut() {
            let outcome = try_upgrade_stat(req.target, &mut exp, &mut attrs, &mut skills, &config);
            upgrade_events.send(outcome);
        }
    }
}

/// Plugin registering Player Progression events and systems.
pub struct ProgressionPlugin;

impl Plugin for ProgressionPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<crate::season::SeasonPlugin>() {
            app.init_resource::<Events<MatchCompletedEvent>>();
        }
        app.add_event::<XpAwardedEvent>()
            .add_event::<StatUpgradeRequestEvent>()
            .add_event::<StatUpgradedEvent>()
            .add_systems(Update, (xp_awarding_system, stat_upgrade_system));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_config::DataConfigPlugin;

    #[test]
    fn test_xp_awarding_calculation() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(DataConfigPlugin)
            .add_plugins(ProgressionPlugin);

        // Spawn player with Experience
        let player_entity = app.world_mut().spawn((
            Player,
            Attributes::default(),
            Skills::default(),
            Experience::default(),
        )).id();

        // 9.5 rating: 50 + 95 = 145 XP
        app.world_mut().send_event(MatchCompletedEvent {
            player_team_score: 2,
            opponent_team_score: 1,
            final_rating: 9.5,
        });
        app.update();

        let exp = app.world().get::<Experience>(player_entity).unwrap();
        assert_eq!(exp.current_xp, 145);
        assert_eq!(exp.career_total_xp, 145);

        // Another match with 6.0 rating: 50 + 60 = 110 XP -> Total: 255 XP
        app.world_mut().send_event(MatchCompletedEvent {
            player_team_score: 1,
            opponent_team_score: 1,
            final_rating: 6.0,
        });
        app.update();

        let exp_after = app.world().get::<Experience>(player_entity).unwrap();
        assert_eq!(exp_after.current_xp, 255);
        assert_eq!(exp_after.career_total_xp, 255);
    }

    #[test]
    fn test_skill_and_attribute_upgrades() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(DataConfigPlugin)
            .add_plugins(ProgressionPlugin);

        let player_entity = app.world_mut().spawn((
            Player,
            Attributes { strength: 3, agility: 2, vision: 2, composure: 2 },
            Skills { shooting: 3, dribbling: 2, passing: 2, tackling: 1, positioning: 2 },
            Experience { current_xp: 1000, career_total_xp: 1000 },
        )).id();

        // 1. Upgrade skill "Shooting" from 3 to 4 (Cost: 100 * 4 = 400 XP)
        app.world_mut().send_event(StatUpgradeRequestEvent {
            target: UpgradeTarget::Skill(SkillType::Shooting),
        });
        app.update();

        let skills = app.world().get::<Skills>(player_entity).unwrap();
        let exp = app.world().get::<Experience>(player_entity).unwrap();
        assert_eq!(skills.shooting, 4);
        assert_eq!(exp.current_xp, 600);

        // 2. Try upgrading attribute "Strength" from 3 to 4 (Cost: 200 * 4 = 800 XP, but only 600 available -> Fails)
        app.world_mut().send_event(StatUpgradeRequestEvent {
            target: UpgradeTarget::Attribute(AttributeType::Strength),
        });
        app.update();

        let attrs = app.world().get::<Attributes>(player_entity).unwrap();
        let exp2 = app.world().get::<Experience>(player_entity).unwrap();
        assert_eq!(attrs.strength, 3); // Unchanged
        assert_eq!(exp2.current_xp, 600); // XP not deducted

        // 3. Upgrade skill "Dribbling" from 2 to 3 (Cost: 100 * 3 = 300 XP)
        app.world_mut().send_event(StatUpgradeRequestEvent {
            target: UpgradeTarget::Skill(SkillType::Dribbling),
        });
        app.update();

        let skills2 = app.world().get::<Skills>(player_entity).unwrap();
        let exp3 = app.world().get::<Experience>(player_entity).unwrap();
        assert_eq!(skills2.dribbling, 3);
        assert_eq!(exp3.current_xp, 300);
    }
}
