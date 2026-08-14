use bevy::prelude::*;
use colored::Colorize;
use std::io::Write;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Mutex;
use std::thread;

use crate::achievements::{AchievementCatalog, AchievementUnlockedEvent, MetaProfile};
use crate::character_creation::CharacterCreationDraft;
use crate::data_config::{
    xp_cost_for_stat, AttributeType, Attributes, Experience, GameConfig, GameSpeed, OutcomeTier,
    Player, PlayerPosition, SkillType, Skills, MAX_STAT_CAP,
};
use crate::match_director::{
    MatchClockUpdateEvent, MatchDirectorState, MatchEndEvent, Opportunity, OpportunityAction,
    OpportunityEvent, StartMatchEvent,
};
use crate::match_state::MatchState;
use crate::outcome_translator::MatchStateUpdatedEvent;
use crate::persistence::{
    delete_run_save, has_run_save, load_or_create_meta_profile, load_run, save_meta_profile,
    save_run, SaveData, DEFAULT_META_SAVE_PATH, DEFAULT_RUN_SAVE_PATH,
};
use crate::progression::{StatUpgradeRequestEvent, StatUpgradedEvent, UpgradeTarget};
use crate::resolution::{ActionResolutionRequestEvent, ActionResolutionResultEvent};
use crate::season::SeasonState;

/// Resource holding the active scenario and chosen option state during an Opportunity.
#[derive(Resource, Debug, Clone)]
pub struct ActiveScenarioState {
    pub minute: u8,
    pub opportunity: Opportunity,
    pub available_action_indices: Vec<usize>,
    pub chosen_action_index: Option<usize>,
    pub chosen_action: Option<OpportunityAction>,
    pub chosen_attr_type: AttributeType,
    pub chosen_skill_type: SkillType,
    pub chosen_attr_val: u8,
    pub chosen_skill_val: u8,
}

/// Resource managing non-blocking terminal input via a dedicated background thread.
#[derive(Resource)]
pub struct TerminalInputReceiver {
    pub rx: Mutex<Receiver<String>>,
}

/// Tracks the previous menu state so sub-menus (Achievements, Settings) can return properly.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuNavigationSource {
    #[default]
    MainMenu,
    LeagueHub,
}

/// Campaign and Match flow states.
#[derive(States, Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
pub enum MatchFlowState {
    #[default]
    MainMenu,
    AchievementsMenu,
    SettingsMenu,
    CharacterCreationPosition,
    CharacterCreationStats,
    LeagueHub,
    TrainingGround,
    MatchKickoff,
    MatchSimulating,
    MatchPrompting,
    MatchAwaitingInput,
    MatchAwaitingResolution,
    MatchFullTime,
    SeasonConclusion,
}

/// Helper to render a stat bar like ●●●○○ (3/5)
fn render_stat_dots(val: u8, max: u8) -> String {
    let filled = "●".repeat(val as usize).bright_green();
    let empty = "○".repeat((max.saturating_sub(val)) as usize).dimmed();
    format!("{}{}", filled, empty)
}

/// Initial startup system loading metaprofile from disk.
pub fn startup_init_system(mut meta_profile: ResMut<MetaProfile>) {
    let loaded = load_or_create_meta_profile(DEFAULT_META_SAVE_PATH);
    *meta_profile = loaded;
}

/// Main Menu Display System.
pub fn main_menu_display_system(
    meta_profile: Res<MetaProfile>,
    catalog: Res<AchievementCatalog>,
    config: Res<GameConfig>,
) {
    println!("\x1B[2J\x1B[1;1H"); // Clear screen
    println!("{}", "============================================================".bright_green());
    println!("{}", "   FOOTBALL ROGUELIKE RPG: THE SEASON CAMPAIGN".bold().bright_yellow());
    println!("{}", "               DIVISION 4: ROAD TO PROMOTION                ".bold().bright_cyan());
    println!("{}", "============================================================".bright_green());

    let bonus_pts = meta_profile.total_bonus_creation_points(&catalog);
    let unlocked_count = meta_profile
        .unlocked_achievements
        .iter()
        .filter(|id| catalog.get(id).is_some())
        .count();

    if bonus_pts > 0 || meta_profile.career_runs_started > 0 || unlocked_count > 0 {
        println!(
            "Career Record: {} Runs | {} Seasons Won | {} Achievements | {} Bonus Pts",
            meta_profile.career_runs_started.to_string().bold().bright_white(),
            meta_profile.career_seasons_won.to_string().bold().bright_green(),
            format!("{}/{}", unlocked_count, catalog.achievements.len()).bold().bright_cyan(),
            format!("+{}", bonus_pts).bold().bright_yellow()
        );
        println!("{}", "------------------------------------------------------------".dimmed());
    }

    let save_exists = has_run_save(DEFAULT_RUN_SAVE_PATH);
    if save_exists {
        if let Ok(save) = load_run(DEFAULT_RUN_SAVE_PATH) {
            println!(
                "SAVED RUN FOUND: {} | Match {}/5 | Points: {}",
                save.position.display_name().bold().bright_cyan(),
                save.season_state.current_match_day,
                save.season_state.team_points
            );
            println!();
            println!("  [{}] Continue Campaign", "1".bold().bright_cyan());
            println!("  [{}] Start New Campaign", "2".bold().bright_yellow());
            println!("  [{}] Trophy Room & Achievements", "3".bold().bright_green());
            println!(
                "  [{}] Settings (Speed: {}, Modifiers: {})",
                "4".bold().bright_magenta(),
                config.game_speed.to_string().bright_yellow(),
                if config.show_dice_modifiers { "ON".bright_green() } else { "OFF".bright_red() }
            );
            println!("  [{}] Quit", "Q".bold().bright_red());
            println!();
            print!("Enter choice [1, 2, 3, 4, or Q]: ");
        } else {
            println!("  [{}] Start New Campaign", "1".bold().bright_cyan());
            println!("  [{}] Trophy Room & Achievements", "2".bold().bright_green());
            println!(
                "  [{}] Settings (Speed: {}, Modifiers: {})",
                "3".bold().bright_magenta(),
                config.game_speed.to_string().bright_yellow(),
                if config.show_dice_modifiers { "ON".bright_green() } else { "OFF".bright_red() }
            );
            println!("  [{}] Quit", "Q".bold().bright_red());
            println!();
            print!("Enter choice [1, 2, 3, or Q]: ");
        }
    } else {
        println!("No saved campaign found.");
        println!();
        println!("  [{}] Start New Campaign", "1".bold().bright_cyan());
        println!("  [{}] Trophy Room & Achievements", "2".bold().bright_green());
        println!(
            "  [{}] Settings (Speed: {}, Modifiers: {})",
            "3".bold().bright_magenta(),
            config.game_speed.to_string().bright_yellow(),
            if config.show_dice_modifiers { "ON".bright_green() } else { "OFF".bright_red() }
        );
        println!("  [{}] Quit", "Q".bold().bright_red());
        println!();
        print!("Enter choice [1, 2, 3, or Q]: ");
    }
    let _ = std::io::stdout().flush();
}

/// Main Menu Input System.
#[allow(clippy::too_many_arguments)]
pub fn main_menu_input_system(
    input_receiver: Res<TerminalInputReceiver>,
    mut commands: Commands,
    config: Res<GameConfig>,
    meta_profile: Res<MetaProfile>,
    catalog: Res<AchievementCatalog>,
    mut season_state: ResMut<SeasonState>,
    mut nav_source: ResMut<MenuNavigationSource>,
    player_query: Query<Entity, With<Player>>,
    mut next_state: ResMut<NextState<MatchFlowState>>,
    mut app_exit_events: EventWriter<AppExit>,
) {
    if let Ok(rx) = input_receiver.rx.lock() {
        match rx.try_recv() {
            Ok(line) => {
                let trimmed = line.trim();
                let save_exists = has_run_save(DEFAULT_RUN_SAVE_PATH);

                if save_exists && trimmed == "1" {
                    // Continue saved run
                    match load_run(DEFAULT_RUN_SAVE_PATH) {
                        Ok(save) => {
                            for entity in player_query.iter() {
                                commands.entity(entity).despawn();
                            }
                            commands.spawn((
                                Player,
                                save.position,
                                save.attributes,
                                save.skills,
                                save.experience,
                            ));
                            *season_state = save.season_state;

                            println!("\nLoaded saved campaign: {}!", save.position.display_name().bold().bright_green());
                            next_state.set(MatchFlowState::LeagueHub);
                        }
                        Err(e) => {
                            println!("\nError loading save file: {}", e);
                        }
                    }
                } else if (!save_exists && trimmed == "1") || (save_exists && trimmed == "2") {
                    // Start new run -> Character Creation
                    let bonus_points = meta_profile.total_bonus_creation_points(&catalog);
                    let total_pool = config.creation_point_pool + bonus_points;

                    commands.insert_resource(CharacterCreationDraft::new(total_pool));
                    next_state.set(MatchFlowState::CharacterCreationPosition);
                } else if (!save_exists && trimmed == "2") || (save_exists && trimmed == "3") || trimmed.eq_ignore_ascii_case("a") {
                    // Achievements
                    *nav_source = MenuNavigationSource::MainMenu;
                    next_state.set(MatchFlowState::AchievementsMenu);
                } else if (!save_exists && trimmed == "3") || (save_exists && trimmed == "4") || trimmed.eq_ignore_ascii_case("s") {
                    // Settings
                    *nav_source = MenuNavigationSource::MainMenu;
                    next_state.set(MatchFlowState::SettingsMenu);
                } else if trimmed.eq_ignore_ascii_case("q") {
                    println!("\nGoodbye!");
                    app_exit_events.send(AppExit::Success);
                } else if !trimmed.is_empty() {
                    println!("\nInvalid input. Please choose an option from the menu.");
                    if save_exists {
                        print!("Enter choice [1, 2, 3, 4, or Q]: ");
                    } else {
                        print!("Enter choice [1, 2, 3, or Q]: ");
                    }
                    let _ = std::io::stdout().flush();
                }
            }
            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => {}
        }
    }
}

/// Achievements & Trophy Room Display System.
pub fn achievements_display_system(
    meta_profile: Res<MetaProfile>,
    catalog: Res<AchievementCatalog>,
) {
    println!("\x1B[2J\x1B[1;1H");
    println!("{}", "============================================================".bright_yellow());
    println!("{}", "           🏆 TROPHY ROOM & CAREER ACHIEVEMENTS 🏆          ".bold().bright_yellow());
    println!("{}", "============================================================".bright_yellow());

    let total_achievements = catalog.achievements.len();
    let unlocked_count = meta_profile
        .unlocked_achievements
        .iter()
        .filter(|id| catalog.get(id).is_some())
        .count();
    let total_bonus = meta_profile.total_bonus_creation_points(&catalog);

    println!(
        "Total Unlocked: {} / {} | Active Bonus Creation Points: {}",
        format!("{}/{}", unlocked_count, total_achievements).bold().bright_green(),
        total_achievements,
        format!("+{}", total_bonus).bold().bright_yellow()
    );
    println!(
        "Career Statistics: {} Runs Started | {} Promotions | {} Matches Played",
        meta_profile.career_runs_started.to_string().bold().bright_white(),
        meta_profile.career_seasons_won.to_string().bold().bright_green(),
        meta_profile.career_matches_played.to_string().bold().bright_cyan()
    );
    println!("{}", "------------------------------------------------------------".dimmed());
    println!();

    for (idx, ach) in catalog.achievements.iter().enumerate() {
        let is_unlocked = meta_profile.is_unlocked(&ach.id);
        if is_unlocked {
            println!(
                "  [{}] {} {} (+{} Bonus Points)",
                (idx + 1).to_string().bold().bright_cyan(),
                "✅ [UNLOCKED]".bold().bright_green(),
                ach.name.bold().bright_white(),
                ach.bonus_creation_points.to_string().bold().bright_yellow()
            );
            println!("      {}", ach.description.bright_white());
        } else if ach.is_secret {
            println!(
                "  [{}] {} {}",
                (idx + 1).to_string().bold().dimmed(),
                "🔒 [SECRET ACHIEVEMENT]".bold().bright_magenta(),
                "???".bold().dimmed()
            );
            println!("      {}", "Conditions for this achievement remain shrouded in mystery...".dimmed());
        } else {
            println!(
                "  [{}] {} {} (+{} Bonus Points)",
                (idx + 1).to_string().bold().dimmed(),
                "🔒 [LOCKED]".bold().bright_red(),
                ach.name.bold().dimmed(),
                ach.bonus_creation_points.to_string().dimmed()
            );
            println!("      {}", ach.description.dimmed());
        }
        println!();
    }

    println!("OPTIONS:");
    println!("  [0] Return to Previous Menu");
    println!();
    print!("Press [0] or Enter to return: ");
    let _ = std::io::stdout().flush();
}

/// Achievements Input System.
pub fn achievements_input_system(
    input_receiver: Res<TerminalInputReceiver>,
    nav_source: Res<MenuNavigationSource>,
    mut next_state: ResMut<NextState<MatchFlowState>>,
) {
    if let Ok(rx) = input_receiver.rx.lock() {
        match rx.try_recv() {
            Ok(line) => {
                let trimmed = line.trim();
                if trimmed == "0" || trimmed.is_empty() || trimmed.eq_ignore_ascii_case("r") || trimmed.eq_ignore_ascii_case("b") {
                    match *nav_source {
                        MenuNavigationSource::MainMenu => next_state.set(MatchFlowState::MainMenu),
                        MenuNavigationSource::LeagueHub => next_state.set(MatchFlowState::LeagueHub),
                    }
                }
            }
            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => {}
        }
    }
}

/// Helper to render settings menu
fn render_settings_display(config: &GameConfig) {
    println!("\x1B[2J\x1B[1;1H");
    println!("{}", "============================================================".bright_magenta());
    println!("{}", "           ⚙️  GAMEPLAY & DISPLAY CONFIGURATION ⚙️          ".bold().bright_magenta());
    println!("{}", "============================================================".bright_magenta());
    println!("Customize game pacing, text output, and dice mechanics:\n");

    let modifier_status = if config.show_dice_modifiers {
        "ENABLED (Detailed pools, modifiers & target numbers shown)".bold().bright_green()
    } else {
        "DISABLED (Clean narrative choices & outcomes only)".bold().bright_yellow()
    };

    println!("  [{}] Dice Rolls & Modifiers Breakdown: {}", "1".bold().bright_cyan(), modifier_status);
    println!("      Toggle visibility of '(X dice vs Y dice)', modifiers, and resolution debug.");
    println!();

    println!("  [{}] Match Simulation Speed: {}", "2".bold().bright_cyan(), config.game_speed.to_string().bold().bright_green());
    println!("      Controls how quickly the match clock commentary ticks (Slow / Normal / Fast / Instant).");
    println!();

    println!("  [0] Return to Previous Menu");
    println!();
    print!("Select setting to modify [1, 2] or [0] to return: ");
    let _ = std::io::stdout().flush();
}

/// Settings Menu Display System.
pub fn settings_display_system(config: Res<GameConfig>) {
    render_settings_display(&config);
}

/// Settings Menu Input System.
pub fn settings_input_system(
    input_receiver: Res<TerminalInputReceiver>,
    mut config: ResMut<GameConfig>,
    mut director: ResMut<MatchDirectorState>,
    nav_source: Res<MenuNavigationSource>,
    mut next_state: ResMut<NextState<MatchFlowState>>,
) {
    if let Ok(rx) = input_receiver.rx.lock() {
        match rx.try_recv() {
            Ok(line) => {
                let trimmed = line.trim();
                match trimmed {
                    "1" => {
                        config.show_dice_modifiers = !config.show_dice_modifiers;
                        render_settings_display(&config);
                    }
                    "2" => {
                        // Cycle game speed: Slow -> Normal -> Fast -> Instant -> Slow
                        config.game_speed = match config.game_speed {
                            GameSpeed::Slow => GameSpeed::Normal,
                            GameSpeed::Normal => GameSpeed::Fast,
                            GameSpeed::Fast => GameSpeed::Instant,
                            GameSpeed::Instant => GameSpeed::Slow,
                        };
                        director.tick_timer.set_duration(config.game_speed.tick_duration());
                        render_settings_display(&config);
                    }
                    "0" | "r" | "R" | "b" | "B" => {
                        match *nav_source {
                            MenuNavigationSource::MainMenu => next_state.set(MatchFlowState::MainMenu),
                            MenuNavigationSource::LeagueHub => next_state.set(MatchFlowState::LeagueHub),
                        }
                    }
                    _ => {
                        if !trimmed.is_empty() {
                            println!("\nInvalid choice '{}'. Enter 1, 2, or 0 to return.", trimmed);
                            print!("Select setting to modify [1, 2] or [0] to return: ");
                            let _ = std::io::stdout().flush();
                        }
                    }
                }
            }
            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => {}
        }
    }
}

/// Character Creation - Position Selection Display.
pub fn char_creation_pos_display_system() {
    println!("\x1B[2J\x1B[1;1H");
    println!("{}", "============================================================".bright_cyan());
    println!("{}", "           CHARACTER CREATION: CHOOSE POSITION              ".bold().bright_yellow());
    println!("{}", "============================================================".bright_cyan());
    println!("Select your player archetype and tactical role on the pitch:\n");

    let positions = PlayerPosition::all();
    for (idx, pos) in positions.iter().enumerate() {
        println!("  [{}] {}", (idx + 1).to_string().bold().bright_cyan(), pos.display_name().bold().bright_white());
        println!("      {}", pos.description().dimmed());
        println!();
    }
    print!("Choose position [1-{}]: ", positions.len());
    let _ = std::io::stdout().flush();
}

/// Character Creation - Position Selection Input.
pub fn char_creation_pos_input_system(
    input_receiver: Res<TerminalInputReceiver>,
    mut draft: ResMut<CharacterCreationDraft>,
    mut next_state: ResMut<NextState<MatchFlowState>>,
) {
    if let Ok(rx) = input_receiver.rx.lock() {
        match rx.try_recv() {
            Ok(line) => {
                let trimmed = line.trim();
                let pos = match trimmed {
                    "1" => Some(PlayerPosition::Striker),
                    "2" => Some(PlayerPosition::Winger),
                    "3" => Some(PlayerPosition::Midfielder),
                    "4" => Some(PlayerPosition::Defender),
                    "5" => Some(PlayerPosition::Goalkeeper),
                    _ => None,
                };

                if let Some(position) = pos {
                    draft.set_position(position);
                    next_state.set(MatchFlowState::CharacterCreationStats);
                } else if !trimmed.is_empty() {
                    println!("\nInvalid choice '{}'. Please enter 1-5.", trimmed);
                    print!("Choose position [1-5]: ");
                    let _ = std::io::stdout().flush();
                }
            }
            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => {}
        }
    }
}

/// Character Creation - Stat Point Distribution Display helper.
fn render_char_creation_stats(draft: &CharacterCreationDraft) {
    let pos_name = draft.position.map(|p| p.display_name()).unwrap_or("Unknown");

    println!("\x1B[2J\x1B[1;1H");
    println!("{}", "============================================================".bright_magenta());
    println!(
        "{} Position: {}",
        "--- CHARACTER CREATION: ATTRIBUTES & SKILLS ---".bold().bright_yellow(),
        pos_name.bold().bright_white()
    );
    println!(
        "Points Remaining: {} / {} (Diminishing Returns: Each +1 in a stat costs more)",
        draft.remaining_pool.to_string().bold().bright_green(),
        draft.total_pool
    );
    println!("{}", "============================================================".bright_magenta());

    println!("{}", "ATTRIBUTES (Base: 1, Max: 5):".bold().bright_white());
    for (idx, attr) in AttributeType::all().iter().enumerate() {
        let target = UpgradeTarget::Attribute(*attr);
        let val = draft.get_stat_value(target);
        let cost_str = if val >= MAX_STAT_CAP {
            "MAX".bright_red().to_string()
        } else {
            format!("+1 cost: {} pts", draft.cost_to_increase(target)).bright_yellow().to_string()
        };
        println!(
            "  [{}] {:<10} {} [{}/5]  ({})",
            (idx + 1).to_string().bold().bright_cyan(),
            attr.to_string().bold(),
            render_stat_dots(val, MAX_STAT_CAP),
            val,
            cost_str
        );
    }

    println!();
    println!("{}", "SKILLS (Base: 0, Max: 5):".bold().bright_white());
    for (idx, skill) in SkillType::all().iter().enumerate() {
        let target = UpgradeTarget::Skill(*skill);
        let val = draft.get_stat_value(target);
        let cost_str = if val >= MAX_STAT_CAP {
            "MAX".bright_red().to_string()
        } else {
            format!("+1 cost: {} pts", draft.cost_to_increase(target)).bright_yellow().to_string()
        };
        println!(
            "  [{}] {:<12} {} [{}/5]  ({})",
            (idx + 5).to_string().bold().bright_cyan(),
            skill.to_string().bold(),
            render_stat_dots(val, MAX_STAT_CAP),
            val,
            cost_str
        );
    }

    println!();
    println!("COMMANDS:");
    println!("  [1-9] Increase stat | [-1 to -9] Refund stat | [R] Reset points | [D] Done / Start Campaign");
    println!();
    print!("Enter choice: ");
    let _ = std::io::stdout().flush();
}

/// Character Creation - Stat Point Distribution Display System.
pub fn char_creation_stats_display_system(draft: Res<CharacterCreationDraft>) {
    render_char_creation_stats(&draft);
}

/// Character Creation - Stat Point Distribution Input.
pub fn char_creation_stats_input_system(
    input_receiver: Res<TerminalInputReceiver>,
    mut draft: ResMut<CharacterCreationDraft>,
    mut commands: Commands,
    mut meta_profile: ResMut<MetaProfile>,
    mut season_state: ResMut<SeasonState>,
    player_query: Query<Entity, With<Player>>,
    mut next_state: ResMut<NextState<MatchFlowState>>,
) {
    if let Ok(rx) = input_receiver.rx.lock() {
        match rx.try_recv() {
            Ok(line) => {
                let trimmed = line.trim();
                let target_map = |num: i32| -> Option<UpgradeTarget> {
                    match num.abs() {
                        1 => Some(UpgradeTarget::Attribute(AttributeType::Strength)),
                        2 => Some(UpgradeTarget::Attribute(AttributeType::Agility)),
                        3 => Some(UpgradeTarget::Attribute(AttributeType::Vision)),
                        4 => Some(UpgradeTarget::Attribute(AttributeType::Composure)),
                        5 => Some(UpgradeTarget::Skill(SkillType::Shooting)),
                        6 => Some(UpgradeTarget::Skill(SkillType::Dribbling)),
                        7 => Some(UpgradeTarget::Skill(SkillType::Passing)),
                        8 => Some(UpgradeTarget::Skill(SkillType::Tackling)),
                        9 => Some(UpgradeTarget::Skill(SkillType::Positioning)),
                        _ => None,
                    }
                };

                if trimmed.eq_ignore_ascii_case("r") {
                    draft.reset_stats();
                    render_char_creation_stats(&draft);
                } else if trimmed.eq_ignore_ascii_case("d") || trimmed.eq_ignore_ascii_case("f") {
                    if draft.is_ready_to_finalize() {
                        let position = draft.position.unwrap();
                        let attributes = draft.attributes;
                        let skills = draft.skills;
                        let experience = Experience::default();

                        // Despawn old player if exists
                        for entity in player_query.iter() {
                            commands.entity(entity).despawn();
                        }

                        // Spawn player entity
                        commands.spawn((
                            Player,
                            position,
                            attributes,
                            skills,
                            experience,
                        ));

                        // Reset season
                        season_state.reset();

                        // Update metaprofile career stats
                        meta_profile.career_runs_started = meta_profile.career_runs_started.saturating_add(1);
                        let _ = save_meta_profile(&meta_profile, DEFAULT_META_SAVE_PATH);

                        // Save run
                        let save = SaveData::new(position, attributes, skills, experience, season_state.clone());
                        let _ = save_run(&save, DEFAULT_RUN_SAVE_PATH);

                        println!("\nPlayer character created successfully as {}!\n", position.display_name().bold().bright_green());
                        next_state.set(MatchFlowState::LeagueHub);
                    }
                } else if let Ok(num) = trimmed.parse::<i32>() {
                    if num > 0 && num <= 9 {
                        if let Some(target) = target_map(num) {
                            if let Err(msg) = draft.try_increase(target) {
                                println!("\n{}", msg.bright_red());
                            }
                            render_char_creation_stats(&draft);
                        }
                    } else if (-9..= -1).contains(&num) {
                        if let Some(target) = target_map(num) {
                            if let Err(msg) = draft.try_decrease(target) {
                                println!("\n{}", msg.bright_red());
                            }
                            render_char_creation_stats(&draft);
                        }
                    } else {
                        println!("\nInvalid option '{}'. Enter 1-9, -1..-9, R or D.", trimmed);
                        print!("Enter choice: ");
                        let _ = std::io::stdout().flush();
                    }
                } else if !trimmed.is_empty() {
                    println!("\nInvalid option '{}'. Enter 1-9, -1..-9, R or D.", trimmed);
                    print!("Enter choice: ");
                    let _ = std::io::stdout().flush();
                }
            }
            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => {}
        }
    }
}

/// League Hub display and condition evaluation system.
pub fn league_hub_display_system(
    season_state: Res<SeasonState>,
    config: Res<GameConfig>,
    player_query: Query<(&PlayerPosition, &Experience), With<Player>>,
    meta_profile: Res<MetaProfile>,
    mut next_state: ResMut<NextState<MatchFlowState>>,
) {
    let avg_rating = season_state.average_rating();
    let matches_played = season_state.current_match_day;

    // Check game over / victory conditions first if any matches played
    if matches_played > 0 && avg_rating < config.minimum_rating_threshold {
        println!("\n{}", "============================================================".bright_red());
        println!("{}", "            💀 GAME OVER - CONTRACT TERMINATED 💀           ".bold().on_red().white());
        println!("{}", "============================================================".bright_red());
        println!(
            "Your average match rating ({:.1}) fell below the board's minimum threshold ({:.1}).",
            avg_rating, config.minimum_rating_threshold
        );
        println!("You have been fired for poor performances.\n");
        let _ = delete_run_save(DEFAULT_RUN_SAVE_PATH);
        let _ = save_meta_profile(&meta_profile, DEFAULT_META_SAVE_PATH);
        next_state.set(MatchFlowState::SeasonConclusion);
        return;
    }

    if matches_played >= config.matches_per_season {
        println!("\n{}", "============================================================".bright_green());
        if season_state.team_points >= config.promotion_point_target {
            println!("{}", "       🏆 VICTORY! YOU HAVE GAINED PROMOTION! 🏆          ".bold().on_green().black());
            println!("{}", "============================================================".bright_green());
            println!(
                "You finished the season with {} Points (Target: {}).",
                season_state.team_points.to_string().bold().bright_green(),
                config.promotion_point_target
            );
            println!("Average Rating: {:.1} / 10.0 | Wins: {} | Draws: {} | Losses: {}",
                avg_rating, season_state.team_wins, season_state.team_draws, season_state.team_losses);
            println!("Your exceptional performances have led the squad to Division 3!\n");
        } else {
            println!("{}", "          ❌ DEFEAT! PROMOTION TARGET MISSED ❌            ".bold().on_red().white());
            println!("{}", "============================================================".bright_green());
            println!(
                "You finished the season with {} Points (Target: {}).",
                season_state.team_points.to_string().bold().bright_red(),
                config.promotion_point_target
            );
            println!("Average Rating: {:.1} / 10.0 | Wins: {} | Draws: {} | Losses: {}",
                avg_rating, season_state.team_wins, season_state.team_draws, season_state.team_losses);
            println!("The club fell short of the promotion spots this campaign.\n");
        }
        let _ = delete_run_save(DEFAULT_RUN_SAVE_PATH);
        let _ = save_meta_profile(&meta_profile, DEFAULT_META_SAVE_PATH);
        next_state.set(MatchFlowState::SeasonConclusion);
        return;
    }

    let (pos, exp) = player_query.single();
    let next_match = matches_played + 1;

    println!("{}", "============================================================".bright_cyan());
    println!(
        "{} {}",
        format!("--- LEAGUE HUB (Match {}/{}) ---", matches_played, config.matches_per_season).bold().bright_yellow(),
        format!("[Role: {}]", pos.display_name()).bright_white()
    );
    println!("{}", "============================================================".bright_cyan());
    println!(
        "Team Points: {} | Target: {} (Record: {}W - {}D - {}L)",
        season_state.team_points.to_string().bold().bright_green(),
        config.promotion_point_target.to_string().bold().bright_white(),
        season_state.team_wins,
        season_state.team_draws,
        season_state.team_losses
    );
    if matches_played > 0 {
        println!("Average Rating: {:.1} (Min Threshold: {:.1})", avg_rating, config.minimum_rating_threshold);
    } else {
        println!("Average Rating: N/A (No matches played yet)");
    }
    println!("Available XP:   {}", exp.current_xp.to_string().bold().bright_yellow());
    println!();
    println!("OPTIONS:");
    println!("  [{}] Play Match {}", "1".bold().bright_cyan(), next_match);
    println!("  [{}] Training Ground (Spend XP)", "2".bold().bright_cyan());
    println!("  [{}] Trophy Room & Achievements", "3".bold().bright_green());
    println!(
        "  [{}] Settings (Speed: {}, Modifiers: {})",
        "4".bold().bright_magenta(),
        config.game_speed.to_string().bright_yellow(),
        if config.show_dice_modifiers { "ON".bright_green() } else { "OFF".bright_red() }
    );
    println!("  [{}] Save & Return to Main Menu", "M".bold().bright_yellow());
    println!("  [{}] Save & Quit", "Q".bold().bright_red());
    println!();
    print!("Enter choice [1, 2, 3, 4, M, or Q]: ");
    let _ = std::io::stdout().flush();
}

/// Listener for input in the League Hub.
pub fn league_hub_input_system(
    input_receiver: Res<TerminalInputReceiver>,
    player_query: Query<(&PlayerPosition, &Attributes, &Skills, &Experience), With<Player>>,
    season_state: Res<SeasonState>,
    meta_profile: Res<MetaProfile>,
    mut nav_source: ResMut<MenuNavigationSource>,
    mut next_state: ResMut<NextState<MatchFlowState>>,
    mut app_exit_events: EventWriter<AppExit>,
) {
    if let Ok(rx) = input_receiver.rx.lock() {
        match rx.try_recv() {
            Ok(line) => {
                let trimmed = line.trim();
                if trimmed == "1" {
                    println!();
                    next_state.set(MatchFlowState::MatchKickoff);
                } else if trimmed == "2" {
                    println!();
                    next_state.set(MatchFlowState::TrainingGround);
                } else if trimmed == "3" || trimmed.eq_ignore_ascii_case("a") {
                    println!();
                    *nav_source = MenuNavigationSource::LeagueHub;
                    next_state.set(MatchFlowState::AchievementsMenu);
                } else if trimmed == "4" || trimmed.eq_ignore_ascii_case("s") {
                    println!();
                    *nav_source = MenuNavigationSource::LeagueHub;
                    next_state.set(MatchFlowState::SettingsMenu);
                } else if trimmed.eq_ignore_ascii_case("m") {
                    if let Ok((pos, attrs, skills, exp)) = player_query.get_single() {
                        let save = SaveData::new(*pos, *attrs, *skills, *exp, season_state.clone());
                        let _ = save_run(&save, DEFAULT_RUN_SAVE_PATH);
                    }
                    let _ = save_meta_profile(&meta_profile, DEFAULT_META_SAVE_PATH);
                    println!("\nCampaign progress saved. Returning to Main Menu...\n");
                    next_state.set(MatchFlowState::MainMenu);
                } else if trimmed.eq_ignore_ascii_case("q") {
                    if let Ok((pos, attrs, skills, exp)) = player_query.get_single() {
                        let save = SaveData::new(*pos, *attrs, *skills, *exp, season_state.clone());
                        let _ = save_run(&save, DEFAULT_RUN_SAVE_PATH);
                    }
                    let _ = save_meta_profile(&meta_profile, DEFAULT_META_SAVE_PATH);
                    println!("\nCampaign saved. Exiting game. Goodbye!");
                    app_exit_events.send(AppExit::Success);
                } else if !trimmed.is_empty() {
                    println!("\nInvalid input '{}'. Please type 1, 2, 3, 4, M, or Q and press Enter.", trimmed);
                    print!("Enter choice [1, 2, 3, 4, M, or Q]: ");
                    let _ = std::io::stdout().flush();
                }
            }
            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => {}
        }
    }
}

/// Displays the Training Ground menu with attributes, skills, dynamic diminishing XP costs, and current XP.
pub fn training_ground_display_system(
    player_query: Query<(&Attributes, &Skills, &Experience), With<Player>>,
    config: Res<GameConfig>,
) {
    let (attrs, skills, exp) = player_query.single();

    println!("{}", "============================================================".bright_magenta());
    println!(
        "{} Available XP: {}",
        "--- 🏋️  TRAINING GROUND ---".bold().bright_yellow(),
        exp.current_xp.to_string().bold().bright_green()
    );
    println!("{}", "============================================================".bright_magenta());

    println!("{}", "ATTRIBUTES (XP cost scales per rank):".bold().bright_white());
    for (idx, attr) in AttributeType::all().iter().enumerate() {
        let val = attrs.get(*attr);
        let cost_str = if val >= MAX_STAT_CAP {
            "MAX".bright_red().to_string()
        } else {
            let cost = xp_cost_for_stat(val + 1, config.cost_attribute_upgrade);
            format!("+1: {} XP", cost).bright_yellow().to_string()
        };
        println!(
            "  [{}] {:<10} {} [{}/5]  ({})",
            (idx + 1).to_string().bold().bright_cyan(),
            attr.to_string().bold(),
            render_stat_dots(val, MAX_STAT_CAP),
            val,
            cost_str
        );
    }

    println!();
    println!("{}", "SKILLS (XP cost scales per rank):".bold().bright_white());
    for (idx, skill) in SkillType::all().iter().enumerate() {
        let val = skills.get(*skill);
        let cost_str = if val >= MAX_STAT_CAP {
            "MAX".bright_red().to_string()
        } else {
            let cost = xp_cost_for_stat(val + 1, config.cost_skill_upgrade);
            format!("+1: {} XP", cost).bright_yellow().to_string()
        };
        println!(
            "  [{}] {:<12} {} [{}/5]  ({})",
            (idx + 5).to_string().bold().bright_cyan(),
            skill.to_string().bold(),
            render_stat_dots(val, MAX_STAT_CAP),
            val,
            cost_str
        );
    }

    println!();
    println!("  [0] Return to League Hub");
    println!();
    print!("Select stat to upgrade [1-9] or [0] to return: ");
    let _ = std::io::stdout().flush();
}

/// Listener for input in the Training Ground.
pub fn training_ground_input_system(
    input_receiver: Res<TerminalInputReceiver>,
    mut upgrade_requests: EventWriter<StatUpgradeRequestEvent>,
    mut next_state: ResMut<NextState<MatchFlowState>>,
) {
    if let Ok(rx) = input_receiver.rx.lock() {
        match rx.try_recv() {
            Ok(line) => {
                let trimmed = line.trim();
                match trimmed {
                    "0" => {
                        println!();
                        next_state.set(MatchFlowState::LeagueHub);
                    }
                    "1" => {
                        upgrade_requests.send(StatUpgradeRequestEvent {
                            target: UpgradeTarget::Attribute(AttributeType::Strength),
                        });
                    }
                    "2" => {
                        upgrade_requests.send(StatUpgradeRequestEvent {
                            target: UpgradeTarget::Attribute(AttributeType::Agility),
                        });
                    }
                    "3" => {
                        upgrade_requests.send(StatUpgradeRequestEvent {
                            target: UpgradeTarget::Attribute(AttributeType::Vision),
                        });
                    }
                    "4" => {
                        upgrade_requests.send(StatUpgradeRequestEvent {
                            target: UpgradeTarget::Attribute(AttributeType::Composure),
                        });
                    }
                    "5" => {
                        upgrade_requests.send(StatUpgradeRequestEvent {
                            target: UpgradeTarget::Skill(SkillType::Shooting),
                        });
                    }
                    "6" => {
                        upgrade_requests.send(StatUpgradeRequestEvent {
                            target: UpgradeTarget::Skill(SkillType::Dribbling),
                        });
                    }
                    "7" => {
                        upgrade_requests.send(StatUpgradeRequestEvent {
                            target: UpgradeTarget::Skill(SkillType::Passing),
                        });
                    }
                    "8" => {
                        upgrade_requests.send(StatUpgradeRequestEvent {
                            target: UpgradeTarget::Skill(SkillType::Tackling),
                        });
                    }
                    "9" => {
                        upgrade_requests.send(StatUpgradeRequestEvent {
                            target: UpgradeTarget::Skill(SkillType::Positioning),
                        });
                    }
                    _ => {
                        if !trimmed.is_empty() {
                            println!("\nInvalid choice '{}'. Enter 1-9 to upgrade a stat or 0 to return.", trimmed);
                            print!("Select stat to upgrade [1-9] or [0] to return: ");
                            let _ = std::io::stdout().flush();
                        }
                    }
                }
            }
            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => {}
        }
    }
}

/// Feedback listener for stat upgrade results while in the Training Ground (and autosaves on success).
pub fn training_upgrade_feedback_system(
    mut upgrade_events: EventReader<StatUpgradedEvent>,
    player_query: Query<(&PlayerPosition, &Attributes, &Skills, &Experience), With<Player>>,
    season_state: Res<SeasonState>,
    config: Res<GameConfig>,
) {
    if let Some(res) = upgrade_events.read().next() {
        println!();
        if res.success {
            println!("{} {}", "✅ UPGRADE SUCCESS:".bold().bright_green(), res.message.bright_white());
            // Autosave run on successful upgrade
            if let Ok((pos, attrs, skills, exp)) = player_query.get_single() {
                let save = SaveData::new(*pos, *attrs, *skills, *exp, season_state.clone());
                let _ = save_run(&save, DEFAULT_RUN_SAVE_PATH);
            }
        } else {
            println!("{} {}", "⚠️  UPGRADE FAILED:".bold().bright_red(), res.message.bright_yellow());
        }
        println!();
        // Redisplay training ground menu
        let (_pos, attrs, skills, exp) = player_query.single();
        println!("{}", "============================================================".bright_magenta());
        println!(
            "{} Available XP: {}",
            "--- 🏋️  TRAINING GROUND ---".bold().bright_yellow(),
            exp.current_xp.to_string().bold().bright_green()
        );
        println!("{}", "============================================================".bright_magenta());

        println!("{}", "ATTRIBUTES (XP cost scales per rank):".bold().bright_white());
        for (idx, attr) in AttributeType::all().iter().enumerate() {
            let val = attrs.get(*attr);
            let cost_str = if val >= MAX_STAT_CAP {
                "MAX".bright_red().to_string()
            } else {
                let cost = xp_cost_for_stat(val + 1, config.cost_attribute_upgrade);
                format!("+1: {} XP", cost).bright_yellow().to_string()
            };
            println!(
                "  [{}] {:<10} {} [{}/5]  ({})",
                (idx + 1).to_string().bold().bright_cyan(),
                attr.to_string().bold(),
                render_stat_dots(val, MAX_STAT_CAP),
                val,
                cost_str
            );
        }

        println!();
        println!("{}", "SKILLS (XP cost scales per rank):".bold().bright_white());
        for (idx, skill) in SkillType::all().iter().enumerate() {
            let val = skills.get(*skill);
            let cost_str = if val >= MAX_STAT_CAP {
                "MAX".bright_red().to_string()
            } else {
                let cost = xp_cost_for_stat(val + 1, config.cost_skill_upgrade);
                format!("+1: {} XP", cost).bright_yellow().to_string()
            };
            println!(
                "  [{}] {:<12} {} [{}/5]  ({})",
                (idx + 5).to_string().bold().bright_cyan(),
                skill.to_string().bold(),
                render_stat_dots(val, MAX_STAT_CAP),
                val,
                cost_str
            );
        }

        println!();
        println!("  [0] Return to League Hub");
        println!();
        print!("Select stat to upgrade [1-9] or [0] to return: ");
        let _ = std::io::stdout().flush();
    }
}

/// Kickoff system: Starts the match and outputs kickoff status.
pub fn kickoff_system(
    mut start_events: EventWriter<StartMatchEvent>,
    season_state: Res<SeasonState>,
    config: Res<GameConfig>,
    mut next_state: ResMut<NextState<MatchFlowState>>,
) {
    start_events.send(StartMatchEvent);

    let match_num = season_state.current_match_day + 1;

    println!("{}", "------------------------------------------------------------".dimmed());
    println!(
        "{} {}",
        "⚽ KICKOFF!".bold().on_green().black(),
        format!("MATCH {} OF {} UNDERWAY (Speed: {})", match_num, config.matches_per_season, config.game_speed).bold().bright_yellow()
    );
    println!("{}", "------------------------------------------------------------".dimmed());
    println!(
        "Clock: {} | Score: {} - {} | Match Rating: {:.1}",
        "00'".bold().bright_cyan(),
        "0".bold().bright_green(),
        "0".bold().bright_red(),
        config.base_match_rating
    );
    println!("Match is underway. Simulating flow...\n");

    next_state.set(MatchFlowState::MatchSimulating);
}

/// Simulation listener system: prints background minute updates and listens for Opportunity interrupts.
pub fn simulation_listener_system(
    mut clock_events: EventReader<MatchClockUpdateEvent>,
    mut opp_events: EventReader<OpportunityEvent>,
    mut end_events: EventReader<MatchEndEvent>,
    mut commands: Commands,
    mut next_state: ResMut<NextState<MatchFlowState>>,
) {
    for update in clock_events.read() {
        println!(
            "{} {}",
            format!("[Minute {:02}']", update.minute).bold().dimmed(),
            update.commentary.dimmed()
        );
    }

    if let Some(opp) = opp_events.read().next() {
        commands.insert_resource(ActiveScenarioState {
            minute: opp.minute,
            opportunity: opp.opportunity.clone(),
            available_action_indices: Vec::new(),
            chosen_action_index: None,
            chosen_action: None,
            chosen_attr_type: AttributeType::Strength,
            chosen_skill_type: SkillType::Shooting,
            chosen_attr_val: 0,
            chosen_skill_val: 0,
        });
        next_state.set(MatchFlowState::MatchPrompting);
        return;
    }

    for _ in end_events.read() {
        next_state.set(MatchFlowState::MatchFullTime);
    }
}

/// Prompt Generator: Prints the active Opportunity, handles perception check for hidden actions, and displays formatted options with explicit roll modifiers.
pub fn opportunity_prompt_system(
    mut state: ResMut<ActiveScenarioState>,
    player_query: Query<(&Attributes, &Skills), With<Player>>,
    match_state: Res<MatchState>,
    config: Res<GameConfig>,
    mut next_state: ResMut<NextState<MatchFlowState>>,
) {
    let opp = &state.opportunity;
    let (attrs, skills) = player_query.single();
    let perception = attrs.vision + skills.positioning;

    println!("\n{}", "============================================================".bright_yellow());
    if opp.is_chain_step {
        println!(
            "{} {}",
            format!("[Minute {:02}']", state.minute).bold().on_yellow().black(),
            format!("⚡ CHAINED SEQUENCE (STEP {}) - {} ⚡", opp.chain_step_index, opp.title).bold().bright_yellow()
        );
    } else {
        println!(
            "{} {}",
            format!("[Minute {:02}']", state.minute).bold().on_yellow().black(),
            format!("⚡ MATCH OPPORTUNITY: {} ⚡", opp.title).bold().bright_yellow()
        );
    }

    // Print narrative description
    for line in opp.formatted_description(match_state.last_outcome_tier).lines() {
        println!("{}", line.bright_white().bold());
    }
    println!();
    println!("{}", "CHOOSE YOUR ACTION:".bold().yellow());

    let mut available_indices = Vec::new();
    let bonus_dice = match_state.bonus_player_dice_next;

    for (idx, action) in opp.actions.iter().enumerate() {
        if action.is_unlocked(perception) {
            available_indices.push(idx);
            let display_num = available_indices.len();
            let attr_val = attrs.get(action.attribute);
            let skill_val = skills.get(action.skill);

            let total_player_dice = action.calculate_player_dice_pool(attr_val, skill_val, bonus_dice);
            let total_npc_dice = (opp.baseline_npc_pool as i8 + action.npc_pool_modifier).max(1) as u8;
            let player_tn = action.calculate_player_target_number(config.wod_target_number, skill_val);

            let tag_str = if let Some(ref tag) = action.tactical_tag {
                format!(" {} ", tag.bold().bright_magenta())
            } else {
                String::new()
            };

            if config.show_dice_modifiers {
                let mut modifier_parts = Vec::new();
                if bonus_dice != 0 {
                    let sign = if bonus_dice > 0 { format!("+{}", bonus_dice) } else { format!("{}", bonus_dice) };
                    modifier_parts.push(format!("Momentum {} die", sign));
                }
                if action.player_dice_modifier != 0 {
                    let sign = if action.player_dice_modifier > 0 { format!("+{}", action.player_dice_modifier) } else { format!("{}", action.player_dice_modifier) };
                    modifier_parts.push(format!("Action mod {} die", sign));
                }
                if let Some(ref sit_tag) = action.situational_modifier_tag {
                    modifier_parts.push(format!("Situation: {}", sit_tag));
                }
                let mod_desc = if !modifier_parts.is_empty() {
                    format!(" [{}]", modifier_parts.join(", ").dimmed())
                } else {
                    String::new()
                };

                let mut tn_tier_parts = Vec::new();
                if skill_val == 0 {
                    tn_tier_parts.push(format!("Target: {}+ (Untrained Skill Penalty +1 Diff)", player_tn));
                } else if player_tn != config.wod_target_number {
                    tn_tier_parts.push(format!("Target: {}+", player_tn));
                } else {
                    tn_tier_parts.push(format!("Target: {}+", config.wod_target_number));
                }
                if action.outcome_tier_shift != 0 {
                    let sign = if action.outcome_tier_shift > 0 { format!("+{}", action.outcome_tier_shift) } else { format!("{}", action.outcome_tier_shift) };
                    tn_tier_parts.push(format!("Outcome Shift: {}", sign));
                }
                let tn_tier_desc = format!(" [{}]", tn_tier_parts.join(" | ").bright_yellow());

                println!(
                    "  [{}] {}{} ({} {} + {} {}{} = {} dice vs Opponent {} dice){}",
                    display_num.to_string().bold().bright_cyan(),
                    action.text.bold(),
                    tag_str,
                    action.attribute,
                    attr_val,
                    action.skill,
                    skill_val,
                    mod_desc,
                    total_player_dice.to_string().bright_green(),
                    total_npc_dice.to_string().bright_red(),
                    tn_tier_desc
                );
            } else {
                println!(
                    "  [{}] {}{} ({} + {})",
                    display_num.to_string().bold().bright_cyan(),
                    action.text.bold(),
                    tag_str,
                    action.attribute,
                    action.skill
                );
            }
        } else {
            println!(
                "  [{}] 🔒 Hidden Tactical Action - Requires Vision + Positioning >= {} (Current: {})",
                "?".dimmed(),
                action.min_perception.to_string().yellow(),
                perception.to_string().dimmed()
            );
        }
    }

    state.available_action_indices = available_indices;

    println!();
    print!("Enter choice [1 - {}]: ", state.available_action_indices.len());
    let _ = std::io::stdout().flush();

    next_state.set(MatchFlowState::MatchAwaitingInput);
}

/// Input Listener: Non-blocking listener for standard input during an Opportunity.
pub fn input_listener_system(
    input_receiver: Res<TerminalInputReceiver>,
    mut active_state: ResMut<ActiveScenarioState>,
    player_query: Query<(&Attributes, &Skills), With<Player>>,
    match_state: Res<MatchState>,
    config: Res<GameConfig>,
    mut request_events: EventWriter<ActionResolutionRequestEvent>,
    mut next_state: ResMut<NextState<MatchFlowState>>,
) {
    if let Ok(rx) = input_receiver.rx.lock() {
        match rx.try_recv() {
            Ok(line) => {
                let trimmed = line.trim();
                let available_count = active_state.available_action_indices.len();

                if let Ok(choice_num) = trimmed.parse::<usize>() {
                    if choice_num >= 1 && choice_num <= available_count {
                        let action_idx = active_state.available_action_indices[choice_num - 1];
                        let action = active_state.opportunity.actions[action_idx].clone();
                        let (attrs, skills) = player_query.single();

                        let attr_val = attrs.get(action.attribute);
                        let skill_val = skills.get(action.skill);
                        let bonus_dice = match_state.bonus_player_dice_next;

                        let player_pool = action.calculate_player_dice_pool(attr_val, skill_val, bonus_dice);
                        let npc_pool = (active_state.opportunity.baseline_npc_pool as i8 + action.npc_pool_modifier).max(1) as u8;
                        let player_tn = action.calculate_player_target_number(config.wod_target_number, skill_val);

                        active_state.chosen_action_index = Some(action_idx);
                        active_state.chosen_action = Some(action.clone());
                        active_state.chosen_attr_type = action.attribute;
                        active_state.chosen_skill_type = action.skill;
                        active_state.chosen_attr_val = attr_val;
                        active_state.chosen_skill_val = skill_val;

                        println!();
                        request_events.send(ActionResolutionRequestEvent {
                            player_dice_pool: player_pool,
                            npc_dice_pool: npc_pool,
                            player_target_number: Some(player_tn),
                            npc_target_number: None,
                            outcome_tier_shift: action.outcome_tier_shift,
                        });

                        next_state.set(MatchFlowState::MatchAwaitingResolution);
                        return;
                    }
                }

                if !trimmed.is_empty() {
                    println!("\nInvalid input '{}'. Please choose a number between 1 and {}.", trimmed, available_count);
                    print!("Enter choice [1 - {}]: ", available_count);
                    let _ = std::io::stdout().flush();
                }
            }
            Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => {}
        }
    }
}

/// Resolution and Match Impact Display: Renders tiered outcome banners and manages chained sequence transitions.
#[allow(clippy::too_many_arguments)]
pub fn match_outcome_display_system(
    mut result_events: EventReader<ActionResolutionResultEvent>,
    mut update_events: EventReader<MatchStateUpdatedEvent>,
    active_state: Res<ActiveScenarioState>,
    mut match_state: ResMut<MatchState>,
    mut director: ResMut<MatchDirectorState>,
    config: Res<GameConfig>,
    mut commands: Commands,
    mut next_state: ResMut<NextState<MatchFlowState>>,
) {
    let mut resolved_tier: Option<OutcomeTier> = None;

    for res in result_events.read() {
        if config.show_dice_modifiers {
            println!("{}", "--- RESOLUTION BREAKDOWN ---".bold().dimmed());
            let untrained_note = if active_state.chosen_skill_val == 0 { " (Untrained +1 Diff)" } else { "" };
            println!(
                "{} Player rolled {} dice ({} {} + {} {}) [Target TN: {}+{}]. Successes: {}",
                "[DICE ROLL]".bold().bright_blue(),
                res.player_dice_pool_used.to_string().bold(),
                active_state.chosen_attr_type,
                active_state.chosen_attr_val,
                active_state.chosen_skill_type,
                active_state.chosen_skill_val,
                res.player_target_number_used.to_string().bold().bright_yellow(),
                untrained_note,
                res.player_successes.to_string().bold().bright_green()
            );
            println!(
                "{} Opponent rolled {} dice [Target TN: {}+]. Successes: {}",
                "[DICE ROLL]".bold().bright_blue(),
                res.npc_dice_pool_used.to_string().bold(),
                res.npc_target_number_used.to_string().bold().bright_yellow(),
                res.npc_successes.to_string().bold().bright_red()
            );

            let net_str = if res.net_successes > 0 {
                format!("+{}", res.net_successes).bright_green().bold()
            } else {
                format!("{}", res.net_successes).bright_red().bold()
            };
            if res.outcome_tier_shift != 0 {
                let shift_sign = if res.outcome_tier_shift > 0 {
                    format!("+{}", res.outcome_tier_shift)
                } else {
                    format!("{}", res.outcome_tier_shift)
                };
                println!(
                    "{} Net Successes: {} (Outcome Tier Shift: {})",
                    "[CALCULATION]".bold().bright_blue(),
                    net_str,
                    shift_sign.bold().bright_yellow()
                );
            } else {
                println!("{} Net Successes: {}", "[CALCULATION]".bold().bright_blue(), net_str);
            }
        }
    }

    for upd in update_events.read() {
        resolved_tier = Some(upd.outcome_tier);
        let tier = upd.outcome_tier;

        let banner = match tier {
            OutcomeTier::CriticalSuccess => format!("[Minute {:02}'] RESULT: ⭐ {} ⭐", active_state.minute, tier.display_name()).bold().on_bright_green().black(),
            OutcomeTier::SolidSuccess => format!("[Minute {:02}'] RESULT: {}", active_state.minute, tier.display_name()).bold().on_green().white(),
            OutcomeTier::MinorSuccess => format!("[Minute {:02}'] RESULT: {}", active_state.minute, tier.display_name()).bold().on_yellow().black(),
            OutcomeTier::MinorFailure => format!("[Minute {:02}'] RESULT: {}", active_state.minute, tier.display_name()).bold().on_magenta().white(),
            OutcomeTier::SolidFailure => format!("[Minute {:02}'] RESULT: {}", active_state.minute, tier.display_name()).bold().on_red().white(),
            OutcomeTier::CriticalFailure => format!("[Minute {:02}'] RESULT: 💥 {} 💥", active_state.minute, tier.display_name()).bold().on_bright_red().white(),
        };

        println!("{}", banner);

        if let Some(ref action) = active_state.chosen_action {
            let msg = if tier.is_success() {
                action.get_success_message(tier)
            } else {
                action.get_fail_message(tier)
            };
            if tier.is_success() {
                println!("{}", msg.bold().bright_green());
            } else {
                println!("{}", msg.bold().bright_red());
            }
        }

        if upd.goal_scored_player {
            println!(
                "{} {}",
                "[MATCH UPDATE]".bold().on_green().black(),
                "GOAL FOR YOUR TEAM! ⚽🔥".bold().bright_green()
            );
        } else if upd.goal_scored_opponent {
            println!(
                "{} {}",
                "[MATCH UPDATE]".bold().on_red().white(),
                "CONCEDED! Goal for opponent team! 🥅".bold().bright_red()
            );
        }

        let rating_diff_str = if upd.rating_change >= 0.0 {
            format!("+{:.1}", upd.rating_change).bright_green()
        } else {
            format!("{:.1}", upd.rating_change).bright_red()
        };

        println!(
            "{} {:.1} -> {:.1} ({}) | Score: {} - {}",
            "[PLAYER RATING]".bold().bright_cyan(),
            upd.old_rating,
            upd.new_rating,
            rating_diff_str,
            upd.player_team_score.to_string().bold().bright_green(),
            upd.opponent_team_score.to_string().bold().bright_red()
        );
        println!("{}", "============================================================".bright_yellow());
        println!();
    }

    if let Some(tier) = resolved_tier {
        let action = active_state.chosen_action.as_ref().unwrap();

        let next_step_opt = match tier {
            OutcomeTier::CriticalSuccess => {
                if action.critical_next_step.is_some() {
                    action.critical_next_step.clone()
                } else {
                    action.next_step.clone()
                }
            }
            OutcomeTier::SolidSuccess | OutcomeTier::MinorSuccess => action.next_step.clone(),
            _ => None,
        };

        if let Some(mut chained_opp) = next_step_opt {
            let next_depth = match_state.chain_depth + 1;
            match_state.chain_depth = next_depth;
            chained_opp.is_chain_step = true;
            chained_opp.chain_step_index = next_depth;

            commands.insert_resource(ActiveScenarioState {
                minute: active_state.minute,
                opportunity: *chained_opp,
                available_action_indices: Vec::new(),
                chosen_action_index: None,
                chosen_action: None,
                chosen_attr_type: AttributeType::Strength,
                chosen_skill_type: SkillType::Shooting,
                chosen_attr_val: 0,
                chosen_skill_val: 0,
            });

            next_state.set(MatchFlowState::MatchPrompting);
        } else {
            match_state.chain_depth = 0;
            director.is_paused = false;
            next_state.set(MatchFlowState::MatchSimulating);
        }
    }
}

/// Full Time Summary Display: Emits MatchCompletedEvent, directly awards XP, advances season state, and autosaves campaign run.
pub fn full_time_system(
    match_state: Res<MatchState>,
    config: Res<GameConfig>,
    mut player_query: Query<(&PlayerPosition, &Attributes, &Skills, &mut Experience), With<Player>>,
    mut season_state: ResMut<SeasonState>,
    mut meta_profile: ResMut<MetaProfile>,
    catalog: Res<AchievementCatalog>,
    mut unlocked_events: EventWriter<AchievementUnlockedEvent>,
    mut next_state: ResMut<NextState<MatchFlowState>>,
) {
    println!("\n\n{}", "============================================================".bold().bright_green());
    println!("{}", "                 🏁 FULL TIME SUMMARY 🏁                   ".bold().on_green().black());
    println!("{}", "============================================================".bold().bright_green());

    println!(
        "\nFinal Score: {} {} - {} {}",
        "Your Team".bold().bright_white(),
        match_state.player_team_score.to_string().bold().bright_green(),
        match_state.opponent_team_score.to_string().bold().bright_red(),
        "Opponent".bold().bright_white()
    );

    let result_text = if match_state.player_team_score > match_state.opponent_team_score {
        "🏆 VICTORY! Your team secured all 3 points!".bold().bright_green()
    } else if match_state.player_team_score == match_state.opponent_team_score {
        "⚖️  DRAW! A hard-fought point shared by both sides.".bold().bright_yellow()
    } else {
        "❌ DEFEAT! The opponent takes the match victory.".bold().bright_red()
    };
    println!("Match Outcome: {}\n", result_text);

    println!(
        "Final Player Match Rating: {}",
        format!("{:.1} / 10.0", match_state.player_match_rating).bold().bright_cyan()
    );

    // Calculate XP & award to player entity
    let earned_xp = config.base_match_xp + (match_state.player_match_rating.clamp(1.0, 10.0) * 10.0).round() as u16;
    println!(
        "Progression: {} (+{} Base XP + {:.1} Rating x 10)",
        format!("+{} XP Awarded!", earned_xp).bold().bright_yellow(),
        config.base_match_xp,
        match_state.player_match_rating
    );
    println!("{}", "============================================================\n".bold().bright_green());

    // 1. Award XP to player
    for (_, _, _, ref mut exp) in player_query.iter_mut() {
        exp.add_xp(earned_xp);
    }

    // 2. Advance Season Record & Points
    if match_state.player_team_score > match_state.opponent_team_score {
        season_state.team_wins = season_state.team_wins.saturating_add(1);
        season_state.team_points = season_state.team_points.saturating_add(3);
    } else if match_state.player_team_score == match_state.opponent_team_score {
        season_state.team_draws = season_state.team_draws.saturating_add(1);
        season_state.team_points = season_state.team_points.saturating_add(1);
    } else {
        season_state.team_losses = season_state.team_losses.saturating_add(1);
    }
    season_state.player_ratings_history.push(match_state.player_match_rating);
    season_state.current_match_day = season_state.current_match_day.saturating_add(1);

    // 3. Update Meta-Profile & Achievement Checks
    meta_profile.career_matches_played = meta_profile.career_matches_played.saturating_add(1);
    if match_state.player_team_score > match_state.opponent_team_score {
        if meta_profile.unlock("first_win") {
            if let Some(ach) = catalog.get("first_win") {
                println!("{}", format!("🏆 ACHIEVEMENT UNLOCKED: {} - {}", ach.name, ach.description).bold().bright_green());
                unlocked_events.send(AchievementUnlockedEvent { achievement: ach.clone() });
            }
        }
        if match_state.opponent_team_score == 0 && meta_profile.unlock("clean_sheet") {
            if let Some(ach) = catalog.get("clean_sheet") {
                println!("{}", format!("🏆 ACHIEVEMENT UNLOCKED: {} - {}", ach.name, ach.description).bold().bright_green());
                unlocked_events.send(AchievementUnlockedEvent { achievement: ach.clone() });
            }
        }
    }
    if match_state.player_match_rating >= 9.0 && meta_profile.unlock("masterclass") {
        if let Some(ach) = catalog.get("masterclass") {
            println!("{}", format!("🏆 ACHIEVEMENT UNLOCKED: {} - {}", ach.name, ach.description).bold().bright_green());
            unlocked_events.send(AchievementUnlockedEvent { achievement: ach.clone() });
        }
    }
    let _ = save_meta_profile(&meta_profile, DEFAULT_META_SAVE_PATH);

    // 4. Autosave updated progress
    if let Ok((pos, attrs, skills, exp)) = player_query.get_single() {
        let save = SaveData::new(*pos, *attrs, *skills, *exp, season_state.clone());
        let _ = save_run(&save, DEFAULT_RUN_SAVE_PATH);
    }

    next_state.set(MatchFlowState::LeagueHub);
}

/// System to handle season conclusion (exits campaign or returns to main menu).
pub fn season_conclusion_system(mut app_exit_events: EventWriter<AppExit>) {
    println!("{}", "Thank you for playing the Football Roguelike!".bold().bright_cyan());
    app_exit_events.send(AppExit::Success);
}

/// Plugin bundling Terminal UI game loop systems.
pub struct IoGameLoopPlugin;

impl Plugin for IoGameLoopPlugin {
    fn build(&self, app: &mut App) {
        // Setup background thread for non-blocking stdin
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let stdin = std::io::stdin();
            let mut line = String::new();
            loop {
                line.clear();
                if stdin.read_line(&mut line).is_ok() {
                    let _ = tx.send(line.clone());
                } else {
                    break;
                }
            }
        });

        if !app.is_plugin_added::<bevy::state::app::StatesPlugin>() {
            app.add_plugins(bevy::state::app::StatesPlugin);
        }

        app.insert_resource(TerminalInputReceiver { rx: Mutex::new(rx) })
            .init_resource::<MenuNavigationSource>()
            .init_state::<MatchFlowState>()
            .add_systems(Startup, startup_init_system)
            .add_systems(OnEnter(MatchFlowState::MainMenu), main_menu_display_system)
            .add_systems(OnEnter(MatchFlowState::AchievementsMenu), achievements_display_system)
            .add_systems(OnEnter(MatchFlowState::SettingsMenu), settings_display_system)
            .add_systems(OnEnter(MatchFlowState::CharacterCreationPosition), char_creation_pos_display_system)
            .add_systems(OnEnter(MatchFlowState::CharacterCreationStats), char_creation_stats_display_system)
            .add_systems(OnEnter(MatchFlowState::LeagueHub), league_hub_display_system)
            .add_systems(OnEnter(MatchFlowState::TrainingGround), training_ground_display_system)
            .add_systems(
                Update,
                (
                    main_menu_input_system.run_if(in_state(MatchFlowState::MainMenu)),
                    achievements_input_system.run_if(in_state(MatchFlowState::AchievementsMenu)),
                    settings_input_system.run_if(in_state(MatchFlowState::SettingsMenu)),
                    char_creation_pos_input_system.run_if(in_state(MatchFlowState::CharacterCreationPosition)),
                    char_creation_stats_input_system.run_if(in_state(MatchFlowState::CharacterCreationStats)),
                    league_hub_input_system.run_if(in_state(MatchFlowState::LeagueHub)),
                    training_ground_input_system.run_if(in_state(MatchFlowState::TrainingGround)),
                    training_upgrade_feedback_system
                        .run_if(in_state(MatchFlowState::TrainingGround)),
                    kickoff_system.run_if(in_state(MatchFlowState::MatchKickoff)),
                    simulation_listener_system.run_if(in_state(MatchFlowState::MatchSimulating)),
                    opportunity_prompt_system.run_if(in_state(MatchFlowState::MatchPrompting)),
                    input_listener_system.run_if(in_state(MatchFlowState::MatchAwaitingInput)),
                    match_outcome_display_system
                        .run_if(in_state(MatchFlowState::MatchAwaitingResolution)),
                    full_time_system.run_if(in_state(MatchFlowState::MatchFullTime)),
                    season_conclusion_system.run_if(in_state(MatchFlowState::SeasonConclusion)),
                ),
            );
    }
}
