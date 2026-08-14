# rogueFoot — frontend web

Versão jogável no browser do rogueFoot. O jogo de terminal em `../src` continua
intocado — e é literalmente o mesmo código: este crate compila o
`football_roguelike` para `wasm32-unknown-unknown` e desenha as telas com
[Dioxus](https://dioxuslabs.com). **Não há JavaScript no projeto**; o único JS é
o glue gerado pelo `wasm-bindgen` durante o build.

Sem backend: o progresso fica em `localStorage`.

## Rodar

```bash
cargo install dioxus-cli
rustup target add wasm32-unknown-unknown
```

Depois, de dentro de `web/`:

```bash
dx serve
```

Abre em `http://localhost:8080`. Outros comandos:

| Comando | O que faz |
| --- | --- |
| `dx serve` | servidor de desenvolvimento com hot reload |
| `dx build --release` | bundle de produção em `../target/dx/roguefoot_web/release/web/public` |
| `cargo check -p roguefoot_web --target wasm32-unknown-unknown` | checagem rápida sem bundle |

O `cargo test` e o `cargo run` na raiz continuam falando só do jogo de terminal:
o workspace tem `default-members = ["."]`.

## O Rust é a única fonte da verdade

Não existe motor duplicado. Toda regra vem do crate de cima por chamada direta:

| O que | De onde |
| --- | --- |
| rolagem de dados, tiers | `resolution::roll_dice_pool`, `OutcomeTier::from_net_successes_with_shift` |
| rating, momentum, gols | `outcome_translator::apply_resolution_to_match` |
| pools, target number | `OpportunityAction::calculate_player_dice_pool` / `calculate_npc_dice_pool` / `calculate_player_target_number` |
| cenários e lead-up | `match_director::{build_default_scenarios, pick_scenario, simulate_precursor_leadup, momentum_preamble}` |
| tabela, promoção, demissão | `season::SeasonState::record_match` |
| XP e treino | `progression::{match_xp_reward, try_upgrade_stat}` |
| conquistas | `achievements::MetaProfile::{evaluate_match, evaluate_promotion}` |

Mexeu na regra em Rust? O browser acompanha sozinho. `src/engine.rs` aqui só
orquestra (qual tela, qual minuto, o que já foi para o feed) — se você se pegar
escrevendo uma fórmula nele, ela pertence ao crate de cima.

## Estrutura

```
web/
├── Cargo.toml
├── Dioxus.toml
├── assets/styles.css   # tokens de design e classes do handoff
└── src/
    ├── main.rs         # launch, roteamento de telas, relógio da partida
    ├── engine.rs       # estado da UI + orquestração (sem regras próprias)
    ├── storage.rs      # localStorage tolerante a falha
    ├── hotkeys.rs      # teclado 1–9 + Enter (um listener na window)
    └── ui/             # Header, ListButton, Dots e as 10 telas
```

## Persistência

Três chaves em `localStorage`, com o mesmo shape do `SaveData`/`MetaProfile` de
`../src/persistence.rs`:

- `roguefoot.run.v1` — run ativa (`position`, `attributes`, `skills`,
  `experience`, `season`) mais `results[]`, adição do frontend para os pips do
  calendário.
- `roguefoot.meta.v1` — achievements e carreira.
- `roguefoot.settings.v1` — velocidade e detalhe dos dados.

A run é apagada quando a temporada acaba (promovido, demitido ou alvo perdido) —
é um roguelike.

## Diferenças conscientes em relação ao terminal

- A resolução espera o clique em `RESUME MATCH →` (no Rust o relógio volta
  sozinho) — dá tempo de ler o resultado.
- O fim de temporada vira tela com `NEW CAMPAIGN` / `main menu`, em vez do
  `AppExit` do `season_conclusion_system`.
- O relógio pausa quando a aba fica escondida e retoma quando ela volta.
