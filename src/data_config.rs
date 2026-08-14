use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const MATCH_DURATION_MINUTES: u8 = 90;
pub const BASE_MATCH_RATING: f32 = 6.0;
pub const MAX_MATCH_EVENTS: u8 = 5;

// Phase 3 Season & Progression Constants
pub const MATCHES_PER_SEASON: u8 = 5;
pub const PROMOTION_POINT_TARGET: u8 = 10;
pub const MINIMUM_RATING_THRESHOLD: f32 = 5.0;
pub const BASE_MATCH_XP: u16 = 50;
pub const COST_SKILL_UPGRADE: u16 = 100;
pub const COST_ATTRIBUTE_UPGRADE: u16 = 200;
pub const MAX_STAT_CAP: u8 = 5;
pub const BASE_CREATION_POINT_POOL: u16 = 12;

/// Player on-pitch position / archetype.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlayerPosition {
    Striker,
    Winger,
    Midfielder,
    Defender,
    Goalkeeper,
}

impl PlayerPosition {
    pub fn all() -> &'static [PlayerPosition] {
        &[
            PlayerPosition::Striker,
            PlayerPosition::Winger,
            PlayerPosition::Midfielder,
            PlayerPosition::Defender,
            PlayerPosition::Goalkeeper,
        ]
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            PlayerPosition::Striker => "Striker (ST)",
            PlayerPosition::Winger => "Winger (WG)",
            PlayerPosition::Midfielder => "Midfielder (MF)",
            PlayerPosition::Defender => "Defender (DF)",
            PlayerPosition::Goalkeeper => "Goalkeeper (GK)",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            PlayerPosition::Striker => "Goalscoring spearhead. Focus on Strength, Shooting & Positioning.",
            PlayerPosition::Winger => "Dynamic wide attacker. Focus on Agility, Dribbling & Passing.",
            PlayerPosition::Midfielder => "Engine room orchestrator. Focus on Vision, Passing & Composure.",
            PlayerPosition::Defender => "Backline guardian. Focus on Strength, Tackling & Positioning.",
            PlayerPosition::Goalkeeper => "Last line of defense. Focus on Agility, Composure, Tackling & Positioning.",
        }
    }
}

impl std::fmt::Display for PlayerPosition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

/// Simulation speed setting for the match clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GameSpeed {
    Slow,
    #[default]
    Normal,
    Fast,
    Instant,
}

impl GameSpeed {
    pub fn all() -> &'static [GameSpeed] {
        &[
            GameSpeed::Slow,
            GameSpeed::Normal,
            GameSpeed::Fast,
            GameSpeed::Instant,
        ]
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            GameSpeed::Slow => "Slow (1.0s per min)",
            GameSpeed::Normal => "Normal (500ms per min)",
            GameSpeed::Fast => "Fast (150ms per min)",
            GameSpeed::Instant => "Instant (15ms per min)",
        }
    }

    pub fn tick_duration(&self) -> std::time::Duration {
        match self {
            GameSpeed::Slow => std::time::Duration::from_millis(1000),
            GameSpeed::Normal => std::time::Duration::from_millis(500),
            GameSpeed::Fast => std::time::Duration::from_millis(150),
            GameSpeed::Instant => std::time::Duration::from_millis(15),
        }
    }
}

impl std::fmt::Display for GameSpeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

/// Centralized game rules configuration resource for the WoD dice system, match, season, and RPG progression settings.
#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
pub struct GameConfig {
    /// The number required on a die (inclusive) to score a success (Default: 8).
    pub wod_target_number: u8,
    /// The number of faces on each die rolled (Default: 10 for D10).
    pub wod_dice_faces: u8,
    /// Total duration of the match in minutes (Default: 90).
    pub match_duration_minutes: u8,
    /// Traditional football starting rating (Default: 6.0).
    pub base_match_rating: f32,
    /// Total number of interactive opportunities per match (Default: 5).
    pub max_match_events: u8,
    /// Total matches in a campaign season (Default: 5).
    pub matches_per_season: u8,
    /// League points needed for promotion/victory (Default: 10).
    pub promotion_point_target: u8,
    /// Minimum average match rating required before getting fired (Default: 5.0).
    pub minimum_rating_threshold: f32,
    /// Base XP awarded per match (Default: 50).
    pub base_match_xp: u16,
    /// Base XP cost to upgrade a skill (Default: 100).
    pub cost_skill_upgrade: u16,
    /// Base XP cost to upgrade an attribute (Default: 200).
    pub cost_attribute_upgrade: u16,
    /// Base pool of points for character creation (Default: 12).
    pub creation_point_pool: u16,
    /// Net successes required for a Critical Success (Default: 3).
    pub critical_success_threshold: u8,
    /// Net successes required for a Solid Success (Default: 2).
    pub solid_success_threshold: u8,
    /// Net successes required for a Minor Success / Almost Fail (Default: 1).
    pub minor_success_threshold: u8,
    /// Net successes at or below which a Critical Failure occurs (Default: -3).
    pub critical_failure_threshold: i8,
    /// Whether to display explicit dice pools, chances, and modifiers in the UI (Default: false).
    #[serde(default)]
    pub show_dice_modifiers: bool,
    /// Pacing/speed of the match simulation clock.
    #[serde(default)]
    pub game_speed: GameSpeed,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            wod_target_number: 8,
            wod_dice_faces: 10,
            match_duration_minutes: MATCH_DURATION_MINUTES,
            base_match_rating: BASE_MATCH_RATING,
            max_match_events: MAX_MATCH_EVENTS,
            matches_per_season: MATCHES_PER_SEASON,
            promotion_point_target: PROMOTION_POINT_TARGET,
            minimum_rating_threshold: MINIMUM_RATING_THRESHOLD,
            base_match_xp: BASE_MATCH_XP,
            cost_skill_upgrade: COST_SKILL_UPGRADE,
            cost_attribute_upgrade: COST_ATTRIBUTE_UPGRADE,
            creation_point_pool: BASE_CREATION_POINT_POOL,
            critical_success_threshold: 3,
            solid_success_threshold: 2,
            minor_success_threshold: 1,
            critical_failure_threshold: -3,
            show_dice_modifiers: false,
            game_speed: GameSpeed::Normal,
        }
    }
}

/// Differentiated outcome tiers reflecting resolution quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OutcomeTier {
    /// 3+ Net Successes: Masterful play, maximum rating boost, creates high-threat chain/goal.
    CriticalSuccess,
    /// 2 Net Successes: Clean solid execution, good rating boost, retains possession.
    SolidSuccess,
    /// 1 Net Success: Barely succeeded / almost fail, modest rating boost, keeps play alive under pressure.
    MinorSuccess,
    /// -1 Net Successes: Barely failed / minor error, slight rating dip, out of play or contested ball.
    MinorFailure,
    /// -2 Net Successes: Clear failure / dispossessed cleanly, moderate rating dip, opponent gains initiative.
    SolidFailure,
    /// -3 or worse: Critical blunder / defensive catastrophe, severe rating dip, opponent dangerous chance/goal.
    CriticalFailure,
}

impl OutcomeTier {
    pub fn from_net_successes(net: i32, config: &GameConfig) -> Self {
        Self::from_net_successes_with_shift(net, 0, config)
    }

    pub fn from_net_successes_with_shift(net: i32, shift: i8, config: &GameConfig) -> Self {
        let effective_net = net + shift as i32;
        if effective_net >= config.critical_success_threshold as i32 {
            OutcomeTier::CriticalSuccess
        } else if effective_net >= config.solid_success_threshold as i32 {
            OutcomeTier::SolidSuccess
        } else if effective_net >= config.minor_success_threshold as i32 {
            OutcomeTier::MinorSuccess
        } else if effective_net <= config.critical_failure_threshold as i32 {
            OutcomeTier::CriticalFailure
        } else if effective_net <= -2 {
            OutcomeTier::SolidFailure
        } else {
            OutcomeTier::MinorFailure
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            OutcomeTier::CriticalSuccess => "CRITICAL SUCCESS",
            OutcomeTier::SolidSuccess => "SOLID SUCCESS",
            OutcomeTier::MinorSuccess => "ALMOST FAILED (BARELY SUCCEEDED)",
            OutcomeTier::MinorFailure => "MINOR FAILURE",
            OutcomeTier::SolidFailure => "CLEAR FAILURE",
            OutcomeTier::CriticalFailure => "CRITICAL BLUNDER",
        }
    }

    pub fn is_success(&self) -> bool {
        matches!(
            self,
            OutcomeTier::CriticalSuccess | OutcomeTier::SolidSuccess | OutcomeTier::MinorSuccess
        )
    }

    pub fn rating_impact(&self) -> f32 {
        match self {
            OutcomeTier::CriticalSuccess => 1.5,
            OutcomeTier::SolidSuccess => 1.0,
            OutcomeTier::MinorSuccess => 0.5,
            OutcomeTier::MinorFailure => -0.5,
            OutcomeTier::SolidFailure => -1.0,
            OutcomeTier::CriticalFailure => -1.5,
        }
    }

    pub fn momentum_bonus(&self) -> i8 {
        match self {
            OutcomeTier::CriticalSuccess => 1,
            OutcomeTier::CriticalFailure => -1,
            _ => 0,
        }
    }
}

/// The core physical and mental attributes of a player (Range 1-5).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attributes {
    /// Physical Power (Range: 1-5)
    pub strength: u8,
    /// Speed / Balance (Range: 1-5)
    pub agility: u8,
    /// Mental Awareness / Vision (Range: 1-5)
    pub vision: u8,
    /// Nerve / Focus under pressure (Range: 1-5)
    pub composure: u8,
}

pub const ATTRIBUTE_BASE_VALUE: u8 = 1;
pub const SKILL_BASE_VALUE: u8 = 0;

/// Calculate the point-pool cost to increment a stat by 1 with diminishing returns.
/// The Nth point invested into a stat costs N points from the pool.
/// E.g.
/// - Base -> Base + 1 (1st upgrade): 1 pt
/// - Base + 1 -> Base + 2 (2nd upgrade): 2 pts
/// - Base + 2 -> Base + 3 (3rd upgrade): 3 pts
/// - Base + 3 -> Base + 4 (4th upgrade): 4 pts
pub fn point_cost_for_next_rank(current_val: u8, base_val: u8) -> u16 {
    if current_val >= MAX_STAT_CAP {
        return u16::MAX;
    }
    let current_rank = current_val.saturating_sub(base_val);
    (current_rank as u16) + 1
}

/// Calculate the point-pool refund if decrementing a stat by 1.
pub fn point_refund_for_previous_rank(current_val: u8, base_val: u8) -> u16 {
    if current_val <= base_val {
        return 0;
    }
    let previous_val = current_val - 1;
    point_cost_for_next_rank(previous_val, base_val)
}

/// Calculate XP cost for leveling up a stat with diminishing returns.
/// Formula: base_cost * target_level
pub fn xp_cost_for_stat(target_level: u8, base_cost: u16) -> u16 {
    base_cost.saturating_mul(target_level as u16)
}

impl Default for Attributes {
    fn default() -> Self {
        Self {
            strength: ATTRIBUTE_BASE_VALUE,
            agility: ATTRIBUTE_BASE_VALUE,
            vision: ATTRIBUTE_BASE_VALUE,
            composure: ATTRIBUTE_BASE_VALUE,
        }
    }
}

impl Attributes {
    pub fn get(&self, attr: AttributeType) -> u8 {
        match attr {
            AttributeType::Strength => self.strength,
            AttributeType::Agility => self.agility,
            AttributeType::Vision => self.vision,
            AttributeType::Composure => self.composure,
        }
    }

    pub fn set(&mut self, attr: AttributeType, value: u8) {
        match attr {
            AttributeType::Strength => self.strength = value,
            AttributeType::Agility => self.agility = value,
            AttributeType::Vision => self.vision = value,
            AttributeType::Composure => self.composure = value,
        }
    }

    pub fn try_increment(&mut self, attr: AttributeType) -> Result<u8, &'static str> {
        let current = self.get(attr);
        if current >= MAX_STAT_CAP {
            return Err("Attribute is already at the maximum cap (5).");
        }
        let new_val = current + 1;
        self.set(attr, new_val);
        Ok(new_val)
    }
}

/// The football skills of an entity (Range 0-5).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Skills {
    pub shooting: u8,
    pub dribbling: u8,
    pub passing: u8,
    pub tackling: u8,
    pub positioning: u8,
}

impl Skills {
    pub fn get(&self, skill: SkillType) -> u8 {
        match skill {
            SkillType::Shooting => self.shooting,
            SkillType::Dribbling => self.dribbling,
            SkillType::Passing => self.passing,
            SkillType::Tackling => self.tackling,
            SkillType::Positioning => self.positioning,
        }
    }

    pub fn set(&mut self, skill: SkillType, value: u8) {
        match skill {
            SkillType::Shooting => self.shooting = value,
            SkillType::Dribbling => self.dribbling = value,
            SkillType::Passing => self.passing = value,
            SkillType::Tackling => self.tackling = value,
            SkillType::Positioning => self.positioning = value,
        }
    }

    pub fn try_increment(&mut self, skill: SkillType) -> Result<u8, &'static str> {
        let current = self.get(skill);
        if current >= MAX_STAT_CAP {
            return Err("Skill is already at the maximum cap (5).");
        }
        let new_val = current + 1;
        self.set(skill, new_val);
        Ok(new_val)
    }
}

/// Enum identifiers for Attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AttributeType {
    Strength,
    Agility,
    Vision,
    Composure,
}

impl AttributeType {
    pub fn all() -> &'static [AttributeType] {
        &[
            AttributeType::Strength,
            AttributeType::Agility,
            AttributeType::Vision,
            AttributeType::Composure,
        ]
    }
}

impl std::fmt::Display for AttributeType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AttributeType::Strength => write!(f, "Strength"),
            AttributeType::Agility => write!(f, "Agility"),
            AttributeType::Vision => write!(f, "Vision"),
            AttributeType::Composure => write!(f, "Composure"),
        }
    }
}

/// Enum identifiers for Skills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SkillType {
    Shooting,
    Dribbling,
    Passing,
    Tackling,
    Positioning,
}

impl SkillType {
    pub fn all() -> &'static [SkillType] {
        &[
            SkillType::Shooting,
            SkillType::Dribbling,
            SkillType::Passing,
            SkillType::Tackling,
            SkillType::Positioning,
        ]
    }
}

impl std::fmt::Display for SkillType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SkillType::Shooting => write!(f, "Shooting"),
            SkillType::Dribbling => write!(f, "Dribbling"),
            SkillType::Passing => write!(f, "Passing"),
            SkillType::Tackling => write!(f, "Tackling"),
            SkillType::Positioning => write!(f, "Positioning"),
        }
    }
}

/// Marker component for the Player entity.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player;

/// Experience Points component tracking available and career XP for the Player entity.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Experience {
    pub current_xp: u16,
    pub career_total_xp: u32,
}

impl Experience {
    pub fn new(initial_xp: u16) -> Self {
        Self {
            current_xp: initial_xp,
            career_total_xp: initial_xp as u32,
        }
    }

    pub fn add_xp(&mut self, amount: u16) {
        self.current_xp = self.current_xp.saturating_add(amount);
        self.career_total_xp = self.career_total_xp.saturating_add(amount as u32);
    }

    pub fn try_spend_xp(&mut self, cost: u16) -> Result<u16, &'static str> {
        if self.current_xp < cost {
            return Err("Insufficient XP.");
        }
        self.current_xp -= cost;
        Ok(self.current_xp)
    }
}

/// Plugin to register Module 1's resources and types.
pub struct DataConfigPlugin;

impl Plugin for DataConfigPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameConfig>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_game_config_defaults() {
        let config = GameConfig::default();
        assert_eq!(config.wod_target_number, 8);
        assert_eq!(config.wod_dice_faces, 10);
        assert_eq!(config.matches_per_season, 5);
        assert_eq!(config.promotion_point_target, 10);
        assert_eq!(config.minimum_rating_threshold, 5.0);
        assert_eq!(config.base_match_xp, 50);
        assert_eq!(config.cost_skill_upgrade, 100);
        assert_eq!(config.cost_attribute_upgrade, 200);
        assert_eq!(config.creation_point_pool, 12);
    }

    #[test]
    fn test_diminishing_returns_math() {
        // Attribute base 1 -> 2 (1st point costs 1)
        assert_eq!(point_cost_for_next_rank(1, ATTRIBUTE_BASE_VALUE), 1);
        // Attribute 2 -> 3 (2nd point costs 2)
        assert_eq!(point_cost_for_next_rank(2, ATTRIBUTE_BASE_VALUE), 2);
        // Attribute 3 -> 4 (3rd point costs 3)
        assert_eq!(point_cost_for_next_rank(3, ATTRIBUTE_BASE_VALUE), 3);
        // Attribute 4 -> 5 (4th point costs 4)
        assert_eq!(point_cost_for_next_rank(4, ATTRIBUTE_BASE_VALUE), 4);

        // Refund 5 -> 4 is 4
        assert_eq!(point_refund_for_previous_rank(5, ATTRIBUTE_BASE_VALUE), 4);
        // Refund 4 -> 3 is 3
        assert_eq!(point_refund_for_previous_rank(4, ATTRIBUTE_BASE_VALUE), 3);
        // Refund 2 -> 1 is 1
        assert_eq!(point_refund_for_previous_rank(2, ATTRIBUTE_BASE_VALUE), 1);
        // Refund at base 1 is 0
        assert_eq!(point_refund_for_previous_rank(1, ATTRIBUTE_BASE_VALUE), 0);
    }

    #[test]
    fn test_attribute_get_and_increment() {
        let mut attrs = Attributes {
            strength: 4,
            agility: 3,
            vision: 2,
            composure: 5,
        };
        assert_eq!(attrs.get(AttributeType::Strength), 4);
        assert_eq!(attrs.get(AttributeType::Agility), 3);
        assert_eq!(attrs.get(AttributeType::Vision), 2);
        assert_eq!(attrs.get(AttributeType::Composure), 5);

        assert_eq!(attrs.try_increment(AttributeType::Strength), Ok(5));
        assert_eq!(attrs.get(AttributeType::Strength), 5);
        assert!(attrs.try_increment(AttributeType::Strength).is_err());
        assert!(attrs.try_increment(AttributeType::Composure).is_err());
    }

    #[test]
    fn test_skill_get_and_increment() {
        let mut skills = Skills {
            shooting: 4,
            dribbling: 4,
            passing: 3,
            tackling: 2,
            positioning: 1,
        };
        assert_eq!(skills.get(SkillType::Shooting), 4);
        assert_eq!(skills.try_increment(SkillType::Shooting), Ok(5));
        assert!(skills.try_increment(SkillType::Shooting).is_err());
    }

    #[test]
    fn test_experience_operations() {
        let mut exp = Experience::default();
        assert_eq!(exp.current_xp, 0);
        assert_eq!(exp.career_total_xp, 0);

        exp.add_xp(145);
        assert_eq!(exp.current_xp, 145);
        assert_eq!(exp.career_total_xp, 145);

        assert!(exp.try_spend_xp(200).is_err());
        assert_eq!(exp.try_spend_xp(100), Ok(45));
        assert_eq!(exp.current_xp, 45);
        assert_eq!(exp.career_total_xp, 145);
    }

    #[test]
    fn test_outcome_tier_classification() {
        let config = GameConfig::default();
        assert_eq!(OutcomeTier::from_net_successes(4, &config), OutcomeTier::CriticalSuccess);
        assert_eq!(OutcomeTier::from_net_successes(3, &config), OutcomeTier::CriticalSuccess);
        assert_eq!(OutcomeTier::from_net_successes(2, &config), OutcomeTier::SolidSuccess);
        assert_eq!(OutcomeTier::from_net_successes(1, &config), OutcomeTier::MinorSuccess);
        assert_eq!(OutcomeTier::from_net_successes(0, &config), OutcomeTier::MinorFailure);
        assert_eq!(OutcomeTier::from_net_successes(-1, &config), OutcomeTier::MinorFailure);
        assert_eq!(OutcomeTier::from_net_successes(-2, &config), OutcomeTier::SolidFailure);
        assert_eq!(OutcomeTier::from_net_successes(-3, &config), OutcomeTier::CriticalFailure);
        assert_eq!(OutcomeTier::from_net_successes(-5, &config), OutcomeTier::CriticalFailure);

        assert!(OutcomeTier::CriticalSuccess.is_success());
        assert!(OutcomeTier::SolidSuccess.is_success());
        assert!(OutcomeTier::MinorSuccess.is_success());
        assert!(!OutcomeTier::MinorFailure.is_success());
        assert!(!OutcomeTier::SolidFailure.is_success());
        assert!(!OutcomeTier::CriticalFailure.is_success());

        assert_eq!(OutcomeTier::CriticalSuccess.momentum_bonus(), 1);
        assert_eq!(OutcomeTier::CriticalFailure.momentum_bonus(), -1);
        assert_eq!(OutcomeTier::SolidSuccess.momentum_bonus(), 0);
    }
}
