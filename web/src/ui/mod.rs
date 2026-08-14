//! As dez telas do jogo, na ordem em que aparecem.

mod components;
mod full_time;
mod league_hub;
mod main_menu;
mod match_screen;
mod position_select;
mod season_end;
mod settings;
mod stats_draft;
mod training;
mod trophy_room;

pub use components::Header;
pub use full_time::FullTime;
pub use league_hub::LeagueHub;
pub use main_menu::MainMenu;
pub use match_screen::MatchScreen;
pub use position_select::PositionSelect;
pub use season_end::SeasonEnd;
pub use settings::SettingsScreen;
pub use stats_draft::StatsDraft;
pub use training::Training;
pub use trophy_room::TrophyRoom;
