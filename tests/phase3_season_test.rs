use bevy::prelude::*;

use football_roguelike::data_config::{
    AttributeType, Attributes, DataConfigPlugin, Experience, Player, SkillType,
    Skills,
};
use football_roguelike::progression::{
    ProgressionPlugin, StatUpgradeRequestEvent, StatUpgradedEvent, UpgradeTarget, XpAwardedEvent,
};
use football_roguelike::season::{
    MatchCompletedEvent, SeasonPlugin, SeasonProgressedEvent, SeasonState,
};

#[test]
fn test_season_points_and_record_tracking() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(DataConfigPlugin)
        .add_plugins(SeasonPlugin);

    // Match 1: Win 3-0, Rating 8.0 -> 3 pts
    app.world_mut().send_event(MatchCompletedEvent {
        player_team_score: 3,
        opponent_team_score: 0,
        final_rating: 8.0,
    });
    app.update();

    let s1 = app.world().resource::<SeasonState>();
    assert_eq!(s1.current_match_day, 1);
    assert_eq!(s1.team_points, 3);
    assert_eq!(s1.team_wins, 1);
    assert_eq!(s1.team_draws, 0);
    assert_eq!(s1.team_losses, 0);
    assert_eq!(s1.average_rating(), 8.0);

    // Match 2: Draw 1-1, Rating 6.0 -> +1 pt = 4 pts
    app.world_mut().send_event(MatchCompletedEvent {
        player_team_score: 1,
        opponent_team_score: 1,
        final_rating: 6.0,
    });
    app.update();

    let s2 = app.world().resource::<SeasonState>();
    assert_eq!(s2.current_match_day, 2);
    assert_eq!(s2.team_points, 4);
    assert_eq!(s2.team_wins, 1);
    assert_eq!(s2.team_draws, 1);
    assert_eq!(s2.team_losses, 0);
    assert_eq!(s2.average_rating(), 7.0);

    // Match 3: Loss 0-1, Rating 5.5 -> +0 pts = 4 pts
    app.world_mut().send_event(MatchCompletedEvent {
        player_team_score: 0,
        opponent_team_score: 1,
        final_rating: 5.5,
    });
    app.update();

    let s3 = app.world().resource::<SeasonState>();
    assert_eq!(s3.current_match_day, 3);
    assert_eq!(s3.team_points, 4);
    assert_eq!(s3.team_wins, 1);
    assert_eq!(s3.team_draws, 1);
    assert_eq!(s3.team_losses, 1);
    assert_eq!(s3.average_rating(), 6.5);
}

#[test]
fn test_xp_earning_formula() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(DataConfigPlugin)
        .add_plugins(SeasonPlugin)
        .add_plugins(ProgressionPlugin);

    let player_id = app.world_mut().spawn((
        Player,
        Attributes::default(),
        Skills::default(),
        Experience::default(),
    )).id();

    // Match with 9.5 rating -> 50 + (9.5 * 10) = 145 XP
    app.world_mut().send_event(MatchCompletedEvent {
        player_team_score: 2,
        opponent_team_score: 0,
        final_rating: 9.5,
    });
    app.update();

    let exp1 = app.world().get::<Experience>(player_id).unwrap();
    assert_eq!(exp1.current_xp, 145);
    assert_eq!(exp1.career_total_xp, 145);

    // Verify XpAwardedEvent
    let xp_events = app.world().resource::<Events<XpAwardedEvent>>();
    let mut cursor = xp_events.get_cursor();
    let events: Vec<_> = cursor.read(xp_events).cloned().collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].amount, 145);
    assert_eq!(events[0].new_total, 145);

    // Match with 7.0 rating -> 50 + 70 = 120 XP -> Total: 265 XP
    app.world_mut().send_event(MatchCompletedEvent {
        player_team_score: 1,
        opponent_team_score: 0,
        final_rating: 7.0,
    });
    app.update();

    let exp2 = app.world().get::<Experience>(player_id).unwrap();
    assert_eq!(exp2.current_xp, 265);
    assert_eq!(exp2.career_total_xp, 265);
}

#[test]
fn test_stat_upgrade_purchases_and_validation() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(DataConfigPlugin)
        .add_plugins(ProgressionPlugin);

    let player_id = app.world_mut().spawn((
        Player,
        Attributes {
            strength: 4,
            agility: 3,
            vision: 2,
            composure: 2,
        },
        Skills {
            shooting: 3,
            dribbling: 5, // Already capped at 5
            passing: 2,
            tackling: 1,
            positioning: 1,
        },
        Experience {
            current_xp: 1500,
            career_total_xp: 1500,
        },
    )).id();

    // 1. Upgrade skill Shooting from 3 to 4 (Cost: 100 * 4 = 400 XP -> remaining 1100 XP)
    app.world_mut().send_event(StatUpgradeRequestEvent {
        target: UpgradeTarget::Skill(SkillType::Shooting),
    });
    app.update();

    {
        let skills = app.world().get::<Skills>(player_id).unwrap();
        let exp = app.world().get::<Experience>(player_id).unwrap();
        assert_eq!(skills.shooting, 4);
        assert_eq!(exp.current_xp, 1100);
    }

    // 2. Try to upgrade Dribbling which is already at max cap (5) -> Fails, no XP lost
    app.world_mut().send_event(StatUpgradeRequestEvent {
        target: UpgradeTarget::Skill(SkillType::Dribbling),
    });
    app.update();

    {
        let skills = app.world().get::<Skills>(player_id).unwrap();
        let exp = app.world().get::<Experience>(player_id).unwrap();
        assert_eq!(skills.dribbling, 5);
        assert_eq!(exp.current_xp, 1100);
    }

    // 3. Upgrade attribute Strength from 4 to 5 (Cost: 200 * 5 = 1000 XP -> remaining 100 XP)
    app.world_mut().send_event(StatUpgradeRequestEvent {
        target: UpgradeTarget::Attribute(AttributeType::Strength),
    });
    app.update();

    {
        let attrs = app.world().get::<Attributes>(player_id).unwrap();
        let exp = app.world().get::<Experience>(player_id).unwrap();
        assert_eq!(attrs.strength, 5);
        assert_eq!(exp.current_xp, 100);
    }

    // 4. Try to upgrade skill Passing from 2 to 3 (Cost: 100 * 3 = 300 XP, but only 100 XP available) -> Fails
    app.world_mut().send_event(StatUpgradeRequestEvent {
        target: UpgradeTarget::Skill(SkillType::Passing),
    });
    app.update();

    {
        let skills = app.world().get::<Skills>(player_id).unwrap();
        let exp = app.world().get::<Experience>(player_id).unwrap();
        assert_eq!(skills.passing, 2);
        assert_eq!(exp.current_xp, 100);
    }

    // Verify upgrade events emitted
    let up_events = app.world().resource::<Events<StatUpgradedEvent>>();
    let mut cursor = up_events.get_cursor();
    let history: Vec<_> = cursor.read(up_events).cloned().collect();
    assert_eq!(history.len(), 4);
    assert!(history[0].success); // Shooting 3 -> 4
    assert!(!history[1].success); // Dribbling cap 5
    assert!(history[2].success); // Strength 4 -> 5
    assert!(!history[3].success); // Passing insufficient XP
}

#[test]
fn test_season_win_and_loss_evaluations() {
    // 1. Promotion Victory: 4 Wins + 1 Loss = 12 Points >= 10 Target
    {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(DataConfigPlugin)
            .add_plugins(SeasonPlugin);

        for match_num in 1..=5 {
            let (p_score, o_score) = if match_num <= 4 { (2, 1) } else { (0, 1) };
            app.world_mut().send_event(MatchCompletedEvent {
                player_team_score: p_score,
                opponent_team_score: o_score,
                final_rating: 8.0,
            });
            app.update();
        }

        let season = app.world().resource::<SeasonState>();
        assert_eq!(season.current_match_day, 5);
        assert_eq!(season.team_points, 12);
        assert_eq!(season.team_wins, 4);
        assert_eq!(season.team_losses, 1);

        let events = app.world().resource::<Events<SeasonProgressedEvent>>();
        let mut cursor = events.get_cursor();
        let list: Vec<_> = cursor.read(events).cloned().collect();
        let final_prog = list.last().unwrap();
        assert!(final_prog.is_season_finished);
        assert!(final_prog.is_promoted);
        assert!(!final_prog.is_fired);
    }

    // 2. Promotion Defeat: 2 Wins + 2 Draws + 1 Loss = 8 Points < 10 Target
    {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(DataConfigPlugin)
            .add_plugins(SeasonPlugin);

        let match_results = [(2, 1), (2, 0), (1, 1), (0, 0), (0, 2)];
        for (p, o) in match_results {
            app.world_mut().send_event(MatchCompletedEvent {
                player_team_score: p,
                opponent_team_score: o,
                final_rating: 7.0,
            });
            app.update();
        }

        let season = app.world().resource::<SeasonState>();
        assert_eq!(season.current_match_day, 5);
        assert_eq!(season.team_points, 8);

        let events = app.world().resource::<Events<SeasonProgressedEvent>>();
        let mut cursor = events.get_cursor();
        let list: Vec<_> = cursor.read(events).cloned().collect();
        let final_prog = list.last().unwrap();
        assert!(final_prog.is_season_finished);
        assert!(!final_prog.is_promoted);
        assert!(!final_prog.is_fired);
    }

    // 3. Fired / Game Over: Rating drops below 5.0
    {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(DataConfigPlugin)
            .add_plugins(SeasonPlugin);

        app.world_mut().send_event(MatchCompletedEvent {
            player_team_score: 0,
            opponent_team_score: 3,
            final_rating: 4.2,
        });
        app.update();

        let events = app.world().resource::<Events<SeasonProgressedEvent>>();
        let mut cursor = events.get_cursor();
        let list: Vec<_> = cursor.read(events).cloned().collect();
        let prog = list.last().unwrap();
        assert!(prog.is_fired);
        assert_eq!(prog.average_rating, 4.2);
    }
}

#[test]
fn test_end_to_end_season_campaign_flow() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(DataConfigPlugin)
        .add_plugins(SeasonPlugin)
        .add_plugins(ProgressionPlugin);

    let player_id = app.world_mut().spawn((
        Player,
        Attributes { strength: 3, agility: 3, vision: 2, composure: 2 },
        Skills { shooting: 0, dribbling: 0, passing: 0, tackling: 0, positioning: 0 },
        Experience::default(),
    )).id();

    // Complete Match 1: Rating 9.0 -> Earn 50 + 90 = 140 XP
    app.world_mut().send_event(MatchCompletedEvent {
        player_team_score: 2,
        opponent_team_score: 0,
        final_rating: 9.0,
    });
    app.update();

    let exp1 = app.world().get::<Experience>(player_id).unwrap();
    assert_eq!(exp1.current_xp, 140);

    // Spend 100 XP to upgrade Shooting from 0 to 1 (100 * 1 = 100 XP)
    app.world_mut().send_event(StatUpgradeRequestEvent {
        target: UpgradeTarget::Skill(SkillType::Shooting),
    });
    app.update();

    let skills1 = app.world().get::<Skills>(player_id).unwrap();
    let exp1_after = app.world().get::<Experience>(player_id).unwrap();
    assert_eq!(skills1.shooting, 1);
    assert_eq!(exp1_after.current_xp, 40);

    // Complete Match 2: Rating 8.0 -> Earn 50 + 80 = 130 XP -> Total XP = 170
    app.world_mut().send_event(MatchCompletedEvent {
        player_team_score: 1,
        opponent_team_score: 0,
        final_rating: 8.0,
    });
    app.update();

    let exp2 = app.world().get::<Experience>(player_id).unwrap();
    assert_eq!(exp2.current_xp, 170);

    // Spend 100 XP to upgrade Dribbling from 0 to 1 (100 * 1 = 100 XP)
    app.world_mut().send_event(StatUpgradeRequestEvent {
        target: UpgradeTarget::Skill(SkillType::Dribbling),
    });
    app.update();

    let skills2 = app.world().get::<Skills>(player_id).unwrap();
    let exp2_after = app.world().get::<Experience>(player_id).unwrap();
    assert_eq!(skills2.dribbling, 1);
    assert_eq!(exp2_after.current_xp, 70);

    // Complete Matches 3, 4, 5 with victories
    for _ in 3..=5 {
        app.world_mut().send_event(MatchCompletedEvent {
            player_team_score: 2,
            opponent_team_score: 1,
            final_rating: 8.5,
        });
        app.update();
    }

    let final_season = app.world().resource::<SeasonState>();
    assert_eq!(final_season.current_match_day, 5);
    assert_eq!(final_season.team_points, 15); // 5 wins = 15 points
    assert_eq!(final_season.team_wins, 5);

    let final_skills = app.world().get::<Skills>(player_id).unwrap();
    assert_eq!(final_skills.shooting, 1);
    assert_eq!(final_skills.dribbling, 1);
}
