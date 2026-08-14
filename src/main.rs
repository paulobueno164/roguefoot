use std::time::Duration;

use bevy::app::ScheduleRunnerPlugin;
use bevy::prelude::*;

use football_roguelike::achievements::AchievementsPlugin;
use football_roguelike::data_config::DataConfigPlugin;
use football_roguelike::io_game_loop::IoGameLoopPlugin;
use football_roguelike::match_director::MatchDirectorPlugin;
use football_roguelike::match_state::MatchStatePlugin;
use football_roguelike::outcome_translator::OutcomeTranslatorPlugin;
use football_roguelike::progression::ProgressionPlugin;
use football_roguelike::resolution::ResolutionPlugin;
use football_roguelike::season::SeasonPlugin;

fn main() {
    App::new()
        // Run with MinimalPlugins and ScheduleRunnerPlugin paced at ~60 FPS (16ms)
        // so the terminal loop is snappy without spinning CPU at 100%.
        .add_plugins(
            MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(Duration::from_millis(16))),
        )
        .add_plugins(bevy::state::app::StatesPlugin)
        // Meta-progression & Achievements
        .add_plugins(AchievementsPlugin)
        // Module 1: Data & Configuration System
        .add_plugins(DataConfigPlugin)
        // Module 2: The Resolution Engine
        .add_plugins(ResolutionPlugin)
        // Module 4: Match State & Configuration
        .add_plugins(MatchStatePlugin)
        // Module 5: The Match Director
        .add_plugins(MatchDirectorPlugin)
        // Module 6: Outcome Translator
        .add_plugins(OutcomeTranslatorPlugin)
        // Module 7: Season State & League Manager
        .add_plugins(SeasonPlugin)
        // Module 8: Player Progression (RPG Engine)
        .add_plugins(ProgressionPlugin)
        // Module 3 & 9: Interactive Terminal I/O & Inter-Match Hub Game Loop
        .add_plugins(IoGameLoopPlugin)
        .run();
}
