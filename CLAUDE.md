# Football Roguelike RPG - Codebase Documentation

## Overview
A text-based football (soccer) roguelike RPG written in Rust using the Bevy ECS framework (version 0.15 headless with `bevy_state`). The player creates a custom footballer (Striker, Winger, Midfielder, Defender, Goalkeeper), allocates attributes and skills under diminishing returns, and competes in a 5-match league season aiming for promotion to Division 3 while avoiding contract termination.

---

## Core Architecture & Module Breakdown

The project follows Bevy ECS design patterns with resources, components, events, and systems.

```
src/
├── achievements.rs         # Meta-progression, persistent achievement definitions & evaluation
├── character_creation.rs   # Point allocation draft, position selection & diminishing returns
├── data_config.rs          # Core constants, GameConfig, Attributes, Skills, PlayerPosition, GameSpeed
├── io_game_loop.rs         # Terminal UI, non-blocking I/O receiver, state machine & menus
├── lib.rs                  # Module declarations and public API
├── main.rs                 # Bevy App entry point, schedule runner & plugin configuration
├── match_director.rs       # 90-minute clock, opportunity generator, scenario database & filtering
├── match_state.rs          # Live match state (minute, scores, rating, momentum, chains)
├── outcome_translator.rs   # Converts dice resolution net successes into ratings, score, and momentum
├── persistence.rs          # Save/load JSON serialization for active runs and meta-profile
├── progression.rs          # XP rewards, stat leveling with XP cost scaling
├── resolution.rs           # World of Darkness (WoD) D10 contested dice pool resolution engine
└── season.rs               # Multi-match campaign tracking, points table, promotion & fired checks
```

---

## Key Systems & Game Mechanics

### 1. The Resolution Engine (WoD D10 System)
- **Mechanic**: Contested dice pool roll. Each die is a D10; rolls $\ge 8$ (configurable `wod_target_number`) count as successes.
- **Formula**: `Net Successes = Player Successes - Opponent Successes`.
- **Outcome Tiers**:
  - $\ge +3$: **Critical Success** (+1.5 match rating, goal scored if $\ge 2$, +1 momentum bonus die next turn).
  - $+2$: **Solid Success** (+1.0 match rating, goal scored).
  - $+1$: **Minor Success / Almost Failed** (+0.5 match rating, keeps possession).
  - $0$ or $-1$: **Minor Failure** (-0.5 match rating, contested turnover).
  - $-2$: **Solid Failure** (-1.0 match rating, opponent goal scored).
  - $\le -3$: **Critical Blunder** (-1.5 match rating, opponent goal scored, -1 momentum penalty die next turn).

### 2. Player Archetypes & Positions
- **Striker (ST)**: Strength, Shooting, Positioning focus.
- **Winger (WG)**: Agility, Dribbling, Passing focus.
- **Midfielder (MF)**: Vision, Passing, Composure focus.
- **Defender (DF)**: Strength, Tackling, Positioning focus.
- **Goalkeeper (GK)**: Agility, Composure, Tackling, Positioning focus.

### 3. Stat Diminishing Returns & Costs
- **Attributes** (1 to 5): Strength, Agility, Vision, Composure.
- **Skills** (0 to 5): Shooting, Dribbling, Passing, Tackling, Positioning.
- **Character Creation**: Base pool of 12 points (+ meta-achievement bonuses). The $N$-th point in a stat costs $N$ creation points.
- **Training Ground Leveling**: XP cost formula = $\text{base\_cost} \times \text{target\_level}$ (Skill base: 100 XP, Attribute base: 200 XP).

### 4. Precursor Event Simulation & Multi-Dimensional Modifiers
- **Lead-Up Simulation**: Before presenting an Opportunity, the engine simulates the lead-up phase between generic teammates and opponents (e.g. pass quality, heavy touch, defender positioning, swerving ball, keeper rushing out).
- **Multi-Dimensional Modifiers**:
  1. **Dice Pool Modifier**: Directly adds or subtracts player/NPC dice (e.g. $+2$ for heavy touch, $-2$ on pure pace deficit).
  2. **Difficulty / Target Number (TN)**: Adjusts success threshold per die (e.g. TN $7+$ for high-percentage setups, TN $9+$ for extreme difficulty).
  3. **Outcome Tier Shift (Critical Chance)**: Lowers or raises net success requirements for outcome tiers (e.g. $+1$ shift triggers Solid Success on $+1$ net and Critical Success on $+2$ net).
  4. **Situational Reason Tags**: Descriptive narrative tags attached to each modified action explaining why it is situationally favored or penalized.

### 5. Tactical Perception & Expanded Scenario Actions
- **Action Quantity**: Every scenario and chain step provides **3 to 4 explicit actions** and **1 to 2 hidden tactical actions** (4 to 6 total actions per event), covering diverse attribute and skill combinations.
- **Perception Unlock**: $\text{Vision} + \text{Positioning}$. If perception meets the action's threshold, high-reward hidden tactical options unlock with tags like `🌟 [TACTICAL VISION - ...]`, `🌟 [POSITIONAL MASTERY - ...]`.
- **Chained Sequences**: Specific actions transition immediately into step-2 breakout opportunities upon solid or critical success.

### 6. Settings, Game Speed & Modifiers
- **Game Speed**: Configurable simulation clock tick duration (Slow: 1000ms, Normal: 500ms, Fast: 150ms, Instant: 15ms).
- **Dice Modifiers Display**: Toggleable configuration (`show_dice_modifiers`) showing or hiding dice numbers, target numbers, outcome tier shifts, and situational reason tags in prompts and resolution banners.

### 7. Meta-Progression & Achievements
- **Trophy Room**: Tracks career matches, promotions, and achievements.
- **Secret Achievements**: `is_secret` flag hides achievement conditions until unlocked.
- **Bonus Points**: Unlocked achievements grant permanent bonus points during future character creation.

---

## Web Frontend (`web/`)

A playable browser build lives in `web/` — **also Rust**. The `roguefoot_web`
crate compiles this same `football_roguelike` library to
`wasm32-unknown-unknown` and renders the screens with [Dioxus](https://dioxuslabs.com).
There is no JavaScript in the project; the only JS is the `wasm-bindgen` glue
produced at build time.

```
web/Cargo.toml       # crate roguefoot_web (workspace member, wasm-only)
web/Dioxus.toml      # dx config
web/assets/styles.css
web/src/main.rs      # launch, screen routing, match clock
web/src/engine.rs    # UI state + orchestration — NO rules of its own
web/src/storage.rs   # localStorage
web/src/hotkeys.rs   # 1–9 + Enter, single window listener
web/src/ui/          # Header, ListButton, Dots and the 10 screens
```

- **No duplicated engine.** Every formula is called straight from the game
  crate: `roll_dice_pool`, `OutcomeTier::from_net_successes_with_shift`,
  `apply_resolution_to_match`, `SeasonState::record_match`, `match_xp_reward`,
  `try_upgrade_stat`, `MetaProfile::{evaluate_match, evaluate_promotion}`,
  `pick_scenario`, `simulate_precursor_leadup`, `build_default_scenarios`,
  `momentum_preamble`, `calculate_player_dice_pool` /
  `calculate_npc_dice_pool` / `calculate_player_target_number`. A rule change in
  Rust reaches the browser with no mirroring step.
- The workspace uses `default-members = ["."]`, so `cargo run` / `cargo test` at
  the root only ever touch the terminal game.
- `.cargo/config.toml` sets `--cfg getrandom_backend="wasm_js"` for the wasm
  target; the root `Cargo.toml` pins the matching `getrandom` features under
  `[target.'cfg(target_arch = "wasm32")'.dependencies]`. Both are required
  because Bevy pulls getrandom 0.3 while `rand 0.8` pulls 0.2.
- State persists to `localStorage` under `roguefoot.run.v1` /
  `roguefoot.meta.v1` / `roguefoot.settings.v1`, mirroring `SaveData` and
  `MetaProfile`.

## Build, Test & Run Commands

```bash
# Run the test suite
cargo test

# Run the game interactively
cargo run

# Check code formatting and lints
cargo check
cargo clippy
```

```bash
# Web frontend (from web/) — needs `cargo install dioxus-cli`
# and `rustup target add wasm32-unknown-unknown`
dx serve                    # http://localhost:8080
dx build --release
cargo check -p roguefoot_web --target wasm32-unknown-unknown
```

---

## Guidelines for Updating Code

1. **Maintain Bevy ECS Principles**: Decouple logic into resources, events, and systems.
2. **Preserve Backward Compatibility**: Ensure saved games (`savegame.json` and `meta_profile.json`) deserialize cleanly or handle field defaults.
3. **Keep Tests Comprehensive**: Every module has unit tests in-file and integration tests under `tests/`. Always update and verify tests when altering formulas, scenarios, or state transitions.
4. **Update CLAUDE.md**: Keep this reference up-to-date with any additions to data structures, scenarios, or CLI flows.
5. **Never put rules in `web/`**: `web/src/engine.rs` is orchestration only (which screen, which minute, what already went to the feed). Any formula belongs in this crate, where `cargo test` covers it and the browser picks it up for free. If a Bevy system holds logic the web needs, extract the body into a free function and leave the system as a three-line caller — the pattern used by `record_match`, `try_upgrade_stat`, `apply_resolution_to_match` and `evaluate_match`.
