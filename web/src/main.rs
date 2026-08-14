//! rogueFoot no navegador.
//!
//! Uma casca Dioxus em volta do crate `football_roguelike`: as regras são as
//! mesmas do jogo de terminal, compiladas para wasm. Aqui só há navegação
//! entre telas, o relógio da partida e o teclado.

mod engine;
mod hotkeys;
mod storage;
mod ui;

use dioxus::prelude::*;

use engine::{Game, Screen};

const STYLES: Asset = asset!("/assets/styles.css");

fn main() {
    console_error_panic_hook::set_once();
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut game = use_signal(Game::new);
    use_context_provider(|| game);

    use_hook(|| game.write().hydrate());

    hotkeys::use_hotkeys(move |key| game.write().hotkey(key));

    // Relógio da partida. Um único laço vivo o tempo todo: ele só avança o
    // minuto quando não há decisão nem resultado na tela e a aba está visível
    // — voltar para a aba retoma de onde parou, sem acumular minutos.
    use_future(move || async move {
        loop {
            let millis = game.read().tick_millis().max(15);
            gloo_timers::future::TimeoutFuture::new(millis as u32).await;
            if tab_hidden() {
                continue;
            }
            if game.read().clock_running() {
                game.write().tick();
            }
        }
    });

    let screen = game.read().screen;

    rsx! {
        document::Stylesheet { href: STYLES }
        div { class: "rf-crt" }
        div { class: "rf-page",
            div { class: "rf-shell",
                ui::Header {}
                match screen {
                    Screen::Menu => rsx! { ui::MainMenu {} },
                    Screen::Position => rsx! { ui::PositionSelect {} },
                    Screen::Draft => rsx! { ui::StatsDraft {} },
                    Screen::Hub => rsx! { ui::LeagueHub {} },
                    Screen::Training => rsx! { ui::Training {} },
                    Screen::Match => rsx! { ui::MatchScreen {} },
                    Screen::FullTime => rsx! { ui::FullTime {} },
                    Screen::SeasonEnd => rsx! { ui::SeasonEnd {} },
                    Screen::Trophy => rsx! { ui::TrophyRoom {} },
                    Screen::Settings => rsx! { ui::SettingsScreen {} },
                }
            }
        }
    }
}

fn tab_hidden() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .map(|d| d.visibility_state() == web_sys::VisibilityState::Hidden)
        .unwrap_or(false)
}
