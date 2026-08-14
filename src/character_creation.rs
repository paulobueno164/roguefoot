use bevy::prelude::*;

use crate::data_config::{
    point_cost_for_next_rank, point_refund_for_previous_rank, Attributes, PlayerPosition,
    Skills, ATTRIBUTE_BASE_VALUE, MAX_STAT_CAP, SKILL_BASE_VALUE,
};
use crate::progression::UpgradeTarget;

/// Temporary draft resource tracking player choices during character creation.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct CharacterCreationDraft {
    pub position: Option<PlayerPosition>,
    pub attributes: Attributes,
    pub skills: Skills,
    pub total_pool: u16,
    pub remaining_pool: u16,
    pub history: Vec<UpgradeTarget>,
}

impl CharacterCreationDraft {
    pub fn new(total_pool: u16) -> Self {
        Self {
            position: None,
            attributes: Attributes::default(),
            skills: Skills::default(),
            total_pool,
            remaining_pool: total_pool,
            history: Vec::new(),
        }
    }

    pub fn set_position(&mut self, pos: PlayerPosition) {
        self.position = Some(pos);
    }

    pub fn get_stat_value(&self, target: UpgradeTarget) -> u8 {
        match target {
            UpgradeTarget::Attribute(attr) => self.attributes.get(attr),
            UpgradeTarget::Skill(skill) => self.skills.get(skill),
        }
    }

    pub fn cost_to_increase(&self, target: UpgradeTarget) -> u16 {
        match target {
            UpgradeTarget::Attribute(attr) => {
                let current = self.attributes.get(attr);
                point_cost_for_next_rank(current, ATTRIBUTE_BASE_VALUE)
            }
            UpgradeTarget::Skill(skill) => {
                let current = self.skills.get(skill);
                point_cost_for_next_rank(current, SKILL_BASE_VALUE)
            }
        }
    }

    pub fn refund_from_decrease(&self, target: UpgradeTarget) -> u16 {
        match target {
            UpgradeTarget::Attribute(attr) => {
                let current = self.attributes.get(attr);
                point_refund_for_previous_rank(current, ATTRIBUTE_BASE_VALUE)
            }
            UpgradeTarget::Skill(skill) => {
                let current = self.skills.get(skill);
                point_refund_for_previous_rank(current, SKILL_BASE_VALUE)
            }
        }
    }

    pub fn can_increase(&self, target: UpgradeTarget) -> bool {
        let current = self.get_stat_value(target);
        if current >= MAX_STAT_CAP {
            return false;
        }
        let cost = self.cost_to_increase(target);
        self.remaining_pool >= cost
    }

    pub fn try_increase(&mut self, target: UpgradeTarget) -> Result<u16, &'static str> {
        let current = self.get_stat_value(target);
        if current >= MAX_STAT_CAP {
            return Err("Stat is already at maximum cap (5).");
        }
        let cost = self.cost_to_increase(target);
        if self.remaining_pool < cost {
            return Err("Not enough creation points remaining.");
        }

        self.remaining_pool -= cost;
        match target {
            UpgradeTarget::Attribute(attr) => {
                let _ = self.attributes.try_increment(attr);
            }
            UpgradeTarget::Skill(skill) => {
                let _ = self.skills.try_increment(skill);
            }
        }
        self.history.push(target);
        Ok(self.remaining_pool)
    }

    pub fn can_decrease(&self, target: UpgradeTarget) -> bool {
        match target {
            UpgradeTarget::Attribute(attr) => self.attributes.get(attr) > ATTRIBUTE_BASE_VALUE,
            UpgradeTarget::Skill(skill) => self.skills.get(skill) > SKILL_BASE_VALUE,
        }
    }

    pub fn try_decrease(&mut self, target: UpgradeTarget) -> Result<u16, &'static str> {
        if !self.can_decrease(target) {
            return Err("Cannot decrease stat below starting baseline.");
        }
        let refund = self.refund_from_decrease(target);
        self.remaining_pool += refund;

        match target {
            UpgradeTarget::Attribute(attr) => {
                let current = self.attributes.get(attr);
                self.attributes.set(attr, current - 1);
            }
            UpgradeTarget::Skill(skill) => {
                let current = self.skills.get(skill);
                self.skills.set(skill, current - 1);
            }
        }

        // Remove the latest entry of this target from history if present
        if let Some(pos) = self.history.iter().rposition(|t| *t == target) {
            self.history.remove(pos);
        }

        Ok(self.remaining_pool)
    }

    pub fn reset_stats(&mut self) {
        self.attributes = Attributes::default();
        self.skills = Skills::default();
        self.remaining_pool = self.total_pool;
        self.history.clear();
    }

    pub fn is_ready_to_finalize(&self) -> bool {
        self.position.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_config::{AttributeType, SkillType};

    #[test]
    fn test_character_creation_diminishing_returns() {
        let mut draft = CharacterCreationDraft::new(12);
        let strength = UpgradeTarget::Attribute(AttributeType::Strength);

        assert_eq!(draft.attributes.strength, 1);
        assert_eq!(draft.cost_to_increase(strength), 1); // 1->2 costs 1

        // Upgrade 1 -> 2
        assert_eq!(draft.try_increase(strength), Ok(11));
        assert_eq!(draft.attributes.strength, 2);
        assert_eq!(draft.cost_to_increase(strength), 2); // 2->3 costs 2

        // Upgrade 2 -> 3
        assert_eq!(draft.try_increase(strength), Ok(9));
        assert_eq!(draft.attributes.strength, 3);
        assert_eq!(draft.cost_to_increase(strength), 3); // 3->4 costs 3

        // Upgrade 3 -> 4
        assert_eq!(draft.try_increase(strength), Ok(6));
        assert_eq!(draft.attributes.strength, 4);
        assert_eq!(draft.cost_to_increase(strength), 4); // 4->5 costs 4

        // Upgrade 4 -> 5
        assert_eq!(draft.try_increase(strength), Ok(2));
        assert_eq!(draft.attributes.strength, 5);

        // Try 5 -> 6 (Fails, capped)
        assert!(draft.try_increase(strength).is_err());

        // Refund 5 -> 4
        assert_eq!(draft.try_decrease(strength), Ok(6));
        assert_eq!(draft.attributes.strength, 4);

        // Refund 4 -> 3
        assert_eq!(draft.try_decrease(strength), Ok(9));
        assert_eq!(draft.attributes.strength, 3);
    }

    #[test]
    fn test_skill_diminishing_returns() {
        let mut draft = CharacterCreationDraft::new(10);
        let shooting = UpgradeTarget::Skill(SkillType::Shooting);

        assert_eq!(draft.skills.shooting, 0);
        assert_eq!(draft.cost_to_increase(shooting), 1); // 0->1 costs 1

        assert_eq!(draft.try_increase(shooting), Ok(9));
        assert_eq!(draft.skills.shooting, 1);
        assert_eq!(draft.cost_to_increase(shooting), 2); // 1->2 costs 2

        assert_eq!(draft.try_increase(shooting), Ok(7));
        assert_eq!(draft.skills.shooting, 2);
        assert_eq!(draft.cost_to_increase(shooting), 3); // 2->3 costs 3
    }
}
